//! A game's picture over the screen: growing from the launcher when it starts,
//! held under its name while the board starts up, and shrinking back.

use super::pen::{black, white as white_at};
use crate::look::{self, pal};
use egui::{
    pos2, vec2, Align2, Color32, Context, FontId, Id, LayerId, Order, Painter, Rect, Stroke, StrokeKind, TextureId,
};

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

/// `ground` (a picture of the whole window, else black, or print's navy) at `dark`, the picture
/// in `at` at `strength`, and `words` under it. Over the game, under the menu.
pub fn paint(ctx: &Context, ground: Option<TextureId>, dark: f32, art: Option<(Art, Rect, f32)>, words: Option<Words>) {
    // (Over the whole window, whatever the launcher's stage is.)
    let p = crate::stage::ground(&ctx.layer_painter(LayerId::new(Order::Middle, Id::unique("game cover"))));
    let full = ctx.viewport_rect();
    let s = crate::theme::scale(ctx);
    let byte = |a: f32| (a.clamp(0.0, 1.0) * 255.0) as u8;
    let white = |a: f32| white_at(byte(a));
    // (A picture keeps its own colours: a look's "white" is its ink.)
    let shown = |a: f32| Color32::from_white_alpha(byte(a));
    let printed = look::printed();
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    match ground {
        Some(ground) => {
            p.image(ground, full, uv, shown(dark));
        }
        None => {
            let fill = if printed { look::at(pal().floor, byte(dark)) } else { black(byte(dark)) };
            p.rect_filled(full, 0.0, fill);
        }
    }
    if let Some((art, at, strength)) = art {
        let r = fitted(at, art.aspect);
        if printed {
            mount(&p, r, s, strength);
        }
        p.image(art.texture, r, art.uv, shown(strength));
    }
    if let Some(words) = words.filter(|w| w.strength > 0.0) {
        if printed {
            return slip(&p, full, s, &words);
        }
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

/// Print's mount of a picture in `r`, as in Showcase: its block, the paper and
/// a keyline.
fn mount(p: &Painter, r: Rect, s: f32, strength: f32) {
    let _red = look::over_red_ground();
    let c = pal();
    let paper = r.expand(5.0 * s);
    p.rect_filled(paper.translate(vec2(7.0, 7.0) * s), 0.0, c.block.gamma_multiply(strength));
    p.rect_filled(paper, 0.0, c.panel.gamma_multiply(strength));
    p.rect_stroke(paper, 0.0, Stroke::new(1.5 * s, c.panel_edge.gamma_multiply(strength)), StrokeKind::Outside);
}

/// Print's words: on a slip of paper, with the wait along its foot, inside.
fn slip(p: &Painter, full: Rect, s: f32, words: &Words) {
    let c = pal();
    let ink = |colour: Color32| colour.gamma_multiply(words.strength);
    let g = p.layout_no_wrap(words.text.to_owned(), FontId::new(28.0 * s, crate::theme::title()), ink(c.text));
    let middle = pos2(full.center().x, full.top() + full.height() * 0.875);
    let r = Rect::from_center_size(middle, g.size() + vec2(36.0, 16.0) * s);
    p.rect_filled(r, 0.0, ink(c.panel));
    p.rect_stroke(r, 0.0, Stroke::new(1.5 * s, ink(c.panel_edge)), StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, ink(c.text));
    if let Some(part) = words.line {
        // (Within the keyline, on the paper: the ground has every ink.)
        let foot = r.shrink(1.5 * s);
        let track = foot.with_min_y(foot.bottom() - 5.0 * s);
        p.rect_filled(track, 0.0, ink(c.well));
        let done = track.with_max_x(track.left() + track.width() * part.clamp(0.0, 1.0));
        p.rect_filled(done, 0.0, ink(c.block));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colours a picture and its ground are drawn with, in each look.
    #[test]
    fn a_start_shows_the_picture_in_its_own_colours() {
        for l in look::Look::ALL {
            look::apply(l);
            let ctx = Context::default();
            crate::theme::install(&ctx);
            let (ground, picture) = (TextureId::User(1), TextureId::User(2));
            let at = Rect::from_min_size(pos2(100.0, 60.0), vec2(400.0, 300.0));
            let art =
                Art { texture: picture, uv: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), aspect: 4.0 / 3.0 };
            let words = Words { text: "Starting Dead or Alive", strength: 1.0, line: Some(0.5) };
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                paint(ui.ctx(), Some(ground), 1.0, Some((art, at, 1.0)), Some(words));
            });
            out.textures_delta.clear();
            let tint = |id| {
                out.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Rect(r) if r.fill_texture_id() == id => Some(r.fill),
                    egui::Shape::Mesh(m) if m.texture_id == id => m.vertices.first().map(|v| v.color),
                    _ => None,
                })
            };
            look::apply(look::Look::Default);
            assert_eq!((tint(ground), tint(picture)), (Some(Color32::WHITE), Some(Color32::WHITE)), "{l:?}");
        }
    }
}
