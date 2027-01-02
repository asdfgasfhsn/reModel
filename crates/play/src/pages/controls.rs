//! The settings screen's Controls section: devices, what each input is set
//! to, the tuning, and setting a wheel up step by step.
//!
//! [`Controls`] holds what the page itself remembers; everything else is
//! read from [`View`] each frame. The caller, once a frame while the page is
//! up: [`Controls::poll`], then the kit with [`Controls::screen`], then
//! [`Controls::apply`] for each event. Both give [`Outcome`]s: what only the
//! caller can do. [`Controls::close`] when it is put away. Keys and pad
//! presses go to [`Controls::pressed`] while [`Controls::listens`].
//! [`super::Pages`] is that caller.

mod binds;
mod devices;
mod find;
mod force;
#[cfg(test)]
pub mod force_scenes;
#[cfg(test)]
mod force_tests;
mod picture;
#[cfg(test)]
pub mod scenes;
mod setup;
mod sticks;
#[cfg(test)]
mod tests;
mod tune;
mod wheel_setup;
pub use force::paused as force_paused;
#[cfg(test)]
pub use force::ROW as FORCE_ROW;
pub use tune::{lend, KEYS as TUNED};

use crate::controls::PadLive;
use crate::figure::Figure;
use crate::joy::source::Id;
use crate::joy::wheels::Kind as Wheels;
use crate::joy::which::WhoAsk;
use crate::joy::{CaptureState, Class, ClassSel, How, Joy, Notice, Refused, Target, Token};
use crate::kit::spec::*;
use crate::kit::{Event, Screen, Toast};
use crate::settings::scoped::Place;
use crate::settings::GameSettings;
use crate::steer::SteerFilter;
pub use binds::kind_line;
use binds::{Bind, Opt};
use romset::bindings::joy::DeviceKey;
use romset::bindings::Capture as Pressed;
use romset::scopes::Scope;
use romset::{Bindings, Cabinet};
use setup::Setup;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// What the page is about, lent for one call.
pub struct View<'a> {
    pub joy: &'a mut Joy,
    /// The game's bindings; with no game, [`stand_in`]'s.
    pub b: &'a mut Bindings,
    pub settings: &'a mut GameSettings,
    /// The game's name; None: the page is about every game.
    pub game: Option<&'a str>,
    /// The game's lever aims a sight (`romset::games::model3::lever_sight`).
    pub lever_sight: bool,
    /// A game is running under the screen. Settings names no game
    /// (`game` is None there) but may be open over one.
    pub running: bool,
    /// Players are set for the game ([`crate::menu::View::players_set`]).
    pub players_set: bool,
    pub pad: PadLive,
    pub rumble: Rumble,
    /// The wheel's force feedback.
    pub force: &'a mut crate::wheel_force::Force,
    /// The row with focus ([`crate::kit::Kit::focused_row`]).
    pub focused: Option<&'a str>,
    pub now: Instant,
}

/// What is known of rumble: the pad and the game.
#[derive(Clone, Debug, Default)]
pub struct Rumble {
    /// The pad it goes to, if a connected one can, and its seat (from 1;
    /// none: it is the last one used).
    pub pad: Option<String>,
    pub player: Option<usize>,
    /// The game's name and whether it sends force feedback; None: no game.
    pub sends: Option<(String, bool)>,
    pub testing: bool,
    /// Not on this system: the page only says so.
    pub never: bool,
}

