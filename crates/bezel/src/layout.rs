//! Where a bezel frame and its lamps are put in a window: the fit for a picture's shape, the
//! slice layout, and art boxes carried through the slices (docs/bezels-reference.md, "Picture
//! shapes"). Pure arithmetic on the art's size and window, no GPU: the player draws from it and
//! `remodel bezel check --placement` reports it, so the two cannot disagree.

use crate::frame::{Art, Window};

/// Narrowest and widest picture shapes the player lays out (windows beyond are letterboxed).
pub const PICTURE_ASPECTS: (f32, f32) = (4.0 / 3.0, 32.0 / 9.0);

/// The picture's shape rule (the player's Aspect row): how a window's shape becomes the
/// shape the game is drawn at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AspectRule {
    /// The window's shape, within the views the game has.
    Fit,
    /// Always 4:3.
    Four3,
    /// The window's shape up to 16:9, then 16:9.
    Wide169,
}

impl AspectRule {
    /// The shape of the picture in a window of shape `window` (width over height):
    /// `lo` to `hi` is the widest the game's view goes (4:3 to 32:9).
    pub fn picture(self, window: f32, lo: f32, hi: f32) -> f32 {
        match self {
            AspectRule::Fit => window.clamp(lo, hi),
            AspectRule::Four3 => lo,
            AspectRule::Wide169 => window.clamp(lo, (16.0 / 9.0f32).min(hi)),
        }
    }
}

/// Whether a picture of shape `aspect` was held short of the shape `asked` for: by more than
/// two art pixels of the window's height, since the spans supply whole (and often even) pixels.
pub fn held_short(art: &Art, aspect: f32, asked: f32) -> bool {
    aspect < asked - 2.0 / (art.win.y1 - art.win.y0).max(1.0)
}

/// The share of the window's width the frame must leave on each side for the
/// wings to be drawn there (less is a sliver, not worth a wing).
pub const WING_ROOM: f32 = 0.05;

/// The share each side must leave for the marquee (which shrinks the picture
/// to make room above it): the old rule, so it never does on a 16:9 display.
pub const MARQUEE_ROOM: f32 = 0.2;

/// Whether the wings are drawn, when the fill is Wings (the wing loaded): the picture was
/// held to the stretch cap (`capped`), or the frame leaves at least `WING_ROOM` of the width
/// each side. Judged from the window alone, so a resize cannot flicker between two answers.
pub fn wings_drawn(art: &Art, fit: Fit, w: u32, h: u32, pa: f32, capped: bool) -> bool {
    capped || layout(art, fit, w as f32, h as f32, pa).fr[0] >= w as f32 * WING_ROOM
}

/// Pixels reserved above the frame for the marquee (`marquee`: its loaded size): only with the
/// fill Wings in effect and the picture held to the cap or `MARQUEE_ROOM` free each side, at
/// most 12% of the height and a size that keeps the sign well inside the frame's width. Where
/// the picture is asked to fill the window (`fills`: `asks_to_fill`) the sign takes nothing
/// from it: it is drawn only if the frame leaves that much room above and below anyway.
#[allow(clippy::too_many_arguments)]
pub fn marquee_top(
    art: &Art,
    fit: Fit,
    (w, h): (u32, u32),
    pa: f32,
    capped: bool,
    fills: bool,
    fill_wings: bool,
    marquee: Option<[usize; 2]>,
) -> f32 {
    let Some(m) = marquee.filter(|_| fill_wings && wings_drawn(art, fit, w, h, pa, capped)) else {
        return 0.0;
    };
    let l = layout(art, fit, w as f32, h as f32, pa);
    if !(capped || l.fr[0] >= w as f32 * MARQUEE_ROOM) {
        return 0.0;
    }
    let ar = m[0] as f32 / m[1] as f32;
    let top = (h as f32 * 0.12).min(l.fr[2] * 0.6 / ar).floor();
    // (The frame is centred: what is free is above and below it.)
    if fills && h as f32 - l.fr[3] < top {
        return 0.0;
    }
    top
}

