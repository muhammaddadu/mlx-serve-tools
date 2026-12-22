import {test} from 'node:test';
import assert from 'node:assert/strict';
import {execFileSync, spawnSync} from 'node:child_process';
import {mkdtempSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';

const check = fileURLToPath(new URL('../plugins/mlx-serve-tools/skills/mlx-review/scripts/check-audio.py',import.meta.url));

test('picture revisions can change the picture but must preserve the approved mix and sync', t=>{
  const dir = mkdtempSync(join(tmpdir(),'mlx-revision-'));
  t.after(()=>rmSync(dir,{recursive:true,force:true}));
  const make = (name,args)=>execFileSync('ffmpeg',['-v','error',...args,name],{cwd:dir});
  make('original.mp4',['-f','lavfi','-i','color=red:s=96x96:r=24:d=1','-f','lavfi','-i','sine=duration=1','-c:a','aac']);
  make('new.mp4',['-i','original.mp4','-vf','negate','-c:a','copy']);
  make('quiet.mp4',['-i','original.mp4','-af','volume=0.1','-c:v','copy']);
  make('late.mp4',['-i','original.mp4','-itsoffset','0.25','-i','original.mp4','-map','0:v','-map','1:a','-c','copy']);
  const compare = file=>spawnSync('python3',[check,'original.mp4',file],{cwd:dir,encoding:'utf8'});
  const updated=compare('new.mp4');
  assert.equal(updated.status,0,updated.stderr);
  for (const file of ['quiet.mp4','late.mp4']) {
    const result=compare(file);
    assert.notEqual(result.status,0);
    assert.match(result.stderr,/samples|offset/);
  }
});
