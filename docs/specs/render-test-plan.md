# What a render must guarantee

One Mac may be serving another client. The highest risks are interrupting that work, losing a take and claiming success for a file nobody can play.

| What the user can rely on | Test and level | Risk |
| --- | --- | --- |
| A bad final entry queues nothing. A valid batch keeps shot order, the whole directed passage and independent sound lengths. | `mcp_smoke.py` submits invalid requests. `queue_smoke.py` runs the example through the CLI. `render.test.mjs` checks the payload the model receives. Integration | High |
| Six simultaneous submissions all finish, with at most one renderer active. Cancelling a waiting job never starts it. | `queue_smoke.py` runs separate CLI processes and an exclusive renderer. Integration | High |
| After an unexpected worker exit, a live child keeps its slot. A retry preserves the earlier attempt. | `queue_smoke.py` interrupts a worker midway through a render and resumes it. Integration | High |
| A saved voice survives cleanup. A second save cannot replace it, even by accident. | `queue_smoke.py` checks both the source job and the retained audio. Integration | High |
| A client can retrieve progress and settings without receiving the script. A path cannot stand in for a job ID or voice name. | `mcp_smoke.py` communicates over stdio. Rust validation tests cover invalid combinations. Contract and unit | High |
| A resident model blocks a new render. The tool requests idle release only for its own model. Bad output fails the job. | Renderer tests use a local stand-in for the generator and real media probes. Integration | High |
| A saved synthetic voice can read a new line through MCP. The result plays after the client exits and the server returns to idle. | `live_voice.py` exercises a real Mac with Kokoro and Qwen Base. End to end | High |

## Before merging

Run the offline suite in the README. Keep real filesystem operations, locks, process boundaries, JSON-RPC and media decoding. Stand-ins replace inference so the suite can run without weights. Preserve behaviour through refactors. A new optional tool, a changed error message or a reordered JSON object should not break a test.

## Before releasing

Run the live voice check on an idle Mac. For changes to video or sound, render a representative clip, check dimensions and duration, then watch and listen. A decodable file can still have a grid across the picture or a poor accent. Confirm the menu agrees with the queue, and verify that a fresh local client can discover the tools.

The tests cover concurrency, recovery, path boundaries and accidental disclosure. They make no hardware speed or memory ceiling claim. If the job format changes, include an old queue fixture and verify recovery before release. Keep secrets, prompts from real projects, weights and private renders out of the repository.

## Local trial on 20 December 2026

On one M5 Max with 128 GB of unified memory, a fresh MCP connection looked up three completed IDs and FFmpeg decoded the returned files in full.

| Take | Output | Duration |
| --- | --- | --- |
| Breaking wave | 1920 × 1088 MP4, 73 frames | 3.04 s |
| British narration | WAV | 5.38 s |
| Alarm clock | WAV | 4.00 s |

The first lookup exposed a bug. Opening the output folder in Finder could put `.DS_Store` first in the list of exports. The regression tests reproduce that condition in a running job and in a previously saved record. The worker now accepts only a regular, non-empty media file with the expected name for that job type.

In a separate test, the client disconnected immediately after submitting a revised voiceover. The worker finished the new line using the saved guide after deletion of the source job. Both WAVs decoded and MLX-Serve released the models. These checks establish file delivery and recovery. Listen to the lines to judge how closely they match.


## Five files in one MCP request

On the same Mac, `mlx_generate` accepted [the sample batch](../../examples/first-light.json). A client polled `mlx_jobs` by batch ID. The two LTX previews each had 49 frames at 768 × 448. VoiceDesign returned a continuous 10.4-second performance. Stable Audio returned six and two seconds of sound. FFmpeg decoded all five files. The final status reported no loaded models.

The narrator chuckled at the opening, but the requested southern English accent drifted. Listen before saving a voice. The sample targets a delivery style and doesn’t include Rose’s reference audio.
