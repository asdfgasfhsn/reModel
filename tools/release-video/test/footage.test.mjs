import { test } from 'node:test';
import assert from 'node:assert/strict';
import { validateShots, recordingArgs, playArgs } from '../lib/shots.mjs';
import { parseFrameTxt, findBind, findBindRow } from '../lib/frametxt.mjs';
import { numberRows, layoutMarkers, placementArgs, checkPlacement } from '../lib/annotate.mjs';
import { srt, srtTime } from '../lib/subtitles.mjs';
import { narrationFilter } from '../lib/audio.mjs';
import { timeline, cues } from '../lib/timeline.mjs';
import { specProblems } from '../render.mjs';
import { youtubeText } from '../lib/youtube.mjs';
import { WRAPPER } from '../shoot.mjs';

const shot = (o = {}) => ({ name: 'ts', game: 'topskatr', tour: 'expert', from: 3240, count: 300, size: '1920x1080', frame: { dir: '/f', name: 'topskatr' }, ...o });

test('shots: exactly one recording source, and the stage owns its flags', () => {
  assert.deepEqual(validateShots({ shots: [shot()] }), []);
  assert.deepEqual(validateShots({ shots: [shot({ tour: undefined, recording: 'x.rmrec' })] }), []);
  assert.match(validateShots({ shots: [shot({ recording: 'x.rmrec' })] })[0], /exactly one/);
  assert.match(validateShots({ shots: [shot({ tour: undefined })] })[0], /exactly one/);
  assert.match(validateShots({ shots: [shot({ tour: undefined, recording: 'x.txt' })] }).join(), /\.rmrec/);
  assert.match(validateShots({ shots: [shot({ flags: ['--shot-size=1x1'] })] }).join(), /set by the footage stage/);
  assert.match(validateShots({ shots: [shot({ flags: ['--aspect; rm'] })] }).join(), /characters/);
  assert.match(validateShots({ shots: [shot({ frame: undefined })] }).join(), /frame needs/);
  assert.match(validateShots({ shots: [shot({ from: -1 })] }).join(), /from/);
});
test('the recording and player command lines', () => {
  assert.deepEqual(recordingArgs(shot(), { rom: '/r', file: '/o.rmrec' }), ['--game', 'topskatr', '--rom', '/r', 'recording', 'from-tour', 'expert', '--file', '/o.rmrec']);
  const inp = recordingArgs(shot({ tour: undefined, input: 'coin-start,gas=0xff@10-20' }), { rom: '/r', file: '/o.rmrec' });
  assert.deepEqual(inp.slice(2, 8), ['--rom', '/r', '--input', 'coin-start,gas=0xff@10-20', 'recording', 'from-tour']);
  assert.ok(inp.includes('3540'));                        // from + count frames recorded
  const p = playArgs(shot({ flags: ['--aspect', '4:3'] }), { rom: '/r', recording: '/o.rmrec', dir: '/d' });
  assert.deepEqual(p.slice(0, 8), ['--rom', '/r', '--replay', '/o.rmrec', '--replay-here', '--fast', '--frames', '3540']);
  assert.ok(p.join(' ').includes('--shot-frames /d:3240 --shot-size 1920x1080 --bezel topskatr --lighting subtle --edge-glow auto --no-splash --aspect 4:3'));
});
test('the wrapper copies the frame files, then execs the player', () => assert.match(WRAPPER, /bezels.*exec "\$@"/));