/// What the caller does for the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Focus this row or device card.
    Focus(String),
    /// Focus this button of a step.
    FocusButton(usize),
    Toast(Toast),
    /// These settings were changed in `View::settings`: keep them.
    Keep(Vec<&'static str>),
    /// Say nothing of these settings any more where they are set.
    Drop(Scope, Vec<&'static str>),
    /// Give the game Settings' values for these as its own: the kind's or
    /// board's line they come from stays.
    Own(Vec<&'static str>),
    /// Show the page for this kind of cabinet.
    Kind(Cabinet),
    /// What is known of the devices was changed: save it (once a slider is let
    /// go).
    SaveDevices,
    /// The game's own bindings may have changed: keep them too. (What is for
    /// every game of the kind is kept already.)
    KeepBindings,
    TestRumble,
    /// Open the crosshairs' settings.
    Crosshair,
    /// Open the controller check.
    Check,
    /// Back, from the page's top.
    Leave,
    /// Not the page's own.
    Pass(Event),
}

/// The kind of game the page is about when it is about no game.
pub const STAND_IN: Cabinet = Cabinet::Driving;

/// The bindings the page shows with no game: a driving game's, as set up for
/// all of them.
#[cfg(test)]
pub fn stand_in(joy: &Joy) -> Bindings {
    stand_in_for(joy, &romset::games::DAYTONA)
}

/// [`stand_in`] for the kind of `game`, which stands for it.
pub fn stand_in_for(joy: &Joy, game: &'static romset::Game) -> Bindings {
    let mut b = Bindings::defaults(&game.controls);
    b.set_profile(joy.profile(game.cabinet), romset::bindings::RESERVED_KEYS);
    b
}

/// The id of the row that chooses the kind of cabinet, with no game.
pub const KIND_ROW: &str = "controls-kind";

/// The kinds, in the order offered, each as the chooser names it.
const KINDS: [(Cabinet, &str); 8] = [
    (Cabinet::Driving, "Driving games"),
    (Cabinet::Handlebar, "Handlebar games"),
    (Cabinet::RideOn, "Ride-on games"),
    (Cabinet::Gun, "Gun games"),
    (Cabinet::TwinStick, "Twin stick games"),
    (Cabinet::StickAndButtons, "Arcade stick games"),
    (Cabinet::FlightStick, "Flight games"),
    (Cabinet::Special, "Other games"),
];

/// For each kind of cabinet among `games`, the game whose inputs stand for it
/// (the one with most of the kind's: the first of equals), in the order the
/// chooser has them.
pub fn kinds_of(games: &[&'static romset::Game]) -> Vec<&'static romset::Game> {
    let inputs = |g: &&'static romset::Game| {
        let b = Bindings::defaults(&g.controls);
        b.slots().iter().filter(|s| b.role_slot(s.0).is_some()).count()
    };
    let of = |kind: Cabinet| {
        let all = games.iter().copied().filter(|g| g.cabinet == kind);
        // (`max_by_key` takes the last of equals.)
        all.rev().max_by_key(inputs)
    };
    KINDS.iter().filter_map(|k| of(k.0)).collect()
}

/// The id of the toast about a device ([`Controls::notice`]).
pub const NOTICE: &str = "controls-device";

/// The sub-tabs.
/// The Controls tabs that are a device's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceTab {
    /// The game's kind's own: wheels, guns, sticks.
    Devices,
    Pad,
    Keys,
}

const DEVICES: usize = 0;
const PAD: usize = 1;
const KEYS: usize = 2;
const SHORTCUTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sub {
    /// The devices that wait, when they are many; those ignored.
    Waiting,
    Ignored,
    /// What a device is ([`Controls::asked`]).
    What,
    /// The same of a wheel we know: play now, or set it up fully.
    Found,
    /// Every device, to set up as a wheel or pedals.
    Every,
    Wheel,
    Steering,
    Response,
    Rumble,
    Force,
    /// The games whose force is a preview.
    Previews,
}

/// Waiting for an input.
#[derive(Clone, Debug)]
struct Listen {
    row: Bind,
    add: bool,
    /// It has moved enough: let go; or it may have been held: once more.
    let_go: bool,
    again: bool,
}

/// A tried controller that does nothing this long ends the try.
const TRY_IDLE: Duration = Duration::from_secs(30);

/// Trying a controller: everything it sends is shown, and moves nothing.
#[derive(Clone, Debug, PartialEq)]
enum Try {
    Pad,
    /// The named devices there when it began.
    Devices(Vec<DeviceKey>),
}

/// A question over the page.
#[derive(Clone, Debug)]
enum Ask {
    Which(WhoAsk),
    /// Joy's capture holds what was moved.
    Captured(String),
    /// A pad's input, to be bound by the pad's name.
    Named {
        target: Target,
        token: Token,
        add: bool,
        text: String,
    },
    /// The input chosen to stop wheel force is used by the game.
    Stop {
        stop: crate::wheel_force::Stop,
        text: String,
    },
}

#[derive(Default)]
pub struct Controls {
    tab: usize,
    sub: Option<Sub>,
    /// The device it is asked of.
    asked: Option<DeviceKey>,
    listen: Option<Listen>,
    trying: Option<Try>,
    /// What the tried controller last did, and when.
    tried: Option<(Instant, Vec<f32>)>,
    ask: Option<Ask>,
    setup: Option<Setup>,
    sticks: Option<sticks::Sticks>,
    /// Wheel force's stop row waits for a key or button, or its step does.
    stop_listen: bool,
    stop_step: bool,
    /// The first run is at its direction step, and what was seen of the push
    /// asked about.
    direction: Option<Option<crate::wheel_force::Saw>>,
    /// Its other steps: which, and at the stop step what its push is doing.
    step: Option<(usize, Option<std::mem::Discriminant<crate::wheel_force::Push>>)>,
    /// What the wheel can do, as of the last poll.
    offer: Option<crate::wheel_force::Offer>,
    /// Where each setting is changed, if it is ([`Controls::refresh`]).
    places: BTreeMap<&'static str, Place>,
    /// The page is one game's ([`Controls::refresh`]): X changes only it.
    of_game: bool,
    /// With no game: the kinds of cabinet to choose from, and the one shown.
    pub(super) kinds: Vec<Cabinet>,
    pub(super) kind: Option<Cabinet>,
    /// The screen was opened: which tab is not chosen yet.
    choose: bool,
    /// A notice was given and not looked at; the device it named, if one.
    noticed: bool,
    named: Option<DeviceKey>,
    filter: SteerFilter,
    stepped: Option<Instant>,
    /// The pad's sticks as the game would get them.
    smoothed: [f32; 8],
}

fn toast(id: &str, word: &str, text: impl Into<String>) -> Outcome {
    Outcome::Toast(Toast { id: format!("controls-{id}"), word: word.into(), text: text.into(), button: None })
}

/// Where a set-up's bindings go: over a game, to that game alone.
fn writes(game: Option<&str>) -> crate::joy::Scope {
    if game.is_some() {
        crate::joy::Scope::Game
    } else {
        crate::joy::Scope::Kind
    }
}

/// Keep what is set for every game of the kind; the caller keeps the game's.
fn save(v: &mut View) -> Vec<Outcome> {
    let mut out = vec![Outcome::KeepBindings];
    if let Err(e) = v.joy.save() {
        out.push(toast("save", "Failed:", e.to_string()));
    }
    out
}

impl Controls {
    /// How many devices wait for the player: the section's count.
    pub fn attention(joy: &Joy, b: &Bindings) -> Option<u32> {
        let n = devices::cards(joy, b).iter().filter(|c| c.info.state.waits()).count() as u32;
        (n > 0).then_some(n)
    }

    /// With no game: which kind of cabinet the page is about.
    fn kind_row(&self, v: &View) -> Row {
        let name = |k: &Cabinet| KINDS.iter().find(|n| n.0 == *k).map_or("", |n| n.1);
        let choices = self.kinds.iter().map(|k| name(k).to_string()).collect();
        let at = self.kinds.iter().position(|k| Some(*k) == v.b.kind()).unwrap_or(0);
        // (A list: the kinds are those of the games found.)
        Row::new(KIND_ROW, "Controls for", Control::List { choices, at }).help(
            "Which kind of cabinet this page sets. What is set here is for every game of the kind that has \
             nothing of its own.",
        )
    }

    /// The page was opened, or a setting saved: look up where each is set.
    /// (It goes through every game: not for every frame.)
    pub fn refresh(&mut self, settings: &mut crate::settings::Settings, set: Option<&str>) {
        self.places.clear();
        self.of_game = set.is_some();
        for key in tune::KEYS {
            if let Some(place) = settings.winner(set, self.kind.unwrap_or(STAND_IN), key) {
                self.places.insert(key, place);
            }
        }
    }

    /// What to say of a device that was used and does nothing yet. Its
    /// button opens the page on it ([`Controls::open_noticed`]).
    pub fn notice(&mut self, said: &[Notice], waiting: u32) -> Toast {
        let last = said.last();
        self.noticed = true;
        self.named = last.filter(|_| waiting <= 1).map(|n| n.device);
        Toast {
            id: NOTICE.into(),
            word: if said.len() == 1 { "New controller:" } else { "New controllers:" }.into(),
            text: last.map(|n| n.text(waiting)).unwrap_or_default(),
            button: Some("Set up".into()),
        }
    }

    /// Open the page on the device last noticed.
    pub fn open_noticed(&mut self, v: &mut View) -> Vec<Outcome> {
        // (What a set-up under way has found is kept.)
        let mut out = self.leave_setup(v);
        self.close(v.joy);
        (self.tab, self.sub, self.choose) = (DEVICES, None, false);
        if self.wheel_elsewhere(v) {
            // (Still noticed: it goes on from there once that page is up.)
            out.push(Outcome::Kind(Cabinet::Driving));
            return out;
        }
        self.noticed = false;
        let key = self.named.take().or_else(|| devices::first_waiting(v));
        if let Some(id) = key.and_then(|k| self.show_card(k, v)) {
            out.push(Outcome::Focus(id));
        }
        out
    }

    /// A wheel or pedals we know wait (those named, if one device was), and the
    /// page is about a kind that has no use for them, as after a gun game.
    fn wheel_elsewhere(&self, v: &View) -> bool {
        if v.game.is_some() || setup::steers(v.b.kind()) || !self.kinds.contains(&Cabinet::Driving) {
            return false;
        }
        let b = stand_in_for(v.joy, &romset::games::DAYTONA);
        let cards = devices::cards(v.joy, &b);
        let waits = |k: DeviceKey| cards.iter().any(|c| c.key == k && c.info.state.waits());
        let known =
            |d: &crate::joy::DeviceInfo| d.listed.is_some_and(|k| matches!(k.kind, Wheels::Wheel | Wheels::Pedals));
        let told = |d: &crate::joy::DeviceInfo| self.named.is_none_or(|n| n == d.key);
        v.joy.devices(None).iter().any(|d| told(d) && known(d) && waits(d.key))
    }

    /// The page is put away: nothing listens or measures any more.
    pub fn close(&mut self, joy: &mut Joy) {
        self.quiet(joy);
        if self.setup.take().is_some() {
            joy.calibrate_cancel();
        }
        joy.end_setup();
        self.sticks = None;
        (self.stop_listen, self.stop_step) = (false, false);
        self.filter.reset();
        self.stepped = None;
    }

    /// The Stop key row waits no longer.
    pub fn stop_waiting(&mut self) {
        self.stop_listen = false;
    }

    /// Stop waiting for an input, and drop the question about one.
    fn quiet(&mut self, joy: &mut Joy) {
        if self.listen.take().is_some() || self.ask.is_some() {
            joy.capture_cancel();
        }
        self.ask = None;
        self.stop_listen = false;
        self.trying = None;
        self.tried = None;
    }

    /// A controller is being tried ([`Controls::listens`] too).
    pub fn tries(&self) -> bool {
        self.trying.is_some()
    }

    /// The window was left: what was held may never be heard to be let go.
    pub fn end_try(&mut self) {
        self.trying = None;
    }

    /// Keys and pad presses are the page's: the caller sends them to
    /// [`Controls::pressed`], and none to the kit as a move. (Holding B
    /// still is the kit's.) Not with a question up: its buttons are the
    /// kit's. (A press on one of the two controllers asked about never gets
    /// here: `Joy::who_pad` has it.)
    pub fn listens(&self) -> bool {
        let stop = self.wants_stop() && self.ask.is_none();
        self.trying.is_some() || self.asks_pads() || self.listen.is_some() && self.ask.is_none() || stop
    }

    /// It is a key that is waited for.
    pub fn listens_to_keys(&self) -> bool {
        self.wants_stop() && self.ask.is_none()
            || self.listen.as_ref().is_some_and(|l| l.row.class == ClassSel::Keyboard)
    }

    /// The settings screen was opened: start at the top. A device noticed is
    /// still to be shown.
    pub fn fresh(&mut self) {
        *self = Controls { noticed: self.noticed, named: self.named, choose: true, ..Controls::default() };
    }

    /// A device was noticed and not looked at yet.
    pub fn has_noticed(&self) -> bool {
        self.noticed
    }

    /// Shown for the first time since the screen was opened: start on what the
    /// player has. A press on a pad on the devices' tab would bind it by its
    /// name.
    pub fn choose_tab(&mut self, v: &View) {
        if !std::mem::take(&mut self.choose) {
            return;
        }
        let on: Vec<_> = v.joy.devices(Some(v.b)).into_iter().filter(|d| d.connected).collect();
        // (One that is for another kind of game, or was never set up, is not
        // what they play this with.)
        let used = |d: &crate::joy::DeviceInfo| d.class == Class::Named && devices::in_use(v.joy, v.b, d.key);
        self.tab = if on.iter().any(used) || sticks::set(v) {
            DEVICES
        } else if v.pad.connected || on.iter().any(|d| d.class == Class::Pad) {
            PAD
        } else {
            KEYS
        };
    }

    /// Show `tab`, whatever the player last used.
    pub fn show_tab(&mut self, tab: DeviceTab) {
        let at = match tab {
            DeviceTab::Devices => DEVICES,
            DeviceTab::Pad => PAD,
            DeviceTab::Keys => KEYS,
        };
        (self.tab, self.sub, self.choose) = (at, None, false);
    }

    #[cfg(test)]
    pub fn open_on(&self) -> usize {
        self.tab
    }

    #[cfg(test)]
    pub fn open_tab(&mut self, tab: usize) {
        (self.tab, self.sub, self.choose) = (tab, None, false);
    }

    /// Whether the controller being tried has done nothing for [`TRY_IDLE`]:
    /// then it ends, so one with no working B or Guide gets out too.
    fn left_alone(&mut self, v: &View) -> bool {
        let now = match &self.trying {
            None => {
                self.tried = None;
                return false;
            }
            Some(Try::Pad) => v.pad.axes.iter().copied().chain([v.pad.held as f32]).collect::<Vec<_>>(),
            Some(Try::Devices(_)) => {
                self.device_meters(v).map_or_else(Vec::new, |m| m.meters.iter().map(|m| m.value).collect())
            }
        };
        // (A pedal or a worn stick is never quite still.)
        let same = |was: &[f32]| was.len() == now.len() && was.iter().zip(&now).all(|(a, b)| (a - b).abs() <= 0.05);
        match &self.tried {
            Some((at, was)) if same(was) => v.now.saturating_duration_since(*at) >= TRY_IDLE,
            _ => {
                self.tried = Some((v.now, now));
                false
            }
        }
    }

    /// Time passing, once a frame, before the page is drawn.
    pub fn poll(&mut self, v: &mut View) -> Vec<Outcome> {
        self.step_filter(v);
        // What is tried was unplugged.
        let gone = match &self.trying {
            Some(Try::Pad) => !v.pad.connected,
            Some(Try::Devices(keys)) => !keys.iter().all(|k| devices::connected(v, *k)),
            None => false,
        };
        if gone || self.left_alone(v) {
            self.trying = None;
        }
        // The devices of a sub-page can all be gone: back to the page.
        let gone = match self.sub {
            Some(Sub::Waiting) => devices::first_waiting(v).is_none(),
            Some(Sub::Ignored) => !devices::any_ignored(v),
            Some(Sub::What | Sub::Found) => !self.asked.is_some_and(|k| devices::connected(v, k)),
            _ => false,
        };
        if gone {
            (self.sub, self.asked) = (None, None);
            return Controls::first_button(v).map(Outcome::Focus).into_iter().collect();
        }
        let force = self.poll_force(v);
        if !force.is_empty() {
            return force;
        }
        if v.force.run().is_some() {
            return Vec::new();
        }
        if matches!(self.sub, Some(Sub::Force | Sub::Previews)) && v.force.here().is_none() {
            self.sub = None;
        }
        if self.setup.is_some() {
            return self.poll_setup(v);
        }
        if self.sticks.is_some() {
            return self.poll_sticks(v);
        }
        let Some(l) = &mut self.listen else { return Vec::new() };
        if l.row.class != ClassSel::Named || matches!(self.ask, Some(Ask::Named { .. })) {
            return Vec::new();
        }
        let name = l.row.said();
        let state = v.joy.capture_poll(v.b, v.now);
        if let CaptureState::Waiting { let_go, again, .. } = state {
            (l.let_go, l.again) = (let_go, again);
            self.ask = None;
            return Vec::new();
        }
        self.heard(state, &name, v)
    }

    /// A capture went on.
    fn heard(&mut self, state: CaptureState, name: &str, v: &mut View) -> Vec<Outcome> {
        self.ask = match &state {
            CaptureState::Which(who) => Some(Ask::Which(who.clone())),
            CaptureState::Conflict { text, .. } => Some(Ask::Captured(text.clone())),
            _ => None,
        };
        if self.ask.is_some() {
            return Vec::new();
        }
        self.listen = None;
        match state {
            CaptureState::Bound { .. } => save(v),
            CaptureState::Lost(device) => vec![toast("bind", "Stopped:", format!("{device} was unplugged"))],
            CaptureState::TimedOut => vec![toast("bind", "Nothing set:", format!("nothing moved for {name}"))],
            _ => vec![toast("bind", "Nothing set:", format!("that can't be used for {name}"))],
        }
    }

    /// A key or a pad's button or stick, while [`Controls::listens`]. `id`:
    /// the pad it is from.
    pub fn pressed(&mut self, id: Option<Id>, c: &Pressed, v: &mut View) -> Vec<Outcome> {
        if self.sticks.is_some() {
            return self.stick_pressed(id, c, v);
        }
        if self.wants_stop() && self.ask.is_none() {
            return self.stop_key_pressed(c, v);
        }
        let Some(l) = self.listen.clone().filter(|_| self.ask.is_none()) else { return Vec::new() };
        let done = match (l.row.class, c) {
            (ClassSel::Named, Pressed::Key(_)) => return Vec::new(),
            (ClassSel::Named, c) => {
                let token = id.and_then(|id| v.joy.pad_token(id, c, l.row.analog));
                let (Some(token), Some(target)) = (token, l.row.target()) else { return Vec::new() };
                // (The question shows at the next poll of the capture.)
                if v.joy.pad_first(token.device.model, target, v.b) {
                    return Vec::new();
                }
                let how = How { take: false, add: l.add };
                match v.joy.bind(&target, Token::Joy(token), how, v.b) {
                    Err(Refused::Conflict { text, .. }) => {
                        self.ask = Some(Ask::Named { target, token: Token::Joy(token), add: l.add, text });
                        return Vec::new();
                    }
                    Err(Refused::No(e)) => Err(e.to_string()),
                    Ok(()) => {
                        v.joy.capture_cancel();
                        Ok(true)
                    }
                }
            }
            (class, c) if (class == ClassSel::Keyboard) != matches!(c, Pressed::Key(_)) => return Vec::new(),
            (_, c) => l.row.put(c, l.add, v),
        };
        match done {
            // (A stick on its way to a button is no answer.)
            Ok(false) => Vec::new(),
            Err(why) => vec![toast("bind", "Not that one:", why)],
            Ok(true) => {
                self.listen = None;
                let mut out = save(v);
                if let Some(also) = l.row.also(c, v.b) {
                    out.push(toast("also", "Shared:", also));
                }
                out
            }
        }
    }

    /// The screen as it is now.
    pub fn screen(&self, v: &View) -> Screen {
        if let Some(s) = &self.setup {
            return Screen { layout: Layout::Steps(s.steps(v)), over: None };
        }
        if let Some(s) = &self.sticks {
            return Screen { layout: Layout::Steps(self.stick_steps(s, v)), over: None };
        }
        if let Some(s) = self.run_steps(v) {
            let over = self.ask.as_ref().map(|a| Over::Question(self.question(a)));
            return Screen { layout: Layout::Steps(s), over };
        }
        let mut p = Page {
            sub_tabs: vec![
                Tab { label: binds::tab_name(v.b.kind()).into(), attention: Controls::attention(v.joy, v.b) },
                Tab::new("Pad"),
                Tab::new("Keyboard"),
                Tab::new("Shortcuts"),
            ],
            sub_tab: self.tab,
            who: v.game.unwrap_or("Every game").into(),
            stage: true,
            ..Page::default()
        };
        if let Some(sub) = self.sub {
            p.sub_tabs = Vec::new();
            self.sub_page(sub, v, &mut p);
        } else {
            match self.tab {
                SHORTCUTS => p.groups = tune::shortcuts(v.pad.style),
                KEYS => p.groups = self.bind_groups(ClassSel::Keyboard, v),
                PAD => {
                    p.groups = self.bind_groups(ClassSel::Pad, v);
                    Controls::add_crosshair(v, &mut p);
                    let mut links = self.pad_links(v);
                    if v.pad.connected {
                        links.insert(0, Entry::Row(self.try_row(ClassSel::Pad, v)));
                    }
                    if !links.is_empty() {
                        p.groups.push(Group::new("Every pad", links));
                    }
                    p.meters = self.pad_meters(v, None);
                    // At 4:3 they leave too few rows; while one waits they
                    // show that the pad is heard.
                    p.meters_folded_narrow = self.listen.is_none() && self.trying.is_none();
                }
                _ => {
                    self.waiting_group(v, &mut p);
                    sticks::add_top(v, &mut p);
                    p.groups.extend(self.bind_groups(ClassSel::Named, v));
                    Controls::add_crosshair(v, &mut p);
                    self.try_device(v, &mut p);
                    self.device_groups(v, &mut p);
                    p.meters = self.device_meters(v);
                }
            }
            p.meters_needed = self.listen.is_some() || self.trying.is_some();
            if v.game.is_none() && self.tab != SHORTCUTS && self.kinds.len() > 1 {
                let row = Entry::Row(self.kind_row(v));
                // With what stands untitled at the top, if something does (the
                // devices that wait): a group more is one too many.
                let open = |g: &&mut Group| {
                    let binding =
                        |e: &Entry| matches!(e, Entry::Row(r) if matches!(r.control, Control::Binding { .. }));
                    g.title.is_none()
                        && g.entries.len() < crate::kit::limits::GROUP_ROWS
                        && !g.entries.iter().all(binding)
                };
                match p.groups.first_mut().filter(open) {
                    Some(g) => g.entries.insert(0, row),
                    None => p.groups.insert(0, Group::new("", vec![row])),
                }
            }
            // By how often each is used: to start over is the last.
            if let Some(class) = [ClassSel::Named, ClassSel::Pad, ClassSel::Keyboard].get(self.tab) {
                p.groups.push(binds::reset_group(*class, v));
            }
            if let Some(f) = self.figure(v) {
                p.figure = Some(f.height());
                // Its axis' meters, or who is there: not both beside a picture.
                p.meters_folded = self.trying.is_none() && !v.focused.is_some_and(|id| self.is_analog(id, v));
                if !p.meters_folded && p.meters.is_some() {
                    p.devices.clear();
                }
            }
        }
        Screen { layout: Layout::Page(p), over: self.ask.as_ref().map(|a| Over::Question(self.question(a))) }
    }

    /// The picture of what the tab is about, if there is one.
    pub fn figure(&self, v: &View) -> Option<Figure> {
        let class = [ClassSel::Named, ClassSel::Pad, ClassSel::Keyboard].get(self.tab)?;
        let on = self.setup.is_none() && self.sticks.is_none() && self.sub.is_none();
        on.then(|| picture::figure(v, *class, self.listen.is_some() || self.trying.is_some())).flatten()
    }

    fn is_analog(&self, id: &str, v: &View) -> bool {
        self.row(id, v).is_some_and(|r| r.analog)
    }

    fn question(&self, ask: &Ask) -> Question {
        let row = self.listen.as_ref().map_or(String::new(), |l| l.row.said());
        match ask {
            Ask::Which(who) => Question {
                title: "Which one is which?".into(),
                sentence: if who.wrong {
                    who.text()
                } else {
                    format!("There are two of {}. Press a button on the one for: {}.", who.name, who.does)
                },
                buttons: ["Keep this order".into(), "Swap them".into()],
                safe: 0,
                ..Question::default()
            },
            Ask::Stop { text, .. } => Controls::stop_question(text),
            Ask::Captured(text) | Ask::Named { text, .. } => Question {
                title: "Already in use".into(),
                sentence: format!("{text}. Use it for {row} instead?"),
                buttons: ["Leave it".into(), format!("Use for {row}")],
                safe: 0,
                ..Question::default()
            },
        }
    }

    /// Answer the question: its safe side, or the other.
    fn answer(&mut self, yes: bool, v: &mut View) -> Vec<Outcome> {
        let name = self.listen.as_ref().map(|l| l.row.said()).unwrap_or_default();
        match self.ask.take() {
            Some(Ask::Stop { stop, .. }) => self.stop_answer(stop, yes, v),
            // The wait for an input goes on by itself.
            Some(Ask::Which(who)) if yes => match v.joy.swap(who.model) {
                Ok(()) => Vec::new(),
                Err(e) => vec![toast("which", "Failed:", e.to_string())],
            },
            Some(Ask::Which(who)) => {
                v.joy.who_cancel(who.model);
                Vec::new()
            }
            Some(Ask::Captured(_)) => {
                let state = v.joy.capture_answer(yes, v.b);
                if yes {
                    return self.heard(state, &name, v);
                }
                self.listen = None;
                Vec::new()
            }
            Some(Ask::Named { target, token, add, .. }) => {
                self.listen = None;
                v.joy.capture_cancel();
                match yes.then(|| v.joy.bind(&target, token, How { take: true, add }, v.b)) {
                    None => Vec::new(),
                    Some(Ok(())) => save(v),
                    Some(Err(Refused::No(e))) => vec![toast("bind", "Failed:", e.to_string())],
                    Some(Err(Refused::Conflict { text, .. })) => vec![toast("bind", "Failed:", text)],
                }
            }
            None => Vec::new(),
        }
    }

    fn listen_to(&mut self, row: Bind, add: bool, v: &mut View) {
        self.quiet(v.joy);
        if let (ClassSel::Named, Some(target)) = (row.class, row.target()) {
            if add {
                v.joy.capture_add(target, v.b, v.now);
            } else {
                v.joy.capture_start(target, v.b, v.now);
            }
        }
        self.listen = Some(Listen { row, add, let_go: false, again: false });
    }

    /// The binding row called `id`, as it is now.
    fn row(&self, id: &str, v: &View) -> Option<Bind> {
        let class = [ClassSel::Named, ClassSel::Pad, ClassSel::Keyboard].into_iter().find(|c| binds::is(id, *c))?;
        binds::rows(v, class).into_iter().find(|r| r.id == id)
    }

    /// The player did something.
    pub fn apply(&mut self, e: Event, v: &mut View) -> Vec<Outcome> {
        match e {
            Event::Button(i) if self.ask.is_some() => return self.answer(i == 1, v),
            Event::Close if self.ask.is_some() => return self.answer(false, v),
            Event::Button(i) if v.force.run().is_some() => return self.run_button(i, v),
            Event::Back if v.force.run().is_some() => return self.leave_run(v),
            Event::Activate(ref id) if self.push_again(id, v) => {}
            Event::Set(ref id, ref value) if v.force.run().is_some() => {
                return self.set_force(id, value, v).unwrap_or_default();
            }
            Event::Button(i) if self.setup.is_some() => return self.setup_button(i, v),
            Event::Back if self.setup.is_some() => return self.leave_setup(v),
            Event::PreviousStep if self.setup.is_some() => return self.setup_back(v),
            Event::Button(i) if self.sticks.is_some() => return self.stick_button(i, v),
            Event::Back if self.sticks.is_some() => return self.leave_sticks(v),
            Event::Back => {
                self.quiet(v.joy);
                let from = match self.sub.take() {
                    Some(Sub::Waiting) => "more-devices",
                    Some(Sub::Ignored) => "ignored-devices",
                    Some(Sub::Every) => devices::EVERY,
                    Some(Sub::What | Sub::Found) => {
                        let id = self.asked.take().and_then(|k| self.show_card(k, v));
                        return id.map(Outcome::Focus).into_iter().collect();
                    }
                    Some(Sub::Wheel) => "tuning",
                    Some(Sub::Steering) => "steering",
                    Some(Sub::Response) => "response",
                    Some(Sub::Rumble) => "rumble",
                    Some(Sub::Force) => force::ROW,
                    Some(Sub::Previews) => {
                        self.sub = Some(Sub::Force);
                        force::PREVIEWS
                    }
                    None => return vec![Outcome::Leave],
                };
                return vec![Outcome::Focus(from.into())];
            }
            Event::SubTab(i) => {
                self.quiet(v.joy);
                (self.tab, self.sub) = (i.min(SHORTCUTS), None);
            }
            Event::Listen(id) if Controls::is_stop_row(&id) => {
                self.quiet(v.joy);
                self.force_listen(true, v);
            }
            Event::CancelListen(id) if Controls::is_stop_row(&id) => self.force_listen(false, v),
            Event::Option(id, _) if Controls::is_stop_row(&id) => return self.default_stop(v),
            Event::Remove(id) if Controls::is_stop_row(&id) => return self.default_stop(v),
            Event::Listen(id) => {
                if let Some(r) = self.row(&id, v) {
                    self.listen_to(r, false, v);
                }
            }
            // (One that comes late must not drop the question that ended the wait.)
            Event::CancelListen(_) if self.ask.is_none() => self.quiet(v.joy),
            Event::CancelListen(_) => {}
            Event::Option(id, i) => {
                let Some(r) = self.row(&id, v) else { return Vec::new() };
                match r.options().get(i) {
                    Some(Opt::Add) => self.listen_to(r, true, v),
                    Some(o) => {
                        self.quiet(v.joy);
                        r.act(*o, v);
                        return save(v);
                    }
                    None => {}
                }
            }
            Event::Remove(id) if self.row(&id, v).is_some() => {
                if let Some(r) = self.row(&id, v).filter(Bind::changed) {
                    self.quiet(v.joy);
                    // (Over a game, a line of the kind's stays: this game gets
                    // the default as its own.)
                    let kinds = v.game.is_some() && !r.mine();
                    r.act(Opt::Default, v);
                    let mut out = save(v);
                    out.push(match kinds {
                        true => toast("removed", "Saved:", "the default, for this game only"),
                        false => toast("removed", "Removed:", r.where_set(v.b.kind())),
                    });
                    return out;
                }
            }
            Event::Remove(id) if self.places.contains_key(id.as_str()) => return self.unset(&id),
            Event::Device(id, i) => return self.device_button(&id, i, v),
            Event::Activate(id) => return self.activate(&id, v),
            Event::Set(ref id, crate::kit::Value::Index(i)) if id == KIND_ROW => {
                let Some(&kind) = self.kinds.get(i) else { return Vec::new() };
                self.quiet(v.joy);
                return vec![Outcome::Kind(kind)];
            }
            Event::Set(id, value) => {
                return match self.set_force(&id, &value, v) {
                    Some(out) => out,
                    None => self.set(&id, &value, v),
                };
            }
            Event::Section(_) => {
                self.close(v.joy);
                return vec![Outcome::Pass(e)];
            }
            e => return vec![Outcome::Pass(e)],
        }
        Vec::new()
    }

    fn activate(&mut self, id: &str, v: &mut View) -> Vec<Outcome> {
        self.quiet(v.joy);
        match id {
            "more-devices" => self.sub = Some(Sub::Waiting),
            devices::EVERY | devices::THIS => self.sub = Some(Sub::Every),
            "ignored-devices" => self.sub = Some(Sub::Ignored),
            wheel_setup::RANGE_ROW => {
                let forced = self.sub == Some(Sub::Force);
                let key = v.force.here().filter(|_| forced).map(|h| h.key);
                return self.measure_range(key, v);
            }
            "tuning" => self.sub = Some(Sub::Wheel),
            "steering" => self.sub = Some(Sub::Steering),
            "response" => self.sub = Some(Sub::Response),
            "crosshairs" => return vec![Outcome::Crosshair],
            "rumble" => self.sub = Some(Sub::Rumble),
            force::ROW => {
                v.force.look_again();
                self.sub = Some(Sub::Force);
            }
            force::PREVIEWS => self.sub = Some(Sub::Previews),
            "try-pad" if v.pad.connected => self.trying = Some(Try::Pad),
            "try-device" => {
                let named = v.joy.devices(Some(v.b)).into_iter().filter(|d| d.connected && d.class == Class::Named);
                self.trying = Some(Try::Devices(named.map(|d| d.key).collect()));
            }
            "check" => return vec![Outcome::Check],
            sticks::ROW => return self.start_sticks(v),
            "rumble-test" => return vec![Outcome::TestRumble],
            "which-again" => {
                let Some((model, name)) = v.joy.swappable(v.b) else { return Vec::new() };
                v.joy.ask_again(model);
                return vec![toast("which", "The game asks", format!("which {name} is which"))];
            }
            "swap" if matches!(v.joy.stick_sides(v.b), [Some(_), Some(_)]) => return self.swap_sticks(v),
            "swap" => {
                let Some((model, name)) = v.joy.swappable(v.b) else { return Vec::new() };
                return vec![match v.joy.swap(model) {
                    Ok(()) => toast("which", "Swapped", format!("the two {name}")),
                    Err(e) => toast("which", "Failed:", e.to_string()),
                }];
            }
            _ => {
                if let Some(out) = self.force_activate(id, v) {
                    return out;
                }
                if let Some(out) = self.set_up_any(id, v) {
                    return out;
                }
                if let Some(out) = self.it_is(id, v).or_else(|| self.reset(id, v)) {
                    return out;
                }
                let Some(key) = devices::find(v.joy, v.b, id.strip_prefix("calibrate-").unwrap_or("")) else {
                    return vec![Outcome::Pass(Event::Activate(id.into()))];
                };
                return self.start_setup(key, true, v);
            }
        }
        Vec::new()
    }
}
