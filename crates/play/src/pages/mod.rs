//! The settings screen: seven sections on the settings kit ([`crate::kit`]),
//! opened by the launcher's Settings and by the Esc menu's. A section builds
//! its groups each frame from the settings and says what each row does; this
//! module shows the page and applies what the player did. The sections draw
//! nothing themselves (docs/ui-kit.md).

pub(crate) mod controls;
mod game;
mod picture;
mod screen;
mod sound;
mod speed;
mod system;

use crate::joy::source::Id;
use crate::joy::{Joy, Notice};
use crate::kit::spec::{Entry, Group, Layout, Page, Row, Screen, Tab};
use crate::kit::{Event, Input, Kit, Source, Toast, Value};
use crate::launcher::Nav;
use crate::menu::{self, Action, Prefs, View};
use crate::settings::{GameSettings, Settings};
use controls::{Controls, Outcome, Rumble};
use romset::bindings::Capture;
use romset::Bindings;
use std::time::Instant;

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
    /// The controller check, to come back from.
    Check,
}

/// What the Controls section works on, besides the settings.
pub struct Devices<'a> {
    pub joy: &'a mut Joy,
    /// The game's bindings (None: the page is about every game).
    pub bindings: Option<&'a mut Bindings>,
}

/// The settings screen and where the player is in it.
#[derive(Default)]
pub struct Pages {
    kit: Kit,
    section: Section,
    /// The pad's presses for the next frame, each with whether it repeats.
    pad: Vec<(Nav, bool)>,
    controls: Controls,
    /// The bindings Controls shows with no game.
    stand_in: Option<Bindings>,
    /// What was pressed while Controls waits for an input, for the next frame.
    caught: Vec<(Option<Id>, Capture)>,
    /// Since when B is held in such a wait: let go soon, it is the input
    /// itself; held, it cancels (the kit's).
    back: Option<Instant>,
    /// A setting was changed: Controls looks up again where each is set.
    stale: bool,
    /// Just opened: show the device noticed, if there is one.
    look: bool,
    toasts: Vec<Toast>,
    /// The settings changed that are kept for the game's kind of cabinet
    /// (the others are the game's own): the caller takes them.
    pub kept: Vec<&'static str>,
    /// The row with focus in the last frame.
    focused: Option<String>,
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
        self.controls.fresh();
        (self.stand_in, self.stale) = (None, true);
        self.look = section == Section::Controls;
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
        self.caught.clear();
        self.back = None;
    }

    /// Nothing is listened for or measured any more (with [`Pages::hide`]).
    pub fn close_devices(&mut self, joy: &mut Joy) {
        self.controls.close(joy);
    }

    /// Controls waits for an input: keys and presses go to [`Pages::caught`].
    pub fn listens(&self) -> bool {
        self.section == Section::Controls && self.controls.listens()
    }

    /// The input waited for may be a pad's.
    pub fn listens_to_pads(&self) -> bool {
        self.listens() && !self.controls.listens_to_keys()
    }

    /// A key, or an input of the pad `id`, while [`Pages::listens`].
    pub fn caught(&mut self, id: Option<Id>, c: Capture) {
        self.caught.push((id, c));
    }

    /// The pad's B went down, or came up, while [`Pages::listens`]: true if
    /// it was let go soon enough to be the input wanted.
    pub fn back_button(&mut self, down: bool, now: Instant) -> bool {
        if down {
            self.back = Some(now);
            return false;
        }
        self.back.take().is_some_and(|t| now.saturating_duration_since(t).as_secs_f32() < crate::kit::HOLD_BACK)
    }

    /// A device that does nothing yet was used: a toast here, or if the
    /// screen is not up (`shown`) what to say instead. The screen then opens
    /// on the device.
    pub fn notice(&mut self, n: &Notice, shown: bool) -> Option<String> {
        let toast = self.controls.notice(n);
        if shown {
            self.toasts.push(toast);
            return None;
        }
        Some(n.text())
    }

    /// Whether a device noticed waits to be looked at.
    pub fn has_noticed(&self) -> bool {
        self.controls.has_noticed()
    }

    /// Look up where the settings of Controls are set, if one changed.
    /// `set`: the game the settings are for.
    pub fn refresh(&mut self, settings: &mut Settings, set: Option<&str>) {
        if self.section == Section::Controls && std::mem::take(&mut self.stale) {
            self.controls.refresh(settings, set);
        }
    }

    /// Every key is the screen's: the caller acts on none.
    pub fn holds_keys(&self) -> bool {
        self.kit.holds_keys()
    }

    fn build(&self, s: &GameSettings, view: &View) -> (Page, Vec<(String, Act)>) {
        let cx = Cx { s, view };
        let mut out = Out::default();
        match self.section {
            Section::Picture => picture::build(&cx, &mut out),
            Section::Screen => screen::build(&cx, &mut out),
            // (Its page is its own: `Pages::show`.)
            Section::Controls => {}
            Section::Sound => sound::build(&cx, &mut out),
            Section::Speed => speed::build(&cx, &mut out),
            Section::Game => game::build(&cx, &mut out),
            Section::System => system::build(&cx, &mut out),
        }
        (out.page, out.acts)
    }

    /// One frame: draw the page, apply what the player did to `settings` and
    /// `prefs`, ask for the rest in `actions`, and say whether to leave.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        prefs: &mut Prefs,
        view: &View,
        devices: Option<Devices>,
        actions: &mut Vec<Action>,
    ) -> Option<Leave> {
        let now = Instant::now();
        let mut leave = None;
        let (mut page, acts) = self.build(settings, view);
        // Lend the Controls section what it works on.
        let (mut joy, mut bindings) = devices.map_or((None, None), |d| (Some(d.joy), d.bindings));
        if let (Some(joy), None) = (&joy, &bindings) {
            bindings = Some(self.stand_in.get_or_insert_with(|| controls::stand_in(joy)));
        }
        let focused = self.focused.take();
        macro_rules! lent {
            ($settings:expr) => {
                match (joy.as_deref_mut(), bindings.as_deref_mut()) {
                    (Some(joy), Some(b)) => Some(controls::View {
                        joy,
                        b,
                        settings: $settings,
                        game: title(view),
                        pad: view.pad,
                        rumble: Rumble {
                            pad: view.rumble.pad.as_ref().map(|p| p.name.clone()),
                            testing: view.rumble.testing,
                        },
                        focused: focused.as_deref(),
                        now,
                    }),
                    _ => None,
                }
            };
        }
        let mut outcomes = Vec::new();
        let on_controls = self.section == Section::Controls;
        let mut screen = None;
        let mut waiting = None;
        if let Some(mut v) = lent!(settings) {
            if on_controls {
                if std::mem::take(&mut self.look) && self.controls.has_noticed() {
                    outcomes.extend(self.controls.open_noticed(v.joy));
                }
                outcomes.extend(self.controls.poll(&mut v));
                screen = Some(self.controls.screen(&v));
            }
            waiting = Controls::attention(v.joy, v.b);
        }
        let mut screen =
            screen.unwrap_or_else(|| Screen { layout: Layout::Page(std::mem::take(&mut page)), over: None });
        if let Layout::Page(p) = &mut screen.layout {
            dress(self.section, p, view, waiting);
        }
        for t in self.toasts.drain(..) {
            self.kit.toast(ctx, t);
        }
        let pad = std::mem::take(&mut self.pad);
        let back_held = self.back.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        let shown = self.kit.show(ctx, &screen, &Input { pad: &pad, back_held });
        self.focused = self.kit.focused_row(&screen).map(String::from);

        // What Controls makes of it; the rest is for the rows below.
        let mut events = Vec::new();
        for event in shown.events {
            match lent!(settings) {
                Some(v) if event == Event::ToastButton(controls::NOTICE.into()) => {
                    self.section = Section::Controls;
                    outcomes.extend(self.controls.open_noticed(v.joy));
                }
                Some(mut v) if on_controls => outcomes.extend(self.controls.apply(event, &mut v)),
                _ => events.push(event),
            }
        }
        // (After the kit has had the frame: it knows the wait from its rows.)
        for (id, c) in std::mem::take(&mut self.caught) {
            if let Some(mut v) = lent!(settings) {
                outcomes.extend(self.controls.pressed(id, &c, &mut v));
            }
        }
        if !self.controls.listens() {
            self.back = None;
        }
        for o in outcomes {
            match o {
                Outcome::Focus(id) => self.kit.focus(&id),
                Outcome::Toast(t) => self.kit.toast(ctx, t),
                Outcome::Keep(keys) => {
                    self.kept.extend(keys);
                    self.stale = true;
                }
                Outcome::KeepBindings => actions.push(Action::Bindings),
                Outcome::TestRumble => actions.push(Action::TestRumble(settings.ff_gain)),
                Outcome::Check => leave = Some(Leave::Check),
                Outcome::Players => leave = Some(Leave::To(menu::Page::Players, menu::Tab::Display)),
                Outcome::Leave => leave = Some(Leave::Back),
                Outcome::Pass(e) => events.push(e),
            }
        }
        let mut target = Target { s: settings, prefs, actions, goto: None };
        for event in events {
            let (id, did) = match event {
                Event::Back => {
                    leave = Some(Leave::Back);
                    continue;
                }
                Event::Section(i) => {
                    self.section = Section::ALL[i.min(Section::ALL.len() - 1)];
                    self.stale = true;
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
        let leave = target.goto.map(|(page, tab)| Leave::To(page, tab)).or(leave);
        if let (Some(_), Some(joy)) = (leave, joy) {
            self.controls.close(joy);
        }
        leave
    }
}

/// The heading, the sections and who the settings are for.
fn dress(section: Section, page: &mut Page, view: &View, waiting: Option<u32>) {
    page.heading = "Settings".into();
    let tab = |s: &Section| Tab { label: s.label().into(), attention: waiting.filter(|_| *s == Section::Controls) };
    page.sections = Section::ALL.iter().map(tab).collect();
    page.section = Section::ALL.iter().position(|x| *x == section).unwrap_or(0);
    page.who = title(view).unwrap_or("Every game").into();
}

/// The game the settings are for.
fn title<'a>(view: &View<'a>) -> Option<&'a str> {
    view.playing.or(view.game.map(|g| g.title))
}
