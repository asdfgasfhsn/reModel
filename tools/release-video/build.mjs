// Build the page: node build.mjs DATA.json --out DIR [--shots FILE] [--ref GITREF] [--unreleased]
//                                [--allow-placeholder] [--skip-claims] [--silent] [--no-footage]
// Stages 1-4 of the pipeline: claims check, narration (spoken lines from the speech
// server named by TTS_URL, cached), footage (the footage stage runs missing shots in the
// player), art and stills scaled to their on-stage size, the page itself.
// Writes DIR/page/index.html (+ assets), DIR/claims.txt, DIR/timeline.json, DIR/narration.wav.
import { readFileSync, writeFileSync, mkdirSync, copyFileSync, existsSync, rmSync, symlinkSync, readdirSync } from 'node:fs';
import { execFileSync, spawnSync } from 'node:child_process';
import { dirname, resolve, isAbsolute, basename } from 'node:path';
import { REPO, TOOL_DIR, fontDir, needTools } from './lib/paths.mjs';
import { timeline, offGrid } from './lib/timeline.mjs';
import { narrate } from './lib/tts.mjs';
import { mixNarration } from './lib/audio.mjs';
import { parseFrameTxt, findBindRow } from './lib/frametxt.mjs';
import { numberRows, layoutMarkers, placementArgs, checkPlacement } from './lib/annotate.mjs';
import { shoot, binaries, frameFiles } from './shoot.mjs';

import { validateShots, parseSize } from './lib/shots.mjs';
import { runClaims } from './claims.mjs';
import { frameFolderState, imageSize, makePlaceholder, frameExt } from './footage.mjs';

