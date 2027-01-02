//! Starting a game from the launcher and coming back to it (docs/play.md,
//! "Starting a game"). Pictures only: the game runs from the first frame, its
//! sound and its input are untouched, and nothing here is in a recording.

use crate::kit::cover::Art;
use crate::kit::motion::{Pace, Value};
use egui::{Rect, TextureHandle};

/// The longest a game stays covered, however little it has shown: unless its
/// first picture is measured to come later ([`limit`]).
pub const LIMIT: f64 = 20.0;
/// The boards' frames a second (Model 2's and Model 3's alike).
const BOARD_HZ: f64 = 57.524;
/// What a game whose first picture comes past [`LIMIT`] is given beyond it: a
/// start that runs a little slow (the JIT's first session) still lifts at the
/// picture, and one that never comes is still uncovered in the end.
const PAST_LIMIT: f64 = 5.0;

/// How long a start waiting for frame `wait` stays covered at most: [`LIMIT`],
/// or the time of its first picture and [`PAST_LIMIT`] for a game whose first
/// picture comes later. One rule for both boards, from the same per-set datum
/// as the wait itself (`romset::games::first_picture`): `getbass` and `bassdx`
/// spend some 23 seconds on their I/O board's checks and `MACHINE INITIALIZE`
/// before their warning notice (docs/games/bass.md), and the cover lifted on
/// that text when it gave up at 20 seconds (the owner's call, 2026-12-31:
/// keep it up to their first picture).
pub fn limit(wait: Option<u64>) -> f64 {
    match wait {
        Some(at) if at != u64::MAX => LIMIT.max(at as f64 / BOARD_HZ + PAST_LIMIT),
        _ => LIMIT,
    }
}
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

/// The frame a start waits for under its cover, either board's (a Model 2 game's,
/// `Play::start_pending`; a Model 3 set's, `Play::start_m3_with`): the set's first
/// picture (`romset::games::first_picture`, its title's for a version without its own)
/// for a start from power-on with the start-up covered; None, nothing to wait for (a
/// state loaded, the screens shown, or a set not yet measured), and the cover only
/// grows and fades.
pub fn wait(id: &str, parent: Option<&str>, power_on: bool, setting: Setting) -> Option<u64> {
    let first = romset::games::first_picture::first_picture(id, parent);
    first.filter(|_| power_on && setting == Setting::Covered)
}

/// A click, a touch or Enter: it lifts a held start, and goes no further (either board's
/// window, `Play::window_event`).
pub fn lifts(event: &winit::event::WindowEvent) -> bool {
    use winit::event::{ElementState, WindowEvent};
    use winit::keyboard::{KeyCode, PhysicalKey};
    match event {
        WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
        WindowEvent::Touch(t) => t.phase == winit::event::TouchPhase::Started,
        WindowEvent::KeyboardInput { event, .. } => {
            let enter = matches!(event.physical_key, PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter));
            enter && event.state == ElementState::Pressed && !event.repeat
        }
        _ => false,
    }
}

/// A or Start lifting a held start, and kept from the game until let go: one rule for
/// both boards' pads (the Model 2 player's `pad_event`; a Model 3 set reads its own pads,
/// `m3::Session::pad`, and tells the player of a lift).
#[derive(Debug, Default)]
pub struct Lift {
    kept: Vec<gilrs::Button>,
}

/// What a pad's event is to a held start ([`Lift::event`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// It lifts the start: keep the button from the game in every gate, and go no further.
    Lifts(gilrs::Button),
    /// A button that lifted one is let go: the game may have it again.
    LetGo(gilrs::Button),
    /// Nothing to the start.
    Other,
}

impl Lift {
    /// `ev` with a start `held` (`Cover::held`, and nothing over the game).
    pub fn event(&mut self, ev: crate::pad::Event, held: bool) -> Press {
        use crate::pad::Event;
        use gilrs::Button;
        match ev {
            Event::Released(b) => match self.kept.iter().position(|k| *k == b) {
                Some(i) => {
                    self.kept.swap_remove(i);
                    Press::LetGo(b)
                }
                None => Press::Other,
            },
            Event::Pressed(b @ (Button::South | Button::Start)) if held => {
                self.kept.push(b);
                Press::Lifts(b)
            }
            _ => Press::Other,
        }
    }
}

/// The picture of a game starting: it grows to the screen, is held under
/// "Starting NAME" while the board starts up, and fades to the game.
#[derive(Debug)]
pub struct Cover {
    began: f64,
    /// The frame to wait for; None: there is no start-up to cover.
    wait: Option<u64>,
    /// The longest it stays up ([`limit`] of `wait`).
    limit: f64,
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
            limit: limit(wait),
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
        self.limit = limit(wait);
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
        let shown = self.wait.is_none_or(|at| frames >= at) || now - self.began >= self.limit;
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

