//! The first look's side of the player: which game is behind it, that game's
//! bezel, and whether the screen shapes draw differently in this window. The
//! questions themselves are `pages::first_look`.

use crate::bezel_frame::{self, Frame};
use crate::controls::PadStyle;
use crate::pages::first_look::{Choices, FirstLook, Out, SHAPES};
use crate::settings::{Aspect, GameSettings, Settings, FIRST_LOOK_TOLD};
use romset::PadButton;
use std::sync::mpsc;

/// The games worth looking at, best first; else the first there is.
const PREFERRED: [&str; 4] = ["topskatr", "vf2", "daytona", "srallyc"];

/// A display faster than this many Hz may have variable refresh.
const PLAIN_HZ: f64 = 62.0;

pub fn fast(hz: Option<f64>) -> bool {
    hz.is_some_and(|hz| hz > PLAIN_HZ)
}

/// What a direct start says, once, on a new install.
pub fn told() -> String {
    let style = crate::controls::pad_in_use();
    let [start, select] = match style {
        PadStyle::Offset => ["Start", "Select"],
        PadStyle::SideBySide => [style.name(PadButton::Start), style.name(PadButton::Select)],
    };
    format!("Picture, bezel and screen shape: Settings, Picture, in the menu (Esc, or {start} and {select} together).")
}

/// What this start owes a new install: (the questions, the notice). `direct`:
/// it was started into a game or a linked session, which is never stopped to
/// ask; `attended`: somebody is there.
pub fn owed(settings: &Settings, attended: bool, direct: bool) -> (bool, bool) {
    let due = attended && settings.first_look_due();
    let told = settings.first_look.as_deref() == Some(FIRST_LOOK_TOLD);
    (due && !direct, due && direct && !told)
}

/// Keep what the first look ended with: the choices as every game's, nothing
/// after a skip.
pub fn finish(settings: &mut Settings, out: Out) {
    if let Out::Finish { choices, shape } = out {
        let mut values = settings.system_for("");
        choices.put(&mut values, shape);
        settings.edit_system(&values);
        // (No and Not sure leave it as it is, which is off on a new install.)
        if choices.vrr == Some(true) && !settings.vrr {
            settings.vrr = true;
            settings.save();
        }
    }
}

