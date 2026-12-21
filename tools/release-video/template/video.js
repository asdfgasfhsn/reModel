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
const BEAT = 30, FADE = 15;
const W = 1920, H = 1080;
window.VIDEO = { fps_num: 115, fps_den: 2, frames: TL.frames, width: W, height: H };

const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
const ramp = (f, a, b) => clamp((f - a) / (b - a));
const ease = x => x * x * (3 - 2 * x);
const outCubic = x => 1 - Math.pow(1 - x, 3);
const pad6 = n => String(n).padStart(6, '0');
const esc = s => s.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[c]));

function h(tag, cls, attrs = {}, html) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  for (const [k, v] of Object.entries(attrs)) {
    if (k === 'style') Object.assign(e.style, v); else e.setAttribute(k, v);
  }
  if (html != null) e.innerHTML = html;
  return e;
}
// Text with an optional accent word, and the brand kept in its own case.
function rich(text, accent) {
  const brand = s => esc(s).replace(/reModel/g, '<span class="brand">reModel</span>');
  if (accent && text.includes(accent)) {
    const i = text.indexOf(accent);
    return brand(text.slice(0, i)) + '<b>' + brand(accent) + '</b>' + brand(text.slice(i + accent.length));
  }
  return brand(text);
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
function captionBlock(parent, beat, id) {
  const bottom = (DATA.safe?.bottom || 0) + 22;
  parent.append(h('div', 'gradient', { style: { bottom: (DATA.safe?.bottom || 0) - 80 + 'px' } }));
  const cap = h('div', 'cap', { style: { bottom: bottom + 'px' } });
  const left = h('div', '');
  const eb = chk(h('div', 'mono eyebrow', {}, rich(beat.eyebrow?.text || '')), 'caption', id + '.eyebrow', { cap: '1' });
  const hd = chk(h('h2', 'disp', { 'data-min': 84 }), 'headline', id + '.headline', { cap: '1' });
  left.append(eb, hd);
  const det = h('div', 'mono details');
  const lines = (beat.details || []).map((d, i) => { const s = chk(h('span', '', {}, rich(d.text)), 'detail', `${id}.detail${i}`, { cap: '1' }); det.append(s); return s; });
  cap.append(left, det);
  parent.append(cap);
  const state = { cap: -1 };
  return rf => {
    const caps = beat.captions || [];
    let ci = 0; caps.forEach((c, i) => { if (rf >= (c.from || 0)) ci = i; });
    if (ci !== state.cap && caps[ci]) { state.cap = ci; hd.innerHTML = rich(caps[ci].headline.text, caps[ci].headline.accent); }
    (beat.details || []).forEach((d, i) => lines[i].className = rf >= (d.from ?? 0) && rf < (d.to ?? 1e9) ? 'on' : '');
    const t = outCubic(ramp(rf, -FADE, 0));
    cap.style.opacity = t; cap.style.transform = `translateY(${(1 - t) * 50}px)`;
  };
}
function stamp(parent, id) {
  if (DATA.placeholder) parent.append(chk(h('div', 'mono stamp', {}, 'Placeholder footage'), 'detail', id + '.stamp'));
}
function titleBlock(parent, beat, id) {
  const t = h('div', 'title');
  t.append(chk(h('div', 'mono eyebrow', {}, rich(beat.eyebrow?.text || '')), 'detail', id + '.eyebrow'));
  const hd = chk(h('h2', 'disp', { 'data-min': 84 }, rich(beat.headline.text, beat.headline.accent)), 'headline', id + '.headline');
  t.append(hd); parent.append(t);
}

// ---------------------------------------------------------------- scenes
function sceneHook(tl) {
  const el = h('div', 'scene bg');
  const hk = DATA.hook;
  let panel, fitTargets;
  if (DATA.template === 'fixes') {
    panel = chk(h('div', 'hook-card', {}), 'panel', 'hook.panel', {});
    panel.dataset.panel = '1';
    panel.append(chk(h('div', 'mono eyebrow', {}, rich(hk.eyebrow.text)), 'detail', 'hook.eyebrow'));
    const h1 = chk(h('h1', 'disp', { 'data-min': 84 }, rich(hk.headline.text, hk.headline.accent)), 'headline', 'hook.headline');
    const lead = chk(h('p', '', { 'data-min': 44 }, rich(hk.lead.text)), 'text', 'hook.lead');
    panel.append(h1, lead);
    el.append(panel);
    fitTargets = [h1, lead];
  } else {
    el.append(fixedImg(DATA.artUrl[hk.art], { cls: 'full' }));
    const w = hk.window;
    panel = chk(h('div', 'hook-panel', { style: { left: w.x + 'px', top: w.y + 'px', width: w.w + 'px', height: w.h + 'px' } }), 'panel', 'hook.panel', { win: JSON.stringify(w) });
    panel.dataset.panel = '1';
    panel.append(chk(h('div', 'mono eyebrow', {}, rich(hk.eyebrow.text)), 'detail', 'hook.eyebrow'));
    const h1 = chk(h('h1', 'disp', { 'data-min': 84 }, rich(hk.headline.text, hk.headline.accent)), 'headline', 'hook.headline');
    const rule = h('div', 'rule');
    const lead = chk(h('p', '', { 'data-min': 44 }, rich(hk.lead.text)), 'text', 'hook.lead');
    const chips = h('div', 'chips mono');
    const chipEls = (hk.chips || []).map((c, i) => { const e = chk(h('span', 'chip', {}, rich(c.text)), 'chip', 'hook.chip' + i); chips.append(e); return e; });
    panel.append(h1, rule, lead, chips);
    el.append(panel);
    fitTargets = [h1, lead, ...chipEls];
    el._anim = (rf) => {
      rule.style.width = (220 + 640 * (rf === 0 ? 1 : outCubic(ramp(rf, 4, 44)))) + 'px';   // frame 0 is the poster: finished
      chipEls.forEach((c, i) => {
        const on = rf === 0 || (rf >= BEAT * i + 15 && rf < BEAT * i + 45);
        c.style.background = on ? '#ffe03a' : 'transparent'; c.style.color = on ? '#0b0b12' : '#fff'; c.style.borderColor = on ? '#ffe03a' : '#fff';
      });
    };
  }
  stamp(el, 'hook');
  scenes.push({ tl, el, panel, fitTargets, update: rf => { el._anim && el._anim(rf); } });
  return el;
}

function sceneFootage(tl, beat) {
  const el = h('div', 'scene');
  const info = DATA.shotInfo[beat.shot];
  const img = h('img', 'full', { alt: '' }); el.append(img);
  const cap = captionBlock(el, beat, tl.id);
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => { cap(rf); return setImg(img, shotUrl(beat.shot, rf)); } });
}