const TXT = `# c
window = 384,47,905,679
lamp = fl1 63,45,48,104 #e4f7ff
lamp = fr1 1564,44,48,104 #e4f7ff
bind = fl1,fr1 game.speed 0.0 0.35 0 0.58 smooth 250 add
bind = fl1 input.start 0 1 0.14 0.14
`;
test('frame text: window, lamps, binds; a bind is found by its whole-token prefix, exactly one', () => {
  const f = parseFrameTxt(TXT);
  assert.deepEqual(f.window, { x: 384, y: 47, w: 905, h: 679 });
  assert.deepEqual(Object.keys(f.lamps), ['fl1', 'fr1']);
  assert.equal(findBind(f, 'fl1,fr1 game.speed').text, 'bind = fl1,fr1 game.speed 0.0 0.35 0 0.58 smooth 250 add');
  assert.deepEqual(findBind(f, 'fl1,fr1 game.speed').targets, ['fl1', 'fr1']);
  assert.throws(() => findBind(f, 'fl1 game.speed'), /0 lines/);
  assert.throws(() => findBind(f, 'fl'), /0 lines/);
});
const TXT2 = `lamp = fl1 63,45,48,104 #fff
lamp = fr1 1564,44,48,104 #fff
bind = fl1 game.wipeout 0 1 0.42 0 smooth 450
bind = fl1 game.speed 0.0 0.35 0 0.58 smooth 250 add
bind = fr1 game.wipeout 0 1 0.42 0 smooth 450
bind = fr1 game.speed 0.0 0.35 0 0.58 smooth 250 add
bind = fl2 game.speed 0.1 0.5 0 0.58 smooth 250 add
bind = fr2 game.speed 0.1 0.5 0 0.6 smooth 250 add
`;
test('a bind row for several lamps merges their lines when the rest is word for word the same', () => {
  const f = parseFrameTxt(TXT2);
  const r = findBindRow(f, 'fl1,fr1 game.speed');
  assert.equal(r.text, 'fl1,fr1 game.speed 0.0 0.35 0 0.58 smooth 250 add');
  assert.deepEqual(r.lamps, ['fl1', 'fr1']);
  assert.equal(r.at, 1);
  assert.equal(findBindRow(f, 'fl1 game.speed').text, 'fl1 game.speed 0.0 0.35 0 0.58 smooth 250 add');
  assert.throws(() => findBindRow(f, 'fl2,fr2 game.speed'), /differ/);
  assert.throws(() => findBindRow(f, 'fl1,fr1 game.nothing'), /0 lines/);
  assert.throws(() => findBindRow(f, 'fl1,fr1'), /signal/);
  // A line that names both lamps is taken as written.
  assert.equal(findBindRow(parseFrameTxt('bind = a,b game.speed 0 1\n'), 'a,b game.speed').text, 'a,b game.speed 0 1');
});
test('rows are numbered by their lamps, in order of first appearance', () => {
  const rows = numberRows([{ lamps: ['tl1', 'tr1'] }, { lamps: ['tr1', 'tl1'] }, { lamps: ['tl2', 'tr2'] }, { lamps: ['tl2', 'tr2'] }]);
  assert.deepEqual(rows.map(r => r.n), [1, 1, 2, 2]);
});
test('markers: inset and thinner for lamps close together, discs below side-by-side lamps, beside the others', () => {
  const ts = [['fl1', 43.4], ['fl2', 79.9], ['fl3', 117.1]].map(([name, x], i) => ({ name, n: i + 1, x, y: 90, w: 33, h: 119 }));
  const m = layoutMarkers(ts);
  assert.deepEqual(m[0].box, { x: 44.4, y: 91, w: 31, h: 117 });
  assert.equal(m[0].ring, 0.6);
  assert.ok(m.every(k => k.disc.below && k.disc.y > 209));
  const sr = [{ name: 'tl1', n: 1, x: 118, y: 288, w: 83, h: 60 }, { name: 'tl2', n: 2, x: 118, y: 368, w: 83, h: 60 }, { name: 'tr1', n: 1, x: 1719, y: 288, w: 83, h: 60 }];
  const k = layoutMarkers(sr);
  assert.deepEqual(k[0].box, { x: 117, y: 287, w: 85, h: 62 });   // outset by 1 px where there is room
  assert.equal(k[0].ring, 1);
  assert.deepEqual([k[0].disc.x, k[0].disc.y, k[0].disc.below], [96, 318, false]);   // outer side: left of a left lamp
  assert.ok(k[2].disc.x > 1802);                                                     // right of a right lamp
});
test('the player is asked where the lamps are, for the shot\'s window and flags; the default must not decide', () => {
  const s = { name: 'ts', size: '1920x1080', flags: ['--bezel-wide', 'made'] };
  assert.deepEqual(placementArgs(s, '/f.webp'), ['bezel', 'check', '/f.webp', '--placement', '1920x1080', '--wide', 'made']);
  assert.deepEqual(placementArgs({ ...s, flags: ['--bezel-wide=frame', '--aspect', '16:9'] }, '/f.webp').slice(-4), ['--wide', 'frame', '--aspect', '16:9']);
  assert.throws(() => placementArgs({ ...s, flags: [] }, '/f.webp'), /--bezel-wide/);
  assert.throws(() => checkPlacement({ fit: 'plain' }, 'ts'), /plain frame/);
  assert.throws(() => checkPlacement({ fit: null }, 'ts'), /no frame/);
  assert.throws(() => checkPlacement({ fit: 'stretch', wings: true }, 'ts'), /wings/);
  assert.equal(checkPlacement({ fit: 'stretch', wings: false }, 'ts').fit, 'stretch');
});

