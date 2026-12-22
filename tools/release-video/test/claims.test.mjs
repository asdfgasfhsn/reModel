import { test } from 'node:test';
import assert from 'node:assert/strict';
import { checkClaims, extractSection, phraseHash, REFUSED_HASHES } from '../lib/claims.mjs';

const GAMES = ['Daytona USA', 'Sega Rally', 'Top Skater', 'Virtua Fighter 2'];

const CHANGELOG = `# Changelog
## Unreleased

- Edge glow has \`game.speed\` for Daytona USA and Sega Rally, and
  \`game.wipeout\` for Top Skater. \`remodel bezel check FRAME\` reads a frame.
- Frames are faster to load than before.

## 0.21.3 (2026-12-01): old
- Old note about \`game.oldsignal\`.
`;
const base = text => ({ version: '0.22.0', hook: { x: { text, src: ['CHANGELOG: `game.speed` for Daytona USA and Sega Rally'] } } });
const run = (data, extra = {}) => checkClaims(data, { changelog: CHANGELOG, unreleased: true, games: GAMES, ...extra });

test('a sourced string passes, across a line break', () => {
  const r = run({ version: '0.22.0', a: { text: 'Bail', src: ['CHANGELOG: `game.wipeout` for Top Skater'] }, b: { text: 'Wipes', src: ['CHANGELOG: and `game.wipeout` for Top Skater'] } });
  assert.deepEqual(r.errors, []);
});
test('a fragment that is not in the section fails, even if it is in an older section', () => {
  const r = run({ version: '0.22.0', a: { text: 'Old', src: ['CHANGELOG: Old note about `game.oldsignal`'] } });
  assert.match(r.errors.join('\n'), /not in the Unreleased section/);
});
test('a string with no src fails', () => {
  assert.match(run({ version: '0.22.0', a: { text: 'Hello' } }).errors[0], /no src/);
});
test('refused phrases are matched by hash over 1 to 3 word windows; the list holds only hashes', () => {
  const extra = [phraseHash('purple walrus')];
  assert.match(run(base('A Purple   Walrus arrives'), { extraRefused: extra }).errors.join(), /unannounced/);
  assert.match(run(base('purple-walrus'), { extraRefused: extra }).errors.join(), /unannounced/);
  assert.deepEqual(run(base('A purple cow'), { extraRefused: extra }).errors, []);
  assert.ok(REFUSED_HASHES.length > 0 && REFUSED_HASHES.every(h => /^[0-9a-f]{64}$/.test(h)));
});
test('blank and short fragments are refused', () => {
  const t = frag => run({ version: '0.22.0', a: { text: 'Hello', src: ['CHANGELOG: ' + frag] } }).errors.join();
  assert.match(t('x  '), /too short|unreadable/);
  assert.match(t('Edge'), /too short/);
  assert.match(t('a b c'), /too short/);
  assert.match(t('Edgeglowthing'), /too short/);
});
test('the literal flag no longer hides a string', () => {
  const r = run({ version: '0.22.0', a: { literal: true, text: 'Hidden', src: ['CHANGELOG: Edge glow has `game.speed`'] }, b: { literal: true, text: 'Unsourced' } });
  assert.match(r.errors.join(), /no src/);
});
test('source files: only CHANGELOG.md, README.md and docs; no .. or absolute paths', () => {
  const t = file => run({ version: '0.22.0', a: { text: 'Guide', src: [file + ': A guide to bezels'] } }, { readDoc: () => 'A guide to bezels' }).errors.join();
  assert.match(t('docs/../Makefile'), /not allowed/);
  assert.match(t('/etc/passwd'), /not allowed|unreadable/);
  assert.match(t('crates/x.rs'), /not allowed/);
  assert.equal(t('docs/x.md'), '');
  assert.equal(t('README.md'), '');
});
test('every comparative must be stated, not only the first', () => {
  const src = ['CHANGELOG: Frames are faster to load than before'];
  assert.match(run({ version: '0.22.0', a: { text: 'Faster and best frames', src } }).errors.join(), /"best" is a comparative/);
  assert.match(run({ version: '0.22.0', a: { text: 'Best and faster frames', src } }).errors.join(), /"best" is a comparative/);
  assert.deepEqual(run({ version: '0.22.0', a: { text: 'Faster, faster frames', src } }).errors, []);
});
test('a game name must be in the section or a cited source', () => {
  const t = (text, src) => run({ version: '0.22.0', a: { text, src } }, { readDoc: () => 'Virtua Fighter 2 bezel notes' }).errors.join();
  assert.match(t('Virtua Fighter 2 frames', ['CHANGELOG: Frames are faster to load than before']), /game "Virtua Fighter 2"/);
  assert.equal(t('Virtua Fighter 2 notes', ['docs/a.md: Virtua Fighter 2 bezel notes']), '');
  assert.equal(t('Top Skater', ['CHANGELOG: `game.wipeout` for Top Skater']), '');
});
test('Remodel and ReModel are refused, reModel and the command pass', () => {
  assert.match(run(base('Remodel 0.22.0')).errors.join(), /spelled reModel/);
  assert.match(run(base('ReModel')).errors.join(), /spelled reModel/);
  assert.match(run(base('REMODEL')).errors.join(), /spelled reModel/);
  assert.match(run(base('remodeL')).errors.join(), /spelled reModel/);
  assert.deepEqual(run(base('reModel')).errors, []);
});
test('an unsourced comparative fails; one inside its source passes', () => {
  assert.match(run(base('Faster frames')).errors.join(), /comparative/);
  const ok = run({ version: '0.22.0', a: { text: 'Frames are faster to load', src: ['CHANGELOG: Frames are faster to load than before'] } });
  assert.deepEqual(ok.errors, []);
});
test('a signal or command not in the section fails', () => {
  assert.match(run(base('game.nothing')).errors.join(), /signal "game.nothing"/);
  assert.match(run(base('remodel bezel wipe')).errors.join(), /command/);
  assert.deepEqual(run(base('remodel bezel check')).errors, []);
});
test('=version and =fixed', () => {
  assert.deepEqual(run({ version: '0.22.0', a: { text: 'reModel 0.22.0', src: ['=version'] } }).errors, []);
  assert.match(run({ version: '0.22.0', a: { text: 'reModel', src: ['=version'] } }).errors.join(), /lacks/);
  assert.match(run({ version: '0.22.0', a: { text: 'anything', src: ['=fixed'] } }).errors.join(), /fixed list/);
});
test('a docs file is read through readDoc', () => {
  const data = { version: '0.22.0', a: { text: 'Guide', src: ['docs/x.md: A guide  to\nbezels'] } };
  assert.deepEqual(run(data, { readDoc: () => 'A guide to bezels' }).errors, []);
  assert.match(run(data, { readDoc: () => null }).errors.join(), /cannot be read/);
});
test('the version section is found by number or as Unreleased', () => {
  assert.ok(extractSection(CHANGELOG, '0.21.3').includes('oldsignal'));
  assert.equal(extractSection(CHANGELOG, '0.22.0'), null);
  assert.ok(!extractSection(CHANGELOG, '0.22.0', true).includes('oldsignal'));
});

