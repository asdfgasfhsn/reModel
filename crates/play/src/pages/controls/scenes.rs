//! The page in each of its states for the kit's gallery and tests, reached
//! as a player would: made-up devices are plugged in and moved, and the
//! kit's events applied. No real device is named.

use super::{Controls, Outcome, Rumble, View, DEVICES, KEYS, PAD, SHORTCUTS};
use crate::controls::PadLive;
use crate::joy::source::Id;
use crate::joy::tests::Rig;
use crate::joy::Class;
use crate::kit::{Event, Layout, Screen};
use crate::settings::GameSettings;
use romset::bindings::joy::{DeviceKey, Element};
use romset::{Bindings, PadButton};

const A: fn(u16) -> Element = Element::axis;
/// A button with a number that is a joystick's on every system (on Linux those
/// start at BTN_TRIGGER; below are keys).
const B: fn(u16) -> Element = |n| Element::button(0x120 + n);
pub const WHEEL: Id = 10;
/// The one `bind_all` plugs in.
pub const STICK: Id = 30;
pub const PEDALS: Id = 11;

/// What has focus in a scene.
pub enum On {
    Row(String),
    /// A device card's button.
    Card(String, usize),
    /// A step's or question's button.
    Button(usize),
}

pub struct PageScene {
    pub name: String,
    pub screen: Screen,
    pub on: On,
    /// A binding row with its options open.
    pub options: bool,
    /// The keyboard was used last.
    pub keys: bool,
    pub figure: Option<crate::figure::Figure>,
    pub toast: Option<crate::kit::spec::Toast>,
}

/// The page over a game and its devices.
pub struct Desk {
    pub rig: Rig,
    pub page: Controls,
    pub settings: GameSettings,
    pub pad: PadLive,
    pub game: Option<&'static str>,
    /// A game runs under the screen.
    pub running: bool,
    pub players_set: bool,
    pub rumble: Rumble,
    pub focused: Option<String>,
    pub said: Vec<Outcome>,
    pub force: crate::wheel_force::Force,
    /// What the made-up wheel was told.
    pub device: std::sync::Arc<crate::wheel_force::tests::Device>,
}

macro_rules! view {
    ($d:expr) => {
        View {
            joy: &mut $d.rig.j,
            b: &mut $d.rig.b,
            settings: &mut $d.settings,
            game: $d.game,
            lever_sight: $d.game == Some("Star Wars Trilogy"),
            running: $d.running,
            players_set: $d.players_set,
            pad: $d.pad,
            rumble: $d.rumble.clone(),
            force: &mut $d.force,
            focused: $d.focused.as_deref(),
            now: $d.rig.now,
        }
    };
}

impl Desk {
    pub fn new(game: &str) -> Desk {
        let g = romset::games::find(game).unwrap();
        Desk::with(g.title, &g.controls)
    }

    /// Over either board's set.
    pub fn of(set: &romset::catalogue::Entry) -> Desk {
        Desk::with(set.title, set.controls())
    }

    fn with(title: &'static str, controls: &'static romset::Controls) -> Desk {
        let mut rig = Rig::new();
        rig.b = Bindings::defaults(controls);
        let (mut force, device) = crate::wheel_force::tests::made_up();
        force.set_paths([(WHEEL, "/made/up/wheel".into())].into());
        Desk {
            force,
            device,
            rig,
            page: Controls::default(),
            settings: GameSettings::default(),
            pad: PadLive { connected: true, ..PadLive::default() },
            game: Some(title),
            running: false,
            players_set: false,
            rumble: Rumble { pad: Some("Sample pad".into()), ..Default::default() },
            focused: None,
            said: Vec::new(),
        }
    }

    pub fn screen(&mut self) -> Screen {
        let v = view!(self);
        self.page.screen(&v)
    }

    pub fn figure(&mut self) -> Option<crate::figure::Figure> {
        let v = view!(self);
        self.page.figure(&v)
    }