function sceneCompare(tl, beat) {
  const el = h('div', 'scene bg');
  titleBlock(el, beat, tl.id);
  const imgs = [], panels = [];
  beat.shots.forEach((name, i) => {
    const s = DATA.shotInfo[name];
    const x = i === 0 ? 10 : W - 10 - s.w, y = 270;
    const p = h('div', 'panel', { style: { left: x + 'px', top: y + 'px', width: s.w + 'px', height: s.h + 'px' } });
    p.dataset.panel = '1'; chk(p, 'panel', `${tl.id}.panel${i}`);
    const img = chk(h('img', '', { alt: '' }), 'media', `${tl.id}.shot${i}`); p.append(img); el.append(p);
    const lab = chk(h('div', 'mono label', { style: { left: x + 'px', top: y + s.h + 18 + 'px' } }, rich(beat.labels?.[i]?.text || '')), 'detail', `${tl.id}.label${i}`);
    el.append(lab); imgs.push(img); panels.push(p);
  });
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => Promise.all(imgs.map((img, i) => setImg(img, shotUrl(beat.shots[i], rf)))) });
}

function sceneMenu(tl, beat) {
  const el = h('div', 'scene bg');
  titleBlock(el, beat, tl.id);
  const px = beat.panel || { x: 760, y: 270, w: 1090, h: 700 };
  const p = h('div', 'panel', { style: { left: px.x + 'px', top: px.y + 'px', width: px.w + 'px', height: px.h + 'px' } });
  p.dataset.panel = '1'; chk(p, 'panel', tl.id + '.panel');
  const imgs = beat._stills.map((s, i) => {
    const img = chk(h('img', '', { alt: '', style: { left: Math.round((px.w - s.w) / 2) + 'px', top: Math.round((px.h - s.h) / 2) + 'px' } }), 'media', `${tl.id}.still${i}`);
    p.append(img); return img;
  });
  const hls = (beat.highlights || []).map((r, i) => { const d = h('div', 'hl', { style: { left: r.x + 'px', top: r.y + 'px', width: r.w + 'px', height: r.h + 'px' } }); chk(d, 'media', `${tl.id}.hl${i}`); p.append(d); return d; });
  el.append(p);
  if (beat.note) el.append(chk(h('div', 'mono', { style: { position: 'absolute', left: '70px', top: '420px', width: '620px', fontSize: '36px', lineHeight: 1.4 } }, rich(beat.note.text)), 'detail', tl.id + '.note'));
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => {
    const swap = beat._stills.length > 1 ? beat.swapAt ?? Math.floor(tl.frames / 2) : 1e9;
    const t = ease(ramp(rf, swap - 15, swap));
    const waitFor = imgs.map((img, i) => { img.style.opacity = i === 0 ? 1 : t; return setImg(img, beat._stills[i].url); });
    (beat.highlights || []).forEach((r, i) => hls[i].style.display = rf >= (r.from ?? 0) && rf < (r.to ?? 1e9) ? '' : 'none');
    return Promise.all(waitFor);
  } });
}

