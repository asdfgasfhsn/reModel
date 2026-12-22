// Narration: text-to-speech from a local OpenAI-style server (Kokoro). The server
// address is never baked in: it comes from TTS_URL in the environment, and a build
// without it stays silent. A spoken line is cached by the hash of everything that
// decides how it sounds (text, voice, speed and the server's model name), so a
// rebuild asks the server for nothing it has already made.
//
//   POST $TTS_URL/v1/audio/speech   { model, voice, input, response_format: "wav", speed }
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync, renameSync } from 'node:fs';
import { CACHE } from './paths.mjs';

export const DEFAULTS = { model: 'kokoro', voice: 'am_puck', speed: 1.0 };
export const ttsDir = () => `${CACHE}/tts`;

// The server address, or null (silent build). Only http(s) is accepted; a trailing slash is dropped.
export function ttsUrl(env = process.env) {
  const u = (env.TTS_URL || '').trim();
  if (!u) return null;
  if (!/^https?:\/\/[^\s/]+(\/[^\s]*)?$/.test(u)) throw new Error('TTS_URL must be an http(s) URL such as http://host:8880');
  return u.replace(/\/+$/, '');
}

export const narrationSettings = data => {
  const n = data.narration || {};
  const speed = n.speed ?? DEFAULTS.speed;
  if (!(speed >= 0.5 && speed <= 2)) throw new Error('narration.speed must be 0.5 to 2');
  return { model: n.model || DEFAULTS.model, voice: n.voice || DEFAULTS.voice, speed };
};

// sha256 of (text, voice, speed, server model): any change to one makes a new file.
export const ttsKey = ({ text, voice, speed, model }) =>
  createHash('sha256').update(JSON.stringify([String(text), String(voice), Number(speed), String(model)])).digest('hex');
export const ttsFile = s => `${ttsDir()}/${ttsKey(s)}.wav`;

// Length in seconds of a PCM WAV from its header. Throws on anything else.
export function wavSeconds(buf) {
  if (buf.length < 44 || buf.toString('latin1', 0, 4) !== 'RIFF' || buf.toString('latin1', 8, 12) !== 'WAVE') throw new Error('not a WAV file');
  let at = 12, rate = 0, block = 0, bytes = null;
  while (at + 8 <= buf.length) {
    const id = buf.toString('latin1', at, at + 4); let size = buf.readUInt32LE(at + 4);
    if (id === 'fmt ') { rate = buf.readUInt32LE(at + 12); block = buf.readUInt16LE(at + 20); }
    if (id === 'data') { if (size === 0xffffffff || at + 8 + size > buf.length) size = buf.length - at - 8; bytes = size; break; }
    at += 8 + size + (size & 1);
  }
  if (!rate || !block || bytes == null) throw new Error('WAV header unreadable');
  return bytes / block / rate;
}

// Spoken lines in the data object: [{ id, text }] from every node named "say".
export function sayLines(data) {
  const out = [];
  const add = (id, say) => { if (say && typeof say.text === 'string') out.push({ id, text: say.text }); };
  add('hook', data.hook?.say);
  (data.beats || []).forEach((b, i) => add(b.id || `beat${i + 1}`, b.say));
  add('end', data.end?.say);
  return out;
}

// Fetch (or find in the cache) one line. fetchImpl is replaceable for tests.
export async function synth(text, settings, base, { fetchImpl = fetch, log = () => {} } = {}) {
  const file = ttsFile({ text, ...settings });
  if (existsSync(file)) return { file, seconds: wavSeconds(readFileSync(file)), cached: true };
  const r = await fetchImpl(`${base}/v1/audio/speech`, { method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model: settings.model, voice: settings.voice, input: text, response_format: 'wav', speed: settings.speed }) });
  if (!r.ok) throw new Error(`the speech server answered HTTP ${r.status} for "${text.slice(0, 40)}"`);
  const buf = Buffer.from(await r.arrayBuffer());
  const seconds = wavSeconds(buf);   // refuses anything that is not a WAV
  mkdirSync(ttsDir(), { recursive: true });
  const tmp = `${file}.${process.pid}.tmp`;
  writeFileSync(tmp, buf); renameSync(tmp, file);
  log(`tts: ${seconds.toFixed(2)} s  "${text.slice(0, 50)}"`);
  return { file, seconds, cached: false };
}

// All lines of a data object -> { id: { file, seconds } }; {} without a server.
export async function narrate(data, env = process.env, opts = {}) {
  const base = ttsUrl(env);
  if (!base) return { base: null, speech: {}, settings: null };
  const settings = narrationSettings(data), speech = {};
  for (const l of sayLines(data)) speech[l.id] = await synth(l.text, settings, base, opts);
  return { base, speech, settings };
}
