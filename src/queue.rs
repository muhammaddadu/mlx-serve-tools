use anyhow::{Context, Result, bail};
use chrono::Utc;
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Queued,
    Running,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

#[derive(Debug, Deserialize, Serialize)]
struct Job {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    batch_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    batch_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    kind: String,
    state: State,
    created_at: String,
    updated_at: String,
    started_at: Option<String>,
    finished_at: Option<String>,
    attempt: u32,
    outputs: Vec<String>,
    error: Option<String>,
}

impl Job {
    fn new(kind: String) -> Self {
        let now = now();
        Self {
            id: Uuid::new_v4().to_string(),
            batch_id: None,
            batch_index: None,
            name: None,
            kind,
            state: State::Queued,
            created_at: now.clone(),
            updated_at: now,
            started_at: None,
            finished_at: None,
            attempt: 0,
            outputs: Vec::new(),
            error: None,
        }
    }

    fn finish(&mut self, state: State, error: Option<String>) {
        self.state = state;
        self.updated_at = now();
        self.finished_at = Some(self.updated_at.clone());
        self.error = error;
    }
}

fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Nanos, true)
}

fn private_dir(path: &Path) -> Result<()> {
    DirBuilder::new().mode(0o700).recursive(true).create(path)?;
    if !path.symlink_metadata()?.is_dir() {
        bail!("Expected a private queue directory, not a symbolic link")
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn private_file(path: &Path) -> Result<File> {
    Ok(OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)?)
}

fn sync_dir(path: &Path) -> Result<()> {
    File::open(path)?.sync_all()?;
    Ok(())
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let parent = path.parent().context("Missing parent directory")?;
    let temp = parent.join(format!(".{}.tmp", Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)?;
        serde_json::to_writer(&mut file, value)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        sync_dir(parent)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

// A successful nonblocking lock is owned until its file descriptor is dropped.
fn try_lock(path: &Path) -> Result<Option<File>> {
    let file = private_file(path)?;
    match FileExt::try_lock_exclusive(&file) {
        Ok(()) => Ok(Some(file)),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(None),
        Err(error) => Err(error.into()),
    }
}

struct Queue {
    root: PathBuf,
}

impl Queue {
    fn open() -> Result<Self> {
        let home = match std::env::var_os("MLX_TOOLS_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?)
                .join("Library/Application Support/mlx-serve-tools"),
        };
        Self::at(&home)
    }

    fn at(home: &Path) -> Result<Self> {
        if !home.is_absolute() {
            bail!("Queue home must be an absolute path")
        }
        let root = home.join("queue");
        private_dir(&root).context("Create private render queue")?;
        Ok(Self {
            root: root.canonicalize()?,
        })
    }

    fn control(&self) -> Result<File> {
        let lock = private_file(&self.root.join("control.lock"))?;
        FileExt::lock_exclusive(&lock)?;
        Ok(lock)
    }

    fn try_worker(&self) -> Result<Option<File>> {
        try_lock(&self.root.join("worker.lock"))
    }

    fn job_dir(&self, id: &str) -> Result<PathBuf> {
        if !Uuid::parse_str(id).is_ok_and(|uuid| uuid.to_string() == id) {
            bail!("Invalid job ID")
        }
        Ok(self.root.join(id))
    }

    fn read(&self, id: &str) -> Result<Job> {
        let dir = self.job_dir(id)?;
        let state = File::open(dir.join("state.json")).with_context(|| format!("Find job {id}"))?;
        let mut job: Job = serde_json::from_reader(state)?;
        if job.id != id || !dir.symlink_metadata()?.is_dir() {
            bail!("Job directory does not match record")
        }
        // Earlier queues recorded every file in the output tree, including
        // metadata created by Finder. Only present the renderer's export.
        let export = attempt_output(&dir, job.attempt).join(export_name(&job.kind));
        job.outputs.retain(|path| Path::new(path) == export);
        Ok(job)
    }

    fn save(&self, job: &Job) -> Result<()> {
        write_json(&self.job_dir(&job.id)?.join("state.json"), job)
    }

    fn jobs(&self) -> Result<Vec<Job>> {
        let mut jobs = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            if let Some(id) = entry.file_name().to_str()
                && Uuid::parse_str(id).is_ok_and(|uuid| uuid.to_string() == id)
            {
                jobs.push(self.read(id)?);
            }
        }
        jobs.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then(a.batch_id.cmp(&b.batch_id))
                .then(a.batch_index.cmp(&b.batch_index))
                .then(a.id.cmp(&b.id))
        });
        Ok(jobs)
    }

    fn create(&self, spec: &Value, job: Job) -> Result<Job> {
        let temp = self.root.join(format!(".{}.tmp", job.id));
        private_dir(&temp)?;
        let result = (|| -> Result<()> {
            write_json(&temp.join("input.json"), spec)?;
            write_json(&temp.join("state.json"), &job)?;
            let dest = self.job_dir(&job.id)?;
            fs::rename(&temp, &dest)?;
            if let Err(error) = sync_dir(&self.root) {
                fs::remove_dir_all(dest)?;
                return Err(error);
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&temp);
        }
        result?;
        Ok(job)
    }

    fn render_lock(&self, job: &Job) -> Result<Option<File>> {
        try_lock(&self.job_dir(&job.id)?.join("render.lock"))
    }

    fn repair_interrupted(&self) -> Result<()> {
        for mut job in self.jobs()? {
            if matches!(
                job.state,
                State::Running | State::Cancelling | State::Interrupted
            ) && cancel_marker(&self.job_dir(&job.id)?, job.attempt).try_exists()?
                && self.render_lock(&job)?.is_some()
            {
                job.finish(State::Cancelled, None);
                self.save(&job)?;
            } else if matches!(job.state, State::Running | State::Cancelling) {
                job.finish(
                    State::Interrupted,
                    Some("Worker exited before recording a result".to_owned()),
                );
                self.save(&job)?;
            }
        }
        Ok(())
    }

    // Call while holding control. Only a worker that owns the slot can mutate
    // running jobs, so a free slot proves those jobs were interrupted.
    fn repair_if_idle(&self) -> Result<()> {
        if let Some(_slot) = self.try_worker()? {
            self.repair_interrupted()?;
        }
        Ok(())
    }

    // The new worker takes its slot before waiting for control. Wait for that
    // acknowledgement while holding control so another caller can't race spawn.
    fn ensure_worker(&self) -> Result<bool> {
        let Some(slot) = self.try_worker()? else {
            return Ok(false);
        };
        drop(slot);
        let mut command = Command::new(std::env::current_exe()?);
        command
            .arg("worker")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                libc::umask(0o077);
                Ok(())
            });
        }
        let mut child = command.spawn().context("Start background render worker")?;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match self.try_worker()? {
                None => {
                    reap_worker(child);
                    return Ok(true);
                }
                Some(slot) => drop(slot),
            }
            if let Some(status) = child.try_wait()? {
                bail!("Background render worker exited during startup ({status})");
            }
            if Instant::now() >= deadline {
                // The job was committed before spawning. A subsequent resume can
                // recover it if the child never obtains its slot.
                reap_worker(child);
                bail!("Timed out waiting for background render worker to start");
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn view(&self, job: &Job, detail: bool) -> Result<Value> {
        let dir = self.job_dir(&job.id)?;
        let mut value = serde_json::to_value(job)?;
        if detail {
            let input = dir.join("input.json");
            value["input_path"] = json!(input.to_string_lossy());
            // Only expose non-text generation controls, never the private script or prompt.
            if let Ok(file) = File::open(input)
                && let Ok(Value::Object(mut spec)) = serde_json::from_reader(file)
            {
                spec.retain(|k, v| {
                    matches!(
                        k.as_str(),
                        "voice" | "reference" | "seed" | "quality" | "seconds"
                    ) && !v.is_null()
                });
                value["settings"] = Value::Object(spec);
            }
        }
        if job.attempt > 0 {
            let output = attempt_output(&dir, job.attempt);
            let log = attempt_log(&dir, job.attempt);
            if detail {
                value["output_dir"] = json!(output.to_string_lossy());
                value["log_path"] = json!(log.to_string_lossy());
            }
            if let Some(progress) = recent_progress(&log) {
                value["progress"] = progress;
            }
            if job.state == State::Interrupted {
                value["orphan_render_active"] = json!(self.render_lock(job)?.is_none());
            }
        }
        Ok(value)
    }
}

