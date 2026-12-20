#!/bin/bash
# Local checks. Inference is opt-in via tests/live_voice.py.
set -eu
cd "$(dirname "$0")/.."
for tool in cargo python3 node ffmpeg ffprobe; do command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }; done
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
binary="${CARGO_TARGET_DIR:-target}/debug/mlx-serve-tools"
python3 tests/queue_smoke.py "$binary"
python3 tests/mcp_smoke.py "$binary"
python3 tests/advert_smoke.py "$binary"
node --test tests/*.mjs
if [ "$(uname -s)" = Darwin ]; then
  swiftc -swift-version 5 -warnings-as-errors -typecheck macos/QueueMenu.swift
fi
