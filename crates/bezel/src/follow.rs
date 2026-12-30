//! A frame whose window follows the picture's shape ("Follow picture", `bezel_wide = follow`;
//! docs/bezels-reference.md, "Picture shapes"): the art keeps its own shape at one uniform
//! scale, the side pieces move apart rigidly, and the extra width comes only from the plain spans
//! the sidecar's `extend` lines mark in each band, folded (mirrored back and forth) or tiled
//! (whole periods). Pure arithmetic on the art's size, window and spans, no GPU.

use crate::frame::Art;
use crate::sidecar::{ExtendBand, ExtendLine};

/// Most rows of art the player draws (the bands, the window's rows between them).
pub const MAX_ROWS: usize = 12;
/// Most column edges a row has (the shader's table).
pub const MAX_ROW_EDGES: usize = 64;
/// A band's fold spans add at most this many times their own width (beyond whole tiles),
/// unless the sidecar's `extend_max` says how wide the picture may be.
pub const FOLD_LIMIT: f32 = 3.0;

/// One span of a band, in whole art pixels across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub a: f32,
    pub b: f32,
    pub tile: bool,
}

/// A run of art rows and the spans that widen it (None: the window's rows, where the
/// see-through opening takes the width).
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    pub y: [f32; 2],
    pub spans: Option<Vec<Span>>,
}

/// A stretch of a row: the art columns `u` drawn forwards (`u[0] < u[1]`) or backwards over
/// `len` pixels of art (not window: the scale is applied by the caller).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub u: [f32; 2],
    pub len: f32,
}

fn window_rr(art: &Art) -> f32 {
    let f = art.win;
    f.r.min((f.x1 - f.x0).min(f.y1 - f.y0) / 2.0)
}

fn spans_of(lines: &[&ExtendLine], aw: f32) -> Vec<Span> {
    let mut v: Vec<Span> = lines
        .iter()
        .flat_map(|l| l.spans.iter().map(|s| Span { a: s[0].round().max(0.0), b: s[1].round().min(aw), tile: l.tile }))
        .filter(|s| s.b > s.a)
        .collect();
    v.sort_by(|p, q| p.a.total_cmp(&q.a));
    // A span that starts inside the one before is dropped (`remodel bezel check` says so).
    let mut out: Vec<Span> = Vec::new();
    for s in v {
        if out.last().is_none_or(|l| s.a >= l.b) {
            out.push(s);
        }
    }
    out
}

/// The art's rows cut into bands and their spans, or None when the art has no `extend` lines,
/// or the rows above or below its window have none (it then stays as made).
pub fn segments(art: &Art) -> Option<Vec<Seg>> {
    segments_why(art).ok()
}

/// `segments`, or the reason the art does not follow (what `remodel bezel check` says).
pub fn segments_why(art: &Art) -> Result<Vec<Seg>, String> {
    if art.extend.is_empty() {
        return Err("it has no `extend` line".to_string());
    }
    let (aw, ah) = (art.size[0] as f32, art.size[1] as f32);
    let f = art.win;
    let rr = window_rr(art);
    let of =
        |p: &dyn Fn(&ExtendBand) -> bool| -> Vec<&ExtendLine> { art.extend.iter().filter(|l| p(&l.band)).collect() };
    let top = spans_of(&of(&|b| *b == ExtendBand::Top), aw);
    let bottom = spans_of(&of(&|b| *b == ExtendBand::Bottom), aw);
    if f.y0 > 0.5 && top.is_empty() {
        return Err("no `top` span: the rows above the window would stretch".to_string());
    }
    if ah - f.y1 > 0.5 && bottom.is_empty() {
        return Err("no `bottom` span: the rows below the window would stretch".to_string());
    }
    // The bands of their own, one for each row range the lines name.
    let mut own: Vec<([f32; 2], Vec<Span>)> = Vec::new();
    for l in &art.extend {
        if let ExtendBand::Rows(a, b) = l.band {
            let y = [a.round().max(0.0), b.round().min(ah)];
            if y[1] > y[0] && !own.iter().any(|(r, _)| *r == y) {
                let lines = of(&|bd| *bd == ExtendBand::Rows(a, b));
                own.push((y, spans_of(&lines, aw)));
            }
        }
    }
    let (ty, by) = (f.y0 + rr, f.y1 - rr);
    let mut cuts = vec![0.0, ty, by, ah];
    cuts.extend(own.iter().flat_map(|(y, _)| *y));
    cuts.retain(|c| *c >= 0.0 && *c <= ah);
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    let mut segs = Vec::new();
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b - a < 0.5 {
            continue;
        }
        let mid = (a + b) / 2.0;
        let spans = if let Some((_, s)) = own.iter().find(|(y, _)| y[0] <= mid && mid < y[1]) {
            Some(s.clone())
        } else if mid < ty {
            Some(top.clone())
        } else if mid > by {
            Some(bottom.clone())
        } else {
            None
        };
        segs.push(Seg { y: [a, b], spans: spans.filter(|s| !s.is_empty()) });
    }
    // A band of its own with no span would stretch the art: it is not a frame that follows.
    let bare = |s: &Seg| s.spans.is_none() && (s.y[1] <= ty + 0.5 || s.y[0] >= by - 0.5);
    if segs.is_empty() {
        return Err("the art has no rows".to_string());
    }
    if let Some(s) = segs.iter().find(|s| bare(s)) {
        let corner = if s.y[0] <= 0.5 && f.y0 <= 0.5 && rr > 0.5 {
            ": the window touches the top edge and has rounded corners, so the rows above its corners' end need a `top` span"
        } else if s.y[1] >= ah - 0.5 && ah - f.y1 <= 0.5 && rr > 0.5 {
            ": the window touches the bottom edge and has rounded corners, so the rows below its corners' start need a `bottom` span"
        } else {
            ""
        };
        return Err(format!("rows {}-{} have no span and would stretch{corner}", s.y[0], s.y[1]));
    }
    if segs.len() > MAX_ROWS {
        return Err(format!("it needs {} rows of art, more than the {MAX_ROWS} the player draws", segs.len()));
    }
    Ok(segs)
}

/// Whether the art has the spans to follow a wider picture.
pub fn can_follow(art: &Art) -> bool {
    segments(art).is_some()
}

/// Pieces that draw columns `a..b` (`w` wide) over `w + e` pixels with no jump: forwards, back
/// over themselves, forwards again, so the joins are mirrored. `e` is whole pixels.
fn zigzag(a: f32, b: f32, mut e: f32, out: &mut Vec<Piece>) {
    let w = b - a;
    while e > 2.0 * w {
        out.push(Piece { u: [a, b], len: w });
        out.push(Piece { u: [b, a], len: w });
        e -= 2.0 * w;
    }
    let h = (e / 2.0).floor();
    if h < 1.0 {
        out.push(Piece { u: [a, b], len: w + e });
        return;
    }
    let mid = ((a + b) / 2.0).floor();
    let p = (mid + (h / 2.0).ceil()).min(b);
    let q = p - h;
    out.push(Piece { u: [a, p], len: p - a });
    out.push(Piece { u: [p, q], len: h });
    // An odd pixel (`band_pieces` only gives one to a span of 200+ columns) goes on the last
    // piece, which is about half the span or more: one pixel in a hundred or fewer.
    out.push(Piece { u: [q, b], len: b - q + (e - 2.0 * h) });
}