// An MCP session can submit repeatedly without exiting. Reap its detached
// workers once they finish so completed workers do not accumulate as zombies.
fn reap_worker(mut child: Child) {
    let _ = thread::Builder::new()
        .name("render-worker-reaper".into())
        .spawn(move || {
            let _ = child.wait();
        });
}

fn attempt_output(dir: &Path, attempt: u32) -> PathBuf {
    if attempt <= 1 {
        dir.join("output")
    } else {
        dir.join(format!("output-{attempt}"))
    }
}

fn attempt_log(dir: &Path, attempt: u32) -> PathBuf {
    if attempt <= 1 {
        dir.join("render.log")
    } else {
        dir.join(format!("render-{attempt}.log"))
    }
}

fn cancel_marker(dir: &Path, attempt: u32) -> PathBuf {
    dir.join(format!("cancel-{attempt}"))
}

pub fn check_voice_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > 48
        || name.starts_with('-')
        || !name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        bail!("Use a lowercase name with 1 to 48 letters, digits or internal hyphens");
    }
    Ok(())
}

impl Queue {
    fn voices_dir(&self) -> Result<PathBuf> {
        let dir = self
            .root
            .parent()
            .context("Missing queue home")?
            .join("voices");
        private_dir(&dir)?;
        Ok(dir)
    }
}

