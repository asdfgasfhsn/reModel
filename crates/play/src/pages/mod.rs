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

pub(crate) mod controls;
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

use crate::joy::source::Id;
use crate::joy::{Joy, Notice};
use crate::kit::spec::{Card, Control, Entry, Group, Layout, Over, Page, Question, Row, Screen, Slider, Tab, Toast};
use crate::kit::{Event, Input, Kit, Source, Value};
use crate::launcher::Nav;
use crate::menu::{self, Action, PictureState, Prefs, View};
use crate::settings::{GameSettings, Preset, Settings, Source as From, PRESET_KEYS};
use controls::{Controls, Outcome, Rumble};
use romset::bindings::Capture;
use romset::scopes::Scope;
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

    /// The sections that have something to do here: no System over a game
    /// (the Esc menu has its rows), and Game only over a game or for one that
    /// plays linked.
    fn shown(view: &View) -> Vec<Section> {
        let show = |s: &Section| match s {
            Section::Game => game::has_own_rows(view),
            Section::System => view.playing.is_none(),
            _ => true,
        };
        Section::ALL.into_iter().filter(show).collect()
    }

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
    /// There is a picture of the running game to show.
    live: bool,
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

    /// The game's picture style gives the value of one of `keys` (it has no
    /// line of its own).
    fn styled(&self, keys: Keys) -> bool {
        let Some(i) = self.view.inherit else { return false };
        self.s.preset != Preset::Custom && keys.iter().any(|k| PRESET_KEYS.contains(k) && i.origin(k) == From::Game)
    }

    /// The game's own value for any of `keys`.
    fn own(&self, keys: Keys) -> bool {
        let Some(i) = self.view.inherit else { return false };
        match keys {
            // (The style's row is marked for the style alone.)
            ["preset", ..] => i.is_own("preset"),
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
        if cx.view.inherit.is_some() && !keys.is_empty() && row.scope_line.is_none() && row.unavailable.is_none() {
            let line = match () {
                _ if cx.own(keys) => "This game has its own.",
                _ if cx.styled(keys) => "From the picture style.",
                _ => "Not changed for this game.",
            };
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
                    if setting && row.scope_line.is_none() && row.unavailable.is_none() {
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
    /// The controller check, to come back from.
    Check,
}

/// What the Controls section works on, besides the settings.
pub struct Devices<'a> {
    pub joy: &'a mut Joy,
    /// The game's bindings (None: the page is about every game).
    pub bindings: Option<&'a mut Bindings>,
}

/// The running game's picture with the settings as they are: the player
/// draws it into a texture while a page shows it.
#[derive(Clone, Copy, Debug)]
pub struct Live {
    pub texture: egui::TextureId,
    /// The game's picture in the texture, and its width over its height.
    pub uv: egui::Rect,
    pub aspect: f32,
}

/// The kit's handle for [`Live`].
pub(crate) const LIVE: u64 = 1;

struct Held {
    keys: Vec<&'static str>,
    values: GameSettings,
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
    /// The section the player last went to.
    chosen: Section,
    toasts: Vec<Toast>,
    /// The device pictures drawn so far (None: it would not load).
    art: std::collections::HashMap<crate::figure::Art, Option<egui::TextureHandle>>,
    /// The settings changed that are kept for the game's kind of cabinet
    /// (the others are the game's own): the caller takes them.
    pub kept: Vec<&'static str>,
    /// The settings the player took back, and where from: the caller takes
    /// them too.
    pub dropped: Vec<(Scope, &'static str)>,
    /// What a slider of Controls is being dragged to: the caller sees it, and
    /// saves it, once it is let go.
    held: Option<Held>,
    /// The devices' file is to be saved, likewise.
    save_devices: bool,
    /// Drawn as it is, for a picture: nothing is read, measured or changed.
    pub still: bool,
    /// The row with focus in the last frame.
    focused: Option<String>,
    /// The game's picture, if one is running behind the screen.
    pub live: Option<Live>,
    /// A game is running whose picture can be had, if a page asks.
    pub has_game: bool,
    /// The page shown has room for it (not at 4:3).
    room: bool,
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
        self.controls.fresh();
        (self.stand_in, self.stale) = (None, true);
        self.kit.set_source(if pad { Source::Pad } else { Source::Keys });
    }

    #[cfg(test)]
    pub fn controls_tab(&mut self, tab: usize) {
        self.controls.open_tab(tab);
    }

    #[cfg(test)]
    pub fn on(&self) -> (Section, bool, Option<&str>) {
        (self.section, self.kit.has_toast(controls::NOTICE), self.focused.as_deref())
    }

    #[cfg(test)]
    pub fn texture(&self, art: crate::figure::Art) -> Option<egui::TextureId> {
        self.art.get(&art)?.as_ref().map(|t| t.id())
    }

    #[cfg(test)]
    pub fn focus(&mut self, id: &str) {
        self.kit.focus(id);
    }

    /// A slider is being dragged: what it changes is not to be saved yet.
    pub fn dragging(&self) -> bool {
        self.kit.dragging()
    }

    #[cfg(test)]
    pub fn hold_slider(&mut self, id: &str) {
        self.kit.hold_slider(id);
    }

    #[cfg(test)]
    pub fn on_controls_tab(&self) -> usize {
        self.controls.open_on()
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
        self.caught.clear();
        self.back = None;
        self.held = None;
        (self.live, self.has_game, self.room) = (None, false, false);
    }

    /// What Controls holds back for a slider still being dragged, as if it
    /// had been let go: the values in `settings`, the keys in `kept`. For
    /// the caller to save before [`Pages::hide`]. The devices' own file is
    /// written here.
    pub fn let_go(&mut self, settings: &mut GameSettings, joy: &mut Joy) -> bool {
        if std::mem::take(&mut self.save_devices) {
            if let Err(e) = joy.save() {
                eprintln!("warning: the devices could not be saved: {e}");
            }
        }
        let Some(h) = self.held.take() else { return false };
        controls::lend(&h.values, settings);
        self.kept.extend(h.keys);
        true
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
    /// `waiting`: how many there are to set up. (On Controls its card says it.)
    pub fn notice(&mut self, said: &[Notice], waiting: u32, shown: bool) -> Option<String> {
        if said.is_empty() || shown && self.section == Section::Controls {
            return None;
        }
        let toast = self.controls.notice(said, waiting);
        if shown {
            self.toasts.push(toast);
            return None;
        }
        Some(toast.text)
    }

    /// The section the player last went to.
    pub fn chosen(&self) -> Section {
        self.chosen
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

    /// The page shown has the game's picture on it, so it is to be drawn.
    pub fn shows_picture(&self) -> bool {
        self.live.is_some() && self.section == Section::Picture && self.room
    }

    /// A preview is up for the game's picture, so there is to be a texture.
    pub fn wants_picture(&self) -> bool {
        self.has_game && self.room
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
            live: self.has_game,
        };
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
        let Out { page, wired } = out;
        let over = self.asking.then(|| {
            Over::Question(Question {
                title: "Factory settings".into(),
                sentence: "This game's high scores, records and settings are erased, and it starts again. Save slots, controls and reModel's settings are kept.".into(),
                buttons: ["Erase and reset".into(), "Keep them".into()],
                safe: 1,
            })
        });
        (Screen { layout: Layout::Page(page), over }, wired)
    }

    /// One frame: draw the page, apply what the player did to `settings` and
    /// `prefs`, ask for the rest in `actions`, and say whether to leave.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        prefs: &mut Prefs,
        view: &View,
        devices: Option<Devices>,
        actions: &mut Vec<Action>,
        picture: &mut PictureState,
    ) -> Option<Leave> {
        let now = Instant::now();
        let mut leave = None;
        let sections = Section::shown(view);
        if !sections.contains(&self.section) {
            self.section = Section::Picture;
        }
        match self.live {
            Some(l) => self.kit.set_picture_part(LIVE, l.texture, l.uv, l.aspect),
            None => self.kit.clear_picture(LIVE),
        }
        let on_controls = self.section == Section::Controls;
        let base = (on_controls || self.held.is_some()).then(|| settings.clone());
        if let Some(h) = &self.held {
            controls::lend(&h.values, settings);
        }
        let (built, wired) = self.build(settings, prefs, view);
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
                            never: cfg!(target_os = "macos"),
                        },
                        focused: focused.as_deref(),
                        now,
                    }),
                    _ => None,
                }
            };
        }
        let mut outcomes = Vec::new();
        let mut screen = None;
        let mut figure = None;
        let mut waiting = None;
        if let Some(mut v) = lent!(settings) {
            if on_controls {
                if !self.still {
                    self.kit.dismiss(controls::NOTICE);
                    if self.controls.has_noticed() {
                        outcomes.extend(self.controls.open_noticed(&mut v));
                    }
                    self.controls.choose_tab(&v);
                    outcomes.extend(self.controls.poll(&mut v));
                }
                screen = Some(self.controls.screen(&v));
                figure = self.controls.figure(&v);
            }
            waiting = Controls::attention(v.joy, v.b);
        }
        let mut screen = screen.unwrap_or(built);
        self.kit.set_figure(figure.map(|f| {
            // (The art is loaded once.)
            let art = f.art.and_then(|a| {
                let new =
                    || Some(ctx.load_texture(format!("figure-{a:?}"), crate::figure::load(a)?, Default::default()));
                self.art.entry(a).or_insert_with(new).as_ref().map(|t| t.id())
            });
            Box::new(move |p: &egui::Painter, r, s| f.draw(p, r, s, art)) as crate::kit::DrawFigure
        }));
        if let Layout::Page(p) = &mut screen.layout {
            note_link(self.section, p, view);
        }
        if let Layout::Page(p) = &mut screen.layout {
            dress(self.section, p, view, waiting);
        }
        if self.still {
            // (What the kit makes of the frame is dropped.)
            self.kit.show(ctx, &screen, &Input { pad: &[], back_held: 0.0 });
            self.focused = focused;
            if let Some(b) = base {
                *settings = b;
            }
            return None;
        }
        for t in self.toasts.drain(..) {
            self.kit.toast(ctx, t);
        }
        let pad = std::mem::take(&mut self.pad);
        let back_held = self.back.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        let shown = self.kit.show(ctx, &screen, &Input { pad: &pad, back_held });
        self.focused = self.kit.focused_row(&screen).map(String::from);
        let had = self.room;
        self.room = self.kit.has_picture_box() && self.section == Section::Picture;
        // The first frame with room for the picture: the next one draws it.
        if self.room != had {
            ctx.request_repaint();
        }
        // While Controls is up it measures and waits, with no input to wake it.
        if on_controls {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        let acted = !shown.events.is_empty();

        // What Controls makes of it; the rest is for the rows below.
        let mut events = Vec::new();
        for event in shown.events {
            match lent!(settings) {
                Some(mut v) if event == Event::ToastButton(controls::NOTICE.into()) => {
                    self.section = Section::Controls;
                    outcomes.extend(self.controls.open_noticed(&mut v));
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
        let mut keep = Vec::new();
        for o in outcomes {
            match o {
                Outcome::Focus(id) => self.kit.focus(&id),
                Outcome::Toast(t) => self.kit.toast(ctx, t),
                Outcome::Keep(keys) => keep.extend(keys),
                Outcome::Drop(scope, keys) => {
                    self.dropped.extend(keys.into_iter().map(|k| (scope, k)));
                    self.stale = true;
                }
                Outcome::SaveDevices => self.save_devices = true,
                Outcome::KeepBindings => actions.push(Action::Bindings),
                Outcome::TestRumble => actions.push(Action::TestRumble(settings.ff_gain)),
                Outcome::Check => leave = Some(Leave::Check),
                Outcome::Leave => leave = Some(Leave::Back),
                Outcome::Pass(e) => events.push(e),
            }
        }
        let was = settings.preset;
        let game = view.game;
        let mut target =
            Target { s: settings, prefs, actions, picture, game, goto: None, fine: false, ask_factory: false };
        let mut changed = false;
        for event in events {
            let (id, did) = match event {
                // (B or Esc on the question closes it: the kit says Close.)
                Event::Back | Event::Close if self.asking => {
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
                    self.section = sections[i.min(sections.len() - 1)];
                    self.chosen = self.section;
                    self.stale = true;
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
                    let w = wired.iter().find(|w| w.id == id);
                    let (Some(w), Some(inherit)) = (w, view.inherit) else { continue };
                    match w.keys {
                        [] => continue,
                        // One key holds every value of the look: only this
                        // row's goes back.
                        ["look_tuning"] => {
                            match inherit.system.look_tuning.get(&id) {
                                Some(v) => target.s.look_tuning.insert(id.clone(), v.clone()),
                                None => target.s.look_tuning.remove(&id),
                            };
                            changed = true;
                        }
                        // Taken out, not written back: the value is then
                        // what the layers under the game's give.
                        keys => target.actions.push(Action::ResetKeys(keys.to_vec())),
                    }
                    let toast = Toast {
                        id: "removed".into(),
                        word: "Removed".into(),
                        text: "This game's own setting".into(),
                        button: None,
                    };
                    self.kit.toast(ctx, toast);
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
        // The next frame shows what changed. With nothing done, egui rests.
        if acted || changed {
            ctx.request_repaint();
        }
        let leave = target.goto.map(Leave::To).or(leave);
        // A slider being dragged changes its value many times a second: it is
        // saved, and where it is set looked up, once it is let go.
        let dragging = self.kit.dragging() && leave.is_none();
        let mut keys = self.held.take().map(|h| h.keys).unwrap_or_default();
        keys.extend(keep);
        keys.sort_unstable();
        keys.dedup();
        match base {
            Some(base) if dragging && !keys.is_empty() => {
                self.held = Some(Held { keys, values: settings.clone() });
                controls::lend(&base, settings);
            }
            _ if !keys.is_empty() => {
                self.kept.extend(keys);
                self.stale = true;
            }
            _ => {}
        }
        if let Some(joy) = joy {
            if !dragging && std::mem::take(&mut self.save_devices) {
                if let Err(e) = joy.save() {
                    let text = e.to_string();
                    self.kit.toast(ctx, Toast { id: "devices".into(), word: "Failed:".into(), text, button: None });
                }
            }
            if leave.is_some() {
                self.controls.close(joy);
            }
        }
        leave
    }
}

/// A link game keeps what it started with, and hides those rows: the first
/// row of a section that lost some says so.
fn note_link(section: Section, page: &mut Page, view: &View) {
    let fixed = view.running || view.link.is_some();
    if !fixed || !matches!(section, Section::Speed | Section::Game) {
        return;
    }
    let first = page.groups.iter_mut().flat_map(|g| &mut g.entries).find_map(|e| match e {
        Entry::Row(row) => Some(row),
        _ => None,
    });
    if let Some(row) = first {
        row.help = format!("{} Some settings are fixed during link play.", row.help).trim_start().into();
    }
}

/// The heading, the sections and who the settings are for.
fn dress(section: Section, page: &mut Page, view: &View, waiting: Option<u32>) {
    page.heading = "Settings".into();
    let tab = |s: &Section| Tab { label: s.label().into(), attention: waiting.filter(|_| *s == Section::Controls) };
    let shown = Section::shown(view);
    page.sections = shown.iter().map(tab).collect();
    page.section = shown.iter().position(|x| *x == section).unwrap_or(0);
    page.who = title(view).unwrap_or("Every game").into();
}

/// The game the settings are for.
fn title<'a>(view: &View<'a>) -> Option<&'a str> {
    view.playing.or(view.game.map(|g| g.title))
}
