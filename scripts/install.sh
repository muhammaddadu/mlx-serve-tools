#!/bin/bash
# Local install for macOS. Never changes the selected model provider.
set -eu
cd "$(dirname "$0")/.."
destination="$HOME/.local/bin/mlx-serve-tools"
codex_home="${CODEX_HOME:-$HOME/.codex}"
official='/Applications/MLX-Serve.app/Contents/Resources/agent-skills/mlx-serve'
link="$codex_home/skills/mlx-serve"
for prog in codex node ffmpeg ffprobe cargo; do
  command -v "$prog" >/dev/null || { echo "Missing $prog" >&2; exit 1; }
done
test -r "$official/gen.mjs" && test -r "$official/SKILL.md" || { echo 'Install MLX-Serve in /Applications first' >&2; exit 1; }
if [ -e "$link" ] || [ -L "$link" ]; then
  [ "$(readlink "$link" || true)" = "$official" ] || { echo "Existing unrelated skill at $link, leaving it alone" >&2; exit 1; }
fi
if [ -L "$destination" ]; then
  echo "Existing unrelated executable at $destination" >&2
  exit 1
fi
registered=false
if existing=$(codex mcp get mlx-serve-tools --json 2>/dev/null); then
  printf '%s' "$existing" | node -e '
    const config = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
    if (config.transport?.command !== process.argv[1] || config.transport?.args?.join(" ") !== "mcp") {
      console.error("A different MCP server already uses this name.");
      process.exit(1);
    }' "$destination"
  registered=true
fi
if [ -e "$destination" ] && [ "$registered" != true ]; then
  echo "Existing executable without matching registration at $destination" >&2
  exit 1
fi
cargo build --locked --release
mkdir -p "$HOME/.local/bin" "$codex_home/skills"
temp=$(mktemp "$HOME/.local/bin/.mlx-serve-tools.XXXXXXXX")
trap 'rm -f "$temp"' EXIT
install -m 755 "${CARGO_TARGET_DIR:-target}/release/mlx-serve-tools" "$temp"
mv -f "$temp" "$destination"
if [ ! -L "$link" ]; then ln -s "$official" "$link"; fi
if [ "$registered" = false ]; then
  tools_path="$(dirname "$(command -v ffmpeg)")":"$(dirname "$(command -v ffprobe)")":/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin
  codex mcp add mlx-serve-tools --env "MLX_TOOLS_NODE=$(command -v node)" --env "PATH=$tools_path" -- "$destination" mcp
fi
codex plugin marketplace add "$PWD"
codex plugin add mlx-serve-tools@mlx-serve-local
"$destination" status
