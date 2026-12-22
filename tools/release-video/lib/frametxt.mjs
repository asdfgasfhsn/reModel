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

// A bind row for several lamps: "fl1,fr1 game.speed" is shown as one line when each lamp has exactly one
// `bind = LAMP game.speed ...` line and the rest of those lines is word for word the same (a frame's
// left and right lamps are bound alike). A line that names the lamps together is used as it stands.
// Returns { text, lamps, at } with `at` the index of the first line, for the .txt's order.
export function findBindRow(frame, spec) {
  const [first, ...rest] = spec.trim().split(/\s+/);
  const lamps = first.split(','), prefix = rest.join(' ');
  if (!prefix) throw new Error(`bind row "${spec}": name a signal after the lamps`);
  const together = frame.binds.filter(b => b.body === spec || b.body.startsWith(spec + ' '));
  if (together.length === 1) return { text: together[0].body, lamps: together[0].targets, at: frame.binds.indexOf(together[0]) };
  // Each lamp's own line for this signal: one that names it alone, or one whose target list holds it
  // (`bind = tl1a,tl1b game.speed ...`, a lamp pair bound together).
  const lineOf = l => {
    const hits = frame.binds.filter(b => b.targets.includes(l) && (b.body.slice(b.body.indexOf(' ') + 1) === prefix || b.body.slice(b.body.indexOf(' ') + 1).startsWith(prefix + ' ')));
    if (hits.length !== 1) throw new Error(`bind "${l} ${prefix}": ${hits.length} lines of the frame's .txt match (want exactly one)`);
    return hits[0];
  };
  const lines = lamps.map(lineOf);
  const tails = lines.map(b => b.body.slice(b.body.indexOf(' ') + 1));
  if (tails.some(t => t !== tails[0])) throw new Error(`bind row "${spec}": the lamps' lines differ (${tails.join(' | ')}); give the lamps one row each`);
  // A row shows what its lines drive, so it must name every lamp of each line it folds together.
  for (const b of lines) for (const t of b.targets) if (!lamps.includes(t)) throw new Error(`bind row "${spec}": the line "${b.text}" also drives ${t}; name it in the row`);
  return { text: `${lamps.join(',')} ${tails[0]}`, lamps, at: Math.min(...lines.map(b => frame.binds.indexOf(b))) };
}
