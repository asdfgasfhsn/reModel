'use strict';
// reModel release video page (shared by release.html and fixes.html). Our own code.
//
// Contract with capture.mjs:
//   window.VIDEO     { fps_num, fps_den, frames, width, height }
//   window.ready     Promise: fonts and fixed art decoded, frame 0 drawn
//   window.renderAt(f)  draws frame f (integer); resolves when every image it needs is decoded
//   window.LAYOUT()  what is on screen right now, for the layout check (lib/layout.mjs)
// Frame f is a pure function of f and DATA: no wall clock, no Math.random, no CSS
// animation, no network. Every image is shown at its own pixel size (the build
// scales art and stills beforehand), because a browser's resampling varies run to run.
const DATA = window.DATA, TL = window.TL;
const FADE = 15;
const W = 1920, H = 1080;
window.VIDEO = { fps_num: 115, fps_den: 2, frames: TL.frames, width: W, height: H };

const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
const ramp = (f, a, b) => clamp((f - a) / (b - a));
const ease = x => x * x * (3 - 2 * x);
const outCubic = x => 1 - Math.pow(1 - x, 3);
const pad6 = n => String(n).padStart(6, '0');
const esc = s => s.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[c]));

const SVG_TAGS = new Set(['svg', 'g']);
function h(tag, cls, attrs = {}, html) {
  const e = SVG_TAGS.has(tag) ? document.createElementNS('http://www.w3.org/2000/svg', tag) : document.createElement(tag);
  if (cls) e.setAttribute('class', cls);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === 'style') Object.assign(e.style, v); else e.setAttribute(k, v);
  }
  if (html != null) e.innerHTML = html;
  return e;
}
// Text with the brand kept in its own case and commands, signals, flags and kind names in mono.
const CODE = /remodel(?:-play)?\s+[a-z][a-z-]*(?:\s+[a-z][a-z-]*)?|\b(?:game|event|input|lamp|session)\.[a-z0-9_]+(?:\.[a-z0-9_]+)*|(?<![\w-])--[a-z][a-z0-9-]*|\bkind-[a-z]+|\b[\w/-]+\.(?:md|txt)\b/g;
function rich(text) {
  const brand = s => esc(s).replace(/reModel/g, '<span class="brand">reModel</span>');
  let out = '', at = 0;
  for (const m of text.matchAll(CODE)) { out += brand(text.slice(at, m.index)) + '<code>' + esc(m[0]) + '</code>'; at = m.index + m[0].length; }
  return out + brand(text.slice(at));
}
const chk = (el, role, id, extra = {}) => { el.dataset.chk = role; el.dataset.id = id; for (const [k, v] of Object.entries(extra)) el.dataset[k] = v; return el; };

// Images: one src per element, awaited with decode() so frame f is complete.
const shownSrc = new WeakMap();
function setImg(img, url) {
  if (shownSrc.get(img) === url) return Promise.resolve();
  shownSrc.set(img, url);
  img.src = url;
  return img.decode().catch(() => { throw new Error('image missing or undecodable: ' + url); });
}
const shotUrl = (name, i) => { const s = DATA.shotInfo[name]; return `${s.dir}/${pad6(clamp(i, 0, s.count - 1))}.${s.ext}`; };

// Shrink fitting: reduce font sizes (never below data-min) until the panel holds its content.
function shrinkToFit(panel, targets) {
  for (let n = 0; n < 60; n++) {
    const over = panel.scrollHeight > panel.clientHeight + 30 || targets.some(t => t.scrollWidth > t.clientWidth + 1);
    if (!over) return;
    let moved = false;
    for (const t of targets) {
      const fs = parseFloat(getComputedStyle(t).fontSize), min = +(t.dataset.min || 0);
      if (fs * 0.96 >= min) { t.style.fontSize = fs * 0.96 + 'px'; moved = true; }
    }
    if (!moved) return;
  }
}

const stage = document.getElementById('stage');
const scenes = [];            // { tl, el, update(rf, f) -> Promise|undefined }
const waits = [];             // fixed art that must be decoded before frame 0

