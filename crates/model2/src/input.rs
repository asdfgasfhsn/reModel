//! Inputs: scripted ones for headless runs, and live ones from players,
//! both by the names in the game's manifest (`romset::Controls`).
//!
//! A script is a comma-separated list of `name@from-to` (hold a button for
//! frames `from..=to`), `name=value@from-to` (set an analog channel) or,
//! for light guns, `gun1=x:y@from-to` (aim at view pixel x, y of the
//! 496x384 view) and `gun1=off@from-to` (aim off the screen). A range
//! may end in `/n`: then the input is held only for the first two frames
//! of every `n` from `from` (`trigger1@2000-3000/20` fires every 20
//! frames). `coin-start` stands for the game's own coin-up and start (its
//! `Controls::coin_start`). Example for topskatr:
//! `coin1@1100-1105,start@1300-1305,curving=0x40@1400-1500`.
//!
//! `poke=ADDR:VALUE[:b|:w|:l]@from-to` writes VALUE (a byte, word or long,
//! default byte) to work RAM at ADDR each frame in the range: a cheat, for
//! tours that reach content without skill (`docs/uplift/content-coverage.md`).
//! It is only ever applied when a script says so; [`InputScript::pokes`]
//! tells whether one does. [`Recorder`] writes a script back from played inputs.

