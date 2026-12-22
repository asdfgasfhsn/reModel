import { test } from 'node:test';
import assert from 'node:assert/strict';
import { validateShots, recordingArgs, playArgs } from '../lib/shots.mjs';
import { parseFrameTxt, findBind, stageLamps } from '../lib/frametxt.mjs';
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
test('lamp boxes scale to the stage, and only for 16:9 art', () => {
  const l = stageLamps(parseFrameTxt(TXT), 1672, 941);
  assert.ok(Math.abs(l.fl1.x - 63 * 1920 / 1672) < 1e-9);
  assert.throws(() => stageLamps(parseFrameTxt(TXT), 1000, 1000), /16:9/);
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