    pub fn view(&mut self) -> View<'_> {
        view!(self)
    }

    pub fn notice_opened(&mut self) -> Vec<Outcome> {
        let mut v = view!(self);
        self.page.open_noticed(&mut v)
    }

    pub fn act(&mut self, e: Event) -> Vec<Outcome> {
        let mut v = view!(self);
        let out = self.page.apply(e, &mut v);
        self.said.extend(out.iter().cloned());
        out
    }

    pub fn press(&mut self, id: Option<Id>, c: romset::bindings::Capture) -> Vec<Outcome> {
        let mut v = view!(self);
        let out = self.page.pressed(id, &c, &mut v);
        self.said.extend(out.iter().cloned());
        out
    }

    /// Let `ms` pass, a frame every 10.
    pub fn run(&mut self, ms: u64) {
        for _ in 0..=ms / 10 {
            // (A push the screen's clock is past has ended on the device too.)
            if let Some(run) = self.force.run() {
                if matches!(run.push, crate::wheel_force::Push::Pushing { until, .. } if self.rig.now >= until) {
                    run.keep_up(self.rig.now, false);
                }
            }
            let mut v = view!(self);
            let out = self.page.poll(&mut v);
            self.said.extend(out);
            self.rig.wait(10);
        }
    }

    /// Move an axis there, a frame a step.
    pub fn go(&mut self, id: Id, n: u16, from: f32, to: f32) {
        for i in 1..=10 {
            self.rig.set(id, A(n), from + (to - from) * i as f32 / 10.0);
            self.run(10);
        }
    }

    pub fn wheel(&mut self) -> DeviceKey {
        let mut values = vec![(A(0), 0.0), (A(1), -1.0), (A(2), 1.0)];
        values.extend((0..12).map(|n| (B(n), 0.0)));
        let key = self.rig.plug(WHEEL, 1, "Sample wheel", Class::Named, &values);
        // (Its first report: before it an axis' value is only the system's word.)
        values.into_iter().for_each(|(e, v)| self.rig.set(WHEEL, e, v));
        key
    }

    /// Select Set up, and say it is a wheel (or a stick) if asked.
    pub fn begin_set_up(&mut self, key: DeviceKey) {
        self.card(key, 0);
        if self.page.sub == Some(super::Sub::What) {
            self.act(Event::Activate("is-wheel".into()));
        } else if self.page.sub == Some(super::Sub::Found) {
            self.act(Event::Activate("set-up-fully".into()));
        }
    }

    /// One frame's time passing, and what the page makes of it.
    pub fn poll(&mut self) -> Vec<Outcome> {
        let mut v = view!(self);
        self.page.poll(&mut v)
    }

    /// The tab the page opens on.
    pub fn opens_on(&mut self) -> usize {
        self.page.fresh();
        let v = view!(self);
        self.page.choose_tab(&v);
        self.page.tab
    }

    pub fn card(&mut self, key: DeviceKey, button: usize) {
        self.card_out(key, button);
    }

    pub fn card_out(&mut self, key: DeviceKey, button: usize) -> Vec<Outcome> {
        self.act(Event::Device(super::devices::id(key), button))
    }

    /// The step's button of this name; false: it has none.
    pub fn choose(&mut self, name: &str) -> bool {
        let Layout::Steps(s) = self.screen().layout else { return false };
        let Some(i) = s.buttons.iter().position(|b| b == name) else { return false };
        self.act(Event::Button(i));
        self.run(20);
        true
    }

    /// Straight, both ends and back to the middle.
    pub fn ends(&mut self) {
        self.run(20);
        self.choose("Next");
        self.go(WHEEL, 0, 0.0, -1.0);
        self.run(800);
        self.go(WHEEL, 0, -1.0, 1.0);
        self.run(800);
        self.go(WHEEL, 0, 1.0, 0.0);
        self.choose("Next");
    }

    /// The quarter turn of a wheel of 900 degrees, and the middle 270.
    pub fn quarter(&mut self) {
        self.go(WHEEL, 0, 0.0, -0.2);
        self.run(400);
        self.choose("Next");
        self.go(WHEEL, 0, -0.2, 0.0);
        self.choose("Use the middle 270");
    }

    /// Answer the steps up to (not with) the pedals, the range left out.
    pub fn turn(&mut self) {
        self.ends();
        self.choose("Skip this");
    }

    pub fn gas(&mut self) {
        self.go(WHEEL, 1, -1.0, 1.0);
        self.go(WHEEL, 1, 1.0, -1.0);
        self.run(20);
        self.choose("Next");
    }

    pub fn brake(&mut self) {
        self.go(WHEEL, 2, 1.0, -1.0);
        self.go(WHEEL, 2, -1.0, 1.0);
        self.run(20);
        self.choose("Next");
    }

    /// The lever's gears; the buttons asked for before them are passed over.
    pub fn gears(&mut self) {
        let asks =
            |d: &mut Desk| matches!(d.screen().layout, Layout::Steps(s) if s.prompt.starts_with("Press the button"));
        while asks(self) {
            self.choose("Skip this");
        }
        for n in 1..=4 {
            self.rig.set(WHEEL, B(n), 1.0);
            self.run(20);
            self.rig.set(WHEEL, B(n), 0.0);
            self.run(20);
        }
    }

    /// A wheel with everything set up.
    pub fn set_up(&mut self) -> DeviceKey {
        let key = self.wheel();
        self.measure(key)
    }

    /// Set up the wheel just plugged in, step by step.
    pub fn measure(&mut self, key: DeviceKey) -> DeviceKey {
        self.begin_set_up(key);
        self.ends();
        self.quarter();
        self.gas();
        self.brake();
        self.gears();
        self.run(1200);
        self.act(Event::Button(0));
        key
    }

    /// A row made from the page's own view.
    pub fn row_of(
        &mut self,
        make: impl Fn(&super::View) -> Option<crate::kit::spec::Row>,
    ) -> Option<crate::kit::spec::Row> {
        let v = view!(self);
        make(&v)
    }

    pub fn scene(&mut self, name: &str, on: On) -> PageScene {
        self.focused = if let On::Row(r) = &on { Some(r.clone()) } else { None };
        let figure = self.figure();
        let screen = self.screen();
        PageScene { name: format!("controls-{name}"), screen, on, options: false, keys: false, figure, toast: None }
    }

    /// The first row of the page, whatever it is.
    pub fn first(&mut self) -> String {
        let Layout::Page(p) = self.screen().layout else { panic!("no page") };
        let rows = p.groups.iter().flat_map(|g| &g.entries);
        let id = rows.filter_map(|e| if let crate::kit::spec::Entry::Row(r) = e { Some(r.id.clone()) } else { None });
        id.into_iter().next().unwrap()
    }
}