    /// A first picture past the 20 seconds (`getbass` and `bassdx`, after
    /// `MACHINE INITIALIZE`) keeps the cover up to it, and a while more.
    #[test]
    fn a_first_picture_past_the_limit_is_waited_for() {
        assert_eq!((limit(None), limit(Some(345)), limit(Some(u64::MAX))), (LIMIT, LIMIT, LIMIT));
        for set in ["getbass", "bassdx"] {
            let at = wait(set, Some("bass"), true, Setting::Covered).unwrap();
            let secs = at as f64 / BOARD_HZ;
            assert!(secs > LIMIT, "{set}: past the limit");
            let mut c = Cover::press(0.0, false);
            c.loaded(Some(at));
            let _ = c.at(0.0, 0, false);
            let before = (secs * BOARD_HZ) as u64 - 30;
            assert!(c.at(LIMIT + 0.5, before - 60, false).is_some_and(|l| l.veil == 1.0) && c.held(), "{set}");
            assert!(c.at(secs - 0.1, before, false).is_some_and(|l| l.veil == 1.0) && c.held(), "{set}");
            assert!(c.at(secs, at, false).is_some() && !c.held(), "{set}: lifting at its picture");
            // A picture that never comes: uncovered in the end all the same.
            let mut c = Cover::press(0.0, false);
            c.loaded(Some(at));
            let _ = c.at(0.0, 0, false);
            assert!(c.at(secs + PAST_LIMIT - 0.1, 0, false).is_some() && c.held());
            let _ = c.at(secs + PAST_LIMIT, 0, false);
            assert_eq!(c.at(secs + PAST_LIMIT + 0.5, 0, false), None);
        }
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

    /// Both boards by one rule: every game listed by default (every Model 2 game, every
    /// ready Model 3 set, a version by its title's figure) waits under its cover for its
    /// first picture from power-on, and lifts there; Start-up screens Shown, or a state
    /// loaded, has nothing to wait for.
    #[test]
    fn every_game_listed_is_held_until_its_first_picture_on_either_board() {
        let model2 = romset::games::ALL.iter().map(|g| romset::catalogue::Entry::model2(g));
        let model3 = romset::games::model3::SETS.iter().copied().filter(|e| e.ready);
        for e in model2.chain(model3) {
            let at =
                wait(e.id, e.parent, true, Setting::Covered).unwrap_or_else(|| panic!("{}: no first picture", e.id));
            assert_eq!(wait(e.id, e.parent, true, Setting::Shown), None, "{}", e.id);
            assert_eq!(wait(e.id, e.parent, false, Setting::Covered), None, "{}: a state loaded", e.id);
            // From the launcher's press, then the load: held to the frame, then lifted.
            let mut c = Cover::press(0.0, false);
            c.loaded(Some(at));
            let _ = c.at(0.0, 0, false);
            assert!(c.at(1.0, at - 1, false).is_some_and(|l| l.veil == 1.0) && c.held(), "{}", e.id);
            assert!(c.at(1.1, at, false).is_some() && !c.held(), "{}: lifting at frame {at}", e.id);
            assert_eq!(c.at(1.6, at + 30, false), None, "{}", e.id);
        }
        // A Model 3 version waits as its title does, unless found to differ.
        assert_eq!(wait("vf3c", Some("vf3a"), true, Setting::Covered), Some(270));
        assert_eq!(wait("scudj", Some("scud"), true, Setting::Covered), Some(225));
    }

    #[test]
    fn a_or_start_lifts_a_held_start_and_is_kept_until_let_go() {
        use crate::pad::Event::{Pressed, Released};
        use gilrs::Button;
        let mut lift = Lift::default();
        for b in [Button::South, Button::Start] {
            assert_eq!(lift.event(Pressed(b), true), Press::Lifts(b));
            assert_eq!(lift.event(Released(b), false), Press::LetGo(b));
            assert_eq!(lift.event(Released(b), false), Press::Other, "let go once");
        }
        // Another button, or nothing held: the game's.
        assert_eq!(lift.event(Pressed(Button::East), true), Press::Other);
        assert_eq!(lift.event(Pressed(Button::South), false), Press::Other);
        assert_eq!(lift.event(Released(Button::South), false), Press::Other);
    }

    #[test]
    fn a_click_lifts_a_held_start_and_letting_go_does_not() {
        use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
        let click = |state| WindowEvent::MouseInput { device_id: DeviceId::dummy(), state, button: MouseButton::Left };
        assert!(lifts(&click(ElementState::Pressed)));
        assert!(!lifts(&click(ElementState::Released)));
        assert!(!lifts(&WindowEvent::Focused(true)));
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