use crate::bus::Model2Bus;
use crate::video;
use romset::controls::AxisUse;
use romset::controls::ViewCycle;
use romset::Controls;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    Button {
        port: usize,
        bit: u8,
    },
    Analog {
        channel: usize,
        value: u8,
    },
    /// "Next view" ([`ViewCycle`]): no bit of its own.
    NextView,
    /// Aim gun `player` at view pixel (x, y), or off screen.
    Gun {
        player: usize,
        at: Option<(u16, u16)>,
    },
    /// Write `value` (`width` bytes) to RAM at `addr`.
    Poke {
        addr: u32,
        value: u32,
        width: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Event {
    action: Action,
    from: u64,
    to: u64,
    /// Held only for the first [`PULSE`] frames of every `every`.
    every: Option<u64>,
}

/// Frames a periodic input (`@from-to/n`) is held each time.
const PULSE: u64 = 2;

impl Event {
    fn active(&self, frame: u64) -> bool {
        (self.from..=self.to).contains(&frame) && self.every.is_none_or(|n| (frame - self.from) % n < PULSE)
    }
}

#[derive(Clone, Debug, Default)]
pub struct InputScript {
    events: Vec<Event>,
    /// The game's "Next view" and its view buttons (port, bit), where the
    /// script presses it.
    cycle: Option<(ViewCycle, Vec<(usize, u8)>)>,
}

/// `ADDR:VALUE[:b|:w|:l]`.
fn parse_poke(p: &str) -> Result<Action, String> {
    let mut it = p.split(':');
    let (Some(a), Some(v)) = (it.next(), it.next()) else { return Err("poke=ADDR:VALUE[:b|:w|:l]".into()) };
    let width = match it.next() {
        None | Some("b") => 1,
        Some("w") => 2,
        Some("l") => 4,
        Some(w) => return Err(format!("poke width {w:?}: want b, w or l")),
    };
    if it.next().is_some() {
        return Err("poke=ADDR:VALUE[:b|:w|:l]".into());
    }
    let (Some(addr), Some(value)) = (num(a), num(v)) else { return Err("poke: ADDR and VALUE are numbers".into()) };
    if addr > u32::MAX as u64 || value >= 1u64 << (8 * width) {
        return Err(format!("poke: the value does not fit {width} byte(s)"));
    }
    Ok(Action::Poke { addr: addr as u32, value: value as u32, width })
}

fn num(s: &str) -> Option<u64> {
    match s.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

impl InputScript {
    /// Parse `spec` against a game's controls.
    pub fn parse(spec: &str, controls: &Controls) -> Result<Self, String> {
        let mut events = Vec::new();
        let mut cycle = None;
        for item in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if item == "coin-start" {
                events.extend(Self::parse(controls.coin_start, controls)?.events);
                continue;
            }
            let (what, frames) = item.split_once('@').ok_or_else(|| format!("{item}: missing @frames"))?;
            let poke =
                what.strip_prefix("poke=").map(|p| parse_poke(p).map_err(|e| format!("{item}: {e}"))).transpose()?;
            let (frames, every) = match frames.split_once('/') {
                Some((f, n)) => match num(n) {
                    Some(n) if n > PULSE => (f, Some(n)),
                    _ => return Err(format!("{item}: repeat every n > {PULSE} frames")),
                },
                None => (frames, None),
            };
            let (from, to) = match frames.split_once('-') {
                Some((a, b)) => (num(a), num(b)),
                None => (num(frames), num(frames)),
            };
            let (Some(from), Some(to)) = (from, to) else { return Err(format!("{item}: bad frame range")) };
            if let Some(action) = poke {
                events.push(Event { action, from, to, every });
                continue;
            }
            let action = match what.split_once('=') {
                Some((name, v)) if controls.gun(name).is_some() => {
                    let player = controls.gun(name).map_or(0, |g| g.0);
                    let at = match v.split_once(':') {
                        _ if v == "off" => None,
                        Some((x, y)) => match (num(x), num(y)) {
                            (Some(x), Some(y)) if x < video::WIDTH as u64 && y < video::HEIGHT as u64 => {
                                Some((x as u16, y as u16))
                            }
                            _ => return Err(format!("{item}: aim at x:y in view pixels (0-495, 0-383) or off")),
                        },
                        None => return Err(format!("{item}: aim at x:y in view pixels (0-495, 0-383) or off")),
                    };
                    Action::Gun { player, at }
                }
                Some((name, v)) => {
                    let a = controls.analog(name).ok_or_else(|| {
                        format!("{name}: unknown analog input (known: {})", Self::analog_names(controls))
                    })?;
                    let value = num(v).filter(|&v| v <= 0xff).ok_or_else(|| format!("{item}: bad value"))? as u8;
                    Action::Analog { channel: a.channel as usize, value }
                }
                None => {
                    let b = controls
                        .button(what)
                        .ok_or_else(|| format!("{what}: unknown input (known: coin-start, {})", controls.names()))?;
                    match &controls.view_cycle {
                        Some(c) if c.button == b.name => {
                            let views = c.views.iter().filter_map(|v| controls.button(v));
                            cycle = Some((*c, views.map(|b| (b.port as usize, b.bit)).collect()));
                            Action::NextView
                        }
                        _ => Action::Button { port: b.port as usize, bit: b.bit },
                    }
                }
            };
            events.push(Event { action, from, to, every });
        }
        Ok(InputScript { events, cycle })
    }

    /// The last frame any item of the script is held on (0 for none).
    pub fn last_frame(&self) -> u64 {
        self.events.iter().map(|e| e.to).max().unwrap_or(0)
    }

    /// Whether the script writes to RAM (a poke): such a run is a cheat run.
    pub fn pokes(&self) -> bool {
        self.events.iter().any(|e| matches!(e.action, Action::Poke { .. }))
    }

    fn analog_names(controls: &Controls) -> String {
        controls.analogs.iter().map(|a| a.name).collect::<Vec<_>>().join(", ")
    }

    /// Set the bus inputs for `frame`: everything released and centred
    /// (guns aimed at the middle of the view) except what the script holds.
    /// "Next view" goes by the machine's lamps and what was pressed before,
    /// so it wants every frame applied, in order.
    pub fn apply(&self, frame: u64, bus: &mut Model2Bus) {
        release_all(bus);
        for e in self.events.iter().filter(|e| e.active(frame)) {
            match e.action {
                Action::Button { port, bit } => bus.inputs[port] &= !bit,
                Action::NextView => {}
                Action::Analog { channel, value } => bus.analog[channel] = value,
                Action::Poke { addr, value, width } => {
                    bus.poke(addr, value, width);
                }
                Action::Gun { player, at } => {
                    let at = at.map(|(x, y)| {
                        ((x as f32 + 0.5) / video::WIDTH as f32, (y as f32 + 0.5) / video::HEIGHT as f32)
                    });
                    set_gun(bus, player, at);
                }
            }
        }
        if let Some((c, views)) = &self.cycle {
            let pressed = self.events.iter().any(|e| e.action == Action::NextView && e.active(frame));
            let chosen = views.iter().position(|&(port, bit)| bus.inputs[port] & bit == 0);
            let outputs = bus.output_regs().get(VIEW_LAMPS).copied().unwrap_or(0);
            let press = step_view(&mut bus.view, c, chosen, pressed, outputs);
            if let Some(&(port, bit)) = press.and_then(|i| views.get(i)) {
                bus.inputs[port] &= !bit;
            }
        }
    }
}

impl InputScript {
    /// The bytes the machine runs `frame` with under this script, as
    /// [`apply`](Self::apply) leaves `bus.inputs` and `bus.analog`, without a
    /// machine (a [`recording`](crate::recording) stores them). Err for what
    /// bytes cannot hold: a poke (a cheat), or aim on a gun the board reads
    /// through counters (Model 2C's gun interface, not in the I/O bytes).
    pub fn frame_bytes(&self, frame: u64, controls: &Controls) -> Result<([u8; 4], [u8; 8]), String> {
        let (mut inputs, mut analog) = idle_bytes(controls);
        for e in self.events.iter().filter(|e| e.active(frame)) {
            match e.action {
                Action::Button { port, bit } => inputs[port] &= !bit,
                Action::NextView => {
                    return Err("nextview goes by the game's lamps, which a script alone does not have: \
                                name the view's own button"
                        .into())
                }
                Action::Analog { channel, value } => analog[channel] = value,
                Action::Poke { .. } => {
                    return Err("a poke writes RAM, which a recording's input bytes cannot hold".into())
                }
                Action::Gun { player, at } => match controls.guns.get(player).map(|g| (g, g.source)) {
                    Some((gun, romset::GunSource::Analog { x, y })) => {
                        if let Some((px, py)) = at {
                            let (rx, ry) = gun
                                .raw((px as f32 + 0.5) / video::WIDTH as f32, (py as f32 + 0.5) / video::HEIGHT as f32);
                            analog[x as usize] = rx.min(255) as u8;
                            analog[y as usize] = ry.min(255) as u8;
                        }
                    }
                    Some(_) => return Err("this game's gun aim is read through counters, not input bytes".into()),
                    None => {}
                },
            }
        }
        Ok((inputs, analog))
    }
}

/// The bytes of [`release_all`] for a game with `controls`: buttons up,
/// analog channels at rest, analog-read guns aimed at the middle. (Guns the
/// board reads through counters are not in the bytes.)
pub fn idle_bytes(controls: &Controls) -> ([u8; 4], [u8; 8]) {
    let mut analog = [0x80; 8];
    for a in controls.analogs {
        analog[a.channel as usize] = a.centre;
    }
    for (p, g) in controls.guns.iter().enumerate() {
        if let (romset::GunSource::Analog { x, y }, false) = (g.source, controls.gun_has_stick(p)) {
            let (rx, ry) = g.raw(0.5, 0.5);
            analog[x as usize] = rx.min(255) as u8;
            analog[y as usize] = ry.min(255) as u8;
        }
    }
    ([0xff; 4], analog)
}

/// Writes an input script back from played inputs: each frame's buttons
/// and analog channels are sampled as the machine runs them, and held
/// stretches become `name@from-to` and `name=0xVV@from-to` terms, exact, so
/// the script replays to the same state hash. It is a tour's input when
/// recorded from power-on ([`Recorder::tour`]). Light-gun aim is not
/// recorded (the trigger and reload buttons are).
#[derive(Debug, Default)]
pub struct Recorder {
    /// Runs still open: (name, analog value, first frame, last frame).
    open: Vec<(String, Option<u8>, u64, u64)>,
    done: Vec<(String, Option<u8>, u64, u64)>,
    /// The last frame sampled.
    last: Option<u64>,
    guns: bool,
}

impl Recorder {
    /// Note the inputs the machine runs frame `frame` with; call once per
    /// frame, after they are set. A frame already sampled is ignored.
    pub fn sample(&mut self, frame: u64, controls: &Controls, inputs: &[u8; 4], analog: &[u8; 8]) {
        if self.last.is_some_and(|l| frame <= l) {
            return;
        }
        self.last = Some(frame);
        self.guns |= !controls.guns.is_empty();
        let mut now: Vec<(String, Option<u8>)> = Vec::new();
        // A button reads down when all its bits are low. One with no bits
        // (a shifter's neutral, up and down: they only move the lever) is
        // never written, and one whose bits are part of another's that is
        // down (Daytona's gear 3, 0x10, in gear 1, 0x50) is that one.
        let down = |b: &romset::ButtonInput| b.bit != 0 && inputs[b.port as usize] & b.bit == 0;
        for b in controls.buttons {
            let within = |o: &romset::ButtonInput| o.port == b.port && o.bit != b.bit && o.bit & b.bit == b.bit;
            if down(b) && !controls.buttons.iter().any(|o| within(o) && down(o)) {
                now.push((b.name.to_string(), None));
            }
        }
        for a in controls.analogs {
            let v = analog[a.channel as usize];
            if v != a.centre {
                now.push((a.name.to_string(), Some(v)));
            }
        }
        let mut still = Vec::new();
        for run in self.open.drain(..) {
            if run.3 + 1 == frame && now.iter().any(|(n, v)| *n == run.0 && *v == run.1) {
                still.push((run.0, run.1, run.2, frame));
            } else {
                self.done.push(run);
            }
        }
        for (n, v) in now {
            if !still.iter().any(|r| r.0 == n) {
                still.push((n, v, frame, frame));
            }
        }
        self.open = still;
    }

    /// Frames a tour of this recording runs: up to and with the last one
    /// sampled.
    pub fn frames(&self) -> u64 {
        self.last.map_or(0, |l| l + 1)
    }

    /// Whether any gun game's aim went unrecorded.
    pub fn missed_gun_aim(&self) -> bool {
        self.guns
    }

    /// The script's terms, in order of their first frame.
    pub fn terms(&self) -> Vec<String> {
        let mut all: Vec<_> = self.done.iter().chain(self.open.iter()).collect();
        all.sort_by(|a, b| (a.2, &a.0, a.3).cmp(&(b.2, &b.0, b.3)));
        all.iter()
            .map(|(n, v, from, to)| {
                let what = v.map_or(n.clone(), |v| format!("{n}={v:#04x}"));
                if from == to {
                    format!("{what}@{from}")
                } else {
                    format!("{what}@{from}-{to}")
                }
            })
            .collect()
    }

    /// A tour line (`LABEL|LENGTH|INPUT`, docs/uplift-studio.md, "Tours"):
    /// from power-on to the last frame sampled.
    pub fn tour(&self, label: &str) -> String {
        format!("{label}|{}f|{}", self.frames().max(1), self.terms().join(","))
    }
}

/// Every button released, every analog channel at rest and every gun
/// aimed at the middle of the view.
pub fn release_all(bus: &mut Model2Bus) {
    bus.inputs = [0xff; 4];
    bus.analog = [0x80; 8];
    for a in bus.controls.analogs {
        bus.analog[a.channel as usize] = a.centre;
    }
    for p in 0..bus.controls.guns.len() {
        // (A gun that is also a stick rests where the stick does.)
        if !bus.controls.gun_has_stick(p) {
            set_gun(bus, p, Some((0.5, 0.5)));
        }
    }
}

/// Aim player `player`'s gun (0 for the first) at `at` in view
/// coordinates (0 to 1 across and down the 496x384 view), or off the
/// screen with `None`. Every pointer source (mouse, touch, a stick, a
/// script) comes through here. False if the game has no such gun.
pub fn set_gun(bus: &mut Model2Bus, player: usize, at: Option<(f32, f32)>) -> bool {
    let Some(gun) = bus.controls.guns.get(player) else { return false };
    match gun.source {
        romset::GunSource::Counters { x, y, offscreen_bit } => {
            let Some(board) = &mut bus.gun else { return false };
            let (rx, ry) = at.map_or((0, 0), |(ax, ay)| gun.raw(ax, ay));
            board.set_counter_pair(x, rx);
            board.set_counter_pair(y, ry);
            board.set_offscreen(offscreen_bit, at.is_none());
        }
        // A mounted gun stays where it was when the pointer leaves the view.
        romset::GunSource::Analog { x, y } => {
            // A stick on the same channels (`rchase2`) that is off centre this
            // frame (`apply_player` set it) is what aims.
            let held = bus
                .controls
                .analogs
                .iter()
                .any(|a| (a.channel == x || a.channel == y) && bus.analog[a.channel as usize] != a.centre);
            if let (Some((ax, ay)), false) = (at, held) {
                let (rx, ry) = gun.raw(ax, ay);
                bus.analog[x as usize] = rx.min(255) as u8;
                bus.analog[y as usize] = ry.min(255) as u8;
            }
        }
    }
    true
}

/// A gun and its buttons, as a player's pointer reports them for one
/// frame: where it aims (view coordinates 0 to 1, `None` off screen), the
/// trigger, and a reload request. Reload on a game that reloads by
/// shooting off screen aims off screen and pulls the trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GunState {
    pub at: Option<(f32, f32)>,
    pub trigger: bool,
    pub reload: bool,
}