function sceneTerminal(tl, beat) {
  const el = h('div', 'scene bg');
  titleBlock(el, beat, tl.id);
  const px = beat.panel || { x: 70, y: 290, w: 1780, h: 680 };
  const p = h('div', 'panel', { style: { left: px.x + 'px', top: px.y + 'px', width: px.w + 'px', height: px.h + 'px' } });
  p.dataset.panel = '1'; chk(p, 'panel', tl.id + '.panel');
  const t = chk(h('div', 'mono term', { style: { width: px.w + 'px', height: px.h + 'px' } }), 'detail', tl.id + '.text');
  p.append(t); el.append(p);
  const cmd = '$ ' + beat.command.text, lines = beat.output.lines;
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => {
    const typed = Math.min(cmd.length, Math.max(0, Math.floor((rf - 15) / 2)));
    const shownLines = typed < cmd.length ? 0 : Math.min(lines.length, 1 + Math.floor((rf - 15 - cmd.length * 2) / 15));
    let html = `<span class="prompt">${esc(cmd.slice(0, typed))}</span>`;
    if (typed >= cmd.length) html += '\n' + lines.slice(0, Math.max(0, shownLines)).map(l => `<span class="out">${esc(l)}</span>`).join('\n');
    else html += '<span class="cursor"> </span>';
    t.innerHTML = html;
  } });
}

function sceneList(tl, beat) {
  const el = h('div', 'scene bg');
  titleBlock(el, beat, tl.id);
  const rows = h('div', 'rows');
  const re = beat.rows.map((r, i) => { const e = chk(h('div', 'row', { 'data-min': 44 }, rich(r.text)), 'text', `${tl.id}.row${i}`); rows.append(e); return e; });
  rows.dataset.panel = '1'; rows.style.height = (H - 290 - 60) + 'px';
  el.append(rows);
  stamp(el, tl.id);
  scenes.push({ tl, el, update: rf => re.forEach((e, i) => { const t = outCubic(ramp(rf, 20 + i * 15, 35 + i * 15)); e.style.opacity = t; e.style.transform = `translateX(${(1 - t) * 60}px)`; }) });
}

function sceneEnd(tl) {
  const e = DATA.end;
  const el = h('div', 'scene end');
  if (e.art) el.append(fixedImg(DATA.artUrl[e.art], { cls: 'art' }));
  el.dataset.panel = '1';
  el.append(chk(h('div', 'mono eyebrow', {}, rich(e.eyebrow.text)), 'detail', 'end.eyebrow'));
  el.append(chk(h('h1', 'disp', { 'data-min': 84 }, rich(e.title.text)), 'headline', 'end.title'));
  const lines = e.lines.map((l, i) => chk(h('p', '', {}, rich(l.text)), 'text', 'end.line' + i));
  el.append(...lines);
  el.append(chk(h('div', 'mono url', {}, rich(e.url.text)), 'detail', 'end.url'));
  (e.limits || []).forEach((l, i) => el.append(chk(h('p', '', { style: { marginTop: i ? '8px' : '34px', fontSize: '44px', color: '#cfe2ff' } }, rich(l.text)), 'text', 'end.limit' + i)));
  el.append(chk(h('div', 'mono foot', {}, rich(e.credit.text)), 'detail', 'end.credit'));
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
    const last = i === scenes.length - 1;
    if (i > 0) {
      const t = outCubic(ramp(f, s.tl.start - FADE, s.tl.start));
      if (last) { s.el.style.opacity = 1; s.el.style.transform = t >= 1 ? '' : `translateX(${(1 - t) * W}px)`; }
      else { s.el.style.opacity = ease(ramp(f, s.tl.start - FADE, s.tl.start)); s.el.style.transform = ''; }
    }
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
      fontSize: parseFloat(cs.fontSize), text: e.textContent, rendered: e.innerText,
      // line boxes of tight display type overshoot a little; that is not a spill
      overflow: e.dataset.chk !== 'media' && (e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + (e.dataset.chk === 'panel' ? 30 : Math.max(1, 0.2 * parseFloat(cs.fontSize)))) };
  });
};

window.ready = Promise.all([
  document.fonts.load('italic 900 100px "Barlow Condensed"'),
  document.fonts.load('600 50px "Barlow Condensed"'),
  document.fonts.load('500 25px "IBM Plex Mono"'),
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