pub fn voices() -> Result<Value> {
    let queue = Queue::open()?;
    let _control = queue.control()?;
    let mut names = vec![];
    for entry in fs::read_dir(queue.voices_dir()?)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && let Some(name) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.strip_suffix(".wav"))
            && check_voice_name(name).is_ok()
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(json!({"names":names}))
}

pub fn save_voice(name: &str, id: &str) -> Result<Value> {
    check_voice_name(name)?;
    let queue = Queue::open()?;
    let _control = queue.control()?;
    let job = queue.read(id)?;
    if job.kind != "voice" || job.state != State::Completed || job.attempt == 0 {
        bail!("Select a completed voice job");
    }
    let output = attempt_output(&queue.job_dir(id)?, job.attempt);
    let wav = output.join("render.wav");
    if !output.symlink_metadata()?.is_dir()
        || !wav.symlink_metadata()?.is_file()
        || wav.metadata()?.len() > 4_000_000
    {
        bail!("Choose a short synthetic reference");
    }
    let bytes = fs::read(&wav)?;
    if !bytes.starts_with(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        bail!("Expected a WAV reference");
    }
    let probe = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(&wav)
        .output()
        .context("Run ffprobe to verify the reference")?;
    let duration = String::from_utf8_lossy(&probe.stdout)
        .trim()
        .parse::<f64>()
        .unwrap_or(0.);
    if !probe.status.success() || !(1.0..=30.0).contains(&duration) {
        bail!("Select a playable voice take between 1 and 30 seconds");
    }
    let dir = queue.voices_dir()?;
    let path = dir.join(format!("{name}.wav"));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&path)
        .context("Cannot create reference. Choose a new name if it exists")?;
    if let Err(err) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        let _ = fs::remove_file(path);
        return Err(err.into());
    }
    sync_dir(&dir)?;
    Ok(json!({"name":name, "path":path}))
}

fn check_reference(queue: &Queue, spec: &crate::Job) -> Result<()> {
    if let Some(name) = &spec.reference {
        check_voice_name(name)?;
        let file = queue.voices_dir()?.join(format!("{name}.wav"));
        if !file.symlink_metadata().is_ok_and(|m| m.is_file()) {
            bail!("Unknown reference. Use voices to list saved names");
        }
    }
    Ok(())
}

pub fn submit(spec: crate::Job) -> Result<Value> {
    let queue = Queue::open()?;
    let _control = queue.control()?;
    queue.repair_if_idle()?;
    check_reference(&queue, &spec)?;
    let job = queue.create(&serde_json::to_value(&spec)?, Job::new(spec.kind))?;
    queue
        .ensure_worker()
        .with_context(|| format!("Job {} was saved. Run resume to start it", job.id))?;
    queue.view(&job, true)
}

