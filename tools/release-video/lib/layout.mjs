// The layout check, pure: the page reports what it drew (window.LAYOUT()), this
// judges it. An item is { id, role, panel, rect, win, fontSize, text, rendered,
// overflow, safe }:
//   rect, panel   {x,y,w,h} in stage pixels; panel is the nearest [data-panel]
//   win           the see-through window rect the panel must stay inside, or null
//   role          headline | text | detail | caption | annotation | panel | media
//   cap           true for a caption or annotation element: it must stay out of the bottom safe area
//                 and off every lamp box of its scene
//   safeBottom    this beat's own safe.bottom, when it sets one
//   lamps         [{ name, x, y, w, h }] the lamp boxes of the frame under it, in stage pixels
//   rendered      innerText (after CSS text-transform), text the raw text
//   overflow      the element's own content is wider or taller than its box
//   picture       {x,y,w,h} the game picture's rectangle: a caption or annotation must stay off it
//   lamp          for role marker (an outline): the lamp's box it must sit on
// Violations are strings; an empty list is a pass.

// plate-caption and plate-row: the spoken line and the bind rows of an annotated beat's plate, which sits on the frame's floor.
export const MIN_FONT = { headline: 84, text: 40, detail: 30, caption: 34, annotation: 24, 'plate-caption': 28, 'plate-row': 20 };
const EPS = 0.75;
const inside = (r, p) => r.x >= p.x - EPS && r.y >= p.y - EPS && r.x + r.w <= p.x + p.w + EPS && r.y + r.h <= p.y + p.h + EPS;
const overlap = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

export function checkLayout(items, { width = 1920, height = 1080, safeBottom = 0, minFont = MIN_FONT } = {}) {
  const v = [];
  const stage = { x: 0, y: 0, w: width, h: height };
  for (const it of items) {
    const tag = `${it.id} (${it.role})`;
    if (!inside(it.rect, stage)) v.push(`${tag} crosses the frame edge: ${fmt(it.rect)}`);
    if (it.panel && !inside(it.rect, it.panel)) v.push(`${tag} crosses its panel: ${fmt(it.rect)} not in ${fmt(it.panel)}`);
    if (it.win && !inside(it.rect, it.win)) v.push(`${tag} crosses the frame window: ${fmt(it.rect)} not in ${fmt(it.win)}`);
    if (it.overflow) v.push(`${tag} overflows its own box`);
    const min = minFont[it.role];
    if (min && it.fontSize + 0.01 < min) v.push(`${tag} text is ${it.fontSize.toFixed(1)}px, minimum ${min}px`);
    const sb = it.safeBottom ?? safeBottom;   // a beat may set its own (its frame's lamps are known there)
    if (it.cap && sb > 0 && overlap(it.rect, { x: 0, y: height - sb, w: width, h: sb })) {
      v.push(`${tag} covers the bottom ${sb}px of the frame (the lamps): ${fmt(it.rect)}`);
    }
    // (an annotated beat gives its driven lamps only: the plate may sit over the frame's other, idle lamps)
    if (it.cap && it.lamps) for (const l of it.lamps) if (overlap(it.rect, l)) v.push(`${tag} covers lamp ${l.name}: ${fmt(it.rect)} meets ${fmt(l)}`);
    if (it.cap && it.picture && overlap(it.rect, it.picture)) v.push(`${tag} covers the game picture: ${fmt(it.rect)} meets ${fmt(it.picture)}`);
    // An outline sits on its lamp: within 2 px of the lamp's box all round (an inset or outset of 1 px is the rule).
    if (it.role === 'marker' && it.lamp) {
      const l = it.lamp, r = it.rect;
      if (Math.abs(r.x - l.x) > 2 || Math.abs(r.y - l.y) > 2 || Math.abs(r.x + r.w - l.x - l.w) > 2 || Math.abs(r.y + r.h - l.y - l.h) > 2) v.push(`${tag} is not on its lamp: ${fmt(r)} against ${fmt(l)}`);
    }
    if (it.text && /remodel/i.test(it.text)) {
      for (const m of String(it.rendered ?? it.text).matchAll(/remodel/gi)) {
        if (m[0] !== 'reModel' && !(m[0] === 'remodel' && it.role !== 'headline')) v.push(`${tag} shows the brand as "${m[0]}"; it must read reModel`);
      }
    }
  }
  return v;
}
const fmt = r => `${Math.round(r.x)},${Math.round(r.y)} ${Math.round(r.w)}x${Math.round(r.h)}`;
