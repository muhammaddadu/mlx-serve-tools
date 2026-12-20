"""Replay the published takes through a local mlx-serve-tools MCP server."""

import argparse
import json
import shutil
import subprocess
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE = "mlx-community/Qwen3-TTS-12Hz-1.7B-Base-8bit"
DESIGN = "mlx-community/Qwen3-TTS-12Hz-1.7B-VoiceDesign-8bit"
SOUND = "ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve"
VIDEO = "ddalcu/LTX-2.5-MLX-Serve-8bit"


class Client:
    def __init__(self, server):
        self.server = server
        self.seq = 0
        self.rpc(
            "initialize",
            {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "opinion-example", "version": "1"},
            },
        )
        self.rpc("notifications/initialized", {}, notify=True)

    def rpc(self, method, params, notify=False):
        self.seq += 1
        message = {"jsonrpc": "2.0", "method": method, "params": params}
        if not notify:
            message["id"] = self.seq
        print(json.dumps(message), file=self.server.stdin, flush=True)
        if notify:
            return
        for line in self.server.stdout:
            reply = json.loads(line)
            if "id" not in reply:  # server notification
                continue
            if reply["id"] != self.seq or "error" in reply:
                raise SystemExit(f"MCP error: {reply}")
            return reply["result"]
        raise SystemExit("MCP server disconnected")

    def call(self, name, arguments=None):
        result = self.rpc("tools/call", {"name": name, "arguments": arguments or {}})
        if result.get("isError"):
            raise SystemExit(result["content"][0]["text"])
        if "structuredContent" in result:
            return result["structuredContent"]
        return json.loads(result["content"][0]["text"])


def generate(client, request, receipt):
    """Keep the ID before waiting so a restart can follow the same jobs."""
    key = "id" if request["name"] == "mlx_submit" else "batch_id"
    if receipt.exists():
        saved = json.loads(receipt.read_text())
        if saved["request"] != request:
            raise SystemExit("Recipe changed. Use a fresh takes directory.")
        identifier = saved[key]
    else:
        models = client.call("mlx_status")["models"]
        if any(
            m.get("loaded") or m["state"] in ("loading", "ready", "unloading")
            for m in models
        ):
            raise SystemExit("Wait for MLX-Serve to be idle, then rerun this command.")
        identifier = client.call(**request)[key]
        temp = receipt.with_suffix(".tmp")
        temp.write_text(json.dumps({"request": request, key: identifier}))
        temp.replace(receipt)
    print(f"Following {key} {identifier}", flush=True)
    while True:
        result = client.call("mlx_jobs", {key: identifier})
        jobs = result["jobs"] if key == "batch_id" else [result]
        for job in jobs:
            if job["state"] in ("failed", "cancelled", "interrupted"):
                raise SystemExit(
                    f"{job['id']} {job['state']}: {job.get('error') or 'check mlx_jobs'}"
                )
        if all(j["state"] == "completed" for j in jobs):
            return jobs
        time.sleep(1)


def replay(client, args):
    status = client.call("mlx_status")
    if not status["online"] or not status["rendererReady"]:
        raise SystemExit("Check mlx-serve-tools status and start MLX-Serve.")
    create = "rose" not in client.call("mlx_voices")["names"]
    if create and not args.create_rose:
        raise SystemExit(
            "No saved rose. Add --create-rose to make the synthetic guide."
        )
    needed = {BASE} if args.voice_only else {BASE, SOUND, VIDEO}
    if create:
        needed.add(DESIGN)
    missing = needed - {m["id"] for m in status["models"] if m["state"] != "remote"}
    if missing:
        raise SystemExit("Install in MLX-Serve: " + ", ".join(sorted(missing)))

    out = args.takes
    out.mkdir(parents=True, exist_ok=True)
    if create:
        guide = json.loads((HERE / "rose.json").read_text())
        (job,) = generate(client, guide, out / "guide.json")
        client.call("mlx_save_voice", {"id": job["id"], "name": "rose"})

    for index, request in enumerate(json.loads((HERE / "calls.json").read_text()), 1):
        group, items = next(iter(request["arguments"].items()))
        if args.voice_only and group != "narration":
            continue
        names = [item["name"] for item in items]
        suffix = ".mp4" if group == "shots" else ".wav"
        if any(not name.replace("-", "").isalnum() for name in names):
            raise SystemExit("Use letters, digits and hyphens in take names.")
        print(", ".join(names), flush=True)
        receipt = out / f"batch-{index}.json"
        if not receipt.exists() and any((out / (n + suffix)).exists() for n in names):
            raise SystemExit("Untracked takes found. Use a fresh takes directory.")
        jobs = generate(client, request, receipt)
        if [job["name"] for job in jobs] != names:
            raise SystemExit("Unexpected takes in batch. Check mlx_jobs.")
        for job in jobs:
            dest = out / (job["name"] + suffix)
            if not dest.exists():
                tmp = dest.with_suffix(".part")
                shutil.copyfile(job["outputs"][0], tmp)
                tmp.replace(dest)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("takes", type=Path, help="directory for media and job receipts")
    parser.add_argument(
        "--create-rose", action="store_true", help="save Rose if missing"
    )
    parser.add_argument(
        "--voice-only", action="store_true", help="try the narration first"
    )
    options = parser.parse_args()
    with subprocess.Popen(
        ["mlx-serve-tools", "mcp"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    ) as server:
        replay(Client(server), options)
