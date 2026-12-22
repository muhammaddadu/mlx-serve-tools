---
name: mlx-review
description: Queue multiple video shots, direct continuous narration, generate instrumental music and sung jingles, create separate sound effects, reuse synthetic voices and compare British narrators on a Mac running MLX-Serve.
---

# MLX Review

For queued jobs, use the local `mlx-serve-tools` MCP connection. Check `mlx_status` for a running server, installed models and idle memory first. Respect the user’s off switch.

## Generate several files

Call `mlx_generate` once for up to 32 named items. Omit groups you don’t need. Keep names short, unique and suitable for the menu bar.

- `shots` takes objects with `name`, `prompt`, optional `quality` and optional `seed`. Describe each shot independently. Repeat details that need to stay consistent.
- `narration` takes objects with `name`, `text` and optional `seed`. Pass the whole passage in one string for each performance. Use `direction` to describe a new voice and how the feeling changes. For an existing Qwen speaker add `voice`. For a saved voice pass only `reference` alongside the text, name and optional seed. Check `mlx_voices` first. Never silently swap a saved voice for a designed voice.
- `sounds` takes objects with `name`, `prompt`, optional `seconds` and optional `seed`. Describe the source, distance and acoustic setting of each layer.
- `music` takes objects with `name`, a style `prompt`, optional `lyrics`, `seconds` and `seed`. Omit lyrics for an instrumental. Submit the backing track and jingle as separate tracks so they can be timed independently.

Follow the returned `batch_id` with `mlx_jobs`. Report individual file paths and any failures by name. Each ID controls one job. If one take needs another try, submit just that take. Deliver separate files. Leave assembly, mixing and export to the user.

## Generate one file

Use `mlx_submit` with one of these combinations.

- Use `kind=voice` and `input` for the script. Use `voice=design` with `instructions` to direct emotion and accent, or choose `vivian`, `ryan`, `serena` or `aiden` with delivery instructions. Synthetic accents can drift. Audition a short line before a long recording.
- For an existing synthetic brand voice call `mlx_voices`. Submit `kind=voice`, `input` and the chosen `reference` name, omitting `voice` and `instructions`. To keep a selected synthetic take on request, call `mlx_save_voice` with its completed job `id` and a new `name`. Use a clean 1–30 second take without music. Verify the name appears in `mlx_voices` and audition a different line before relying on it. The CLI equivalent is `mlx-serve-tools save-voice NAME JOB_ID`. The guide stays on disk after the job is deleted. This is reference-based synthesis. It does not train weights.
- Use `kind=sound` with a concrete sound in `input` and `seconds` from 1 to 30. Make separate layers for ambience, action and transitions.
- Use `kind=music` with a style description in `input` and a target of 5–600 seconds (default 30). Check for `ACE-Music/ACE-Music-V1-Flash` in `mlx_status`. For singing, supply the actual words in `lyrics` with section labels on separate lines. For instrumentals omit that field. Keep speech voices and references out of music jobs. Listen for pronunciation and repeated lines.
- Use `kind=video` with a shot description in `input`. `quality=preview` is a short test, `standard` is 1024×576 and `hd` renders at 1920×1088. Crop four pixels from top and bottom for a 1080p delivery.

For short narration, submit the whole passage as one take. Describe who the narrator is talking to and what changes for them as they tell the story. Keep natural breaths and let the performance set the pace of the edit. If it sounds like separate lines, rewrite the transitions and audition the entire passage again. Keep the clean narration separate from music and effects.

Check `mlx_jobs` with the returned ID for progress and file paths. Use `mlx_cancel` only for a requested job. Resume interrupted work on request with `mlx_resume`. Use `mlx_unload` only for a specific idle model the user wants released. For cleanup preview `mlx-serve-tools clean ID` in the CLI. Only add `--delete` when the user explicitly wants that entire finished job folder deleted, including outputs. If the queue has already accepted a request, inspect its state before retrying.

For a side-by-side voice audition, or when the bridge is unavailable, use the bundled review script. Run `node scripts/review.mjs status` relative to this skill. The helper only contacts the loopback server on port 11234. If it is off, report that and respect the user's off switch. The server must be running on the same Mac. No chat model is required.

Use a fresh absolute output directory outside the plugin and the repo. Pass the exact script or shot description as one quoted argument, or pipe it through standard input using `-` in its place. Keep shell interpolation out of user text.

- `node scripts/review.mjs voices "/absolute/path/to/takes" -` makes the same short script in Emma, George, an Emma/Isabella blend and Qwen Base using a different synthetic reference passage. Use `kokoro` instead of `voices` for only the three stock takes. Keep the synthetic reference distinct from personal training data.
- `node scripts/review.mjs video "/absolute/path/to/shot" -` renders 97 frames at 1024×576. Describe one continuous shot with camera motion, subject, setting and sound. Allow several minutes. Use `preview` for a shorter 49-frame 768×448 check.

Run jobs sequentially. A loaded model can be another person's session or the model driving this thread. If blocked, report it and wait for idle release, or use a separate OpenAI-backed local thread after the model is unloaded. Avoid interrupting unrelated work. Do not change the default provider.

Return playable links to the files. Check the actual sound and picture when possible, identify any edits, and let the user choose their favourite. The local JSON report includes prompts, model IDs and file measurements. Keep it private along with the media unless the user requests sharing.
