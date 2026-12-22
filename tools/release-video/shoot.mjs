// The footage stage: run each shot of the shots file in the player and fill
// out/release-video/VERSION/footage/NAME/ with NNNNNN.png from 000000.
//
//   recording   remodel --game G --rom rom recording from-tour TOUR --file F   (a built-in tour or an --input script),
//               or the shot's own .rmrec
//   frames      tools/lock render -- tools/headless-sway -- remodel-play --replay F --replay-here --fast --frames N
//               --shot-frames DIR:FROM --shot-size WxH --bezel NAME --lighting subtle --edge-glow auto --no-splash
//               with the frame's files copied into the run's private $XDG_DATA_HOME/remodel/bezels/
//               (a built-in frame: nothing copied, --bezel auto, the data folder empty as on a new install)
//
// Both run through tools/capped (a memory cap). The binaries are the release builds
// named by REMODEL_BIN and REMODEL_PLAY_BIN (default: release/remodel and release/remodel-play
// under CARGO_TARGET_DIR, or target/). A shot is skipped when its folder is complete and was made by
// the same command, recording and frame files. Frames are never committed.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync, realpathSync } from 'node:fs';
import { dirname, isAbsolute, resolve } from 'node:path';
import { REPO } from './lib/paths.mjs';
import { parseSize, recordingArgs, playArgs } from './lib/shots.mjs';

const sha = b => createHash('sha256').update(b).digest('hex');
const fileSha = f => sha(readFileSync(f));

export function binaries(env = process.env) {
  const t = env.CARGO_TARGET_DIR ? resolve(env.CARGO_TARGET_DIR) : `${REPO}/target`;
  return { remodel: env.REMODEL_BIN || `${t}/release/remodel`, play: env.REMODEL_PLAY_BIN || `${t}/release/remodel-play` };
}

// The bezel frame's files: NAME.png|webp (one image) and NAME.txt (optional).
export function frameFiles(dir, name) {
  const img = ['png', 'webp'].map(e => `${dir}/${name}.${e}`).find(existsSync);
  if (!img) throw new Error(`no ${name}.png or ${name}.webp in ${dir}`);
  const txt = `${dir}/${name}.txt`;
  return existsSync(txt) ? [img, txt] : [img];
}

// The wrapper the sway runs: copy the frame's files into the private bezels folder, then exec the player.
export const WRAPPER = 'n=$1; shift; dest="$XDG_DATA_HOME/remodel/bezels"; mkdir -p "$dest" || exit 1; i=0; while [ $i -lt $n ]; do cp "$1" "$dest"/ || exit 1; shift; i=$((i+1)); done; exec "$@"';

function run(cmd, args, label) {
  const r = spawnSync(cmd, args, { stdio: ['ignore', 'inherit', 'inherit'], env: process.env });
  if (r.status !== 0) throw new Error(`${label} failed (${cmd} exit ${r.status}${r.signal ? ', ' + r.signal : ''})`);
}

