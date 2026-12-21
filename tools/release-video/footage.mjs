// Footage frames: check that a shot's frame folder is complete, or draw stand-in
// frames for a placeholder shot so the pipeline runs without game footage.
// The real capture stage (remodel-play --shot-frames on a headless sway) is a
// later stage; it writes the same folders. Frames are never committed.
import { existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { parseSize } from './lib/shots.mjs';

const okColor = c => { if (!/^(#[0-9a-fA-F]{6}|[a-z]{3,20})$/.test(c)) throw new Error(`placeholder color "${c}" must be #rrggbb or a named colour`); return c; };
export const frameExt = s => s.ext || (s.placeholder ? 'jpg' : 'png');

export function frameFolderState(dir, shot) {
  if (!existsSync(dir)) return { have: 0 };
  const ext = frameExt(shot);
  const names = readdirSync(dir).filter(n => n.endsWith('.' + ext)).sort();
  return { have: names.length, contiguous: names.every((n, i) => n === `${String(i).padStart(6, '0')}.${ext}`) };
}

export function imageSize(file) {
  const out = execFileSync('magick', ['identify', '-format', '%w %h', `${file}[0]`], { encoding: 'utf8' }).trim().split(' ').map(Number);
  return { w: out[0], h: out[1] };
}

// art: path of an image to use for { kind: "art" }.
export function makePlaceholder(shot, dir, art) {
  const { w, h } = parseSize(shot.size);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  const ext = frameExt(shot), q = ext === 'jpg' ? ['-q:v', '2'] : [];
  const p = shot.placeholder;
  // A bar sliding along the top makes frames differ, so a held frame or a wrong index shows up in review.
  const bar = `[1:v]format=rgba[b];[0:v]scale=${w}:${h}:flags=lanczos,format=rgba[a];[a][b]overlay=x='mod(n*10,main_w-120)':y=30,format=yuv420p`;
  const src = p.kind === 'art'
    ? ['-loop', '1', '-framerate', '57.5', '-i', art]
    : ['-f', 'lavfi', '-i', `color=c=${okColor(p.color || '#223355').replace('#', '0x')}:s=${w}x${h}:r=57.5`];
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', ...src, '-f', 'lavfi', '-i', 'color=c=0xffe03a:s=120x16:r=57.5', '-filter_complex', bar,
    '-frames:v', String(shot.count), '-start_number', '0', ...q, `${dir}/%06d.${ext}`]);
}
