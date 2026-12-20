"""Exercise the CLI queue against a fake renderer. No server or models are used.

Usage: python3 tests/queue_smoke.py /path/to/mlx-serve-tools
"""

from concurrent.futures import ThreadPoolExecutor
import fcntl
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


FAKE_NODE = '''#!/usr/bin/env python3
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
    print(json.dumps({"type": "progress", "step": 1, "total": 2}), flush=True)
    time.sleep(4 if spec["input"] == "hold render" else 0.2)
    (output_dir / "test.wav").write_bytes(b"fake media only")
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
    env = {**os.environ, "MLX_TOOLS_HOME": str(home), "MLX_TOOLS_NODE": str(fake_node)}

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
            assert path.read_bytes() == b"fake media only"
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
