"""Exercise the CLI queue against a fake renderer. No server or models are used.

Usage: python3 tests/queue_smoke.py /path/to/mlx-serve-tools
"""

from concurrent.futures import ThreadPoolExecutor
import wave
import fcntl
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


FAKE_NODE = '''#!/usr/bin/env python3
import wave
import fcntl
import json
import os
from pathlib import Path
import sys
import time

spec_path, output_dir = map(Path, sys.argv[-2:])
spec = json.loads(spec_path.read_text())
with open(Path(os.environ["MLX_TOOLS_HOME"]) / "fake-render.lock", "a") as guard:
    # Fail immediately if the queue runs multiple render processes at once.
    fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
    output_dir.mkdir()
    # Users can open the folder in Finder before the job completes.
    (output_dir / ".DS_Store").write_bytes(b"metadata")
    if spec["input"] == "metadata only":
        sys.exit(0)
    print(json.dumps({"type": "progress", "step": 1, "total": 2}), flush=True)
    time.sleep(4 if spec["input"] == "hold render" else 0.2)
    root = Path(os.environ["MLX_TOOLS_HOME"])
    if spec["input"] == "simulate lost worker" and not (root / "orphan").exists():
        import signal, subprocess
        parent = os.getppid()
        command = subprocess.check_output(["ps", "-p", str(parent), "-o", "command="], text=True).strip()
        if parent <= 1 or command != os.environ["TEST_WORKER"] + " worker":
            raise RuntimeError("Refusing to interrupt an unrecognised process")
        (output_dir / "unfinished").write_text("partial")
        os.kill(parent, signal.SIGKILL)
        (root / "orphan").touch()
        for _ in range(150):
            if (root / "release").exists():
                break
            time.sleep(0.1)
        sys.exit(1)
    if spec["kind"] == "video":
        (output_dir / "render.mp4").write_bytes(b"simulated renderer output")
        sys.exit(0)
    with wave.open(str(output_dir / "render.wav"), "wb") as audio:
        audio.setparams((1, 2, 24000, 0, "NONE", "PCM"))
        audio.writeframes(b"\\x00\\x00" * 48000)
'''


def wait_until(get_value, condition, timeout=12):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = get_value()
        if condition(value):
            return value
        time.sleep(0.05)
    raise AssertionError(f"Timed out waiting for queue state: {value}")


