// node claims.mjs DATA.json [--ref GITREF] [--unreleased] [--out claims.txt]
// Checks the data object's text against the CHANGELOG section and docs files at
// GITREF (default: the working tree). Exit 1 and one line per problem on failure.
import { readFileSync, writeFileSync, existsSync, mkdirSync } from 'node:fs';
import { dirname, isAbsolute } from 'node:path';
import { execFileSync } from 'node:child_process';
import { REPO } from './lib/paths.mjs';
import { checkClaims, formatTable } from './lib/claims.mjs';

export function makeReader(ref) {
  return file => {
    if (isAbsolute(file) || file.split('/').includes('..')) return null;
    try {
      return ref ? execFileSync('git', ['-C', REPO, 'show', '--end-of-options', `${ref}:${file}`], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] })
        : existsSync(`${REPO}/${file}`) ? readFileSync(`${REPO}/${file}`, 'utf8') : null;
    } catch { return null; }
  };
}

export function runClaims(dataFile, { ref, unreleased, out } = {}) {
  const data = JSON.parse(readFileSync(dataFile, 'utf8'));
  if (!/^\d+\.\d+\.\d+$/.test(data.version || '')) return { errors: [`version "${data.version}" must be x.y.z`], table: [] };
  const read = makeReader(ref);
  const changelog = read('CHANGELOG.md');
  if (changelog == null) return { errors: [`CHANGELOG.md cannot be read at ${ref || 'the working tree'}`], table: [] };
  const r = checkClaims(data, { changelog, readDoc: read, unreleased });
  if (out) mkdirSync(dirname(out), { recursive: true });
  if (out) writeFileSync(out, `claims for ${data.version} at ${ref || 'the working tree'}${unreleased ? ' (Unreleased section)' : ''}\n${r.errors.length ? 'FAILED\n' + r.errors.join('\n') + '\n' : 'ok\n'}\n${formatTable(r.table)}\n`);
  return r;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const a = process.argv.slice(2);
  const opt = n => { const i = a.indexOf(n); return i >= 0 ? a[i + 1] : undefined; };
  const r = runClaims(a[0], { ref: opt('--ref'), unreleased: a.includes('--unreleased'), out: opt('--out') });
  if (r.errors.length) { console.error(r.errors.map(e => 'claims: ' + e).join('\n')); process.exit(1); }
  console.log(`claims: ${r.table.length} strings, all sourced`);
}
