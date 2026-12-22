"""Exercise the built CLI's MCP stdio transport with an isolated renderer.

Usage: python3 tests/mcp_smoke.py /path/to/mlx-serve-tools
"""

import json
import os
from pathlib import Path
from queue import Empty, Queue
from eval_fixture import populate
from queue_smoke import FAKE_NODE, wait_until
import subprocess
import sys
import tempfile
import threading


def send(process, message):
    process.stdin.write(json.dumps(message) + "\n")
    process.stdin.flush()


def request(process, replies, identifier, method, params):
    send(process, {
        "jsonrpc": "2.0",
        "id": identifier,
        "method": method,
        "params": params,
    })
    try:
        line = replies.get(timeout=30)
    except Empty:
        raise AssertionError(f"MCP server timed out responding to {method}") from None
    assert line, f"MCP server closed stdout while handling {method}"
    response = json.loads(line)
    assert response.get("jsonrpc") == "2.0", response
    assert response.get("id") == identifier, response
    return response


def assert_error(response):
    assert "error" in response or response.get("result", {}).get("isError") is True, response


def smoke_test(process, replies, home):
    initialization = request(process, replies, 1, "initialize", {
        "protocolVersion": "2025-11-25",
        "capabilities": {},
        "clientInfo": {"name": "mlx-tools-smoke-test", "version": "1.0"},
    })["result"]
    assert initialization["protocolVersion"] == "2025-11-25", initialization
    assert "tools" in initialization["capabilities"], initialization
    send(process, {"jsonrpc": "2.0", "method": "notifications/initialized"})

    listing = request(process, replies, 2, "tools/list", {})["result"]
    tools = {tool["name"]: tool for tool in listing["tools"]}
    assert {
        "mlx_status", "mlx_submit", "mlx_generate", "mlx_jobs", "mlx_cancel", "mlx_resume", "mlx_unload", "mlx_voices", "mlx_save_voice",
    } <= set(tools), tools
    submit_schema = tools["mlx_submit"]["inputSchema"]
    assert set(submit_schema["required"]) == {"kind", "input"}, submit_schema
    assert {
        "kind", "input", "voice", "reference", "instructions", "quality", "seconds", "lyrics", "seed",
    } <= set(submit_schema["properties"]), submit_schema
    assert tools["mlx_status"]["annotations"]["readOnlyHint"] is True

    status = request(process, replies, 3, "tools/call", {
        "name": "mlx_status", "arguments": {},
    })["result"]
    assert status.get("isError") is not True, status
    assert isinstance(status["structuredContent"]["online"], bool), status

    assert_error(request(process, replies, 4, "tools/call", {
        "name": "mlx_submit", "arguments": {"kind": "invalid", "input": ""},
    }))
    assert_error(request(process, replies, 5, "tools/call", {
        "name": "mlx_submit", "arguments": {"kind": "voice", "input": ""},
    }))
    assert_error(request(process, replies, 6, "tools/call", {
        "name": "mlx_jobs", "arguments": {"id": "../not-a-job"},
    }))
    # A bad later entry must leave no earlier job behind, even when parsing
    # succeeded and the failure only appears during saved voice lookup.
    shot = {"name": "Dawn", "prompt": "Over the cliffs"}
    for index, args in enumerate([
        {},
        {"shots": [shot], "narration": [{"name": "Read", "text": "Hello", "reference": "absent"}]},
        {"shots": [shot], "sounds": [{"name": " dawn ", "prompt": "Wind"}]},
        {"shots": [shot], "sounds": [{"name": "Wind", "prompt": "Breeze", "seconds": 31}]},
        {"shots": [shot], "narration": [{"name": "Read", "text": "Hello", "voice": "emma",
                                        "direction": "quietly"}]},
        {"shots": [shot], "narration": [{"name": "Read", "text": "Hello", "reference": "guide",
                                        "direction": "quietly"}]},
        {"shots": [dict(shot, name=str(i)) for i in range(33)]},
        {"shots": [shot], "music": [{"name": "Dawn", "prompt": "Waltz"}]},
        {"shots": [shot], "music": [{"name": "Song", "prompt": "Pop", "lyrics": "  "}]},
        {"shots": [shot], "music": [{"name": "Bed", "prompt": "Soul", "seconds": 601}]},
        {"shots": [shot], "output": "/tmp/elsewhere"},
    ], 150):
        assert_error(request(process, replies, index, "tools/call", {
            "name": "mlx_generate", "arguments": args,
        }))
    jobs = request(process, replies, 7, "tools/call", {
        "name": "mlx_jobs", "arguments": {},
    })["result"]
    assert jobs.get("isError") is not True, jobs
    assert json.loads(jobs["content"][0]["text"]) == [], jobs

    voices = request(process, replies, 101, "tools/call", {
        "name": "mlx_voices", "arguments": {}
    })["result"]
    assert voices["structuredContent"]["names"] == []
    assert_error(request(process, replies, 102, "tools/call", {
        "name": "mlx_submit", "arguments": {"kind": "voice", "input": "Test", "reference": "../x"}
    }))
    populate(home)
    assert tools["mlx_save_voice"]["annotations"]["readOnlyHint"] is False
    # Never accept an arbitrary file path or create a name for a non-voice job.
    for index, args in enumerate([
        {"id": "../job", "name": "sample"},
        {"id": "00000000-0000-0000-0000-000000000000", "name": "../escape"},
        {"name": "sample", "path": "/tmp/guide.wav"}
    ], 110):
        assert_error(request(process, replies, index, "tools/call", {
            "name": "mlx_save_voice", "arguments": args
        }))
    def lookup(index, **params):
        result = request(process, replies, index, "tools/call", {
            "name": "mlx_jobs", "arguments": params,
        })["result"]
        assert all(s not in json.dumps(result) for s in ("private example", "private direction"))
        return json.loads(result["content"][0]["text"])

    listed = lookup(8)
    assert len(listed) == 12
    video = next(job for job in listed if job["kind"] == "video")
    assert_error(request(process, replies, 115, "tools/call", {
        "name": "mlx_save_voice", "arguments": {"id": video["id"], "name": "invalid"}
    }))
    assert not list((Path(home) / "voices").glob("*.wav"))
    assert all("settings" not in row for row in listed)
    details = [lookup(i, id=row["id"])["settings"] for i, row in enumerate(listed, 9)]
    assert details[0] == {"quality": "hd", "seed": 28}
    assert details[1] == {"voice": "george", "seed": 41}
    assert sum(row.get("seconds", 0) for row in details) == 38

    # A mixed batch must keep foley, backing music and sung words separate.
    example = Path(__file__).resolve().parents[1] / "examples" / "music.json"
    args = json.loads(example.read_text())
    args["sounds"] = [{"name": "Sea", "prompt": "Waves", "seconds": 2}]
    response = request(process, replies, 200, "tools/call", {
        "name": "mlx_generate", "arguments": args,
    })["result"]["structuredContent"]
    batch_id = response["batch_id"]
    ids = iter(range(201, 1000))
    rows = wait_until(
        lambda: lookup(next(ids), batch_id=batch_id)["jobs"],
        lambda rows: all(row["state"] == "completed" for row in rows),
    )
    assert [row["kind"] for row in rows] == ["sound", "music", "music"]
    for row, track in zip(rows[1:], args["music"]):
        spec = json.loads(Path(row["input_path"]).read_text())
        assert spec["input"] == track["prompt"]
        assert spec.get("lyrics") == track.get("lyrics")
        assert row["settings"] == {"seconds": track["seconds"], "seed": track["seed"]}
        assert track["prompt"] not in json.dumps(rows)
    assert args["music"][1]["lyrics"].splitlines()[1] not in json.dumps(rows)
    single = request(process, replies, next(ids), "tools/call", {
        "name": "mlx_submit", "arguments": {
            "kind": "music", "input": "Pop", "lyrics": "A private tune", "seconds": 60,
        },
    })["result"]["structuredContent"]
    song = wait_until(
        lambda: lookup(next(ids), id=single["id"]),
        lambda row: row["state"] == "completed",
    )
    assert json.loads(Path(song["input_path"]).read_text())["lyrics"] == "A private tune"
    assert "A private tune" not in json.dumps(song)
    assert_error(request(process, replies, next(ids), "tools/call", {
        "name": "mlx_save_voice", "arguments": {"name": "singer", "id": song["id"]},
    }))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    executable = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="mlx-tools-mcp-smoke-") as state:
        renderer = Path(state) / "fake-node"
        renderer.write_text(
            "#!/usr/bin/env python3\nimport os, sys\n"
            "if sys.argv[-1] == 'status':\n"
            "    os.execvp('node', ['node', *sys.argv[1:]])\n" + FAKE_NODE
        )
        renderer.chmod(0o700)
        env = {**os.environ, "MLX_TOOLS_HOME": state, "MLX_TOOLS_NODE": str(renderer)}
        with tempfile.TemporaryFile(mode="w+") as stderr:
            process = subprocess.Popen(
                [str(executable), "mcp"],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=stderr,
                text=True,
                env=env,
            )
            replies = Queue()

            def read_stdout():
                for line in process.stdout:
                    replies.put(line)
                replies.put(None)

            reader = threading.Thread(target=read_stdout, daemon=True)
            reader.start()
            try:
                smoke_test(process, replies, state)
                process.stdin.close()
                assert process.wait(timeout=10) == 0, "MCP server failed to exit on EOF"
            except Exception:
                stderr.seek(0)
                print(stderr.read(), file=sys.stderr)
                raise
            finally:
                if process.poll() is None:
                    process.kill()
                process.wait()
                process.stdin.close()
                process.stdout.close()
                reader.join(timeout=1)
    print("MCP stdio smoke test passed")


if __name__ == "__main__":
    main()
