//! A game's picture over the screen: growing from the launcher when it starts,
//! held under its name while the board starts up, and shrinking back.

use super::pen::{black, white as white_at};
use crate::look::pal;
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

/// What a start says under its picture.
#[derive(Clone, Copy, Debug)]
pub struct Words<'a> {
    pub text: &'a str,
    pub strength: f32,
    /// How much of a long wait is over.
    pub line: Option<f32>,
}

/// Where a start's picture of `aspect` comes to rest: room below for the words.
pub fn rest(full: Rect, aspect: f32) -> Rect {
    let h = full.height() * 0.68;
    let w = (h * aspect).min(full.width() * 0.9);
    Rect::from_center_size(pos2(full.center().x, full.top() + full.height() * 0.43), vec2(w, w / aspect))
}

/// `ground` (a picture of the whole window, else black) at `dark`, the picture
/// in `at` at `strength`, and `words` under it. Over the game, under the menu.
pub fn paint(ctx: &Context, ground: Option<TextureId>, dark: f32, art: Option<(Art, Rect, f32)>, words: Option<Words>) {
    // (Over the whole window, whatever the launcher's stage is.)
    let p = crate::stage::ground(&ctx.layer_painter(LayerId::new(Order::Middle, Id::unique("game cover"))));
    let full = ctx.viewport_rect();
    let s = crate::theme::scale(ctx);
    let byte = |a: f32| (a.clamp(0.0, 1.0) * 255.0) as u8;
    let white = |a: f32| white_at(byte(a));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    match ground {
        Some(ground) => {
            p.image(ground, full, uv, white(dark));
        }
        None => {
            p.rect_filled(full, 0.0, black(byte(dark)));
        }
    }
    if let Some((art, at, strength)) = art {
        p.image(art.texture, fitted(at, art.aspect), art.uv, white(strength));
    }
    if let Some(words) = words.filter(|w| w.strength > 0.0) {
        let said = words.strength;
        let at = pos2(full.center().x, full.top() + full.height() * 0.85);
        let font = FontId::new(26.0 * s, crate::theme::bold());
        for (by, colour) in [(2.0 * s, black(byte(said * 0.8))), (0.0, white(said))] {
            p.text(at + vec2(by, by), Align2::CENTER_CENTER, words.text, font.clone(), colour);
        }
        if let Some(part) = words.line {
            let track = Rect::from_center_size(at + vec2(0.0, 30.0 * s), vec2(240.0 * s, 3.0 * s));
            p.rect_filled(track, 2.0 * s, white(said * 0.18));
            let done = track.with_max_x(track.left() + track.width() * part.clamp(0.0, 1.0));
            p.rect_filled(done, 2.0 * s, pal().accent.gamma_multiply(said));
        }
    }
}