/// Whether a picture of shape `pa` is asked to fill a `w` x `h` window: Screen shape Fill the
/// screen (`solve`), or another shape in a window of that shape.
pub fn asks_to_fill(pa: f32, solve: bool, (w, h): (u32, u32)) -> bool {
    solve || (h > 0 && (pa * h as f32 / w.max(1) as f32 - 1.0).abs() < 1e-3)
}

/// How the frame meets a picture whose shape differs from its window's
/// (the "Frame fit" row on the Advanced page; `bezel_wide` in the settings files).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Wide {
    /// The window follows the picture's shape: the art keeps its own shape at one scale,
    /// its side pieces move apart and the plain spans the sidecar marks (`extend`) supply
    /// the width. A frame with none is drawn as As made. The default.
    #[default]
    Follow,
    /// The art at its own shape, scaled to fit the window and centred; the
    /// picture is held to the art's window and Side fill takes the rest.
    /// Nothing is stretched.
    AsMade,
    /// Nine slices: corners kept, edges stretched to the picture's shape
    /// (the border art only: lamps and images keep their shape). No longer a
    /// choice: the row does not offer it and `parse` reads `stretch` as Follow.
    Stretch,
    /// A plain generated frame in the art's colour (not the art).
    Frame,
    /// No frame for that picture (the built-in side strips, if any).
    Hide,
}

impl Wide {
    /// The row's choices. Stretch frame is not one (docs/bezels-reference.md).
    pub const ALL: [Wide; 4] = [Wide::Follow, Wide::AsMade, Wide::Frame, Wide::Hide];

    /// A value of `bezel_wide` / `--bezel-wide`. The retired `stretch` is read as `follow`.
    pub fn parse(s: &str) -> Option<Wide> {
        Some(match s.trim() {
            "made" => Wide::AsMade,
            "follow" | "stretch" => Wide::Follow,
            "frame" => Wide::Frame,
            "hide" => Wide::Hide,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Wide::Follow => "follow",
            Wide::AsMade => "made",
            Wide::Stretch => "stretch",
            Wide::Frame => "frame",
            Wide::Hide => "hide",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Wide::Follow => "Follow picture",
            Wide::AsMade => "As made",
            Wide::Stretch => "Stretch frame",
            Wide::Frame => "Plain frame",
            Wide::Hide => "No frame when wide",
        }
    }
}

/// The frame's stretch limit: its middle slices stretch at most this much
/// (the picture is at most this much wider than the art's window); past it
/// the frame keeps its proportions and `Fill` takes the space beyond.
/// 4/3, so a 16:9 picture in a 4:3 window's frame is not held back.
pub const STRETCH_LIMIT: f32 = 4.0 / 3.0 + 0.01;

/// What a frame is drawn as for one picture shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    /// The art as authored, round a picture contained in its window.
    Made,
    /// Nine slices: corners at their size, edges stretched to the picture.
    Stretch,
    /// A plain generated frame.
    Procedural,
    /// The art at one scale with its window widened to the picture: side pieces apart,
    /// the sidecar's `extend` spans folded or tiled between them (`follow`).
    Follow,
}

/// Where things go in a window of `w` x `h` pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The game picture: x, y, width, height.
    pub pic: [f32; 4],
    /// The frame's outer rectangle: x, y, width, height.
    pub fr: [f32; 4],
    /// Slice edges (art mode): x and y in the window, u and v in the art.
    pub x: [f32; 4],
    pub y: [f32; 4],
    pub u: [f32; 4],
    pub v: [f32; 4],
    /// Corner radius of the picture opening, in window pixels.
    pub rad: f32,
    /// The top and bottom bands' middle column split at the `keep` spans:
    /// inner edges (x in the window, u in the art) between x[1] and x[2].
    /// Empty: the column stretches evenly.
    pub bands: [Vec<[f32; 2]>; 2],
    /// Follow picture: the art's rows as drawn (the nine-slice fields above still say the
    /// frame, the window and the corners). Empty for the other fits.
    pub follow: Vec<Row>,
}