pub fn submit_batch(items: Vec<(String, crate::Job)>) -> Result<Value> {
    let queue = Queue::open()?;
    let _control = queue.control()?;
    queue.repair_if_idle()?;
    let batch_id = Uuid::new_v4().to_string();
    // Timestamps can tie on fast machines. Order the batch explicitly.
    let submitted = now();
    let mut prepared = Vec::with_capacity(items.len());
    for (name, spec) in items {
        check_reference(&queue, &spec).with_context(|| format!("Invalid job {name}"))?;
        let input = serde_json::to_value(&spec)?;
        let mut job = Job::new(spec.kind);
        job.created_at = submitted.clone();
        job.batch_id = Some(batch_id.clone());
        job.batch_index = Some(prepared.len());
        job.name = Some(name);
        prepared.push((input, job));
    }
    // The worker must acquire control before taking another job. While holding
    // it, we can safely roll back our own entries if a later write fails.
    let mut saved: Vec<Job> = Vec::with_capacity(prepared.len());
    for (input, job) in prepared {
        match queue.create(&input, job) {
            Ok(job) => saved.push(job),
            Err(error) => {
                for entry in saved {
                    fs::remove_dir_all(queue.job_dir(&entry.id)?)
                        .with_context(|| format!("Inspect partially saved batch {batch_id}"))?;
                }
                return Err(error);
            }
        }
    }
    queue
        .ensure_worker()
        .with_context(|| format!("Batch {batch_id} was saved. Run resume to start it"))?;
    Ok(json!({"batch_id":batch_id,"jobs":saved}))
}

pub fn lookup(id: Option<String>, batch_id: Option<String>) -> Result<Value> {
    match (id, batch_id) {
        (Some(_), Some(_)) => bail!("Specify either id or batch_id"),
        (Some(id), None) => get(&id),
        (None, None) => list(),
        (None, Some(id)) => {
            let queue = Queue::open()?;
            let _control = queue.control()?;
            queue.repair_if_idle()?;
            let jobs: Vec<_> = queue
                .jobs()?
                .iter()
                .filter(|job| job.batch_id.as_ref() == Some(&id))
                .map(|job| queue.view(job, true))
                .collect::<Result<_>>()?;
            if jobs.is_empty() {
                bail!("No jobs found for batch")
            }
            Ok(json!({"batch_id":id, "jobs":jobs}))
        }
    }
}

pub fn list() -> Result<Value> {
    let queue = Queue::open()?;
    let _control = queue.control()?;
    queue.repair_if_idle()?;
    let jobs: Result<Vec<_>> = queue
        .jobs()?
        .iter()
        .rev()
        .map(|job| queue.view(job, false))
        .collect();
    Ok(json!(jobs?))
}

pub fn get(id: &str) -> Result<Value> {
    let queue = Queue::open()?;
    let _control = queue.control()?;
    queue.repair_if_idle()?;
    queue.view(&queue.read(id)?, true)
}

// CLI-only. Derive the deletion target from a canonical UUID, never from
// output paths in the record. Keep the control lock through removal.
pub fn clean(id: &str, delete: bool) -> Result<Value> {
    let queue = Queue::open()?;
    let _control = queue.control()?;
    let job = queue.read(id)?;
    if !matches!(
        job.state,
        State::Completed | State::Failed | State::Cancelled
    ) {
        bail!("Clean requires a completed, failed or cancelled job");
    }
    let _render = queue
        .render_lock(&job)?
        .context("The renderer is still active")?;
    let dir = queue.job_dir(id)?;
    if delete {
        fs::remove_dir_all(&dir)?;
        sync_dir(&queue.root)?;
    }
    Ok(json!({"id":id, "directory":dir, "outputs":job.outputs, "deleted":delete}))
}

pub fn cancel(id: &str) -> Result<Value> {
    let queue = Queue::open()?;
    let _control = queue.control()?;
    queue.repair_if_idle()?;
    let mut job = queue.read(id)?;
    match job.state {
        State::Queued => {
            job.finish(State::Cancelled, None);
            queue.save(&job)?;
        }
        State::Running => {
            let marker = cancel_marker(&queue.job_dir(id)?, job.attempt);
            write_json(&marker, &true)?;
            job.state = State::Cancelling;
            job.updated_at = now();
            queue.save(&job)?;
        }
        State::Interrupted => {
            let Some(_lease) = queue.render_lock(&job)? else {
                bail!("Job {id} still owns a live render process after worker interruption");
            };
            job.finish(State::Cancelled, None);
            queue.save(&job)?;
        }
        _ => {}
    }
    queue.view(&job, true)
}

