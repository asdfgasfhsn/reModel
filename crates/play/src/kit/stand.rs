//! What stands in the box at the right of a game's settings page, where it
//! is not the game running: its poster, its cabinet, its seats.

use std::sync::Arc;

use egui::{pos2, vec2, Align2, Color32, Painter, Rect, Stroke};

use super::{poster, DrawFigure};
use crate::drawing::Drawing;
use crate::figure::semibold;
use crate::look::pal;

/// Where the box for the game's screen says how big it was drawn (points).
pub fn screen_box_id() -> egui::Id {
    egui::Id::unique("kit-screen-box")
}

/// How far the game in the box is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShotState {
    Loading,
    Running,
    NoPreview,
}

/// The window drawn small, or what stands for it until it can be.
#[derive(Clone, Copy)]
pub struct Shot {
    pub texture: egui::TextureId,
    /// The width in pixels it was composed at.
    pub width: f32,
    /// The built-in strips over it: their art, place and the picture's sides.
    pub strips: Option<(egui::TextureId, [f32; 4], (f32, f32))>,
    pub state: ShotState,
}

/// The paper round the screen in a printed look.
pub(crate) fn screen_mount(s: f32) -> f32 {
    if crate::look::printed() {
        8.0 * s
    } else {
        0.0
    }
}

/// The screen in the frame the game page's window has.
pub(crate) fn screen_figure(shot: Shot) -> DrawFigure {
    Box::new(move |p, at, s| {
        let printed = crate::look::printed();
        if printed {
            p.rect_filled(at, 0.0, pal().panel);
        }
        let r = at.shrink(screen_mount(s));
        p.rect_filled(r, 0.0, Color32::BLACK);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(shot.texture, r, uv, Color32::WHITE);
        if let Some((art, rect, pic)) = shot.strips {
            let clipped = p.with_clip_rect(r);
            crate::bezel::paint_at(&clipped, art, r.min, rect, pic, shot.width, shot.width / r.width());
        }
        let edge = if printed { pal().screen_edge } else { super::pen::white(60) };
        p.rect_stroke(r, 0.0, Stroke::new(1.0 * s, edge), egui::StrokeKind::Outside);
    })
}

/// The box a figure stands on.
fn panel(p: &Painter, r: Rect, s: f32) {
    p.rect_filled(r, 0.0, pal().panel);
    p.rect_stroke(r, 0.0, Stroke::new(1.0 * s, pal().panel_edge), egui::StrokeKind::Inside);
}

/// The game's cabinet.
pub(crate) fn drawing_figure(drawing: Arc<Drawing>) -> DrawFigure {
    Box::new(move |p, r, s| {
        panel(p, r, s);
        drawing.paint(p, r.shrink(12.0 * s), 1.0, &pal().cabinet(), pal().cab_line);
    })
}

/// The game's poster, standing in the box.
pub(crate) fn poster_figure(art: Option<poster::Tile>, name: String) -> DrawFigure {
    Box::new(move |p, r, s| {
        panel(p, r, s);
        let inner = r.shrink(8.0 * s);
        match art.as_ref().and_then(|a| a.art) {
            Some(texture) => {
                let at = Rect::from_center_size(inner.center(), vec2(inner.height() * 2.0 / 3.0, inner.height()));
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                p.image(texture, at, uv, Color32::WHITE);
            }
            None => {
                p.text(r.center(), Align2::CENTER_CENTER, &name, semibold(s, 22.0), pal().text);
            }
        }
    })
}

/// A card for each seat: its player, and who holds it.
pub(crate) fn seats_figure(seats: Vec<String>) -> DrawFigure {
    Box::new(move |p, r, s| {
        panel(p, r, s);
        let n = seats.len().max(1);
        let columns = if n > 1 { 2 } else { 1 };
        let rows = n.div_ceil(columns);
        let gap = 16.0 * s;
        let inner = r.shrink(24.0 * s);
        let size = vec2(
            ((inner.width() - gap * (columns - 1) as f32) / columns as f32).min(260.0 * s),
            ((inner.height() - gap * (rows - 1) as f32) / rows as f32).min(200.0 * s),
        );
        let whole = vec2(size.x * columns as f32 + gap * (columns - 1) as f32, size.y * rows as f32)
            + vec2(0.0, gap * (rows - 1) as f32);
        let from = r.center() - whole / 2.0;
        for (i, device) in seats.iter().enumerate() {
            let step = vec2((i % columns) as f32 * (size.x + gap), (i / columns) as f32 * (size.y + gap));
            let card = Rect::from_min_size(from + step, size);
            p.rect_stroke(card, 0.0, Stroke::new(1.0 * s, pal().panel_edge), egui::StrokeKind::Inside);
            let player = format!("Player {}", i + 1);
            let at = card.center() - vec2(0.0, 12.0 * s);
            p.text(at, Align2::CENTER_CENTER, player, semibold(s, 24.0), pal().text);
            let device = if device.is_empty() { "Nobody yet" } else { device };
            let at = card.center() + vec2(0.0, 18.0 * s);
            let shown = p.layout(device.to_string(), semibold(s, 16.0), pal().text_dim, size.x - 16.0 * s);
            p.galley(at - vec2(shown.size().x / 2.0, shown.size().y / 2.0), shown, pal().text_dim);
        }
    })
}