fn row(id: &str) -> On {
    On::Row(id.into())
}

/// A game of each kind the page has most to say of.
pub const GAMES: [(&str, &str); 5] =
    [("daytona", "driving"), ("von", "twin"), ("vcop", "gun"), ("vf2", "fight"), ("skytargt", "flight")];

pub fn scenes() -> Vec<PageScene> {
    let mut out = Vec::new();
    let card = |k: DeviceKey, i| On::Card(super::devices::id(k), i);

    let mut d = Desk::new("daytona");
    let key = d.wheel();
    out.push(d.scene("new", card(key, 0)));
    d.begin_set_up(key);
    out.push(d.scene("setup-1-straight", On::Button(0)));
    d.choose("Next");
    d.go(WHEEL, 0, 0.0, -0.8);
    out.push(d.scene("setup-2-wheel", On::Button(0)));
    d.go(WHEEL, 0, -0.8, -1.0);
    d.run(800);
    d.go(WHEEL, 0, -1.0, 1.0);
    d.run(800);
    d.go(WHEEL, 0, 1.0, 0.0);
    d.choose("Next");
    d.go(WHEEL, 0, 0.0, -0.2);
    out.push(d.scene("setup-3-range", On::Button(0)));
    d.run(400);
    d.choose("Next");
    out.push(d.scene("setup-3-turns", On::Button(0)));
    d.choose("Set to 270, measure again");
    out.push(d.scene("setup-3-set-it", On::Button(0)));
    d.choose("Next");
    d.choose("Use the middle 270");
    d.gas();
    d.go(WHEEL, 2, 1.0, -0.4);
    out.push(d.scene("setup-4-pedals", On::Button(0)));
    d.go(WHEEL, 2, -0.4, 1.0);
    d.go(WHEEL, 2, 1.0, -1.0);
    d.go(WHEEL, 2, -1.0, 1.0);
    d.choose("Next");
    out.push(d.scene("setup-5-buttons", On::Button(0)));
    d.gears();
    d.rig.set(WHEEL, A(0), -0.1);
    d.run(20);
    out.push(d.scene("setup-6-try", On::Button(0)));
    d.act(Event::Button(0));
    d.rig.set(WHEEL, A(0), 0.3);
    d.rig.set(WHEEL, A(1), 0.4);
    out.push(d.scene("driving", row("device.gas.axis")));
    d.act(Event::Activate("tuning".into()));
    out.push(d.scene("tuning", row("steer_lock")));
    d.act(Event::Back);
    d.act(Event::Listen("device.brake.axis".into()));
    out.push(d.scene("listening", row("device.brake.axis")));
    d.go(WHEEL, 1, 0.4, 1.0);
    d.run(500);
    d.go(WHEEL, 1, 1.0, -1.0);
    d.run(900);
    out.push(d.scene("conflict", On::Button(0)));
    d.act(Event::Close);
    out.push(d.scene("reset", row("reset-bindings-device")));
    let mut s = d.scene("options", row("device.wheel.axis"));
    s.options = true;
    out.push(s);

    // Left after the gas: the brake is still to be found.
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.turn();
    d.gas();
    d.act(Event::Back);
    out.push(d.scene("partly", card(key, 0)));
    d.rig.plug(PEDALS, 2, "Sample button hub", Class::Named, &[(B(0), 0.0)]);
    let hub = d.rig.j.devices(None).into_iter().find(|x| x.name.contains("hub")).unwrap().key;
    d.card(hub, 1);
    d.act(Event::Activate("ignored-devices".into()));
    out.push(d.scene("ignored", card(hub, 0)));

    // More devices than the page has room for, and one that could be
    // anything.
    let mut d = Desk::new("daytona");
    let many = ["handbrake", "pedals", "shifter", "wheel base", "button box"].iter().enumerate();
    let many: Vec<DeviceKey> = many
        .map(|(i, n)| d.rig.plug(50 + i, 60 + i as u16, &format!("Sample {n}"), Class::Named, &[(A(0), 0.0)]))
        .collect();
    out.push(d.scene("many", card(many[0], 0)));
    d.card(many[0], 0);
    out.push(d.scene("what", row("is-handbrake")));

    // Any device can be said to be a wheel; one we know has less to ask.
    d.act(Event::Back);
    d.act(Event::Activate("every-device".into()));
    out.push(d.scene("every-device", row("not-listed")));
    let mut d = Desk::new("daytona");
    let known = d.rig.plug_usb(WHEEL, (0x046d, 0xc24f), "G29", &[(A(0), 0.0), (A(1), 1.0)]);
    d.card(known, 0);
    out.push(d.scene("found", row("play-now")));

    // Unplugged in the middle.
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.run(1200);
    d.rig.unplug(WHEEL);
    d.run(20);
    out.push(d.scene("setup-failed", On::Button(0)));

    // Two sticks of one model, each with its own lever.
    let mut d = Desk::new("von");
    d.sticks();
    d.act(Event::Listen("device.lup".into()));
    d.run(20);
    out.push(d.scene("which", On::Button(0)));
    // A button that only the right one has answers nothing.
    d.rig.set(20, B(1), 1.0);
    d.run(20);
    out.push(d.scene("which-wrong", On::Button(0)));

    for (game, kind) in GAMES {
        let mut d = Desk::new(game);
        for (tab, name) in [(DEVICES, "device"), (PAD, "pad"), (KEYS, "keys")] {
            if game == "daytona" && tab == DEVICES {
                continue;
            }
            d.act(Event::SubTab(tab));
            let first = d.first();
            out.push(d.scene(&format!("{kind}-{name}"), On::Row(first)));
        }
    }

    // Sticks with everything bound: Virtual-On's and a fighting game's.
    for (game, name, on) in [("von", "twin", "device.lshot"), ("vf2", "arcade", "device.kick")] {
        let mut d = Desk::new(game);
        d.bind_all();
        out.push(d.scene(&format!("{name}-bound"), row(on)));
    }
    let mut d = Desk::new("von");
    d.bind_all();
    out.push(d.scene("twin-stick-lit", row("device.rup")));

    // A row of each listening, another's button held.
    for (game, name, on, held) in [("von", "twin", "device.lshot", 10), ("vf2", "arcade", "device.up", 6)] {
        let mut d = Desk::new(game);
        d.bind_all();
        d.act(Event::Listen(on.into()));
        d.rig.set(STICK, B(held), 1.0);
        out.push(d.scene(&format!("{name}-pressed"), row(on)));
    }

    // A Sony pad, its focused row's part lit; then one listening, a button
    // nothing is on held.
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(PAD));
    d.pad.style = crate::controls::PadStyle::SideBySide;
    out.push(d.scene("pad-sony", row("pad.shiftup")));
    out.push(d.scene("pad-axis", row("pad.gas.axis")));
    // A wheel that shows up as one: at the foot.
    d.pad.connected = true;
    out.push(d.scene("pad-is-a-wheel", row(super::devices::THIS)));
    d.act(Event::Listen("pad.shiftup".into()));
    d.pad.held = 1 << romset::PadButton::ALL.iter().position(|b| *b == romset::PadButton::LeftStick).unwrap();
    out.push(d.scene("pad-listening", row("pad.shiftup")));
    d.act(Event::Close);
    d.act(Event::SubTab(KEYS));
    out.push(d.scene("keys-focus", row("key.shiftup")));

    // From the launcher.
    let mut d = Desk::new("daytona");
    d.game = None;
    out.push(d.scene("no-game", row("check")));

    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(SHORTCUTS));
    out.push(d.scene("shortcuts", row("fixed-Quick save")));
    d.act(Event::SubTab(PAD));
    d.pad.axes[romset::PadAxis::ALL.iter().position(|a| *a == romset::PadAxis::LeftStickX).unwrap()] = 0.6;
    d.run(500);
    for (link, first) in [("steering", "steer_feel"), ("response", "pedal_dead"), ("rumble", "force_feedback")] {
        d.act(Event::Activate(link.into()));
        out.push(d.scene(link, row(first)));
        d.act(Event::Back);
    }
    out.extend(two_sticks());
    out.extend(super::force_scenes::scenes());
    out
}

