//! The first look: on a new install, on the way into the launcher, what
//! reModel adds to the games, and up to four questions over the player's own game at full window size: which picture,
//! whether to have a bezel, which screen shape and, on a fast display, whether
//! it is a G-Sync or FreeSync one. Choices are previews until
//! the end; skipping changes nothing (docs/play.md, "First look"). The kit
//! draws it (step by step, over a picture); the caller draws the game and
//! works out whether the shapes differ here.

use crate::kit::spec::*;
use crate::kit::{Event, Input, Kit, Press, Value};
use crate::launcher::Nav;
use crate::settings::{Aspect, GameSettings};

/// The game's picture in the kit.
const PICTURE: u64 = 1100;
pub const SHAPES: [Aspect; 3] = [Aspect::Four3, Aspect::Wide169, Aspect::Fit];
const LATER: &str = "You can change this later in Settings, Picture.";
const LATER_DISPLAY: &str = "You can change this later in Settings, Display.";
/// What the display may be: not known, no variable refresh, or some.
const DISPLAYS: [Option<bool>; 3] = [None, Some(false), Some(true)];

/// What is chosen so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choices {
    /// The CRT screen filter ("Arcade monitor"), else the clean picture.
    pub arcade: bool,
    pub bezel: bool,
    pub shape: Aspect,
    /// The display is a G-Sync or FreeSync one; None: not known, or not asked.
    pub vrr: Option<bool>,
}

impl Choices {
    /// As `values` have them: the first choices stand on the settings, which
    /// on a new install are clean, bezel on and Fill the screen.
    pub fn of(values: &GameSettings) -> Choices {
        Choices {
            arcade: values.shader == gpu::Filter::ArcadeCrt,
            bezel: values.bezel,
            shape: values.aspect,
            vrr: None,
        }
    }

    /// Put them into `values`. `shape`: the shape was asked.
    pub fn put(&self, values: &mut GameSettings, shape: bool) {
        // (A filter the walk doesn't offer stays unless one of its two was
        // chosen over it, and so does a picture style.)
        if self.arcade != (values.shader == gpu::Filter::ArcadeCrt) {
            values.shader = if self.arcade { gpu::Filter::ArcadeCrt } else { gpu::Filter::Off };
        }
        values.bezel = self.bezel;
        if shape {
            values.aspect = self.shape;
        }
    }
}

/// How the walk ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    Finish {
        choices: Choices,
        /// The shape step was part of the walk.
        shape: bool,
    },
    Skip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// What reModel is, and why it asks.
    Welcome,
    Picture,
    Bezel,
    Wide,
    Display,
}

impl Step {
    fn name(self) -> &'static str {
        match self {
            Step::Welcome | Step::Picture => "Picture",
            Step::Bezel => "Bezel",
            Step::Wide => "Screen shape",
            Step::Display => "Speed",
        }
    }
}

/// The questions there are here, in order.
fn steps(facts: &Facts) -> Vec<Step> {
    let mut steps = vec![Step::Picture, Step::Bezel];
    steps.extend(facts.shapes.then_some(Step::Wide));
    steps.extend(facts.fast.then_some(Step::Display));
    steps
}

/// What the caller knows each frame.
#[derive(Clone, Copy, Default)]
pub struct Facts<'a> {
    /// The shape's choices draw different pictures in this window, with the
    /// bezel choice as it is.
    pub shapes: bool,
    /// The display is faster than 60 Hz, so it may have variable refresh.
    pub fast: bool,
    /// The game's picture, once there is one.
    pub picture: Option<egui::TextureId>,
    /// Said while it is on the way.
    pub busy: Option<&'a str>,
    /// The games it could be, by title, and the one it is.
    pub games: &'a [&'static romset::Game],
    pub game: Option<&'static str>,
}

pub struct FirstLook {
    pub kit: Kit,
    pub choices: Choices,
    /// Another game chosen to stand behind the questions: the caller takes it.
    pub show: Option<&'static romset::Game>,
    step: Step,
    /// The list of games is open.
    listing: bool,
}

impl FirstLook {
    pub fn new(choices: Choices) -> FirstLook {
        FirstLook { kit: Kit::default(), choices, show: None, step: Step::Welcome, listing: false }
    }

    /// One frame; Some: the walk is over.
    pub fn ui(&mut self, ctx: &egui::Context, pad: &[(Nav, bool)], facts: &Facts) -> Option<Out> {
        match facts.picture {
            Some(t) => self.kit.set_picture(PICTURE, t),
            None => self.kit.clear_picture(PICTURE),
        }
        // (A window resized under the step it no longer has.)
        while self.step != Step::Welcome && !steps(facts).contains(&self.step) {
            self.step = if self.step == Step::Display { Step::Wide } else { Step::Bezel };
        }
        let screen = self.screen(facts);
        let input = Input { pad, ..Input::default() };
        let mut out = None;
        for event in self.kit.show(ctx, &screen, &input).events {
            out = out.or(self.event(event, facts));
        }
        out
    }

