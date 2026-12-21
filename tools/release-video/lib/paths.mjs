// Where things live. Everything generated is under out/release-video/ (git-ignored).
import { dirname, resolve, relative, isAbsolute } from 'node:path';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { existsSync, readFileSync } from 'node:fs';

export const TOOL_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '..');
export const REPO = resolve(TOOL_DIR, '..', '..');
export const OUT_ROOT = resolve(process.env.RELEASE_VIDEO_OUT_ROOT || `${REPO}/out/release-video`);
{ const rel = relative(`${REPO}/out`, OUT_ROOT); if (rel === '' || rel.startsWith('..') || isAbsolute(rel)) throw new Error(`RELEASE_VIDEO_OUT_ROOT must be inside ${REPO}/out (got ${OUT_ROOT})`); }
export const sha256File = f => createHash('sha256').update(readFileSync(f)).digest('hex');
// The marker the doctor writes after unpacking: the pinned zip's hash and the binary's own.
export const chromeMarker = () => { try { return JSON.parse(readFileSync(`${CACHE}/chrome.verified`, 'utf8')); } catch { return null; } };
export const CACHE = `${OUT_ROOT}/cache`;
export const pins = () => JSON.parse(readFileSync(`${TOOL_DIR}/pins.json`, 'utf8'));
export const chromePath = () => process.env.CHROME || `${CACHE}/${pins().chrome.binary}`;
export const fontDir = () => `${CACHE}/fonts`;

export function needTools() {
  const missing = [];
  if (!existsSync(chromePath())) missing.push('the pinned chrome-headless-shell');
  else if (!process.env.CHROME) {
    const m = chromeMarker();
    if (!m || m.zip !== pins().chrome.sha256 || m.binary !== sha256File(chromePath())) missing.push('a verified chrome-headless-shell (hash differs)');
  }
  for (const f of pins().fonts) {
    const p = `${fontDir()}/${f.file}`;
    if (!existsSync(p)) missing.push(f.file); else if (sha256File(p) !== f.sha256) missing.push(`${f.file} (hash differs)`);
  }
  if (missing.length) { console.error(`missing: ${missing.join(', ')}; run make release-video-doctor`); process.exit(2); }
}
