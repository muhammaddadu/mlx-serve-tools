# MLX-Serve Tools

Queue video, speech and sound effects on an Apple Silicon Mac. Use a Rust CLI, a local MCP server, or a voice audition skill for ChatGPT desktop and Codex. All three use the app's existing model library.

The Rust worker schedules one render at a time and exits when the queue empties. The MCP transport uses standard input and output. MLX-Serve owns inference at `http://127.0.0.1:11234`. No model weights ship with this project.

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

For CLI-only use, run `cargo build --release --locked` and use `target/release/mlx-serve-tools` directly.

## Optional Mac menu

With the CLI installed, run `./scripts/install-menu.sh` to compile, locally sign and open `~/Applications/MLX Queue.app`. This requires the Swift compiler from Xcode or Command Line Tools. The menu uses native AppKit controls and the same Rust CLI. The installer does not add a login item.

- Open the stacked play icon to see model memory, cancel a render, resume interrupted jobs or reveal recent job folders in Finder. The counter includes work submitted through this queue. Direct renders in the MLX-Serve app or the review script run separately.
- Open MLX-Serve from the menu. Release an idle model to free memory while keeping the server online. With no loaded models and an empty queue you can request a normal app quit. Check for downloads or work in other clients first. Quitting MLX Queue itself only closes the menu.
- If Node or FFmpeg moves, update the paths in your Codex MCP registration. To rebuild the menu, quit it, move its old app bundle aside and rerun the menu installer.

## Try it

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
| Fourth take in the review skill | Synthetic reference from Kokoro | `mlx-community/Qwen3-TTS-12Hz-1.7B-Base-8bit` |

Video uses 49 frames at 768×448, 97 at 1024×576, or 73 at 1920×1088 respectively. All presets use the distilled single-stage pipeline. An HD shot can take several minutes. Inspect the frames before using them. Crop four pixels from the top and bottom for 1080p. Speech defaults to Emma. A style instruction can influence delivery, but accents and emotion vary with the speaker and seed.

## ChatGPT desktop and Codex

Ask a local thread to use MLX-Serve Tools to queue a render. Use the `mlx-review` skill to compare four voices side by side. This direct comparison runs in the foreground outside the queue. Run it when no other work is in progress. The official `mlx-serve` skill remains available for the app's full API.

| MCP tool | Purpose |
|---|---|
| `mlx_status` | Check the server, dependencies and model residency |
| `mlx_submit` | Queue a job with `kind` and `input`. Optional fields include `seed`, `voice`, `instructions`, `seconds` and `quality` |
| `mlx_jobs` | List recent jobs or inspect one `id` |
| `mlx_cancel` | Cancel the specified `id` |
| `mlx_resume` | Restart pending work and retry interrupted jobs |
| `mlx_unload` | Release a named idle `model` from memory |

Use `mlx-serve-tools mcp` for other local stdio clients. A local chat model is optional. For local reasoning, configure a separate [MLX-Serve provider](https://github.com/ddalcu/mlx-serve/blob/v26.12.6/docs/integrations.md#codex). A thread using a local language model can compete for memory with the media models.

## Memory and privacy

- The helper never starts a stopped MLX-Serve app. It refuses to take over an already resident model, including an idle chat model. Check status and wait or use `mlx-serve-tools unload MODEL_ID`. Busy models refuse release. Keep the app's idle timer enabled as a fallback after cancellation.
- The queue serialises jobs submitted through this tool. Other apps and direct HTTP requests can still access the same server. Avoid concurrent work on that server. Temporary render files are removed on normal completion, failure and cooperative cancellation. A hard kill may leave an incomplete attempt on disk.
- Private job directories live under `~/Library/Application Support/mlx-serve-tools/queue`. They contain the input text, settings, logs and results. To isolate a test set `MLX_TOOLS_HOME` to a dedicated absolute directory. Use `mlx-serve-tools clean ID` to preview deletion. Save any wanted files elsewhere, then run `mlx-serve-tools clean ID --delete` to permanently remove the entire finished job folder. Only the CLI offers deletion. Completed files have no automatic expiry.
- A connected AI client can receive prompts, tool results and paths. For fully local use, run the CLI directly. Only connect trusted clients. The MCP server accepts text, typed parameters and job IDs. It does not accept shell commands or arbitrary input/output paths.

## Test

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
python3 tests/queue_smoke.py target/debug/mlx-serve-tools
python3 tests/mcp_smoke.py target/debug/mlx-serve-tools
node --test tests/*.mjs
```

The queue test uses a fake renderer in a temporary directory. The MCP test checks discovery, read-only status and invalid inputs. Neither creates real media. For a read-only agent evaluation, use `python3 tests/eval_fixture.py /absolute/path/to/mlx-serve-tools` as a temporary MCP server. Ask each question in `tests/evaluation.xml` in a fresh context using only `mlx_jobs`. The fixture creates temporary records and erases them on exit.

## Remove

```sh
codex mcp remove mlx-serve-tools
codex plugin remove mlx-serve-tools@mlx-serve-local
codex plugin marketplace remove mlx-serve-local
```

After pending jobs finish, quit and remove the optional MLX Queue app, remove the installed binary and, if no longer wanted, the `mlx-serve` skill link. Uninstalling the tools leaves the app, models and job history in place.

## Licence

[MIT](LICENSE) covers this repository. MLX-Serve and downloaded models have separate terms. Review the relevant model licences before publishing commercial work, including [LTX](https://huggingface.co/ddalcu/LTX-2.5-MLX-Serve-8bit/blob/main/LICENSE.md) and [Stable Audio](https://huggingface.co/ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve/blob/main/LICENSE.md).