    fn event(&mut self, event: Event, facts: &Facts) -> Option<Out> {
        if self.step == Step::Welcome {
            match event {
                Event::Button(0) => self.step = Step::Picture,
                Event::Button(_) | Event::Close | Event::Back => return Some(Out::Skip),
                _ => {}
            }
            return None;
        }
        match event {
            Event::PageAction(_) => self.listing = true,
            Event::Choose(i) => {
                self.listing = false;
                self.show = facts.games.get(i).copied().filter(|g| Some(g.id) != facts.game);
            }
            Event::Close => self.listing = false,
            Event::Section(i) => {
                let steps = steps(facts);
                self.step = steps[i.min(steps.len() - 1)];
            }
            Event::Set(id, Value::Index(i)) => match id.as_str() {
                "picture" => self.choices.arcade = i == 1,
                "bezel" => self.choices.bezel = i == 1,
                "vrr" => self.choices.vrr = DISPLAYS[i.min(2)],
                _ => self.choices.shape = SHAPES[i.min(2)],
            },
            Event::Activate(_) | Event::Button(0) => return self.on(facts),
            Event::Button(_) if self.step == Step::Picture => return Some(Out::Skip),
            Event::Button(_) | Event::PreviousStep => {
                self.step = steps(facts)[self.at(facts).saturating_sub(1)];
            }
            Event::Back => return Some(Out::Skip),
            _ => {}
        }
        None
    }

    /// Take the choice and go on.
    fn on(&mut self, facts: &Facts) -> Option<Out> {
        match steps(facts).get(self.at(facts) + 1) {
            Some(next) => self.step = *next,
            None => return Some(Out::Finish { choices: self.choices, shape: facts.shapes }),
        }
        None
    }

    /// Where the step stands among those there are.
    fn at(&self, facts: &Facts) -> usize {
        steps(facts).iter().position(|s| *s == self.step).unwrap_or(0)
    }

    pub fn screen(&self, facts: &Facts) -> Screen {
        let c = self.choices;
        let behind = Some(Behind { picture: facts.picture.map(|_| PICTURE), busy: facts.busy.map(String::from) });
        if self.step == Step::Welcome {
            let steps = Steps { behind, ..Steps::default() };
            return Screen { layout: Layout::Steps(steps), over: Some(Over::Question(welcome())) };
        }
        let (row, prompt, lead) = match self.step {
            Step::Welcome | Step::Picture => (
                Row::switch("picture", "Picture", ["Clean", "Arcade monitor"], c.arcade as usize),
                "Which picture do you want?",
                "Clean has no screen filter. Arcade monitor adds a CRT filter.",
            ),
            Step::Bezel => (
                Row::switch("bezel", "Bezel", ["Off", "On"], c.bezel as usize),
                "Do you want a bezel?",
                "A bezel is artwork round the game's picture.",
            ),
            Step::Wide => (
                Row::stepper(
                    "wide",
                    "Screen shape",
                    &["4:3", "16:9", "Fill the screen"],
                    SHAPES.iter().position(|a| *a == c.shape).unwrap_or(2),
                ),
                "Which screen shape do you want?",
                "4:3 is the arcade's shape. The others show more at the sides.",
            ),
            Step::Display => (
                Row::stepper(
                    "vrr",
                    "Display",
                    &["Not sure", "No", "Yes"],
                    DISPLAYS.iter().position(|d| *d == c.vrr).unwrap_or(0),
                ),
                "Is this a G-Sync or FreeSync display?",
                "Yes lets the display follow the game, which is the smoothest it can look. Not sure is fine.",
            ),
        };
        let (at, all) = (self.at(facts), steps(facts));
        let last = at + 1 == all.len();
        let later = if self.step == Step::Display { LATER_DISPLAY } else { LATER };
        let next = if last { "Done" } else { "Next" };
        let mut row = row;
        row.accept_hint = Some(next.into());
        let first = self.step == Step::Picture;
        let steps = Steps {
            heading: "First look".into(),
            steps: all.iter().map(|s| s.name().to_string()).collect(),
            at,
            who: "Every game".into(),
            prompt: prompt.into(),
            lead: format!("{lead} {later}"),
            columns: vec![vec![StepBlock::Choice(Box::new(row))]],
            buttons: vec![next.into(), if first { "Skip" } else { "Back" }.into()],
            back: if first { StepBack::Skip } else { StepBack::PreviousStep },
            pointer_only: true,
            // (With one game there is nothing to choose.)
            actions: (facts.games.len() > 1).then(|| (Press::Extra, "Other game".into())).into_iter().collect(),
            behind,
            ..Steps::default()
        };
        let over = self.listing.then(|| {
            let item = |g: &&romset::Game| ListItem::choice(g.title, "", Some(g.id) == facts.game);
            Over::List(List {
                title: "Show it on".into(),
                lead: "What you choose still goes for every game.".into(),
                items: facts.games.iter().map(item).collect(),
                ..List::default()
            })
        });
        Screen { layout: Layout::Steps(steps), over }
    }
}