const COLOR = /^(#[0-9a-fA-F]{6}|[a-z]{3,20})$/;
const KINDS = { release: ['footage', 'compare', 'menu', 'terminal', 'list'], fixes: ['footage', 'compare', 'list'] };

// The shots a beat shows: one, a footage beat's parts in turn, or a compare beat's two.
const beatShots = b => b.kind === 'footage' ? (b.parts ? b.parts.map(p => p.shot) : [b.shot]) : b.kind === 'compare' ? b.shots || [] : [];
export const MIN_S = 20, MAX_S = 45;

export async function build(argv) {
  const a = argv;
  const opt = n => { const i = a.indexOf(n); return i >= 0 ? a[i + 1] : undefined; };
  const dataFile = resolve(a[0] || '');
  const out = resolve(opt('--out') || '');
  if (!a[0] || !opt('--out') || !existsSync(dataFile)) throw new Error('usage: node build.mjs DATA.json --out DIR [--shots FILE] [--ref GITREF] [--unreleased] [--allow-placeholder]');
  needTools();
  const data = JSON.parse(readFileSync(dataFile, 'utf8'));
  const shotsFile = resolve(opt('--shots') || dataFile.replace(/\.json$/, '.shots.json'));
  const shotsDoc = existsSync(shotsFile) ? JSON.parse(readFileSync(shotsFile, 'utf8')) : { shots: [] };
  const errors = [];

  // ---- structure
  if (!KINDS[data.template]) throw new Error(`template must be release or fixes, not ${data.template}`);
  if (!/^\d+\.\d+\.\d+$/.test(data.version || '')) throw new Error('version must be x.y.z');
  const e = validateShots(shotsDoc); errors.push(...e.map(x => 'shots: ' + x));
  const shots = Object.fromEntries((shotsDoc.shots || []).map(s => [s.name, s]));
  (data.beats || []).forEach((b, i) => {
    const at = `beats[${i}]`;
    if (!KINDS[data.template].includes(b.kind)) errors.push(`${at}: kind ${b.kind} is not allowed in the ${data.template} template`);
    for (const n of beatShots(b)) if (!shots[n]) errors.push(`${at}: shot "${n}" is not in the shots file`);
    if (b.kind === 'footage' && b.parts) {
      if (b.shot || b.annotate) errors.push(`${at}: a beat has parts or one shot (annotations need one shot)`);
      if (!Array.isArray(b.parts) || b.parts.length < 2 || b.parts.length > 4) errors.push(`${at}: parts is a list of two to four { shot, label }`);
      else if (new Set(b.parts.map(p => shots[p.shot]?.size)).size > 1) errors.push(`${at}: the shots of one beat must be the same size`);
    }
    if (b.plate && !['x', 'w', 'bottom'].every(k => Number.isFinite(b.plate[k]))) errors.push(`${at}: plate needs {x,w,bottom}`);
    if (b.kind === 'list' && data.beats.filter(x => x.kind === 'list').length > 1) errors.push('at most one list beat a video');
    if (b.annotate && b.kind !== 'footage') errors.push(`${at}: annotate belongs to a footage beat`);
    if (b.kind === 'terminal' && !b.say) errors.push(`${at}: a terminal beat needs a say line (its caption)`);
  });
  if (data.template === 'fixes' && (data.beats.length < 2 || data.beats.length > 3)) errors.push('a fixes video has two or three beats');
  if (data.template === 'release' && !data.hook?.window) errors.push('release hook needs a window {x,y,w,h} (the frame art\'s see-through hole)');
  if (!data.hook?.version || !data.hook?.headline || !(data.hook?.say || data.hook?.lead)) errors.push('hook needs version, headline and say (the lead line, spoken)');
  if (data.beats?.some(b => b.kind === 'footage') && !Number.isFinite(data.safe?.bottom)) errors.push('a footage beat needs safe.bottom (pixels kept clear of captions at the bottom)');
  (data.beats || []).forEach((b, i) => { if (b.id !== undefined && !/^[a-z0-9-]+$/.test(b.id)) errors.push(`beats[${i}]: id must be [a-z0-9-]+`); });
  for (const [k, sh] of Object.entries(shots)) if (sh.placeholder?.kind === 'solid' && sh.placeholder.color !== undefined && !COLOR.test(sh.placeholder.color)) errors.push(`shot ${k}: placeholder color must be #rrggbb or a named colour`);
  if (errors.length) throw new Error(errors.join('\n'));

  // ---- claims (every string a viewer reads or hears, the say lines included)
  mkdirSync(out, { recursive: true });
  if (!a.includes('--skip-claims')) {
    const r = runClaims(dataFile, { ref: opt('--ref'), unreleased: a.includes('--unreleased'), out: `${out}/claims.txt` });
    if (r.errors.length) throw new Error('claims check failed:\n' + r.errors.map(x => '  ' + x).join('\n') + `\n(claims table: ${out}/claims.txt)`);
    console.log(`claims: ${r.table.length} strings, all sourced`);
  }

  // ---- narration: the speech server's audio for each say line (cached), or silence
  const nar = a.includes('--silent') ? { base: null, speech: {}, settings: null } : await narrate(data, process.env, { log: console.log });
  const speechSecs = Object.fromEntries(Object.entries(nar.speech).map(([k, v]) => [k, v.seconds]));
  const tl = timeline(data, speechSecs);
  if (tl.seconds < MIN_S || tl.seconds > MAX_S) errors.push(`length is ${tl.seconds.toFixed(1)} s (${tl.bars} bars); ${MIN_S} to ${MAX_S} s is allowed`);
  for (const o of offGrid(tl)) errors.push(`every cut must land on a beat (a multiple of 30 frames): ${o}`);
  if (errors.length) throw new Error(errors.join('\n'));

  // ---- art
  const page = `${out}/page`;
  rmSync(page, { recursive: true, force: true });
  for (const d of ['art', 'ui']) mkdirSync(`${page}/${d}`, { recursive: true });
  const expand = p => p.replace(/\$ART\b/g, () => { if (!process.env.ART) throw new Error('an asset path uses $ART; set ART=DIR'); return process.env.ART; });
  const place = p => { const x = expand(p); return isAbsolute(x) ? x : existsSync(resolve(dirname(dataFile), x)) ? resolve(dirname(dataFile), x) : resolve(REPO, x); };
  const artUrl = {}, artSrc = {};
  for (const [key, p] of Object.entries(data.assets || {})) {
    const src = place(p);
    if (!existsSync(src)) throw new Error(`asset ${key}: ${src} does not exist`);
    artSrc[key] = src;
    // Scaled to the stage once, here, so the browser shows it 1:1. A logo keeps its own shape.
    const keep = /^logo/.test(key);
    execFileSync('magick', [src + '[0]', '-background', 'none', '-filter', 'Lanczos', '-resize', keep ? '1040x' : '1920x1080!', `${page}/art/${key}.png`]);
    artUrl[key] = `art/${key}.png`;
  }
  for (const k of [data.hook?.art, data.end?.logo].filter(Boolean)) if (!artUrl[k]) throw new Error(`asset "${k}" is not in assets`);

  // ---- footage: run the shots whose folders are not complete (the footage stage), then check them
  let placeholder = false;
  const used = new Set((data.beats || []).flatMap(beatShots));
  const shotInfo = {};
  for (const name of used) {
    const s = shots[name], dir = `${out}/footage/${name}`, ext = frameExt(s), size = parseSize(s.size);
    let st = frameFolderState(dir, s);
    if (s.placeholder) {
      placeholder = true;
      if (!a.includes('--allow-placeholder')) throw new Error(`shot ${name} is a placeholder; pass ALLOW_PLACEHOLDER=1 for a test render, never for a release video`);
      if (st.have !== s.count || !st.contiguous || !existsSync(`${dir}/.placeholder`)) {
        const art = s.placeholder.kind === 'art' ? `${page}/art/${s.placeholder.asset}.png` : null;
        if (art && !existsSync(art)) throw new Error(`shot ${name}: placeholder asset ${s.placeholder.asset} is not in assets`);
        makePlaceholder(s, dir, art); writeFileSync(`${dir}/.placeholder`, ''); st = frameFolderState(dir, s);
      }
    } else if (!a.includes('--no-footage')) {
      shoot(s, { out, expand: p => place(p) });
      st = frameFolderState(dir, s);
    }
    if (st.have < s.count || !st.contiguous) throw new Error(`shot ${name}: ${dir} holds ${st.have} of ${s.count} ${ext} frames (000000.${ext} up); the footage stage has not run`);
    const sz = imageSize(`${dir}/000000.${ext}`);
    if (sz.w !== size.w || sz.h !== size.h) throw new Error(`shot ${name}: frames are ${sz.w}x${sz.h}, the shot says ${s.size}`);
    if (size.w > 1920 || size.h > 1080) throw new Error(`shot ${name}: ${s.size} is larger than the stage (frames are shown 1:1)`);
    shotInfo[name] = { dir: `footage/${name}`, count: s.count, ext, w: size.w, h: size.h };
  }

  // ---- annotations: the frame's real bind lines, and where the player drew each lamp over this footage
  const beats = JSON.parse(JSON.stringify(data.beats || []));
  beats.forEach((b, i) => {
    if (!b.annotate) return;
    const A = b.annotate, at = `beats[${i}].annotate`, shot = shots[b.shot];
    if (!artSrc[A.frame]) throw new Error(`${at}: frame "${A.frame}" is not in assets`);
    const txtFile = artSrc[A.frame].replace(/\.[a-z]+$/i, '.txt');
    if (!existsSync(txtFile)) throw new Error(`${at}: the frame's text file ${txtFile} does not exist`);
    const frame = parseFrameTxt(readFileSync(txtFile, 'utf8'));
    if (!A.plate || !['x', 'w', 'bottom'].every(k => Number.isFinite(A.plate[k]))) throw new Error(`${at}: plate {x,w,bottom} is required (its height follows its content)`);
    // The lamp boxes are where the player drew them over this shot: its own layout code, for the shot's
    // window size and flags (the frame stretches to the picture, so the art's boxes are not the drawn ones).
    const img = frameFiles(resolve(place(shot.frame.dir)), shot.frame.name)[0];
    if (resolve(img).replace(/\.\w+$/, '') !== artSrc[A.frame].replace(/\.\w+$/, '')) throw new Error(`${at}: frame "${A.frame}" is not the frame of shot ${b.shot} (${img})`);
    const pr = spawnSync(`${REPO}/tools/capped`, [binaries().remodel, ...placementArgs(shot, img)], { encoding: 'utf8' });
    if (pr.status !== 0) throw new Error(`${at}: remodel bezel check --placement failed (exit ${pr.status}): ${pr.stderr || pr.stdout}`);
    const placed = checkPlacement(JSON.parse(pr.stdout), b.shot);
    mkdirSync(`${out}/ui`, { recursive: true });
    writeFileSync(`${out}/ui/placement-${b.id || i}.json`, JSON.stringify(placed, null, 1) + '\n');
    A.lamps = placed.lamps; A.picture = placed.picture; A.placement = { fit: placed.fit, frame: placed.frame };
    let last = -1;
    const rows = numberRows((A.rows || []).map(r => {
      const row = findBindRow(frame, r.bind);
      if (row.at <= last) throw new Error(`${at}: row "${r.bind}" is out of order: rows follow the .txt's order, outer lamp first`);
      last = row.at;
      for (const t of row.lamps) if (!placed.lamps[t]) throw new Error(`${at}: row "${r.bind}" drives ${t}, which the player does not place in this window`);
      return row;
    }));
    A.rows = rows;
    const drivenN = new Map();
    for (const r of rows) for (const t of r.lamps) drivenN.set(t, r.n);
    A.markers = layoutMarkers([...drivenN].map(([name, n]) => ({ name, n, ...placed.lamps[name] })));
    A.cols = A.cols ?? (rows.length > 3 ? 2 : 1);
  });

  // ---- menu stills and terminal output
  beats.forEach((b, i) => {
    if (b.kind === 'menu') {
      b._stills = b.stills.map((s, k) => {
        const dst = `ui/${b.id || 'beat' + (i + 1)}-${k}.png`, [w, h] = (s.show || s.crop?.split(',').slice(2).join(',') || '1000,640').split(',').map(Number);
        const f = s.file && place(s.file);
        if (f && existsSync(f)) {
          const crop = s.crop ? ['-crop', s.crop.split(',').slice(2).join('x') + '+' + s.crop.split(',').slice(0, 2).join('+'), '+repage'] : [];
          execFileSync('magick', [f, ...crop, '-filter', 'Lanczos', '-resize', `${w}x${h}!`, `${page}/${dst}`]);
        } else if (s.placeholder) {
          placeholder = true;
          if (!a.includes('--allow-placeholder')) throw new Error(`menu still ${s.file || k} is a placeholder; pass ALLOW_PLACEHOLDER=1 for a test render`);
          const label = String(s.label || 'menu still');
          if (label.startsWith('@')) throw new Error(`menu still label "${label}" starts with @ (ImageMagick would read a file)`);
          execFileSync('magick', ['-size', `${w}x${h}`, `xc:#0a0f18`, '-fill', 'white', '-pointsize', '36', '-gravity', 'center', '-annotate', '0', label, `${page}/${dst}`]);
        } else throw new Error(`menu still ${s.file}: not found at ${f}`);
        return { url: dst, w, h };
      });
    }
    if (b.kind === 'terminal') {
      const o = b.output;
      if (o.capture) {
        // The command's real report, captured now, from the frame's own folder so the shown command is the one that ran.
        const img = artSrc[o.capture.frame];
        if (!img) throw new Error(`terminal capture: frame "${o.capture.frame}" is not in assets`);
        const want = `remodel bezel check ${basename(img)} --game ${o.capture.game}`;
        if (b.command.text !== want) throw new Error(`terminal command "${b.command.text}" is not what the build runs ("${want}")`);
        const r = spawnSync(`${REPO}/tools/capped`, [binaries().remodel, 'bezel', 'check', basename(img), '--game', o.capture.game], { cwd: dirname(img), encoding: 'utf8' });
        if (r.status !== 0 || !/0 errors, 0 warnings\s*$/.test(r.stdout || '')) throw new Error(`remodel bezel check did not report 0 errors, 0 warnings (exit ${r.status}):\n${r.stdout}${r.stderr}`);
        mkdirSync(`${out}/ui`, { recursive: true });
        writeFileSync(`${out}/ui/bezel-check.txt`, r.stdout);
        o.lines = r.stdout.replace(/\n+$/, '').split('\n');
      } else if (o.file) {
        const f = existsSync(resolve(out, o.file)) ? resolve(out, o.file) : place(o.file);
        if (!existsSync(f)) throw new Error(`terminal output ${o.file} not found`);
        o.lines = readFileSync(f, 'utf8').replace(/\n+$/, '').split('\n');
      } else if (o.placeholder) {
        placeholder = true;
        if (!a.includes('--allow-placeholder')) throw new Error('terminal output is a placeholder; pass ALLOW_PLACEHOLDER=1 for a test render');
      } else throw new Error('terminal output needs a capture or a file (real output) or placeholder:true with lines');
      // Lines left out are marked, never rewritten: elide is a list of [first, last] output line numbers (from 0).
      if (o.elide?.length) {
        const gone = new Set(), mark = new Set();
        for (const [x, y] of o.elide) { for (let n = x; n <= y; n++) gone.add(n); mark.add(x); }
        o.lines = o.lines.flatMap((l, n) => gone.has(n) ? (mark.has(n) ? [(/^\s*/.exec(l)[0]) + '...'] : []) : [l]);
      }
      b._keys = (b.key || []).map((k, n) => {
        const line = o.lines.findIndex(l => l.trim().startsWith(k.line));
        if (line < 0) throw new Error(`terminal key ${n + 1}: no output line starts with "${k.line}"`);
        return { line, term: k.term, text: k.text };
      });
    }
  });

  // ---- page
  const exported = { ...data, beats, shotInfo, artUrl, placeholder };
  const narrated = Object.keys(nar.speech).length > 0;
  if (Object.keys(nar.speech).length) mixNarration(tl, nar.speech, `${out}/narration.wav`);
  else rmSync(`${out}/narration.wav`, { force: true });
  writeFileSync(`${page}/data.js`, `window.DATA=${JSON.stringify(exported)};\nwindow.TL=${JSON.stringify(tl)};\n`);
  for (const f of ['video.css', 'video.js']) copyFileSync(`${TOOL_DIR}/template/${f}`, `${page}/${f}`);
  copyFileSync(`${TOOL_DIR}/template/${data.template}.html`, `${page}/index.html`);
  symlinkSync(fontDir(), `${page}/fonts`);
  mkdirSync(`${out}/footage`, { recursive: true });
  symlinkSync(`${out}/footage`, `${page}/footage`);
  writeFileSync(`${out}/timeline.json`, JSON.stringify({ ...tl, placeholder, narrated, voice: nar.settings }, null, 1));
  console.log(`build: ${tl.bars} bars, ${tl.frames} frames, ${tl.seconds.toFixed(2)} s; ${narrated ? 'narrated (' + nar.settings.voice + ')' : 'silent'}; page ${page}/index.html${placeholder ? ' (PLACEHOLDER footage)' : ''}`);
  return { out, page, tl, data: exported, placeholder, narrated, narration: nar };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  build(process.argv.slice(2)).catch(e => { console.error('build: ' + e.message); process.exit(1); });
}
