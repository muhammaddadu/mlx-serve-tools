import json
import subprocess

# All sound sources are original files returned by mlx_jobs.
DURATION = 19.25
inputs = []
filters = []
tracks = []


def layer(fname, t, stop, db, start=0, fade=0.03, adjust=""):
    """Place a trimmed WAV between t and stop (seconds), with a short fade out."""
    n = len(tracks)
    inputs.extend(["-i", fname + ".wav"])
    dur = stop - t
    filters.append(
        f"[{n}:a]atrim=start={start}:duration={dur},asetpts=PTS-STARTPTS,aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo{adjust},volume={db}dB,afade=t=out:st={dur - fade}:d={fade},adelay={round(t * 1000)}:all=1[a{n}]"
    )
    tracks.append(f"[a{n}]")


layer(
    "Rose-Dave",
    0,
    17.76,
    2.0,
    0,
    0.028,
    ",highpass=f=72,equalizer=f=3400:t=q:w=1.4:g=1.25,acompressor=threshold=0.105:ratio=2.3:attack=8:release=90:makeup=1.32",
)
layer("Groove", 0, 8.425, -12, 0, 0.045)
layer("Groove", 11.84, 17.86, -12.5, 0, 0.22)
layer("Keys", 0.02, 1.08, -4)
layer("Swish", 1.747, 2.08, -7)
layer("Stamp", 1.95, 2.24, -11)
layer("Swish", 3.64, 3.95, -8)
layer("Snips", 3.70, 4.97, 0)
layer("Ring", 5.715, 6.84, -4.5, 0, 0.23)
layer("Stamp", 7.79, 8.14, -11.5)
layer("Scratch", 8.43, 8.91, -0.6)
layer("Bark", 9.857, 10.43, -4.8, 0, 0.16)
layer("Stamp", 11.395, 11.72, -10)
layer("Swish", 11.69, 12.15, -6)
layer("Keys", 12.73, 13.71, -4)
layer("Ring", 13.775, 14.78, -7, 0, 0.28)
layer("Stamp", 15.06, 15.38, -12.5)
layer("Bark", 16.03, 16.64, -6.4, 0, 0.16)
layer("Boom", 17.78, 19.25, -8.5, 0, 0.28)
# Duck the two music cues under Rose, leaving the effects independent.
filters += [
    "[a0]asplit=2[narration][control]",
    "[a1][a2]amix=inputs=2:duration=longest:normalize=0[music]",
    "[music][control]sidechaincompress=threshold=0.027:ratio=5:attack=12:release=185:makeup=1[bed]",
    "[narration][bed]"
    + "".join(tracks[3:])
    + f"amix=inputs={len(tracks) - 1}:duration=longest:normalize=0,apad=whole_dur={DURATION},atrim=duration={DURATION}[all]",
]
cmd = [
    "ffmpeg",
    "-y",
    "-nostdin",
    "-v",
    "error",
    *inputs,
    "-filter_complex",
    ";".join(filters),
    "-map",
    "[all]",
    "-c:a",
    "pcm_f32le",
    "unmastered.wav",
]
subprocess.run(cmd, check=True)
# Measure loudness before applying the second pass.
ln = "loudnorm=I=-15:TP=-1.8:LRA=9"
meas = subprocess.run(
    [
        "ffmpeg",
        "-hide_banner",
        "-i",
        "unmastered.wav",
        "-af",
        ln + ":print_format=json",
        "-f",
        "null",
        "-",
    ],
    stderr=subprocess.PIPE,
    text=True,
    check=True,
).stderr
metrics = json.loads(meas[meas.rindex("{") : meas.rindex("}") + 1])
fx = (
    ln
    + ":linear=true"
    + "".join(
        f":measured_{k}={metrics['input_' + k]}" for k in ["i", "tp", "lra", "thresh"]
    )
    + f":offset={metrics['target_offset']},aresample=48000,apad=whole_dur={DURATION},atrim=duration={DURATION}"
)
subprocess.run(
    [
        "ffmpeg",
        "-v",
        "error",
        "-y",
        "-i",
        "unmastered.wav",
        "-af",
        fx,
        "-c:a",
        "pcm_s24le",
        "level.wav",
    ],
    check=True,
)
subprocess.run(
    [
        "ffmpeg",
        "-v",
        "error",
        "-y",
        "-i",
        "level.wav",
        "-af",
        f"apad=whole_dur={DURATION},atrim=duration={DURATION}",
        "-c:a",
        "pcm_s24le",
        "mix.wav",
    ],
    check=True,
)
