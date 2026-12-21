// The clock. One video frame is one game frame, 57.5 a second (115/2); at
// 115 BPM a beat is 30 frames and a bar 120, so every cut lands on a beat.
export const FPS_NUM = 115, FPS_DEN = 2, BEAT = 30, BAR = 120, FADE = 15;

export function timeline(data) {
  const parts = [{ id: 'hook', kind: 'hook', bars: data.hook?.bars ?? 1.5 }];
  (data.beats || []).forEach((b, i) => parts.push({ id: b.id || `beat${i + 1}`, kind: b.kind, bars: b.bars ?? 2,
    cues: [...(b.captions || []), ...(b.details || [])].map(c => c.from).filter(Number.isInteger) }));
  parts.push({ id: 'end', kind: 'end', bars: data.end?.bars ?? 1 });
  let at = 0;
  const scenes = parts.map(p => {
    const frames = Math.round(p.bars * BAR);
    const cues = [...(p.cues || [])];
    const s = { ...p, start: at, frames, end: at + frames, cues };
    at += frames;
    return s;
  });
  return { scenes, frames: at, bars: at / BAR, seconds: at * FPS_DEN / FPS_NUM };
}

// Frames worth a look in a stills sheet: the first, the middle of every scene and
// both sides of every cut; plus the last frame of each scene (typing finished).
export function stillFrames(tl) {
  const set = new Set([0, tl.frames - 1]);
  for (const s of tl.scenes) {
    set.add(s.start + Math.floor(s.frames / 2));
    set.add(s.end - 1);
    for (const c of s.cues) for (const d of [0, 2]) if (c + d < s.frames) set.add(s.start + c + d);
    if (s.start > 0) { set.add(s.start - FADE / 2 | 0); set.add(s.start + 2); }
  }
  return [...set].filter(f => f >= 0 && f < tl.frames).sort((a, b) => a - b);
}

export const clock = f => { const s = f * FPS_DEN / FPS_NUM, m = Math.floor(s / 60); return `${m}:${String(Math.floor(s % 60)).padStart(2, '0')}`; };

// A frame inside a crossfade or a push-in is mid-move: layout is judged only on settled frames.
export const settled = (tl, f) => !tl.scenes.some(s => s.start > 0 && f >= s.start - FADE && f < s.start);

// Every scene must start on the beat grid, not only the total.
export const offGrid = tl => tl.scenes.filter(s => s.start % BEAT !== 0 || s.frames % BEAT !== 0).map(s => `${s.id} starts at frame ${s.start} for ${s.frames} frames`);
