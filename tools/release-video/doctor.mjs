// make release-video-doctor: checks the tools a release video needs and fetches
// what is missing into out/release-video/cache/ (git-ignored): a pinned
// chrome-headless-shell and the OFL fonts, each verified against the hash in
// pins.json. Requests are plain GETs of the pinned URLs: nothing about the
// project is sent. Exit 0 when everything is in place, 1 otherwise.
import { createHash } from 'node:crypto';
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync, rmSync, chmodSync } from 'node:fs';
import { ttsUrl } from './lib/tts.mjs';
import { CACHE, pins, chromePath, fontDir, chromeMarker, sha256File } from './lib/paths.mjs';

const sha = buf => createHash('sha256').update(buf).digest('hex');
const problems = [];
const ok = (what, detail = '') => console.log(`  ok       ${what}${detail ? '  ' + detail : ''}`);
const bad = (what, why) => { problems.push(`${what}: ${why}`); console.log(`  MISSING  ${what}  ${why}`); };

function tool(name, args, label = name) {
  const r = spawnSync(name, args, { encoding: 'utf8' });
  if (r.error || r.status !== 0) return bad(label, `not found or not working (${name} ${args.join(' ')})`);
  ok(label, (r.stdout || r.stderr).split('\n')[0].slice(0, 60));
}

async function get(url) {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
  return Buffer.from(await r.arrayBuffer());
}

async function fetchVerified(label, url, want, dest) {
  if (existsSync(dest) && sha(readFileSync(dest)) === want) return ok(label, 'cached');
  process.stdout.write(`  fetching ${label} ...\n`);
  try {
    const buf = await get(url);
    const got = sha(buf);
    if (got !== want) return bad(label, `hash ${got} is not the pinned ${want}; not stored`);
    writeFileSync(dest, buf);
    ok(label, 'fetched, hash verified');
  } catch (e) { bad(label, e.message); }
}

console.log('release-video-doctor');
tool('node', ['--version']);
tool('ffmpeg', ['-version']);
tool('ffprobe', ['-version']);
tool('magick', ['-version'], 'ImageMagick (magick)');
tool('unzip', ['-v'], 'unzip');

mkdirSync(fontDir(), { recursive: true });
const p = pins();
for (const f of p.fonts) await fetchVerified(f.file, f.url, f.sha256, `${fontDir()}/${f.file}`);

const zip = `${CACHE}/chrome-headless-shell-${p.chrome.version}.zip`;
if (existsSync(chromePath()) && chromeMarker()?.zip === p.chrome.sha256 && chromeMarker().binary === sha256File(chromePath())) {
  ok('chrome-headless-shell', `${p.chrome.version}, cached`);
} else if (!process.env.CHROME) {
  await fetchVerified(`chrome-headless-shell ${p.chrome.version} (about 130 MB)`, p.chrome.url, p.chrome.sha256, zip);
  if (existsSync(zip)) {
    try {
      rmSync(`${CACHE}/chrome-headless-shell-linux64`, { recursive: true, force: true });
      execFileSync('unzip', ['-q', '-o', zip, '-d', CACHE]);
      chmodSync(chromePath(), 0o755);
      writeFileSync(`${CACHE}/chrome.verified`, JSON.stringify({ zip: p.chrome.sha256, binary: sha256File(chromePath()) }) + '\n');
      rmSync(zip);
      ok('chrome-headless-shell', `${p.chrome.version} unpacked`);
    } catch (e) { bad('chrome-headless-shell', 'unpack failed: ' + e.message); }
  }
} else ok('chrome-headless-shell', `CHROME=${process.env.CHROME} (not the pinned build)`);

// Narration is optional: TTS_URL names a local OpenAI-style speech server (Kokoro). Not having it is a note, not a problem.
if (process.env.TTS_URL) {
  try {
    const base = ttsUrl();
    const r = await fetch(`${base}/v1/models`, { signal: AbortSignal.timeout(5000) });
    r.ok ? ok('speech server', `${base} answers`) : console.log(`  note     speech server ${base} answered HTTP ${r.status}; the build will fail narrating`);
  } catch (e) { console.log(`  note     speech server not reachable (${e.message}); the build will fail narrating`); }
} else console.log('  note     TTS_URL is not set: videos will be silent (set TTS_URL=http://HOST:PORT for narration)');

console.log(problems.length ? `\n${problems.length} problem(s); fix them and run again.` : '\nall in place.');
process.exit(problems.length ? 1 : 0);
