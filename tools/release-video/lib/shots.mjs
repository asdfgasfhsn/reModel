// The footage stage's interface: a JSON file with a list of shots. A later stage
// (not built yet) fills each shot's frame folder by running remodel-play with
// --shot-frames; until then a shot may carry a "placeholder" and the pipeline
// draws stand-in frames. See docs/release-video.md, "Footage".
//
// { "shots": [ {
//     "name":   "ts-bail",                 unique; the frame folder is out/release-video/VERSION/footage/NAME/
//     "game":   "topskatr",                the set to run
//     "input":  "inputs/jump2.txt",        the --input script from power-on (a path under the repo, or the script itself)
//     "from":   4520,                      first game frame shot (--shot-frames DIR:FROM)
//     "count":  300,                       how many frames: 120 x bars of its beat, or fewer (the last is held)
//     "size":   "1920x1080",               --shot-size, and the size the page shows it at: 1:1, never scaled by the browser
//     "flags":  ["--aspect", "4:3"],       extra remodel-play flags
//     "ext":    "png",                     png or jpg; frames are NNNNNN.ext from 000000 (frame FROM) up
//     "placeholder": { "kind": "art", "asset": "topskatr" } | { "kind": "solid", "color": "#223355" }
// } ] }
const SIZE = /^(\d{2,5})x(\d{2,5})$/;
const NAME = /^[a-z0-9][a-z0-9-]*$/;

export function parseSize(s) { const m = SIZE.exec(s || ''); return m ? { w: +m[1], h: +m[2] } : null; }

export function validateShots(doc) {
  const errors = [];
  if (!doc || !Array.isArray(doc.shots)) return ['shots file: want { "shots": [...] }'];
  const seen = new Set();
  doc.shots.forEach((s, i) => {
    const at = `shots[${i}]${s?.name ? ` (${s.name})` : ''}`;
    if (!s || typeof s !== 'object') return errors.push(`${at}: not an object`);
    if (!NAME.test(s.name || '')) errors.push(`${at}: name must be lowercase letters, digits and dashes`);
    if (seen.has(s.name)) errors.push(`${at}: duplicate name`);
    seen.add(s.name);
    if (!s.placeholder) {
      if (typeof s.game !== 'string' || !s.game) errors.push(`${at}: game is required`);
      if (typeof s.input !== 'string') errors.push(`${at}: input is required (a script, or "" for no input)`);
      if (!Number.isInteger(s.from) || s.from < 0) errors.push(`${at}: from must be a game frame number`);
    }
    if (!Number.isInteger(s.count) || s.count < 1) errors.push(`${at}: count must be a positive integer`);
    if (!parseSize(s.size)) errors.push(`${at}: size must be WxH`);
    if (s.ext && !['png', 'jpg'].includes(s.ext)) errors.push(`${at}: ext must be png or jpg`);
    if (s.placeholder && !['art', 'solid'].includes(s.placeholder.kind)) errors.push(`${at}: placeholder kind must be art or solid`);
  });
  return errors;
}
