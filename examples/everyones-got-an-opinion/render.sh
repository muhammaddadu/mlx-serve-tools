#!/bin/bash
# Render the portrait edit in a disposable workspace. Keep the takes untouched.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
takes=$(cd "${1:?Usage: bash render.sh TAKES_DIRECTORY}" && pwd)
out="$takes/everyones-got-an-opinion.mp4"
if [[ -e "$out" ]]; then
  echo "Already exists: $out" >&2
  exit 1
fi
work=$(mktemp -d "${TMPDIR:-/tmp}/opinion.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
cd "$work"
for name in Rose-Dave Groove Keys Snips Scratch Bark Ring Boom Swish Stamp; do
  ln -s "$takes/$name.wav" "$name.wav"
done
python3 "$here/mix.py"
for name in Home Dad Salon Phone Striped; do
  ffmpeg -nostdin -v error -i "$takes/$name.mp4" \
    -vf "crop=1920:1080:0:4,scale=in_range=tv:out_range=full" \
    -frames:v 73 -pix_fmt rgba -f rawvideo -an "$name.rgba"
done
node "$here/edit.mjs"
ffmpeg -nostdin -v error -i PhoneMaster.mp4 -i mix.wav -i "$here/captions.srt" \
  -map 0:v -map 1:a -map 2:s -c:s mov_text -disposition:s:0 0 \
  -metadata:s:s:0 language=eng -metadata:s:s:0 handler_name=English \
  -vf "scale=720:1280:flags=lanczos" -c:v libx264 -profile:v high -level 3.1 \
  -b:v 1140k -maxrate 1570k -bufsize 2400k -preset slow -pix_fmt yuv420p \
  -colorspace bt709 -color_primaries bt709 -color_trc bt709 \
  -c:a aac -b:a 128k -ar 48000 -movflags +faststart \
  -metadata title="Everyone's got an opinion" final.mp4
cp -n final.mp4 "$out"
echo "$out"
