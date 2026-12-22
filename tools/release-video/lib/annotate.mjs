// The lamp annotation of a footage beat ("numbered markers"): which lamps a bind row drives,
// the number each gets, where its outline and number disc go. Pure: build.mjs asks the player
// where the lamps are (`remodel bezel check FRAME --placement WxH`, the player's own layout
// code) and hands the boxes here; video.js draws what this returns.
//
//   rows     [{ text, lamps, n }]  one per bind row, in the .txt's order; a lamp set shares one number
//   markers  [{ name, n, box, ring, disc }]  box is the outline's rectangle in stage pixels, ring the
//            outline's scale (1 = black 2, white 2, black 2 px), disc the number's centre (null for a
//            lamp whose neighbour with the same number carries the disc)

const GAP_CLOSE = 8;        // lamp boxes nearer than this (px) are "close": the outline goes inside the box, thinner
const DISC_OFFSET = 22;     // disc centre to the lamp's edge

// Number each row: rows with the same lamps share a number, counted in order of first appearance.
export function numberRows(rows) {
  const seen = new Map();
  return rows.map(r => {
    const key = [...r.lamps].sort().join(',');
    if (!seen.has(key)) seen.set(key, seen.size + 1);
    return { ...r, n: seen.get(key) };
  });
}

// Distance between two rectangles' edges (0 when they touch or overlap).
const gap = (a, b) => Math.hypot(Math.max(0, a.x - (b.x + b.w), b.x - (a.x + a.w)), Math.max(0, a.y - (b.y + b.h), b.y - (a.y + a.h)));
const overlapsY = (a, b) => a.y < b.y + b.h && b.y < a.y + a.h;

// Outlines and number discs for the driven lamps. `driven` is [{ name, n, x, y, w, h }] in stage pixels.
// Lamps side by side get their discs below; lamps with room beside them get the disc on the outer side.
export function layoutMarkers(driven, { stageW = 1920 } = {}) {
  return driven.map(l => {
    const others = driven.filter(o => o.name !== l.name);
    const nearest = Math.min(Infinity, ...others.map(o => gap(l, o)));
    const close = nearest < GAP_CLOSE;
    const inset = close ? 1 : -1;
    const box = { x: l.x + inset, y: l.y + inset, w: l.w - 2 * inset, h: l.h - 2 * inset };
    // Lamps side by side that share a number (a pair bound together) carry one disc between them, on the
    // group's outer side; the other lamps of the group have none.
    const mates = others.filter(o => o.n === l.n && overlapsY(l, o) && gap(l, o) < 40);
    const cx = l.x + l.w / 2;
    let disc;
    if (mates.length) {
      const group = [l, ...mates];
      const x0 = Math.min(...group.map(g => g.x)), x1 = Math.max(...group.map(g => g.x + g.w));
      const y0 = Math.min(...group.map(g => g.y)), y1 = Math.max(...group.map(g => g.y + g.h));
      const left = (x0 + x1) / 2 < stageW / 2;
      const outer = group.reduce((a, g) => (left ? g.x < a.x : g.x > a.x) ? g : a);
      disc = outer.name === l.name ? { x: left ? x0 - DISC_OFFSET : x1 + DISC_OFFSET, y: (y0 + y1) / 2, below: false } : null;
    } else {
      const sideBySide = others.some(o => overlapsY(l, o) && gap(l, o) < 40);
      disc = sideBySide
        ? { x: cx, y: l.y + l.h + DISC_OFFSET + 6, below: true }
        : { x: cx < stageW / 2 ? l.x - DISC_OFFSET : l.x + l.w + DISC_OFFSET, y: l.y + l.h / 2, below: false };
    }
    // A square lamp box is a round lamp in the frames so far: its outline is a circle.
    return { name: l.name, n: l.n, box, ring: close ? 0.6 : 1, disc, round: Math.abs(l.w - l.h) < 1 };
  });
}

// `remodel bezel check` placement arguments for a shot: the window is the shot's size and the
// picture shape rows are the player's flags the shot passes. A shot an annotation sits on must pass
// --bezel-wide itself, so that the video does not depend on the player's default.
export function placementArgs(shot, frameImage) {
  const flags = shot.flags || [];
  const val = name => { const i = flags.findIndex(f => f === name || f.startsWith(name + '=')); return i < 0 ? null : flags[i].includes('=') ? flags[i].split('=')[1] : flags[i + 1]; };
  const wide = val('--bezel-wide');
  if (!wide) throw new Error(`shot ${shot.name}: an annotated shot must pass --bezel-wide follow|made|frame (the player's default may change)`);
  const aspect = val('--aspect');
  return ['bezel', 'check', frameImage, '--placement', shot.size, '--wide', wide, ...(aspect ? ['--aspect', aspect] : [])];
}

// What the player says about a frame in the shot's window, checked for what an annotation needs.
export function checkPlacement(p, shotName) {
  if (!p.fit) throw new Error(`shot ${shotName}: the player draws no frame in this window (--bezel-wide hide)`);
  if (p.fit === 'plain') throw new Error(`shot ${shotName}: the player draws a plain frame here, which has no lamps; use --bezel-wide follow or made`);
  if (p.wings) throw new Error(`shot ${shotName}: the player would draw wings here; placement does not cover them (use a window near the art's shape)`);
  return p;
}
