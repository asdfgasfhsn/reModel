// Build the page: node build.mjs DATA.json --out DIR [--shots FILE] [--ref GITREF] [--unreleased]
//                                [--allow-placeholder] [--skip-claims]
// Stages 1-4 of the pipeline: claims check, shot folders (placeholders drawn if
// asked), art and stills scaled to their on-stage size, the page itself.
// Writes DIR/page/index.html (+ assets), DIR/claims.txt, DIR/timeline.json.
import { readFileSync, writeFileSync, mkdirSync, copyFileSync, existsSync, rmSync, symlinkSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, resolve, isAbsolute } from 'node:path';
import { REPO, TOOL_DIR, fontDir, needTools } from './lib/paths.mjs';
import { timeline, offGrid } from './lib/timeline.mjs';
import { validateShots, parseSize } from './lib/shots.mjs';
import { runClaims } from './claims.mjs';
import { frameFolderState, imageSize, makePlaceholder, frameExt } from './footage.mjs';

const COLOR = /^(#[0-9a-fA-F]{6}|[a-z]{3,20})$/;
const KINDS = { release: ['footage', 'compare', 'menu', 'terminal', 'list'], fixes: ['footage', 'compare', 'list'] };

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
    for (const n of b.kind === 'footage' ? [b.shot] : b.kind === 'compare' ? b.shots || [] : []) if (!shots[n]) errors.push(`${at}: shot "${n}" is not in the shots file`);
    if (b.kind === 'list' && data.beats.filter(x => x.kind === 'list').length > 1) errors.push('at most one list beat a video');
  });
  if (data.template === 'fixes' && (data.beats.length < 2 || data.beats.length > 3)) errors.push('a fixes video has two or three beats');
  if (data.template === 'release' && !data.hook?.window) errors.push('release hook needs a window {x,y,w,h} (the frame art\'s see-through hole)');
  const tl = timeline(data);
  if (tl.seconds < 20 || tl.seconds > 30) errors.push(`length is ${tl.seconds.toFixed(1)} s (${tl.bars} bars); 20 to 30 s is allowed`);
  for (const o of offGrid(tl)) errors.push(`every cut must land on a beat (a multiple of 30 frames): ${o}`);
  if (data.beats?.some(b => b.kind === 'footage') && !Number.isFinite(data.safe?.bottom)) errors.push('a footage beat needs safe.bottom (pixels kept clear of captions at the bottom)');
  (data.beats || []).forEach((b, i) => { if (b.id !== undefined && !/^[a-z0-9-]+$/.test(b.id)) errors.push(`beats[${i}]: id must be [a-z0-9-]+`); });
  for (const [k, sh] of Object.entries(shots)) if (sh.placeholder?.kind === 'solid' && sh.placeholder.color !== undefined && !COLOR.test(sh.placeholder.color)) errors.push(`shot ${k}: placeholder color must be #rrggbb or a named colour`);
  if (errors.length) throw new Error(errors.join('\n'));

  // ---- claims
  mkdirSync(out, { recursive: true });
  if (!a.includes('--skip-claims')) {
    const r = runClaims(dataFile, { ref: opt('--ref'), unreleased: a.includes('--unreleased'), out: `${out}/claims.txt` });
    if (r.errors.length) throw new Error('claims check failed:\n' + r.errors.map(x => '  ' + x).join('\n') + `\n(claims table: ${out}/claims.txt)`);
    console.log(`claims: ${r.table.length} strings, all sourced`);
  }

  // ---- art
  const page = `${out}/page`;
  rmSync(page, { recursive: true, force: true });
  for (const d of ['art', 'ui']) mkdirSync(`${page}/${d}`, { recursive: true });
  const expand = p => p.replace(/\$ART\b/g, () => { if (!process.env.ART) throw new Error('an asset path uses $ART; set ART=DIR'); return process.env.ART; });
  const place = p => { const x = expand(p); return isAbsolute(x) ? x : existsSync(resolve(dirname(dataFile), x)) ? resolve(dirname(dataFile), x) : resolve(REPO, x); };
  const artUrl = {};
  for (const [key, p] of Object.entries(data.assets || {})) {
    const src = place(p);
    if (!existsSync(src)) throw new Error(`asset ${key}: ${src} does not exist`);
    // Scaled to the stage once, here, so the browser shows it 1:1.
    execFileSync('magick', [src + '[0]', '-background', 'none', '-filter', 'Lanczos', '-resize', '1920x1080!', `${page}/art/${key}.png`]);
    artUrl[key] = `art/${key}.png`;
  }
  for (const k of [data.hook?.art, data.end?.art].filter(Boolean)) if (!artUrl[k]) throw new Error(`asset "${k}" is not in assets`);

  // ---- footage
  let placeholder = false;
  const used = new Set((data.beats || []).flatMap(b => b.kind === 'footage' ? [b.shot] : b.kind === 'compare' ? b.shots : []));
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
    }
    if (st.have < s.count || !st.contiguous) throw new Error(`shot ${name}: ${dir} holds ${st.have} of ${s.count} ${ext} frames (000000.${ext} up); the footage stage has not run`);
    const sz = imageSize(`${dir}/000000.${ext}`);
    if (sz.w !== size.w || sz.h !== size.h) throw new Error(`shot ${name}: frames are ${sz.w}x${sz.h}, the shot says ${s.size}`);
    shotInfo[name] = { dir: `footage/${name}`, count: s.count, ext, w: size.w, h: size.h };
  }

  // ---- menu stills and terminal output
  const beats = JSON.parse(JSON.stringify(data.beats || []));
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
          execFileSync('magick', ['-size', `${w}x${h}`, `gradient:#13317a-#0a1a66`, '-fill', 'white', '-pointsize', '36', '-gravity', 'center', '-annotate', '0', label, `${page}/${dst}`]);
        } else throw new Error(`menu still ${s.file}: not found at ${f}`);
        return { url: dst, w, h };
      });
    }
    if (b.kind === 'terminal') {
      if (b.output.file) {
        const f = existsSync(resolve(out, b.output.file)) ? resolve(out, b.output.file) : place(b.output.file);
        if (!existsSync(f)) throw new Error(`terminal output ${b.output.file} not found (the ui stage has not run)`);
        b.output.lines = readFileSync(f, 'utf8').replace(/\n+$/, '').split('\n');
      } else if (b.output.placeholder) {
        placeholder = true;
        if (!a.includes('--allow-placeholder')) throw new Error('terminal output is a placeholder; pass ALLOW_PLACEHOLDER=1 for a test render');
      } else throw new Error('terminal output needs a file (real output) or placeholder:true with lines');
    }
  });

  // ---- page
  const exported = { ...data, beats, shotInfo, artUrl, placeholder };
  writeFileSync(`${page}/data.js`, `window.DATA=${JSON.stringify(exported)};\nwindow.TL=${JSON.stringify(tl)};\n`);
  for (const f of ['video.css', 'video.js']) copyFileSync(`${TOOL_DIR}/template/${f}`, `${page}/${f}`);
  copyFileSync(`${TOOL_DIR}/template/${data.template}.html`, `${page}/index.html`);
  symlinkSync(fontDir(), `${page}/fonts`);
  mkdirSync(`${out}/footage`, { recursive: true });
  symlinkSync(`${out}/footage`, `${page}/footage`);
  writeFileSync(`${out}/timeline.json`, JSON.stringify({ ...tl, placeholder }, null, 1));
  console.log(`build: ${tl.bars} bars, ${tl.frames} frames, ${tl.seconds.toFixed(2)} s; page ${page}/index.html${placeholder ? ' (PLACEHOLDER footage)' : ''}`);
  return { out, page, tl, data: exported, placeholder };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  build(process.argv.slice(2)).catch(e => { console.error('build: ' + e.message); process.exit(1); });
}
