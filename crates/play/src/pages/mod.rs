//! The settings screen: seven sections on the settings kit ([`crate::kit`]),
//! opened by the launcher's Settings and by the Esc menu's. A section builds
//! its groups each frame from the settings and says what each row does; this
//! module shows the page and applies what the player did. The sections draw
//! nothing themselves (docs/ui-kit.md).
//!
//! The Esc menu's Picture page and its Advanced page
//! ([`menu::Page::Picture`], [`menu::Page::Advanced`]) repeat rows of the
//! Picture, Screen and Speed sections: they are how the picture is tuned over
//! the game until the live dock takes over, and go away with it (stage K5).
//! A setting's one home is its row here.

mod controls;
mod game;
mod picture;
mod screen;
mod sound;
mod speed;
mod system;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub use tests::gallery_screens;

use crate::kit::spec::{Card, Control, Entry, Group, Layout, Over, Page, Question, Row, Screen, Slider, Tab, Toast};
use crate::kit::{Event, Input, Kit, Source, Value};
use crate::launcher::Nav;
use crate::menu::{self, Action, PictureState, Prefs, View};
use crate::settings::{GameSettings, Preset};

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

/// The settings a row stands for.
type Keys = &'static [&'static str];

/// What a section reads to build its groups.
struct Cx<'a> {
    s: &'a GameSettings,
    view: &'a View<'a>,
    /// The player-wide settings (None: no row for it).
    fullscreen: bool,
    overlay: Option<crate::overlay::Setting>,
    vrr: Option<bool>,
    /// Where in the section: Picture's Fine tuning and its tab.
    fine: Option<usize>,
}

impl Cx<'_> {
    /// The game shown, and whether it can be played linked.
    fn can_link(&self) -> bool {
        self.view.game.is_none_or(|g| crate::link::play_for(g.id).is_some())
    }

    /// A game is running, and it is not a link game.
    fn playing_alone(&self) -> bool {
        self.view.playing.is_some() && self.view.link.is_none()
    }

    /// The game's own value for any of `keys`.
    fn own(&self, keys: Keys) -> bool {
        let Some(i) = self.view.inherit else { return false };
        match keys {
            ["preset", ..] => i.own_picture(),
            _ => keys.iter().any(|k| i.is_own(k)),
        }
    }
}

/// What a row's effect can change.
struct Target<'a, 'p> {
    s: &'a mut GameSettings,
    prefs: &'a mut Prefs<'p>,
    actions: &'a mut Vec<Action>,
    /// The style's stash, for choosing Custom again.
    picture: &'a mut PictureState,
    game: Option<&'static romset::Game>,
    /// Leave for one of the menu's own pages; Back there returns here.
    goto: Option<menu::Page>,
    /// Open Picture's Fine tuning.
    fine: bool,
    /// Ask before erasing the game's records.
    ask_factory: bool,
}

/// What the player did with a row.
enum Did {
    Set(Value),
    Activate,
}

type Act = Box<dyn Fn(&mut Target, &Did)>;

struct Wired {
    id: String,
    keys: Keys,
    act: Act,
}

/// What a section makes of itself: the page's groups and what each row does.
#[derive(Default)]
struct Out {
    page: Page,
    wired: Vec<Wired>,
}

impl Out {
    /// `row`, standing for the settings `keys`, and what `act` does when the
    /// player changes or follows it. A row the game has its own value for is
    /// marked.
    fn row(&mut self, cx: &Cx, mut row: Row, keys: Keys, act: impl Fn(&mut Target, &Did) + 'static) -> Entry {
        if cx.own(keys) && row.unavailable.is_none() {
            row.changed = Some("This game".into());
        }
        if cx.view.inherit.is_some() && !keys.is_empty() && row.scope_line.is_none() {
            let line = if cx.own(keys) { "This game has its own." } else { "Not changed for this game." };
            row.scope_line = Some(line.into());
        }
        self.wired.push(Wired { id: row.id.clone(), keys, act: Box::new(act) });
        Entry::Row(row)
    }

