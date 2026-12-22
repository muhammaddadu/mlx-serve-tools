// Embedded at compile time. Keep the app's encoder and weights in one place.
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { accessSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';

const base = 'http://127.0.0.1:11234';
const generator = '/Applications/MLX-Serve.app/Contents/Resources/agent-skills/mlx-serve/gen.mjs';

const kokoro = 'ddalcu/Kokoro-82M-MLX-Serve';
const voices = {emma:'bf_emma', george:'bm_george', cove:'bf_emma,bf_isabella'};
const qwen = 'mlx-community/Qwen3-TTS-12Hz-1.7B-';
const sizes = {preview:[768,448,49], standard:[1024,576,97], hd:[1920,1088,73]};
function jobFor({kind, input, voice, reference, instructions, quality, seconds, lyrics, seed}, path) {
  const common = {id:'render',seed:seed ?? 42};
  if (kind === 'voice') {
    if (reference != null) {
      if (!/^[a-z0-9][a-z0-9-]{0,47}$/.test(reference)) throw new Error("Invalid reference");
      const directory = join(dirname(path), '..', '..', 'voices');
      const file = join(directory, reference + '.wav');
      const stat = lstatSync(file);
      if (!lstatSync(directory).isDirectory() || !stat.isFile() || stat.size > 4000000)
        throw new Error("Invalid reference file");
      return {...common,type:'speech',input,language:'english',model:qwen+'Base-8bit',
        ref_audio:readFileSync(file).toString('base64')};
    }
    const speaker = voice ?? 'emma';
    if (Object.hasOwn(voices,speaker))
      return {...common,type:'speech',input,model:kokoro,voice:voices[speaker]};
    const design = speaker === 'design';
    return {...common,type:'speech',input,language:'english',
      model:qwen + (design ? 'VoiceDesign-8bit' : 'CustomVoice-bf16'),
      voice:design ? undefined : speaker, instructions:instructions || undefined};
  }
  if (kind === 'music') {
    return {...common,type:'music',model:'ACE-Music/ACE-Music-V1-Flash',
      prompt:input,duration_seconds:seconds ?? 30,
      ...(lyrics == null ? {instrumental:true} : {lyrics})};
  }
  if (kind === 'sound') return {...common,type:'sound',prompt:input,duration_seconds:seconds ?? 5,
    model:'ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve'};
  if (kind !== 'video') throw new Error('Invalid media type');
  const [width,height,num_frames] = sizes[quality ?? 'standard'];
  return {...common,type:'video',model:'ddalcu/LTX-2.5-MLX-Serve-8bit',prompt:input,width,height,num_frames,
    decoder:'diffusion',steps:8,pipeline:'one_stage',cfg_scale:1,stg_scale:0};
}

async function api(route, body) {
  const result = await fetch(base + route, {signal:AbortSignal.timeout(5000),redirect:'error',
    ...(body ? {method:'POST', headers:{'Content-Type':'application/json'},body:JSON.stringify(body)} : {})});
  if (!result.ok) throw new Error(route + ' returned ' + result.status);
  return result.json();
}
async function inventory() {
  const {data} = await api('/v1/models');
  return data.map(({id,capabilities,state,loaded,bytes_resident}) => ({id,capabilities,state,loaded,bytes_resident}));
}
function checkRuntime(){
  accessSync(generator);
  for (const tool of ['ffmpeg','ffprobe']) execFileSync(tool,['-version'],{stdio:'ignore'});
}
function statusError(e) {return e.cause?.code || e.message;}
async function status(){
  const data = {online:false, url:base, rendererReady:false};
  try { checkRuntime(); data.rendererReady=true; } catch(e) { data.rendererError=statusError(e); }
  try { data.models=await inventory(); data.online=true; } catch(e) { data.error=statusError(e); }
  console.log(JSON.stringify(data));
}

let cancelled = false;
let child;
for (const signal of ['SIGTERM','SIGINT']) process.on(signal, () => {
  cancelled = true;
  child?.kill('SIGTERM');
});

async function generate(spec) {
    child = spawn(process.execPath,[generator,'batch',spec,'--keep-loaded'],{
      stdio:['ignore','ignore','pipe'], env:{HOME:process.env.HOME,PATH:process.env.PATH,MLX_SERVE_URL:base}
    });
    child.stderr.setEncoding('utf8');
    child.stderr.on('data', line => {
      for (const [,s,t] of line.matchAll(/(\d+)\/(\d+)\s+\d+s/g))
        console.log(JSON.stringify({type:'progress',step:+s,total:+t}));
      if (/fail|error|missing/i.test(line)) console.error(line.trim().slice(-500));
    });
    const [code] = await once(child,'close');
    child = undefined;
    if (cancelled || code !== 0) throw new Error(cancelled ? 'Cancelled' : 'MLX-Serve generation failed');
}

const local = {
  checkRuntime, inventory, generate,
  release: options => api('/v1/unload-model',options)
};

export async function render(path, out, service = local){
  service.checkRuntime();
  const job = jobFor(JSON.parse(readFileSync(path,'utf8')), path);
  const models = await service.inventory();
  const model = models.find(m=>m.id===job.model && m.state!=='remote');
  if (!model) throw new Error('Model missing from MLX-Serve: ' + job.model);
  if (models.some(m=>m.loaded || ['loading','unloading','ready'].includes(m.state)))
    throw new Error('Another model is resident. Wait for it to unload before submitting.');
  if (cancelled) throw new Error('Cancelled');
  mkdirSync(out, {mode:0o700});
  const tmp = mkdtempSync(join(out,'.work-'));
  const spec = join(tmp,'spec.json');
  const ext = job.type === 'video' ? '.mp4' : '.wav';
  const media = join(tmp,job.id+ext);
  let started = false;
  try {
    writeFileSync(spec,JSON.stringify({out:tmp,jobs:[job]}),{mode:0o600});
    started = true;
    await service.generate(spec);
    const probe = JSON.parse(execFileSync('ffprobe',['-v','error','-show_streams','-show_format','-of','json',media],{stdio:['ignore','pipe','pipe']}));
    const video = probe.streams.find(s=>s.codec_type==='video');
    if (!(Number(probe.format.duration)>0) || !probe.streams.some(s=>s.codec_type==='audio') ||
      (job.type==='video' && (video?.width!==job.width || video.height!==job.height || +video.nb_frames!==job.num_frames)))
      throw new Error('Incomplete output');
    execFileSync('ffmpeg',['-v','error','-xerror','-nostdin','-i',media,'-f','null','-']);
    renameSync(media,join(out,job.id+ext));
  } finally {
    try { rmSync(tmp,{recursive:true,force:true}); }
    catch(e) { console.error("Could not clear render scratch files: "+statusError(e)); }
    if (started) {
      for (let attempt=0;attempt<3;attempt++) {
        try {
          const data=await service.release({model:job.model,if_idle:true});
          if (data.model?.loaded===false) break;
          if (attempt===2) console.error("Model still loaded. Check status before the next job.");
        } catch(e) {
          if (attempt===2) console.error('Check idle release: '+statusError(e));
        }
        await pause(350);
      }
    }
  }
}

export async function unload(model, service = local){
  const current = (await service.inventory()).find(m => m.id === model && m.state !== 'remote');
  if (!current) throw new Error('Unknown local model ID');
  if (current.state !== 'unloaded') {
    const result = await service.release({model,if_idle:true});
    if (result.model?.loaded !== false) throw new Error('Release unconfirmed. Check status.');
  }
  console.log(JSON.stringify({model,loaded:false}));
}
export async function main([path, out]) {
try {
  if (path === 'status') await status();
  else if (path === 'unload') await unload(out);
  else await render(path, out);
}
catch(e){console.error(statusError(e));process.exitCode=1;}
}