/// A row of the art as drawn: window rows `y` from art rows `v` (0 to 1), its column edges
/// `x` (window) and `u` (art, 0 to 1), which may run backwards (a folded span).
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub y: [f32; 2],
    pub v: [f32; 2],
    pub x: Vec<f32>,
    pub u: Vec<f32>,
}

impl Row {
    /// Where art column `t` (0 to 1) is drawn in this row: a left edge of a box (`end` false)
    /// takes the piece that starts at it, a right edge the piece that ends there, and a column
    /// inside a folded or tiled span the first copy. Pieces drawn forwards are preferred.
    pub fn map(&self, t: f32, end: bool) -> f32 {
        let eps = 1e-5;
        let seg = |forward: bool| {
            (0..self.x.len().saturating_sub(1)).find(|&i| {
                let (a, b) = (self.u[i], self.u[i + 1]);
                let (lo, hi) = (a.min(b), a.max(b));
                let inside = if end { t > lo + eps && t <= hi + eps } else { t >= lo - eps && t < hi - eps };
                inside && self.x[i + 1] > self.x[i] + 1e-4 && (!forward || b > a)
            })
        };
        let Some(i) = seg(true).or_else(|| seg(false)) else {
            // Outside every piece: the nearest end.
            return if t <= self.u[0] { self.x[0] } else { *self.x.last().unwrap_or(&0.0) };
        };
        let (a, b) = (self.u[i], self.u[i + 1]);
        let k = if (b - a).abs() < 1e-9 { 0.0 } else { (t - a) / (b - a) };
        self.x[i] + k.clamp(0.0, 1.0) * (self.x[i + 1] - self.x[i])
    }
}

impl Layout {
    /// The art's rows as drawn: the nine slices' three rows, or Follow picture's.
    pub fn rows(&self) -> Vec<Row> {
        if !self.follow.is_empty() {
            return self.follow.clone();
        }
        (0..3)
            .map(|j| {
                let (x, u) = self.columns(j);
                Row { y: [self.y[j], self.y[j + 1]], v: [self.v[j], self.v[j + 1]], x, u }
            })
            .collect()
    }

    /// Row `j`'s column edges: x in the window and u in the art.
    pub fn columns(&self, j: usize) -> (Vec<f32>, Vec<f32>) {
        let inner: &[[f32; 2]] = match j {
            0 => &self.bands[0],
            2 => &self.bands[1],
            _ => &[],
        };
        let mut x = vec![self.x[0], self.x[1]];
        let mut u = vec![self.u[0], self.u[1]];
        for e in inner {
            x.push(e[0]);
            u.push(e[1]);
        }
        x.extend([self.x[2], self.x[3]]);
        u.extend([self.u[2], self.u[3]]);
        (x, u)
    }
}

/// The inner edges of a band's middle column that keep `spans` (art pixels)
/// at scale `s` and stretch the rest: the column runs from art `a` to `b`
/// and from window `x1` to `x2`. Empty when nothing to keep, or when the
/// gaps would be squeezed below a fifth of their size.
pub fn keep_edges(spans: &[[f32; 2]], a: f32, b: f32, x1: f32, x2: f32, s: f32, aw: f32) -> Vec<[f32; 2]> {
    let mut sp: Vec<[f32; 2]> = spans.iter().map(|p| [p[0].max(a), p[1].min(b)]).filter(|p| p[1] > p[0]).collect();
    sp.sort_by(|p, q| p[0].total_cmp(&q[0]));
    let mut merged: Vec<[f32; 2]> = Vec::new();
    for p in sp {
        match merged.last_mut() {
            Some(m) if p[0] <= m[1] => m[1] = m[1].max(p[1]),
            _ => merged.push(p),
        }
    }
    let kept: f32 = merged.iter().map(|p| p[1] - p[0]).sum();
    let gaps = (b - a) - kept;
    if merged.is_empty() || gaps < 1.0 {
        return Vec::new();
    }
    let g = (x2 - x1 - kept * s) / gaps;
    if g < 0.2 * s {
        return Vec::new();
    }
    let (mut x, mut at) = (x1, a);
    let mut out = Vec::new();
    for p in merged {
        x += (p[0] - at) * g;
        out.push([x, p[0] / aw]);
        x += (p[1] - p[0]) * s;
        out.push([x, p[1] / aw]);
        at = p[1];
    }
    out
}

