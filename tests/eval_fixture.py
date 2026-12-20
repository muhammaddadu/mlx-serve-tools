"""Static, entirely local queue for evaluation.xml. Run with the binary path
as the argument to use this as a stdio MCP command in an evaluation client.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import uuid


def populate(home):
    rows = [
        ("video", "preview", 14), ("voice", "vivian", 17), ("sound", 8, 23),
        ("video", "hd", 14), ("sound", 20, 42), ("voice", "emma", 12),
        ("voice", "design", 23), ("sound", 3, 9), ("video", "standard", 81),
        ("sound", 7, 14), ("voice", "george", 41), ("video", "hd", 28)
    ]
    for index, (kind, setting, seed) in enumerate(rows, 1):
        key = dict(voice="voice", video="quality", sound="seconds")[kind]
        identifier = str(uuid.uuid5(uuid.NAMESPACE_URL, f"urn:mlx-tools:{index}"))
        folder = Path(home) / "queue" / identifier
        folder.mkdir(parents=True, mode=0o700)
        spec = {"kind": kind, "input": "private example", key: setting, "seed": seed}
        if setting == "design":
            spec["instructions"] = "private direction"
        (folder / "input.json").write_text(json.dumps(spec))
        date = f"2026-08-01T{index:02}:00:00Z"
        record = dict(id=identifier, kind=kind, state="completed", attempt=1,
                      created_at=date, updated_at=date, started_at=date, finished_at=date,
                      outputs=[], error=None)
        (folder / "state.json").write_text(json.dumps(record))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home:
        populate(home)
        sys.exit(subprocess.call([sys.argv[1], "mcp"], env={**os.environ, "MLX_TOOLS_HOME": home}))
