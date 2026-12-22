// The narration track: every spoken line placed at its beat's start plus the lead, on a
// silent bed as long as the video, loudness-normalised, 48 kHz mono WAV. Narration only:
// there is no music and no game audio here. The ffmpeg filter is built by a pure function.
import { execFileSync } from 'node:child_process';
import { FPS_NUM, FPS_DEN } from './timeline.mjs';

const ms = frames => Math.round(frames * FPS_DEN / FPS_NUM * 1000);

// Inputs are the lines in scene order; returns { inputs: [ids], filter } for ffmpeg's -filter_complex.
export function narrationFilter(tl, speech) {
  const lines = tl.scenes.filter(s => s.say && speech[s.id]);
  const total = (tl.frames * FPS_DEN / FPS_NUM).toFixed(3);
  const parts = lines.map((s, i) => `[${i}:a]aresample=48000,aformat=channel_layouts=mono,adelay=${ms(s.start + s.say.from)}:all=1[a${i}]`);
  const mix = lines.map((_, i) => `[a${i}]`).join('') + `amix=inputs=${lines.length}:normalize=0:duration=longest,loudnorm=I=-16:TP=-1.5:LRA=11,aresample=48000,apad=whole_dur=${total},atrim=0:${total}[out]`;
  return { inputs: lines.map(s => s.id), filter: [...parts, mix].join(';') };
}

export function mixNarration(tl, speech, outFile) {
  const { inputs, filter } = narrationFilter(tl, speech);
  if (!inputs.length) throw new Error('no narrated lines to mix');
  const args = ['-y', '-loglevel', 'error', ...inputs.flatMap(id => ['-i', speech[id].file]), '-filter_complex', filter, '-map', '[out]', '-ar', '48000', '-ac', '1', '-c:a', 'pcm_s16le', outFile];
  execFileSync('ffmpeg', args);
  return outFile;
}