pub fn contain(a: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 4] {
    let (w, h) = (x1 - x0, y1 - y0);
    let ph = h.min(w / a);
    let pw = ph * a;
    [x0 + (w - pw) / 2.0, y0 + (h - ph) / 2.0, pw, ph]
}

/// The layout for `fit` and a picture of aspect `pa`.
pub fn layout(art: &Art, fit: Fit, w: f32, h: f32, pa: f32) -> Layout {
    let flat = [0.0, 0.0, 1.0, 1.0];
    if fit == Fit::Procedural {
        let m = (h * 0.055).max(8.0);
        let pic = contain(pa, m, m, w - m, h - m);
        let fr = [pic[0] - m, pic[1] - m, pic[2] + 2.0 * m, pic[3] + 2.0 * m];
        return Layout {
            pic,
            fr,
            x: [0.0; 4],
            y: [0.0; 4],
            u: flat,
            v: flat,
            rad: h * 0.016,
            bands: Default::default(),
            follow: Vec::new(),
        };
    }
    let (aw, ah) = (art.size[0] as f32, art.size[1] as f32);
    let f = art.win;
    if fit == Fit::Follow {
        if let Some(l) = follow_layout(art, w, h, pa) {
            return l;
        }
    }
    let mut s0 = (w / aw).min(h / ah);
    if fit == Fit::Stretch {
        // Borders may shrink, to half at most, to keep the picture 72% of the height.
        let h_of = |s: f32| (h - (ah - f.y1 + f.y0) * s).min((w - (aw - f.x1 + f.x0) * s) / pa);
        let mut k = 1.0;
        while k > 0.5 && h_of(s0 * k) < 0.72 * h {
            k -= 0.02;
        }
        s0 *= k;
    }
    // The corner stays within half the window's shorter side, so the slices
    // keep their order.
    let fr_r = f.r.min((f.x1 - f.x0).min(f.y1 - f.y0) / 2.0);
    let r = fr_r * s0;
    let (l, rt, t, b) = (f.x0 * s0, (aw - f.x1) * s0, f.y0 * s0, (ah - f.y1) * s0);
    let u = [0.0, (f.x0 + fr_r) / aw, (f.x1 - fr_r) / aw, 1.0];
    let v = [0.0, (f.y0 + fr_r) / ah, (f.y1 - fr_r) / ah, 1.0];
    let (fr, win, pic);
    if fit == Fit::Stretch {
        let ph = (h - t - b).min((w - l - rt) / pa);
        let pw = ph * pa;
        let (ow, oh) = (pw + l + rt, ph + t + b);
        let (fx, fy) = ((w - ow) / 2.0, (h - oh) / 2.0);
        fr = [fx, fy, ow, oh];
        win = [fx + l, fy + t, fx + l + pw, fy + t + ph];
        pic = [win[0], win[1], pw, ph];
    } else {
        let (fw, fh) = (aw * s0, ah * s0);
        let (fx, fy) = ((w - fw) / 2.0, (h - fh) / 2.0);
        fr = [fx, fy, fw, fh];
        win = [fx + l, fy + t, fx + fw - rt, fy + fh - b];
        pic = contain(pa, win[0], win[1], win[2], win[3]);
    }
    let x = [fr[0], win[0] + r, win[2] - r, fr[0] + fr[2]];
    let y = [fr[1], win[1] + r, win[3] - r, fr[1] + fr[3]];
    let (a, b) = (u[1] * aw, u[2] * aw);
    let bands = art.keep.clone().map(|k| keep_edges(&k, a, b, x[1], x[2], s0, aw));
    Layout { pic, fr, x, y, u, v, rad: r, bands, follow: Vec::new() }
}

