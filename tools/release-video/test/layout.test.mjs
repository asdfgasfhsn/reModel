import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkLayout } from '../lib/layout.mjs';
import { timeline, stillFrames, settled, offGrid } from '../lib/timeline.mjs';
import { validateShots } from '../lib/shots.mjs';
import { youtubeText, LINK_LABEL } from '../lib/youtube.mjs';
import { readFileSync } from 'node:fs';

const panel = { x: 100, y: 100, w: 800, h: 600 };
const item = (o = {}) => ({ id: 't', role: 'text', rect: { x: 120, y: 120, w: 300, h: 60 }, panel, fontSize: 56, text: 'x', rendered: 'x', ...o });

test('an element inside its panel passes', () => assert.deepEqual(checkLayout([item()]), []));
test('an annotation spilling out of its panel fails', () => {
  const v = checkLayout([item({ role: 'annotation', fontSize: 24, rect: { x: 700, y: 120, w: 300, h: 40 } })]);
  assert.match(v[0], /crosses its panel/);
});
test('an element past the frame edge fails', () => assert.match(checkLayout([item({ panel: null, rect: { x: 1800, y: 10, w: 200, h: 40 } })])[0], /frame edge/));
test('an element outside the see-through window fails', () => {
  assert.match(checkLayout([item({ win: { x: 0, y: 0, w: 200, h: 200 } })])[0], /frame window/);
});
test('text under the minimum size fails, per role', () => {
  assert.match(checkLayout([item({ role: 'headline', fontSize: 70 })])[0], /minimum 84/);
  assert.match(checkLayout([item({ role: 'detail', fontSize: 26 })])[0], /minimum 30/);
  assert.match(checkLayout([item({ role: 'annotation', fontSize: 20 })])[0], /minimum 24/);
  assert.deepEqual(checkLayout([item({ role: 'detail', fontSize: 30 })]), []);
});
test('a caption must stay out of the safe area at the bottom', () => {
  const cap = y => item({ cap: true, panel: null, rect: { x: 70, y, w: 900, h: 100 } });
  assert.match(checkLayout([cap(780)], { safeBottom: 246 })[0], /lamps/);
  assert.deepEqual(checkLayout([cap(700)], { safeBottom: 246 }), []);
});
test('a beat can set its own safe area, and a caption must stay off every lamp', () => {
  const cap = (y, o = {}) => item({ cap: true, panel: null, rect: { x: 400, y, w: 900, h: 100 }, ...o });
  assert.deepEqual(checkLayout([cap(900, { safeBottom: 0 })], { safeBottom: 246 }), []);
  const lamp = { name: 'dl', x: 500, y: 930, w: 70, h: 70 };
  assert.match(checkLayout([cap(900, { safeBottom: 0, lamps: [lamp] })])[0], /covers lamp dl/);
  assert.deepEqual(checkLayout([cap(700, { safeBottom: 0, lamps: [lamp] })]), []);
});
test('a caption must stay off the game picture, and an outline must sit on its lamp', () => {
  const pic = { x: 264, y: 91, w: 1392, h: 783 };
  const cap = y => item({ cap: true, panel: null, picture: pic, rect: { x: 580, y, w: 760, h: 100 } });
  assert.match(checkLayout([cap(800)])[0], /game picture/);
  assert.deepEqual(checkLayout([cap(880)]), []);
  const lamp = { x: 43, y: 90, w: 33, h: 119 };
  const box = r => item({ role: 'marker', panel: null, text: '', rendered: '', lamp, rect: r });
  assert.deepEqual(checkLayout([box({ x: 44, y: 91, w: 31, h: 117 })]), []);
  assert.match(checkLayout([box({ x: 60, y: 91, w: 31, h: 117 })])[0], /not on its lamp/);
});
test('the brand must keep its case', () => {
  assert.match(checkLayout([item({ role: 'headline', fontSize: 100, text: 'reModel 0.22', rendered: 'REMODEL 0.22' })])[0], /must read reModel/);
  assert.deepEqual(checkLayout([item({ role: 'headline', fontSize: 100, text: 'reModel', rendered: 'reModel' })]), []);
});
test('overflow of an element is reported', () => assert.match(checkLayout([item({ overflow: true })])[0], /overflows/));