    /// One of `options` by name: a Switch of two, a Stepper of up to six, a
    /// List of more or of longer names.
    #[allow(clippy::too_many_arguments)]
    fn pick<T: Clone + PartialEq + 'static>(
        &mut self,
        cx: &Cx,
        (id, name): (&str, &str),
        keys: Keys,
        options: Vec<(T, String)>,
        current: &T,
        help: &str,
        set: impl Fn(&mut Target, T) + 'static,
    ) -> Entry {
        let at = options.iter().position(|o| o.0 == *current).unwrap_or(0);
        let names: Vec<String> = options.iter().map(|o| o.1.clone()).collect();
        let short = names.iter().all(|n| n.chars().count() <= crate::kit::limits::CHOICE);
        let control = match names.len() {
            2 if names.concat().chars().count() <= crate::kit::limits::SWITCH_NAMES => {
                Control::Switch { names: [names[0].clone(), names[1].clone()], at }
            }
            3..=6 if short => Control::Stepper { choices: names, at },
            _ => Control::List { choices: names, at },
        };
        self.row(cx, Row::new(id, name, control).help(help), keys, move |t, did| {
            if let Did::Set(Value::Index(i)) = did {
                if let Some(o) = options.get(*i) {
                    set(t, o.0.clone());
                }
            }
        })
    }

    /// Off or On.
    fn switch(
        &mut self,
        cx: &Cx,
        row: (&str, &str),
        keys: Keys,
        on: bool,
        help: &str,
        set: impl Fn(&mut Target, bool) + 'static,
    ) -> Entry {
        let options = vec![(false, "Off".to_string()), (true, "On".to_string())];
        self.pick(cx, row, keys, options, &on, help, set)
    }

    fn slider(
        &mut self,
        cx: &Cx,
        (id, name): (&str, &str),
        keys: Keys,
        slider: Slider,
        help: &str,
        set: impl Fn(&mut Target, f32) + 'static,
    ) -> Entry {
        self.row(cx, Row::new(id, name, Control::Slider(slider)).help(help), keys, move |t, did| {
            if let Did::Set(Value::Number(v)) = did {
                set(t, *v);
            }
        })
    }

    /// A row that can't be changed now: `why` in place of its value.
    fn unavailable(&mut self, cx: &Cx, (id, name): (&str, &str), keys: Keys, why: &str, help: &str) -> Entry {
        let row = Row::new(id, name, Control::Nothing).unavailable(why).help(help);
        self.row(cx, row, keys, |_, _| {})
    }

    /// A row that opens one of the menu's own pages.
    fn goto(&mut self, cx: &Cx, row: Row, page: menu::Page) -> Entry {
        self.row(cx, row, &[], move |t, did| {
            if matches!(did, Did::Activate) {
                t.goto = Some(page);
            }
        })
    }

    fn group(&mut self, title: &str, entries: Vec<Entry>) {
        if !entries.is_empty() {
            self.page.groups.push(Group::new(title, entries));
        }
    }

    /// A line under every setting's help that has none of its own (the games
    /// that keep their own values).
    fn note(&mut self, note: &str) {
        for group in &mut self.page.groups {
            for entry in &mut group.entries {
                if let Entry::Row(row) = entry {
                    let setting = !matches!(row.control, Control::Link { .. } | Control::Info { .. });
                    if setting && row.scope_line.is_none() {
                        row.scope_line = Some(note.to_string());
                    }
                }
            }
        }
    }
}

/// The preset cards of the picture's styles.
fn style_cards() -> Vec<Card> {
    Preset::ALL
        .iter()
        .map(|p| {
            let note = match p {
                Preset::Original => "As the cabinet",
                Preset::Sharp => "Clean and crisp",
                Preset::Enhanced => "Recommended",
                Preset::Crt => "Arcade monitor",
                Preset::Comic => "Ink and dots",
                Preset::Custom => "Your own mix",
            };
            Card::new(p.label(), note)
        })
        .collect()
}

/// Where to go when the settings screen is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Back,
    /// One of the menu's own pages, to come back from.
    To(menu::Page),
}