def smoke_test(executable, home):
    fake_node = home / "fake-node"
    fake_node.write_text(FAKE_NODE)
    fake_node.chmod(0o700)
    env = {**os.environ, "MLX_TOOLS_HOME": str(home), "MLX_TOOLS_NODE": str(fake_node), "TEST_WORKER": str(executable)}

    def cli(*args):
        process = subprocess.run(
            [str(executable), *args], env=env, capture_output=True, text=True, timeout=10,
        )
        assert process.returncode == 0, process.stderr
        return json.loads(process.stdout)

    def wait_finished(ids):
        terminal = {"completed", "failed", "cancelled", "interrupted"}
        return wait_until(
            lambda: {job["id"]: job for job in cli("jobs") if job["id"] in ids},
            lambda jobs: len(jobs) == len(ids) and all(
                job["state"] in terminal for job in jobs.values()
            ),
        )

    def worker_idle():
        lock_path = home / "queue" / "worker.lock"
        if not lock_path.exists():
            return True
        with lock_path.open("r+") as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return False
            return True

    try:
        with ThreadPoolExecutor(max_workers=6) as pool:
            jobs = list(pool.map(lambda i: cli("submit", "voice", f"private prompt {i}"), range(6)))
        ids = {job["id"] for job in jobs}
        assert len(ids) == 6
        completed = wait_finished(ids)
        assert all(job["state"] == "completed" for job in completed.values()), completed
        assert "private prompt" not in json.dumps(cli("jobs"))
        for job in completed.values():
            [output] = job["outputs"]
            path = Path(output)
            assert path.is_absolute() and path.is_relative_to(home.resolve())
            with wave.open(str(path)) as audio:
                assert audio.getnframes() == 2 * audio.getframerate()
        wait_until(worker_idle, bool)

        source = next(iter(ids))
        original = Path(completed[source]["outputs"][0]).read_bytes()
        ref = cli("save-voice", "harbour", source)
        assert cli("voices") == {"names": ["harbour"]}
        assert Path(ref["path"]).stat().st_mode & 0o777 == 0o600
        for name in ("harbour", "../escape", "Capital"):
            duplicate = subprocess.run(
                [str(executable), "save-voice", name, source], env=env, capture_output=True, timeout=10
            )
            assert duplicate.returncode != 0
        cli("clean", source, "--delete")
        assert Path(ref["path"]).read_bytes() == original
        reused = cli("submit", "voice", "A new script", "--reference", "harbour")
        assert reused["settings"]["reference"] == "harbour"
        assert wait_finished({reused["id"]})[reused["id"]]["state"] == "completed"
        wait_until(worker_idle, bool)

        # Exercise the public example and follow the same group across CLI processes.
        example = Path(__file__).resolve().parents[1] / "examples" / "first-light.json"
        manifest = json.loads(example.read_text())
        batch = cli("generate", example)
        ids = [job["id"] for job in batch["jobs"]]
        assert len(set(ids)) == 5
        wait_finished(set(ids))
        wait_until(worker_idle, bool)
        rows = cli("jobs", "--batch", batch["batch_id"])["jobs"]
        expected = manifest["shots"] + manifest["narration"] + manifest["sounds"]
        assert [row["name"] for row in rows] == [part["name"] for part in expected]
        assert [row["id"] for row in rows] == ids
        for row, part in zip(rows, expected):
            assert row["state"] == "completed" and Path(row["outputs"][0]).is_file()
            spec = json.loads(Path(row["input_path"]).read_text())
            assert spec["input"] == part.get("prompt", part.get("text"))
            assert spec["input"] not in json.dumps(rows)
            for key in ("seed", "quality", "seconds"):
                if key in part:
                    assert spec[key] == part[key]
        narration = json.loads(Path(rows[2]["input_path"]).read_text())
        assert narration["voice"] == "design"
        assert narration["instructions"] == manifest["narration"][0]["direction"]
        assert narration["instructions"] not in json.dumps(rows)

        missing = cli("submit", "voice", "metadata only")["id"]
        failed = wait_finished({missing})[missing]
        assert failed["state"] == "failed" and not failed["outputs"], failed
        wait_until(worker_idle, bool)

        # A submit after idle must wake up a new worker, which can then be
        # cancelled while a following queued job is cancelled independently.
        active = cli("submit", "voice", "hold render")["id"]
        running = wait_until(
            lambda: cli("jobs", active),
            lambda job: job["state"] == "running" and "progress" in job,
        )
        assert running["progress"] == {"step": 1, "total": 2}, running
        queued = cli("submit", "voice", "cancelled before render")["id"]
        for bad_id in (queued, active, "../queue"):
            refusal = subprocess.run(
                [str(executable), "clean", bad_id, "--delete"], env=env, capture_output=True, timeout=10
            )
            assert refusal.returncode != 0
        assert cli("cancel", queued)["state"] == "cancelled"
        assert cli("cancel", active)["state"] == "cancelling"
        finished = wait_finished({active, queued})
        assert all(job["state"] == "cancelled" for job in finished.values()), finished
        assert cli("jobs", queued)["attempt"] == 0
        assert not (home / "queue" / queued / "output").exists()
        wait_until(worker_idle, bool)

        # Preview keeps all data. Deletion must never follow links out of the job.
        folder = home / "queue" / queued
        (folder / "external").symlink_to(fake_node)
        assert cli("clean", queued)["deleted"] is False and folder.exists()
        assert cli("clean", queued, "--delete")["deleted"] is True
        assert fake_node.is_file() and not folder.exists()
        assert cli("jobs", active)["state"] == "cancelled"

        # The test renderer stops its own verified test worker, then stays alive.
        interrupted = cli("submit", "voice", "simulate lost worker")["id"]
        wait_until((home / "orphan").exists, bool)
        try:
            abandoned = cli("jobs", interrupted)
            assert abandoned["state"] == "interrupted", abandoned
            assert interrupted in cli("resume")["blocked"]
        finally:
            (home / "release").touch()
        wait_until(lambda: cli("jobs", interrupted), lambda job: not job["orphan_render_active"])
        assert interrupted in cli("resume")["requeued"]
        retried = wait_finished({interrupted})[interrupted]
        assert retried["state"] == "completed", retried
        assert retried["attempt"] == 2
        assert (Path(abandoned["output_dir"]) / "unfinished").read_text() == "partial"
        assert Path(retried["outputs"][0]).is_file()
        wait_until(worker_idle, bool)

        # Repeated submissions around worker exit must not lose wakeups.
        for i in range(3):
            identifier = cli("submit", "sound", f"another prompt {i}")["id"]
            assert wait_finished({identifier})[identifier]["state"] == "completed"
        wait_until(worker_idle, bool)
    finally:
        # Keep the isolated temp directory until any fake worker has drained.
        for job in cli("jobs"):
            if job["state"] in {"queued", "running", "cancelling"}:
                cli("cancel", job["id"])
        wait_until(worker_idle, bool)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    executable = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="mlx-tools-queue-smoke-") as directory:
        smoke_test(executable, Path(directory))
    print("Queue smoke test passed")


if __name__ == "__main__":
    main()
