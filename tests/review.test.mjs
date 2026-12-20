import { test } from 'node:test';
import assert from 'node:assert/strict';
import { plan, preflight, withRelease } from '../plugins/mlx-serve-tools/skills/mlx-review/scripts/review.mjs';

const text = "It's a quiet morning in Bath.";
const groups = plan('voices', text);
const rows = groups.map(([job]) => ({id:job.model, loaded:false, state:'unloaded', capabilities:['audio']}));

test('compare like for like with a different, synthetic reference script', () => {
  const [takes, qwen] = groups;
  assert.equal(takes.length, 4);
  assert.deepEqual(takes.slice(0,3).map(t => t.voice), ['bf_emma','bm_george','bf_emma,bf_isabella']);
  assert.notEqual(takes.at(-1).input, text);
  assert.equal(takes.at(-1).id, 'SyntheticReference');
  assert.ok([...takes.slice(0,3), ...qwen].every(t => t.input === text));
  assert.equal(plan('kokoro',text).flat().length, 3);
  assert.throws(() => plan('voices','  '));
  assert.throws(() => plan('other',text));
});

test('valid LTX sizes and frame ladder', () => {
  for (const mode of ['preview','video']) {
    const [[job]] = plan(mode, text);
    assert.equal(job.width % 32, 0);
    assert.equal(job.height % 32, 0);
    assert.equal(job.num_frames % 8, 1);
    assert.equal(job.prompt, text);
    assert.equal(job.type, 'video');
  }
});

test('check all models before running a batch', () => {
  preflight(groups, rows);
  assert.throws(() => preflight(groups, rows.slice(0,1)), /Missing/);
  assert.throws(() => preflight(groups, [rows[0], {...rows[1], state:'remote'}]), /Missing/);
  assert.throws(() => preflight(groups, [rows[0], {...rows[1], capabilities:['chat']}]), /Missing/);
  for (const state of ['loading','ready','unloading'])
    assert.throws(() => preflight(groups, [...rows,{ id:'other',state }]), /resident/);
});

test('only release the selected model if idle, on either success or failure', async () => {
  const calls = [];
  const request = async (route, body) => {
    calls.push([route,body]);
    return { model:{loaded:false} };
  };
  assert.equal(await withRelease('test', () => 'ok',request), 'ok');
  await assert.rejects(withRelease('test', async () => { throw new Error('interrupted'); },request),/interrupted/);
  assert.deepEqual(calls, Array(2).fill(['/v1/unload-model',{model:'test',if_idle:true}]));
});