/// Apply a player's [`GunState`]: aim, trigger and reload. The trigger is
/// only ever pressed here, never released, so a key bound to it (set by
/// [`apply_player`] first) still fires. False if the game has no gun for
/// `player`.
pub fn apply_gun(bus: &mut Model2Bus, player: usize, g: GunState) -> bool {
    let Some(gun) = bus.controls.guns.get(player) else { return false };
    let (at, fire) = match gun.reload {
        romset::Reload::Offscreen if g.reload => (None, true),
        romset::Reload::Offscreen => (g.at, g.trigger),
        romset::Reload::Button(b) => {
            if g.reload {
                set_button(bus, b, true);
            }
            (g.at, g.trigger)
        }
    };
    set_gun(bus, player, at);
    if fire {
        set_button(bus, gun.trigger, true);
    }
    true
}

/// Press or release the button `name` (live input). False if the game has
/// no such button.
pub fn set_button(bus: &mut Model2Bus, name: &str, pressed: bool) -> bool {
    let Some(b) = bus.controls.button(name) else { return false };
    let (port, bit) = (b.port as usize, b.bit);
    if pressed {
        bus.inputs[port] &= !bit;
    } else {
        bus.inputs[port] |= bit;
    }
    true
}

use romset::bindings::joy::JoyToken;
use romset::bindings::{Bindings, Input, Slot};
/// Default gamepad bindings for aiming a gun with a stick ([`StickCursor`]):
/// both sticks move it, these fire and reload (players can rebind them,
/// `romset::bindings`).
pub use romset::bindings::{PAD_GUN_FIRE as PAD_GUN_TRIGGER, PAD_GUN_RELOAD};

/// A gun aimed with a gamepad, for players without a mouse or touch screen
/// (or for player 2 beside a mouse): a cursor the sticks move, or with
/// `point` where one stick points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StickCursor {
    /// Where it aims, as view fractions.
    pub at: (f32, f32),
    /// Pointing: the right stick aims, else the left.
    right: bool,
    /// Pointing: where each stick (left, right) was when it last moved
    /// clearly.
    was: [(f32, f32); 2],
    /// Whether the pad has aimed, so that its crosshair is drawn
    /// ([`Self::shown`]). Nothing the game reads depends on it.
    shown: bool,
    /// While hidden and pointing: where the sticks were first read.
    rest: Option<[(f32, f32); 2]>,
    /// While hidden: whether fire or reload was held at the last read (None:
    /// not read yet, so a button held from before is no press).
    held: Option<bool>,
}

impl Default for StickCursor {
    fn default() -> Self {
        StickCursor { at: (0.5, 0.5), right: false, was: [(0.0, 0.0); 2], shown: false, rest: None, held: None }
    }
}

impl StickCursor {
    /// View widths a fully deflected stick crosses per frame (about a
    /// second for the whole screen).
    const SPEED: f32 = 1.0 / 50.0;

    /// Pointing: how far a stick goes from where it was to count as moved
    /// clearly. Far more than an idle stick's noise or drift.
    const MOVED: f32 = 0.25;

    /// How far a stick is pushed, past its dead zone, to count as aiming.
    const PUSHED: f32 = 0.2;

    /// Pointing: how far a stick goes from where it was, while hidden, to
    /// count as aiming. More than a resting gun's jitter.
    const AIMED: f32 = 0.1;

    /// Read one frame of the pad's sticks and its fire and reload buttons
    /// (`b`'s). `point`: the crosshair goes where the stick points
    /// ([`Self::point`]), rather than being moved by it.
    pub fn update(&mut self, p: &dyn PlayerInput, b: &Bindings, point: bool) -> GunState {
        if point {
            self.point(p);
        } else {
            self.push(p);
        }
        if !self.shown {
            self.notice(p, b, point);
        }
        GunState { at: Some(self.at), trigger: held(p, b.pad_fire()), reload: held(p, b.pad_reload()) }
    }

    /// Whether to draw this cursor's crosshair: its pad has been used to aim
    /// since it was last hidden.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Draw no crosshair until the pad is used again. The aim stays.
    pub fn hide(&mut self) {
        (self.shown, self.rest, self.held) = (false, None, None);
    }

    /// Show the crosshair if the pad is being used: a stick clearly pushed
    /// (pointing: moved), or fire or reload pressed.
    fn notice(&mut self, p: &dyn PlayerInput, b: &Bindings, point: bool) {
        use romset::PadAxis::*;
        if !p.has_pad() {
            return;
        }
        let down = held(p, b.pad_fire()) || held(p, b.pad_reload());
        self.shown = down && self.held == Some(false);
        self.held = Some(down);
        if point {
            let now =
                [(LeftStickX, LeftStickY), (RightStickX, RightStickY)].map(|(x, y)| (p.raw_axis(x), p.raw_axis(y)));
            let rest = *self.rest.get_or_insert(now);
            self.shown |= now.iter().zip(rest).any(|(n, r)| (n.0 - r.0).hypot(n.1 - r.1) > Self::AIMED);
        } else {
            let pushed = |a| p.pad_axis(a).abs() > Self::PUSHED;
            self.shown |= [LeftStickX, LeftStickY, RightStickX, RightStickY].into_iter().any(pushed);
        }
    }

    /// Pointing, whether the right stick is the one that aims.
    pub fn points_right(&self) -> bool {
        self.right
    }

    /// Move the cursor by the sticks' deflection.
    fn push(&mut self, p: &dyn PlayerInput) {
        use romset::PadAxis::*;
        let pick = |a: f32, b: f32| if a.abs() > b.abs() { a } else { b };
        let dx = pick(p.pad_axis(RightStickX), p.pad_axis(LeftStickX));
        let dy = pick(p.pad_axis(RightStickY), p.pad_axis(LeftStickY));
        // Same speed in screen distance both ways (the view is 4:3).
        self.at.0 = (self.at.0 + dx * Self::SPEED).clamp(0.0, 0.999);
        self.at.1 = (self.at.1 + dy * Self::SPEED * 4.0 / 3.0).clamp(0.0, 0.999);
    }

    /// Put the cursor where one stick is: its travel each way is the whole
    /// picture, each axis on its own, the stick as it reads
    /// ([`PlayerInput::raw_axis`]: no dead zone, curve or smoothing). The
    /// left stick, then whichever was last moved clearly. With no pad it
    /// stays.
    fn point(&mut self, p: &dyn PlayerInput) {
        use romset::PadAxis::*;
        if !p.has_pad() {
            return;
        }
        let now =
            [(p.raw_axis(LeftStickX), p.raw_axis(LeftStickY)), (p.raw_axis(RightStickX), p.raw_axis(RightStickY))];
        let mut moved = [false; 2];
        for ((now, was), moved) in now.iter().zip(&mut self.was).zip(&mut moved) {
            if (now.0 - was.0).hypot(now.1 - was.1) > Self::MOVED {
                (*was, *moved) = (*now, true);
            }
        }
        // (Both at once: the one that was aiming stays.)
        if moved[usize::from(!self.right)] && !moved[usize::from(self.right)] {
            self.right = !self.right;
        }
        let (x, y) = now[usize::from(self.right)];
        let windows = cfg!(windows);
        self.at = (travel(x, windows), travel(y, windows));
    }
}

/// How far across the picture (0 to 1) a pointing stick reading `v` is:
/// an 8-bit stick's 0, 128 and 255 are one edge, the middle and the other,
/// with no dead band. gilrs reads those as -127/128, 1/128 and 1, and on
/// Windows as about -1, 1/255 and 1, so each half is scaled by itself. (A
/// finer stick's own middle is then a few thousandths off.)
fn travel(v: f32, windows: bool) -> f32 {
    let (low, mid) = if windows { (1.0 / 32768.0 - 1.0, 129.0 / 32768.0) } else { (1.0 / 128.0 - 1.0, 1.0 / 128.0) };
    let at = if v < mid { 0.5 * (v - low) / (mid - low) } else { 0.5 + 0.5 * (v - mid) / (1.0 - mid) };
    at.clamp(0.0, 1.0)
}

/// Where a player's devices stand, for [`apply_player`]. Keys are
/// `KeyboardEvent.code` names; pad buttons and axes follow the W3C standard
/// gamepad.
pub trait PlayerInput {
    fn key(&self, code: &str) -> bool;
    fn pad_button(&self, b: romset::PadButton) -> bool;
    /// Deflection of an axis: -1 to 1 for sticks, 0 to 1 for triggers.
    fn pad_axis(&self, a: romset::PadAxis) -> f32;
    /// [`Self::pad_axis`] as the pad sends it, past none of the player's
    /// tuning: a stick that points a gun ([`StickCursor`]).
    fn raw_axis(&self, a: romset::PadAxis) -> f32 {
        self.pad_axis(a)
    }
    /// Whether there is a pad to read at all.
    fn has_pad(&self) -> bool {
        true
    }
    /// [`Self::pad_axis`] for an axis that drives an analog input, which
    /// says whether it `steering` (`AnalogInput::steering`) so the player's
    /// tuning of steering can differ from that of other sticks.
    fn analog_axis(&self, a: romset::PadAxis, _steering: bool) -> f32 {
        self.pad_axis(a)
    }
    /// Whether a steering input read from axis `a` should skip the game's
    /// own dead band (`AnalogInput::game_dead`): the player's steering
    /// feel on a pad stick. Not for wheels, keys or other devices.
    fn skip_game_dead(&self, _a: romset::PadAxis) -> bool {
        false
    }
    /// What a bound element of a named device (a wheel, a pedal) reads, past
    /// its calibration and the player's tuning: -1 to 1, or 0 to 1.
    fn joy_axis(&self, _t: &JoyToken, _how: AxisUse) -> f32 {
        0.0
    }
    /// Whether a bound element of a named device is held.
    fn joy_button(&self, _t: &JoyToken) -> bool {
        false
    }
}

