// Stage 4: stills. Builds the page, captures about a dozen frames, judges the
// layout of every settled one (lib/layout.mjs), re-captures three to prove the
// page is deterministic, and writes the contact sheet and the phone-size sheet.
//   node stills.mjs DATA.json --out DIR [build options]
// Writes DIR/stills/NNNNNN.png, DIR/sheet.png, DIR/sheet-phone.png, DIR/stills/layout.txt.
// Exit 1 on any layout violation or any difference between two captures of a frame.
import { readFileSync, writeFileSync, mkdirSync, rmSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { capture } from './capture.mjs';
import { build } from './build.mjs';
import { checkLayout } from './lib/layout.mjs';
import { stillFrames, settled, clock } from './lib/timeline.mjs';

const pad = n => String(n).padStart(6, '0');
const md5 = f => createHash('md5').update(readFileSync(f)).digest('hex');

export async function stills(argv) {
  const b = await build(argv);
  const dir = `${b.out}/stills`;
  rmSync(dir, { recursive: true, force: true });
  const frames = stillFrames(b.tl);
  if (b.data.beats.some(x => x.kind === 'footage') && !Number.isFinite(b.data.safe?.bottom)) throw new Error('a footage beat needs safe.bottom');
  const safeBottom = b.data.safe?.bottom ?? 0;
  const layoutFrames = new Set(frames.filter(f => settled(b.tl, f)));
  const violations = [];
  await capture({ page: `${b.page}/index.html`, out: dir, mode: 'stills', frames,
    onFrame: async (f, ev) => {
      if (!layoutFrames.has(f)) return;
      const items = await ev('window.LAYOUT()');
      for (const v of checkLayout(items, { safeBottom })) violations.push(`frame ${f} (${clock(f)}): ${v}`);
    } });
  writeFileSync(`${dir}/layout.txt`, violations.length ? violations.join('\n') + '\n' : `layout ok: ${layoutFrames.size} settled frames checked\n`);

  // Determinism: three frames again, in a second browser, byte for byte.
  const again = [frames[0], frames[Math.floor(frames.length / 2)], frames[frames.length - 1]];
  const dir2 = `${b.out}/stills-again`;
  rmSync(dir2, { recursive: true, force: true });
  await capture({ page: `${b.page}/index.html`, out: dir2, mode: 'stills', frames: again.slice().reverse() });
  const differ = again.filter(f => md5(`${dir}/${pad(f)}.png`) !== md5(`${dir2}/${pad(f)}.png`));
  rmSync(dir2, { recursive: true, force: true });
  if (differ.length) violations.push(`frames ${differ.join(', ')} differ between two captures: the page is not deterministic`);

  // Sheets: the stills as captured, and the same scaled to a phone's 390 px width (view at 1:1).
  mkdirSync(`${dir}/phone`, { recursive: true });
  const files = frames.map(f => `${dir}/${pad(f)}.png`);
  for (const f of frames) execFileSync('magick', [`${dir}/${pad(f)}.png`, '-filter', 'Lanczos', '-resize', '390x', `${dir}/phone/${pad(f)}.png`]);
  const tile = (list, geo, cols, outFile) => execFileSync('magick', ['montage', ...list.flatMap((f, i) => ['-label', `${frames[i]}  ${clock(frames[i])}`, f]), '-tile', `${cols}x`, '-geometry', geo, '-background', '#101018', '-fill', 'white', '-pointsize', '16', outFile]);
  tile(files, '480x270+4+4', 4, `${b.out}/sheet.png`);
  tile(frames.map(f => `${dir}/phone/${pad(f)}.png`), '390x219+4+4', 6, `${b.out}/sheet-phone.png`);

  if (violations.length) { console.error('stills: FAILED\n' + violations.map(v => '  ' + v).join('\n')); throw Object.assign(new Error('stills failed'), { reported: true }); }
  console.log(`stills: ${frames.length} frames, layout ok on ${layoutFrames.size}, three frames identical on recapture\n  ${b.out}/sheet.png\n  ${b.out}/sheet-phone.png`);
  return b;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  stills(process.argv.slice(2)).catch(e => { if (!e.reported) console.error('stills: ' + e.message); process.exit(1); });
}