/// The game to show behind the questions, of `games`, leaving out those whose
/// preview `failed`.
pub fn preview_game(games: &[&'static romset::Game], failed: impl Fn(&str) -> bool) -> Option<&'static romset::Game> {
    let ready = || games.iter().copied().filter(|g| !failed(g.id));
    let preferred = PREFERRED.iter().find_map(|p| ready().find(|g| g.id == *p || g.parent == Some(*p)));
    preferred.or_else(|| ready().next())
}

/// The games to choose from, by title: one of each, `on` (the one shown) or else
/// the title's main version.
pub fn choices(
    games: &[&'static romset::Game],
    on: Option<&romset::Game>,
    failed: impl Fn(&str) -> bool,
) -> Vec<&'static romset::Game> {
    let mut games: Vec<_> = games.iter().copied().filter(|g| !failed(g.id)).collect();
    games.sort_by_key(|g| (g.title, Some(g.id) != on.map(|o| o.id), g.parent.is_some()));
    games.dedup_by_key(|g| g.title);
    games
}

/// Whether the three screen shapes draw different pictures in a `w` x `h`
/// window with `frame` as the game's bezel and `values` otherwise: laid out
/// as the game's frames are (`Surround::frame_plan`).
pub fn shapes_differ(frame: Option<&Frame>, values: &GameSettings, w: u32, h: u32) -> bool {
    let window = w as f32 / h.max(1) as f32;
    let drawn = SHAPES.map(|shape| {
        let asked = shape.picture(window, crate::ASPECTS.0, crate::ASPECTS.1);
        let used = frame.filter(|_| values.bezel);
        let framed = used.and_then(|f| {
            let mode = values.surround_for(!f.sidecar.spec.layers.is_empty());
            let solve = shape == Aspect::Fit;
            let plan = f.plan_sized(values.bezel_wide, asked, solve, (w, h), mode, values.bezel_fill)?;
            Some((f.picture(plan, w, h), plan.aspect))
        });
        match framed {
            Some((rect, aspect)) => (Some(rect), aspect),
            None => (None, asked),
        }
    });
    drawn.windows(2).any(|p| {
        let ((a, x), (b, y)) = (p[0], p[1]);
        let moved = match (a, b) {
            (Some(a), Some(b)) => a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > 1),
            (a, b) => a.is_some() != b.is_some(),
        };
        // (A hundredth of a shape is no other picture.)
        moved || (x - y).abs() > 0.01
    })
}

pub struct Walk {
    pub page: FirstLook,
    /// None: nothing can be previewed, and the questions stand on the
    /// launcher's background.
    pub game: Option<&'static romset::Game>,
    frame: Option<Frame>,
    looking: Option<mpsc::Receiver<Option<Frame>>>,
}

impl Walk {
    /// Over `game`, starting on `values` (every game's).
    pub fn new(game: Option<&'static romset::Game>, values: &GameSettings) -> Walk {
        let mut walk = Walk { page: FirstLook::new(Choices::of(values)), game: None, frame: None, looking: None };
        walk.show(game, values);
        walk
    }

    /// Show `game` instead: its bezel is read on a thread.
    pub fn show(&mut self, game: Option<&'static romset::Game>, values: &GameSettings) {
        self.game = game;
        (self.frame, self.looking) = (None, None);
        let Some(game) = game else { return };
        let (tx, rx) = mpsc::channel();
        let (dir, pick) = (bezel_frame::dir(), values.bezel_frame.clone());
        std::thread::spawn(move || {
            let _ = tx.send(bezel_frame::lookup(&dir, &romset::scopes::GameKey::of(game), &pick));
        });
        self.looking = Some(rx);
    }

    /// [`shapes_differ`] with the game's bezel as far as it has been read and
    /// the choices made so far over `values`.
    pub fn shapes(&mut self, values: &GameSettings, w: u32, h: u32) -> bool {
        if let Some(done) = self.looking.as_ref().map(mpsc::Receiver::try_recv) {
            if !matches!(done, Err(mpsc::TryRecvError::Empty)) {
                (self.frame, self.looking) = (done.ok().flatten(), None);
            }
        }
        let mut values = values.clone();
        self.page.choices.put(&mut values, true);
        shapes_differ(self.frame.as_ref(), &values, w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str) -> &'static romset::Game {
        romset::games::find(id).unwrap()
    }

    #[test]
    fn the_preview_is_a_preferred_game_else_the_first() {
        let games = [game("hotd"), game("daytona"), game("vf2")];
        assert_eq!(preview_game(&games, |_| false).unwrap().id, "vf2");
        assert_eq!(preview_game(&games, |id| id == "vf2").unwrap().id, "daytona");
        assert_eq!(preview_game(&games[..1], |_| false).unwrap().id, "hotd");
        assert!(preview_game(&games, |_| true).is_none());
        assert!(preview_game(&[], |_| false).is_none());
    }

    #[test]
    fn only_a_display_faster_than_60_hz_is_asked_about() {
        assert_eq!(
            [None, Some(59.94), Some(60.0), Some(75.0), Some(120.0)].map(fast),
            [false, false, false, true, true]
        );
    }

    #[test]
    fn a_title_is_listed_once() {
        let games = ["vf2", "topskatru", "topskatr", "daytona"].map(game);
        let ids = |on: Option<&romset::Game>, no: &str| -> Vec<&str> {
            choices(&games, on, |id| id == no).iter().map(|g| g.id).collect()
        };
        assert_eq!(ids(None, ""), ["daytona", "topskatr", "vf2"]);
        assert_eq!(ids(Some(game("topskatru")), ""), ["daytona", "topskatru", "vf2"]);
        assert_eq!(ids(None, "topskatr"), ["daytona", "topskatru", "vf2"]);
    }

    #[test]
    fn without_a_bezel_the_shapes_differ_only_in_wide_windows() {
        let v = GameSettings::default();
        for (w, h, want) in [(1280, 960, false), (1024, 768, false), (1920, 1080, true), (2560, 1080, true)] {
            assert_eq!(shapes_differ(None, &v, w, h), want, "{w}x{h}");
        }
        // (A window taller than 4:3 draws 4:3 whatever is asked.)
        assert!(!shapes_differ(None, &v, 800, 900));
    }

    /// A frame read from a file as the player's own would be: 1920x1080 with a
    /// 4:3 hole, so nothing about it can widen.
    fn made(sidecar: &str) -> Frame {
        let d = std::env::temp_dir().join(format!("remodel-walk-{}-{}", sidecar.len(), std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut px = vec![255u8; 1920 * 1080 * 4];
        for y in 0..1080 {
            for x in 240..1680 {
                px[(y * 1920 + x) * 4 + 3] = 0;
            }
        }
        std::fs::write(d.join("daytona.png"), png::encode_rgba(1920, 1080, &px)).unwrap();
        std::fs::write(d.join("daytona.txt"), sidecar).unwrap();
        let key = romset::scopes::GameKey::of(game("daytona"));
        let f = bezel_frame::lookup(&d, &key, "daytona.png").unwrap();
        std::fs::remove_dir_all(d).unwrap();
        f
    }

    #[test]
    fn a_bezel_that_cannot_widen_draws_one_picture_in_a_wide_window() {
        let frame = made("");
        let mut v = GameSettings::default();
        assert!(!shapes_differ(Some(&frame), &v, 1920, 1080));
        // Off, the shapes show again.
        v.bezel = false;
        assert!(shapes_differ(Some(&frame), &v, 1920, 1080));
        v.bezel = true;
        assert!(!shapes_differ(Some(&frame), &v, 1280, 960));
    }
}