/// The part of a tile each span of a band of tiles only draws beside its whole ones, left of
/// them and right of them, when `rem` pixels (under a period) are left over. Each span takes a
/// share by its width, as the running total rounded, so what stands between two spans moves
/// at most a pixel for each pixel of widening. The first span is cut at its left and the last
/// at its right: with two spans only whole tiles meet between them. Spans between those are
/// cut at both ends, half each (whole tiles there would make the posts jump by a tile).
fn tile_parts(spans: &[Span], rem: f32) -> Vec<(f32, f32)> {
    let per: f32 = spans.iter().map(|s| s.b - s.a).sum();
    let (mut width, mut given) = (0.0, 0.0);
    let last = spans.len().saturating_sub(1);
    spans
        .iter()
        .enumerate()
        .map(|(i, s)| {
            width += s.b - s.a;
            let to = (rem * width / per).round();
            let part = to - given;
            given = to;
            match (i == 0, i == last) {
                (true, false) => (part, 0.0),
                (false, true) => (0.0, part),
                _ => ((part / 2.0).floor(), part - (part / 2.0).floor()),
            }
        })
        .collect()
}

/// Each fold span's share of `rem` pixels, whole and never negative, totalling `rem`: in pairs
/// of pixels by largest remainder, so no span is stretched by an odd pixel. An odd pixel goes
/// to the widest fold span if it has 200 or more columns (`zigzag` lands it on a piece about
/// half the span: one pixel in a hundred); with none that wide the band cannot take an odd `rem` (None, the caller tries one pixel less).
fn fold_shares(spans: &[Span], rem: f32) -> Option<Vec<f32>> {
    let folds: Vec<f32> = spans.iter().filter(|s| !s.tile).map(|s| s.b - s.a).collect();
    if folds.is_empty() {
        return Some(Vec::new());
    }
    let total: f32 = folds.iter().sum();
    let pairs = (rem / 2.0).floor();
    let odd = rem - pairs * 2.0;
    let widest = folds.iter().cloned().fold(0.0f32, f32::max);
    if odd > 0.0 && widest < 200.0 {
        return None;
    }
    let ideal: Vec<f32> = folds.iter().map(|w| pairs * w / total).collect();
    let mut units: Vec<f32> = ideal.iter().map(|x| x.floor()).collect();
    let mut left = pairs - units.iter().sum::<f32>();
    let mut order: Vec<usize> = (0..folds.len()).collect();
    order.sort_by(|&i, &j| (ideal[j] - units[j]).total_cmp(&(ideal[i] - units[i])));
    for &i in order.iter().cycle().take(folds.len() * 2) {
        if left < 1.0 {
            break;
        }
        units[i] += 1.0;
        left -= 1.0;
    }
    let mut out: Vec<f32> = units.iter().map(|u| u * 2.0).collect();
    if odd > 0.0 {
        let k = folds.iter().position(|w| *w == widest).unwrap_or(0);
        out[k] += odd;
    }
    Some(out)
}

/// The pieces of one band widened by `e` pixels, left to right over the whole art width `aw`.
/// Tiles repeat as many whole periods as fit, or fewer where the folds cannot split what is
/// left (an odd pixel) and can with a period more. None when the band cannot take that much: its fold spans past `FOLD_LIMIT` times their
/// width beyond whole tiles (`limit`), or too many pieces for the shader's table.
pub fn band_pieces(spans: &[Span], aw: f32, e: f32, limit: bool) -> Option<Vec<Piece>> {
    let per: f32 = spans.iter().filter(|s| s.tile).map(|s| s.b - s.a).sum();
    let fold: f32 = spans.iter().filter(|s| !s.tile).map(|s| s.b - s.a).sum();
    let most = if per > 0.0 { (e / per).floor() as usize } else { 0 };
    // Fewer periods leave the folds more, so the search ends at the fold limit.
    let (n, rem, shares) = (0..=most)
        .rev()
        .map(|n| (n, e - n as f32 * per))
        .take_while(|&(_, rem)| !(limit && fold > 0.0 && rem > FOLD_LIMIT * fold + 0.01))
        .find_map(|(n, rem)| Some((n, rem, fold_shares(spans, rem)?)))?;
    let mut pieces: Vec<Piece> = Vec::new();
    let mut x = 0.0f32;
    // (With a fold span the folds take what whole tiles leave.)
    let parts = if fold > 0.0 || per <= 0.0 { vec![(0.0, 0.0); spans.len()] } else { tile_parts(spans, rem) };
    let mut fi = 0;
    for (i, s) in spans.iter().enumerate() {
        let w = s.b - s.a;
        if s.a > x {
            pieces.push(Piece { u: [x, s.a], len: s.a - x });
        }
        if s.tile {
            let (left, right) = parts[i];
            if left > 0.0 {
                pieces.push(Piece { u: [s.b - left, s.b], len: left });
            }
            for _ in 0..=n {
                pieces.push(Piece { u: [s.a, s.b], len: w });
                if pieces.len() > MAX_ROW_EDGES * 2 {
                    return None;
                }
            }
            if right > 0.0 {
                pieces.push(Piece { u: [s.a, s.a + right], len: right });
            }
        } else {
            zigzag(s.a, s.b, shares[fi], &mut pieces);
            fi += 1;
        }
        x = s.b;
    }
    if aw > x {
        pieces.push(Piece { u: [x, aw], len: aw - x });
    }
    pieces.retain(|p| p.len > 0.0);
    Some(pieces)
}

/// The window row's pieces: the window's columns stretch by `e` (they are see-through).
fn stretch_pieces(art: &Art, e: f32) -> Vec<Piece> {
    let aw = art.size[0] as f32;
    let f = art.win;
    let rr = window_rr(art).min((f.x1 - f.x0) / 2.0 - 1.0).max(0.0);
    let (a, b) = ((f.x0 + rr).round(), (f.x1 - rr).round());
    vec![Piece { u: [0.0, a], len: a }, Piece { u: [a, b], len: b - a + e }, Piece { u: [b, aw], len: aw - b }]
}

/// The edges of a row's pieces: window offset (art pixels from the row's left) and art column;
/// a jump has two edges at one offset. None past `MAX_ROW_EDGES`.
pub fn edges(pieces: &[Piece]) -> Option<Vec<[f32; 2]>> {
    let mut out: Vec<[f32; 2]> = Vec::new();
    let mut at = 0.0f32;
    for p in pieces {
        match out.last() {
            Some(l) if (l[1] - p.u[0]).abs() < 1e-3 => {}
            _ => out.push([at, p.u[0]]),
        }
        at += p.len;
        out.push([at, p.u[1]]);
    }
    (out.len() <= MAX_ROW_EDGES).then_some(out)
}

/// The width a row's pieces draw, in art pixels.
pub fn total_len(pieces: &[Piece]) -> f32 {
    pieces.iter().map(|p| p.len).sum()
}

