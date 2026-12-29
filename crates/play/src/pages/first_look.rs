//! The first look: on a new install, on the way into the launcher, three
//! questions over the player's own game at full window size: which picture,
//! whether to have a bezel and which screen shape. Choices are previews until
//! the end; skipping changes nothing (docs/play.md, "First look"). The kit
//! draws it (step by step, over a picture); the caller draws the game and
//! works out whether the shapes differ here.

use crate::kit::spec::*;
use crate::kit::{Event, Input, Kit, Value};
use crate::launcher::Nav;
use crate::settings::{Aspect, GameSettings, Preset};

/// The game's picture in the kit.
const PICTURE: u64 = 1100;
pub const SHAPES: [Aspect; 3] = [Aspect::Four3, Aspect::Wide169, Aspect::Fit];
const LATER: &str = "You can change this later in Settings, Picture.";

/// What is chosen so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choices {
    /// The CRT screen filter ("Arcade monitor"), else the clean picture.
    pub arcade: bool,
    pub bezel: bool,
    pub shape: Aspect,
}

impl Choices {
    /// As `values` have them: the first choices stand on the settings, which
    /// on a new install are clean, bezel on and Fill the screen.
    pub fn of(values: &GameSettings) -> Choices {
        Choices { arcade: values.shader == gpu::Filter::ArcadeCrt, bezel: values.bezel, shape: values.aspect }
    }

    /// Put them into `values`. `shape`: the shape was asked.
    pub fn put(&self, values: &mut GameSettings, shape: bool) {
        // (A filter the walk doesn't offer stays unless one of its two was
        // chosen over it.)
        if self.arcade != (values.shader == gpu::Filter::ArcadeCrt) {
            values.shader = if self.arcade { gpu::Filter::ArcadeCrt } else { gpu::Filter::Off };
        }
        if values.preset != Preset::Original && values.preset != Preset::Custom {
            values.apply_preset(Preset::Original, None);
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
    Picture,
    Bezel,
    Wide,
}

/// What the caller knows each frame.
#[derive(Clone, Copy, Default)]
pub struct Facts<'a> {
    /// The shape's choices draw different pictures in this window, with the
    /// bezel choice as it is.
    pub shapes: bool,
    /// The game's picture, once there is one.
    pub picture: Option<egui::TextureId>,
    /// Said while it is on the way.
    pub busy: Option<&'a str>,
}

pub struct FirstLook {
    pub kit: Kit,
    pub choices: Choices,
    step: Step,
}

impl FirstLook {
    pub fn new(choices: Choices) -> FirstLook {
        FirstLook { kit: Kit::default(), choices, step: Step::Picture }
    }

    /// One frame; Some: the walk is over.
    pub fn ui(&mut self, ctx: &egui::Context, pad: &[(Nav, bool)], facts: &Facts) -> Option<Out> {
        match facts.picture {
            Some(t) => self.kit.set_picture(PICTURE, t),
            None => self.kit.clear_picture(PICTURE),
        }
        // (A window resized under the step it no longer has.)
        if self.step == Step::Wide && !facts.shapes {
            self.step = Step::Bezel;
        }
        let screen = self.screen(facts);
        let input = Input { pad, ..Input::default() };
        let mut out = None;
        for event in self.kit.show(ctx, &screen, &input).events {
            out = out.or(self.event(event, facts.shapes));
        }
        out
    }

    fn event(&mut self, event: Event, shapes: bool) -> Option<Out> {
        match event {
            Event::Set(id, Value::Index(i)) => match id.as_str() {
                "picture" => self.choices.arcade = i == 1,
                "bezel" => self.choices.bezel = i == 1,
                _ => self.choices.shape = SHAPES[i.min(2)],
            },
            Event::Activate(_) | Event::Button(0) => return self.on(shapes),
            Event::Button(_) if self.step == Step::Picture => return Some(Out::Skip),
            Event::Button(_) | Event::PreviousStep => {
                self.step = if self.step == Step::Wide { Step::Bezel } else { Step::Picture };
            }
            Event::Back => return Some(Out::Skip),
            _ => {}
        }
        None
    }

    /// Take the choice and go on.
    fn on(&mut self, shapes: bool) -> Option<Out> {
        self.step = match self.step {
            Step::Picture => Step::Bezel,
            Step::Bezel if shapes => Step::Wide,
            _ => return Some(Out::Finish { choices: self.choices, shape: self.step == Step::Wide }),
        };
        None
    }