/// Follow picture's layout: the art at one scale, its window widened to shape `pa` by whole
/// art pixels the spans supply; None when the frame cannot follow (it is then drawn as made).
fn follow_layout(art: &Art, w: f32, h: f32, pa: f32) -> Option<Layout> {
    use crate::follow::{edges, max_extension, rows_for, segments};
    let segs = segments(art)?;
    let (aw, ah) = (art.size[0] as f32, art.size[1] as f32);
    let f = art.win;
    let (ww, wh) = (f.x1 - f.x0, (f.y1 - f.y0).max(1.0));
    let e = max_extension(art, (pa * wh - ww).round());
    let pieces = rows_for(art, &segs, e)?;
    let s = (w / (aw + e)).min(h / ah);
    let (fw, fh) = ((aw + e) * s, ah * s);
    let (fx, fy) = ((w - fw) / 2.0, (h - fh) / 2.0);
    let fr = [fx, fy, fw, fh];
    let win = [fx + f.x0 * s, fy + f.y0 * s, fx + (f.x1 + e) * s, fy + f.y1 * s];
    let pic = [win[0], win[1], win[2] - win[0], win[3] - win[1]];
    let fr_r = f.r.min((f.x1 - f.x0).min(f.y1 - f.y0) / 2.0);
    let r = fr_r * s;
    let u = [0.0, (f.x0 + fr_r) / aw, (f.x1 - fr_r) / aw, 1.0];
    let v = [0.0, (f.y0 + fr_r) / ah, (f.y1 - fr_r) / ah, 1.0];
    let x = [fr[0], win[0] + r, win[2] - r, fr[0] + fr[2]];
    let y = [fr[1], win[1] + r, win[3] - r, fr[1] + fr[3]];
    let follow = segs
        .iter()
        .zip(&pieces)
        .map(|(seg, p)| {
            let ed = edges(p).unwrap_or_default();
            Row {
                y: [fy + seg.y[0] * s, fy + seg.y[1] * s],
                v: [seg.y[0] / ah, seg.y[1] / ah],
                x: ed.iter().map(|e| fx + e[0] * s).collect(),
                u: ed.iter().map(|e| e[1] / aw).collect(),
            }
        })
        .collect();
    Some(Layout { pic, fr, x, y, u, v, rad: r, bands: Default::default(), follow })
}

/// `layout` in the window below its top `top` pixels (a marquee's).
pub fn layout_top(art: &Art, fit: Fit, w: f32, h: f32, pa: f32, top: f32) -> Layout {
    let mut l = layout(art, fit, w, h - top, pa);
    l.pic[1] += top;
    l.fr[1] += top;
    l.y = l.y.map(|v| v + top);
    l.follow.iter_mut().for_each(|r| r.y = r.y.map(|v| v + top));
    l
}

/// The picture rectangle in whole pixels (x, y, width, height).
pub fn picture_top(art: &Art, fit: Fit, w: u32, h: u32, pa: f32, top: f32) -> [u32; 4] {
    let l = layout_top(art, fit, w as f32, h as f32, pa, top);
    let ph = l.pic[3].round().max(1.0) as u32;
    let pw = (ph as f32 * pa).round() as u32;
    let cx = l.pic[0] + l.pic[2] / 2.0;
    let x = (cx - pw as f32 / 2.0).round().max(0.0) as u32;
    [x, l.pic[1].round() as u32, pw, ph]
}

/// Where a lamp is put when none of it is outside the picture.
pub const PARKED: [f32; 4] = [-1.0e6, -1.0e6, 1.0, 1.0];

