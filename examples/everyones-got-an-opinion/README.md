# Everyone’s got an opinion

[Watch the 19-second advert](https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/everyones-got-an-opinion.mp4) · [Read the prompts and MCP calls](calls.json) · [See how Rose was created](rose.json)

The joke depends on when you meet Dave. Rose says he reckons you should exchange on Friday. You see a ringing phone. The music cuts out, a record scratches and the camera cuts to a Labrador with a sock in his mouth.

MLX-Serve generated five HD shots, one continuous voiceover, one music track and eight effects through MCP. [The five requests](calls.json) preserve the prompts, seeds, durations and quality settings of the takes in the published edit. We removed unused takes from the original batches. The titles, crops, cuts, sound mix and captions came afterwards. You can run that edit separately below.

## Try Rose first

Follow the [installation guide](../../README.md#install). Start MLX-Serve on your Mac, leave it idle and make sure `mlx-serve-tools` is on your PATH. The replay script uses Python 3.9+ with no Python packages. It starts the local MCP server over standard input and output.

| Install in MLX-Serve | Used for |
| --- | --- |
| `mlx-community/Qwen3-TTS-12Hz-1.7B-VoiceDesign-8bit` | Create Rose once if you don't have her |
| `mlx-community/Qwen3-TTS-12Hz-1.7B-Base-8bit` | Speak the whole advert using the saved guide |
| `ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve` | Music and effects |
| `ddalcu/LTX-2.5-MLX-Serve-8bit` | Five HD shots |

For the voice preview you only need the two speech models. From the repository root, run

```sh
cd examples/everyones-got-an-opinion
takes="$HOME/Movies/opinion-takes"
python3 replay.py "$takes" --create-rose --voice-only
open "$takes/Rose-Dave.wav"
```

Rose is a synthetic voice saved on the Mac. The [original design prompt](rose.json) gives her a story about a cold swim with her dad and asks for a warm Bristol accent. The script saves that performance as `rose` and uses it as a guide for the advert. It reuses any existing `rose` without overwriting it. If yours is a different voice, use a separate [queue directory](../../README.md#memory-and-privacy) by setting `MLX_TOOLS_HOME` to a fresh absolute path before both runs. Keep other queues idle.

## Generate the rest

From the example directory, run this with all four models installed. You can skip the preview.

```sh
takes="$HOME/Movies/opinion-takes"
python3 replay.py "$takes" --create-rose
```

Allow several minutes per HD shot. The script prints the batch IDs, polls the queue and copies the finished MP4 and WAV files into your takes folder. Keep the JSON receipts alongside them. If you close the script, queued work can continue. Repeat the command to follow the same jobs and restore any missing copies while the queue still has the originals. Use a fresh folder for changed prompts or a new run.

## Make the MCP calls yourself

Each object in [calls.json](calls.json) is the `params` object for one `tools/call` request. An MCP client handles the JSON-RPC envelope. For example, to inspect the saved voices after initialisation, the wire request is

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"mlx_voices","arguments":{}}}
```

1. Call `mlx_status` with `{}` and check that the server and renderer are ready. Call `mlx_voices` with `{}`.
2. If you need Rose, submit [rose.json](rose.json) once. Use the returned job ID in the two calls below. Poll the first until `state` is `completed`, then save the guide with the second.

   ```json
   {"name":"mlx_jobs","arguments":{"id":"VOICE_JOB_ID"}}
   ```

   ```json
   {"name":"mlx_save_voice","arguments":{"id":"VOICE_JOB_ID","name":"rose"}}
   ```

3. Send the five `mlx_generate` calls in order, one object per request. For each response, use its `batch_id` to poll the batch.

   ```json
   {"name":"mlx_jobs","arguments":{"batch_id":"BATCH_ID"}}
   ```

4. When each job completes, copy `outputs[0]` to the takes folder using its job name and the original extension. Check `error` if a job fails. [replay.py](replay.py) shows the full exchange, including initialisation.

| Call | Takes | Why they’re separate |
| --- | --- | --- |
| 1 | Groove, Keys, Snips, Scratch, Bark, Ring, Boom, Swish, Stamp | The music can stop while the effects carry the joke. |
| 2 | Dad, Salon, Phone | The phone hides the identity of the third expert. |
| 3 | Home | The opening shot appears again under “Buying or selling?” |
| 4 | Striped | A blue and white sock reads clearly against golden fur. |
| 5 | Rose-Dave | One read keeps Rose’s delivery flowing through the punchline. |

## Render the phone version

The optional edit runs locally with Node.js 22+, npm and FFmpeg with libx264 and AAC. It uses the Mac fonts Impact, Arial Black, Arial and Georgia. Allow about 3 GB of temporary space for decoded frames. From this example directory, run

```sh
npm install --no-save --no-package-lock --ignore-scripts @napi-rs/canvas@1.2.1
bash render.sh "$takes"
open "$takes/everyones-got-an-opinion.mp4"
```

[render.sh](render.sh) makes a 720 × 1280 H.264 MP4 with stereo audio and selectable English captions. It removes temporary frames on exit and refuses to overwrite an existing export.

The seeds make it easier to compare runs. Model versions and hardware can still change the timing or framing. Watch these three places when you try your own take.

- **Rose’s pause.** [mix.py](mix.py) stops the music at 8.425 seconds, scratches the record at 8.43 and plays the first bark at 9.857. The narration ends at 17.76. Adjust the cues and [captions](captions.srt) if her pace changes.
- **The phone dial.** The original generated numbers were hard to read. The `rotary(f)` call in [edit.mjs](edit.mjs) draws a replacement dial tracked to that shot. Remove the call or adjust the tracking points if the phone moves differently.
- **Dave’s entrance.** Each HD take has 73 frames at 1920 × 1088. The edit crops four pixels from the top and bottom, then reframes for portrait. The `frame(n)` function cuts to Dave at frame 211 and reuses him on the end card at frame 339. The full edit runs for 462 frames at 24 fps.
