//! Starting a game from the launcher and coming back to it (docs/play.md,
//! "Starting a game"). Pictures only: the game runs from the first frame, its
//! sound and its input are untouched, and nothing here is in a recording.

use crate::kit::cover::Art;
use crate::kit::motion::{Pace, Value};
use egui::{Rect, TextureHandle};

/// The longest a game stays covered, however little it has shown.
pub const LIMIT: f64 = 20.0;
/// From here a held start shows that it is going on.
const SLOW: f64 = 4.0;

/// Whether a start from power-on covers the board's own screens
/// (`startup = covered|shown`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Setting {
    #[default]
    Covered,
    Shown,
}

impl Setting {
    pub const ALL: [Setting; 2] = [Setting::Covered, Setting::Shown];

    pub fn label(self) -> &'static str {
        match self {
            Setting::Covered => "Covered",
            Setting::Shown => "Shown",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Setting::Covered => "covered",
            Setting::Shown => "shown",
        }
    }

    pub fn parse(s: &str) -> Option<Setting> {
        Setting::ALL.into_iter().find(|c| c.name() == s)
    }
}

/// The picture of a game starting: it grows to the screen, is held under
/// "Starting NAME" while the board starts up, and fades to the game.
#[derive(Debug)]
pub struct Cover {
    began: f64,
    /// The frame to wait for; None: there is no start-up to cover.
    wait: Option<u64>,
    grow: Value,
    veil: Value,
    lift: Value,
    words: Value,
    lifting: bool,
    /// It answered a press in the launcher: its picture has come to rest.
    rests: bool,
}

/// The cover at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// How far the picture has grown, 0 to 1.
    pub grow: f32,
    /// How much of the game is hidden.
    pub veil: f32,
    /// The picture's own strength.
    pub art: f32,
    /// "Starting NAME".
    pub words: f32,
    /// How much of the wait is over, once it is a long one.
    pub line: Option<f32>,
}

impl Cover {
    pub fn new(now: f64, wait: Option<u64>, reduced: bool) -> Cover {
        let mut grow = Value::at_rest(0.0);
        grow.travel(1.0, Pace::Launch, now, reduced);
        let mut veil = Value::at_rest(0.0);
        veil.fade(1.0, Pace::Shift, now, reduced);
        Cover {
            began: now,
            wait,
            grow,
            veil,
            lift: Value::at_rest(1.0),
            words: Value::at_rest(0.0),
            lifting: false,
            rests: false,
        }
    }

    /// The answer to the press, before anything is loaded: grown quickly and
    /// held under its name. [`Cover::loaded`] says what follows.
    pub fn press(now: f64, reduced: bool) -> Cover {
        let mut cover = Cover::new(now, Some(u64::MAX), reduced);
        cover.grow = Value::at_rest(0.0);
        cover.grow.travel(1.0, Pace::Shift, now, reduced);
        cover.words.fade(1.0, Pace::Shift, now, reduced);
        cover.rests = true;
        cover
    }

    /// The picture is up: the load may hold the screen still.
    pub fn grown(&self, now: f64) -> bool {
        !self.grow.moving(now)
    }

    /// The game is loaded: the frame to wait for, or none to wait for.
    pub fn loaded(&mut self, wait: Option<u64>) {
        self.wait = wait;
    }

    /// It is a start from power-on, with a board to cover.
    pub fn holds_back(&self) -> bool {
        self.wait.is_some()
    }

    /// The picture stands clear of its words, and goes from there: a start
    /// that is held, or one that has shown it there already.
    pub fn rests(&self) -> bool {
        self.rests || self.holds_back()
    }

    /// It holds the game back for the board's start-up: a press may lift it.
    pub fn held(&self) -> bool {
        self.wait.is_some() && !self.lifting
    }

    /// Lift it now.
    pub fn skip(&mut self, now: f64, reduced: bool) {
        self.lifting = true;
        self.lift.fade(0.0, Pace::Move, now, reduced);
    }

    /// How long it has been up.
    pub fn age(&self, now: f64) -> f64 {
        now - self.began
    }

    /// The cover at `now`, the game `frames` in; None once it is gone.
    pub fn at(&mut self, now: f64, frames: u64, reduced: bool) -> Option<Look> {
        let grown = !self.grow.moving(now);
        let shown = self.wait.is_none_or(|at| frames >= at) || now - self.began >= LIMIT;
        if !self.lifting && grown && shown {
            self.lifting = true;
            self.lift.fade(0.0, Pace::Scene, now, reduced);
        } else if !self.lifting && grown && self.words.target() == 0.0 {
            self.words.fade(1.0, Pace::Shift, now, reduced);
        }
        let lift = self.lift.get(now);
        if self.lifting && !self.lift.moving(now) {
            return None;
        }
        let line = self.wait.filter(|_| now - self.began >= SLOW && !self.lifting);
        Some(Look {
            grow: self.grow.get(now),
            veil: self.veil.get(now) * lift,
            art: lift,
            words: self.words.get(now) * lift,
            line: line.map(|at| (frames as f32 / at.max(1) as f32).min(1.0)),
        })
    }
}

/// Coming back: the game's last picture shrinks to where it came from.
#[derive(Debug)]
pub struct Back {
    began: f64,
    part: Value,
}

impl Back {
    pub fn new(now: f64, reduced: bool) -> Back {
        let mut part = Value::at_rest(0.0);
        part.fade(1.0, Pace::Scene, now, reduced);
        Back { began: now, part }
    }

