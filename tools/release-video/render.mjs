// Stages 6 and 7: render and finish. Builds, runs the stills check (a video is not
// rendered from a page that fails it), captures every frame into ffmpeg, then
// checks the file with ffprobe and writes the poster and youtube.txt.
//   node render.mjs DATA.json --out DIR [build options] [--max-mb N] [--finish-only]
// --finish-only skips the capture and re-finishes an existing MP4 (after fixing the finish stage).
// Writes DIR/reModel-VERSION.mp4 (silent: MUSIC=1 is reserved for a later stage),
// reModel-VERSION-poster.webp/.png, youtube.txt, report.txt.
import { writeFileSync, statSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { capture } from './capture.mjs';
import { stills } from './stills.mjs';
import { FPS_NUM, FPS_DEN, clock } from './lib/timeline.mjs';
import { youtubeText } from './lib/youtube.mjs';

export async function render(argv) {
  const a = argv;
  const opt = n => { const i = a.indexOf(n); return i >= 0 ? a[i + 1] : undefined; };
  if (process.env.MUSIC && process.env.MUSIC !== '0') throw new Error('MUSIC=1 is reserved: the synth is a later stage, and a video stays silent until the owner has approved music');
  const b = await stills(a);
  const v = b.data.version, mp4 = `${b.out}/reModel-${v}.mp4`;
  if (!a.includes('--finish-only')) await capture({ page: `${b.page}/index.html`, out: mp4, mode: 'render', ffmpegOut: mp4 });

  // ---- finish: specs by ffprobe
  const probe = JSON.parse(execFileSync('ffprobe', ['-v', 'error', '-count_frames', '-select_streams', 'v:0', '-show_entries', 'stream=width,height,r_frame_rate,nb_read_frames,codec_name,pix_fmt,profile:format=duration', '-show_streams', '-of', 'json', mp4], { encoding: 'utf8' }));
  const s = probe.streams[0], dur = +probe.format.duration;
  const problems = [];
  if (s.width !== 1920 || s.height !== 1080) problems.push(`size ${s.width}x${s.height}, want 1920x1080`);
  if (s.r_frame_rate !== `${FPS_NUM}/${FPS_DEN}`) problems.push(`frame rate ${s.r_frame_rate}, want ${FPS_NUM}/${FPS_DEN}`);
  if (+s.nb_read_frames !== b.tl.frames) problems.push(`${s.nb_read_frames} frames, want ${b.tl.frames} (120 x ${b.tl.bars} bars)`);
  if (s.codec_name !== 'h264' || s.pix_fmt !== 'yuv420p') problems.push(`codec ${s.codec_name} ${s.pix_fmt}, want h264 yuv420p`);
  if (dur < 20 || dur > 30) problems.push(`duration ${dur.toFixed(2)} s, want 20 to 30`);
  const all = JSON.parse(execFileSync('ffprobe', ['-v', 'error', '-show_entries', 'stream=codec_type', '-of', 'json', mp4], { encoding: 'utf8' }));
  if (all.streams.some(x => x.codec_type === 'audio')) problems.push('the file has an audio track; videos are silent until music is approved');
  const mb = statSync(mp4).size / 1e6, cap = +(opt('--max-mb') || process.env.MAX_MB || 100);
  if (mb > cap) problems.push(`${mb.toFixed(1)} MB is over the cap of ${cap} MB`);

  // ---- poster and a sheet cut from the finished file
  const poster = `${b.out}/reModel-${v}-poster`;
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', mp4, '-frames:v', '1', `${poster}.png`]);
  execFileSync('magick', [`${poster}.png`, '-quality', '88', `${poster}.webp`]);
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', mp4, '-vf', `select='not(mod(n\\,120))',scale=480:-1,tile=5x${Math.ceil(b.tl.frames / 120 / 5)}`, '-frames:v', '1', `${b.out}/reModel-${v}-sheet.png`]);

  const yt = youtubeText(b.data);
  writeFileSync(`${b.out}/youtube.txt`, (b.placeholder ? '# PLACEHOLDER BUILD: footage is stand-in art. Do not upload.\n\n' : '') + yt.text);
  const report = [`reModel ${v} video report`, `file    ${mp4}  ${mb.toFixed(1)} MB  ${dur.toFixed(2)} s  ${clock(b.tl.frames)}`,
    `spec    ${s.width}x${s.height} ${s.r_frame_rate} ${s.codec_name} ${s.pix_fmt}, ${s.nb_read_frames} frames (${b.tl.bars} bars), silent`,
    `claims  ${b.out}/claims.txt`, `stills  ${b.out}/sheet.png, sheet-phone.png`, ...yt.notes.map(n => 'note    ' + n),
    b.placeholder ? 'WARNING placeholder footage: a test render, not a release video' : 'footage real', problems.length ? 'FAILED  ' + problems.join('; ') : 'specs ok'].join('\n') + '\n';
  writeFileSync(`${b.out}/report.txt`, report);
  console.log(report);
  if (problems.length) throw Object.assign(new Error('finish checks failed'), { reported: true });
  return b;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  render(process.argv.slice(2)).catch(e => { if (!e.reported) console.error('render: ' + e.message); process.exit(1); });
}
