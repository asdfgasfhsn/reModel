// Game names a viewer can read: the titles in crates/romset/src/games/*.rs, plus the
// short forms the CHANGELOG uses. A game named in visible text must also be named in
// the version's CHANGELOG section or in a cited source (design rule 2).
import { readdirSync, readFileSync } from 'node:fs';
import { REPO } from './paths.mjs';

const SHORT = ['Sega Rally', 'Sega Touring Car', 'Touring Car', 'Super GT', 'Daytona', 'Virtual-On', 'Virtua Fighter', 'Manx TT', 'Wave Runner'];

export function gameNames() {
  const dir = `${REPO}/crates/romset/src/games`;
  const out = new Set(SHORT);
  for (const f of readdirSync(dir).filter(n => n.endsWith('.rs'))) {
    for (const m of readFileSync(`${dir}/${f}`, 'utf8').matchAll(/^ {4}title: "([^"]+)"/gm)) out.add(m[1]);
  }
  return [...out];
}