/// Whether `slot` is held on `p`: a key, a pad button or a named device's.
fn slot_held(p: &dyn PlayerInput, b: &Bindings, slot: Slot, inputs: &[Input]) -> bool {
    held(p, inputs) || b.joy_for(slot).iter().any(|t| p.joy_button(t))
}

/// Whether any of `inputs` is held on `p`.
pub fn held(p: &dyn PlayerInput, inputs: &[Input]) -> bool {
    inputs.iter().any(|i| match i {
        Input::Key(k) => p.key(k),
        Input::Pad(b) => p.pad_button(*b),
    })
}

/// Set every control of the game from a player's devices, each read
/// through its bindings (`romset::Bindings`: the manifest's, or the
/// player's remapped ones; the browser reads its touch controls through
/// the manifest's, whatever the keys and pad are remapped to). A button is
/// down if any source holds it; an analog follows the source deflecting it
/// most, keys and buttons holding it at full deflection over its axis
/// (or turning it there at the manifest's [`romset::KeyRamp`]).
pub fn apply_player(bus: &mut Model2Bus, sources: &[(&Bindings, &dyn PlayerInput)]) {
    let controls = bus.controls;
    let (buttons, analogs) = read_player_ramped(controls, sources, &mut bus.key_ramps);
    for (a, v) in controls.analogs.iter().zip(analogs) {
        bus.analog[a.channel as usize] = v;
    }
    let buttons = latch_gear(&mut bus.gear, controls, buttons);
    let outputs = bus.output_regs().get(VIEW_LAMPS).copied().unwrap_or(0);
    let buttons = cycle_view(&mut bus.view, controls, outputs, buttons);
    write_buttons(controls, &buttons, &mut bus.inputs);
}

/// Put the buttons' states on the ports (active low). Releases go first,
/// then presses: a gear's bits hold another's (Daytona's and Sega Rally's
/// 1st, 0x50, holds 3rd's 0x10), and a release after the press would raise
/// the shared bit and the game would read the wrong gear.
fn write_buttons(controls: &Controls, buttons: &[bool], inputs: &mut [u8; 4]) {
    for want in [false, true] {
        for (b, down) in controls.buttons.iter().zip(buttons) {
            if *down == want {
                if want {
                    inputs[b.port as usize] &= !b.bit;
                } else {
                    inputs[b.port as usize] |= b.bit;
                }
            }
        }
    }
}

/// A gear lever's position ([`romset::Shifter`]) and which of its buttons
/// were down last frame (for their edges).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GearLatch {
    /// The latched gear's index, `None` in neutral.
    pub gear: Option<usize>,
    held: u16,
    /// The player has a real H gate: a gear counts while its button is held,
    /// and letting it go is neutral (`gear_lever = gate`).
    pub gate: bool,
}

/// Games with a [`romset::Shifter`]: turn the gear buttons' presses into a
/// lever that stays put. A gear's press selects it; neutral's goes to
/// neutral; up and down step (neutral, then the gears in order, and they
/// stop at the ends). The gear buttons then read down only for the latched
/// gear, so the game sees the lever held there.
fn latch_gear(latch: &mut GearLatch, controls: &Controls, mut buttons: Vec<bool>) -> Vec<bool> {
    let Some(s) = &controls.shifter else { return buttons };
    let index = |n: &str| controls.buttons.iter().position(|b| b.name == n).unwrap_or(0);
    let names: Vec<usize> =
        s.gears.iter().map(|g| index(g)).chain([index(s.neutral), index(s.up), index(s.down)]).collect();
    let n = s.gears.len();
    let pressed = |i: usize| buttons[names[i]] && latch.held & (1 << i) == 0;
    let mut gear = latch.gear;
    for i in 0..n {
        if pressed(i) {
            gear = Some(i);
        } else if latch.gate && gear == Some(i) && latch.held & (1 << i) != 0 && !buttons[names[i]] {
            gear = None;
        }
    }
    if pressed(n) {
        gear = None;
    }
    if pressed(n + 1) {
        gear = Some(gear.map_or(0, |g| (g + 1).min(n - 1)));
    }
    if pressed(n + 2) {
        gear = gear.and_then(|g| g.checked_sub(1));
    }
    latch.held = names.iter().enumerate().fold(0, |m, (i, &b)| m | (buttons[b] as u16) << i);
    latch.gear = gear;
    for (i, &b) in names.iter().enumerate().take(n) {
        buttons[b] = gear == Some(i);
    }
    buttons
}

/// The output register a [`romset::ViewCycle`]'s lamps are on.
const VIEW_LAMPS: usize = 15;
/// Frames "Next view" holds the view button: two are seen (`daytona`,
/// `desert`), with room.
const VIEW_HOLD: u8 = 4;
/// Frames after a press before the lamps are believed again (they follow
/// the press, and `daytona`'s blinks 8 frames on, 8 off).
const VIEW_SETTLE: u8 = 30;

/// Where "Next view" ([`romset::ViewCycle`]) stands: players' state, not the
/// machine's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewLatch {
    /// The view last chosen (an index of the cycle's); None: the game's own
    /// first one.
    pub at: Option<usize>,
    held: bool,
    hold: u8,
    settle: u8,
    /// The pad is in operator mode, where the game's test menu reads the view
    /// buttons: "Next view" is view 1's button, held as long as it is.
    pub plain: bool,
}

impl ViewLatch {
    /// The game is elsewhere (a state loaded).
    pub fn forget(&mut self) {
        *self = ViewLatch { plain: self.plain, ..ViewLatch::default() };
    }
}

fn cycle_view(latch: &mut ViewLatch, controls: &Controls, outputs: u8, mut buttons: Vec<bool>) -> Vec<bool> {
    let Some(c) = &controls.view_cycle else { return buttons };
    let index = |n: &str| controls.buttons.iter().position(|b| b.name == n);
    let Some(next) = index(c.button) else { return buttons };
    let views: Vec<usize> = c.views.iter().filter_map(|v| index(v)).collect();
    let chosen = views.iter().position(|&b| buttons[b]);
    let press = step_view(latch, c, chosen, buttons[next], outputs);
    if let Some(&b) = press.and_then(|i| views.get(i)) {
        buttons[b] = true;
    }
    buttons
}

/// One frame of "Next view": `chosen` is the view whose own button is down
/// and `pressed` whether "Next view" is. The view (an index of the cycle's)
/// whose button to hold down, if any.
fn step_view(latch: &mut ViewLatch, c: &ViewCycle, chosen: Option<usize>, pressed: bool, outputs: u8) -> Option<usize> {
    let n = c.views.len();
    if latch.plain {
        latch.held = pressed;
        return (pressed && n > 0).then_some(0);
    }
    // Any view button chooses; else a lamp alone says which is on.
    if let Some(i) = chosen {
        (latch.at, latch.hold, latch.settle) = (Some(i), 0, VIEW_SETTLE);
    } else {
        let mut lit = c.lamps.iter().enumerate().filter(|l| outputs & l.1 != 0);
        if let (0, Some((i, _)), None) = (latch.settle, lit.next(), lit.next()) {
            latch.at = Some(i);
        }
        if pressed && !latch.held && n > 0 {
            latch.at = Some((latch.at.unwrap_or(c.start) + 1) % n);
            (latch.hold, latch.settle) = (VIEW_HOLD, VIEW_SETTLE);
        }
    }
    latch.held = pressed;
    let press = (latch.hold > 0).then_some(latch.at).flatten();
    latch.hold = latch.hold.saturating_sub(1);
    latch.settle = latch.settle.saturating_sub(1);
    press
}

/// Where the keys and buttons have moved each analog input with a
/// [`romset::KeyRamp`] (-1 to 1, by the manifest's order): they turn it at
/// that rate rather than jump to full deflection.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeyRamps([f32; 8]);

