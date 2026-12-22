// The parts of a bezel frame's .txt the video draws: its window, lamp boxes and bind
// lines (docs/bezels-reference.md). Lamp boxes are in the art's own pixels. Pure.
const BOX = /^(-?\d+),(-?\d+),(\d+),(\d+)$/;

export function parseFrameTxt(text) {
  const lamps = {}, binds = [];
  let window = null;
  for (const raw of String(text).split('\n')) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    const eq = line.indexOf('=');
    if (eq < 0) continue;
    const key = line.slice(0, eq).trim(), val = line.slice(eq + 1).trim();
    if (key === 'window') { const m = BOX.exec(val); if (m) window = { x: +m[1], y: +m[2], w: +m[3], h: +m[4] }; }
    else if (key === 'lamp') {
      const [name, box] = val.split(/\s+/);
      const m = BOX.exec(box || '');
      if (name && m) lamps[name] = { x: +m[1], y: +m[2], w: +m[3], h: +m[4] };
    } else if (key === 'bind') {
      const f = val.split(/\s+/);
      binds.push({ text: `bind = ${val}`, body: val, targets: f[0].split(','), signal: f[1] });
    }
  }
  return { window, lamps, binds };
}

// The one bind line whose text after "bind = " starts with `match` (a whole-token prefix). Throws on none or several.
export function findBind(frame, match) {
  const hits = frame.binds.filter(b => b.body === match || b.body.startsWith(match + ' '));
  if (hits.length !== 1) throw new Error(`bind "${match}": ${hits.length} lines of the frame's .txt match (want exactly one)`);
  return hits[0];
}

// Lamp boxes in stage pixels, for art of artW x artH shown over a 1920x1080 stage (16:9 art only).
export function stageLamps(frame, artW, artH, stageW = 1920, stageH = 1080) {
  if (Math.abs(artW / artH - stageW / stageH) > 0.01) throw new Error(`frame art is ${artW}x${artH}: annotations need 16:9 art`);
  const k = stageW / artW, out = {};
  for (const [n, b] of Object.entries(frame.lamps)) out[n] = { x: b.x * k, y: b.y * k, w: b.w * k, h: b.h * k };
  return out;
}