/// Two arcade sticks that are gamepads: the row, the steps and what follows.
fn two_sticks() -> Vec<PageScene> {
    let mut out = Vec::new();
    let mut d = Desk::new("von");
    d.rig.pad(0, STICK_USB, STICK_NAME);
    out.push(d.scene("sticks-02-one", row("sticks")));
    d.rig.pad(1, STICK_USB, STICK_NAME);
    out.push(d.scene("sticks-01-entry", row("sticks")));
    d.act(Event::Activate("sticks".into()));
    out.push(d.scene("sticks-03-up", On::Button(0)));
    d.tap(0, PadButton::DPadUp);
    let mut s = d.scene("sticks-04-trigger", On::Button(0));
    s.keys = true;
    out.push(s);
    d.tap(0, PadButton::South);
    d.tap(0, PadButton::East);
    // The left one pushed again, and still held.
    d.rig.j.who_pad(0, crate::pad::Event::Pressed(gilrs::Button::DPadUp));
    d.press(Some(0), romset::bindings::Capture::Button(PadButton::DPadUp));
    out.push(d.scene("sticks-06-again", On::Button(0)));
    d.rig.j.who_pad(0, crate::pad::Event::Released(gilrs::Button::DPadUp));
    d.tap(1, PadButton::DPadUp);
    d.tap(1, PadButton::South);
    out.push(d.scene("sticks-05-top", On::Button(0)));
    d.tap(1, PadButton::East);
    out.push(d.scene("sticks-07-done", On::Button(0)));
    d.act(Event::Button(0));
    out.push(d.scene("sticks-08-set", row("device.lup")));
    let mut s = d.scene("sticks-09-foot", row("reset-bindings-device"));
    s.keys = false;
    out.push(s);
    d.rig.unplug(1);
    out.push(d.scene("sticks-12-away", row("device.lup")));
    out
}