/// The pieces of every row of art when the window is widened by `e` pixels, with the rows
/// (`Seg`). None if any band cannot take `e`.
pub fn rows_for(art: &Art, segs: &[Seg], e: f32) -> Option<Vec<Vec<Piece>>> {
    let aw = art.size[0] as f32;
    let limit = art.extend_max.is_none();
    segs.iter()
        .map(|s| {
            let pieces = match &s.spans {
                Some(sp) => band_pieces(sp, aw, e, limit)?,
                None => stretch_pieces(art, e),
            };
            edges(&pieces)?;
            debug_assert!(
                (total_len(&pieces) - (aw + e)).abs() < 1e-3,
                "a row totals {} not {}: it would not meet the others",
                total_len(&pieces),
                aw + e
            );
            ((total_len(&pieces) - (aw + e)).abs() < 1e-3).then_some(pieces)
        })
        .collect()
}

/// The widest extension, whole art pixels, up to `want` that every band can take and the
/// frame's `extend_max` allows (0 when the art does not follow).
pub fn max_extension(art: &Art, want: f32) -> f32 {
    let Some(segs) = segments(art) else { return 0.0 };
    let f = art.win;
    let (ww, wh) = (f.x1 - f.x0, f.y1 - f.y0);
    let mut e = want.max(0.0).floor();
    if let Some(m) = art.extend_max {
        e = e.min((m * wh - ww).floor().max(0.0));
    }
    // The fold limit of each band, from its widths; then confirm by building the pieces.
    for _ in 0..16 {
        let mut next = e;
        for s in &segs {
            let Some(sp) = &s.spans else { continue };
            let per: f32 = sp.iter().filter(|p| p.tile).map(|p| p.b - p.a).sum();
            let fold: f32 = sp.iter().filter(|p| !p.tile).map(|p| p.b - p.a).sum();
            if art.extend_max.is_none() && fold > 0.0 {
                if per > 0.0 {
                    let n = (next / per).floor();
                    if next - n * per > FOLD_LIMIT * fold {
                        next = n * per + (FOLD_LIMIT * fold).floor();
                    }
                } else {
                    next = next.min((FOLD_LIMIT * fold).floor());
                }
            }
        }
        if next == e {
            break;
        }
        e = next;
    }
    // The widest width the bands take: down one pixel at a time (an odd width may be refused
    // where the next one down is not).
    while e > 0.0 && rows_for(art, &segs, e).is_none() {
        e -= 1.0;
    }
    e
}

/// What Follow picture does for a picture asked for at shape `asked` (width over height; with
/// `solve`, the shape at which the widened frame exactly fills a `w` x `h` display's height
/// and width, the Aspect row's Fit): the shape it achieves and the shape wanted, or None where
/// the frame stays as made (no spans, or the picture is the window's shape already).
pub fn follow_aspect(art: &Art, asked: f32, solve: bool, w: f32, h: f32, range: (f32, f32)) -> Option<(f32, f32)> {
    if !can_follow(art) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let f = art.win;
    let (ww, wh) = (f.x1 - f.x0, (f.y1 - f.y0).max(1.0));
    let (aw, ah) = (art.size[0] as f32, art.size[1] as f32);
    let want = if solve { (w * ah / h - aw + ww) / wh } else { asked };
    let want = want.clamp(range.0, range.1);
    if want <= ww / wh * 1.04 {
        return None;
    }
    let e = max_extension(art, (want * wh - ww).round());
    (e >= 1.0).then(|| ((ww + e) / wh, want))
}

/// A problem `lint` found: `error` stops the frame being right, else a warning.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub error: bool,
    pub text: String,
}

/// The runs of whole widths (first and last art pixels added) below the widest up to `upto`
/// that no pieces reach, longer than the two art pixels nothing notices.
pub fn reach_gaps(art: &Art, upto: f32) -> Vec<[f32; 2]> {
    let Some(segs) = segments(art) else { return Vec::new() };
    let top = max_extension(art, upto) as usize;
    let mut out = Vec::new();
    let mut from = None;
    for e in 0..=top {
        match (rows_for(art, &segs, e as f32).is_some(), from) {
            (false, None) => from = Some(e),
            (true, Some(a)) => {
                if e - a > 2 {
                    out.push([a as f32, (e - 1) as f32]);
                }
                from = None;
            }
            _ => {}
        }
    }
    out
}

