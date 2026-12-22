use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

mod batch;
mod mcp;
mod queue;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Show server availability and resident models without loading anything.
    Status,
    /// List names of reusable synthetic voices.
    Voices,
    /// Save a finished voice job as a reusable reference. Never overwrites a name.
    SaveVoice { name: String, id: String },
    /// Release one model by its exact ID, only if idle.
    Unload { model: String },
    /// Queue one render. Use --instructions for expressive Qwen speech.
    Submit {
        #[command(flatten)]
        job: Job,
    },
    /// Queue named shots, narration, sound effects and music from a JSON file.
    Generate { manifest: PathBuf },
    /// List jobs, inspect one ID or follow a whole batch.
    Jobs {
        id: Option<String>,
        #[arg(long, conflicts_with = "id")]
        batch: Option<String>,
    },
    /// Preview removal of a finished job, including all of its outputs.
    Clean {
        id: String,
        /// Permanently delete the job folder. Without this flag, only preview.
        #[arg(long)]
        delete: bool,
    },
    /// Cancel a queued or active job by its ID.
    Cancel { id: String },
    /// Resume pending and interrupted work after a restart.
    Resume,
    /// Serve MCP on stdin/stdout. No network listener.
    Mcp,
    #[command(hide = true)]
    Worker,
}

#[derive(Debug, Default, Serialize, Deserialize, clap::Args)]
#[serde(deny_unknown_fields)]
struct Job {
    #[arg(value_parser=["voice","sound","music","video"])]
    kind: String,
    /// Narration text, music style, sound description or shot prompt.
    input: String,
    #[arg(long, value_parser=["emma","george","cove","ryan","serena","vivian","aiden","design"])]
    voice: Option<String>,
    /// Name from voices. Uses Qwen Base with the saved synthetic guide.
    #[arg(long)]
    reference: Option<String>,
    #[arg(long)]
    instructions: Option<String>,
    #[arg(long,value_parser=["preview","standard","hd"])]
    quality: Option<String>,
    /// Sound effects take 1–30 seconds. Music takes 5–600 seconds.
    #[arg(long)]
    seconds: Option<u32>,
    /// Sung lyrics for music. Omit for an instrumental.
    #[arg(long)]
    lyrics: Option<String>,
    #[arg(long)]
    seed: Option<u32>,
}

impl Job {
    fn validate(&self) -> Result<()> {
        let limit = if self.kind == "voice" { 1500 } else { 4000 };
        ensure!(
            !self.input.trim().is_empty() && self.input.chars().count() <= limit,
            "input must contain 1 to {limit} characters"
        );
        if let Some(name) = &self.reference {
            ensure!(
                self.kind == "voice" && self.voice.is_none() && self.instructions.is_none(),
                "reference is exclusive to voice jobs without voice or instructions"
            );
            queue::check_voice_name(name)?;
        }
        if self.kind != "voice" {
            ensure!(
                self.voice.is_none() && self.instructions.is_none(),
                "voice and instructions are only for speech"
            );
        }
        if !matches!(self.kind.as_str(), "sound" | "music") {
            ensure!(self.seconds.is_none(), "seconds is only for sound or music");
        }
        if let Some(lyrics) = &self.lyrics {
            ensure!(self.kind == "music", "lyrics are only for music");
            ensure!(
                !lyrics.trim().is_empty() && lyrics.chars().count() <= 10000,
                "lyrics must contain 1 to 10000 characters, or omit them for an instrumental"
            );
        }
        if self.kind != "video" {
            ensure!(self.quality.is_none(), "quality is only for video");
        }
        match self.kind.as_str() {
            "voice" => {
                if let Some(style) = &self.instructions {
                    ensure!(
                        !style.trim().is_empty() && style.chars().count() <= 1000,
                        "instructions must contain 1 to 1000 characters"
                    );
                }
                match self.voice.as_deref().unwrap_or("emma") {
                    "emma" | "george" | "cove" => ensure!(
                        self.instructions.is_none(),
                        "Kokoro voices do not support instructions. Choose design or a named Qwen voice."
                    ),
                    "design" => ensure!(
                        self.instructions.is_some(),
                        "design needs voice instructions"
                    ),
                    "ryan" | "serena" | "vivian" | "aiden" => (),
                    _ => bail!("Choose emma, george, cove, ryan, serena, vivian, aiden or design"),
                }
            }
            "music" => ensure!(
                self.seconds.is_none_or(|n| (5..=600).contains(&n)),
                "music seconds must be 5 to 600"
            ),
            "sound" => ensure!(
                (1..=30).contains(&self.seconds.unwrap_or(5)),
                "seconds must be 1 to 30"
            ),
            "video" => ensure!(
                matches!(
                    self.quality.as_deref(),
                    None | Some("preview" | "standard" | "hd")
                ),
                "quality must be preview, standard or hd"
            ),
            _ => bail!("kind must be voice, sound, music or video"),
        }
        Ok(())
    }
}

