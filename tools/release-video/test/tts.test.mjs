import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, existsSync, readdirSync, rmSync, mkdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

// The cache lives under out/; point it at a folder of this test's own before the module reads it.
const root = resolve(fileURLToPath(import.meta.url), '../../../../out/scratch');
mkdirSync(root, { recursive: true });
const tmp = mkdtempSync(`${root}/rv-tts-test-`);
process.env.RELEASE_VIDEO_OUT_ROOT = tmp.replace(/\/scratch\/.*/, '/scratch/') + tmp.split('/').pop();
const { ttsUrl, ttsKey, wavSeconds, synth, narrate, sayLines, narrationSettings, ttsDir } = await import('../lib/tts.mjs');

// A one-second 24 kHz mono 16-bit WAV.
function wav(seconds = 1) {
  const n = 24000 * seconds * 2, b = Buffer.alloc(44 + n);
  b.write('RIFF', 0); b.writeUInt32LE(36 + n, 4); b.write('WAVE', 8); b.write('fmt ', 12); b.writeUInt32LE(16, 16);
  b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(24000, 24); b.writeUInt32LE(48000, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34);
  b.write('data', 36); b.writeUInt32LE(n, 40);
  return b;
}
const fakeFetch = (calls, body = wav(2), ok = true) => async (url, init) => { calls.push({ url, init }); return { ok, status: ok ? 200 : 500, arrayBuffer: async () => body }; };
const S = { model: 'kokoro', voice: 'am_puck', speed: 1 };

test('the server comes from TTS_URL only; nothing is baked in', () => {
  assert.equal(ttsUrl({}), null);
  assert.equal(ttsUrl({ TTS_URL: '' }), null);
  assert.equal(ttsUrl({ TTS_URL: 'http://h:8880/' }), 'http://h:8880');
  assert.throws(() => ttsUrl({ TTS_URL: 'ftp://h' }));
  assert.throws(() => ttsUrl({ TTS_URL: 'http://h; rm' }));
});
test('the cache key changes with text, voice, speed and model, and with nothing else', () => {
  const k = ttsKey({ text: 'a', ...S });
  assert.match(k, /^[0-9a-f]{64}$/);
  assert.equal(k, ttsKey({ text: 'a', ...S }));
  for (const o of [{ text: 'b' }, { voice: 'x' }, { speed: 1.1 }, { model: 'other' }]) assert.notEqual(k, ttsKey({ text: 'a', ...S, ...o }));
});
test('wavSeconds reads the header and refuses other data', () => {
  assert.equal(wavSeconds(wav(3)), 3);
  assert.throws(() => wavSeconds(Buffer.from('not a wav file at all, certainly not one, no')));
});
test('synth asks the server once, then serves the cache', async () => {
  const calls = [];
  const a = await synth('Hello there', S, 'http://h:8880', { fetchImpl: fakeFetch(calls) });
  assert.equal(a.cached, false); assert.equal(a.seconds, 2);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].url, 'http://h:8880/v1/audio/speech');
  assert.deepEqual(JSON.parse(calls[0].init.body), { model: 'kokoro', voice: 'am_puck', input: 'Hello there', response_format: 'wav', speed: 1 });
  const b = await synth('Hello there', S, 'http://h:8880', { fetchImpl: fakeFetch(calls) });
  assert.equal(b.cached, true); assert.equal(calls.length, 1);
  await synth('Hello there', { ...S, speed: 1.2 }, 'http://h:8880', { fetchImpl: fakeFetch(calls) });
  assert.equal(calls.length, 2);                      // another speed is another file
  assert.equal(readdirSync(ttsDir()).filter(n => n.endsWith('.wav')).length, 2);
});
test('a failing server or a non-WAV answer is an error and caches nothing', async () => {
  await assert.rejects(synth('Fail one', S, 'http://h', { fetchImpl: fakeFetch([], wav(), false) }), /HTTP 500/);
  await assert.rejects(synth('Fail two', S, 'http://h', { fetchImpl: fakeFetch([], Buffer.from('<html>' + 'x'.repeat(60))) }), /not a WAV/);
  assert.equal(readdirSync(ttsDir()).filter(n => n.includes('.tmp')).length, 0);
});
test('say lines are found in the hook, the beats and the end; narrate is silent without a server', async () => {
  const data = { hook: { say: { text: 'h' } }, beats: [{ id: 'a', say: { text: 'x' } }, { kind: 'list' }], end: { say: { text: 'e' } } };
  assert.deepEqual(sayLines(data), [{ id: 'hook', text: 'h' }, { id: 'a', text: 'x' }, { id: 'end', text: 'e' }]);
  assert.deepEqual((await narrate(data, {})).speech, {});
  assert.deepEqual(narrationSettings({}), { model: 'kokoro', voice: 'am_puck', speed: 1 });
  assert.throws(() => narrationSettings({ narration: { speed: 9 } }));
});
test('cleanup', () => { rmSync(tmp, { recursive: true, force: true }); assert.ok(!existsSync(tmp)); });
