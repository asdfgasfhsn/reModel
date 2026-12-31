//! The crosshair the player draws where a pad's stick aims a light gun
//! (`crosshair`, docs/play.md, "Aiming a gun with a stick"): its size and
//! each player's colour.

use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2};
use romset::Gun;

/// Its sizes in percent.
pub const SIZES: std::ops::RangeInclusive<u16> = 75..=300;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colour {
    #[default]
    White,
    Cyan,
    Yellow,
    Pink,
    Green,
    Red,
}

impl Colour {
    pub const ALL: [Colour; 6] =
        [Colour::White, Colour::Cyan, Colour::Yellow, Colour::Pink, Colour::Green, Colour::Red];

    pub fn label(self) -> &'static str {
        match self {
            Colour::White => "White",
            Colour::Cyan => "Cyan",
            Colour::Yellow => "Yellow",
            Colour::Pink => "Pink",
            Colour::Green => "Green",
            Colour::Red => "Red",
        }
    }

    /// As the settings file has it.
    pub fn name(self) -> &'static str {
        match self {
            Colour::White => "white",
            Colour::Cyan => "cyan",
            Colour::Yellow => "yellow",
            Colour::Pink => "pink",
            Colour::Green => "green",
            Colour::Red => "red",
        }
    }

    pub fn parse(s: &str) -> Option<Colour> {
        Colour::ALL.into_iter().find(|c| c.name() == s.trim())
    }

    pub fn ink(self) -> Color32 {
        match self {
            Colour::White => Color32::WHITE,
            Colour::Cyan => Color32::from_rgb(0x22, 0xe5, 0xff),
            Colour::Yellow => Color32::from_rgb(0xff, 0xd2, 0x3f),
            Colour::Pink => Color32::from_rgb(0xff, 0x5f, 0xd2),
            Colour::Green => Color32::from_rgb(0x4d, 0xff, 0x6a),
            Colour::Red => Color32::from_rgb(0xff, 0x4a, 0x4a),
        }
    }
}

/// How the crosshairs look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sights {
    pub on: bool,
    /// Percent of the usual size.
    pub size: u16,
    /// Player 1's and player 2's.
    pub colours: [Colour; 2],
}

impl Default for Sights {
    fn default() -> Sights {
        Sights { on: true, size: 100, colours: [Colour::White; 2] }
    }
}

impl Sights {
    /// Which of `aimed` (each a place and its player) are drawn, and whether
    /// the player's number is said beside it. `players`: how many are set for
    /// the game, if they are: a gun whose crosshair the game draws then gets
    /// no second one, and two are numbered, whichever of them shows yet.
    pub fn shown<T>(&self, aimed: Vec<(T, usize)>, guns: &[Gun], players: Option<usize>) -> Vec<(T, (usize, bool))> {
        if !self.on {
            return Vec::new();
        }
        let ours = |p: usize| players.is_none() || !guns.get(p).is_some_and(|g| g.own_sight);
        let numbered = players.is_some_and(|n| n >= 2);
        aimed.into_iter().filter(|(_, p)| ours(*p)).map(|(at, p)| (at, (p, numbered))).collect()
    }

    /// `player`'s (0 for the first) crosshair at `at`, points. With two guns
    /// the player's number stands beside it (`numbered`), kept within
    /// `inside`; the painter's clip keeps the rest there.
    pub fn paint(&self, painter: &Painter, at: Pos2, player: usize, numbered: bool, inside: Option<Rect>) {
        let k = f32::from(self.size) / 100.0;
        let ink = self.colours[player.min(1)].ink();
        for (w, c) in [(4.0, Color32::BLACK), (2.0, ink)] {
            let stroke = Stroke::new(w * k, c);
            painter.circle_stroke(at, 10.0 * k, stroke);
            for d in [vec2(k, 0.0), vec2(0.0, k)] {
                painter.line_segment([at - d * 16.0, at - d * 5.0], stroke);
                painter.line_segment([at + d * 5.0, at + d * 16.0], stroke);
            }
        }
        if !numbered {
            return;
        }
        let (at, text) = (self.number_at(at, inside), (player + 1).to_string());
        let font = FontId::proportional(18.0);
        for d in [vec2(-1.5, 0.0), vec2(1.5, 0.0), vec2(0.0, -1.5), vec2(0.0, 1.5)] {
            painter.text(at + d, Align2::CENTER_CENTER, &text, font.clone(), Color32::BLACK);
        }
        painter.text(at, Align2::CENTER_CENTER, text, font, ink);
    }

