"""Run the published recipe against the real MCP queue and an offline renderer."""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from queue_smoke import FAKE_NODE

EXAMPLE = Path(__file__).resolve().parents[1] / "examples" / "everyones-got-an-opinion"
MODELS = [
    "ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve",
    "ddalcu/LTX-2.5-MLX-Serve-8bit",
    "mlx-community/Qwen3-TTS-12Hz-1.7B-Base-8bit",
    "mlx-community/Qwen3-TTS-12Hz-1.7B-VoiceDesign-8bit",
]


def check(root, binary):
    (root / "mlx-serve-tools").symlink_to(binary)
    renderer = root / "renderer"
    renderer.write_text(
        "#!/usr/bin/env python3\nimport sys, os\n"
        "if sys.argv[-1] == 'status':\n"
        "    print(os.environ['TEST_STATUS'])\n"
        "    sys.exit(0)\n" + FAKE_NODE
    )
    renderer.chmod(0o700)
    env = dict(
        os.environ,
        MLX_TOOLS_HOME=str(root),
        MLX_TOOLS_NODE=str(renderer),
        PATH=str(root) + os.pathsep + os.environ["PATH"],
    )
    takes = root / "new takes"

    def run(*args, models=MODELS, success=True, busy=False):
        env["TEST_STATUS"] = json.dumps(
            {
                "online": True,
                "rendererReady": True,
                "models": [
                    {"id": m, "state": "unloaded", "loaded": busy} for m in models
                ],
            }
        )
        result = subprocess.run(
            [sys.executable, str(EXAMPLE / "replay.py"), str(takes), *args],
            env=env,
            check=False,
            capture_output=True,
            text=True,
            timeout=45,
        )
        assert (result.returncode == 0) == success, (result.stdout, result.stderr)
        return result.stderr

    def jobs():
        return json.loads(subprocess.check_output([binary, "jobs"], env=env))

    # A fresh user can audition the voice before downloading the larger models.
    assert "--create-rose" in run(success=False)
    assert MODELS[1] in run("--create-rose", models=MODELS[2:], success=False)
    assert "idle" in run("--create-rose", busy=True, success=False)
    assert not jobs()
    run("--voice-only", "--create-rose", models=MODELS[2:])
    narration = takes / "Rose-Dave.wav"
    assert narration.read_bytes().startswith(b"RIFF")
    guide = (root / "voices/rose.wav").read_bytes()
    assert len(jobs()) == 2

    run(models=MODELS[:3])
    finished = jobs()
    assert len(finished) == 16 and all(j["state"] == "completed" for j in finished)
    assert (root / "voices/rose.wav").read_bytes() == guide
    assert {p.stem for p in takes.glob("*.mp4")} == {
        "Home",
        "Dad",
        "Salon",
        "Phone",
        "Striped",
    }
    assert {p.stem for p in takes.glob("*.wav")} == {
        "Rose-Dave",
        "Groove",
        "Keys",
        "Snips",
        "Scratch",
        "Bark",
        "Ring",
        "Boom",
        "Swish",
        "Stamp",
    }
    # A restart can restore missing copies without paying for another inference.
    narration.unlink()
    run()
    assert narration.read_bytes().startswith(b"RIFF")
    assert {j["id"] for j in jobs()} == {j["id"] for j in finished}


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        check(Path(directory), Path(sys.argv[1]).resolve(strict=True))
    print("Advert replay smoke test passed")