test('timeline: speech sets the length, rounded up to whole beats, never below the beat\'s own bars', () => {
  const data = { hook: { bars: 1, say: { text: 'a b c' } }, beats: [{ kind: 'footage', id: 'x', say: { text: 'a' } }, { kind: 'list', id: 'y', bars: 2, say: { text: 'a' } }], end: {} };
  const tl = timeline(data, { hook: 1, x: 5, y: 1 });
  assert.equal(tl.scenes[0].frames, 120);                    // 0.3 + 1 + 0.5 s = 104 frames, under the 1 bar minimum
  assert.equal(tl.scenes[1].frames, Math.ceil((0.3 + 5 + 0.5) * 57.5 / 30) * 30);   // 5 s of speech
  assert.equal(tl.scenes[1].frames % 30, 0);
  assert.equal(tl.scenes[2].frames, 240);                    // its own 2 bars hold
  assert.equal(tl.scenes[1].say.from, Math.ceil(0.3 * 57.5));
  assert.equal(tl.scenes[3].frames, 120);                    // no say, no bars: the default 1 bar
});
test('timeline: without audio the speech is estimated from the words', () => {
  const tl = timeline({ hook: { say: { text: 'one two three four five six seven eight' } }, beats: [], end: {} });
  assert.ok(tl.scenes[0].frames >= 120 && !tl.scenes[0].say.real);
});
test('timeline: beats on the beat grid, 120 frames a bar', () => {
  const tl = timeline({ hook: { bars: 1.5 }, beats: [{ kind: 'footage', bars: 2.5 }, { kind: 'list', bars: 1.5 }], end: { bars: 1 } });
  assert.equal(tl.frames, 6.5 * 120);
  assert.ok(tl.scenes.every(s => s.start % 30 === 0));
  assert.equal(tl.scenes[1].start, 180);
  const sf = stillFrames(tl);
  assert.ok(sf.includes(0) && sf.includes(tl.frames - 1));
  assert.equal(settled(tl, 180 - 5), false);
  assert.equal(settled(tl, 180), true);
});
test('shots file validation', () => {
  assert.deepEqual(validateShots({ shots: [{ name: 'a', game: 'g', tour: 'expert', from: 0, count: 10, size: '1920x1080', frame: { dir: 'd', name: 'f' } }] }), []);
  assert.ok(validateShots({ shots: [{ name: 'A', count: 0, size: 'x' }] }).length >= 3);
});
test('every scene start must be on the beat grid', () => {
  assert.deepEqual(offGrid(timeline({ hook: { bars: 1.5 }, beats: [{ kind: 'footage', bars: 2.5 }], end: { bars: 1 } })), []);
  const bad = offGrid(timeline({ hook: { bars: 1.1 }, beats: [{ kind: 'footage', bars: 2.5 }], end: { bars: 1 } }));
  assert.ok(bad.length >= 1 && /hook/.test(bad[0]));
});
test('stills include every caption and detail cue and the frame after', () => {
  const tl = timeline({ hook: { bars: 1.5 }, beats: [{ kind: 'footage', bars: 2.5, captions: [{ from: 0 }, { from: 130 }], details: [{ from: 40 }] }], end: { bars: 1 } });
  const sf = stillFrames(tl), s0 = tl.scenes[1].start;
  for (const c of [0, 130, 40]) assert.ok(sf.includes(s0 + c) && sf.includes(s0 + c + 2), `cue ${c}`);
});
test('youtube text: title, description, link, and no chapters', () => {
  const data = { version: '0.22.0', title: { text: 'T' }, repo: { text: 'github.com/a/b' }, hook: { lead: { text: 'L' } }, end: { lines: [] } };
  const y = youtubeText(data);
  assert.ok(!/\d:\d\d/.test(y.text));
  assert.match(y.text, /blob\/v0\.22\.0\/CHANGELOG\.md/);
  assert.ok(y.text.includes(LINK_LABEL));
  assert.ok(readFileSync(new URL('../../../docs/release-video.md', import.meta.url), 'utf8').includes(LINK_LABEL), 'the template is in the docs');
});