    /// Where the player's number stands: below and right of the crosshair,
    /// or on the other side of an edge of `inside` it would cross.
    fn number_at(&self, at: Pos2, inside: Option<Rect>) -> Pos2 {
        // (How far the outlined digit reaches from its middle.)
        let half = vec2(7.0, 12.0);
        let mut off = Vec2::splat(14.0 * (f32::from(self.size) / 100.0).max(1.0));
        if let Some(r) = inside {
            if at.x + off.x + half.x > r.right() {
                off.x = -off.x;
            }
            if at.y + off.y + half.y > r.bottom() {
                off.y = -off.y;
            }
        }
        at + off
    }

    /// Both players', as a sample in `r`, at the size they have in a game.
    pub fn sample(&self, painter: &Painter, r: Rect) {
        let painter = painter.with_clip_rect(r.intersect(painter.clip_rect()));
        for (player, x) in [(0, 0.3), (1, 0.7)] {
            let at = pos2(r.left() + r.width() * x, r.center().y);
            self.paint(&painter, at, player, true, Some(r));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the gun border on, a crosshair at any edge paints nothing outside
    /// the picture and its number stays inside, at every size.
    #[test]
    fn a_crosshair_at_the_edge_stays_in_the_picture() {
        let picture = Rect::from_min_max(pos2(50.0, 50.0), pos2(750.0, 550.0));
        let corners =
            [picture.left_top(), picture.right_top(), picture.left_bottom(), picture.right_bottom(), picture.center()];
        for (size, at) in [75, 100, 300].into_iter().flat_map(|s| corners.map(|c| (s, c))) {
            let sights = Sights { size, ..Sights::default() };
            let number = sights.number_at(at, Some(picture));
            assert!(picture.contains(number), "{size}% {at:?}: {number:?}");
        }
        let usual = Sights::default().number_at(picture.right_bottom(), None);
        assert_eq!(usual, picture.right_bottom() + vec2(14.0, 14.0));
    }

    /// Each player's is in its own colour and as large as set.
    #[test]
    fn each_player_has_a_colour_and_both_the_size() {
        let sights = Sights { size: 200, colours: [Colour::Cyan, Colour::Pink], ..Sights::default() };
        let ctx = egui::Context::default();
        for (player, colour) in [(0, Colour::Cyan), (1, Colour::Pink)] {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                sights.paint(ui.painter(), pos2(200.0, 200.0), player, false, None);
            });
            out.textures_delta.clear();
            let rings: Vec<_> = out
                .shapes
                .iter()
                .filter_map(
                    |s| if let egui::Shape::Circle(c) = &s.shape { Some((c.radius, c.stroke.color)) } else { None },
                )
                .collect();
            assert_eq!(rings, [(20.0, Color32::BLACK), (20.0, colour.ink())]);
        }
    }

    /// Off, none are drawn; a game's own replace ours once players are set,
    /// gun by gun; two players are numbered.
    #[test]
    fn a_crosshair_shows_where_it_is_wanted() {
        let both = || vec![('a', 0), ('b', 1)];
        let on = Sights::default();
        let guns = |id: &str| romset::games::find(id).unwrap().controls.guns;
        for id in ["hotd", "bel"] {
            assert!(Sights { on: false, ..on }.shown(both(), guns(id), None).is_empty());
            assert_eq!(on.shown(vec![('a', 0)], guns(id), None), [('a', (0, false))], "{id}");
        }
        assert_eq!(on.shown(vec![('a', 0)], guns("hotd"), Some(1)), [('a', (0, false))]);
        assert_eq!(on.shown(both(), guns("hotd"), Some(2)), [('a', (0, true)), ('b', (1, true))]);
        assert!(on.shown(both(), guns("bel"), Some(2)).is_empty());
        let mixed = [guns("bel")[0], guns("hotd")[1]];
        assert_eq!(on.shown(both(), &mixed, Some(2)), [('b', (1, true))]);
    }

    /// Unset, it is drawn as it always was.
    #[test]
    fn the_usual_crosshair_is_the_old_one() {
        let ctx = egui::Context::default();
        let at = pos2(200.0, 200.0);
        let mut out = ctx.run_ui(Default::default(), |ui| Sights::default().paint(ui.painter(), at, 0, false, None));
        out.textures_delta.clear();
        let mut want = Vec::new();
        for (w, c) in [(4.0, Color32::BLACK), (2.0, Color32::WHITE)] {
            let stroke = Stroke::new(w, c);
            want.push(egui::Shape::circle_stroke(at, 10.0, stroke));
            for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
                want.push(egui::Shape::line_segment([at - d * 16.0, at - d * 5.0], stroke));
                want.push(egui::Shape::line_segment([at + d * 5.0, at + d * 16.0], stroke));
            }
        }
        let drawn: Vec<_> = out.shapes.into_iter().map(|s| s.shape).collect();
        assert_eq!(drawn, want);
    }

    #[test]
    fn every_colour_is_read_back() {
        assert!(Colour::ALL.into_iter().all(|c| Colour::parse(c.name()) == Some(c)));
        assert_eq!(Colour::parse("mauve"), None);
    }
}
