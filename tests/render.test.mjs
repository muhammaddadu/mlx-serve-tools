import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync, mkdirSync, writeFileSync, readFileSync, readdirSync, rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {execFileSync} from 'node:child_process';
import {render, unload} from '../src/render.mjs';

const speaker = 'ddalcu/Kokoro-82M-MLX-Serve';
const base = 'mlx-community/Qwen3-TTS-12Hz-1.7B-Base-8bit';

function fixture(t, spec = {kind:'voice',input:'Hello.'}) {
  const home = mkdtempSync(join(tmpdir(),'mlx-test-'));
  t.after(()=>rmSync(home,{recursive:true,force:true}));
  const dir = join(home,'queue','job');
  mkdirSync(dir,{recursive:true});
  const input = join(dir,'input.json'), out = join(dir,'output');
  writeFileSync(input,JSON.stringify(spec));
  const releases = [], generated = [];
  const models = [speaker,base].map(id=>({id,loaded:false,state:'unloaded'}));
  const service = {
    checkRuntime(){},
    inventory:async()=>models,
    async generate(path) {
      const {out,jobs:[job]} = JSON.parse(readFileSync(path));
      generated.push(job);
      // Generate a decodable audio stream independently of the inference app.
      tone(join(out,job.id+'.wav'));
    },
    async release(request) {
      releases.push(request);
      return {model:{loaded:false}};
    }
  };
  return {home,out,service,models,generated,releases,start:()=>render(input,out,service)};
}

function tone(path) {
  execFileSync('ffmpeg',['-v','error','-f','lavfi','-i','sine=frequency=330:duration=2','-ar','24000',path]);
}

test('a resident chat model blocks generation and stays loaded', async t=>{
  const f = fixture(t);
  f.models.push({id:'chat',loaded:true,state:'ready'});
  await assert.rejects(f.start());
  assert.equal(f.generated.length,0);
  assert.deepEqual(f.releases,[]);
});

test('new script reaches Qwen with the exact saved guide, and only the playable take remains', async t=>{
  const f = fixture(t,{kind:'voice',reference:'harbour',input:'A different line.'});
  const folder = join(f.home,'voices');
  mkdirSync(folder);
  const guide = join(folder,'harbour.wav');
  tone(guide);
  await f.start();
  const [job] = f.generated;
  assert.equal(job.input,'A different line.');
  assert.equal(job.model,base);
  assert.ok(Buffer.from(job.ref_audio,'base64').equals(readFileSync(guide)), 'reference differs');
  assert.deepEqual(f.releases,[{model:base,if_idle:true}]);
  const files = readdirSync(f.out);
  assert.equal(files.length,1);
  execFileSync('ffmpeg',['-v','error','-xerror','-i',join(f.out,files[0]),'-f','null','-']);
});

test('a generator reporting success with broken audio cannot publish a take',async t=>{
  const f = fixture(t);
  f.service.generate = async path=>{
    const {out,jobs:[job]} = JSON.parse(readFileSync(path));
    writeFileSync(join(out,job.id+'.wav'),'invalid data');
  };
  await assert.rejects(f.start());
  assert.deepEqual(f.releases,[{model:speaker,if_idle:true}]);
  assert.deepEqual(readdirSync(f.out),[]);
});

test('a generator failure releases the requested model and clears temporary files',async t=>{
  const f = fixture(t);
  f.service.generate = async ()=>{ throw new Error('Device unavailable'); };
  await assert.rejects(f.start(),/Device unavailable/);
  assert.deepEqual(f.releases,[{model:speaker,if_idle:true}]);
  assert.deepEqual(readdirSync(f.out),[]);
});

test('a busy server cannot be forced to unload or reported as released', async t=>{
  const f = fixture(t);
  f.models.push({id:'chat',loaded:true,state:'ready'});
  f.service.release = async request=>{
    f.releases.push(request);
    return {model:{loaded:true}};
  };
  await assert.rejects(unload('chat',f.service));
  assert.ok(f.releases.length>0);
  assert.ok(f.releases.every(r=>r.model==='chat' && r.if_idle===true));
});

