//! The settings screen: seven sections on the settings kit ([`crate::kit`]),
//! opened by the launcher's Settings and by the Esc menu's. A section builds
//! its groups each frame from the settings and says what each row does; this
//! module shows the page and applies what the player did. The sections draw
//! nothing themselves (docs/ui-kit.md).

mod controls;
mod game;
mod picture;
mod screen;
mod sound;
mod speed;
mod system;

use crate::kit::spec::{Entry, Group, Layout, Page, Row, Screen, Tab};
use crate::kit::{Event, Input, Kit, Source, Value};
use crate::launcher::Nav;
use crate::menu::{self, Action, Prefs, View};
use crate::settings::GameSettings;

/// The sections, in their order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Picture,
    Screen,
    Controls,
    Sound,
    Speed,
    Game,
    System,
}

impl Section {
    pub const ALL: [Section; 7] = [
        Section::Picture,
        Section::Screen,
        Section::Controls,
        Section::Sound,
        Section::Speed,
        Section::Game,
        Section::System,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Picture => "Picture",
            Section::Screen => "Screen",
            Section::Controls => "Controls",
            Section::Sound => "Sound",
            Section::Speed => "Speed and input lag",
            Section::Game => "Game",
            Section::System => "System",
        }
    }
}

/// What a section reads to build its groups.
struct Cx<'a> {
    s: &'a GameSettings,
    view: &'a View<'a>,
}

/// What a row's effect can change.
struct Target<'a, 'p> {
    s: &'a mut GameSettings,
    #[allow(dead_code)] // For the Screen and Speed pages' player-wide rows.
    prefs: &'a mut Prefs<'p>,
    actions: &'a mut Vec<Action>,
    /// Leave for one of the menu's own pages; Back there returns here.
    goto: Option<(menu::Page, menu::Tab)>,
}

/// What the player did with a row.
enum Did {
    Set(Value),
    Activate,
}

type Act = Box<dyn Fn(&mut Target, &Did)>;

/// What a section makes of itself: the page's groups and what each row does.
#[derive(Default)]
struct Out {
    page: Page,
    acts: Vec<(String, Act)>,
}

impl Out {
    /// `row`, and what `act` does when the player changes or follows it.
    fn row(&mut self, row: Row, act: impl Fn(&mut Target, &Did) + 'static) -> Entry {
        self.acts.push((row.id.clone(), Box::new(act)));
        Entry::Row(row)
    }

    /// A row that opens one of the menu's own pages.
    fn goto(&mut self, row: Row, page: menu::Page, tab: menu::Tab) -> Entry {
        self.row(row, move |t, did| {
            if matches!(did, Did::Activate) {
                t.goto = Some((page, tab));
            }
        })
    }

    fn group(&mut self, title: &str, entries: Vec<Entry>) {
        if !entries.is_empty() {
            self.page.groups.push(Group::new(title, entries));
        }
    }
}

/// Where to go when the settings screen is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Back,
    /// One of the menu's own pages, to come back from.
    To(menu::Page, menu::Tab),
}

/// The settings screen and where the player is in it.
#[derive(Default)]
pub struct Pages {
    kit: Kit,
    section: Section,
    /// The pad's presses for the next frame, each with whether it repeats.
    pad: Vec<(Nav, bool)>,
}

impl Pages {
    /// The pad's presses, as they come from the pad, for the next
    /// [`Pages::show`].
    pub fn feed(&mut self, pad: &[(Nav, bool)]) {
        self.pad = pad.to_vec();
    }

    /// Open on `section`, the hint bar naming the pad's buttons or the keys.
    pub fn open(&mut self, section: Section, pad: bool) {
        self.section = section;
        self.kit.set_source(if pad { Source::Pad } else { Source::Keys });
    }

    /// Open on System with Quit reModel chosen (Esc on the launcher).
    pub fn ask_quit(&mut self, pad: bool) {
        self.open(Section::System, pad);
        self.kit.focus(system::QUIT);
    }

    /// The screen is put away (and [`Pages::show`] not run again until it is
    /// opened).
    pub fn hide(&mut self) {
        self.kit.hide();
        self.pad.clear();
    }

    /// Every key is the screen's: the caller acts on none.
    pub fn holds_keys(&self) -> bool {
        self.kit.holds_keys()
    }

    fn build(&self, s: &GameSettings, view: &View) -> (Screen, Vec<(String, Act)>) {
        let cx = Cx { s, view };
        let mut out = Out::default();
        match self.section {
            Section::Picture => picture::build(&cx, &mut out),
            Section::Screen => screen::build(&cx, &mut out),
            Section::Controls => controls::build(&cx, &mut out),
            Section::Sound => sound::build(&cx, &mut out),
            Section::Speed => speed::build(&cx, &mut out),
            Section::Game => game::build(&cx, &mut out),
            Section::System => system::build(&cx, &mut out),
        }
        let Out { mut page, acts } = out;
        page.heading = "Settings".into();
        page.sections = Section::ALL.iter().map(|s| Tab::new(s.label())).collect();
        page.section = Section::ALL.iter().position(|x| *x == self.section).unwrap_or(0);
        page.who = view.playing.or(view.game.map(|g| g.title)).unwrap_or("Every game").into();
        (Screen { layout: Layout::Page(page), over: None }, acts)
    }

    /// One frame: draw the page, apply what the player did to `settings` and
    /// `prefs`, ask for the rest in `actions`, and say whether to leave.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        prefs: &mut Prefs,
        view: &View,
        actions: &mut Vec<Action>,
    ) -> Option<Leave> {
        let (screen, acts) = self.build(settings, view);
        let pad = std::mem::take(&mut self.pad);
        let events = self.kit.show(ctx, &screen, &Input { pad: &pad, ..Input::default() }).events;
        let mut leave = None;
        let mut target = Target { s: settings, prefs, actions, goto: None };
        for event in events {
            let (id, did) = match event {
                Event::Back => {
                    leave = Some(Leave::Back);
                    continue;
                }
                Event::Section(i) => {
                    self.section = Section::ALL[i.min(Section::ALL.len() - 1)];
                    continue;
                }
                Event::Set(id, value) => (id, Did::Set(value)),
                Event::Activate(id) => (id, Did::Activate),
                _ => continue,
            };
            if let Some((_, act)) = acts.iter().find(|a| a.0 == id) {
                act(&mut target, &did);
            }
        }
        // The next frame shows what changed.
        ctx.request_repaint();
        target.goto.map(|(page, tab)| Leave::To(page, tab)).or(leave)
    }
}