fn node() -> Result<PathBuf> {
    if let Some(path) = env::var_os("MLX_TOOLS_NODE") {
        let path = PathBuf::from(path);
        ensure!(
            path.is_absolute() && path.is_file(),
            "MLX_TOOLS_NODE must be an absolute path to node"
        );
        return Ok(path);
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
        .map(|p| p.join("node"))
        .find(|p| p.is_file())
        .context("Install Node 22+ and add it to PATH or set MLX_TOOLS_NODE")
}

fn renderer() -> Result<Command> {
    let mut cmd = Command::new(node()?);
    cmd.env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .args([
            "--input-type=module",
            "-e",
            concat!(
                include_str!("render.mjs"),
                "\nawait main(process.argv.slice(1));"
            ),
            "--",
        ]);
    Ok(cmd)
}

fn render_command(spec_path: &Path, output_dir: &Path) -> Result<Command> {
    let mut cmd = renderer()?;
    cmd.arg(spec_path).arg(output_dir);
    Ok(cmd)
}

fn status() -> Result<Value> {
    let out = renderer()?
        .arg("status")
        .output()
        .context("starting media helper")?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn unload(model: &str) -> Result<Value> {
    ensure!(
        !model.trim().is_empty() && model.len() <= 512,
        "Provide an exact model ID from status"
    );
    let out = renderer()?
        .args(["unload", model])
        .output()
        .context("starting media helper")?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn submit(spec: Value) -> Result<Value> {
    let job: Job = serde_json::from_value(spec).context("invalid job fields")?;
    job.validate()?;
    node()?;
    queue::submit(job)
}

fn main() -> Result<()> {
    let result = match Cli::parse().action {
        Action::Voices => queue::voices()?,
        Action::SaveVoice { name, id } => queue::save_voice(&name, &id)?,
        Action::Status => status()?,
        Action::Unload { model } => unload(&model)?,
        Action::Submit { job } => submit(serde_json::to_value(job)?)?,
        Action::Generate { manifest } => {
            let batch: batch::Batch = serde_json::from_reader(std::fs::File::open(manifest)?)?;
            batch.generate()?
        }
        Action::Jobs { id, batch } => queue::lookup(id, batch)?,
        Action::Cancel { id } => queue::cancel(&id)?,
        Action::Clean { id, delete } => queue::clean(&id, delete)?,
        Action::Resume => queue::resume()?,
        Action::Worker => return queue::worker(),
        Action::Mcp => {
            return tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?
                .block_on(mcp::serve());
        }
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn valid(v: Value) -> bool {
        serde_json::from_value::<Job>(v).is_ok_and(|job| job.validate().is_ok())
    }
    #[test]
    fn accepted() {
        assert!(valid(json!({"kind":"voice","input":"Good morning."})));
        assert!(valid(
            json!({"kind":"voice","voice":"design","input":"Hush.","instructions":"Whisper gently."})
        ));
        assert!(valid(
            json!({"kind":"video","quality":"hd","input":"Sea spray"})
        ));
        assert!(valid(json!({"kind":"sound","input":"ocean","seconds":30})));
    }
    #[test]
    fn music_options_are_specific_to_music() {
        for seconds in [5, 600] {
            assert!(valid(
                json!({"kind":"music","input":"Jazz","seconds":seconds})
            ));
        }
        for bad in [
            json!({"kind":"music","input":"Jazz","seconds":4}),
            json!({"kind":"music","input":"Jazz","voice":"emma"}),
            json!({"kind":"music","input":"Jazz","reference":"rose"}),
            json!({"kind":"music","input":"Jazz","lyrics":"a".repeat(10001)}),
            json!({"kind":"sound","input":"Foley","lyrics":"Hello"}),
            json!({"kind":"voice","input":"Hello","lyrics":"Hello"}),
        ] {
            assert!(!valid(bad));
        }
    }

    #[test]
    fn rejected() {
        assert!(valid(
            json!({"kind":"voice","reference":"brand-01","input":"Good morning."})
        ));
        for bad in [
            json!({"kind":"voice","reference":"../bad","input":"x"}),
            json!({"kind":"voice","reference":"demo","voice":"emma","input":"x"}),
            json!({"kind":"video","reference":"demo","input":"x"}),
            json!({"kind":"sound","input":" "}),
            json!({"kind":"video","input":"x","quality":"4k"}),
            json!({"kind":"voice","input":"x","instructions":"playful"}),
            json!({"kind":"voice","voice":"design","input":"x"}),
            json!({"kind":"voice","input":"x","voice":"../test"}),
            json!({"kind":"sound","input":"x","seconds":31}),
            json!({"kind":"sound","input":"x","path":"outside"}),
            json!({"kind":"video","input":"x","seconds":2}),
        ] {
            assert!(!valid(bad));
        }
    }
}