/// `r` (x, y, w, h) cut to its largest rectangle outside `pic`: `r` itself
/// when they do not overlap, `PARKED` when `r` is inside `pic`.
pub fn outside(r: [f32; 4], pic: [f32; 4]) -> [f32; 4] {
    let (x1, y1, px1, py1) = (r[0] + r[2], r[1] + r[3], pic[0] + pic[2], pic[1] + pic[3]);
    if x1 <= pic[0] || r[0] >= px1 || y1 <= pic[1] || r[1] >= py1 {
        return r;
    }
    // The parts left, right, above and below the picture.
    let parts = [
        [r[0], r[1], pic[0] - r[0], r[3]],
        [px1, r[1], x1 - px1, r[3]],
        [r[0], r[1], r[2], pic[1] - r[1]],
        [r[0], py1, r[2], y1 - py1],
    ];
    parts
        .into_iter()
        .filter(|p| p[2] > 0.5 && p[3] > 0.5)
        .max_by(|a, b| (a[2] * a[3]).total_cmp(&(b[2] * b[3])))
        .unwrap_or(PARKED)
}

/// The fit a frame has for a picture of aspect `pa`: as authored where the picture has the
/// window's shape, else by `wide` (and the sidecar's `stretch = no`); `None` for Hide. With the
/// fit, the picture aspect the layout is made for (a stretched picture is held to
/// `STRETCH_LIMIT` times the window's).
pub fn fit_for(win: &Window, stretch_ok: bool, wide: Wide, pa: f32) -> Option<(Fit, f32)> {
    let matches = (pa / win.aspect() - 1.0).abs() < 0.04;
    let fit = if matches {
        Fit::Made
    } else {
        match wide {
            Wide::Follow | Wide::AsMade => Fit::Made,
            Wide::Stretch if stretch_ok => Fit::Stretch,
            Wide::Stretch | Wide::Frame => Fit::Procedural,
            Wide::Hide => return None,
        }
    };
    let aspect = match fit {
        Fit::Stretch => pa.min(win.aspect() * STRETCH_LIMIT),
        // As made: the picture has the art window's shape, whatever the display's.
        Fit::Made if !matches => win.aspect(),
        _ => pa,
    };
    Some((fit, aspect))
}

/// Follow picture's fit: with the frame's art and the Aspect row (`asked`, and `solve` for
/// Fit) on a `w` x `h` window, `Fit::Follow` with the picture's shape and the shape wanted
/// where the frame can widen; else what `fit_for` says (As made for a frame with no spans).
pub fn fit_follow(
    art: &Art,
    stretch_ok: bool,
    wide: Wide,
    asked: f32,
    solve: bool,
    (w, h): (u32, u32),
) -> Option<(Fit, f32, f32)> {
    if wide == Wide::Follow {
        if let Some((aspect, want)) =
            crate::follow::follow_aspect(art, asked, solve, w as f32, h as f32, PICTURE_ASPECTS)
        {
            return Some((Fit::Follow, aspect, want));
        }
    }
    let (fit, aspect) = fit_for(&art.win, stretch_ok, wide, asked)?;
    Some((fit, aspect, asked))
}

/// A lamp's or image's box as the frame's slices carried it (`mapped`: x, y,
/// width, height), redrawn at the art box's own shape (`art`: width, height):
/// scaled by the smaller of the two axis factors and centred on where the
/// mapped box's centre is. A stretched frame so never makes a round lamp or
/// an image oval; where both factors agree nothing changes.
pub fn keep_shape(art: [f32; 2], mapped: [f32; 4]) -> [f32; 4] {
    if art[0] <= 0.0 || art[1] <= 0.0 {
        return mapped;
    }
    let s = (mapped[2].abs() / art[0]).min(mapped[3].abs() / art[1]);
    let (w, h) = (art[0] * s, art[1] * s);
    [mapped[0] + (mapped[2] - w) / 2.0, mapped[1] + (mapped[3] - h) / 2.0, w, h]
}

impl Layout {
    /// Boxes (x, y, w, h) in the art's pixels carried to the window through the same slices as
    /// the art (`keep` spans, stretch). `art` is the art's size.
    pub fn place(&self, art: [usize; 2], boxes: &[[f32; 4]]) -> Vec<[f32; 4]> {
        self.place_as(art, boxes, false)
    }

