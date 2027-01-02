//! Link play on one screen, either board's: whose picture each is, over the
//! pictures.

use crate::link::Cell;
use crate::players::{Ctx, Players};

/// What the tags are made of, in window pixels.
pub struct Tags {
    /// The cell of the window each machine has, and its picture's left, top,
    /// width and height in it.
    pub cells: Vec<Cell>,
    pub pictures: Vec<[f32; 4]>,
    /// The fourth quadrant of three players.
    pub empty: Option<Cell>,
    /// Who plays each ([`seats`]).
    pub seats: Vec<String>,
    /// The game's name.
    pub title: String,
}

/// Who plays each of `n` machines, as its tag says it.
pub fn seats<P: Copy + PartialEq>(n: usize, who: &Players<P>, ctx: &Ctx<P>) -> Vec<String> {
    let set = who.is_set(ctx);
    let name = |i| match (set, who.describe(i, ctx), i) {
        (true, Some(d), _) => d.0,
        (false, _, 0) => "Keyboard and controllers".to_string(),
        _ => "Open Players in the menu to join".to_string(),
    };
    (0..n).map(name).collect()
}

impl Tags {
    /// Link play's tags over the views: each player's number and device in its
    /// corner, and in the empty fourth quadrant of three players what this is.
    /// (`scale`: the pixels per point.)
    pub fn paint(&self, ctx: &egui::Context, scale: f32) {
        let Tags { cells, pictures, empty, seats, title } = self;
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::unique("link tags")));
        let pt = |x: f32, y: f32| egui::pos2(x / scale, y / scale);
        let font = |size: f32| egui::FontId::new(size, egui::FontFamily::Proportional);
        for (i, (&[left, top, width, height], seat)) in pictures.iter().zip(seats).enumerate() {
            let waiting = seat.starts_with("Press");
            let colour =
                if waiting { egui::Color32::from_rgb(255, 214, 90) } else { egui::Color32::from_white_alpha(190) };
            let text = format!("P{}  {seat}", i + 1);
            // In the bar above the picture where there is room, else a pill at the foot of it.
            let room = top - cells.get(i).map_or(0.0, |c| c.y as f32);
            if room / scale >= 22.0 {
                painter.text(pt(left + 4.0, top - 20.0 * scale), egui::Align2::LEFT_TOP, text, font(13.0), colour);
            } else {
                let galley = painter.layout_no_wrap(text, font(13.0), colour);
                let at = pt(left + width / 2.0, top + height - 10.0 * scale);
                let rect = egui::Align2::CENTER_BOTTOM.anchor_size(at, galley.size()).expand2(egui::vec2(8.0, 3.0));
                painter.rect_filled(rect, 8.0, egui::Color32::from_black_alpha(150));
                painter.galley(rect.center() - galley.size() / 2.0, galley, colour);
            }
        }
        if let Some(e) = empty {
            let [x, y, w, h] = [e.x, e.y, e.w, e.h].map(|v| v as f32);
            let c = pt(x + w / 2.0, y + h / 2.0);
            painter.rect_filled(
                egui::Rect::from_min_max(pt(x, y), pt(x + w, y + h)),
                0.0,
                egui::Color32::from_rgb(8, 11, 18),
            );
            painter.text(
                c - egui::vec2(0.0, 12.0),
                egui::Align2::CENTER_CENTER,
                "reModel",
                font(26.0),
                egui::Color32::from_white_alpha(70),
            );
            painter.text(
                c + egui::vec2(0.0, 14.0),
                egui::Align2::CENTER_CENTER,
                format!("{title}: {} linked", pictures.len()),
                font(13.0),
                egui::Color32::from_white_alpha(60),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Until players are chosen everything plays the first machine, and the
    /// others say how to join.
    #[test]
    fn the_first_has_everything_until_players_are_chosen() {
        let ctx = Ctx { kind: romset::Cabinet::Driving, players: 3, rigs: &[], claimed: &[], applies: true };
        let said = seats(3, &Players::<u32>::default(), &ctx);
        let join = "Open Players in the menu to join";
        assert_eq!(said, ["Keyboard and controllers", join, join]);
    }
}