const STICK_USB: (u16, u16) = (0x045e, 0x028e);
const STICK_NAME: &str = "Sample arcade stick";

impl Desk {
    /// A press on a gamepad, as the player takes it while it waits.
    fn tap(&mut self, id: Id, b: PadButton) {
        let g = crate::controls::button(b);
        self.rig.j.who_pad(id, crate::pad::Event::Pressed(g));
        self.press(Some(id), romset::bindings::Capture::Button(b));
        self.rig.j.who_pad(id, crate::pad::Event::Released(g));
    }

    /// One device with a button for each of the game's inputs but the axes.
    pub fn bind_all(&mut self) {
        use crate::joy::{Scope, Target, Token};
        use romset::bindings::joy::{JoyToken, Part};
        let on: Vec<(Element, f32)> = (0..40).map(|n| (B(n), 0.0)).collect();
        let device = self.rig.plug(STICK, 8, "Sample stick", Class::Named, &on);
        let rows = self.rig.j.bindings(&self.rig.b);
        for (r, n) in rows.into_iter().filter(|r| r.in_game && !r.analog).zip(0..) {
            let token = Token::Joy(JoyToken { device, element: B(n), part: Part::Whole });
            let at = Target { role: r.role, scope: Scope::Game };
            let _ = self.rig.j.bind(&at, token, Default::default(), &mut self.rig.b);
        }
    }

