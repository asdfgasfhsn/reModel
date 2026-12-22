// The clock. One video frame is one game frame, 57.5 a second (115/2); at
// 115 BPM a beat is 30 frames and a bar 120, so every cut lands on a beat.
//
// A beat's length is its own "bars" (a minimum), or, when it has a spoken line,
// at least LEAD_S + the speech + PAD_S, rounded up to whole beats. Without a
// speech server the speech is estimated from the words, so a silent build is
// about as long as a narrated one.
export const FPS_NUM = 115, FPS_DEN = 2, BEAT = 30, BAR = 120, FADE = 15;
export const LEAD_S = 0.3, PAD_S = 0.5;
export const WORDS_PER_SECOND = 2.6;

export const secToFrames = s => Math.ceil(s * FPS_NUM / FPS_DEN - 1e-9);
export const estimateSpeech = text => String(text).trim().split(/\s+/).length / WORDS_PER_SECOND;
export const beatsUp = frames => Math.ceil(frames / BEAT - 1e-9) * BEAT;

// speech: { sceneId: seconds } of real audio; scenes with a say line and no entry use the estimate.
export function timeline(data, speech = {}) {
  const parts = [{ id: 'hook', kind: 'hook', bars: data.hook?.bars, say: data.hook?.say, dflt: 1.5 }];
  (data.beats || []).forEach((b, i) => parts.push({ id: b.id || `beat${i + 1}`, kind: b.kind, bars: b.bars, say: b.say, dflt: 2,
    cues: [...(b.captions || []), ...(b.details || []), ...(b.rows || []).filter(r => Number.isInteger(r.from))].map(c => c.from).filter(Number.isInteger) }));
  parts.push({ id: 'end', kind: 'end', bars: data.end?.bars, say: data.end?.say, dflt: 1 });
  let at = 0;
  const scenes = parts.map(p => {
    const secs = p.say ? (speech[p.id] ?? estimateSpeech(p.say.text)) : 0;
    const spoken = p.say ? secToFrames(LEAD_S + secs + PAD_S) : 0;
    const min = p.bars != null ? Math.round(p.bars * BAR) : p.say ? 0 : Math.round(p.dflt * BAR);
    const frames = Math.max(min, beatsUp(spoken));
    const s = { id: p.id, kind: p.kind, bars: frames / BAR, start: at, frames, end: at + frames, cues: [...(p.cues || [])] };
    if (p.say) s.say = { from: secToFrames(LEAD_S), frames: secToFrames(secs), seconds: secs, real: speech[p.id] != null };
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

// Times of each line, for the subtitle file and a transcript: seconds from the start of the video.
export function cues(tl, data) {
  const say = s => s.id === 'hook' ? data.hook?.say : s.id === 'end' ? data.end?.say : data.beats.find((b, i) => (b.id || `beat${i + 1}`) === s.id)?.say;
  return tl.scenes.filter(s => s.say).map(s => {
    const a = (s.start + s.say.from) * FPS_DEN / FPS_NUM;
    return { id: s.id, start: a, end: Math.min(s.end * FPS_DEN / FPS_NUM, a + s.say.seconds + PAD_S), text: say(s).text };
  });
}
