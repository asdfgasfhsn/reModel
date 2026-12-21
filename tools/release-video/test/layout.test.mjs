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
test('a chip spilling out of its panel fails', () => {
  const v = checkLayout([item({ role: 'chip', fontSize: 31, rect: { x: 700, y: 120, w: 300, h: 40 } })]);
  assert.match(v[0], /crosses its panel/);
});
test('an element past the frame edge fails', () => assert.match(checkLayout([item({ panel: null, rect: { x: 1800, y: 10, w: 200, h: 40 } })])[0], /frame edge/));
test('an element outside the see-through window fails', () => {
  assert.match(checkLayout([item({ win: { x: 0, y: 0, w: 200, h: 200 } })])[0], /frame window/);
});
test('text under the minimum size fails, per role', () => {
  assert.match(checkLayout([item({ role: 'headline', fontSize: 70 })])[0], /minimum 84/);
  assert.match(checkLayout([item({ role: 'detail', fontSize: 26 })])[0], /minimum 30/);
  assert.deepEqual(checkLayout([item({ role: 'detail', fontSize: 30 })]), []);
});
test('a caption must stay out of the safe area at the bottom', () => {
  const cap = y => item({ cap: true, panel: null, rect: { x: 70, y, w: 900, h: 100 } });
  assert.match(checkLayout([cap(780)], { safeBottom: 246 })[0], /lamps/);
  assert.deepEqual(checkLayout([cap(700)], { safeBottom: 246 }), []);
});
test('the brand must keep its case', () => {
  assert.match(checkLayout([item({ role: 'headline', fontSize: 100, text: 'reModel 0.22', rendered: 'REMODEL 0.22' })])[0], /must read reModel/);
  assert.deepEqual(checkLayout([item({ role: 'headline', fontSize: 100, text: 'reModel', rendered: 'reModel' })]), []);
});
test('overflow of an element is reported', () => assert.match(checkLayout([item({ overflow: true })])[0], /overflows/));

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
  assert.deepEqual(validateShots({ shots: [{ name: 'a', game: 'g', input: '', from: 0, count: 10, size: '1920x1080' }] }), []);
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