test('subtitles: srt times and blocks', () => {
  assert.equal(srtTime(3723.5), '01:02:03,500');
  assert.equal(srt([{ start: 1, end: 2.5, text: 'One.' }, { start: 3, end: 4, text: 'Two.' }]), '1\n00:00:01,000 --> 00:00:02,500\nOne.\n\n2\n00:00:03,000 --> 00:00:04,000\nTwo.\n');
});
const data = { hook: { say: { text: 'Hook line.' } }, beats: [{ kind: 'footage', id: 'a', say: { text: 'Beat line.' } }, { kind: 'list', id: 'b', bars: 1 }], end: { say: { text: 'End.' } } };
test('cue times follow the timeline, and the audio filter places each line at the same time', () => {
  const sp = { hook: 2, a: 3, end: 1 };
  const tl = timeline(data, sp), c = cues(tl, data);
  assert.deepEqual(c.map(x => x.id), ['hook', 'a', 'end']);
  assert.equal(c[1].text, 'Beat line.');
  assert.ok(c[1].start > tl.scenes[1].start * 2 / 115 && c[1].end <= tl.scenes[1].end * 2 / 115 + 1e-9);
  const f = narrationFilter(tl, { hook: {}, a: {}, end: {} });
  assert.deepEqual(f.inputs, ['hook', 'a', 'end']);
  const ms = Math.round((tl.scenes[1].start + tl.scenes[1].say.from) * 2 / 115 * 1000);
  assert.match(f.filter, new RegExp(`\\[1:a\\].*adelay=${ms}:all=1`));
  assert.match(f.filter, /amix=inputs=3:normalize=0/);
  assert.equal(narrationFilter(tl, { a: {} }).inputs.length, 1);   // a missing line is skipped, not an error
});
const v = o => ({ width: 1920, height: 1080, r_frame_rate: '115/2', nb_read_frames: '1200', codec_name: 'h264', pix_fmt: 'yuv420p', ...o });
const base = { video: v(), audio: [], narrated: false, frames: 1200, bars: 10, dur: 20.87, mb: 10, cap: 100 };
test('spec checks: one AAC 48 kHz stream when narrated, none otherwise', () => {
  assert.deepEqual(specProblems(base), []);
  assert.match(specProblems({ ...base, audio: [{ codec_name: 'aac', sample_rate: '48000', duration: '20.8' }] })[0], /silent/);
  const nar = { ...base, narrated: true, audio: [{ codec_name: 'aac', sample_rate: '48000', duration: '20.85' }] };
  assert.deepEqual(specProblems(nar), []);
  assert.match(specProblems({ ...nar, audio: [] })[0], /0 audio streams/);
  assert.match(specProblems({ ...nar, audio: [nar.audio[0], nar.audio[0]] })[0], /2 audio streams/);
  assert.match(specProblems({ ...nar, audio: [{ codec_name: 'mp3', sample_rate: '44100', duration: '20.85' }] })[0], /aac 48000/);
  assert.match(specProblems({ ...nar, audio: [{ codec_name: 'aac', sample_rate: '48000', duration: '18' }] })[0], /audio is/);
});
test('youtube text lists the spoken lines and names the subtitle file', () => {
  const d = { version: '0.22.0', title: { text: 'T' }, repo: { text: 'github.com/a/b' }, hook: { say: { text: 'Hook line.' } }, beats: [{ say: { text: 'Beat line.' } }], end: {} };
  const y = youtubeText(d, { subtitles: 'reModel-0.22.0.srt' });
  assert.match(y.text, /Hook line\.\nBeat line\./);
  assert.match(y.text, /reModel-0\.22\.0\.srt/);
  assert.ok(!youtubeText(d).text.includes('.srt'));
});