function fixedImg(url, attrs = {}) {
  const img = h('img', attrs.cls || '', { alt: '', style: attrs.style || {} });
  img.src = url; shownSrc.set(img, url); waits.push(img.decode());
  return img;
}
const sayText = (beat, fallback = '') => beat.say ? rich(beat.say.text) : fallback;
function stamp(parent, id) {
  if (DATA.placeholder) parent.append(chk(h('div', 'mono stamp', {}, 'Placeholder footage'), 'detail', id + '.stamp'));
}
// The spoken line under a rule at the foot of a panel scene.
function statement(parent, beat, id, top) {
  if (!beat.say) return;
  parent.append(h('div', 'rulebar', { style: { top: top - 30 + 'px' } }));
  parent.append(chk(h('p', 'statement', { style: { top: top + 'px' } }, sayText(beat)), 'text', id + '.say'));
}

// ---------------------------------------------------------------- scenes
function sceneHook(tl) {
  const el = h('div', 'scene dark');
  const hk = DATA.hook;
  let panel;
  const ver = chk(h('div', 'ver', {}, rich(hk.version.text)), 'detail', 'hook.version');
  const h1 = chk(h('h1', '', { 'data-min': 84 }, rich(hk.headline.text)), 'headline', 'hook.headline');
  const lead = chk(h('p', 'lead', { 'data-min': 40 }, rich(hk.say ? hk.say.text : hk.lead.text)), 'text', 'hook.lead');
  if (DATA.template === 'fixes') {
    panel = h('div', 'hook-card'); panel.dataset.panel = '1';
  } else {
    el.append(fixedImg(DATA.artUrl[hk.art], { cls: 'full' }));
    const w = hk.window;
    panel = h('div', 'hook-panel', { style: { left: w.x + 'px', top: w.y + 'px', width: w.w + 'px', height: w.h + 'px' } });
    panel.dataset.panel = '1'; panel.dataset.win = JSON.stringify(w);
    chk(panel, 'panel', 'hook.panel', { win: JSON.stringify(w) });
  }
  panel.append(ver, h1, lead);
  el.append(panel);
  stamp(el, 'hook');
  scenes.push({ tl, el, panel, fitTargets: [h1, lead], update: () => {} });
  return el;
}

// Leaders: a thin line from each bind row to each lamp it drives, drawn from the row's own place on the page.
function drawLeaders(svg, plate, binds, A, rowEls) {
  const p = A.plate, cx = p.x + p.w / 2, n = { L: 0, R: 0 };
  const sideOf = t => (t.x + t.w / 2 < cx ? 'L' : 'R');
  A.rows.forEach(r => r.targets.forEach(t => n[sideOf(t)]++));
  const used = { L: 0, R: 0 };
  A.rows.forEach((r, i) => {
    const el = rowEls[i], y = Math.round(p.y + binds.offsetTop + el.offsetTop + 16);   // the middle of the row's first line (the plate is the binds' offset parent)
    r.targets.forEach(t => {
      const s = sideOf(t), edge = s === 'L' ? p.x : p.x + p.w;
      let pts;
      if (A.from === 'side') {
        const d = (A.channel ?? 14) + 14 * (n[s] - 1 - used[s]++), sx = s === 'L' ? t.x : t.x + t.w, sy = t.y + t.h / 2, vx = s === 'L' ? sx - d : sx + d;
        pts = [[sx, sy], [vx, sy], [vx, y], [edge, y]];
      } else {
        used[s]++;
        const x = t.x + t.w / 2;
        pts = [[x, t.y + t.h + 6], [x, y], [edge, y]];
      }
      const g = h('g', '', {}); g.dataset.row = i;
      g.innerHTML = `<polyline points="${pts.map(q => q.map(Math.round).join(',')).join(' ')}"/><rect x="${Math.round(pts[0][0]) - 4}" y="${Math.round(pts[0][1]) - 4}" width="8" height="8"/>`;
      svg.append(g);
    });
  });
}