/// The settings screen and where the player is in it.
#[derive(Default)]
pub struct Pages {
    kit: Kit,
    section: Section,
    /// Picture's Fine tuning is open, on this tab.
    fine: Option<usize>,
    /// Factory settings is asking.
    asking: bool,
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
        self.fine = None;
        self.asking = false;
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
        self.asking = false;
    }

    /// Every key is the screen's: the caller acts on none.
    pub fn holds_keys(&self) -> bool {
        self.kit.holds_keys()
    }

    fn build(&self, s: &GameSettings, prefs: &Prefs, view: &View) -> (Screen, Vec<Wired>) {
        let cx = Cx {
            s,
            view,
            fullscreen: *prefs.fullscreen,
            overlay: prefs.overlay.as_deref().copied(),
            vrr: prefs.vrr.as_deref().copied(),
            fine: self.fine,
        };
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
        // Which games keep their own values, on the defaults every game
        // starts from.
        if let Some(sv) = view.system {
            let note = match self.section {
                Section::Picture => Some(sv.picture_note()),
                Section::Screen => Some(sv.keepers_note(1)),
                Section::Speed => Some(sv.keepers_note(2)),
                Section::Sound => Some(sv.keepers_note(3)),
                Section::Game => Some(sv.keepers_note(4)),
                Section::Controls | Section::System => None,
            };
            if let Some(note) = note.filter(|n| !n.is_empty()) {
                out.note(&note);
            }
        }
        let Out { mut page, wired } = out;
        page.heading = "Settings".into();
        page.sections = Section::ALL.iter().map(|s| Tab::new(s.label())).collect();
        page.section = Section::ALL.iter().position(|x| *x == self.section).unwrap_or(0);
        page.who = view.playing.or(view.game.map(|g| g.title)).unwrap_or("Every game").into();
        let over = self.asking.then(|| {
            Over::Question(Question {
                title: "Factory settings".into(),
                sentence: "This game's high scores, records and settings are erased, and it starts again.".into(),
                buttons: ["Erase and reset".into(), "Keep them".into()],
                safe: 1,
            })
        });
        (Screen { layout: Layout::Page(page), over }, wired)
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
        picture: &mut PictureState,
    ) -> Option<Leave> {
        let (screen, wired) = self.build(settings, prefs, view);
        let pad = std::mem::take(&mut self.pad);
        // The pad's X drops the game's own value (the keyboard's Del does).
        let drop_own = (pad.iter().any(|p| p.0 == Nav::Saves) && !self.kit.holds_keys())
            .then(|| self.kit.focused_row(&screen).map(str::to_string))
            .flatten();
        let mut events = self.kit.show(ctx, &screen, &Input { pad: &pad, ..Input::default() }).events;
        if let Some(id) = drop_own {
            let Layout::Page(page) = &screen.layout else { unreachable!("the screen is a page") };
            let rows = page.groups.iter().flat_map(|g| &g.entries);
            if rows.into_iter().any(|e| matches!(e, Entry::Row(r) if r.id == id && r.changed.is_some())) {
                events.push(Event::Remove(id));
            }
        }
        let mut leave = None;
        let was = settings.preset;
        let game = view.game;
        let mut target =
            Target { s: settings, prefs, actions, picture, game, goto: None, fine: false, ask_factory: false };
        let mut changed = false;
        for event in events {
            let (id, did) = match event {
                Event::Back if self.asking => {
                    self.asking = false;
                    continue;
                }
                Event::Back if self.fine.is_some() => {
                    self.fine = None;
                    self.kit.focus(picture::FINE);
                    continue;
                }
                Event::Back => {
                    leave = Some(Leave::Back);
                    continue;
                }
                Event::Button(i) if self.asking => {
                    self.asking = false;
                    if i == 0 {
                        target.actions.push(Action::Factory);
                    }
                    continue;
                }
                Event::Section(i) => {
                    self.section = Section::ALL[i.min(Section::ALL.len() - 1)];
                    self.fine = None;
                    continue;
                }
                Event::SubTab(i) => {
                    self.fine = self.fine.map(|_| i);
                    continue;
                }
                Event::Set(id, value) => (id, Did::Set(value)),
                Event::Activate(id) => (id, Did::Activate),
                Event::Remove(id) => {
                    if let (Some(w), Some(inherit)) = (wired.iter().find(|w| w.id == id), view.inherit) {
                        for key in w.keys {
                            target.s.set(key, &inherit.system.get(key));
                        }
                        if !w.keys.is_empty() {
                            target.actions.push(Action::ResetKeys(w.keys.to_vec()));
                            let toast = Toast {
                                id: "removed".into(),
                                word: "Removed".into(),
                                text: "This game's own setting".into(),
                                button: None,
                            };
                            self.kit.toast(ctx, toast);
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            if let Some(w) = wired.iter().find(|w| w.id == id) {
                (w.act)(&mut target, &did);
                changed = true;
            }
        }
        if changed {
            // A style whose picture rows no longer all match is Custom, from
            // the style it was.
            *target.s = target.s.clone().settled(game);
            if was != Preset::Custom && target.s.preset == Preset::Custom {
                target.picture.base = Some(was);
            }
        }
        if target.fine {
            self.fine = Some(0);
        }
        self.asking |= target.ask_factory;
        // The next frame shows what changed.
        ctx.request_repaint();
        target.goto.map(Leave::To).or(leave)
    }
}
