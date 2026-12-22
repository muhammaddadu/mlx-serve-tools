"""Confirm a picture-only revision preserved one approved audio track and its sync."""
import json
import subprocess
import sys
from fractions import Fraction


def fingerprint(path):
    info = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-show_entries",
        "stream=codec_type,sample_rate,channels,channel_layout,start_time,duration,avg_frame_rate",
        "-of", "json", path,
    ]))["streams"]
    audio, = [s for s in info if s["codec_type"] == "audio"]
    video = next(s for s in info if s["codec_type"] == "video")
    digest = subprocess.check_output([
        "ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", path,
        "-map", "0:a:0", "-c:a", "pcm_f32le", "-f", "hash", "-hash", "sha256", "-",
    ], text=True).strip()
    offset = float(audio["start_time"]) - float(video["start_time"])
    length = float(video["duration"])
    frame = 1 / Fraction(video["avg_frame_rate"])
    return (digest, audio["sample_rate"], audio["channels"], audio.get("channel_layout")), offset, length, frame


def check(original, revised):
    a, start, duration, frame = fingerprint(original)
    b, new_start, new_duration, new_frame = fingerprint(revised)
    if a != b:
        raise SystemExit("Audio samples or channel layout changed. Copy the approved audio stream.")
    if abs(start - new_start) > 0.001 or abs(duration - new_duration) > max(frame, new_frame):
        raise SystemExit("Check the audio offset and picture duration.")
    print("Decoded audio matches. Offset within 1 ms and picture duration within one frame.")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("Usage: python3 check-audio.py ORIGINAL.mp4 REVISION.mp4")
    check(*sys.argv[1:])