// expand: turns "$ART/x" into a path (the data file's own rule); rom: the rom folder.
export function shoot(shot, { out, expand, rom = `${REPO}/rom`, log = console.log }) {
  const bin = binaries();
  for (const [k, p] of Object.entries(bin)) if (!existsSync(p)) throw new Error(`${k} binary ${p} does not exist: build the release binaries, or set REMODEL_BIN and REMODEL_PLAY_BIN`);
  const dir = `${out}/footage/${shot.name}`, ext = shot.ext || 'png';
  if (ext !== 'png') throw new Error(`shot ${shot.name}: the player writes PNG (ext must be png)`);
  const size = parseSize(shot.size);
  const fdir = resolve(expand(shot.frame.dir));
  const files = frameFiles(fdir, shot.frame.name);

  // ---- the recording
  let rec = null;
  if (shot.live) { /* the player runs the input script itself */ }
  else if (shot.recording) rec = isAbsolute(shot.recording) ? shot.recording : resolve(REPO, shot.recording);
  else {
    mkdirSync(`${out}/recordings`, { recursive: true });
    const key = sha(JSON.stringify([shot.game, shot.tour ?? shot.input, shot.tour != null ? 0 : shot.from + shot.count, fileSha(bin.remodel)])).slice(0, 16);
    rec = `${out}/recordings/${shot.game}-${key}.rmrec`;
    if (!existsSync(rec)) {
      log(`footage: recording ${shot.game} ${shot.tour ?? 'input'} -> ${rec}`);
      run(`${REPO}/tools/lock`, ['emulate', '--', `${REPO}/tools/capped`, bin.remodel, ...recordingArgs(shot, { rom, file: rec })], `recording for ${shot.name}`);
    }
  }
  if (rec && !existsSync(rec)) throw new Error(`shot ${shot.name}: recording ${rec} does not exist`);

  // ---- is the folder already this shot?
  const args = playArgs(shot, { rom, recording: rec, dir });
  // A built-in frame is the player's own: nothing is copied, so the run's data folder stays empty.
  const copied = shot.frame.builtin ? [] : files;
  const sig = sha(JSON.stringify({ args, play: fileSha(bin.play), rec: rec ? fileSha(rec) : null, frame: files.map(fileSha), builtin: !!shot.frame.builtin }));
  const marker = `${dir}/.shot.json`;
  const have = existsSync(dir) ? readdirSync(dir).filter(n => /^\d{6}\.png$/.test(n)).length : 0;
  if (have >= shot.count && existsSync(marker) && JSON.parse(readFileSync(marker, 'utf8')).sig === sig) { log(`footage: ${shot.name}: up to date`); return dir; }

  // ---- frames
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  log(`footage: ${shot.name}: ${shot.count} frames of ${shot.game} from frame ${shot.from} (${shot.size})`);
  const secs = String(Math.min(3600, 600 + Math.ceil((shot.from + shot.count) / 20)));
  run(`${REPO}/tools/lock`, ['render', '--', `${REPO}/tools/headless-sway`, '-r', `${Math.max(size.w, 1280)}x${Math.max(size.h, 720)}@60Hz`, '-t', secs, '--',
    'sh', '-c', WRAPPER, 'sh', String(copied.length), ...copied, `${REPO}/tools/capped`, bin.play, ...args], `player for ${shot.name}`);

  // The player writes a perf log beside the recording it replays; it is not wanted.
  if (rec && existsSync(`${dirname(rec)}`)) for (const n of readdirSync(dirname(rec))) if (n.endsWith('.perf.log') && dirname(rec).startsWith(out)) rmSync(`${dirname(rec)}/${n}`, { force: true });

  // ---- tidy: frames numbered from 000000, exactly `count` of them
  let names = readdirSync(dir).filter(n => /^\d+\.png$/.test(n)).sort();
  if (!names.length) throw new Error(`shot ${shot.name}: the player wrote no frames to ${dir}`);
  const first = parseInt(names[0], 10);
  if (first !== 0) { for (const n of names) renameSync(`${dir}/${n}`, `${dir}/${String(parseInt(n, 10) - first).padStart(6, '0')}.png`); names = readdirSync(dir).filter(n => /^\d+\.png$/.test(n)).sort(); }
  names.slice(shot.count).forEach(n => rmSync(`${dir}/${n}`));
  if (names.length < shot.count) throw new Error(`shot ${shot.name}: ${names.length} of ${shot.count} frames written`);
  writeFileSync(marker, JSON.stringify({ sig, recording: rec, from: shot.from, count: shot.count }) + '\n');
  return dir;
}

// node shoot.mjs SHOTS.json --out DIR [--only NAME] [--art DIR]   (the build runs this stage itself; this runs it alone)
if (import.meta.url === `file://${process.argv[1]}`) {
  const a = process.argv.slice(2), opt = n => { const i = a.indexOf(n); return i >= 0 ? a[i + 1] : undefined; };
  const doc = JSON.parse(readFileSync(a[0], 'utf8')), out = resolve(opt('--out') || '');
  if (!a[0] || !opt('--out')) { console.error('usage: node shoot.mjs SHOTS.json --out DIR [--only NAME]'); process.exit(2); }
  const expand = p => p.replace(/\$ART\b/g, () => { if (!process.env.ART) throw new Error('a path uses $ART; set ART=DIR'); return process.env.ART; });
  try { for (const s of doc.shots.filter(x => !x.placeholder && (!opt('--only') || x.name === opt('--only')))) shoot(s, { out, expand }); }
  catch (e) { console.error('shoot: ' + e.message); process.exit(1); }
}