function sceneFootage(tl, beat) {
  const el = h('div', 'scene');
  const img = h('img', 'full', { alt: '' }); el.append(img);
  const A = beat.annotate, safe = beat.safe?.bottom ?? DATA.safe?.bottom ?? 0;
  const lamps = A ? Object.entries(A.lamps).map(([name, b]) => ({ name, ...b })) : [];
  const extra = { cap: '1', safe: String(safe), lamps: JSON.stringify(lamps) };
  let svg = null, rowEls = [], leadersDone = false, plate, bindsEl = null;
  const pos = A ? { left: A.plate.x + 'px', top: A.plate.y + 'px', width: A.plate.w + 'px', height: A.plate.h + 'px' }
    : { left: '70px', right: '70px', bottom: safe + 22 + 'px' };
  if (A) { svg = h('svg', 'leaders', { width: W, height: H }); el.append(svg); }
  plate = chk(h('div', 'plate', { style: pos }), 'panel', tl.id + '.plate', extra);
  plate.dataset.panel = '1';
  const say = chk(h('p', 'say', {}, sayText(beat)), 'caption', tl.id + '.say', extra);
  plate.append(say);
  if (A) {
    const binds = bindsEl = h('div', 'binds', { style: { height: (A.slots ?? A.rows.length) * 32 + 'px' } });
    rowEls = A.rows.map((r, i) => { const d = chk(h('div', 'bind', { style: { top: (r.slot ?? i) * 32 + 'px' } }, esc(r.text)), 'annotation', `${tl.id}.bind${i}`, extra); binds.append(d); return d; });
    plate.append(binds);
  }
  el.append(plate);
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => {
    if (A && !leadersDone) { drawLeaders(svg, plate, bindsEl, A, rowEls); leadersDone = true; }
    const t = outCubic(ramp(rf, -FADE, 0));
    plate.style.opacity = t;
    if (A) A.rows.forEach((r, i) => {
      const on = outCubic(ramp(rf, r.from ?? 0, (r.from ?? 0) + 12)) * (1 - ease(ramp(rf, r.to ?? 1e9, (r.to ?? 1e9) + 12)));
      rowEls[i].style.opacity = on;
      svg.querySelectorAll(`g[data-row="${i}"]`).forEach(g => { g.style.opacity = on; });
    });
    return setImg(img, shotUrl(beat.shot, rf));
  } });
}

function sceneCompare(tl, beat) {
  const el = h('div', 'scene dark');
  const imgs = [];
  beat.shots.forEach((name, i) => {
    const s = DATA.shotInfo[name];
    const x = i === 0 ? 30 : W - 30 - s.w, y = 70;
    const p = h('div', 'panel', { style: { left: x + 'px', top: y + 'px', width: s.w + 'px', height: s.h + 'px' } });
    p.dataset.panel = '1'; chk(p, 'panel', `${tl.id}.panel${i}`);
    const img = chk(h('img', '', { alt: '' }), 'media', `${tl.id}.shot${i}`); p.append(img); el.append(p);
    el.append(chk(h('div', 'label', { style: { left: x + 'px', top: y + s.h + 18 + 'px' } }, rich(beat.labels?.[i]?.text || '')), 'text', `${tl.id}.label${i}`));
    imgs.push(img);
  });
  statement(el, beat, tl.id, 800);
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => Promise.all(imgs.map((img, i) => setImg(img, shotUrl(beat.shots[i], rf)))) });
}

function sceneMenu(tl, beat) {
  const el = h('div', 'scene dark');
  const px = beat.panel || { x: 380, y: 50, w: 1160, h: 700 };
  const p = h('div', 'panel', { style: { left: px.x + 'px', top: px.y + 'px', width: px.w + 'px', height: px.h + 'px' } });
  p.dataset.panel = '1'; chk(p, 'panel', tl.id + '.panel');
  const imgs = beat._stills.map((s, i) => {
    const img = chk(h('img', '', { alt: '', style: { left: Math.round((px.w - s.w) / 2) + 'px', top: Math.round((px.h - s.h) / 2) + 'px' } }), 'media', `${tl.id}.still${i}`);
    p.append(img); return img;
  });
  const hls = (beat.highlights || []).map((r, i) => { const d = h('div', 'hl', { style: { left: r.x + 'px', top: r.y + 'px', width: r.w + 'px', height: r.h + 'px' } }); chk(d, 'media', `${tl.id}.hl${i}`); p.append(d); return d; });
  el.append(p);
  statement(el, beat, tl.id, 830);
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => {
    const swap = beat._stills.length > 1 ? beat.swapAt ?? Math.floor(tl.frames / 2) : 1e9;
    const t = ease(ramp(rf, swap - 15, swap));
    const waitFor = imgs.map((img, i) => { img.style.opacity = i === 0 ? 1 : t; return setImg(img, beat._stills[i].url); });
    (beat.highlights || []).forEach((r, i) => hls[i].style.display = rf >= (r.from ?? 0) && rf < (r.to ?? 1e9) ? '' : 'none');
    return Promise.all(waitFor);
  } });
}