pub fn resume() -> Result<Value> {
    let queue = Queue::open()?;
    let _control = queue.control()?;
    queue.repair_if_idle()?;
    let mut requeued = Vec::new();
    let mut blocked = Vec::new();
    let mut queued = 0;
    for mut job in queue.jobs()? {
        if job.state == State::Interrupted {
            let Some(_lease) = queue.render_lock(&job)? else {
                blocked.push(job.id);
                continue;
            };
            if cancel_marker(&queue.job_dir(&job.id)?, job.attempt).try_exists()? {
                job.finish(State::Cancelled, None);
                queue.save(&job)?;
                continue;
            }
            job.state = State::Queued;
            job.error = None;
            job.started_at = None;
            job.finished_at = None;
            job.updated_at = now();
            queue.save(&job)?;
            requeued.push(job.id);
            queued += 1;
        } else if job.state == State::Queued {
            queued += 1;
        }
    }
    let worker_started = queued > 0 && queue.ensure_worker()?;
    Ok(json!({
        "requeued": requeued,
        "blocked": blocked,
        "queued": queued,
        "worker_started": worker_started,
    }))
}

pub fn worker() -> Result<()> {
    let queue = Queue::open()?;
    // A submitting process probes this lock briefly during startup. Blocking
    // prevents that probe from causing the newly spawned worker to exit.
    let slot = private_file(&queue.root.join("worker.lock"))?;
    FileExt::lock_exclusive(&slot)?;
    {
        let _control = queue.control()?;
        queue.repair_interrupted()?;
    }
    loop {
        let control = queue.control()?;
        let mut jobs = queue.jobs()?;
        let Some(index) = jobs.iter().position(|job| job.state == State::Queued) else {
            // Release the worker slot while still holding control. A submit
            // racing this exit will either see our queued work or start a worker.
            drop(slot);
            drop(control);
            return Ok(());
        };
        // An orphan render keeps its per-job lease through exec. Do not run any
        // other render until that process has exited.
        let mut orphan_active = false;
        for other in &jobs {
            if other.attempt > 0 && queue.render_lock(other)?.is_none() {
                orphan_active = true;
                break;
            }
        }
        if orphan_active {
            drop(control);
            thread::sleep(Duration::from_millis(500));
            continue;
        }
        let mut job = jobs.remove(index);
        let lease = queue
            .render_lock(&job)?
            .context("Job render lease unavailable")?;
        let dir = queue.job_dir(&job.id)?;
        claim(&queue, &mut job, &dir)?;
        drop(control);
        let result = run_render(&dir, job.attempt, &lease);
        let _control = queue.control()?;
        job = queue.read(&job.id)?;
        let cancelled = cancel_marker(&dir, job.attempt).try_exists()?;
        match result {
            _ if cancelled => job.finish(State::Cancelled, None),
            Ok(status) if status.success() => {
                match output_files(&attempt_output(&dir, job.attempt), &job.kind) {
                    Ok(outputs) if !outputs.is_empty() => {
                        job.outputs = outputs;
                        job.finish(State::Completed, None);
                    }
                    _ => job.finish(
                        State::Failed,
                        Some("Render produced no readable output files".into()),
                    ),
                }
            }
            Ok(status) => job.finish(State::Failed, Some(format!("Render exited with {status}"))),
            Err(_) => job.finish(
                State::Failed,
                Some("Could not run render; see job log".into()),
            ),
        }
        queue.save(&job)?;
        drop(lease);
    }
}

fn claim(queue: &Queue, job: &mut Job, dir: &Path) -> Result<()> {
    loop {
        job.attempt = job
            .attempt
            .checked_add(1)
            .context("Job attempt count exhausted")?;
        if !attempt_output(dir, job.attempt).try_exists()?
            && !attempt_log(dir, job.attempt).try_exists()?
        {
            break;
        }
    }
    job.state = State::Running;
    job.started_at = Some(now());
    job.updated_at = now();
    job.finished_at = None;
    job.outputs.clear();
    job.error = None;
    queue.save(job)
}