    /// `place` for images (`images`): the pictures are drawn into their box with one scale on
    /// both axes, so in Follow picture a box over a span or in the widened window columns
    /// keeps its shape (centred on the widened box) where a lamp's box grows.
    pub fn place_images(&self, art: [usize; 2], boxes: &[[f32; 4]]) -> Vec<[f32; 4]> {
        self.place_as(art, boxes, true)
    }

    fn place_as(&self, art: [usize; 2], boxes: &[[f32; 4]], images: bool) -> Vec<[f32; 4]> {
        let [aw, ah] = art.map(|v| v as f32);
        // Art pixel -> window pixel along an axis, through the slices.
        let map = |v: f32, size: f32, at: &[f32], uv: &[f32]| {
            let u = (v / size).clamp(0.0, 1.0);
            let i = (0..at.len() - 1).rev().find(|&i| u >= uv[i]).unwrap_or(0);
            let span = (uv[i + 1] - uv[i]).max(1e-6);
            at[i] + (u - uv[i]) / span * (at[i + 1] - at[i])
        };
        boxes
            .iter()
            .map(|&[x, y, bw, bh]| {
                // The box's row: its middle against the window's top and bottom.
                let mid = (y + bh / 2.0) / ah;
                if let Some(row) = self.follow.iter().find(|r| mid >= r.v[0] && mid < r.v[1]).or(self.follow.last()) {
                    // Follow picture: a box in a rigid piece moves with it, one holding spans
                    // grows; no part of it is redrawn at another shape. An image's box keeps
                    // its shape instead (a lamp is a light, an image is art).
                    let (x0, x1) = (row.map(x / aw, false), row.map((x + bw) / aw, true));
                    let (y0, y1) = (map(y, ah, &self.y, &self.v), map(y + bh, ah, &self.y, &self.v));
                    let r = [x0, y0, x1 - x0, y1 - y0];
                    return if images { keep_shape([bw, bh], r) } else { r };
                }
                let (cx, cu) = self.columns(if mid < self.v[1] {
                    0
                } else if mid > self.v[2] {
                    2
                } else {
                    1
                });
                let (x0, x1) = (map(x, aw, &cx, &cu), map(x + bw, aw, &cx, &cu));
                let (y0, y1) = (map(y, ah, &self.y, &self.v), map(y + bh, ah, &self.y, &self.v));
                keep_shape([bw, bh], [x0, y0, x1 - x0, y1 - y0])
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::from_pixels;

    /// An opaque 1672x941 frame whose window is at `win` (x, y, w, h), as the showcase frames are.
    fn art(win: [f32; 4], keep: [Vec<[f32; 2]>; 2]) -> Art {
        let size = [1672usize, 941];
        let mut a = from_pixels("t", size, vec![255; size[0] * size[1] * 4], Some(win)).unwrap();
        a.keep = keep;
        a
    }

    fn near(r: [f32; 4], want: [f32; 4], tol: f32) {
        assert!(r.iter().zip(want).all(|(a, b)| (a - b).abs() <= tol), "{r:?} is not within {tol} of {want:?}");
    }

    #[test]
    fn a_picture_with_the_windows_shape_gets_the_art_as_authored() {
        let a = art([384.0, 47.0, 905.0, 679.0], Default::default());
        let (fit, aspect) = fit_for(&a.win, true, Wide::Stretch, 4.0 / 3.0).unwrap();
        assert_eq!((fit, aspect), (Fit::Made, 4.0 / 3.0));
        let l = layout(&a, fit, 1920.0, 1080.0, aspect);
        // Scaled to fit, centred: the lamp box is the art's, scaled.
        let s = (1920.0f32 / 1672.0).min(1080.0 / 941.0);
        let p = l.place(a.size, &[[100.0, 200.0, 40.0, 30.0]])[0];
        near(p, [l.fr[0] + 100.0 * s, l.fr[1] + 200.0 * s, 40.0 * s, 30.0 * s], 0.01);
    }

    #[test]
    fn stretch_and_hide_follow_the_wide_row() {
        let a = art([384.0, 47.0, 905.0, 679.0], Default::default());
        let pa = 16.0 / 9.0;
        assert_eq!(fit_for(&a.win, true, Wide::Stretch, pa).unwrap().0, Fit::Stretch);
        assert_eq!(fit_for(&a.win, true, Wide::Frame, pa).unwrap().0, Fit::Procedural);
        assert_eq!(fit_for(&a.win, false, Wide::Stretch, pa).unwrap().0, Fit::Procedural);
        assert!(fit_for(&a.win, true, Wide::Hide, pa).is_none());
        // Past the stretch limit the picture is held to it.
        let (_, held) = fit_for(&a.win, true, Wide::Stretch, 32.0 / 9.0).unwrap();
        assert!((held - a.win.aspect() * STRETCH_LIMIT).abs() < 1e-4);
    }

    // The showcase frames at 1920x1080 with a 16:9 picture, measured on the player's own pictures
    // (the release video's annotation boxes): Top Skater's floodlight masts and the driving
    // frame's traffic lights land where the art's boxes are carried through the stretched slices.
    #[test]
    fn stretched_lamp_boxes_land_on_the_drawn_lamps() {
        let ts = art([384.0, 47.0, 905.0, 679.0], [vec![], vec![[270.0, 400.0], [540.0, 1110.0], [1220.0, 1500.0]]]);
        let (fit, aspect) = fit_for(&ts.win, true, Wide::Stretch, 16.0 / 9.0).unwrap();
        assert_eq!(fit, Fit::Stretch);
        let l = layout(&ts, fit, 1920.0, 1080.0, aspect);
        let boxes = l.place(
            ts.size,
            &[
                [63.0, 45.0, 48.0, 104.0],
                [170.0, 47.0, 48.0, 104.0],
                [1564.0, 44.0, 48.0, 104.0],
                [1456.0, 45.0, 48.0, 104.0],
            ],
        );
        // The lamps keep their shape (48 x 104 in the art) and sit where the stretched slices put their centres:
        // the release video's measured mast, fl1 at x 43, 33 wide, centred on y 149; fr3 at x 1772.
        near(boxes[0], [43.4, 113.0, 33.0, 71.6], 1.0);
        assert!((boxes[0][2] / boxes[0][3] - 48.0 / 104.0).abs() < 0.01);
        near(boxes[3], [1772.0, 113.0, 33.0, 71.6], 3.0);
        // fl3 ends at x 149, fr1 at 1879.
        near([boxes[1][0] + boxes[1][2], 0.0, 0.0, 0.0], [149.0, 0.0, 0.0, 0.0], 3.0);
        near([boxes[2][0] + boxes[2][2], 0.0, 0.0, 0.0], [1879.0, 0.0, 0.0, 0.0], 3.0);

        let dr = art([384.0, 47.0, 905.0, 678.0], Default::default());
        let (fit, aspect) = fit_for(&dr.win, true, Wide::Stretch, 16.0 / 9.0).unwrap();
        let l = layout(&dr, fit, 1920.0, 1080.0, aspect);
        near(l.place(dr.size, &[[1380.0, 218.0, 120.0, 52.0]])[0], [1718.9, 299.9, 82.6, 35.8], 1.0);
    }

    #[test]
    fn boxes_over_the_picture_are_cut_to_what_is_outside_it() {
        let pic = [100.0, 100.0, 200.0, 100.0];
        assert_eq!(outside([0.0, 0.0, 50.0, 50.0], pic), [0.0, 0.0, 50.0, 50.0]);
        assert_eq!(outside([120.0, 120.0, 10.0, 10.0], pic), PARKED);
        assert_eq!(outside([80.0, 120.0, 40.0, 40.0], pic), [80.0, 120.0, 20.0, 40.0]);
    }
}