// A terminal showing the command's real output, with a numbered key beside it.
function sceneTerminal(tl, beat) {
  const el = h('div', 'scene dark');
  const out = beat.output.lines, keys = beat._keys;       // keys: [{ line, term, text }] (build resolved the output line of each)
  const px = { x: 60, y: 40, w: 1230, h: 780 };
  const term = chk(h('div', 'term', { style: { left: px.x + 'px', top: px.y + 'px', width: px.w + 'px', height: px.h + 'px' } }), 'annotation', tl.id + '.text');
  term.dataset.panel = '1';
  el.append(term);
  const tab = h('table', 'key', { style: { left: '1350px', top: px.y + 'px', width: '510px' } });
  const rows = keys.map((k, i) => {
    const tr = h('tr', '', {});
    tr.append(h('td', '', {}, `<span class="n">${i + 1}</span>`), chk(h('td', 't', {}, esc(k.term)), 'annotation', `${tl.id}.key${i}.term`), chk(h('td', 'd', {}, rich(k.text.text)), 'detail', `${tl.id}.key${i}`));
    tab.append(tr); return tr;
  });
  el.append(tab);
  statement(el, beat, tl.id, 870);
  const cmd = '$ ' + beat.command.text;
  const typeEnd = 15 + cmd.length * 2;
  const lastLine = tl.frames - 40;
  const gap = Math.max(2, Math.min(15, Math.floor((lastLine - typeEnd - 10) / Math.max(1, out.length))));
  const lineAt = i => typeEnd + 10 + i * gap;
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => {
    const typed = Math.min(cmd.length, Math.max(0, Math.floor((rf - 15) / 2)));
    let html = `<div class="ln">${esc(cmd.slice(0, typed))}${typed < cmd.length ? '<span class="cursor"> </span>' : ''}</div>`;
    if (typed >= cmd.length) out.forEach((l, i) => {
      if (rf < lineAt(i)) return;
      const k = keys.findIndex(x => x.line === i);
      html += `<div class="ln">${k >= 0 ? `<span class="n">${k + 1}</span>` : ''}${esc(l) || ' '}</div>`;
    });
    term.innerHTML = html;
    rows.forEach((tr, i) => { tr.style.opacity = rf >= lineAt(keys[i].line) ? 1 : 0.0; });
  } });
}

function sceneList(tl, beat) {
  const el = h('div', 'scene dark');
  const tab = h('table', 'tab', { style: { left: '120px', top: '150px', width: '1680px' } });
  const re = beat.rows.map((r, i) => { const tr = h('tr', '', {}); tr.append(chk(h('td', '', { 'data-min': 40 }, rich(r.text)), 'text', `${tl.id}.row${i}`)); tab.append(tr); return tr; });
  el.append(tab);
  statement(el, beat, tl.id, 830);
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => re.forEach((e, i) => { e.style.opacity = outCubic(ramp(rf, 12 + i * 15, 27 + i * 15)); }) });
}

function sceneEnd(tl) {
  const e = DATA.end;
  const el = h('div', 'scene end dark');
  el.dataset.panel = '1';
  if (e.logo) el.append(fixedImg(DATA.artUrl[e.logo], { cls: 'logo' }));
  el.append(chk(h('h1', '', { 'data-min': 84 }, rich(e.title.text)), 'headline', 'end.title'));
  const tab = h('table', '');
  (e.rows || []).forEach((r, i) => { const tr = h('tr', ''); tr.append(chk(h('td', '', {}, rich(r.label.text)), 'text', `end.row${i}.label`), chk(h('td', '', {}, rich(r.value.text)), 'detail', `end.row${i}.value`)); tab.append(tr); });
  el.append(tab);
  const notes = [...(e.say ? [e.say] : []), ...(e.limits || [])];
  notes.forEach((l, i) => el.append(chk(h('p', 'note', { style: { marginTop: i ? '10px' : '0' } }, rich(l.text)), 'text', 'end.note' + i)));
  el.append(chk(h('p', 'cred', {}, rich(e.credit.text)), 'detail', 'end.credit'));
  stamp(el, 'end');
  scenes.push({ tl, el, update: () => {} });
}