fn run_render(dir: &Path, attempt: u32, lease: &File) -> Result<ExitStatus> {
    let mut log = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(attempt_log(dir, attempt))?;
    let result = (|| -> Result<ExitStatus> {
        let output = attempt_output(dir, attempt);
        let mut command = crate::render_command(&dir.join("input.json"), &output)?;
        command
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log.try_clone()?));
        configure_render_process(&mut command, lease);
        let mut child = command.spawn().context("Start render")?;
        wait_render(&mut child, &cancel_marker(dir, attempt))
    })();
    if let Err(error) = &result {
        let _ = writeln!(log, "Render error: {error:#}");
    }
    result
}

fn configure_render_process(command: &mut Command, lease: &File) {
    command.process_group(0);
    let fd = lease.as_raw_fd();
    // This descriptor has an exclusive flock. Retaining that open file
    // description in the child lets us detect an orphan after worker death.
    unsafe {
        command.pre_exec(move || {
            if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                return Err(io::Error::last_os_error());
            }
            libc::umask(0o077);
            Ok(())
        });
    }
}

fn signal_render(child: &Child, signal: libc::c_int) -> Result<()> {
    // The group belongs to a child that we spawned and have not yet reaped.
    // Never look up a PID from disk or signal a guessed process group.
    let pid: libc::pid_t = child.id().try_into()?;
    if unsafe { libc::kill(-pid, signal) } == -1 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error.into());
        }
    }
    Ok(())
}

