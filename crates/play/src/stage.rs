//! The stage the launcher and its Settings are laid out on: the window, as
//! long as its shape is between 4:3 and 2.4; in a taller or wider one, the
//! nearest of those centred. egui is told the rest is outside its safe area,
//! so every page lays out on the stage and the pointer needs no help. Only
//! backgrounds (the sky and floor, the header's and hint bar's fill) go on to
//! the window's edges, through [`ground`] and [`to_window`]. A running game
//! has no stage: it has the whole window.

use egui::epaint::MarginF32;
use egui::{pos2, vec2, Color32, Context, Painter, Rect, SafeAreaInsets, Stroke, Vec2};

/// The tallest and the widest shape, width over height.
pub const TALLEST: f32 = 4.0 / 3.0;
pub const WIDEST: f32 = 2.4;

/// The smallest window, in points: the game page still shows its shelf.
pub const SMALLEST: (f32, f32) = (854.0, 480.0);

/// The stage in a window of `size` points.
pub fn of(size: Vec2) -> Rect {
    let fit = vec2(size.x.min(size.y * WIDEST), size.y.min(size.x / TALLEST));
    Rect::from_min_size(pos2((size.x - fit.x) / 2.0, (size.y - fit.y) / 2.0).round(), fit.round())
}

/// What of a window of `size` points lies outside the stage.
pub fn insets(size: Vec2) -> SafeAreaInsets {
    let s = of(size);
    SafeAreaInsets(MarginF32 { left: s.left(), right: size.x - s.right(), top: s.top(), bottom: size.y - s.bottom() })
}

/// A painter for a background: `p`, free to paint outside the stage.
pub fn ground(p: &Painter) -> Painter {
    let mut p = p.clone();
    p.set_clip_rect(p.ctx().viewport_rect());
    p
}

/// `r`, carried on to the window's edge on each side where it reaches the
/// stage's.
pub fn to_window(ctx: &Context, r: Rect) -> Rect {
    let (stage, window) = (ctx.content_rect(), ctx.viewport_rect());
    let reaches = |a: f32, b: f32| (a - b).abs() < 1.0;
    let mut out = r;
    if reaches(r.left(), stage.left()) {
        out.min.x = window.left();
    }
    if reaches(r.right(), stage.right()) {
        out.max.x = window.right();
    }
    if reaches(r.top(), stage.top()) {
        out.min.y = window.top();
    }
    if reaches(r.bottom(), stage.bottom()) {
        out.max.y = window.bottom();
    }
    out
}

/// Classic's hint bar's fill and rule, across the window.
pub fn classic_bar(p: &Painter, bar: Rect, u: f32) {
    let under = to_window(p.ctx(), bar);
    let p = ground(p);
    p.rect_filled(under, 0.0, Color32::from_rgba_unmultiplied(4, 6, 11, 230));
    p.hline(under.x_range(), bar.top(), Stroke::new(1.0 * u, Color32::from_white_alpha(15)));
}

/// The window's shapes the launcher is checked at.
#[cfg(test)]
pub const SHAPES: [(f32, f32); 7] = [
    (1080.0, 1920.0),
    (854.0, 480.0),
    (1024.0, 768.0),
    (1280.0, 800.0),
    (1280.0, 720.0),
    (3440.0, 1440.0),
    (5120.0, 1440.0),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stage_is_the_window_between_four_by_three_and_2_4() {
        for (w, h) in SHAPES {
            let s = of(vec2(w, h));
            let shape = s.width() / s.height();
            assert!((TALLEST - 0.01..=WIDEST + 0.01).contains(&shape), "{w}x{h}: {s:?}");
            assert!(s.width() == w || s.height() == h, "{w}x{h}: as large as it goes");
            assert!((s.center() - pos2(w / 2.0, h / 2.0)).length() <= 1.0, "{w}x{h}: {s:?}");
        }
        for (w, h) in [(854.0, 480.0), (1024.0, 768.0), (1280.0, 800.0), (1280.0, 720.0), (3440.0, 1440.0)] {
            assert_eq!(of(vec2(w, h)).size(), vec2(w, h), "{w}x{h} is left as it is");
        }
        assert_eq!(of(vec2(1080.0, 1920.0)).size(), vec2(1080.0, 810.0));
        assert_eq!(of(vec2(5120.0, 1440.0)).size(), vec2(3456.0, 1440.0));
    }
}
