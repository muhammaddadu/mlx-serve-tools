#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import { accessSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';

const origin = 'http://127.0.0.1:11234';
const generator = '/Applications/MLX-Serve.app/Contents/Resources/agent-skills/mlx-serve/gen.mjs';
const stock = 'ddalcu/Kokoro-82M-MLX-Serve';
const clone = 'mlx-community/Qwen3-TTS-12Hz-1.7B-Base-8bit';
const film = 'ddalcu/LTX-2.5-MLX-Serve-8bit';
const reference = 'The sun comes up over the bay at half past five. By then, the boats are already out on the water.';
const usage = 'review.mjs status | (voices|kokoro|video|preview) NEW_FOLDER "text or - for stdin"';

export function plan(mode, text) {
  if (!text?.trim()) throw new Error('Supply a script or shot description.');
  if (mode === 'video' || mode === 'preview') {
    const [width, height, num_frames] = mode === 'video' ? [1024, 576, 97] : [768, 448, 49];
    return [[{ type: 'video', model: film, id: 'shot', prompt: text, width, height, num_frames,
      steps: 8, seed: 42, decoder: 'diffusion', pipeline: 'one_stage', cfg_scale: 1, stg_scale: 0 }]];
  }
  if (!['voices', 'kokoro'].includes(mode)) throw new Error(usage);
  const say = (id, voice, input = text) => ({ id, type: 'speech', model: stock, input, voice, speed: 0.96 });
  const mix = 'bf_emma,bf_isabella';
  const takes = [say('Emma', 'bf_emma'), say('George', 'bm_george'), say('Cove', mix)];
  if (mode === 'kokoro') return [takes];
  takes.push(say('SyntheticReference', mix, reference));
  return [takes, [{ id: 'Qwen', model: clone, type: 'speech', input: text, language: 'english', seed: 42 }]];
}

async function api(path, body) {
  const res = await fetch(origin + path, {
    signal: AbortSignal.timeout(30000), redirect: 'error',
    ...(body ? { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) } : {})
  }).catch(e => { throw new Error('Check MLX-Serve at ' + origin + ' (' + (e.cause?.code ?? e.message) + ')'); });
  if (!res.ok) throw new Error(path + ' returned HTTP ' + res.status);
  return res.json();
}
async function models() {
  return (await api('/v1/models')).data.map(({id, state, loaded, capabilities}) => ({id, state, loaded, capabilities}));
}

export function preflight(groups, rows) {
  const busy = rows.filter(row => row.loaded || ['loading','ready','unloading'].includes(row.state));
  if (busy.length) throw new Error('Model in use or still resident. Wait for release: ' + busy.map(m => m.id).join(', '));
  for (const [job] of groups) {
    const cap = job.type === 'speech' ? 'audio' : 'video';
    if (!rows.some(m => m.id === job.model && m.state === 'unloaded' && m.capabilities.includes(cap)))
      throw new Error('Missing local ' + cap + ' model ' + job.model);
  }
}

export async function withRelease(model, run, request = api) {
  try {
    return await run();
  } finally {
    try {
      const data = await request('/v1/unload-model', { model, if_idle: true });
      if (data.model?.loaded !== false) throw new Error('unconfirmed unload');
    } catch (error) {
      console.error('Could not confirm idle release for ' + model + '. Check MLX-Serve. ' + error.message);
      process.exitCode = 1;
    }
  }
}

function inspect(job, out) {
  const isVideo = job.type === 'video';
  const file = job.id + (isVideo ? '.mp4' : '.wav');
  const path = join(out, file);
  const { streams, format } = JSON.parse(execFileSync('ffprobe', ['-v','error','-show_streams','-show_format','-of','json',path]));
  const video = streams.find(s => s.codec_type === 'video');
  const audio = streams.find(s => s.codec_type === 'audio');
  if (!(Number(format.duration) > 0) || !audio ||
      (isVideo && (video?.width !== job.width || video.height !== job.height || Number(video.nb_frames) !== job.num_frames)))
    throw new Error('Incomplete media: ' + path);
  execFileSync('ffmpeg', ['-nostdin','-v','error','-xerror','-i',path,'-f','null','-']);
  return { ...job, file, seconds: +format.duration, audio: audio.codec_name, video: video?.codec_name };
}

async function main(args) {
  const [mode, dir, value] = args;
  if (mode === 'status') return console.log(JSON.stringify(await models(), null, 2));
  if (mode === '--help') return console.log(usage);
  if (!dir || args.length !== 3) throw new Error(usage);
  const groups = plan(mode, value === '-' ? readFileSync(0, 'utf8').trim() : value);
  const out = resolve(dir);
  accessSync(generator);
  for (const tool of ['ffprobe','ffmpeg']) execFileSync(tool, ['-version'], { stdio: 'ignore' });
  preflight(groups, await models());
  mkdirSync(out, {mode: 0o700});
  const scratch = mkdtempSync(join(tmpdir(), 'mlx-review-'));
  const results = [];
  try {
    for (const jobs of groups) {
      const model = jobs[0].model;
      const transient = structuredClone(jobs);
      if (model === clone) transient[0].ref_audio = readFileSync(join(out, 'SyntheticReference.wav')).toString('base64');
      const spec = join(scratch, 'batch.json');
      writeFileSync(spec, JSON.stringify({out, jobs:transient}), {mode:0o600});
      preflight([jobs], await models());
      await withRelease(model, () => execFileSync(process.execPath, [generator,'batch',spec,'--keep-loaded'], {
        stdio:'inherit', env:{ PATH:process.env.PATH, HOME:process.env.HOME, MLX_SERVE_URL:origin }
      }));
      results.push(...jobs.map(job => inspect(job, out)));
    }
    writeFileSync(join(out, 'review.json'), JSON.stringify(results, null, 2) + '\n', {flag:'wx'});
    for (const take of results) console.log(join(out, take.file), take.seconds + 's');
  } finally {
    rmSync(scratch, { recursive:true, force:true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).catch(error => { console.error(error.message); process.exitCode = 1; });
}