test('a say line is a claim like any other: it needs a src, and its fragment must be in the section', () => {
  const ok = { version: '0.22.0', beats: [{ say: { text: 'Top Skater has a wipe-out signal.', src: ['CHANGELOG: `game.wipeout` for Top Skater'] } }] };
  const r = run(ok);
  assert.deepEqual(r.errors, []);
  assert.equal(r.table[0].path, '$.beats[0].say');
  assert.match(run({ version: '0.22.0', beats: [{ say: { text: 'Anything.' } }] }).errors[0], /no src/);
  assert.match(run({ version: '0.22.0', beats: [{ say: { text: 'Top Skater.', src: ['CHANGELOG: `game.nothing` for Top Skater'] } }] }).errors[0], /not in the Unreleased section/);
});
test('a spoken comparative or an unsourced signal or game fails like a written one', () => {
  const say = (text, src = ['CHANGELOG: `game.wipeout` for Top Skater']) => run({ version: '0.22.0', hook: { say: { text, src } } }).errors.join('|');
  assert.match(say('Top Skater is the best game.'), /comparative/);
  assert.match(say('Top Skater has game.rpm.'), /signal "game.rpm"/);
  assert.match(say('Virtua Fighter 2 as well as Top Skater.'), /game "Virtua Fighter 2"/);
  assert.match(say('Remodel check.'), /spelled reModel/);
});
