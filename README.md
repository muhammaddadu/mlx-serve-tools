# ![MLX-Serve Tools](docs/assets/banner.png)

**Queue video shots, a voiceover, music and sound effects in one request. Close the chat and pick up the files in Finder.**

A two-second shot can take half a minute to render. You shouldn’t have to wait beside it to start the next one. MLX-Serve Tools gives ChatGPT desktop, Codex and the terminal one local queue. Follow it in the menu bar, cancel a shot or save a voice you like for the next script.

The worker runs one job at a time, asks [MLX-Serve](https://github.com/ddalcu/mlx-serve) to release each idle model and exits when the queue empties. It uses your existing model library and leaves your default chat provider alone.

[Install](#install) · [Run the example](#queue-a-batch) · [MCP tools](#chatgpt-desktop-and-codex) · [Tests](#test)

## First Light

One coffee advert, three narrators. Start with **Rose**. Listen to how the delivery changes as she goes from laughing at her dad’s early swims to joining him.

<p align="center">
  <a href="https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/first-light-rose.mp4"><img src="docs/media/rose.jpg" width="30%" alt="Play Rose’s take. A woman smiles over a mug of coffee by the sea."></a>
  <a href="https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/first-light-alice.mp4"><img src="docs/media/alice.jpg" width="30%" alt="Play Alice’s take. An early swimmer runs into the waves."></a>
  <a href="https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/first-light-vivian.mp4"><img src="docs/media/vivian.jpg" width="30%" alt="Play Vivian’s take. A wave breaks in the morning sun."></a>
</p>
<p align="center">
  <a href="https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/first-light-rose.mp4"><strong>▶ Rose</strong></a> ·
  <a href="https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/first-light-alice.mp4">▶ Alice</a> ·
  <a href="https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/first-light-vivian.mp4">▶ Vivian</a><br>
  <sub>Portrait MP4 · 720 × 1280 · 17.5 seconds · about 3.1 MB each</sub>
</p>

These are edited examples. The voiceovers, wave shot and audio layers went through MCP. The other shots came directly from MLX-Serve. FFmpeg handled the cuts and mix. The voices are synthetic. The saved voice guides stay on the Mac that made them.

## Everyone’s got an opinion

Buying a house? Your dad has advice. So does your hairdresser. Wait until you hear from Dave.

[![Watch the advert. Dad folds his arms in the kitchen under the caption “Expert 01”.](docs/media/everyones-got-an-opinion.jpg)](https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/everyones-got-an-opinion.mp4)

[**▶ Watch the advert**](https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/everyones-got-an-opinion.mp4) · Portrait MP4 · 720 × 1280 · 19 seconds · 2.2 MB · English captions

This time, the Mac generated all five HD shots, Rose’s continuous voiceover, the music and eight sound effects through MCP. Listen for the gap in the music just before the punchline. We timed the bark to a pause in Rose’s take during the local edit, then added titles and captions and reframed the shots for a phone.

[**Recreate the advert**](examples/everyones-got-an-opinion/README.md) · [Shot, sound and narration prompts with MCP calls](examples/everyones-got-an-opinion/calls.json) · [Rose’s voice design](examples/everyones-got-an-opinion/rose.json)

## From the menu bar

<p align="center">
  <img src="plugins/mlx-serve-tools/assets/queue-running.png" width="48%" alt="MLX Queue running First swell at step 4 of 8. LTX uses 42.4 GB and four jobs are waiting.">&nbsp;
  <img src="plugins/mlx-serve-tools/assets/queue-idle.png" width="48%" alt="The same queue after all five jobs completed. No models are loaded. Recent files are available in Finder.">
</p>

These [menu previews](docs/branding.md#queue-screenshots) show the [example batch](examples/first-light.json) on a 128 GB Mac. LTX used 42.4 GB during the first shot. Once the last sound finished, MLX-Serve reported no models loaded. The menu shows the four most recent jobs. The CLI and MCP keep the full history until you delete it.

## Try one line before installing the plugin

With MLX-Serve running locally, Kokoro installed and no model loaded, run these commands from a checkout. You need Rust, Node.js 22+ and FFmpeg with ffprobe.

```sh
cargo build --release --locked
target/release/mlx-serve-tools status
target/release/mlx-serve-tools submit voice 'Five in the morning? Straight into that freezing sea!' --voice emma
target/release/mlx-serve-tools jobs
```

The submission returns a job ID. The last command shows the queue. Run it again after the job finishes and open the WAV in `outputs`. This trial leaves your client configuration untouched.

## Install

Use macOS on Apple Silicon with [MLX-Serve](https://github.com/ddalcu/mlx-serve) in `/Applications`, Node.js 22+, FFmpeg including ffprobe, stable Rust with Cargo, and a recent Codex CLI. This release was tested with MLX-Serve 26.12.6, Codex CLI 0.179 and Node 26. The CLI uses the Node generator bundled with that app.

1. Open MLX-Serve. Keep the server local to this Mac with the default port and no API key. Install the models you need from the table below.
2. Install from a permanent checkout. The local plugin marketplace points to this directory.

```sh
git clone https://github.com/muhammaddadu/mlx-serve-tools.git
cd mlx-serve-tools
./scripts/install.sh
```

The installer builds a release binary in `~/.local/bin`, registers a local stdio server using `codex mcp add`, links the app's official skill into your Codex skills folder and installs the separate MLX Review plugin. It leaves your current provider and model selection alone. Include `~/.local/bin` in PATH. Check `codex mcp get mlx-serve-tools` and start a fresh local thread. If discovery is stale, restart the client. Desktop and CLI share configuration when they use the same Codex home.

The Rust CLI and MCP server share the queue. MCP uses standard input and output. Only MLX-Serve listens for inference requests at `http://127.0.0.1:11234`.

## Optional Mac menu

With the CLI installed, run `./scripts/install-menu.sh` to compile, locally sign and open `~/Applications/MLX Queue.app`. This requires the Swift compiler from Xcode or Command Line Tools. The menu uses native AppKit controls and the same Rust CLI. The installer does not add a login item.

- Open the stacked play icon to see model memory, cancel a render, resume interrupted jobs or reveal recent job folders in Finder. The counter includes work submitted through this queue. Direct renders in the MLX-Serve app or the review script run separately.
- Open MLX-Serve from the menu. Release an idle model to free memory while keeping the server online. With no loaded models and an empty queue you can request a normal app quit. Check for downloads or work in other clients first. Quitting MLX Queue itself only closes the menu.
- If Node or FFmpeg moves, update the paths in your Codex MCP registration. To rebuild the menu, quit it, move its old app bundle aside and rerun the menu installer.

## Queue a batch

Try this in a fresh local chat after installing the plugin.

> Use MLX-Serve Tools to queue two preview shots, a breaking wave at sunrise and a steaming mug by the sea. Read “I thought Dad was mad to swim at five. Then I went with him.” in one take, amused at first and softer at the end. Give me separate sounds for the surf and the cup touching wood. Return the batch ID.

Or run the [sample request](examples/first-light.json) from the checkout.

```sh
mlx-serve-tools generate examples/first-light.json
mlx-serve-tools jobs --batch BATCH_ID
```

Replace `BATCH_ID` with the returned `batch_id`. The same JSON goes directly into `mlx_generate` over MCP. Use `mlx_jobs` with `batch_id` to get the files in submission order. Each job has its own ID, so you can cancel one shot and keep the rest.

| Group | What to send | Output from the example |
|---|---|---|
| `shots` | One `prompt` per camera shot. Optional `quality` and `seed`. | [First swell](https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/first-swell.mp4) and [Hot coffee](https://raw.githubusercontent.com/muhammaddadu/mlx-serve-tools/main/docs/media/hot-coffee.mp4), straight from MCP |
| `narration` | One `text` per performance. Use `direction` for VoiceDesign, add a supported Qwen `voice` for a stock speaker, or use a saved `reference` alone. | One continuous 10.4-second WAV |
| `sounds` | Describe each layer in `prompt`. Set `seconds` from 1 to 30. | A six-second wave and a two-second cup sound, each in its own WAV |
| `music` | Describe the style in `prompt`. Add `lyrics` for singing. | [A separate music example](examples/music.json) pairs an instrumental with a sung hook |

Send 1–32 items. Give each a unique `name` of up to 48 characters. Names appear in the menu and job history. Leave out groups you don’t need. The queue checks all the fields and saved voice names before accepting the batch. Each job checks its model when it starts. A failed render leaves the other jobs in the queue.

Shots are generated independently, so details can change between clips. You get the individual files to take into your editor.

## Make a soundtrack and a sung jingle

Install ACE-Music V1 Flash in MLX-Serve. Try this in a chat with the MCP server connected.

> Make a sunny funk backing track for a seaside advert and a separate sung ending. Use ACE-Music for both. Give me the WAV files so I can time the vocals to the end card.

For a repeatable take, pass [music.json](examples/music.json) as the arguments to `mlx_generate`, or run `mlx-serve-tools generate examples/music.json`. Follow the returned batch ID with `mlx_jobs`. For one track, call `mlx_submit` with these arguments.

```json
{
  "kind": "music",
  "input": "British radio jingle, tight vocal harmonies, handclaps and bright brass. Start singing straight away.",
  "lyrics": "[Chorus]\nFirst light, feet in the sea!\nFirst light, come swim with me!",
  "seconds": 12,
  "seed": 86
}
```

Omit `lyrics` for an instrumental. Give sung words their own lines and use section labels like `[Chorus]`. Music takes 5–600 seconds (default 30), a style prompt up to 4,000 characters and optional lyrics up to 10,000 characters. Singers can repeat lines or start late. Listen before cutting to picture. Saved speech references only work with narration.

Use `sounds` for foley and ambience. Existing sound requests still use Stable Audio, including the original groove in the Dave advert. Each track gets its own WAV and the queue releases the idle model between jobs. Mixing and export happen separately.

## Queue one file at a time

```sh
mlx-serve-tools status
mlx-serve-tools submit voice 'I used to think Dad was mad.' --voice vivian --instructions 'Amused at first, then softer and more reflective.'
mlx-serve-tools submit sound 'TrackType: SFX. Waves breaking on a shingle beach at dawn' --seconds 8
mlx-serve-tools submit music 'Sunny soul, muted guitar and handclaps' --seconds 20 --seed 73
mlx-serve-tools submit music 'Bright close harmony radio jingle' --seconds 10 --lyrics 'First light, come swim with me!'
mlx-serve-tools submit video 'Low tracking shot of a red fox bounding through snow at dawn' --quality preview
mlx-serve-tools jobs
```

Each submission returns an ID. Run `mlx-serve-tools jobs ID` for progress, logs and absolute output paths. Use `cancel ID` to stop one job. After an interruption, inspect the queue and use `resume` to retry interrupted jobs. Retries get separate output folders. A failed job needs a new submission after its underlying issue is resolved.

| Task | Option | MLX-Serve model ID |
|---|---|---|
| British speech | `emma`, `george`, `cove` (Emma and Isabella blended) | `ddalcu/Kokoro-82M-MLX-Serve` |
| Directed speech | `ryan`, `aiden`, `serena`, `vivian` | `mlx-community/Qwen3-TTS-12Hz-1.7B-CustomVoice-bf16` |
| Voice design | `design` with `--instructions` | `mlx-community/Qwen3-TTS-12Hz-1.7B-VoiceDesign-8bit` |
| Music | Instrumental or sung, 5–600 seconds | `ACE-Music/ACE-Music-V1-Flash` |
| Sound effects | 1–30 seconds | `ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve` |
| Video | `preview`, `standard`, `hd` | `ddalcu/LTX-2.5-MLX-Serve-8bit` |
| Saved voices and the fourth review take | Synthetic reference from Kokoro | `mlx-community/Qwen3-TTS-12Hz-1.7B-Base-8bit` |

Video uses 49 frames at 768×448, 97 at 1024×576, or 73 at 1920×1088 respectively. All presets use the distilled single-stage pipeline. An HD shot can take several minutes. Inspect the frames before using them. Crop four pixels from the top and bottom for 1080p. Speech defaults to Emma. A style instruction can influence delivery, but accents and emotion vary with the speaker and seed.

## Keep a synthetic voice for the next script

In chat, after listening to a take, try “Save that voice as harbour. Use it to read the new script in one continuous take.” The client can call `mlx_save_voice` with the job ID and name, then `mlx_submit` with `kind=voice`, `reference=harbour` and the new text in `input`. Keep the narration separate from any music and sound effects.

For the CLI, choose a finished voice job with a clear line lasting 1 to 30 seconds. Replace `JOB_ID` with its ID. This example calls the voice `harbour`.

```sh
mlx-serve-tools save-voice harbour JOB_ID
mlx-serve-tools voices
mlx-serve-tools submit voice 'Then one morning I went with him.' --reference harbour
```

Qwen Base uses a copy of the take as a guide. It can vary in accent and delivery, so listen to the new line before using it. No weights are trained. Keep the same stock speaker for consistent preset narration. A saved WAV remains in `~/Library/Application Support/mlx-serve-tools/voices` after you delete the original job. Remove it there when you no longer need it. Existing names cannot be overwritten.

## ChatGPT desktop and Codex

In a new local thread, try this request.

> Use MLX-Serve Tools to queue a British voiceover in Emma saying “See you on the beach at five.” Give me the job ID so I can check it later.

In a different thread, ask for the status of that ID or run `mlx-serve-tools jobs ID`. Let the Mac stay awake while work is running.

Use the `mlx-review` skill to compare four voices side by side. This direct comparison runs in the foreground outside the queue. Run it when no other work is in progress. The official `mlx-serve` skill remains available for the app's full API.

| MCP tool | Purpose |
|---|---|
| `mlx_status` | Check the server, dependencies and model residency |
| `mlx_generate` | Queue named `shots`, `narration`, `sounds` and `music` together. Returns a `batch_id` and individual job IDs |
| `mlx_submit` | Queue a job with `kind` and `input`. Optional fields include `seed`, `reference`, `voice`, `instructions`, `lyrics`, `seconds` and `quality` |
| `mlx_save_voice` | Save a finished synthetic voice job by `id` under a unique `name` |
| `mlx_voices` | List saved reference names. Pass one as `reference` without `voice` or `instructions` |
| `mlx_jobs` | List jobs, inspect one `id` or follow a `batch_id` |
| `mlx_cancel` | Cancel the specified `id` |
| `mlx_resume` | Restart pending work and retry interrupted jobs |
| `mlx_unload` | Release a named idle `model` from memory |

Use `mlx-serve-tools mcp` for other local stdio clients. A local chat model is optional. For local reasoning, configure a separate [MLX-Serve provider](https://github.com/ddalcu/mlx-serve/blob/v26.12.6/docs/integrations.md#codex). A thread using a local language model can compete for memory with the media models.

## Memory and privacy

- Submitting a job never starts a stopped MLX-Serve app. The worker refuses to take over an already resident model, including an idle chat model. Check status and wait or use `mlx-serve-tools unload MODEL_ID`. Busy models refuse release. Keep the app's idle timer enabled as a fallback after cancellation.
- The queue serialises jobs submitted through this tool. Other apps and direct HTTP requests can still access the same server. Avoid concurrent work on that server. Temporary render files are removed on normal completion, failure and cooperative cancellation. A hard kill may leave an incomplete attempt on disk.
- Private job directories live under `~/Library/Application Support/mlx-serve-tools/queue`. They contain the input text, settings, logs and results. To isolate a test set `MLX_TOOLS_HOME` to a dedicated absolute directory. Use `mlx-serve-tools clean ID` to preview deletion. Save any wanted files elsewhere, then run `mlx-serve-tools clean ID --delete` to permanently remove the entire finished job folder. Only the CLI offers deletion. Completed files have no automatic expiry.
- A connected AI client can receive prompts, tool results and paths. For fully local use, run the CLI directly. Only connect trusted clients. The MCP server accepts text, typed parameters and job IDs. It does not accept shell commands or arbitrary input/output paths.

## Test

Run `./scripts/test.sh` with stable Rust (including Clippy and rustfmt), Python 3.9+, Node.js 22+, FFmpeg, ffprobe and the Mac Command Line Tools.

The local tests use isolated queues and generated audio fixtures. They exercise process interruption, cancellation, voice retention and media validation. No model downloads are required.

On an idle Mac with Kokoro and Qwen Base installed, run `python3 tests/live_voice.py target/debug/mlx-serve-tools` for a real two-line audition. It disconnects the MCP client after submission, decodes the result, checks memory release and deletes the temporary queue. See the [test plan](docs/specs/render-test-plan.md).

For a read-only agent evaluation, use `python3 tests/eval_fixture.py /absolute/path/to/mlx-serve-tools` as a temporary MCP server. Ask each question in `tests/evaluation.xml` in a fresh context using only `mlx_jobs`. The fixture creates temporary records and erases them on exit.

## Remove

```sh
codex mcp remove mlx-serve-tools
codex plugin remove mlx-serve-tools@mlx-serve-local
codex plugin marketplace remove mlx-serve-local
```

After pending jobs finish, quit and remove the optional MLX Queue app, remove the installed binary and, if no longer wanted, the `mlx-serve` skill link. Uninstalling the tools leaves the app, models and job history in place.

## Project notes

[The problem](docs/product/problem-statement-local-media.md) · [Who it helps](docs/product/positioning-statement-local-media.md) · [What we test](docs/specs/render-test-plan.md) · [Artwork and screenshot notes](docs/branding.md)

## Licence

[MIT](LICENSE) covers this repository. MLX-Serve and downloaded models have separate terms. Review the relevant model licences before publishing commercial work, including [LTX](https://huggingface.co/ddalcu/LTX-2.5-MLX-Serve-8bit/blob/main/LICENSE.md) and [Stable Audio](https://huggingface.co/ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve/blob/main/LICENSE.md).