/// What reModel is, what it adds, and why the questions follow.
fn welcome() -> Question {
    Question {
        title: "Welcome to reModel".into(),
        sentence: "These are the arcade originals, run as native code and playing as they did. reModel draws them at \
                   your screen's resolution and can add wide screen, bezels, smoother motion and linked play."
            .into(),
        close: "The look is a matter of taste: set it now, or later in Settings.".into(),
        buttons: ["Choose the look".into(), "Skip".into()],
        safe: 0,
        stays: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{gallery, Source};
    use crate::settings::Preset;

    struct Rig {
        look: FirstLook,
        ctx: egui::Context,
        size: egui::Vec2,
        shapes: bool,
        fast: bool,
        games: Vec<&'static romset::Game>,
        frames: usize,
    }

    impl Rig {
        fn new(shapes: bool) -> Rig {
            Rig::sized(shapes, egui::vec2(1280.0, 720.0))
        }

        fn sized(shapes: bool, size: egui::Vec2) -> Rig {
            let look = FirstLook::new(Choices::of(&GameSettings::default()));
            let mut r =
                Rig { look, ctx: gallery::context(size), size, shapes, fast: false, games: Vec::new(), frames: 0 };
            r.look.kit.set_source(Source::Pad);
            r.wait();
            assert!(r.asks("Welcome to reModel") && !r.asks(PICTURE_Q));
            assert!(!r.look.kit.painted_part("\u{2026}"), "cut short at {size}");
            r.pad(Nav::Accept);
            r
        }

        fn run(&mut self, pad: &[Nav], events: Vec<egui::Event>) -> Option<Out> {
            self.frames += 1;
            let pad: Vec<(Nav, bool)> = pad.iter().map(|&n| (n, false)).collect();
            let mut input = gallery::input(self.size, self.frames);
            input.events = events;
            let game = self.games.first().map(|g| g.id);
            let facts = Facts { shapes: self.shapes, fast: self.fast, games: &self.games, game, ..Facts::default() };
            let look = &mut self.look;
            let mut out = None;
            let mut drawn = self.ctx.run_ui(input, |ui| out = look.ui(ui.ctx(), &pad, &facts));
            drawn.textures_delta.clear();
            out
        }

        /// Past the step guard (frames are 100 ms apart).
        fn wait(&mut self) {
            for _ in 0..7 {
                assert_eq!(self.run(&[], Vec::new()), None);
            }
        }

        fn after(&mut self, out: Option<Out>) -> Option<Out> {
            let mut out = out;
            for _ in 0..7 {
                out = out.or(self.run(&[], Vec::new()));
            }
            out
        }

        fn pad(&mut self, nav: Nav) -> Option<Out> {
            let out = self.run(&[nav], Vec::new());
            self.after(out)
        }

        fn key(&mut self, key: egui::Key) -> Option<Out> {
            let event = |pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            let out = self.run(&[], vec![event(true)]);
            let out = out.or(self.run(&[], vec![event(false)]));
            self.after(out)
        }

        fn click(&mut self, text: &str) -> Option<Out> {
            let at = self.look.kit.text_at(text).unwrap_or_else(|| panic!("no {text}")).center();
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let out = self.run(&[], vec![egui::Event::PointerMoved(at), button(true)]);
            let out = out.or(self.run(&[], vec![button(false)]));
            self.after(out)
        }

        fn asks(&self, text: &str) -> bool {
            self.look.kit.painted(text)
        }
    }

    const PICTURE_Q: &str = "Which picture do you want?";
    const BEZEL_Q: &str = "Do you want a bezel?";
    const SHAPE_Q: &str = "Which screen shape do you want?";
    const UNTOUCHED: Choices = Choices { arcade: false, bezel: true, shape: Aspect::Fit, vrr: None };

    #[test]
    fn a_new_install_starts_clean_with_a_bezel_filling_the_screen() {
        assert_eq!(Choices::of(&GameSettings::default()), UNTOUCHED);
    }

    #[test]
    fn a_pad_walks_the_three_steps_and_back() {
        let mut r = Rig::new(true);
        assert!(r.asks(PICTURE_Q));
        assert_eq!(r.pad(Nav::Right), None);
        assert!(r.look.choices.arcade);
        // (The ends are ends.)
        r.pad(Nav::Right);
        assert!(r.look.choices.arcade);
        assert_eq!(r.pad(Nav::Accept), None);
        assert!(r.asks(BEZEL_Q));
        r.pad(Nav::Left);
        assert!(!r.look.choices.bezel);
        r.pad(Nav::Right);
        r.pad(Nav::Accept);
        assert!(r.asks(SHAPE_Q));
        r.pad(Nav::Left);
        r.pad(Nav::Left);
        assert_eq!(r.look.choices.shape, Aspect::Four3);
        assert_eq!(r.pad(Nav::Back), None);
        assert!(r.asks(BEZEL_Q), "B goes back a step");
        r.pad(Nav::Accept);
        let choices = Choices { arcade: true, bezel: true, shape: Aspect::Four3, vrr: None };
        assert_eq!(r.pad(Nav::Accept), Some(Out::Finish { choices, shape: true }));
    }

    #[test]
    fn the_shoulders_go_between_the_steps_and_never_out() {
        let mut r = Rig::new(true);
        r.pad(Nav::PrevGroup);
        assert!(r.asks(PICTURE_Q));
        r.pad(Nav::NextGroup);
        assert!(r.asks(BEZEL_Q));
        for _ in 0..2 {
            assert_eq!(r.pad(Nav::NextGroup), None);
            assert!(r.asks(SHAPE_Q));
        }
        r.pad(Nav::PrevGroup);
        r.pad(Nav::PrevGroup);
        assert!(r.asks(PICTURE_Q));
        r.click("3 Screen shape");
        assert!(r.asks(SHAPE_Q), "a click on a name goes there");
        // Where the shapes are all one picture the bezel is the last.
        let mut r = Rig::new(false);
        r.pad(Nav::NextGroup);
        r.pad(Nav::NextGroup);
        assert!(r.asks(BEZEL_Q));
    }

    #[test]
    fn another_game_can_stand_behind_the_questions() {
        let game = |id| romset::games::find(id).unwrap();
        let mut r = Rig::new(true);
        r.games = vec![game("daytona")];
        r.wait();
        assert!(!r.asks("Other game"), "with one game there is no other");
        r.games.push(game("vf2"));
        r.wait();
        r.pad(Nav::Continue);
        assert!(r.asks("Show it on"));
        r.pad(Nav::Down);
        assert_eq!(r.pad(Nav::Accept), None);
        assert_eq!(r.look.show.take().map(|g| g.id), Some("vf2"));
        assert!(r.asks(PICTURE_Q) && !r.asks("Show it on"));
        // Back closes the list, not the first look.
        r.click("Other game");
        assert_eq!(r.pad(Nav::Back), None);
        assert!(r.asks(PICTURE_Q) && !r.asks("Show it on") && r.look.show.is_none());
    }

    #[test]
    fn the_welcome_can_be_skipped() {
        let fresh = || {
            let mut r = Rig::new(true);
            r.look.step = Step::Welcome;
            r.wait();
            r
        };
        assert_eq!(fresh().pad(Nav::Back), Some(Out::Skip));
        assert_eq!(fresh().click("Skip"), Some(Out::Skip));
        assert_eq!(fresh().key(egui::Key::Escape), Some(Out::Skip));
    }

    #[test]
    fn back_on_the_first_step_skips() {
        let mut r = Rig::new(true);
        r.pad(Nav::Right);
        assert_eq!(r.pad(Nav::Back), Some(Out::Skip));
    }

    #[test]
    fn the_shape_step_is_left_out_where_it_changes_nothing() {
        let mut r = Rig::new(false);
        assert!(!r.asks("3 Screen shape"));
        r.pad(Nav::Accept);
        assert!(r.asks("Done"));
        assert_eq!(r.pad(Nav::Accept), Some(Out::Finish { choices: UNTOUCHED, shape: false }));
    }

    #[test]
    fn the_shape_step_goes_with_the_window_under_it() {
        let mut r = Rig::new(true);
        r.pad(Nav::Accept);
        r.pad(Nav::Accept);
        r.shapes = false;
        r.wait();
        assert!(r.asks(BEZEL_Q) && !r.asks(SHAPE_Q));
    }

    #[test]
    fn a_fast_display_is_asked_about() {
        const DISPLAY_Q: &str = "Is this a G-Sync or FreeSync display?";
        for shapes in [true, false] {
            let mut r = Rig::new(shapes);
            r.fast = true;
            r.wait();
            for _ in 0..if shapes { 3 } else { 2 } {
                assert!(!r.asks(DISPLAY_Q));
                assert_eq!(r.pad(Nav::Accept), None);
            }
            assert!(r.asks(DISPLAY_Q) && r.asks("Done"));
            r.pad(Nav::Back);
            assert!(r.asks(if shapes { SHAPE_Q } else { BEZEL_Q }));
            r.pad(Nav::Accept);
            r.pad(Nav::Right);
            r.pad(Nav::Right);
            let choices = Choices { vrr: Some(true), ..UNTOUCHED };
            assert_eq!(r.pad(Nav::Accept), Some(Out::Finish { choices, shape: shapes }));
        }
        // The window moved to a slower one under the question.
        let mut r = Rig::new(false);
        r.fast = true;
        r.wait();
        r.pad(Nav::NextGroup);
        r.pad(Nav::NextGroup);
        assert!(r.asks(DISPLAY_Q));
        r.fast = false;
        r.wait();
        assert!(r.asks(BEZEL_Q) && !r.asks(DISPLAY_Q));
    }

    #[test]
    fn keys_alone_walk_it() {
        use egui::Key;
        let mut r = Rig::new(true);
        r.look.kit.set_source(Source::Keys);
        r.key(Key::ArrowRight);
        assert!(r.look.choices.arcade);
        r.key(Key::Enter);
        r.key(Key::ArrowLeft);
        assert!(!r.look.choices.bezel);
        r.key(Key::Escape);
        assert!(r.asks(PICTURE_Q));
        r.key(Key::Enter);
        r.key(Key::Enter);
        assert!(r.asks(SHAPE_Q));
        let choices = Choices { arcade: true, bezel: false, shape: Aspect::Fit, vrr: None };
        assert_eq!(r.key(Key::Enter), Some(Out::Finish { choices, shape: true }));
        let mut r = Rig::new(true);
        assert_eq!(r.key(Key::Escape), Some(Out::Skip));
    }

    #[test]
    fn a_mouse_alone_walks_it() {
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(854.0, 480.0), egui::vec2(1280.0, 960.0)] {
            let mut r = Rig::sized(true, size);
            assert_eq!(r.click("Arcade monitor"), None);
            assert!(r.look.choices.arcade && r.asks(PICTURE_Q), "a click previews");
            r.click("Next");
            r.click("Off");
            assert!(!r.look.choices.bezel && r.asks(BEZEL_Q));
            r.click("Back");
            assert!(r.asks(PICTURE_Q));
            r.click("Next");
            r.click("Next");
            r.click("16:9");
            let choices = Choices { arcade: true, bezel: false, shape: Aspect::Wide169, vrr: None };
            assert_eq!(r.click("Done"), Some(Out::Finish { choices, shape: true }));
            let mut r = Rig::sized(true, size);
            assert_eq!(r.click("Skip"), Some(Out::Skip));
        }
    }

    #[test]
    fn every_step_keeps_the_kits_limits_and_cuts_nothing() {
        for size in [egui::vec2(854.0, 480.0), egui::vec2(1280.0, 960.0), egui::vec2(2560.0, 1080.0)] {
            let mut r = Rig::sized(true, size);
            r.fast = true;
            r.wait();
            for _ in 0..4 {
                let screen = r.look.screen(&Facts { shapes: true, fast: true, ..Facts::default() });
                assert_eq!(crate::kit::limits::problems(&[screen], &[]), Vec::<String>::new());
                assert!(!r.look.kit.painted_part("\u{2026}"), "cut short at {size}");
                r.pad(Nav::Accept);
            }
        }
    }

    #[test]
    fn finishing_puts_only_what_was_asked() {
        let mut v = GameSettings::default();
        let c = Choices { arcade: true, bezel: false, shape: Aspect::Four3, vrr: None };
        c.put(&mut v, false);
        assert_eq!((v.shader, v.bezel, v.aspect), (gpu::Filter::ArcadeCrt, false, Aspect::Fit));
        assert_eq!(v.preset, Preset::Original);
        c.put(&mut v, true);
        assert_eq!(v.aspect, Aspect::Four3);
        // A style chosen before the questions came stays.
        let mut v = GameSettings::default();
        v.apply_preset(Preset::Comic, None);
        let before = v.clone();
        Choices::of(&v).put(&mut v, true);
        assert_eq!(v, before);
    }
}