test('a playable video with missing frames is rejected',async t=>{
  const f = fixture(t,{kind:'video',quality:'preview',input:'Rolling waves'});
  f.models.push({id:'ddalcu/LTX-2.5-MLX-Serve-8bit',loaded:false,state:'unloaded'});
  let rendered = false;
  f.service.generate = async path=>{
    const {out,jobs:[job]} = JSON.parse(readFileSync(path));
    execFileSync('ffmpeg',['-v','error','-f','lavfi','-i',
      `color=size=${job.width}x${job.height}:rate=24:duration=0.5`,
      '-f','lavfi','-i','sine=duration=0.5','-c:v','mpeg4','-c:a','aac',join(out,job.id+'.mp4')]);
    rendered = true;
  };
  await assert.rejects(f.start());
  assert.ok(rendered);
  assert.deepEqual(readdirSync(f.out),[]);
});

test('a directed passage reaches VoiceDesign in one piece with the requested delivery', async t=>{
  const line = 'I thought he was mad. Then I went with him, and I understood.';
  const direction = 'Start amused, then soften and smile.';
  const f = fixture(t,{kind:'voice',voice:'design',input:line,instructions:direction,seed:11});
  const id = 'mlx-community/Qwen3-TTS-12Hz-1.7B-VoiceDesign-8bit';
  f.models.push({id,loaded:false,state:'unloaded'});
  await f.start();
  assert.equal(f.generated.length,1);
  const [job] = f.generated;
  assert.equal(job.model,id);
  assert.equal(job.input,line);
  assert.equal(job.instructions,direction);
  assert.equal(job.seed,11);
});

test('a sound layer keeps its prompt and requested duration', async t=>{
  const prompt = 'TrackType: SFX. A mug set down on a wooden table.';
  const f = fixture(t,{kind:'sound',input:prompt,seconds:2});
  const id = 'ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve';
  f.models.push({id,loaded:false,state:'unloaded'});
  await f.start();
  const [job] = f.generated;
  assert.equal(job.model,id);
  assert.equal(job.prompt,prompt);
  assert.equal(job.duration_seconds,2);
});

test('instrumental music uses ACE-Music even with the effects model installed', async t=>{
  const model = 'ACE-Music/ACE-Music-V1-Flash';
  const f = fixture(t,{kind:'music',input:'Piano and claps',seed:0});
  f.models.push({id:'ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve'}, {id:model});
  await f.start();
  const [job] = f.generated;
  assert.equal(job.model,model);
  assert.equal(job.type,'music');
  assert.equal(job.prompt,'Piano and claps');
  assert.equal(job.seed,0);
  assert.equal(job.duration_seconds,30);
  assert.equal(job.instrumental,true);
  assert.ok(!('lyrics' in job));
  assert.deepEqual(f.releases,[{model,if_idle:true}]);
});

test('sung music keeps section breaks and does not request instrumental mode', async t=>{
  const lyrics = '[Chorus]\nFirst light\nCome swim with me!';
  const f = fixture(t,{kind:'music',input:'Sunshine pop',seconds:45,lyrics});
  f.models.push({id:'ACE-Music/ACE-Music-V1-Flash'});
  await f.start();
  const [job] = f.generated;
  assert.equal(job.duration_seconds,45);
  assert.equal(job.lyrics,lyrics);
  assert.ok(!job.instrumental);
});

test('missing music model never falls back to a sound effect', async t=>{
  const f = fixture(t,{kind:'music',input:'March'});
  f.models.push({id:'ddalcu/Stable-Audio-3-Small-SFX-MLX-Serve'});
  await assert.rejects(f.start(),/ACE-Music/);
  assert.equal(f.generated.length,0);
  assert.equal(f.releases.length,0);
});
