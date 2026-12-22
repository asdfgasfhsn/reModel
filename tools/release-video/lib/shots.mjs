// The footage stage's interface: a JSON file with a list of shots, each a stretch of
// a recorded game played back in the player with a bezel frame, one picture per game
// frame. The footage stage (shoot.mjs) runs a shot with remodel-play and fills
// out/release-video/VERSION/footage/NAME/. See docs/release-video.md, "Footage".
//
// { "shots": [ {
//     "name":   "ts-speed",              unique; the frame folder is .../footage/NAME/
//     "game":   "topskatr",              the set to run
//     "tour":   "expert",                the recording: a built-in tour of the game (remodel recording from-tour) ...
//     "recording": "path/x.rmrec",       ... or an existing .rmrec (the owner's own) ...
//     "input":  "coin-start,gas=...",    ... or an --input script (recorded for from + count frames); exactly one of the three
//     "live":   true,                    with "input": no recording; the player runs the game itself with --input SCRIPT (a gun game's
//                                        aim is not in a recording made by the CLI). The run is as repeatable as the script
//     "from":   4520,                    first game frame shot (--shot-frames DIR:FROM)
//     "count":  300,                     how many frames: 120 x bars of its beat, or fewer (the last is held)
//     "size":   "1920x1080",             --shot-size, and the size the page shows it at: 1:1, never scaled by the browser
//     "frame":  { "dir": "$ART/topskatr", "name": "topskatr" },   the bezel frame's folder (NAME.png|webp and NAME.txt) and --bezel NAME
//     "frame":  { "dir": "$ART", "name": "kind-driving", "builtin": true },   a frame built into the player: nothing is copied into
//                                        the run's (empty) data folder and the player runs with --bezel auto, as a new install does;
//                                        dir still holds the frame's files (assets/bezels/frames/ at the player's commit), which the
//                                        annotations and the placement read
//     "flags":  ["--lighting", "subtle"],  extra remodel-play flags (the stage already passes --edge-glow auto, --lighting subtle)
//     "ext":    "png",                   png or jpg; frames are NNNNNN.ext from 000000 (frame FROM) up
//     "placeholder": { "kind": "art", "asset": "topskatr" } | { "kind": "solid", "color": "#223355" }   a pipeline test only
// } ] }
const SIZE = /^(\d{2,5})x(\d{2,5})$/;
const NAME = /^[a-z0-9][a-z0-9-]*$/;
const GAME = /^[a-z0-9]+$/;
const FLAG_OK = /^[\w@:,.=/+-]+$/;
// Flags the stage sets itself, or that would let a shot leave its folder or change what it is.
const FLAG_REFUSED = ['--rom', '--replay', '--replay-here', '--fast', '--frames', '--shot-frames', '--shot-size', '--shot', '--bezel', '--no-splash', '--host', '--join', '--record', '--game', '--input'];

export function parseSize(s) { const m = SIZE.exec(s || ''); return m ? { w: +m[1], h: +m[2] } : null; }

export const recordingSource = s => (s.tour != null ? 1 : 0) + (s.recording != null ? 1 : 0) + (s.input != null ? 1 : 0);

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
      if (typeof s.game !== 'string' || !GAME.test(s.game)) errors.push(`${at}: game is required (a set name)`);
      if (recordingSource(s) !== 1) errors.push(`${at}: give exactly one of tour, recording and input`);
      if (s.tour != null && !NAME.test(s.tour)) errors.push(`${at}: tour must be a tour label`);
      if (s.recording != null && (typeof s.recording !== 'string' || !s.recording.endsWith('.rmrec'))) errors.push(`${at}: recording must be the path of a .rmrec file`);
      if (s.input != null && (typeof s.input !== 'string' || !s.input)) errors.push(`${at}: input must be a script`);
      if (s.live !== undefined && (s.live !== true || s.input == null)) errors.push(`${at}: live is true, and only with input`);
      if (!Number.isInteger(s.from) || s.from < 0) errors.push(`${at}: from must be a game frame number`);
      if (!s.frame || typeof s.frame.dir !== 'string' || !NAME.test(s.frame.name || '')) errors.push(`${at}: frame needs { dir, name }: the bezel frame's folder and its file's base name`);
      else if (s.frame.builtin !== undefined && typeof s.frame.builtin !== 'boolean') errors.push(`${at}: frame.builtin must be true or false`);
      for (const f of s.flags || []) {
        if (typeof f !== 'string' || !FLAG_OK.test(f)) errors.push(`${at}: flag "${f}" has characters a flag does not`);
        else if (FLAG_REFUSED.includes(f.split('=')[0])) errors.push(`${at}: flag ${f} is set by the footage stage itself`);
      }
    }
    if (!Number.isInteger(s.count) || s.count < 1) errors.push(`${at}: count must be a positive integer`);
    if (!parseSize(s.size)) errors.push(`${at}: size must be WxH`);
    if (s.ext && !['png', 'jpg'].includes(s.ext)) errors.push(`${at}: ext must be png or jpg`);
    if (s.placeholder && !['art', 'solid'].includes(s.placeholder.kind)) errors.push(`${at}: placeholder kind must be art or solid`);
  });
  return errors;
}

// ---- command lines (pure, so a test can read them). Paths are absolute and given by the caller.

// remodel --game G --rom ROM recording from-tour TOUR --file F   (or the --input form)
export function recordingArgs(s, { rom, file }) {
  const base = ['--game', s.game, '--rom', rom];
  if (s.tour != null) return [...base, 'recording', 'from-tour', s.tour, '--file', file];
  return [...base, '--input', s.input, 'recording', 'from-tour', '--frames', String(s.from + s.count), '--name', `video-${s.name}`, '--file', file];
}

// remodel-play ... : the replay in the player, a picture of every frame from `from`. A built-in frame runs
// as a new install shows it: --bezel auto and --lighting auto (the frame's own suggestion).
export function playArgs(s, { rom, recording, dir }) {
  const { w, h } = parseSize(s.size);
  const source = s.live ? ['--game', s.game, '--input', s.input, '--no-sound'] : ['--replay', recording, '--replay-here'];
  return ['--rom', rom, ...source, '--fast', '--frames', String(s.from + s.count),
    '--shot-frames', `${dir}:${s.from}`, '--shot-size', `${w}x${h}`, '--bezel', s.frame.builtin ? 'auto' : s.frame.name,
    '--lighting', s.frame.builtin ? 'auto' : 'subtle', '--edge-glow', 'auto', '--no-splash', ...(s.flags || [])];
}