fn wait_render(child: &mut Child, marker: &Path) -> Result<ExitStatus> {
    let mut term_sent = None;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if let Some(sent_at) = term_sent {
            if Instant::now().duration_since(sent_at) >= Duration::from_secs(8) {
                signal_render(child, libc::SIGKILL)?;
                return Ok(child.wait()?);
            }
        } else if marker.try_exists()? {
            signal_render(child, libc::SIGTERM)?;
            term_sent = Some(Instant::now());
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn export_name(kind: &str) -> &'static str {
    if kind == "video" {
        "render.mp4"
    } else {
        "render.wav"
    }
}

fn output_files(dir: &Path, kind: &str) -> Result<Vec<String>> {
    let file = dir.join(export_name(kind));
    let metadata = file.symlink_metadata()?;
    if !dir.symlink_metadata()?.is_dir() || !metadata.is_file() || metadata.len() == 0 {
        bail!("Missing media export");
    }
    Ok(vec![file.to_string_lossy().into_owned()])
}

fn recent_progress(log: &Path) -> Option<Value> {
    const TAIL_SIZE: u64 = 16 * 1024;
    let mut file = File::open(log).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(TAIL_SIZE)))
        .ok()?;
    let mut tail = Vec::new();
    file.take(TAIL_SIZE).read_to_end(&mut tail).ok()?;
    for line in String::from_utf8_lossy(&tail).lines().rev() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if value["type"] != "progress" && value["event"] != "progress" {
            continue;
        }
        let mut progress = serde_json::Map::new();
        for key in [
            "step",
            "total",
            "percent",
            "progress",
            "completed",
            "current",
            "elapsed_seconds",
        ] {
            if value[key].is_number() {
                progress.insert(key.to_owned(), value[key].clone());
            }
        }
        if !progress.is_empty() {
            return Some(Value::Object(progress));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_job_has_private_spec_and_no_prompt_in_view() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let queue = Queue::at(temp.path())?;
        let _control = queue.control()?;
        let job = queue.create(
            &json!({"kind":"voice","input":"private prompt"}),
            Job::new("voice".into()),
        )?;
        assert_eq!(queue.read(&job.id)?.state, State::Queued);
        assert!(
            !queue
                .view(&job, false)?
                .to_string()
                .contains("private prompt")
        );
        assert_eq!(
            fs::metadata(queue.job_dir(&job.id)?.join("input.json"))?
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(&queue.root)?.permissions().mode() & 0o777,
            0o700
        );
        assert!(queue.read("../control.lock").is_err());
        Ok(())
    }

    #[test]
    fn interrupted_attempt_keeps_outputs_and_advances_path() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let queue = Queue::at(temp.path())?;
        let _control = queue.control()?;
        let mut job = queue.create(&json!({"kind":"sound"}), Job::new("sound".into()))?;
        let dir = queue.job_dir(&job.id)?;
        claim(&queue, &mut job, &dir)?;
        assert_eq!(job.attempt, 1);
        let output = attempt_output(&dir, job.attempt);
        private_dir(&output)?;
        let file = output.join("partial.wav");
        fs::write(&file, b"partial")?;
        queue.repair_if_idle()?;
        let mut job = queue.read(&job.id)?;
        assert_eq!(job.state, State::Interrupted);
        let lease = queue.render_lock(&job)?.expect("render lease");
        assert!(queue.render_lock(&job)?.is_none());
        drop(lease);
        claim(&queue, &mut job, &dir)?;
        assert_eq!(job.attempt, 2);
        assert_eq!(fs::read(&file)?, b"partial");
        assert!(!attempt_output(&dir, job.attempt).exists());
        Ok(())
    }

    #[test]
    fn old_finder_metadata_never_appears_as_an_export() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let queue = Queue::at(temp.path())?;
        let mut job = queue.create(&json!({"kind":"video"}), Job::new("video".into()))?;
        let dir = attempt_output(&queue.job_dir(&job.id)?, 1);
        private_dir(&dir)?;
        let movie = dir.join("render.mp4");
        fs::write(&movie, b"fixture")?;
        job.attempt = 1;
        job.outputs = vec![
            dir.join(".DS_Store").display().to_string(),
            movie.display().to_string(),
        ];
        job.finish(State::Completed, None);
        queue.save(&job)?;
        let old = queue.read(&job.id)?;
        assert_eq!(queue.view(&old, true)?["outputs"], json!([movie]));
        Ok(())
    }

    #[test]
    fn progress_contains_only_latest_numeric_fields() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let log = temp.path().join("render.log");
        fs::write(
            &log,
            concat!(
                "{\"type\":\"progress\",\"step\":1,\"total\":5}\n",
                "Private prompt\n",
                "{\"type\":\"progress\",\"step\":2,\"total\":5,\"message\":\"private prompt\"}\n",
                "Incomplete line"
            ),
        )?;
        assert_eq!(recent_progress(&log), Some(json!({"step":2,"total":5})));
        Ok(())
    }

    #[test]
    fn orphaned_child_retains_lease_until_exit() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let queue = Queue::at(temp.path())?;
        let mut job = queue.create(&json!({"kind":"sound"}), Job::new("sound".into()))?;
        let dir = queue.job_dir(&job.id)?;
        claim(&queue, &mut job, &dir)?;
        let lease = queue.render_lock(&job)?.expect("render lease");
        let mut command = Command::new("/bin/sleep");
        command.arg("30");
        configure_render_process(&mut command, &lease);
        let mut child = command.spawn()?;
        drop(lease);
        queue.repair_if_idle()?;
        let job = queue.read(&job.id)?;
        let interrupted = job.state;
        let orphan = queue.view(&job, true)?["orphan_render_active"].clone();
        child.kill()?;
        child.wait()?;
        assert_eq!(interrupted, State::Interrupted);
        assert_eq!(orphan, true);
        assert!(queue.render_lock(&job)?.is_some());
        Ok(())
    }

    #[test]
    fn cancellation_signals_only_owned_child_group() -> Result<()> {
        use std::os::unix::process::ExitStatusExt;
        let temp = tempfile::tempdir()?;
        let lease = try_lock(&temp.path().join("render.lock"))?.expect("render lease");
        let marker = temp.path().join("cancel");
        write_json(&marker, &true)?;
        let mut command = Command::new("/bin/sleep");
        command.arg("30");
        configure_render_process(&mut command, &lease);
        let mut child = command.spawn()?;
        let status = wait_render(&mut child, &marker)?;
        assert_eq!(status.signal(), Some(libc::SIGTERM));
        Ok(())
    }

    #[test]
    fn cancellation_survives_interruption() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let queue = Queue::at(temp.path())?;
        let mut job = queue.create(&json!({"kind":"sound"}), Job::new("sound".into()))?;
        let dir = queue.job_dir(&job.id)?;
        claim(&queue, &mut job, &dir)?;
        let lease = queue.render_lock(&job)?.expect("render lease");
        write_json(&cancel_marker(&dir, job.attempt), &true)?;
        queue.repair_if_idle()?;
        assert_eq!(queue.read(&job.id)?.state, State::Interrupted);
        drop(lease);
        queue.repair_if_idle()?;
        assert_eq!(queue.read(&job.id)?.state, State::Cancelled);
        Ok(())
    }
}