TL.scenes.forEach((tl, i) => {
  const beat = i > 0 && i < TL.scenes.length - 1 ? DATA.beats[i - 1] : null;
  const before = scenes.length;
  if (tl.kind === 'hook') sceneHook(tl);
  else if (tl.kind === 'end') sceneEnd(tl);
  else ({ footage: sceneFootage, compare: sceneCompare, menu: sceneMenu, terminal: sceneTerminal, list: sceneList }[tl.kind] || (() => { throw new Error('unknown beat kind ' + tl.kind); }))(tl, beat);
  stage.append(scenes[before].el);
});

window.renderAt = function (f) {
  f = Math.round(clamp(f, 0, TL.frames - 1));
  const need = [];
  scenes.forEach((s, i) => {
    const next = scenes[i + 1];
    const from = i === 0 ? 0 : s.tl.start - FADE;
    const covered = next && f >= next.tl.start;
    const vis = f >= from && !covered;
    s.el.style.display = vis ? '' : 'none';
    if (!vis) return;
    if (i > 0) s.el.style.opacity = ease(ramp(f, s.tl.start - FADE, s.tl.start));
    const r = s.update(f - s.tl.start);
    if (r) need.push(r);
  });
  return Promise.all(need);
};

window.LAYOUT = function () {
  const rect = e => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; };
  const shown = e => { for (let n = e; n && n !== document.body; n = n.parentElement) { const cs = getComputedStyle(n); if (cs.display === 'none' || +cs.opacity < 0.05) return false; } return true; };
  return [...document.querySelectorAll('[data-chk]')].filter(shown).map(e => {
    const cs = getComputedStyle(e);
    const pe = e.parentElement && e.parentElement.closest('[data-panel]');
    const own = e.dataset.chk === 'panel';
    return { id: e.dataset.id, role: e.dataset.chk, cap: e.dataset.cap === '1', rect: rect(e),
      panel: own ? null : (e.hasAttribute('data-panel') ? rect(e) : pe ? rect(pe) : null),
      win: e.dataset.win ? JSON.parse(e.dataset.win) : null,
      safeBottom: e.dataset.safe != null ? +e.dataset.safe : undefined,
      lamps: e.dataset.lamps ? JSON.parse(e.dataset.lamps) : undefined,
      fontSize: parseFloat(cs.fontSize), text: e.textContent, rendered: e.innerText,
      // line boxes of tight display type overshoot a little; that is not a spill
      overflow: e.dataset.chk !== 'media' && (e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + (e.dataset.chk === 'panel' ? 30 : Math.max(1, 0.2 * parseFloat(cs.fontSize)))) };
  });
};

window.ready = Promise.all([
  document.fonts.load('700 100px Archivo'), document.fonts.load('500 38px Archivo'), document.fonts.load('400 38px Archivo'),
  document.fonts.load('400 25px "IBM Plex Mono"'), document.fonts.load('500 25px "IBM Plex Mono"'),
  ...waits,
]).then(async () => {
  await renderAt(0);
  // Fit each hook panel once the fonts are in: text shrinks (never below its minimum) instead of spilling.
  for (const s of scenes) if (s.panel) shrinkToFit(s.panel, s.fitTargets);
  await renderAt(0);
});

// Preview only (never used by the capture): fit to the window and play in real time.
const q = new URLSearchParams(location.search);
if (!navigator.webdriver && !q.has('capture')) {
  const fit = () => { stage.style.transform = `scale(${Math.min(innerWidth / W, innerHeight / H)})`; };
  addEventListener('resize', fit); fit();
  ready.then(() => {
    if (q.has('f')) return renderAt(+q.get('f'));
    const t0 = performance.now();
    const tick = async () => { await renderAt(Math.floor((performance.now() - t0) / 1000 * 57.5) % TL.frames); requestAnimationFrame(tick); };
    tick();
  });
}
