# MLX-Serve Tools

**Queue video, voice and sound effects on your Mac. Close the chat and come back to playable files.**

Making a short advert often means waiting for a shot to finish before you can record the next line or generate the sound to go with it. If you leave halfway through, you need to know what finished, where the files went and which model is still using memory.

MLX-Serve Tools gives ChatGPT desktop, Codex and your terminal one local render queue. Submit a take from any of them, follow it in the Mac menu bar and open the result in Finder. The worker runs one job at a time, asks MLX-Serve to release each idle model and exits when the queue empties.

Already happy making one clip at a time? Keep using [MLX-Serve](https://github.com/ddalcu/mlx-serve) directly. These tools are useful when you want to leave several jobs running, pick up in another session or reuse a voice across scripts. They use your existing model library and leave your default chat provider alone.

[The problem behind the project](docs/product/problem-statement-local-media.md) · [Who it helps and how to judge it](docs/product/positioning-statement-local-media.md) · [What we test](docs/specs/render-test-plan.md)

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

## Queue a short advert

```sh
mlx-serve-tools status
mlx-serve-tools submit voice 'I used to think Dad was mad.' --voice vivian --instructions 'Amused at first, then softer and more reflective.'
mlx-serve-tools submit sound 'TrackType: SFX. Waves breaking on a shingle beach at dawn' --seconds 8
mlx-serve-tools submit video 'Low tracking shot of a red fox bounding through snow at dawn' --quality preview
mlx-serve-tools jobs
```

Each submission returns an ID. Run `mlx-serve-tools jobs ID` for progress, logs and absolute output paths. Use `cancel ID` to stop one job. After an interruption, inspect the queue and use `resume` to retry interrupted jobs. Retries get separate output folders. A failed job needs a new submission after its underlying issue is resolved.

| Task | Option | MLX-Serve model ID |
|---|---|---|
| British speech | `emma`, `george`, `cove` (Emma and Isabella blended) | `ddalcu/Kokoro-82M-MLX-Serve` |
| Directed speech | `ryan`, `aiden`, `serena`, `vivian` | `mlx-community/Qwen3-TTS-12Hz-1.7B-CustomVoice-bf16` |
| Voice design | `design` with `--instructions` | `mlx-community/Qwen3-TTS-12Hz-1.7B-VoiceDesign-8bit` |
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
| `mlx_submit` | Queue a job with `kind` and `input`. Optional fields include `seed`, `reference`, `voice`, `instructions`, `seconds` and `quality` |
| `mlx_save_voice` | Save a finished synthetic voice job by `id` under a unique `name` |
| `mlx_voices` | List saved reference names. Pass one as `reference` without `voice` or `instructions` |
| `mlx_jobs` | List recent jobs or inspect one `id` |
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

## Licence

[MIT](LICENSE) covers this repository. MLX-Serve and downloaded models have separate terms. Review the relevant model licences before publishing commercial work, including [LTX](https://huggingface.co/ddalcu/LTX-2.5-MLX-Serve-8bit/blob/main/LICENSE.md) and [Stable Audio](https://huggingface.co/ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve/blob/main/LICENSE.md).