    pub fn screen(&self, facts: &Facts) -> Screen {
        let c = self.choices;
        let (row, prompt, lead) = match self.step {
            Step::Picture => (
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
        };
        let at = match self.step {
            Step::Picture => 0,
            Step::Bezel => 1,
            Step::Wide => 2,
        };
        let last = self.step == Step::Wide || self.step == Step::Bezel && !facts.shapes;
        let next = if last { "Done" } else { "Next" };
        let mut row = row;
        row.accept_hint = Some(next.into());
        let first = self.step == Step::Picture;
        let names = if facts.shapes { &["Picture", "Bezel", "Screen shape"][..] } else { &["Picture", "Bezel"] };
        let steps = Steps {
            heading: "First look".into(),
            steps: names.iter().map(|n| n.to_string()).collect(),
            at,
            who: "Every game".into(),
            prompt: prompt.into(),
            lead: format!("{lead} {LATER}"),
            columns: vec![vec![StepBlock::Choice(Box::new(row))]],
            buttons: vec![next.into(), if first { "Skip" } else { "Back" }.into()],
            back: if first { StepBack::Skip } else { StepBack::PreviousStep },
            pointer_only: true,
            behind: Some(Behind { picture: facts.picture.map(|_| PICTURE), busy: facts.busy.map(String::from) }),
            ..Steps::default()
        };
        Screen { layout: Layout::Steps(steps), over: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{gallery, Source};

    struct Rig {
        look: FirstLook,
        ctx: egui::Context,
        size: egui::Vec2,
        shapes: bool,
        frames: usize,
    }

    impl Rig {
        fn new(shapes: bool) -> Rig {
            Rig::sized(shapes, egui::vec2(1280.0, 720.0))
        }

        fn sized(shapes: bool, size: egui::Vec2) -> Rig {
            let look = FirstLook::new(Choices::of(&GameSettings::default()));
            let mut r = Rig { look, ctx: gallery::context(size), size, shapes, frames: 0 };
            r.look.kit.set_source(Source::Pad);
            r.wait();
            r
        }

        fn run(&mut self, pad: &[Nav], events: Vec<egui::Event>) -> Option<Out> {
            self.frames += 1;
            let pad: Vec<(Nav, bool)> = pad.iter().map(|&n| (n, false)).collect();
            let mut input = gallery::input(self.size, self.frames);
            input.events = events;
            let (look, facts) = (&mut self.look, Facts { shapes: self.shapes, ..Facts::default() });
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
    const UNTOUCHED: Choices = Choices { arcade: false, bezel: true, shape: Aspect::Fit };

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
        let choices = Choices { arcade: true, bezel: true, shape: Aspect::Four3 };
        assert_eq!(r.pad(Nav::Accept), Some(Out::Finish { choices, shape: true }));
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
        let choices = Choices { arcade: true, bezel: false, shape: Aspect::Fit };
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
            let choices = Choices { arcade: true, bezel: false, shape: Aspect::Wide169 };
            assert_eq!(r.click("Done"), Some(Out::Finish { choices, shape: true }));
            let mut r = Rig::sized(true, size);
            assert_eq!(r.click("Skip"), Some(Out::Skip));
        }
    }

    #[test]
    fn every_step_keeps_the_kits_limits_and_cuts_nothing() {
        for size in [egui::vec2(854.0, 480.0), egui::vec2(1280.0, 960.0), egui::vec2(2560.0, 1080.0)] {
            let mut r = Rig::sized(true, size);
            for _ in 0..3 {
                let screen = r.look.screen(&Facts { shapes: true, ..Facts::default() });
                assert_eq!(crate::kit::limits::problems(&[screen], &[]), Vec::<String>::new());
                assert!(!r.look.kit.painted_part("\u{2026}"), "cut short at {size}");
                r.pad(Nav::Accept);
            }
        }
    }

    #[test]
    fn finishing_puts_only_what_was_asked() {
        let mut v = GameSettings::default();
        let c = Choices { arcade: true, bezel: false, shape: Aspect::Four3 };
        c.put(&mut v, false);
        assert_eq!((v.shader, v.bezel, v.aspect), (gpu::Filter::ArcadeCrt, false, Aspect::Fit));
        assert_eq!(v.preset, Preset::Original);
        c.put(&mut v, true);
        assert_eq!(v.aspect, Aspect::Four3);
    }
}
