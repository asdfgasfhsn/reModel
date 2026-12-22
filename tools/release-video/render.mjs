// Stages 6 and 7: render and finish. Builds, runs the stills check (a video is not
// rendered from a page that fails it), captures every frame into ffmpeg, adds the
// narration track (AAC, 48 kHz) when the build was narrated, then checks the file with
// ffprobe and writes the poster, the subtitle file and youtube.txt.
//   node render.mjs DATA.json --out DIR [build options] [--max-mb N] [--finish-only]
// --finish-only skips the capture and re-finishes from DIR/video-silent.mp4.
// Writes DIR/reModel-VERSION.mp4 (narration only: MUSIC=1 is refused, and no game audio),
// reModel-VERSION-poster.webp/.png, reModel-VERSION.srt, youtube.txt, report.txt.
import { writeFileSync, statSync, existsSync, copyFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { capture } from './capture.mjs';
import { stills } from './stills.mjs';
import { FPS_NUM, FPS_DEN, clock, cues } from './lib/timeline.mjs';
import { youtubeText } from './lib/youtube.mjs';
import { srt } from './lib/subtitles.mjs';

// What the finished file must be, as a list of problems (pure, so a test can read it).
export function specProblems({ video, audio, narrated, frames, bars, dur, mb, cap }) {
  const problems = [];
  const s = video;
  if (s.width !== 1920 || s.height !== 1080) problems.push(`size ${s.width}x${s.height}, want 1920x1080`);
  if (s.r_frame_rate !== `${FPS_NUM}/${FPS_DEN}`) problems.push(`frame rate ${s.r_frame_rate}, want ${FPS_NUM}/${FPS_DEN}`);
  if (+s.nb_read_frames !== frames) problems.push(`${s.nb_read_frames} frames, want ${frames} (120 x ${bars} bars)`);
  if (s.codec_name !== 'h264' || s.pix_fmt !== 'yuv420p') problems.push(`codec ${s.codec_name} ${s.pix_fmt}, want h264 yuv420p`);
  if (dur < 20 || dur > 45) problems.push(`duration ${dur.toFixed(2)} s, want 20 to 45`);
  if (narrated) {
    if (audio.length !== 1) problems.push(`${audio.length} audio streams, want exactly one (the narration)`);
    else {
      const a = audio[0];
      if (a.codec_name !== 'aac' || +a.sample_rate !== 48000) problems.push(`audio ${a.codec_name} ${a.sample_rate} Hz, want aac 48000 Hz`);
      if (Math.abs(+a.duration - dur) > 0.25) problems.push(`audio is ${(+a.duration).toFixed(2)} s, video ${dur.toFixed(2)} s`);
    }
  } else if (audio.length) problems.push('the file has an audio track, but this build is silent (no TTS_URL)');
  if (mb > cap) problems.push(`${mb.toFixed(1)} MB is over the cap of ${cap} MB`);
  return problems;
}

export async function render(argv) {
  const a = argv;
  const opt = n => { const i = a.indexOf(n); return i >= 0 ? a[i + 1] : undefined; };
  if (process.env.MUSIC && process.env.MUSIC !== '0') throw new Error('MUSIC=1 is refused: a video carries narration only, until the owner has approved music');
  const b = await stills(a);
  const v = b.data.version, mp4 = `${b.out}/reModel-${v}.mp4`, silent = `${b.out}/video-silent.mp4`;
  if (!a.includes('--finish-only')) await capture({ page: `${b.page}/index.html`, out: silent, mode: 'render', ffmpegOut: silent });
  if (!existsSync(silent)) throw new Error(`${silent} does not exist; run without --finish-only`);

  // ---- narration track in, or the silent file as it is
  const wav = `${b.out}/narration.wav`;
  if (b.narrated) {
    execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', silent, '-i', wav, '-map', '0:v:0', '-map', '1:a:0', '-c:v', 'copy', '-c:a', 'aac', '-b:a', '160k', '-ar', '48000', '-ac', '1', '-movflags', '+faststart', mp4]);
  } else copyFileSync(silent, mp4);

  // ---- finish: specs by ffprobe
  const j = args => JSON.parse(execFileSync('ffprobe', ['-v', 'error', ...args, '-of', 'json', mp4], { encoding: 'utf8' }));
  const vp = j(['-count_frames', '-select_streams', 'v:0', '-show_entries', 'stream=width,height,r_frame_rate,nb_read_frames,codec_name,pix_fmt', '-show_entries', 'format=duration']);
  const ap = j(['-select_streams', 'a', '-show_entries', 'stream=codec_name,sample_rate,channels,duration']);
  const s = vp.streams[0], dur = +vp.format.duration;
  const mb = statSync(mp4).size / 1e6, cap = +(opt('--max-mb') || process.env.MAX_MB || 100);
  const problems = specProblems({ video: s, audio: ap.streams || [], narrated: b.narrated, frames: b.tl.frames, bars: b.tl.bars, dur, mb, cap });

  // ---- poster and a sheet cut from the finished file
  const poster = `${b.out}/reModel-${v}-poster`;
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', mp4, '-frames:v', '1', `${poster}.png`]);
  execFileSync('magick', [`${poster}.png`, '-quality', '88', `${poster}.webp`]);
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', mp4, '-vf', `select='not(mod(n\\,120))',scale=480:-1,tile=5x${Math.ceil(b.tl.frames / 120 / 5)}`, '-frames:v', '1', `${b.out}/reModel-${v}-sheet.png`]);

  // ---- subtitles and the YouTube text, from the same cue times
  const lines = cues(b.tl, b.data);
  const srtName = `reModel-${v}.srt`;
  if (b.narrated) writeFileSync(`${b.out}/${srtName}`, srt(lines));
  const yt = youtubeText(b.data, { subtitles: b.narrated ? srtName : undefined });
  writeFileSync(`${b.out}/youtube.txt`, (b.placeholder ? '# PLACEHOLDER BUILD: footage is stand-in art. Do not upload.\n\n' : '') + yt.text);
  const audioLine = b.narrated
    ? `audio   narration only, ${b.narration.settings.voice} at speed ${b.narration.settings.speed} (${b.narration.settings.model}), aac 48000 Hz; ${Object.values(b.narration.speech).filter(x => x.cached).length} of ${Object.keys(b.narration.speech).length} lines from the cache; subtitles ${b.out}/${srtName}`
    : 'audio   none: this build is silent because TTS_URL is not set (the narration lines are the captions only)';
  const report = [`reModel ${v} video report`, `file    ${mp4}  ${mb.toFixed(1)} MB  ${dur.toFixed(2)} s  ${clock(b.tl.frames)}`,
    `spec    ${s.width}x${s.height} ${s.r_frame_rate} ${s.codec_name} ${s.pix_fmt}, ${s.nb_read_frames} frames (${b.tl.bars} bars)`, audioLine,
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