/// What `remodel bezel check` says of a frame's `extend` lines: the spans' places, and the lamp
/// and image boxes (`boxes`: name and x, y, width, height in the art's pixels, none on a wing)
/// that a span would tear. Empty for a frame with no `extend` line.
pub fn lint(art: &Art, boxes: &[(String, [f32; 4])]) -> Vec<Issue> {
    let mut out = Vec::new();
    if art.extend.is_empty() {
        return out;
    }
    let err = |out: &mut Vec<Issue>, text: String| out.push(Issue { error: true, text });
    let (aw, ah) = (art.size[0] as f32, art.size[1] as f32);
    let f = art.win;
    let band_name = |b: &ExtendBand| match b {
        ExtendBand::Top => "top".to_string(),
        ExtendBand::Bottom => "bottom".to_string(),
        ExtendBand::Rows(a, b) => format!("{a}-{b}"),
    };
    // Each band's spans (all its lines), their places and overlaps.
    let mut bands: Vec<(ExtendBand, Vec<Span>)> = Vec::new();
    for l in &art.extend {
        let at = match bands.iter().position(|(b, _)| *b == l.band) {
            Some(i) => i,
            None => {
                bands.push((l.band, Vec::new()));
                bands.len() - 1
            }
        };
        for s in &l.spans {
            bands[at].1.push(Span { a: s[0], b: s[1], tile: l.tile });
            let rr = window_rr(art);
            if s[0] < f.x0 + rr - 0.5 || s[1] > f.x1 - rr + 0.5 {
                err(
                    &mut out,
                    format!(
                        "extend: {} span {}-{} is not within the window's columns ({}-{}, inside its rounded corners)",
                        band_name(&l.band),
                        s[0],
                        s[1],
                        f.x0 + rr,
                        f.x1 - rr
                    ),
                );
            }
        }
    }
    for (b, spans) in &mut bands {
        spans.sort_by(|p, q| p.a.total_cmp(&q.a));
        for w in spans.windows(2) {
            if w[1].a < w[0].b {
                err(
                    &mut out,
                    format!("extend: {} spans {}-{} and {}-{} overlap", band_name(b), w[0].a, w[0].b, w[1].a, w[1].b),
                );
            }
        }
    }
    let own: Vec<[f32; 2]> =
        bands.iter().filter_map(|(b, _)| if let ExtendBand::Rows(a, b) = b { Some([*a, *b]) } else { None }).collect();
    for (i, p) in own.iter().enumerate() {
        if p[1] > ah + 0.5 {
            err(&mut out, format!("extend: rows {}-{} are past the image's height ({ah})", p[0], p[1]));
        }
        if own[i + 1..].iter().any(|q| q[0] < p[1] && p[0] < q[1]) {
            err(&mut out, format!("extend: the row bands {}-{} overlap another", p[0], p[1]));
        }
    }
    let has = |b: ExtendBand| bands.iter().any(|(x, _)| *x == b);
    if f.y0 > 0.5 && !has(ExtendBand::Top) {
        err(&mut out, "extend: there is no `top` line: the rows above the window would not follow".to_string());
    }
    if ah - f.y1 > 0.5 && !has(ExtendBand::Bottom) {
        err(&mut out, "extend: there is no `bottom` line: the rows below the window would not follow".to_string());
    }
    if let Some(m) = art.extend_max {
        if m < (f.x1 - f.x0) / (f.y1 - f.y0).max(1.0) {
            out.push(Issue {
                error: false,
                text: format!("extend_max: {m:.2} is narrower than the window, so the frame never widens"),
            });
        }
    }
    // Boxes with an edge inside a span, or in rows whose bands move them differently.
    let (ty, by) = (f.y0 + window_rr(art), f.y1 - window_rr(art));
    for (name, r) in boxes {
        for (b, spans) in &bands {
            let rows = match b {
                ExtendBand::Top => [0.0, ty],
                ExtendBand::Bottom => [by, ah],
                ExtendBand::Rows(a, b) => [*a, *b],
            };
            if r[1] + r[3] <= rows[0] || r[1] >= rows[1] {
                continue;
            }
            for s in spans {
                for (what, x) in [("left", r[0]), ("right", r[0] + r[2])] {
                    if x > s.a + 0.5 && x < s.b - 0.5 {
                        err(
                            &mut out,
                            format!(
                                "extend: {name}'s {what} edge ({x:.0}) is inside the {} span {}-{}; put the span wholly inside or outside the box",
                                band_name(b),
                                s.a,
                                s.b
                            ),
                        );
                    }
                }
            }
        }
    }
    let why = segments_why(art);
    if let Ok(segs) = why {
        let wh = (f.y1 - f.y0).max(1.0);
        let ww = f.x1 - f.x0;
        for [a, b] in reach_gaps(art, (crate::layout::PICTURE_ASPECTS.1 * wh - ww).floor()) {
            out.push(Issue {
                error: false,
                text: format!(
                    "extend: the window cannot widen to {:.2}:1-{:.2}:1 ({a}-{b} art pixels), though it goes wider",
                    (ww + a) / wh,
                    (ww + b) / wh
                ),
            });
        }
        let e = max_extension(art, wh);
        if let Some(rows) = rows_for(art, &segs, e).filter(|_| e >= 1.0) {
            let rows: Vec<(f32, f32, crate::layout::Row)> = segs
                .iter()
                .zip(&rows)
                .map(|(s, p)| {
                    let ed = edges(p).unwrap_or_default();
                    let row = crate::layout::Row {
                        y: s.y,
                        v: [s.y[0] / ah, s.y[1] / ah],
                        x: ed.iter().map(|e| e[0]).collect(),
                        u: ed.iter().map(|e| e[1] / aw).collect(),
                    };
                    (s.y[0], s.y[1], row)
                })
                .collect();
            for (name, r) in boxes {
                let mut seen: Vec<[f32; 2]> = Vec::new();
                for (y0, y1, row) in &rows {
                    if r[1] + r[3] > *y0 + 0.5 && r[1] < *y1 - 0.5 {
                        seen.push([row.map(r[0] / aw, false), row.map((r[0] + r[2]) / aw, true)]);
                    }
                }
                if seen.iter().any(|s| (s[0] - seen[0][0]).abs() > 1.0 || (s[1] - seen[0][1]).abs() > 1.0) {
                    err(
                        &mut out,
                        format!("extend: {name} crosses rows whose spans move it differently (it would be torn)"),
                    );
                }
            }
        }
    } else if let Err(why) = why {
        out.push(Issue { error: false, text: format!("extend: the frame does not follow: {why}") });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::from_pixels;
    use crate::layout::{fit_follow, layout, Fit, Wide, PICTURE_ASPECTS};
    use crate::sidecar::Sidecar;

    /// An opaque 1672x941 frame with a window at 384,47 (905x679, square corners), and the
    /// `extend` lines of `side`.
    fn art(side: &str) -> Art {
        art_h(side, 679.0)
    }

    fn art_h(side: &str, wh: f32) -> Art {
        let size = [1672usize, 941];
        let (sc, bad) = Sidecar::parse(side);
        assert!(bad.is_empty(), "{bad:?}");
        let mut a = from_pixels("t", size, vec![255; size[0] * size[1] * 4], Some([384.0, 47.0, 905.0, wh])).unwrap();
        a.extend = sc.extend;
        a.extend_max = sc.extend_max;
        a
    }

    /// Top Skater's proposed spans.
    const TS: &str =
        "extend = top 492-552, 1110-1158\nextend = top 556-680, 932-1056 tile\nextend = bottom 405-525, 1115-1225\n";
    /// The driving frame's: its own band for the checker strip.
    const DR: &str = "extend = top 520-650, 1022-1152\nextend = top 753-920 tile\nextend = 725-736 520-650, 1022-1152\nextend = 736-772 390-541, 1131-1282 tile\nextend = bottom 622-738, 934-974\n";

    fn total(p: &[Piece]) -> f32 {
        p.iter().map(|p| p.len).sum()
    }

    /// Every built-in frame has `extend` spans, reaches 16:9 and, at Fill on a 3440x1440
    /// display, fills it (kind-driving's deck stops at about 2.03:1, kind-gun's at 16:9).
    #[test]
    fn every_built_in_frame_with_spans_reaches_the_common_shapes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/bezels/frames");
        for name in [
            "candy",
            "kind-driving",
            "kind-gun",
            "rchase2",
            "remodel",
            "summit",
            "sunburst",
            "thunder",
            "topskatr",
            "vf2",
            "zap",
        ] {
            let (a, _, _) = crate::frame::load_art_notes(&dir.join(format!("{name}.webp"))).unwrap();
            assert!(can_follow(&a), "{name} has spans for Follow picture");
            let (ww, wh) = (a.win.x1 - a.win.x0, a.win.y1 - a.win.y0);
            let slack = 2.0 / wh;
            for (size, solve) in [((1920, 1080), false), ((3440, 1440), false)] {
                let (fit, aspect, _) = fit_follow(&a, Wide::Follow, 16.0 / 9.0, solve, size).unwrap();
                assert!(fit == Fit::Follow && aspect >= 16.0 / 9.0 - slack, "{name} 16:9 at {size:?}: {aspect}");
            }
            let (_, aspect, want) = fit_follow(&a, Wide::Follow, 3440.0 / 1440.0, true, (3440, 1440)).unwrap();
            let least = match name {
                "kind-driving" => want.min(2.02),
                "kind-gun" => want.min(16.0 / 9.0),
                _ => want,
            };
            assert!(aspect >= least - slack, "{name} Fill at 3440x1440: {aspect}, wanted {want}");
            // No run of unreachable widths longer than the tolerance, up to the widest.
            let gaps = reach_gaps(&a, (32.0 / 9.0 * wh - ww).floor());
            assert!(gaps.is_empty(), "{name}: {gaps:?}");
        }
    }

    /// A tile period that is odd must not stop a band from taking an even-only width: the
    /// folds take the whole remainder with one period fewer.
    #[test]
    fn an_odd_tile_period_does_not_stop_the_window_widening() {
        let a = art_h(DR, 678.0);
        assert_eq!(max_extension(&a, 300.0), 300.0, "16:9");
        for e in 0..=468 {
            assert!(max_extension(&a, e as f32) >= e as f32 - 1.0, "{e}");
        }
    }

    #[test]
    fn lint_warns_of_widths_the_frame_cannot_reach() {
        // A 20 px fold takes at most 60 past whole tiles of 300: 61 to 299 are out of reach.
        let a = art("extend = top 492-512\nextend = top 600-900 tile\nextend = bottom 405-905\n");
        let gaps = lint(&a, &[]);
        assert!(gaps.iter().any(|i| !i.error && i.text.contains("cannot widen to")), "{gaps:?}");
        assert!(lint(&art(TS), &[]).iter().all(|i| !i.text.contains("cannot widen to")));
    }

    #[test]
    fn sidecar_extend_lines_are_read() {
        let (s, bad) = Sidecar::parse(&format!("{TS}extend_max = 21:9\n"));
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(s.extend.len(), 3);
        assert_eq!(s.extend[1].spans, vec![[556.0, 680.0], [932.0, 1056.0]]);
        assert!(s.extend[1].tile && !s.extend[0].tile);
        assert!((s.extend_max.unwrap() - 21.0 / 9.0).abs() < 1e-5);
        let (s, _) = Sidecar::parse("extend = 725-772 725-876 tile\n");
        assert_eq!(s.extend[0].band, ExtendBand::Rows(725.0, 772.0));
        for bad in ["extend = middle 1-2", "extend = top", "extend = top 5-3", "extend = top a-b", "extend_max = wide"]
        {
            assert!(!Sidecar::parse(bad).1.is_empty(), "{bad}");
        }
    }

    #[test]
    fn a_band_adds_exactly_the_width_asked_and_folds_have_no_jumps() {
        let a = art(TS);
        let segs = segments(&a).unwrap();
        for e in [0.0, 2.0, 38.0, 150.0, 302.0, 500.0, 718.0] {
            for s in &segs {
                let Some(sp) = &s.spans else { continue };
                let Some(p) = band_pieces(sp, 1672.0, e, false) else { panic!("{e}") };
                assert!((total(&p) - (1672.0 + e)).abs() < 1e-3, "{e}: {}", total(&p));
                let ed = edges(&p).unwrap();
                assert!(ed.windows(2).all(|w| w[1][0] >= w[0][0]));
                assert!((ed.last().unwrap()[0] - (1672.0 + e)).abs() < 1e-3);
            }
        }
        // A fold-only band: every join is continuous (the edges never jump), mirrored at each fold.
        let p = band_pieces(&[Span { a: 100.0, b: 200.0, tile: false }], 400.0, 250.0, false).unwrap();
        let ed = edges(&p).unwrap();
        assert!(ed.windows(2).all(|w| w[1][0] > w[0][0]), "no jump: {ed:?}");
        assert!(ed.iter().any(|e| e[1] == 200.0) && p.iter().any(|p| p.u[0] > p.u[1]), "{p:?}");
        assert!((total(&p) - 650.0).abs() < 1e-3);
    }

    fn tiles(spans: &[[f32; 2]]) -> Vec<Span> {
        spans.iter().map(|s| Span { a: s[0], b: s[1], tile: true }).collect()
    }

    /// A checker strip between two posts (two tile spans): at every width a cut tile is only at
    /// the band's two ends, and every join between them goes from a tile's end to its start.
    #[test]
    fn a_band_of_two_tile_spans_is_cut_only_at_its_ends() {
        for spans in [[[390.0, 541.0], [1131.0, 1282.0]], [[400.0, 440.0], [1000.0, 1130.0]]] {
            let sp = tiles(&spans);
            for e in 0..700 {
                let p = band_pieces(&sp, 1672.0, e as f32, true).unwrap();
                let joins: Vec<[f32; 2]> =
                    p.windows(2).map(|w| [w[0].u[1], w[1].u[0]]).filter(|j| (j[0] - j[1]).abs() > 1e-3).collect();
                for (i, j) in joins.iter().enumerate() {
                    let whole = sp.iter().any(|s| *j == [s.b, s.a]);
                    let left_end = i == 0 && j[0] == sp[0].a;
                    let right_end = i + 1 == joins.len() && j[1] == sp[1].b;
                    assert!(whole || left_end || right_end, "{e}: a cut tile inside the band at {j:?}: {joins:?}");
                }
            }
        }
    }

    /// What stands between tile spans moves with the window: at most a pixel for each pixel of
    /// widening, never back, and an evenly spaced band stays centred.
    #[test]
    fn the_posts_between_tile_spans_never_jump() {
        let bands: [(&[[f32; 2]], bool); 8] = [
            (&[[400.0, 500.0], [1000.0, 1100.0]], true),
            (&[[390.0, 541.0], [1131.0, 1282.0]], true),
            (&[[400.0, 500.0], [700.0, 800.0], [1000.0, 1100.0]], true),
            (&[[400.0, 440.0], [600.0, 900.0], [1060.0, 1100.0]], true),
            (&[[400.0, 405.0], [600.0, 900.0], [1095.0, 1100.0]], true),
            (&[[300.0, 400.0], [500.0, 600.0], [900.0, 1000.0], [1100.0, 1200.0]], true),
            (&[[400.0, 440.0], [700.0, 830.0], [1000.0, 1055.0]], false),
            (&[[300.0, 390.0], [500.0, 570.0], [700.0, 800.0], [1000.0, 1110.0]], false),
        ];
        for (spans, even) in bands {
            let sp = tiles(spans);
            let mut before = vec![0.0f32; sp.len() - 1];
            for e in 0..700 {
                let p = band_pieces(&sp, 1672.0, e as f32, true).unwrap();
                assert_eq!(total(&p), 1672.0 + e as f32);
                assert!(p.iter().all(|p| p.len == p.u[1] - p.u[0]), "{spans:?} {e}: nothing is scaled: {p:?}");
                // How far each post (the art between two spans) is from where the art has it.
                let moved: Vec<f32> = sp
                    .windows(2)
                    .map(|w| {
                        let at = p.iter().position(|p| p.u == [w[0].b, w[1].a]).expect("the post is drawn whole");
                        p[..at].iter().map(|p| p.len).sum::<f32>() - w[0].b
                    })
                    .collect();
                for (m, b) in moved.iter().zip(&before) {
                    assert!((0.0..=1.0).contains(&(m - b)), "{spans:?} {e}: a post jumps from {b} to {m}");
                }
                if even {
                    for (l, r) in moved.iter().zip(moved.iter().rev()) {
                        assert!((l + r - e as f32).abs() <= 1.0, "{spans:?} {e}: off centre: {moved:?}");
                    }
                }
                before = moved;
            }
        }
    }

    #[test]
    fn tiles_repeat_whole_periods_and_the_rest_goes_to_the_folds() {
        let sp = [
            Span { a: 100.0, b: 150.0, tile: true },
            Span { a: 200.0, b: 260.0, tile: false },
            Span { a: 300.0, b: 350.0, tile: true },
        ];
        // Two tile spans of 50: a period is 100. 330 = three whole periods + 30 for the fold.
        let p = band_pieces(&sp, 500.0, 330.0, true).unwrap();
        assert_eq!(p.iter().filter(|p| p.u == [100.0, 150.0]).count(), 4);
        assert_eq!(p.iter().filter(|p| p.u == [300.0, 350.0]).count(), 4);
        assert!((total(&p) - 830.0).abs() < 1e-3);
        // With no fold span the part period goes to the tile's ends.
        let sp = [Span { a: 100.0, b: 150.0, tile: true }];
        let p = band_pieces(&sp, 300.0, 120.0, true).unwrap();
        assert!((total(&p) - 420.0).abs() < 1e-3);
        assert_eq!(p.iter().filter(|p| p.u == [100.0, 150.0]).count(), 3);
    }

    #[test]
    fn the_fold_limit_stops_the_window_widening() {
        // Fold spans of 60 + 48 take at most 3 x 108 = 324; the deck's 120 + 110, 690.
        let a = art(TS);
        assert_eq!(max_extension(&a, 1000.0), 690.0, "the deck is the limit");
        assert!(max_extension(&a, 300.0) == 300.0);
        let (ww, wh) = (905.0f32, 679.0f32);
        assert!(((ww + 690.0) / wh - 2.35).abs() < 0.01, "2.35:1, as the design says");
        let one = art("extend = top 492-552\nextend = bottom 405-525\n");
        assert_eq!(max_extension(&one, 1000.0), 180.0, "3 x the top's 60");
        // extend_max lifts the fold limit and sets the shape instead.
        let wide = art("extend = top 492-552\nextend = bottom 405-525\nextend_max = 21:9\n");
        let e = max_extension(&wide, 1000.0);
        // The narrow top fold takes no odd pixel, so the width is the even one below.
        assert_eq!(e, (21.0f32 / 9.0 * 679.0 - 905.0).floor() - 1.0);
        // Tiles take any width.
        assert!(
            max_extension(&art("extend = top 556-680 tile\nextend = bottom 556-680 tile\n"), 1000.0) >= 1000.0 - 5.0
        );
    }

    #[test]
    fn a_frame_with_no_spans_or_a_band_missing_is_as_made() {
        let a = art("");
        assert!(!can_follow(&a));
        assert_eq!(fit_follow(&a, Wide::Follow, 16.0 / 9.0, false, (3440, 1440)).map(|f| f.0), Some(Fit::Made));
        let top_only = art("extend = top 492-552\n");
        assert!(!can_follow(&top_only), "the rows below the window would stretch");
        // Made is the same as the layout of the art as authored.
        let l = layout(&a, Fit::Made, 3440.0, 1440.0, 4.0 / 3.0);
        let (fit, aspect, _) = fit_follow(&a, Wide::Follow, 4.0 / 3.0, true, (3440, 1440)).unwrap();
        assert_eq!(layout(&a, fit, 3440.0, 1440.0, aspect), l);
        assert!(l.follow.is_empty());
    }

    #[test]
    fn fit_solves_the_shape_that_fills_the_display() {
        let a = art(TS);
        let (fit, aspect, want) = fit_follow(&a, Wide::Follow, 3440.0 / 1440.0, true, (3440, 1440)).unwrap();
        assert_eq!(fit, Fit::Follow);
        assert!((aspect - 2.18).abs() < 0.01, "{aspect}");
        assert!((want - aspect).abs() < 0.01, "not capped: {want} {aspect}");
        let l = layout(&a, fit, 3440.0, 1440.0, aspect);
        assert!((l.fr[2] - 3440.0).abs() < 2.0 && (l.fr[3] - 1440.0).abs() < 1.0, "no bars, no side fill: {:?}", l.fr);
        assert!((l.pic[2] - 2266.0).abs() < 6.0 && (l.pic[3] - 1039.0).abs() < 2.0, "{:?}", l.pic);
        // A 16:9 display is the art's own shape: nothing to add.
        assert_eq!(fit_follow(&a, Wide::Follow, 16.0 / 9.0, true, (1920, 1080)).map(|f| f.0), Some(Fit::Made));
        // Aspect 16:9 on 3440x1440: 3021 wide, about 209 px a side.
        let (fit, aspect, _) = fit_follow(&a, Wide::Follow, 16.0 / 9.0, false, (3440, 1440)).unwrap();
        assert_eq!(fit, Fit::Follow);
        let l = layout(&a, fit, 3440.0, 1440.0, aspect);
        assert!((l.fr[2] - 3021.0).abs() < 5.0 && (l.fr[0] - 209.0).abs() < 4.0, "{:?}", l.fr);
        assert!((l.pic[2] / l.pic[3] - 16.0 / 9.0).abs() < 0.01);
        // Aspect 16:9 on a 16:9 display draws the widened frame smaller, with bars above and below.
        let (fit, aspect, _) = fit_follow(&a, Wide::Follow, 16.0 / 9.0, false, (1920, 1080)).unwrap();
        let l = layout(&a, fit, 1920.0, 1080.0, aspect);
        assert!((l.pic[2] - 1174.0).abs() < 4.0 && (l.pic[3] - 660.0).abs() < 3.0, "{:?}", l.pic);
        assert!(l.fr[1] > 20.0, "bars above and below");
    }

    #[test]
    fn past_the_limit_the_picture_is_held_and_the_rest_is_side_fill() {
        let a = art(TS);
        // 32:9 wants more than the deck's 690: held to 2.35, capped.
        let (fit, aspect, want) = fit_follow(&a, Wide::Follow, 32.0 / 9.0, false, (5120, 1440)).unwrap();
        assert_eq!(fit, Fit::Follow);
        assert!((aspect - 2.35).abs() < 0.01 && want > 3.5, "{aspect} {want}");
        let l = layout(&a, fit, 5120.0, 1440.0, aspect);
        assert!(l.fr[0] > 100.0, "side fill takes the rest: {:?}", l.fr);
        assert!(PICTURE_ASPECTS.1 >= want);
    }

    #[test]
    fn rigid_pieces_move_apart_and_boxes_follow_them() {
        let a = art(TS);
        let (fit, aspect, _) = fit_follow(&a, Wide::Follow, 16.0 / 9.0, false, (3440, 1440)).unwrap();
        let l = layout(&a, fit, 3440.0, 1440.0, aspect);
        let e = (aspect * 679.0 - 905.0).round();
        let s = l.fr[3] / 941.0;
        // Top Skater's lamps: the left mast stays, the right one moves out by what was added; both keep their size.
        let boxes = [
            [63.0, 45.0, 48.0, 104.0],
            [1564.0, 44.0, 48.0, 104.0],
            [302.0, 808.0, 68.0, 68.0],
            [1403.0, 808.0, 68.0, 68.0],
        ];
        let p = l.place(a.size, &boxes);
        let near = |x: f32, y: f32| assert!((x - y).abs() < 0.6, "{x} {y}");
        near(p[0][0], l.fr[0] + 63.0 * s);
        near(p[0][2], 48.0 * s);
        near(p[1][0], l.fr[0] + (1564.0 + e) * s);
        near(p[1][2], 48.0 * s);
        near(p[1][3], 104.0 * s);
        // The deck lamps: one left of the bottom spans, one right of them.
        near(p[2][0], l.fr[0] + 302.0 * s);
        near(p[3][0], l.fr[0] + (1403.0 + e) * s);
        // A box holding a whole span grows by what the span adds: the 556-680 tile at E gains whole periods.
        let q = l.place(a.size, &[[500.0, 10.0, 700.0, 20.0]])[0];
        assert!(q[2] > 700.0 * s + 10.0, "grew: {q:?}");
        // Top, window rows and bottom stay one piece in height: uniform scale.
        near(q[3], 20.0 * s);
        // The frame, picture and window are on the same scale.
        near(l.pic[3], 679.0 * s);
        near(l.pic[0], l.fr[0] + 384.0 * s);
    }

    #[test]
    fn an_image_over_a_span_keeps_its_shape_where_a_lamp_grows() {
        let a = art(TS);
        let (fit, aspect, _) = fit_follow(&a, Wide::Follow, 16.0 / 9.0, false, (3440, 1440)).unwrap();
        let l = layout(&a, fit, 3440.0, 1440.0, aspect);
        let s = l.fr[3] / 941.0;
        // Over the 556-680 tile in the top band, and in the window's columns in a window row.
        for b in [[500.0, 10.0, 700.0, 20.0], [600.0, 300.0, 200.0, 100.0]] {
            let lamp = l.place(a.size, &[b])[0];
            let img = l.place_images(a.size, &[b])[0];
            assert!(lamp[2] > b[2] * s + 10.0, "the lamp grows: {lamp:?}");
            assert!((img[2] - b[2] * s).abs() < 0.01 && (img[3] - b[3] * s).abs() < 0.01, "{img:?}");
            let (lc, ic) = (lamp[0] + lamp[2] / 2.0, img[0] + img[2] / 2.0);
            assert!((lc - ic).abs() < 0.01, "centred on the widened box");
        }
        // A rigid box is the same either way.
        let b = [63.0, 45.0, 48.0, 104.0];
        let (p, q) = (l.place(a.size, &[b])[0], l.place_images(a.size, &[b])[0]);
        assert!(p.iter().zip(q).all(|(x, y)| (x - y).abs() < 1e-3), "{p:?} {q:?}");
    }

    #[test]
    fn every_row_covers_the_frame_and_reaches_its_ends() {
        for (side, wh) in [(TS, 679.0), (DR, 678.0)] {
            let a = art_h(side, wh);
            let (fit, aspect, _) = fit_follow(&a, Wide::Follow, 2.0, false, (3440, 1440)).unwrap();
            let l = layout(&a, fit, 3440.0, 1440.0, aspect);
            let rows = l.rows();
            assert!(rows.len() >= 3);
            for (i, r) in rows.iter().enumerate() {
                assert!(
                    (r.x[0] - l.fr[0]).abs() < 1e-2 && (r.x.last().unwrap() - (l.fr[0] + l.fr[2])).abs() < 1e-2,
                    "row {i}"
                );
                assert!((r.u[0]).abs() < 1e-6 && (r.u.last().unwrap() - 1.0).abs() < 1e-6);
                if i > 0 {
                    assert!((r.y[0] - rows[i - 1].y[1]).abs() < 1e-3, "rows meet");
                }
            }
            assert!(
                (rows[0].y[0] - l.fr[1]).abs() < 1e-3 && (rows.last().unwrap().y[1] - l.fr[1] - l.fr[3]).abs() < 1e-3
            );
        }
        // The driving frame's own band: the checker strip repeats whole periods.
        let a = art_h(DR, 678.0);
        let segs = segments(&a).unwrap();
        assert!(segs.iter().any(|s| s.y == [736.0, 772.0]), "{segs:?}");
    }

    /// The source column each window pixel of a row is drawn from, as the shader's piecewise map
    /// reads it: folds run back and forth with steps of one column, no jump.
    #[test]
    fn a_folded_row_reads_every_source_column_in_steps_of_one() {
        let a = art(TS);
        let (fit, aspect, _) = fit_follow(&a, Wide::Follow, 2.3, false, (1672 * 2, 941 * 2)).unwrap();
        let l = layout(&a, fit, 3344.0, 1882.0, aspect);
        let top = &l.rows()[0];
        let aw = 1672.0;
        // Scale ~2 here: walk a window pixel at a time through the fold spans.
        let at = |x: f32| {
            let i =
                (0..top.x.len() - 1).find(|&i| x >= top.x[i] && x < top.x[i + 1] && top.x[i + 1] > top.x[i]).unwrap();
            let k = (x - top.x[i]) / (top.x[i + 1] - top.x[i]);
            (top.u[i] + k * (top.u[i + 1] - top.u[i])) * aw
        };
        let (mut prev, mut jumps, mut backs) = (at(l.fr[0] + 0.5), 0, 0);
        let mut x = l.fr[0] + 1.5;
        while x < l.fr[0] + l.fr[2] {
            let c = at(x);
            // One window pixel is half a source column here.
            if (c - prev).abs() > 1.5 / (l.fr[3] / 941.0) {
                jumps += 1;
            }
            if c < prev {
                backs += 1;
            }
            prev = c;
            x += 1.0;
        }
        // Only the tiles' repeats jump (back to the span's start): none of the folds do.
        let tile_repeats = ((aspect * 679.0 - 905.0) / 248.0).floor() as i32 * 2;
        assert!(jumps <= tile_repeats + 4, "{jumps} jumps for {tile_repeats} tile repeats");
        assert!(backs > 10, "the folds run backwards");
    }

    #[test]
    fn every_band_totals_the_same_width_for_any_extension() {
        let cases: Vec<Vec<Span>> = vec![
            vec![Span { a: 100.0, b: 150.0, tile: true }, Span { a: 300.0, b: 350.0, tile: true }],
            vec![
                Span { a: 100.0, b: 133.0, tile: true },
                Span { a: 200.0, b: 233.0, tile: true },
                Span { a: 300.0, b: 333.0, tile: true },
            ],
            vec![
                Span { a: 100.0, b: 126.0, tile: false },
                Span { a: 140.0, b: 166.0, tile: false },
                Span { a: 180.0, b: 206.0, tile: false },
                Span { a: 220.0, b: 246.0, tile: false },
            ],
            vec![Span { a: 100.0, b: 260.0, tile: false }, Span { a: 300.0, b: 340.0, tile: false }],
            vec![
                Span { a: 100.0, b: 150.0, tile: true },
                Span { a: 200.0, b: 330.0, tile: false },
                Span { a: 350.0, b: 380.0, tile: false },
            ],
        ];
        for sp in &cases {
            for e in 0..400 {
                // Some widths cannot be taken without a stretch (None); the rest are exact.
                if let Some(p) = band_pieces(sp, 500.0, e as f32, false) {
                    assert!((total(&p) - (500.0 + e as f32)).abs() < 1e-3, "{sp:?} e={e}: {}", total(&p));
                    assert!(p.iter().all(|p| p.len > 0.0), "{sp:?} e={e}: {p:?}");
                }
            }
        }
        // Two 50 px tile spans at an odd extension: 1 px each way, not 2.
        let p = band_pieces(&cases[0], 500.0, 31.0, false).unwrap();
        assert_eq!(total(&p), 531.0);
        // Three spans of 33 at 50: no pixel lost.
        let p = band_pieces(&cases[1], 500.0, 50.0, false).unwrap();
        assert_eq!(total(&p), 550.0);
    }

    #[test]
    fn fold_shares_are_never_negative_and_sum_to_the_extension() {
        let sp: Vec<Span> =
            (0..4).map(|i| Span { a: 100.0 + 40.0 * i as f32, b: 126.0 + 40.0 * i as f32, tile: false }).collect();
        for rem in [0.0, 2.0, 4.0, 6.0, 10.0, 52.0] {
            let sh = fold_shares(&sp, rem).unwrap();
            assert!(sh.iter().all(|s| *s >= 0.0 && s % 2.0 == 0.0), "{rem}: {sh:?}");
            assert_eq!(sh.iter().sum::<f32>(), rem);
        }
        // Narrow spans cannot take an odd pixel without a stretch; a 200+ column span can.
        assert!(fold_shares(&sp, 3.0).is_none());
        let wide = [Span { a: 100.0, b: 330.0, tile: false }, Span { a: 400.0, b: 426.0, tile: false }];
        let sh = fold_shares(&wide, 7.0).unwrap();
        assert_eq!(sh.iter().sum::<f32>(), 7.0);
        assert!(sh[1] % 2.0 == 0.0 && sh[0] % 2.0 == 1.0, "{sh:?}");
        // The extension drops to one the narrow folds take whole, and rows still agree.
        let a = art("extend = top 492-518, 540-566, 600-626, 650-676\nextend = bottom 405-431, 450-476\n");
        let e = max_extension(&a, 101.0);
        assert!(e > 0.0 && e % 2.0 == 0.0, "{e}");
        assert!(rows_for(&a, &segments(&a).unwrap(), e).is_some());
    }

    #[test]
    fn the_widest_valid_width_is_found_whatever_the_parity() {
        // A narrow fold and a 10 px tile under extend_max: odd widths are refused, even ones taken.
        let a = art("extend = top 492-552\nextend = bottom 600-610 tile\nextend_max = 4:1\n");
        for want in [1201.0, 1200.0, 1001.0, 1000.0, 301.0, 300.0] {
            assert_eq!(max_extension(&a, want), 300.0, "{want}");
        }
        // Below the tile's edge limit the answer is still the widest the rows take.
        let segs = segments(&a).unwrap();
        let e = max_extension(&a, 299.0);
        assert!(e > 0.0 && rows_for(&a, &segs, e).is_some());
        assert!((e as i32 + 1..=299).all(|w| rows_for(&a, &segs, w as f32).is_none()));
    }

    #[test]
    fn a_tiny_tile_is_never_given_a_part_wider_than_itself() {
        let sp = [Span { a: 10.0, b: 11.0, tile: true }, Span { a: 100.0, b: 400.0, tile: true }];
        for rem in 0..300 {
            let t = tile_parts(&sp, rem as f32);
            assert_eq!(t.iter().map(|p| p.0 + p.1).sum::<f32>(), rem as f32);
            assert!(t[0].0 <= 1.0 && t[1].1 <= 300.0, "{rem}: {t:?}");
        }
    }

    #[test]
    fn a_frame_that_does_not_follow_says_why() {
        let why = |side: &str, win: Option<[f32; 4]>| {
            let mut a = art(side);
            if let Some(w) = win {
                let size = a.size;
                let mut b = from_pixels("t", size, vec![255; size[0] * size[1] * 4], Some(w)).unwrap();
                b.extend = a.extend.clone();
                b.win.r = 40.0;
                a = b;
            }
            lint(&a, &[]).into_iter().map(|i| i.text).collect::<Vec<_>>().join("\n")
        };
        let t = why("extend = top 492-552\nextend = bottom 405-525\n", Some([384.0, 0.0, 905.0, 700.0]));
        assert!(t.contains("rounded corners"), "{t}");
        let rows: String = (0..14).map(|i| format!("extend = {}-{} 500-560\n", 100 + i * 20, 110 + i * 20)).collect();
        let t = why(&format!("extend = top 492-552\nextend = bottom 405-525\n{rows}"), None);
        assert!(t.contains("more than the 12"), "{t}");
    }

    #[test]
    fn spans_in_a_rounded_corner_are_an_error() {
        let size = [1672usize, 941];
        let mut a =
            from_pixels("t", size, vec![255; size[0] * size[1] * 4], Some([384.0, 47.0, 905.0, 679.0])).unwrap();
        a.win.r = 30.0;
        let (sc, _) = Sidecar::parse("extend = top 390-450\nextend = bottom 405-525\n");
        a.extend = sc.extend;
        let e: Vec<_> = lint(&a, &[]).into_iter().filter(|i| i.error).collect();
        assert!(e.iter().any(|i| i.text.contains("not within")), "{e:?}");
    }

    #[test]
    fn check_finds_spans_that_tear_the_art() {
        let boxes = |v: &[[f32; 4]]| v.iter().enumerate().map(|(i, r)| (format!("b{i}"), *r)).collect::<Vec<_>>();
        let errors = |side: &str, b: &[[f32; 4]]| -> Vec<String> {
            lint(&art(side), &boxes(b)).into_iter().filter(|i| i.error).map(|i| i.text).collect()
        };
        assert!(errors(TS, &[[63.0, 45.0, 48.0, 104.0], [302.0, 808.0, 68.0, 68.0]]).is_empty());
        let outside = errors("extend = top 100-200\nextend = bottom 405-525\n", &[]);
        assert!(outside.iter().any(|e| e.contains("not within the window's columns")), "{outside:?}");
        let overlap = errors("extend = top 492-552, 540-600\nextend = bottom 405-525\n", &[]);
        assert!(overlap.iter().any(|e| e.contains("overlap")), "{overlap:?}");
        let edge = errors(TS, &[[480.0, 10.0, 60.0, 20.0]]);
        assert!(edge.iter().any(|e| e.contains("inside the top span")), "{edge:?}");
        // A box that holds the whole span is fine; one touching its edge is too.
        assert!(errors(TS, &[[480.0, 10.0, 210.0, 20.0]]).is_empty());
        assert!(errors(TS, &[[552.0, 10.0, 4.0, 20.0]]).is_empty());
        let missing = errors("extend = top 492-552\n", &[]);
        assert!(missing.iter().any(|e| e.contains("no `bottom` line")), "{missing:?}");
        // A box across bands whose spans move it differently is torn.
        let torn = errors(TS, &[[1000.0, 20.0, 40.0, 780.0]]);
        assert!(torn.iter().any(|e| e.contains("torn")), "{torn:?}");
    }
}