    /// Two units of one model, bound to the two levers.
    pub fn sticks(&mut self) {
        use crate::joy::{How, Joy, Scope, Target, Token};
        use romset::bindings::joy::{JoyToken, Part};
        let on: Vec<(Element, f32)> = (0..6).map(|n| (B(n), 0.0)).collect();
        let l = self.rig.plug(20, 7, "Sample arcade stick", Class::Named, &on);
        let r = self.rig.plug(21, 7, "Sample arcade stick", Class::Named, &on);
        let rows = self.rig.j.bindings(&self.rig.b);
        let named = |at: &str| rows.iter().find(|r| Joy::slot(&self.rig.b, r.role) == self.rig.b.slot_named(at));
        let [left, right, down] = ["lup", "rup", "rdown"].map(|n| named(n).unwrap().role);
        // The second unit's go to the profile as they would be after a restart.
        for (device, role, n) in [(l, left, 0), (r, right, 0), (r, down, 1)] {
            let token = Token::Joy(JoyToken { device, element: B(n), part: Part::Whole });
            self.rig.j.bind(&Target { role, scope: Scope::Kind }, token, How::default(), &mut self.rig.b).unwrap();
        }
        // Plugged in again, both at once: which is which is open.
        for id in [20, 21] {
            self.rig.unplug(id);
        }
        for id in [21, 20] {
            self.rig.plug(id, 7, "Sample arcade stick", Class::Named, &on);
        }
    }
}
