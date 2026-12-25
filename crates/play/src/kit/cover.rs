//! A game's picture over the screen: growing from the launcher when it starts,
//! held under its name while the board starts up, and shrinking back.

use super::pen::{black, white as white_at};
use egui::{pos2, vec2, Align2, Context, FontId, Id, LayerId, Order, Rect, TextureId};

/// A picture and its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Art {
    pub texture: TextureId,
    pub uv: Rect,
    /// Width over height.
    pub aspect: f32,
}

/// Where a picture `part` of the way from `from` to `to` is.
pub fn between(from: Rect, to: Rect, part: f32) -> Rect {
    Rect::from_min_max(from.min + (to.min - from.min) * part, from.max + (to.max - from.max) * part)
}

/// The largest rectangle of `aspect` within `r`, centred.
fn fitted(r: Rect, aspect: f32) -> Rect {
    let w = r.width().min(r.height() * aspect);
    Rect::from_center_size(r.center(), vec2(w, w / aspect))
}

/// Black over the window at `dark`, the picture in `at` at `strength`, and
/// `words` under its middle at `said`. Over the game, under the menu.
pub fn paint(ctx: &Context, dark: f32, art: Option<(Art, Rect, f32)>, words: Option<(&str, f32)>) {
    let p = ctx.layer_painter(LayerId::new(Order::Middle, Id::unique("game cover")));
    let full = ctx.content_rect();
    let s = crate::theme::scale(ctx);
    let byte = |a: f32| (a.clamp(0.0, 1.0) * 255.0) as u8;
    let white = |a: f32| white_at(byte(a));
    p.rect_filled(full, 0.0, black(byte(dark)));
    if let Some((art, at, strength)) = art {
        p.image(art.texture, fitted(at, art.aspect), art.uv, white(strength));
    }
    if let Some((words, said)) = words.filter(|w| w.1 > 0.0) {
        let at = pos2(full.center().x, full.center().y);
        let font = FontId::new(26.0 * s, crate::theme::bold());
        for (by, colour) in [(2.0 * s, black(byte(said * 0.8))), (0.0, white(said))] {
            p.text(at + vec2(by, by), Align2::CENTER_CENTER, words, font.clone(), colour);
        }
    }
}