test('a built-in frame runs as a new install does; a live shot has no recording', () => {
  const b = shot({ frame: { dir: '/f', name: 'kind-driving', builtin: true } });
  assert.deepEqual(validateShots({ shots: [b] }), []);
  const a = playArgs(b, { rom: '/r', recording: '/o.rmrec', dir: '/d' });
  assert.equal(a[a.indexOf('--bezel') + 1], 'auto');
  assert.equal(a[a.indexOf('--lighting') + 1], 'auto');
  assert.equal(playArgs(shot(), { rom: '/r', recording: '/o.rmrec', dir: '/d' }).includes('subtle'), true);
  const live = shot({ tour: undefined, input: 'coin-start', live: true });
  assert.deepEqual(validateShots({ shots: [live] }), []);
  const l = playArgs(live, { rom: '/r', recording: null, dir: '/d' });
  assert.deepEqual(l.slice(0, 7), ['--rom', '/r', '--game', 'topskatr', '--input', 'coin-start', '--no-sound']);
  assert.ok(!l.includes('--replay'));
  assert.match(validateShots({ shots: [shot({ live: true })] }).join(), /only with input/);
  assert.match(validateShots({ shots: [shot({ flags: ['--game', 'vf2'] })] }).join(), /set by the footage stage/);
  assert.match(validateShots({ shots: [shot({ frame: { dir: '/f', name: 'x', builtin: 'yes' } })] }).join(), /builtin/);
});
test('a bind row folds lines that each drive a pair of lamps, and must name every lamp of them', () => {
  const f = parseFrameTxt('bind = tl1a,tl1b game.speed 0.62 0.85 0 1 smooth 150\nbind = tl1a,tl1b input.gas 0 1\nbind = tr1a,tr1b game.speed 0.62 0.85 0 1 smooth 150\nbind = bl,br event.overtake 0 1 0 0.8 decay 900 add\n');
  const r = findBindRow(f, 'tl1a,tl1b,tr1a,tr1b game.speed');
  assert.equal(r.text, 'tl1a,tl1b,tr1a,tr1b game.speed 0.62 0.85 0 1 smooth 150');
  assert.equal(r.at, 0);
  assert.throws(() => findBindRow(f, 'tl1a,tr1a game.speed'), /also drives tl1b/);
  assert.equal(findBindRow(f, 'bl,br event.overtake').text, 'bl,br event.overtake 0 1 0 0.8 decay 900 add');
});
test('markers: lamps side by side with one number share one disc, on the outer side', () => {
  const m = layoutMarkers([{ name: 'tl1a', n: 1, x: 199, y: 250, w: 60, h: 60 }, { name: 'tl1b', n: 1, x: 275, y: 250, w: 60, h: 60 },
    { name: 'tr1a', n: 1, x: 1587, y: 250, w: 60, h: 60 }, { name: 'tr1b', n: 1, x: 1662, y: 250, w: 60, h: 60 }, { name: 'tl2a', n: 2, x: 199, y: 333, w: 60, h: 60 }]);
  assert.deepEqual(m[0].disc, { x: 177, y: 280, below: false });
  assert.equal(m[1].disc, null);
  assert.equal(m[2].disc, null);
  assert.deepEqual(m[3].disc, { x: 1744, y: 280, below: false });
  assert.equal(m[4].disc.x, 177);
});
