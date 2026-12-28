//! What is marked over a picture of a controller: the lit part, and the
//! labels beside it with their leader lines.

use crate::figure::{fit, semibold, Art, Placed, Shape, Side, Spot, Tag, TEXT_SIZE};
use crate::look::pal;
use egui::{pos2, vec2, Align2, Color32, Painter, Rect, Stroke};

/// The picture's lit part: a faint outline for any with an action, the
/// focused action's glowing.
pub fn highlight(p: &Painter, art: Art, at: Rect, sp: &Spot, lit: bool, s: f32) {
    let c = art.point(at, sp.x, sp.y);
    let c4 = art.crop();
    let size = vec2(sp.w * at.width() / (c4[2] - c4[0]), sp.h * at.height() / (c4[3] - c4[1]));
    let rect = Rect::from_center_size(c, size + vec2(6.0, 6.0) * s);
    let radius =
        (rect.width().min(rect.height()) / 2.0).min(if (size.x - size.y).abs() < 1.0 { 999.0 } else { 14.0 * s });
    let (hot, faint) = marks();
    let (fill, stroke) = if lit {
        (at_alpha(hot, 70), Stroke::new(3.5 * s, hot))
    } else {
        (at_alpha(faint, 18), Stroke::new(1.5 * s, at_alpha(faint, 120)))
    };
    match sp.shape {
        Shape::Round => {
            if lit {
                p.rect_stroke(
                    rect.expand(5.0 * s),
                    radius + 5.0 * s,
                    Stroke::new(6.0 * s, at_alpha(hot, 60)),
                    egui::StrokeKind::Outside,
                );
            }
            p.rect_filled(rect, radius, fill);
            p.rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
        }
        Shape::Ring => {
            let r = rect.width() / 2.0 - 2.0 * s;
            if lit {
                p.circle_stroke(c, r, Stroke::new(12.0 * s, at_alpha(hot, 60)));
            }
            p.circle_stroke(c, r, stroke);
        }
    }
}

/// What a lit and an unlit part are marked in. Over the printed art, whatever
/// the page's ground: the print's red and its navy.
fn marks() -> (Color32, Color32) {
    if crate::look::printed() {
        // (Read once: the look's file is parsed each time it is asked for.)
        static INKS: std::sync::OnceLock<(Color32, Color32)> = std::sync::OnceLock::new();
        *INKS.get_or_init(|| {
            let ink = crate::look::Look::ThreeInks.palette();
            (ink.mark, ink.accent)
        })
    } else {
        (pal().accent, pal().accent)
    }
}

/// `c` (opaque) at `a` of 255.
fn at_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// The labels beside a picture and their leader lines.
pub fn draw_labels(p: &Painter, tags: &[Tag], placed: &[Placed], s: f32) {
    for pl in placed {
        let tag = &tags[pl.index];
        let printed = crate::look::printed();
        let colour = match (tag.lit, printed) {
            (true, true) => marks().0,
            (true, false) => pal().accent,
            (false, true) => pal().accent,
            (false, false) => pal().accent_at(110),
        };
        let stub = pl.stub(s);
        let width = if tag.lit { 2.0 * s } else { 1.2 * s };
        let dot = if tag.lit { 4.5 * s } else { 3.0 * s };
        if printed {
            // (A navy casing, so a line reads where it crosses the cream art
            // as well as on the ground.)
            let casing = marks().1;
            p.add(egui::Shape::line(vec![pl.from, stub, pl.to], Stroke::new(width + 2.0 * s, casing)));
            p.circle_filled(pl.to, dot + 1.5 * s, casing);
        }
        p.add(egui::Shape::line(vec![pl.from, stub, pl.to], Stroke::new(width, colour)));
        p.circle_filled(pl.to, dot, colour);
        let font = semibold(s, TEXT_SIZE);
        let ink = match (tag.lit, tag.set) {
            (true, _) => pal().text,
            (_, true) => pal().text_2,
            _ => pal().text_dim,
        };
        let text = fit(p, &tag.text, &font, pl.label.width() - 4.0 * s);
        let (align, at) = match pl.side {
            Side::Left => (Align2::RIGHT_CENTER, pos2(pl.label.right() - 2.0 * s, pl.label.center().y)),
            Side::Right => (Align2::LEFT_CENTER, pos2(pl.label.left() + 2.0 * s, pl.label.center().y)),
            Side::Above => (Align2::CENTER_CENTER, pl.label.center()),
        };
        p.text(at, align, text, font, ink);
    }
}
