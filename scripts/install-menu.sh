#!/bin/bash
# Build the optional native companion without admin rights or a login item.
set -eu
cd "$(dirname "$0")/.."
cli="$HOME/.local/bin/mlx-serve-tools"
[ -x "$cli" ] || { echo 'Install the CLI first.' >&2; exit 1; }
"$cli" jobs >/dev/null
for tool in swiftc node ffmpeg ffprobe; do command -v "$tool" >/dev/null; done
mkdir -p "$HOME/Applications"
dest="$HOME/Applications/MLX Queue.app"
id="com.muhammaddadu.mlx-serve-tools.queue"
if [ -e "$dest" ] || [ -L "$dest" ]; then
  echo "Move the existing $dest aside before installing." >&2
  exit 1
fi
temp=$(mktemp -d "$HOME/Applications/.mlx-queue.XXXXXXXX")
trap 'rm -rf "$temp"' EXIT
bundle="$temp/MLX Queue.app"
mkdir -p "$bundle/Contents/MacOS"
bin="$bundle/Contents/MacOS/MLXQueue"
swiftc -swift-version 5 -O -warnings-as-errors macos/QueueMenu.swift -o "$bin"
plist="$bundle/Contents/Info.plist"
plutil -create xml1 "$plist"
plutil -insert CFBundleExecutable -string MLXQueue "$plist"
plutil -insert CFBundleIdentifier -string "$id" "$plist"
plutil -insert CFBundleName -string "MLX Queue" "$plist"
plutil -insert CFBundlePackageType -string APPL "$plist"
plutil -insert CFBundleVersion -string 1 "$plist"
plutil -insert CFBundleShortVersionString -string 0.1.0 "$plist"
plutil -insert LSUIElement -bool YES "$plist"
plutil -insert LSEnvironment -dictionary "$plist"
node_path=$(command -v node)
tools_path="$(dirname "$(command -v ffmpeg)")":"$(dirname "$(command -v ffprobe)")":/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin
plutil -insert LSEnvironment.MLX_TOOLS_NODE -string "$node_path" "$plist"
plutil -insert LSEnvironment.PATH -string "$tools_path" "$plist"
codesign --sign - "$bundle"
codesign --verify --strict "$bundle"
MLX_TOOLS_NODE="$node_path" PATH="$tools_path" "$bin" --check
mv "$bundle" "$dest"
open "$dest"