impl KeyRamps {
    /// One frame toward `target` (-1, 0 or 1, the keys held) for input `i`:
    /// out from the centre at `attack` frames for the whole way, back to
    /// it (and through it, toward the other side) at `release`.
    fn step(&mut self, i: usize, target: f32, r: romset::KeyRamp) -> f32 {
        let Some(at) = self.0.get_mut(i) else { return target };
        let out = target != 0.0 && (*at == 0.0 || (*at > 0.0) == (target > 0.0)) && target.abs() > at.abs();
        let frames = if out { r.attack } else { r.release };
        let step = 1.0 / frames.max(1) as f32;
        *at += (target - *at).clamp(-step, step);
        // Steps of 1/n add up to the ends only nearly: land on them.
        for end in [-1.0, 0.0, 1.0] {
            if (*at - end).abs() < 1e-4 {
                *at = end;
            }
        }
        *at
    }
}

/// What [`apply_player`] sets: each button's state and each analog's value,
/// in the manifest's order.
#[cfg(test)]
fn read_player(controls: &Controls, sources: &[(&Bindings, &dyn PlayerInput)]) -> (Vec<bool>, Vec<u8>) {
    read_player_ramped(controls, sources, &mut KeyRamps::default())
}

/// [`read_player`], moving the analogs with a key ramp by one frame.
fn read_player_ramped(
    controls: &Controls,
    sources: &[(&Bindings, &dyn PlayerInput)],
    ramps: &mut KeyRamps,
) -> (Vec<bool>, Vec<u8>) {
    let analogs = controls.analogs.iter().enumerate().map(|(i, a)| {
        // The first source holding a key decides; a source's key overrides
        // its axis.
        let (mut keys, mut axis, mut skip) = (0.0f32, 0.0f32, false);
        for (b, p) in sources {
            let k = if slot_held(*p, b, Slot::Neg(i), b.neg(i)) {
                -1.0
            } else if slot_held(*p, b, Slot::Pos(i), b.pos(i)) {
                1.0
            } else {
                0.0
            };
            if k != 0.0 {
                if keys == 0.0 {
                    keys = k;
                }
            } else {
                let d = b.axis(i).read(|x| p.analog_axis(x, a.steering));
                if d.abs() > axis.abs() {
                    axis = d;
                    skip = a.steering && p.skip_game_dead(b.axis(i).axis);
                }
                for t in b.joy_for(Slot::Axis(i)) {
                    let d = p.joy_axis(t, controls.axis_use(i));
                    if d.abs() > axis.abs() {
                        (axis, skip) = (d, false);
                    }
                }
            }
        }
        if let Some(r) = a.key_ramp {
            keys = ramps.step(i, keys, r);
        }
        if keys.abs() >= axis.abs() {
            a.value(keys)
        } else if skip {
            a.value_past_dead(axis)
        } else {
            a.value(axis)
        }
    });
    let buttons = (0..controls.buttons.len())
        .map(|i| sources.iter().any(|(b, p)| slot_held(*p, b, Slot::Button(i), b.button(i))));
    (buttons.collect(), analogs.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Next view" presses the view after the one chosen, by itself, by any
    /// view button or by the lamps, and in operator mode is view 1's button.
    #[test]
    fn next_view_presses_the_views_in_turn() {
        let c = &romset::games::find("daytona").unwrap().controls;
        let at = |n: &str| c.buttons.iter().position(|b| b.name == n).unwrap();
        let views = ["view1", "view2", "view3", "view4"].map(at);
        let mut latch = ViewLatch::default();
        // One frame with `down` held and `lamps` lit: which view is pressed.
        let frame = |latch: &mut ViewLatch, down: &[&str], lamps: u8| {
            let mut b = vec![false; c.buttons.len()];
            down.iter().for_each(|n| b[at(n)] = true);
            let b = cycle_view(latch, c, lamps, b);
            let on: Vec<usize> = (0..4).filter(|&i| b[views[i]]).collect();
            assert!(on.len() <= 1, "{on:?}");
            on.first().map(|i| i + 1)
        };
        // The game starts in view 3: the next is 4, held a few frames, once
        // however long the button is.
        let held: Vec<_> = (0..8).map(|_| frame(&mut latch, &["nextview"], 0)).collect();
        assert_eq!(held, [Some(4), Some(4), Some(4), Some(4), None, None, None, None]);
        assert_eq!(frame(&mut latch, &[], 0), None);
        assert_eq!(frame(&mut latch, &["nextview"], 0), Some(1));
        // A view's own button chooses too.
        assert_eq!(frame(&mut latch, &["view2"], 0), Some(2));
        assert_eq!(frame(&mut latch, &[], 0), None);
        assert_eq!(frame(&mut latch, &["nextview"], 0), Some(3));
        // The lamp is believed once the press has had time, and one alone.
        assert_eq!(latch.at, Some(2));
        (1..VIEW_SETTLE).for_each(|_| _ = frame(&mut latch, &[], 0x08));
        assert_eq!(latch.at, Some(2), "too soon");
        frame(&mut latch, &[], 0x18);
        assert_eq!(latch.at, Some(2), "two lamps say nothing");
        frame(&mut latch, &[], 0x08);
        assert_eq!(latch.at, Some(0));
        // Dark between blinks keeps it.
        frame(&mut latch, &[], 0);
        assert_eq!(frame(&mut latch, &["nextview"], 0), Some(2));
        // Loaded elsewhere: from the start again.
        latch.forget();
        assert_eq!(frame(&mut latch, &["nextview"], 0), Some(4));
        latch.plain = true;
        latch.forget();
        for _ in 0..8 {
            assert_eq!(frame(&mut latch, &["nextview"], 0), Some(1));
        }
        assert_eq!(frame(&mut latch, &[], 0), None);
    }

    fn topskatr() -> &'static Controls {
        &romset::games::find("topskatr").unwrap().controls
    }

    /// A pad stick that skips the game's dead band reads past it; a source
    /// that doesn't skip reads as before.
    #[test]
    fn a_stick_can_skip_the_games_dead_band() {
        struct Stick(f32, bool);
        impl PlayerInput for Stick {
            fn key(&self, _: &str) -> bool {
                false
            }
            fn pad_button(&self, _: romset::PadButton) -> bool {
                false
            }
            fn pad_axis(&self, _: romset::PadAxis) -> f32 {
                self.0
            }
            fn skip_game_dead(&self, _: romset::PadAxis) -> bool {
                self.1
            }
        }
        let c = &romset::games::DAYTONA.controls;
        let b = Bindings::defaults(c);
        let i = c.analogs.iter().position(|a| a.steering).unwrap();
        let (_, off) = read_player(c, &[(&b, &Stick(0.01, false))]);
        let (_, on) = read_player(c, &[(&b, &Stick(0.01, true))]);
        assert_eq!(off[i], c.analogs[i].value(0.01));
        assert_eq!(on[i], 0x80 + 7);
        let (_, full) = read_player(c, &[(&b, &Stick(1.0, true))]);
        assert_eq!(full[i], c.analogs[i].value(1.0));
        let (_, rest) = read_player(c, &[(&b, &Stick(0.0, true))]);
        assert_eq!(rest[i], 0x80);
    }

    /// A script presses "Next view" as a player does.
    #[test]
    fn a_script_presses_next_view() {
        let c = &romset::games::find("daytona").unwrap().controls;
        let s = InputScript::parse("nextview@1-2,nextview@50", c).unwrap();
        let mut bus = crate::bus::tests::bus("daytona");
        let view = |b: &Model2Bus, n: &str| {
            let v = c.button(n).unwrap();
            b.inputs[v.port as usize] & v.bit == 0
        };
        // Started in view 3: the fourth, then the first.
        for (frame, four, one) in [(0, false, false), (1, true, false), (4, true, false), (50, false, true)] {
            s.apply(frame, &mut bus);
            assert_eq!((view(&bus, "view4"), view(&bus, "view1")), (four, one), "frame {frame}");
        }
        assert!(s.frame_bytes(1, c).unwrap_err().contains("nextview"));
    }

    #[test]
    fn parses_buttons_and_analog() {
        let s = InputScript::parse("coin1@10-12, curving=0x40@5", topskatr()).unwrap();
        assert_eq!(s.events.len(), 2);
        assert_eq!(s.events[0], Event { action: Action::Button { port: 0, bit: 1 }, from: 10, to: 12, every: None });
        assert_eq!(
            s.events[1],
            Event { action: Action::Analog { channel: 0, value: 0x40 }, from: 5, to: 5, every: None }
        );
    }

    #[test]
    fn rejects_unknown_names() {
        assert!(InputScript::parse("kickflip@1", topskatr()).is_err());
        assert!(InputScript::parse("coin1", topskatr()).is_err());
    }

    #[test]
    fn parses_gun_aims() {
        let c = &romset::games::find("hotd").unwrap().controls;
        let s = InputScript::parse("gun1=10:20@5-6,gun2=off@7", c).unwrap();
        assert_eq!(s.events[0].action, Action::Gun { player: 0, at: Some((10, 20)) });
        assert_eq!(s.events[1].action, Action::Gun { player: 1, at: None });
        assert!(InputScript::parse("gun1=496:0@1", c).is_err());
        assert!(InputScript::parse("gun1=5@1", c).is_err());
    }

    /// A pointer drives `rchase2`'s stick channels (X on 1, Y on 3) and
    /// rests on the stick's centre: no aim, and the middle of the view, are
    /// not what the stick reads at rest.
    #[test]
    fn a_pointer_aims_a_stick_game_through_its_channels() {
        let c = &romset::games::find("rchase2").unwrap().controls;
        let (_, idle) = idle_bytes(c);
        assert_eq!((idle[1], idle[3]), (0x80, 0x80));
        let s = InputScript::parse("gun1=0:0@1-2,gun1=495:383@3", c).unwrap();
        let (_, left_top) = s.frame_bytes(1, c).unwrap();
        assert_eq!((left_top[1], left_top[3]), (0xC0, 0xC0));
        let (_, right_bottom) = s.frame_bytes(3, c).unwrap();
        assert_eq!(right_bottom[1], 0x40);
        assert!(right_bottom[3] < 0x40);
        // Frames the script doesn't aim stay at rest.
        assert_eq!(s.frame_bytes(9, c).unwrap().1[1], 0x80);
    }

    #[test]
    fn periodic_inputs_pulse() {
        let s = InputScript::parse("coin1@100-200/20", topskatr()).unwrap();
        let on: Vec<u64> = (90..150).filter(|&f| s.events[0].active(f)).collect();
        assert_eq!(on, [100, 101, 120, 121, 140, 141]);
        assert!(InputScript::parse("coin1@1-9/1", topskatr()).is_err());
    }

    /// What a recording writes, a script reads back as the same inputs on
    /// every frame, buttons and analog values both.
    #[test]
    fn a_recording_replays_as_the_inputs_it_saw() {
        let c = topskatr();
        let (jump, cur) = (&c.buttons[1], &c.analogs[0]);
        let mut rec = Recorder::default();
        let mut want = Vec::new();
        for f in 0..60u64 {
            let (mut inputs, mut analog) = ([0xffu8; 4], [0x80u8; 8]);
            analog[cur.channel as usize] = cur.centre;
            if (10..20).contains(&f) || f == 33 {
                inputs[jump.port as usize] &= !jump.bit;
            }
            if f > 40 {
                analog[cur.channel as usize] = cur.centre.wrapping_add((f % 7) as u8 + 1);
            }
            rec.sample(f, c, &inputs, &analog);
            rec.sample(f, c, &[0; 4], &[0; 8]); // a repeat of a frame is ignored
            want.push((inputs, analog));
        }
        let line = rec.tour("t");
        assert!(line.starts_with("t|60f|"), "{line}");
        let script = InputScript::parse(&rec.terms().join(","), c).unwrap();
        for (f, (inputs, analog)) in want.iter().enumerate() {
            let (mut i, mut a) = ([0xffu8; 4], [0x80u8; 8]);
            for x in c.analogs {
                a[x.channel as usize] = x.centre;
            }
            for e in script.events.iter().filter(|e| e.active(f as u64)) {
                match e.action {
                    Action::Button { port, bit } => i[port] &= !bit,
                    Action::Analog { channel, value } => a[channel] = value,
                    _ => {}
                }
            }
            assert_eq!(&i[..], &inputs[..], "buttons at frame {f}");
            assert_eq!(a[cur.channel as usize], analog[cur.channel as usize], "analog at frame {f}");
        }
    }

    /// A shifter's virtual buttons (no bits) are not written as held all
    /// the time, and a gear whose bits hold another's (Daytona's gear 1,
    /// 0x50, holds gear 3's 0x10) is written as itself alone.
    #[test]
    fn a_recording_writes_the_gear_not_the_lever_buttons() {
        let c = &romset::games::find("daytona").unwrap().controls;
        let g1 = c.button("gear1").unwrap();
        let mut rec = Recorder::default();
        for f in 0..10u64 {
            let (mut inputs, analog) = ([0xffu8; 4], [0x80, 0, 0, 0x80, 0x80, 0x80, 0x80, 0x80]);
            if (2..5).contains(&f) {
                inputs[g1.port as usize] &= !g1.bit;
            }
            rec.sample(f, c, &inputs, &analog);
        }
        assert_eq!(rec.terms(), ["gear1@2-4"]);
    }

    #[test]
    fn pokes_parse_and_are_told() {
        let c = topskatr();
        let s = InputScript::parse("poke=0x500010:0x7f@10-20,poke=0x500020:0x1234:w@5", c).unwrap();
        assert!(s.pokes());
        assert!(!InputScript::parse("coin-start", c).unwrap().pokes());
        assert!(InputScript::parse("poke=0x500010:0x100@1", c).unwrap_err().contains("does not fit"));
        assert!(InputScript::parse("poke=0x500010:1:q@1", c).unwrap_err().contains("width"));
        assert!(InputScript::parse("poke=zz:1@1", c).is_err());
    }

    #[test]
    fn coin_start_expands_to_each_games_script() {
        for g in romset::games::ALL {
            let s = InputScript::parse("coin-start", &g.controls).unwrap();
            let direct = InputScript::parse(g.controls.coin_start, &g.controls).unwrap();
            assert!(!s.events.is_empty());
            assert_eq!(s.events, direct.events, "{}", g.id);
        }
    }

    /// A keyboard and pad for tests: keys held, pad buttons held, one axis.
    struct Fake {
        keys: Vec<&'static str>,
        pad: Vec<romset::PadButton>,
        axis: (romset::PadAxis, f32),
    }

    impl PlayerInput for Fake {
        fn key(&self, code: &str) -> bool {
            self.keys.contains(&code)
        }
        fn pad_button(&self, b: romset::PadButton) -> bool {
            self.pad.contains(&b)
        }
        fn pad_axis(&self, a: romset::PadAxis) -> f32 {
            if a == self.axis.0 {
                self.axis.1
            } else {
                0.0
            }
        }
    }

    fn fake(keys: &[&'static str], pad: &[romset::PadButton], axis: (romset::PadAxis, f32)) -> Fake {
        Fake { keys: keys.to_vec(), pad: pad.to_vec(), axis }
    }

    /// A pad's two sticks as sent, past a tuning with a dead zone of half
    /// the travel.
    struct Sticks {
        left: (f32, f32),
        right: (f32, f32),
        pad: bool,
        /// Every button held.
        down: bool,
    }

    impl PlayerInput for Sticks {
        fn key(&self, _: &str) -> bool {
            false
        }
        fn pad_button(&self, _: romset::PadButton) -> bool {
            self.down
        }
        fn pad_axis(&self, a: romset::PadAxis) -> f32 {
            let v = self.raw_axis(a);
            if v.abs() > 0.5 {
                v
            } else {
                0.0
            }
        }
        fn raw_axis(&self, a: romset::PadAxis) -> f32 {
            use romset::PadAxis::*;
            match a {
                LeftStickX => self.left.0,
                LeftStickY => self.left.1,
                RightStickX => self.right.0,
                RightStickY => self.right.1,
                _ => 0.0,
            }
        }
        fn has_pad(&self) -> bool {
            self.pad
        }
    }

    fn sticks(left: (f32, f32), right: (f32, f32)) -> Sticks {
        Sticks { left, right, pad: true, down: false }
    }

    /// Where it aims, to a hundredth.
    fn aim(cursor: &mut StickCursor, p: &Sticks) -> (f32, f32) {
        let b = Bindings::defaults(&romset::games::BEL.controls);
        let at = cursor.update(p, &b, true).at.unwrap();
        hundredths(at)
    }

    fn hundredths(at: (f32, f32)) -> (f32, f32) {
        ((at.0 * 100.0).round() / 100.0, (at.1 * 100.0).round() / 100.0)
    }

    /// What gilrs makes of an 8-bit stick's byte, on Windows and elsewhere
    /// (up and down come out the same way round after its flip and ours).
    fn byte(b: u8, windows: bool) -> f32 {
        if windows {
            (f32::from(b) * 257.0 + 1.0) / 32768.0 - 1.0
        } else {
            (f32::from(b) + 1.0) / 128.0 - 1.0
        }
    }

    /// Every value of an 8-bit stick: 0, 128 and 255 are the edges and the
    /// middle, each step moves on by about as much as any other.
    #[test]
    fn every_step_of_an_8_bit_stick_moves_the_crosshair() {
        for windows in [false, true] {
            let at: Vec<f32> = (0..=255).map(|b| travel(byte(b, windows), windows)).collect();
            assert_eq!((at[0], at[128], at[255]), (0.0, 0.5, 1.0), "windows {windows}");
            for (b, pair) in at.windows(2).enumerate() {
                let step = pair[1] - pair[0];
                assert!((0.0038..0.0040).contains(&step), "windows {windows}, {b}: {step}");
            }
        }
    }

    /// Pointing: the crosshair is where the stick is, to every edge and
    /// corner, each axis on its own, with no dead zone.
    #[test]
    fn a_pointing_stick_is_the_crosshair() {
        let mut c = StickCursor::default();
        let v = |b| byte(b, cfg!(windows));
        let mut at = |x, y| aim(&mut c, &sticks((v(x), v(y)), (v(128), v(128))));
        for (x, y, want) in [
            (128, 128, (0.5, 0.5)),
            (0, 0, (0.0, 0.0)),
            (255, 0, (1.0, 0.0)),
            (0, 255, (0.0, 1.0)),
            (255, 255, (1.0, 1.0)),
            (0, 128, (0.0, 0.5)),
            (128, 255, (0.5, 1.0)),
        ] {
            assert_eq!(at(x, y), want, "{x} {y}");
        }
    }

    /// One stick aims as a whole: the left, then whichever was last moved
    /// clearly. No pad, no movement.
    #[test]
    fn the_pointing_stick_is_the_last_one_moved() {
        let mut c = StickCursor::default();
        // Noise on the right stick takes nothing over, not even while the left
        // one rests in the middle.
        assert_eq!(aim(&mut c, &sticks((0.0, 0.0), (0.2, -0.1))), (0.5, 0.5));
        assert_eq!(aim(&mut c, &sticks((0.5, 0.0), (-0.1, 0.1))), (0.75, 0.5));
        // The right one, moved clearly: both its axes.
        assert!(!c.points_right());
        assert_eq!(aim(&mut c, &sticks((0.5, 0.0), (-0.5, 0.0))), (0.25, 0.5));
        assert!(c.points_right());
        // The left one's noise does not take it back.
        assert_eq!(aim(&mut c, &sticks((0.52, 0.02), (-0.5, 0.0))), (0.25, 0.5));
        assert_eq!(aim(&mut c, &sticks((0.5, -0.5), (-0.5, 0.0))), (0.75, 0.25));
        // Both at once: the one aiming stays.
        assert_eq!(aim(&mut c, &sticks((-0.5, -0.5), (0.5, 0.5))), (0.25, 0.25));
        let gone = Sticks { left: (0.0, 0.0), right: (0.0, 0.0), pad: false, down: false };
        assert_eq!(aim(&mut c, &gone), (0.25, 0.25));
    }

    /// A cursor's crosshair is drawn only once its pad aims: not for noise,
    /// jitter or a button held from before; hidden, it takes a new use.
    #[test]
    fn a_crosshair_shows_once_the_pad_is_used() {
        let b = Bindings::defaults(&romset::games::HOTD.controls);
        let read = |c: &mut StickCursor, x: f32, down: bool, point: bool| {
            let p = Sticks { left: (x, 0.0), right: (0.0, 0.0), pad: true, down };
            c.update(&p, &b, point);
            c.shown()
        };
        // Moving the crosshair: a push, not drift.
        let mut c = StickCursor::default();
        assert!(!read(&mut c, 0.0, false, false) && !read(&mut c, 0.15, false, false));
        assert!(read(&mut c, 0.6, false, false));
        assert!(read(&mut c, 0.0, false, false), "it does not time out");
        let at = c.at;
        c.hide();
        assert!(!c.shown() && c.at == at, "hiding keeps the aim");
        assert!(!read(&mut c, 0.0, false, false) && read(&mut c, -0.6, false, false));
        // Fire or reload, pressed rather than held from before.
        let mut c = StickCursor::default();
        assert!(!read(&mut c, 0.0, true, false) && !read(&mut c, 0.0, true, false));
        assert!(!read(&mut c, 0.0, false, false) && read(&mut c, 0.0, true, false));
        // Pointing: a clear change from where it was, wherever that was.
        let mut c = StickCursor::default();
        assert!(!read(&mut c, 0.7, false, true) && !read(&mut c, 0.73, false, true));
        assert!(!read(&mut c, 0.68, false, true));
        assert!(read(&mut c, 0.85, false, true));
        c.hide();
        assert!(!read(&mut c, 0.85, false, true) && read(&mut c, 0.6, false, true));
        // The aim is the same shown or hidden.
        let (mut a, mut h) = (StickCursor::default(), StickCursor::default());
        read(&mut a, 0.6, false, true);
        h.hide();
        read(&mut h, 0.6, false, true);
        assert_eq!(a.at, h.at);
    }

    /// Two players' guns each go where their own pad points, past the
    /// tuning's dead zone; not pointing, the sticks move them as before.
    #[test]
    fn two_players_point_their_own_guns() {
        let mut bus = crate::bus::tests::bus("bel");
        let b = Bindings::defaults(bus.controls);
        let mut cursors = [StickCursor::default(); 2];
        let pads = [sticks((-1.0, -1.0), (0.0, 0.0)), sticks((0.2, 0.0), (0.0, 0.0))];
        let guns = bus.controls.guns;
        let mut want = bus.analog;
        for ((g, p), at) in (0..2).zip(&pads).zip([(0.0, 0.0), (0.6, 0.5)]) {
            let state = cursors[g].update(p, &b, true);
            let aimed = state.at.unwrap();
            assert_eq!(hundredths(aimed), at);
            apply_gun(&mut bus, g, state);
            let romset::GunSource::Analog { x, y } = guns[g].source else { panic!() };
            let (rx, ry) = guns[g].raw(aimed.0, aimed.1);
            (want[x as usize], want[y as usize]) = (rx.min(255) as u8, ry.min(255) as u8);
        }
        assert_eq!(bus.analog, want);
        // The default: 0.2 is in the dead zone, and a full stick moves a
        // fiftieth of the width a frame and stays there.
        let mut moved = StickCursor::default();
        assert_eq!(moved.update(&pads[1], &b, false).at, Some((0.5, 0.5)));
        assert_eq!(moved.update(&sticks((1.0, 0.0), (0.0, 0.0)), &b, false).at, Some((0.52, 0.5)));
        assert_eq!(moved.update(&pads[1], &b, false).at, Some((0.52, 0.5)));
    }

    #[test]
    fn players_follow_their_bindings() {
        use romset::{PadAxis, PadButton};
        let c = topskatr();
        let jump = c.buttons.iter().position(|b| b.name == "jumpfront").unwrap();
        let tail = c.buttons.iter().position(|b| b.name == "jumptail").unwrap();
        let defaults = Bindings::defaults(c);
        // The manifest's: Z jumps, the left stick steers.
        let p = fake(&["KeyZ"], &[], (PadAxis::LeftStickX, 1.0));
        let (b, a) = read_player(c, &[(&defaults, &p)]);
        assert!(b[jump] && !b[tail]);
        assert_eq!(a[0], c.analogs[0].value(1.0));
        // Remapped: J jumps (not Z), the right stick steers, inverted.
        let text = "jumpfront = KeyJ\ncurving.axis = -RightStickX\n";
        let mine = Bindings::with_overrides(c, text, romset::bindings::RESERVED_KEYS);
        let (b, a) = read_player(c, &[(&mine, &p)]);
        assert!(!b[jump]);
        assert_eq!(a[0], c.analogs[0].value(0.0));
        let q = fake(&["KeyJ"], &[], (PadAxis::RightStickX, 0.5));
        let (b, a) = read_player(c, &[(&mine, &q)]);
        assert!(b[jump]);
        assert_eq!(a[0], c.analogs[0].value(-0.5));
        // A key held overrides the axis; two sources merge (the browser's
        // touch controls through the manifest's bindings).
        let r = fake(&["ArrowRight"], &[], (PadAxis::RightStickX, -1.0));
        assert_eq!(read_player(c, &[(&mine, &r)]).1[0], c.analogs[0].value(1.0));
        let touch = fake(&[], &[PadButton::South], (PadAxis::LeftStickX, -0.25));
        let none = fake(&[], &[], (PadAxis::None, 0.0));
        let (b, a) = read_player(c, &[(&mine, &none), (&defaults, &touch)]);
        assert!(b[jump]);
        assert_eq!(a[0], c.analogs[0].value(-0.25));
    }

    #[test]
    fn keys_turn_a_ramped_wheel_gradually() {
        use romset::PadAxis;
        let c = &romset::games::find("daytona").unwrap().controls;
        let wheel = &c.analogs[0];
        let r = wheel.key_ramp.unwrap();
        let defaults = Bindings::defaults(c);
        let mut ramps = KeyRamps::default();
        let mut frame = |keys: &[&'static str], axis: f32| {
            let p = fake(keys, &[], (PadAxis::LeftStickX, axis));
            read_player_ramped(c, &[(&defaults, &p)], &mut ramps).1[0]
        };
        // Right held: out to full lock over `attack` frames, one step each.
        let out: Vec<u8> = (0..r.attack).map(|_| frame(&["ArrowRight"], 0.0)).collect();
        assert!(out.windows(2).all(|w| w[1] > w[0]));
        assert_eq!(out[0], wheel.value(1.0 / r.attack as f32));
        assert_eq!(*out.last().unwrap(), wheel.value(1.0));
        assert_eq!(frame(&["ArrowRight"], 0.0), wheel.value(1.0));
        // Let go: back to the centre over `release` frames.
        let back: Vec<u8> = (0..r.release).map(|_| frame(&[], 0.0)).collect();
        assert!(back.windows(2).all(|w| w[1] < w[0]));
        assert_eq!(*back.last().unwrap(), wheel.centre);
        // Left after a short tap right: back through the centre at the
        // release rate, then out at the attack rate.
        frame(&["ArrowRight"], 0.0);
        frame(&["ArrowRight"], 0.0);
        let left: Vec<u8> = (0..4).map(|_| frame(&["ArrowLeft"], 0.0)).collect();
        assert!(left.windows(2).all(|w| w[1] < w[0]) && left[3] < wheel.centre);
        // A stick is the player's own hand: it goes straight through.
        let mut ramps = KeyRamps::default();
        let p = fake(&[], &[], (PadAxis::LeftStickX, -1.0));
        assert_eq!(read_player_ramped(c, &[(&defaults, &p)], &mut ramps).1[0], wheel.value(-1.0));
        // Games without a ramp keep the keys a switch.
        let s = &romset::games::find("srallyc").unwrap().controls;
        let p = fake(&["ArrowRight"], &[], (PadAxis::None, 0.0));
        let sb = Bindings::defaults(s);
        assert_eq!(read_player_ramped(s, &[(&sb, &p)], &mut KeyRamps::default()).1[0], s.analogs[0].value(1.0));
    }

    #[test]
    fn the_gear_lever_stays_where_it_is_put() {
        let c = &romset::games::find("srallyc").unwrap().controls;
        let defaults = Bindings::defaults(c);
        let gear_of = |b: &[bool]| {
            (0..4).find(|&i| b[c.buttons.iter().position(|x| x.name == format!("gear{}", i + 1)).unwrap()])
        };
        let mut latch = GearLatch::default();
        let mut step = |keys: &[&'static str]| {
            let p = fake(keys, &[], (romset::PadAxis::None, 0.0));
            let (b, _) = read_player(c, &[(&defaults, &p)]);
            gear_of(&latch_gear(&mut latch, c, b))
        };
        assert_eq!(step(&[]), None);
        assert_eq!(step(&["KeyW"]), Some(1));
        assert_eq!(step(&[]), Some(1), "stays after release");
        assert_eq!(step(&["KeyA"]), Some(2));
        assert_eq!(step(&["KeyA"]), Some(2), "a held key steps once");
        assert_eq!(step(&[]), Some(2));
        assert_eq!(step(&["KeyZ"]), Some(1));
        assert_eq!(step(&[]), Some(1));
        assert_eq!(step(&["KeyZ"]), Some(0));
        assert_eq!(step(&[]), Some(0));
        assert_eq!(step(&["KeyZ"]), None, "down from first is neutral");
        assert_eq!(step(&[]), None);
        assert_eq!(step(&["KeyA"]), Some(0), "up from neutral is first");
        assert_eq!(step(&[]), Some(0));
        assert_eq!(step(&["KeyX"]), None);
        assert_eq!(step(&["KeyR"]), Some(3));
        assert_eq!(step(&[]), Some(3));
        assert_eq!(step(&["KeyA"]), Some(3), "stops at the top");
    }

    /// Issue #15: the port bits the game reads are each gear's own, in
    /// order up and down the gate (1st and 2nd once read as 3rd and 4th,
    /// because a later release raised a bit the gear shares).
    #[test]
    fn the_gate_steps_through_every_gear_on_the_port() {
        for id in ["srallyc", "daytona", "dayton93"] {
            let g = romset::games::find(id).unwrap();
            let c = &g.controls;
            let sh = c.shifter.as_ref().unwrap();
            let defaults = Bindings::defaults(c);
            let bit = |n: &str| c.button(n).unwrap();
            let all = sh.gears.iter().fold(0, |m, n| m | bit(n).bit);
            let mut latch = GearLatch::default();
            let mut inputs = [0xffu8; 4];
            let mut press = |key: &'static str| {
                for keys in [vec![key], vec![]] {
                    let p = fake(&keys, &[], (romset::PadAxis::None, 0.0));
                    let (b, _) = read_player(c, &[(&defaults, &p)]);
                    let b = latch_gear(&mut latch, c, b);
                    write_buttons(c, &b, &mut inputs);
                }
                !inputs[bit(sh.gears[0]).port as usize] & all
            };
            let own: Vec<u8> = sh.gears.iter().map(|n| bit(n).bit).collect();
            for g in [0, 1, 2, 3] {
                assert_eq!(press("KeyA"), own[g], "{id}: up to gear {}", g + 1);
            }
            for g in [2, 1, 0] {
                assert_eq!(press("KeyZ"), own[g], "{id}: down to gear {}", g + 1);
            }
            assert_eq!(press("KeyZ"), 0, "{id}: down to neutral");
        }
    }

    /// A named device's elements, by token, beside a pad.
    struct Joy(Vec<(&'static str, f32)>, f32);
    impl PlayerInput for Joy {
        fn key(&self, _: &str) -> bool {
            false
        }
        fn pad_button(&self, _: romset::PadButton) -> bool {
            false
        }
        fn pad_axis(&self, _: romset::PadAxis) -> f32 {
            self.1
        }
        fn skip_game_dead(&self, _: romset::PadAxis) -> bool {
            true
        }
        fn joy_axis(&self, t: &JoyToken, _: AxisUse) -> f32 {
            self.0.iter().find(|x| x.0 == t.to_string()).map_or(0.0, |x| x.1)
        }
        fn joy_button(&self, t: &JoyToken) -> bool {
            self.joy_axis(t, AxisUse::OneWay) > 0.5
        }
    }

    fn wheel_on(id: &str) -> Bindings {
        let mut b = Bindings::defaults(&romset::games::find(id).unwrap().controls);
        for (slot, t) in [
            ("wheel.axis", "joy:346e:0004/a0"),
            ("gas.axis", "joy:346e:0004/a2"),
            ("gear1", "joy:346e:0004/b1"),
            ("gear3", "joy:346e:0004/b3"),
        ] {
            assert!(b.set_joy(b.slot_named(slot).unwrap(), Some(vec![JoyToken::parse(t).unwrap()])));
        }
        b
    }

    /// A wheel adds to the pad: the one deflected most drives, and the
    /// skipped dead band is the pad stick's alone.
    #[test]
    fn a_wheel_and_a_pad_both_steer() {
        let c = &romset::games::DAYTONA.controls;
        let b = wheel_on("daytona");
        let i = c.analogs.iter().position(|a| a.steering).unwrap();
        let read = |joy: f32, pad: f32| read_player(c, &[(&b, &Joy(vec![("joy:346e:0004/a0", joy)], pad))]).1[i];
        assert_eq!(read(-1.0, 0.0), c.analogs[i].value(-1.0));
        assert_eq!(read(0.0, 0.5), c.analogs[i].value_past_dead(0.5));
        assert_eq!(read(0.01, 0.0), c.analogs[i].value(0.01), "a wheel does not skip the game's dead band");
        assert_eq!(read(-0.8, 0.5), c.analogs[i].value(-0.8));
        assert_eq!(read(0.0, 0.0), c.analogs[i].centre);
    }

    #[test]
    fn a_real_gate_is_in_neutral_when_no_gear_is_held() {
        let c = &romset::games::DAYTONA.controls;
        let b = wheel_on("daytona");
        for gate in [false, true] {
            let mut latch = GearLatch { gate, ..GearLatch::default() };
            let mut step = |held: &[&'static str]| {
                let p = Joy(held.iter().map(|t| (*t, 1.0)).collect(), 0.0);
                let (v, _) = read_player(c, &[(&b, &p)]);
                latch_gear(&mut latch, c, v);
                latch.gear
            };
            assert_eq!(step(&["joy:346e:0004/b1"]), Some(0));
            assert_eq!(step(&["joy:346e:0004/b1"]), Some(0));
            assert_eq!(step(&[]), if gate { None } else { Some(0) });
            assert_eq!(step(&["joy:346e:0004/b3"]), Some(2));
            // Straight from one gear to the next, both seen in one read.
            assert_eq!(step(&["joy:346e:0004/b1"]), Some(0));
        }
    }
}
