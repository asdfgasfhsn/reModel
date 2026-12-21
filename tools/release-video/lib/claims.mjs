// The claims check. Every string a viewer reads is an object { text, src: [...] }
// in the data object. A src entry is "FILE: fragment": the fragment must occur
// word for word (white space aside) in that file, and for CHANGELOG.md inside
// the version's own section. Entries may also be "=version" (the text carries
// the version number) or "=fixed" (a line from FIXED below). The build fails on
// the first unmet claim, on forbidden wording, and on a comparative whose word
// is not in one of its own sources.

import { createHash } from 'node:crypto';
import { gameNames } from './games.mjs';

export const FIXED = [
  "Game picture: reModel's own render. Frame art: original, made for reModel.",
  'Placeholder footage',
];

// Phrases about unannounced work are refused without being written out here: the
// list holds sha256 hashes of the normalised phrase (lower case, letters and digits
// only, single spaces). Every 1- to 3-word window of each visible string is hashed
// and compared. A test can add a hash through checkClaims' extraRefused option.
export const REFUSED_HASHES = [
  'a63f0dfe98cc2a03a21873a3ab0d209eae44045e3810b79a104d42783e2ca194',
  'db10e65f58aadc92c8db84ed9bcff87aa5d8d702dee18977c09c684aa75b0d46',
  'eda8cdb08c25a83bc791e1e8d7c2e494805cc3fb9af0369ff927109319fa5f80'
];
const words = s => String(s).toLowerCase().split(/[^a-z0-9]+/).filter(Boolean);
const sha = s => createHash('sha256').update(s).digest('hex');
export const phraseHash = phrase => sha(words(phrase).join(' '));
export function refusedPhrase(text, extra = []) {
  const set = new Set([...REFUSED_HASHES, ...extra]);
  const w = words(text);
  for (let n = 1; n <= 3; n++) for (let i = 0; i + n <= w.length; i++) if (set.has(sha(w.slice(i, i + n).join(' ')))) return true;
  return false;
}
const MIN_FRAGMENT_CHARS = 12, MIN_FRAGMENT_WORDS = 2;
const SRC_FILE = /^(CHANGELOG(\.md)?|README\.md|docs\/[\w./-]+)$/;
// A comparative or a superlative needs its word inside one of its own sources.
const COMPARATIVE = new RegExp(/\b(faster|fastest|best|better|first|most|more\s+accurate|accurate|smoother|improved|easier|leading|ever|\w+er\s+than|\d+\s*%|\d+x)\b/.source, 'gi');
const SIGNAL = /\b(?:game|event|input|lamp|session)\.[a-z0-9_]+(?:\.[a-z0-9_]+)*/g;
const COMMAND = /\bremodel(?:-play)?\s+[a-z][a-z-]*(?:\s+[a-z][a-z-]*)?/g;
const FLAG = /(?<![\w-])--[a-z][a-z0-9-]*/g;

export const norm = s => String(s).replace(/\s+/g, ' ').trim();

