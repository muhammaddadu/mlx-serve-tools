"""Opt-in test on a real, idle MLX-Serve Mac. Run with the installed CLI path.

Creates two short synthetic WAVs using Kokoro and Qwen Base. The private
test queue and saved reference are deleted when the test finishes.
"""
import json
import os
from pathlib import Path
from queue import Queue
import subprocess
import sys
import tempfile
import threading
import time
import wave

from mcp_smoke import request, send


def run(binary, home):
    env = {**os.environ, "MLX_TOOLS_HOME": home}

    def cli(*args):
        return json.loads(subprocess.check_output([binary, *args], env=env, timeout=30))

    def idle():
        status = cli("status")
        assert status["online"] and status["rendererReady"], status
        assert all(not row["loaded"] and row["state"] not in {"loading", "ready", "unloading"}
                   for row in status["models"]), "A model is resident"
        return {row["id"] for row in status["models"] if row["state"] != "remote"}

    assert {"ddalcu/Kokoro-82M-MLX-Serve", "mlx-community/Qwen3-TTS-12Hz-1.7B-Base-8bit"} <= idle()
    process = subprocess.Popen([binary, "mcp"], env=env, text=True,
                               stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    replies = Queue()

    def reader():
        for line in process.stdout:
            replies.put(line)
        replies.put(None)

    threading.Thread(target=reader, daemon=True).start()
    index = 1

    def call(tool, **args):
        nonlocal index
        index += 1
        result = request(process, replies, index, "tools/call",
                         {"name": "mlx_" + tool, "arguments": args})["result"]
        assert not result.get("isError"), result
        return result.get("structuredContent") or json.loads(result["content"][0]["text"])

    def wait(identifier):
        deadline = time.monotonic() + 150
        while time.monotonic() < deadline:
            job = cli("jobs", identifier)
            if job["state"] == "completed":
                idle()
                path = Path(job["outputs"][0])
                assert path.resolve().is_relative_to(Path(home).resolve())
                with wave.open(str(path)) as audio:
                    duration = audio.getnframes() / audio.getframerate()
                assert 1 < duration < 30, duration
                subprocess.run(["ffmpeg", "-v", "error", "-xerror", "-i", str(path), "-f", "null", "-"],
                               check=True, timeout=15)
                print("Decoded", round(duration, 2), "seconds and verified idle release")
                return path.read_bytes()
            assert job["state"] in {"queued", "running"}, job
            time.sleep(0.4)
        cli("cancel", identifier)
        raise TimeoutError(identifier)

    try:
        request(process, replies, 1, "initialize", {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "live-voice", "version": "1"},
        })
        send(process, {"jsonrpc": "2.0", "method": "notifications/initialized"})
        source = call("submit", kind="voice", voice="emma",
                      input="The first train leaves at half past five. We should have time for tea.")["id"]
        guide = wait(source)
        saved = call("save_voice", name="harbour", id=source)
        assert saved["name"] == "harbour"
        saved_path = Path(saved["path"])
        assert saved_path.resolve().is_relative_to(Path(home).resolve())
        assert saved_path.read_bytes() == guide
        index += 1
        duplicate = request(process, replies, index, "tools/call", {
            "name": "mlx_save_voice", "arguments": {"id": source, "name": "harbour"}
        })
        assert duplicate["result"].get("isError") and saved_path.read_bytes() == guide
        cli("clean", source, "--delete")
        assert "harbour" in call("voices")["names"]
        batch = call("generate", narration=[{
            "name": "Second take", "reference": "harbour",
            "text": "Cold water, warm hands. And a fresh cup of coffee.",
        }])
        [take] = call("jobs", batch_id=batch["batch_id"])["jobs"]
        assert take["settings"]["reference"] == "harbour"
        assert take["name"] == "Second take"
        result = take["id"]
    finally:
        process.stdin.close()
        assert process.wait(timeout=10) == 0
    # Closing the MCP client must leave the accepted job running.
    assert wait(result) != guide, "The generator returned the original guide"
    print("Live voice round trip passed")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    with tempfile.TemporaryDirectory(prefix="mlx-live-") as directory:
        run(str(Path(sys.argv[1]).resolve(strict=True)), directory)