    /// (how far it has shrunk, its strength, the dark around it); None when
    /// done. Reduced motion only fades.
    pub fn at(&self, now: f64, reduced: bool) -> Option<(f32, f32, f32)> {
        if now > self.began && !self.part.moving(now) {
            return None;
        }
        let t = self.part.get(now);
        let shrunk = if reduced { 0.0 } else { t };
        let art = if reduced { 1.0 - t } else { 1.0 - ((t - 0.7) / 0.3).clamp(0.0, 1.0) };
        Some((shrunk, art, 1.0 - t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_is_held_until_the_games_first_picture() {
        let mut c = Cover::new(10.0, Some(300), false);
        let l = c.at(10.0, 0, false).unwrap();
        assert_eq!((l.grow, l.veil, l.words), (0.0, 0.0, 0.0));
        let _ = c.at(10.7, 40, false).unwrap();
        let l = c.at(11.5, 90, false).unwrap();
        assert_eq!((l.grow, l.veil, l.words), (1.0, 1.0, 1.0));
        assert_eq!((l.art, l.line), (1.0, None));
        // The frame arrives: a fade, then nothing.
        assert!(c.at(15.0, 300, false).is_some());
        assert!(c.at(15.2, 312, false).unwrap().veil < 1.0);
        assert_eq!(c.at(15.5, 330, false), None);
    }

    #[test]
    fn a_long_start_says_how_far_it_is_and_can_be_lifted() {
        let mut c = Cover::new(0.0, Some(700), false);
        assert!(c.held());
        let _ = c.at(1.0, 60, false);
        assert_eq!(c.at(3.9, 220, false).unwrap().line, None);
        assert_eq!(c.at(4.5, 350, false).unwrap().line, Some(0.5));
        c.skip(5.0, false);
        assert!(!c.held());
        assert_eq!(c.at(5.2, 390, false), None);
        // A start with nothing to wait for takes no press.
        assert!(!Cover::new(0.0, None, false).held());
    }

    #[test]
    fn a_game_that_never_shows_a_picture_is_uncovered_in_the_end() {
        let mut c = Cover::new(0.0, Some(u64::MAX), false);
        let _ = c.at(1.0, 0, false);
        assert!(c.at(LIMIT - 0.1, 0, false).is_some());
        let _ = c.at(LIMIT, 0, false);
        assert_eq!(c.at(LIMIT + 0.5, 0, false), None);
    }

    #[test]
    fn a_press_is_answered_before_the_load_and_the_cover_goes_on_after_it() {
        let mut c = Cover::press(0.0, false);
        assert!(!c.grown(0.0));
        let _ = c.at(0.0, 0, false);
        let l = c.at(0.25, 0, false).unwrap();
        assert!(c.grown(0.25));
        assert_eq!((l.grow, l.veil, l.words), (1.0, 1.0, 1.0));
        // A long load, then nothing to wait for: it fades, it does not cut.
        c.loaded(None);
        assert!(c.rests() && !c.holds_back(), "the picture stays where it is");
        assert!(c.at(3.0, 1, false).is_some_and(|l| l.veil > 0.9));
        assert!(c.at(3.2, 8, false).is_some_and(|l| l.veil < 1.0 && l.veil > 0.0));
        assert_eq!(c.at(3.5, 20, false), None);
        assert!(Cover::press(0.0, true).grown(0.0), "reduced motion: there at once");
    }

    #[test]
    fn with_no_start_up_it_only_grows_and_fades() {
        let mut c = Cover::new(0.0, None, false);
        assert_eq!(c.at(0.3, 5, false).unwrap().words, 0.0);
        assert_eq!(c.at(0.7, 30, false).unwrap().words, 0.0);
        assert_eq!(c.at(1.2, 60, false), None);
        // A picture that is there before it has grown: no words either.
        let mut c = Cover::new(0.0, Some(3), false);
        assert_eq!(c.at(0.7, 30, false).unwrap().words, 0.0);
    }

    #[test]
    fn coming_back_shrinks_and_reduced_motion_only_fades() {
        let b = Back::new(0.0, false);
        assert_eq!(b.at(0.0, false), Some((0.0, 1.0, 1.0)));
        let (shrunk, art, dark) = b.at(0.2, false).unwrap();
        assert!(shrunk > 0.5 && art > 0.0 && dark < 0.5);
        assert_eq!(b.at(0.5, false), None);
        let b = Back::new(0.0, true);
        assert_eq!(b.at(0.05, true).unwrap().0, 0.0);
        assert_eq!(b.at(0.1, true), None);
    }
}

/// A picture of a game, and what keeps its texture alive.
#[derive(Clone)]
pub struct Picture {
    pub art: Art,
    #[allow(dead_code)] // (Held, not read: dropping it frees the texture.)
    pub keep: Option<TextureHandle>,
}

/// A start in progress.
pub struct Starting {
    pub cover: Cover,
    pub words: String,
    /// Where it grows from, and what grows.
    pub from: Rect,
    pub picture: Option<Picture>,
    /// The game's kind: the horizon's colour.
    pub kind: romset::Kind,
}

/// A return in progress: the game's last picture, from where the game was.
pub struct Returning {
    pub back: Back,
    pub from: Rect,
    pub picture: Picture,
}

/// Where the launcher shows the chosen game: what a start grows from.
pub struct Shown {
    pub set: &'static str,
    pub rect: Rect,
    pub picture: Option<Picture>,
}