export function extractSection(changelog, version, unreleased = false) {
  const lines = changelog.split('\n');
  const head = unreleased ? /^##\s+Unreleased\b/i : new RegExp(`^##\\s+${version.replace(/\./g, '\\.')}(\\s|$|\\()`);
  const start = lines.findIndex(l => head.test(l));
  if (start < 0) return null;
  let end = lines.findIndex((l, i) => i > start && /^##\s/.test(l));
  if (end < 0) end = lines.length;
  return lines.slice(start, end).join('\n');
}

// Every { text, src } in the data, with its path. A node is a claim when it has
// a string "text". Everything is checked: video.js draws no text the data does not carry.
export function collect(node, path = '$', out = []) {
  if (Array.isArray(node)) node.forEach((x, i) => collect(x, `${path}[${i}]`, out));
  else if (node && typeof node === 'object') {
    if (typeof node.text === 'string') out.push({ path, text: node.text, src: node.src });
    for (const [k, v] of Object.entries(node)) if (k !== 'src' && typeof v === 'object') collect(v, `${path}.${k}`, out);
  }
  return out;
}

function parseSrc(entry) {
  if (entry === '=version' || entry === '=fixed') return { kind: entry };
  const m = /^([^:]+?):\s+([\s\S]+)$/.exec(entry);
  return m ? { kind: 'file', file: m[1].trim(), fragment: m[2] } : null;
}

export function checkClaims(data, { changelog, readDoc = () => null, unreleased = false, extraRefused = [], games = gameNames() }) {
  const errors = [], table = [];
  const version = data.version;
  const section = extractSection(changelog, version, unreleased);
  if (section === null) return { errors: [`CHANGELOG has no "## ${unreleased ? 'Unreleased' : version}" section`], table, section: null };
  const sectionN = norm(section);
  const docCache = new Map();
  const doc = f => { if (!docCache.has(f)) docCache.set(f, readDoc(f)); return docCache.get(f); };

  for (const c of collect(data)) {
    const where = `${c.path} "${c.text}"`;
    const srcs = Array.isArray(c.src) ? c.src : (c.src ? [c.src] : []);
    if (!srcs.length) { errors.push(`${where}: no src`); continue; }
    const used = [];
    for (const raw of srcs) {
      const s = parseSrc(raw);
      if (!s) { errors.push(`${where}: unreadable src "${raw}" (want "FILE: fragment")`); continue; }
      if (s.kind === '=version') {
        if (!c.text.includes(version)) errors.push(`${where}: src =version but the text lacks ${version}`);
        used.push({ src: raw, fragment: version });
      } else if (s.kind === '=fixed') {
        if (!FIXED.includes(c.text)) errors.push(`${where}: src =fixed but the text is not in the fixed list`);
        used.push({ src: raw, fragment: c.text });
      } else {
        const frag = norm(s.fragment);
        const isLog = /^(CHANGELOG(\.md)?)$/.test(s.file);
        if (!SRC_FILE.test(s.file) || s.file.split('/').includes('..')) {
          errors.push(`${where}: src file "${s.file}" is not allowed (only CHANGELOG.md, README.md and docs/**)`);
        } else if (frag.length < MIN_FRAGMENT_CHARS || frag.split(' ').length < MIN_FRAGMENT_WORDS) {
          errors.push(`${where}: src fragment "${frag}" is too short (at least ${MIN_FRAGMENT_CHARS} characters and ${MIN_FRAGMENT_WORDS} words)`);
        } else {
          const hay = isLog ? sectionN : doc(s.file) == null ? null : norm(doc(s.file));
          if (hay === null) errors.push(`${where}: src file ${s.file} cannot be read`);
          else if (!hay.includes(frag)) errors.push(`${where}: "${frag.slice(0, 70)}" is not in ${isLog ? `the ${unreleased ? 'Unreleased' : version} section of ` : ''}${s.file}`);
        }
        used.push({ src: raw, fragment: frag });
      }
    }
    if (refusedPhrase(c.text, extraRefused)) errors.push(`${where}: wording about unannounced work is refused`);
    for (const m of c.text.matchAll(/re-?model/gi)) {
      if (m[0] !== 'reModel' && m[0] !== 'remodel') errors.push(`${where}: "${m[0]}": the project is spelled reModel (lowercase remodel only for the command)`);
    }
    const lowUsed = used.map(u => u.fragment.toLowerCase());
    for (const comp of new Set([...c.text.matchAll(COMPARATIVE)].map(m => m[0].toLowerCase()))) {
      if (!lowUsed.some(f => f.includes(comp))) errors.push(`${where}: "${comp}" is a comparative no source states`);
    }
    const lowText = ' ' + words(c.text).join(' ') + ' ';
    const lowHay = ' ' + words([sectionN, ...lowUsed].join(' ')).join(' ') + ' ';
    for (const g of games) {
      const gw = ' ' + words(g).join(' ') + ' ';
      if (lowText.includes(gw) && !lowHay.includes(gw)) errors.push(`${where}: game "${g}" is in neither the section nor a cited source`);
    }
    // Names a viewer can type or read: they must occur in the version's section.
    for (const [re, kind] of [[SIGNAL, 'signal'], [COMMAND, 'command'], [FLAG, 'flag']]) {
      for (const m of c.text.matchAll(re)) if (!sectionN.includes(m[0])) errors.push(`${where}: ${kind} "${m[0]}" is not in the section`);
    }
    table.push({ path: c.path, text: c.text, src: used.map(u => u.src) });
  }
  return { errors, table, section };
}

export function formatTable(table) {
  return table.map(r => `${r.path}\n  ${JSON.stringify(r.text)}\n${r.src.map(s => `    <- ${s.replace(/\s+/g, ' ').slice(0, 160)}`).join('\n')}`).join('\n');
}
