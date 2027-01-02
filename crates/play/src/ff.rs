//! Controller rumble from the games' force feedback commands (stage 1 of
//! docs/force-feedback.md, issue #25). On by default, for gamepads.
//!
//! The split: `romset::feedback` decodes a game's drive-board bytes into a
//! generic `Feedback` (kind, strength, push); this module decides which of
//! those a pad plays (`Driver`), turns that into two motor magnitudes
//! (`motors`) and drives the pad through gilrs' rumble effects (`Output`).
//!
//! The rule (docs/force-feedback.md, section 6): **events rumble, levels do
//! not.** A kick, or `daytona`'s UNCENTERING, plays at its own strength for
//! as long as the game sends it. Centring, spring and clutch are states of
//! a wheel and play nothing. A steering force plays nothing however strong
//! it is; only a jolt in it, there and back within a few frames, does, and
//! only while the wheel is held still: a quick turn of the wheel makes the
//! same jolt. Nothing here touches emulation: the bytes are read from a
//! diagnostics tap on the bus (`Bus::ff_tap`) or, for a game that sends the
//! force beside its lamps, from the lamp byte (`Bus::lamp_latch`).

use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Repeat};
use gilrs::{GamepadId, Gilrs};
use romset::{Bump, BumpReader, Bumps, Decoded, Feedback, FfKind, FfProtocol, Ground, Jolts, Under};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// `force_feedback`: what the games' commands do to the controller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Nothing is sent to any device.
    Off,
    /// The pad's rumble motors (Linux and Windows; the gamepad has to
    /// support force feedback). Only games whose commands are decoded, and
    /// only pads: a wheel or stick set up as such never gets it.
    #[default]
    Rumble,
}

/// How long a stop may take to reach the pad: two ticks of gilrs' thread.
pub const STOP_REACHES_PAD: Duration = Duration::from_millis(100);

/// `REMODEL_NO_RUMBLE` is set: no pad is ever driven, whatever the settings
/// say. The scripts that run a player unseen set it, since the machine's pad
/// may be in somebody's hands.
pub fn silenced() -> bool {
    std::env::var_os("REMODEL_NO_RUMBLE").is_some()
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Rumble => "rumble",
        }
    }

    pub fn parse(v: &str) -> Option<Mode> {
        match v.trim().to_lowercase().as_str() {
            "rumble" => Some(Mode::Rumble),
            w => crate::settings::parse_bool(w).map(|on| if on { Mode::Rumble } else { Mode::Off }),
        }
    }
}

/// The gain when `ff_gain` is `auto`, in percent, before the family's
/// multiplier: the levels below as they were chosen by feel.
pub const GAIN_DEFAULT: u8 = 100;

/// The smallest strength a non-zero request is raised to (with a non-zero
/// gain): small motor drive may not start the motor, and gilrs zeroes
/// anything under 5%. GUESS, to tune on hardware.
pub const MIN_LEVEL: f32 = 0.25;

/// How a pad is recognised in [`FAMILY_GAINS`]: all the parts given must
/// match (a part left `None` matches anything).
#[derive(Clone, Copy, Debug)]
pub struct Family {
    /// What the row is for (shown in the `ff` log line).
    pub label: &'static str,
    /// USB vendor id (gilrs `vendor_id`).
    pub vendor: Option<u16>,
    /// USB product id (gilrs `product_id`).
    pub product: Option<u16>,
    /// A lower-case part of the pad's name.
    pub name_has: Option<&'static str>,
    /// Multiplier on the gain (1.0: as set).
    pub mult: f32,
}

/// The per-controller-family multiplier on the gain, first match wins;
/// anything else is 1.0. All 1.0 for now. Edit here when a family is
/// measured: one row per family, ids from the `controller` startup lines.
///
/// Notes (docs/force-feedback.md, "Host side, verified"): a DualSense on
/// older firmware (before 2.24) may feel stronger than an Xbox pad at the
/// same numbers (0.5 would match; opt-in, not the default, as the firmware
/// cannot be seen); tested Switch pads treat any non-zero level as on/off.
pub const FAMILY_GAINS: &[Family] = &[
    Family { label: "Xbox", vendor: Some(0x045e), product: None, name_has: None, mult: 1.0 },
    Family { label: "8BitDo", vendor: Some(0x2dc8), product: None, name_has: None, mult: 1.0 },
    Family { label: "PlayStation", vendor: Some(0x054c), product: None, name_has: None, mult: 1.0 },
    Family { label: "Nintendo", vendor: Some(0x057e), product: None, name_has: None, mult: 1.0 },
    Family { label: "Steam", vendor: Some(0x28de), product: None, name_has: None, mult: 1.0 },
    Family { label: "by name: xbox", vendor: None, product: None, name_has: Some("xbox"), mult: 1.0 },
];

/// The family multiplier for a pad, with the row's label.
pub fn family_mult(name: &str, vendor: Option<u16>, product: Option<u16>) -> (f32, &'static str) {
    let name = name.to_lowercase();
    for f in FAMILY_GAINS {
        let ok = f.vendor.is_none_or(|v| vendor == Some(v))
            && f.product.is_none_or(|p| product == Some(p))
            && f.name_has.is_none_or(|n| name.contains(n));
        if ok {
            return (f.mult, f.label);
        }
    }
    (1.0, "default")
}

/// How the force feedback side of gilrs is had when rumble is first
/// wanted. gilrs decides at build time whether it starts its force feedback
/// thread (which refreshes zero rumble 20 times a second on every pad that
/// has it) and cannot add one later, so the player's own gilrs is built with
/// it only when a setting asks for rumble at start-up; a rumble wanted later
/// (turned on in the menu, or Test rumble) builds a second gilrs, with force
/// feedback, that does nothing but rumble. The player's input stays on the
/// first, so no pad id, seat or button state is disturbed. The second gilrs
/// is built at most once per process and never dropped: gilrs 0.11's force
/// feedback thread has no way to stop and a dropped instance leaves it
/// running (it would keep sending zero rumble to the pad at 20 Hz), so each
/// rebuild would leak another. When nothing wants rumble the effects are
/// stopped and dropped; the instance and its thread stay until the player
/// quits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    /// The player's gilrs has the force feedback thread.
    Main,
    /// The second gilrs has been built already.
    Own,
    /// Build the second gilrs now.
    Build,
}

/// Which gilrs rumble is played through, and whether one must be built:
/// `main_ff`: the player's gilrs was built with force feedback; `own_built`:
/// the second one exists.
pub fn host(main_ff: bool, own_built: bool) -> Host {
    match (main_ff, own_built) {
        (true, _) => Host::Main,
        (false, true) => Host::Own,
        (false, false) => Host::Build,
    }
}

/// A pad as two gilrs instances both report it: name and UUID.
pub type PadIdent = (String, String);

/// The pad in `to` that is the pad `id` of `from`: the two lists are what
/// two gilrs instances report (id, name and UUID); same-looking pads are
/// matched in order (the second of two identical pads is the second).
pub fn translate<I: Copy + PartialEq, J: Copy>(from: &[(I, PadIdent)], id: I, to: &[(J, PadIdent)]) -> Option<J> {
    let key = &from.iter().find(|(i, _)| *i == id)?.1;
    let nth = from.iter().filter(|(_, k)| k == key).position(|(i, _)| *i == id)?;
    to.iter().filter(|(_, k)| k == key).nth(nth).map(|(j, _)| *j)
}

/// The gain in percent a pad plays at: the setting (`None`: auto) times the
/// pad's family multiplier.
pub fn gain_for(setting: Option<u8>, name: &str, vendor: Option<u16>, product: Option<u16>) -> u8 {
    let (mult, _) = family_mult(name, vendor, product);
    (setting.unwrap_or(GAIN_DEFAULT) as f32 * mult).round().min(100.0) as u8
}

/// How long Test rumble runs, in milliseconds.
pub const TEST_MS: u64 = 500;

/// The motors Test rumble drives: full strength, both, at the gain.
pub fn test_motors(gain: u8) -> Motors {
    motors(1.0, gain)
}

/// The two rumble motors' magnitudes, as gilrs takes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motors {
    /// The big, low-frequency motor (the left grip on most pads).
    pub strong: u16,
    /// The small, high-frequency motor (the right grip).
    pub weak: u16,
}

impl Motors {
    pub const OFF: Motors = Motors { strong: 0, weak: 0 };
}

/// What a rumble of `strength` makes the motors do at `gain` percent
/// (clamped to 100): the same on both. The direction a game pushes the
/// wheel in is not used: a pad's motors differ in feel, not in side.
pub fn motors(strength: f32, gain: u8) -> Motors {
    let m = (strength.clamp(0.0, 1.0) * gain.min(100) as f32 / 100.0).clamp(0.0, 1.0);
    let m = if m > 0.0 { m.max(MIN_LEVEL) } else { 0.0 };
    let u = (m * u16::MAX as f32).round().clamp(0.0, u16::MAX as f32) as u16;
    Motors { strong: u, weak: u }
}

/// How long an event is felt at least, in frames: 12 is 0.2 s. Of a pulse
/// of 0.1 s at 43% almost nothing was felt on a DualShock 4 (2026-12-23):
/// its motors have hardly started by then.
pub const PULSE_FRAMES: u32 = 12;

/// The motors' level for the weakest event; a full one gets 1. A light hit
/// has to turn a motor too, so a game's 0.43 (a car in `daytona`) is 0.8.
pub const FELT_MIN: f32 = 0.65;

/// A hard hit the game sends once (from `HARD_HIT` up: a wall in
/// `daytona`) fades out over this many frames more.
pub const TAIL_FRAMES: u32 = 12;
pub const HARD_HIT: f32 = 0.8;

/// Held against a wall, `indy500` kicks for 24 frames of about every 28, and
/// `sgt24h` has a new touch every 2 to 4 frames, for as long as the car is
/// there. After `SCRAPE_FRAMES` of that, with no pause of `SCRAPE_PAUSE`
/// frames or more, the motors go down to `SCRAPE_LEVEL` of their level until
/// there is one, or a hard hit. A GUESS.
pub const SCRAPE_FRAMES: u32 = 60;
pub const SCRAPE_PAUSE: u32 = 20;
pub const SCRAPE_LEVEL: f32 = 0.6;

/// The motors' level for an event of `strength`.
fn felt(strength: f32) -> f32 {
    if strength > 0.0 {
        FELT_MIN + (1.0 - FELT_MIN) * strength.min(1.0)
    } else {
        0.0
    }
}

/// A jolt in a steering force: it moves by at least `JOLT_SWING` (full left
/// to full right is 2) one way and then at least as much back, all within
/// `JOLT_FRAMES`. Steering moves the force one way at a time, a bump
/// throws it there and back; chosen on scripted runs, not felt on a pad.
pub const JOLT_FRAMES: usize = 10;
pub const JOLT_SWING: f32 = 0.4;

/// A quick turn of the wheel throws the force there and back as a bump
/// does. So when the wheel has moved by `TURN` (of centre to full lock)
/// within `TURN_FRAMES`, jolts are ignored for `TURN_MUTE` frames, about
/// as long as the force swings after a tap. Chosen on scripted taps, none
/// of which is felt with it (docs/force-feedback.md, section 6).
pub const TURN: f32 = 0.1;
pub const TURN_FRAMES: usize = 5;
pub const TURN_MUTE: u32 = 20;

/// The ground rumble: the small motor alone, from `GROUND_SLOW` just moving
/// to `GROUND_FAST` at speed, times the ground's own level (`romset::Ground`),
/// and times `GROUND_ONE_SIDE` with only one side's wheels on it. Not felt on
/// a pad yet: tune here.
pub const GROUND_SLOW: f32 = 0.45;
pub const GROUND_FAST: f32 = 0.8;
pub const GROUND_ONE_SIDE: f32 = 0.8;
/// A touch lasts this many frames at least (0.1 s): a motor takes about
/// that long to start, and a kerb crossed at speed is shorter. A longer
/// stretch ends with the frame the wheels leave it.
pub const GROUND_LEAST_FRAMES: u32 = 6;

/// The small motor's level for what the wheels are on.
fn ground_level(u: &Under) -> f32 {
    let level = |s: Option<&romset::Surface>| s.map_or(0.0, |s| s.level);
    let (l, r) = (level(u.left), level(u.right));
    let sides = if l > 0.0 && r > 0.0 { 1.0 } else { GROUND_ONE_SIDE };
    (GROUND_SLOW + (GROUND_FAST - GROUND_SLOW) * u.speed) * l.max(r) * sides
}

/// A game's ground rumble from frame to frame.
#[derive(Clone, Copy, Debug, Default)]
struct GroundRumble {
    table: Option<&'static Ground>,
    under: Option<Under>,
    level: f32,
    /// Frames this stretch has been felt.
    frames: u32,
}

impl GroundRumble {
    fn frame(&mut self, under: Option<Under>) {
        self.under = under;
        match under {
            Some(u) => {
                self.level = ground_level(&u);
                self.frames += 1;
            }
            None if self.level > 0.0 && self.frames < GROUND_LEAST_FRAMES => self.frames += 1,
            None => self.forget(),
        }
    }

    fn forget(&mut self) {
        *self = GroundRumble { table: self.table, ..GroundRumble::default() };
    }

    /// The motors with the ground under an event's: the big one is the
    /// event's alone.
    fn under_event(&self, m: Motors, gain: u8) -> Motors {
        Motors { weak: m.weak.max(motors(self.level, gain).weak), ..m }
    }
}

/// With no game frame for this long the motors stop: a network game that
/// waits for another machine, or a window that is not redrawn.
pub const SILENCE: Duration = Duration::from_millis(150);

/// The jolt in the last forces (oldest first): the smaller of its two
/// swings, 0 if there is none.
fn jolt(forces: &VecDeque<f32>) -> f32 {
    let mut best = 0.0f32;
    for k in 1..forces.len().saturating_sub(1) {
        let peak = forces[k];
        let (mut out, mut back) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
        for (i, &f) in forces.iter().enumerate() {
            let side = if i < k { &mut out } else { &mut back };
            side.0 = side.0.max(peak - f);
            side.1 = side.1.max(f - peak);
        }
        best = best.max(out.0.min(back.0)).max(out.1.min(back.1));
    }
    if best >= JOLT_SWING {
        best.min(1.0)
    } else {
        0.0
    }
}

/// One frame's outcome, for the log.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The command bytes the game wrote this frame.
    pub raw: Vec<u8>,
    /// What each said (a request, not decoded, no change, or stop).
    pub decoded: Vec<Decoded>,
    /// The bump read from the game's RAM.
    pub bump: Option<&'static Bump>,
    /// The rumble in force after the frame, 0 to 1.
    pub now: f32,
    /// The motors that makes.
    pub motors: Motors,
}

/// The per-frame state of one game's rumble.
#[derive(Clone, Debug)]
pub struct Driver {
    protocol: FfProtocol,
    /// What a jolt in the steering force counts for (`romset::Bumps`).
    jolts: Jolts,
    /// The frames since a kick after a pause, and since the last kick, for a
    /// game that repeats them along a wall.
    scrape: (u32, u32),
    /// The steering force of the last frames, signed, oldest first.
    forces: VecDeque<f32>,
    /// The event playing and the frames it has left.
    event: (f32, u32),
    /// An event was sent in the last frame.
    sent: bool,
    /// The wheel's last positions, -1 to 1, oldest first.
    wheel: VecDeque<f32>,
    /// Frames for which a jolt is still the driver's turning.
    turning: u32,
    /// The ground rumble is on, and says what UNCENTERING would.
    on_ground: bool,
    /// A held vibration's level (`FfKind::Vibrate`: the Model 3 drive
    /// boards'), until the game ends it.
    held: f32,
    /// The frames it has been held for.
    holding: u32,
    /// The board runs its shakes (`FfProtocol::gates_on`): on until the
    /// game says otherwise, so a state loaded in play still shakes.
    gate: bool,
}

impl Driver {
    pub fn new(protocol: FfProtocol) -> Driver {
        Driver {
            protocol,
            jolts: Jolts::Hit,
            scrape: (0, SCRAPE_PAUSE),
            forces: VecDeque::new(),
            event: (0.0, 0),
            sent: false,
            wheel: VecDeque::new(),
            turning: 0,
            on_ground: false,
            held: 0.0,
            holding: 0,
            gate: true,
        }
    }

    /// A bump read from the game's RAM: a pulse, unless something stronger
    /// is playing. Not a command, so a crash the game sends next is new.
    fn bump(&mut self, strength: f32) {
        let (now, left) = self.event;
        let tail = if self.has_tail(now) { TAIL_FRAMES } else { 0 };
        if left <= tail || strength >= now {
            self.event = (strength, PULSE_FRAMES);
        }
    }

    /// An event the game sent. One that is restated follows the game's
    /// level and ends with it, but is felt for `PULSE_FRAMES` at least.
    /// One sent once is not cut short by a weaker one after it (`daytona`
    /// sends a wall's `0x57` and a car's `0x53` a frame apart).
    /// `playing`: an event was sent in the frame before (not merely still
    /// felt), so this one is the same, restated.
    /// A hard one ends in a tail, which any other hit may take over.
    fn event(&mut self, strength: f32, playing: bool) {
        self.sent = true;
        let (now, left) = self.event;
        let tail = |s| if self.has_tail(s) { TAIL_FRAMES } else { 0 };
        if !self.protocol.restated() && left > tail(now) && strength < now {
            return;
        }
        let goes_on = self.protocol.restated() && playing && strength <= now;
        self.event = (strength, if goes_on { left.max(1) } else { PULSE_FRAMES + tail(strength) });
    }

    fn has_tail(&self, strength: f32) -> bool {
        !self.protocol.restated() && strength >= HARD_HIT
    }

    /// What is left of the event's level: 1, less in a hard hit's tail.
    fn fade(&self) -> f32 {
        let (strength, left) = self.event;
        match left {
            _ if !self.has_tail(strength) => 1.0,
            l if l > TAIL_FRAMES => 1.0,
            l if l > TAIL_FRAMES / 2 => 0.6,
            _ => 0.35,
        }
    }

    /// The part of its level a touch plays at: less in a long scrape.
    /// `bumped`: the frame had a bump from the game's RAM.
    fn scraping(&mut self, bumped: bool) -> f32 {
        let (since, pause) = &mut self.scrape;
        let touch = bumped || (self.protocol == FfProtocol::Indy500 && self.sent);
        *pause = if touch { 0 } else { (*pause + 1).min(SCRAPE_PAUSE) };
        *since = if *pause < SCRAPE_PAUSE { *since + 1 } else { 0 };
        if *since > SCRAPE_FRAMES && self.event.0 < HARD_HIT {
            SCRAPE_LEVEL
        } else {
            1.0
        }
    }

    /// Whether the wheel, now at `wheel`, is or was just being turned fast.
    fn turned(&mut self, wheel: f32) -> bool {
        if self.wheel.len() > TURN_FRAMES {
            self.wheel.pop_front();
        }
        self.wheel.push_back(wheel);
        self.turning = self.turning.saturating_sub(1);
        if self.wheel.iter().any(|w| (wheel - w).abs() >= TURN) {
            self.turning = TURN_MUTE + 1;
        }
        self.turning > 0
    }

    /// One game frame: the commands it wrote, the wheel it ran with (-1 to
    /// 1), and what the motors do for the next one at `gain` percent. A
    /// frame with no command leaves the force as it was. `bump`: the frame's
    /// bump (`romset::BumpReader`).
    pub fn frame(&mut self, cmds: &[u8], bump: Option<&'static Bump>, wheel: f32, gain: u8) -> Step {
        let turned = self.turned(wheel);
        let playing = std::mem::take(&mut self.sent);
        self.event.1 = self.event.1.saturating_sub(1);
        let mut force = self.forces.back().copied().unwrap_or(0.0);
        let mut decoded = Vec::with_capacity(cmds.len());
        for &c in cmds {
            let d = self.protocol.read(c);
            decoded.push(d);
            if let Some(on) = self.protocol.gates_on(c) {
                self.gate = on;
            }
            match d {
                Decoded::Is(f) => match f.kind {
                    FfKind::Force => force = f.signed(),
                    // (A shake the board would not run: ignored.)
                    FfKind::Vibrate if !self.gate => {}
                    FfKind::Vibrate => self.held = f.strength,
                    FfKind::Uncenter if self.on_ground => {}
                    FfKind::Kick | FfKind::Uncenter if f.strength > 0.0 => self.event(f.strength, playing),
                    _ => {}
                },
                // (Not decoded, or about something else: the force goes on.)
                Decoded::Unknown | Decoded::Keep => {}
                Decoded::Stop => {
                    self.held = 0.0;
                    self.event = (0.0, 0);
                }
            }
        }
        if let Some(b) = bump {
            self.bump(b.strength);
        }
        if self.forces.len() > JOLT_FRAMES {
            self.forces.pop_front();
        }
        self.forces.push_back(force);
        let j = jolt(&self.forces);
        if j > 0.0 {
            // Counted once: the next one starts from here.
            self.forces.clear();
            self.forces.push_back(force);
            let counts = match self.jolts {
                Jolts::Hit => !turned,
                Jolts::Grade => !turned && self.event.1 > 0,
                Jolts::Silent => false,
            };
            if counts && (self.event.1 == 0 || j >= self.event.0) {
                self.event = (j, PULSE_FRAMES);
            }
        }
        let level = self.scraping(bump.is_some());
        let now = if self.event.1 > 0 { self.event.0 } else { 0.0 };
        // A held vibration is played as it is, less in a long scrape (the
        // racers'; a fish's pull goes on); an event as it is felt.
        self.holding = if self.held > 0.0 { self.holding + 1 } else { 0 };
        let long = self.holding > SCRAPE_FRAMES && matches!(self.protocol, FfProtocol::Nibble { .. });
        let m = (felt(now) * self.fade() * level).max(self.held * if long { SCRAPE_LEVEL } else { 1.0 });
        Step { raw: cmds.to_vec(), decoded, bump, now: now.max(self.held), motors: motors(m, gain) }
    }

    /// Paused, left or quitting: everything stops and nothing is held.
    pub fn pause(&mut self) -> Motors {
        self.forces.clear();
        self.wheel.clear();
        self.turning = 0;
        self.scrape = (0, SCRAPE_PAUSE);
        self.event = (0.0, 0);
        self.held = 0.0;
        Motors::OFF
    }
}

/// The force feedback effects the logs and reports name, by their bits
/// (linux/input-event-codes.h). Rumble is the one the player uses.
#[cfg(any(target_os = "linux", test))]
const FF_LISTED: [(u32, &str); 4] = [(0x50, "rumble"), (0x51, "periodic"), (0x52, "constant"), (0x60, "gain")];

/// Which of [`FF_LISTED`] a device has, from its `capabilities/ff` in sysfs:
/// the kernel's bit set as hex words of `word_bits` bits, the highest first,
/// leading zero words left out. `None` if it cannot be read as that.
#[cfg(any(target_os = "linux", test))]
fn ff_listed(caps: &str, word_bits: u32) -> Option<String> {
    let words: Vec<u64> =
        caps.split_whitespace().rev().map(|w| u64::from_str_radix(w, 16).ok()).collect::<Option<_>>()?;
    if words.is_empty() {
        return None;
    }
    let has = |bit: u32| words.get((bit / word_bits) as usize).is_some_and(|w| w >> (bit % word_bits) & 1 == 1);
    let names: Vec<&str> = FF_LISTED.iter().filter(|(bit, _)| has(*bit)).map(|(_, n)| *n).collect();
    Some(if names.is_empty() { "no rumble, periodic, constant or gain".into() } else { names.join(", ") })
}

/// What a pad lists, for a log line or a report: `; Linux lists ...`. Empty
/// on other systems. Read from sysfs, so the device itself is not opened.
pub fn listed_note(pad: &gilrs::Gamepad) -> String {
    #[cfg(target_os = "linux")]
    {
        use gilrs::LinuxGamepadExt;
        let caps = pad.devpath().file_name().and_then(|event| {
            let dir = std::path::Path::new("/sys/class/input").join(event);
            std::fs::read_to_string(dir.join("device/capabilities/ff")).ok()
        });
        let list = caps.and_then(|c| ff_listed(&c, usize::BITS));
        format!("; Linux lists {}", list.as_deref().unwrap_or("unknown force feedback effects"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pad;
        String::new()
    }
}

/// The gilrs side: two infinite rumble effects (strong and weak motor) on
/// one pad, played from the start, whose gain is the magnitude. Changing a
/// gain is one message to gilrs' effect thread; nothing is rebuilt.
pub struct Output {
    pub pad: GamepadId,
    strong: Effect,
    weak: Effect,
    last: Motors,
}

impl Output {
    /// Rumble on `pad`; an error text if it has no force feedback or the
    /// effects could not be made.
    pub fn new(gilrs: &mut Gilrs, pad: GamepadId) -> Result<Output, String> {
        let p = gilrs.connected_gamepad(pad).ok_or("the controller is not connected")?;
        if !p.is_ff_supported() {
            return Err("the controller has no force feedback".into());
        }
        let mut make = |kind| {
            EffectBuilder::new()
                .add_effect(BaseEffect { kind, ..Default::default() })
                .gamepads(&[pad])
                .repeat(Repeat::Infinitely)
                .gain(0.0)
                .finish(gilrs)
                .map_err(|e| e.to_string())
        };
        let strong = make(BaseEffectType::Strong { magnitude: u16::MAX })?;
        let weak = make(BaseEffectType::Weak { magnitude: u16::MAX })?;
        strong.play().map_err(|e| e.to_string())?;
        weak.play().map_err(|e| e.to_string())?;
        Ok(Output { pad, strong, weak, last: Motors::OFF })
    }

    /// Set the motors; nothing is sent when they are as they were.
    pub fn set(&mut self, m: Motors) {
        if m == self.last {
            return;
        }
        self.last = m;
        let _ = self.strong.set_gain(m.strong as f32 / u16::MAX as f32);
        let _ = self.weak.set_gain(m.weak as f32 / u16::MAX as f32);
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        let _ = self.strong.set_gain(0.0);
        let _ = self.weak.set_gain(0.0);
        let _ = self.strong.stop();
        let _ = self.weak.stop();
    }
}

/// One game's rumble: the decoder state, the pad it plays on and the gain.
pub struct Run {
    driver: Driver,
    bumps: BumpReader,
    ground: GroundRumble,
    mode: Mode,
    /// The `ff_gain` setting (`None`: by the pad's family).
    gain_setting: Option<u8>,
    /// The gain in use, percent.
    gain: u8,
    output: Option<Output>,
    /// The pad an output was last tried for (so a pad without force
    /// feedback is reported once, not each frame).
    tried: Option<GamepadId>,
    /// While the motors run: when to stop them if no game frame comes.
    until: Option<Instant>,
}

impl Run {
    pub fn new(protocol: FfProtocol, bumps: Bumps, mode: Mode, gain: Option<u8>) -> Run {
        Run {
            driver: Driver { jolts: bumps.jolts, ..Driver::new(protocol) },
            bumps: BumpReader::new(bumps),
            ground: GroundRumble::default(),
            mode,
            gain_setting: gain,
            gain: gain.unwrap_or(GAIN_DEFAULT),
            output: None,
            tried: None,
            until: None,
        }
    }

    /// The `ff` startup line.
    pub fn describe(&self, game: &str) -> String {
        format!(
            "{game}: force_feedback = {}, ff_gain = {}, protocol {}",
            self.mode.name(),
            self.gain_setting
                .map_or(format!("auto ({GAIN_DEFAULT} x the controller family's multiplier)"), |n| n.to_string()),
            self.driver.protocol.name()
        )
    }

    pub fn protocol(&self) -> FfProtocol {
        self.driver.protocol
    }

    /// The event loop's turn: with the motors on and no game frame since
    /// `SILENCE`, they stop. When to ask again, if they still run.
    pub fn watch(&mut self, now: Instant) -> Option<Instant> {
        if self.until? <= now {
            self.stop();
        }
        self.until
    }

    /// The bump of the game frame that ended, for [`Run::frame`]; `peek`
    /// reads the game's RAM.
    pub fn bump(&mut self, peek: impl Fn(u32, usize) -> Option<u32>) -> Option<&'static Bump> {
        self.bumps.frame(peek)
    }

    /// The game's ground table, if it has one.
    pub fn set_ground(&mut self, table: Option<&'static Ground>) {
        self.ground.table = table;
    }

    /// Read what the wheels are on in the game frame that ended, before
    /// [`Run::frame`]; `peek` reads the game's RAM.
    pub fn read_ground(&mut self, peek: impl Fn(u32, usize) -> Option<u32>) {
        let under = self.ground.table.and_then(|t| t.under(peek));
        self.ground.frame(under);
        self.driver.on_ground = self.ground.level > 0.0 && self.ground.table.is_some_and(|t| t.covers_uncenter);
    }

    /// The ground part of a `--ff-log` line, empty on the road.
    pub fn ground_note(&self) -> String {
        if self.ground.level == 0.0 {
            return String::new();
        }
        let name = |s: Option<&romset::Surface>| s.map_or("-", |s| s.name);
        let u = self.ground.under.unwrap_or_default();
        format!(" ground={}/{} level={:.2}", name(u.left), name(u.right), self.ground.level)
    }

    /// One game frame with the commands the game wrote in it and the wheel
    /// it ran with (-1 to 1); `pad` is the pad that drives the cabinet. Returns the step and where the
    /// motors went (`off`: the setting is off, `none`: no usable pad,
    /// `pad`).
    pub fn frame(
        &mut self,
        gilrs: Option<&mut Gilrs>,
        pad: Option<GamepadId>,
        cmds: &[u8],
        bump: Option<&'static Bump>,
        wheel: f32,
    ) -> (Step, &'static str) {
        let want = if self.mode == Mode::Rumble { pad } else { None };
        if want != self.tried {
            self.output = None;
            self.tried = want;
            if let (Some(g), Some(id)) = (gilrs, want) {
                self.bind(g, id);
            }
        } else if let (Some(g), Some(o)) = (gilrs, &self.output) {
            if g.connected_gamepad(o.pad).is_none() {
                println!("ff            the controller went away: rumble stopped");
                self.output = None;
            }
        }
        let mut step = self.driver.frame(cmds, bump, wheel, self.gain);
        step.motors = self.ground.under_event(step.motors, self.gain);
        self.until = (step.motors != Motors::OFF).then(|| Instant::now() + SILENCE);
        if let Some(o) = &mut self.output {
            o.set(step.motors);
        }
        let sink = match (self.mode, self.output.is_some()) {
            (Mode::Off, _) => "off",
            (_, true) => "pad",
            _ => "none",
        };
        (step, sink)
    }

    fn bind(&mut self, g: &mut Gilrs, id: GamepadId) {
        let (name, vendor, product, ff, listed) = {
            let p = g.gamepad(id);
            (p.name().to_string(), p.vendor_id(), p.product_id(), p.is_ff_supported(), listed_note(&p))
        };
        let (mult, family) = family_mult(&name, vendor, product);
        self.gain = gain_for(self.gain_setting, &name, vendor, product);
        let ids = format!("{:04x}:{:04x}", vendor.unwrap_or(0), product.unwrap_or(0));
        match Output::new(g, id) {
            Ok(o) => {
                let src = self.gain_setting.map_or("auto".to_string(), |n| format!("setting {n}"));
                println!(
                    "ff            rumble on {name} ({ids}, force feedback supported{listed}), gain {}% ({src} x family {family} {mult})",
                    self.gain
                );
                self.output = Some(o);
            }
            Err(e) => println!("ff            {name} ({ids}, force feedback {ff}{listed}): {e}; no rumble"),
        }
    }

    /// Whether the motors are on.
    pub fn is_on(&self) -> bool {
        self.until.is_some()
    }

    /// Stop the motors and forget what the game asked (paused, left,
    /// quitting).
    pub fn stop(&mut self) {
        let m = self.driver.pause();
        self.bumps.forget();
        self.ground.forget();
        self.driver.on_ground = false;
        self.until = None;
        if let Some(o) = &mut self.output {
            o.set(m);
        }
    }

    /// Stop and let go of the pad (the game ended).
    pub fn release(&mut self) {
        self.stop();
        self.output = None;
        self.tried = None;
    }
}

/// One `--ff-log` line.
pub fn log_line(frame: u64, step: &Step, sink: &str) -> String {
    let raw = step.raw.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(",");
    let dec = step
        .decoded
        .iter()
        .map(|d| match d {
            Decoded::Unknown => "-".to_string(),
            Decoded::Keep => "=".to_string(),
            Decoded::Stop => "x".to_string(),
            Decoded::Is(f) => feedback_text(f),
        })
        .collect::<Vec<_>>()
        .join(" ");
    let bump = step.bump.map_or(String::new(), |b| format!(" bump={}", b.name));
    format!(
        "{frame} raw={raw} decoded=[{dec}]{bump} now={:.2} motors={}/{} sink={sink}",
        step.now, step.motors.strong, step.motors.weak
    )
}

/// One `--ff-log` line for a game whose commands are not decoded: the
/// frame and its bytes as they are.
pub fn raw_line(frame: u64, raw: &[u8]) -> String {
    let raw = raw.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(",");
    format!("{frame} raw={raw} not decoded")
}

fn feedback_text(f: &Feedback) -> String {
    let kind = format!("{:?}", f.kind).to_lowercase();
    format!("{kind}:{:.2}", if f.push.is_some() { f.signed() } else { f.strength })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAMP: FfProtocol = FfProtocol::LampByte { kind_at: 0, kinds: 1 };

    /// The strength after each frame of one command byte (`None`: none),
    /// the wheel held still.
    fn play(d: &mut Driver, cmds: &[Option<u8>]) -> Vec<f32> {
        cmds.iter().map(|c| d.frame(c.as_ref().map_or(&[][..], std::slice::from_ref), None, 0.0, 100).now).collect()
    }

    #[test]
    fn motors_follow_strength_and_gain() {
        assert_eq!(motors(1.0, 100), Motors { strong: 65535, weak: 65535 });
        assert_eq!(motors(0.0, 100), Motors::OFF);
        assert_eq!(motors(1.0, 0), Motors::OFF);
        assert_eq!(motors(1.0, 50), Motors { strong: 32768, weak: 32768 });
        assert_eq!(motors(0.5, 50).strong, 16384);
    }

    #[test]
    fn the_lever_shakes_only_with_its_servo_on() {
        let mut d = Driver::new(FfProtocol::Lever);
        // As `swtrilgy` sends them: idle, the attract mode's 0x61 0x71
        // (which the board never runs), the servo on, a hit and its stop.
        let got = play(
            &mut d,
            &[
                Some(0xc0),
                Some(0x61),
                Some(0x71),
                Some(0x13),
                Some(0xc8),
                Some(0x75),
                Some(0x03),
                Some(0x70),
                Some(0x60),
            ],
        );
        assert_eq!(got, [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn motors_clamp() {
        assert_eq!(motors(3.0, 250), Motors { strong: 65535, weak: 65535 });
        assert_eq!(motors(-1.0, 100), Motors::OFF);
        assert_eq!(motors(f32::NAN, 100).strong, 0);
    }

    #[test]
    fn a_steady_or_steered_force_is_silent() {
        let mut d = Driver::new(FfProtocol::Stcc);
        // Full force held, then steered over to the other side and back
        // with some frames held between.
        let mut cmds = vec![Some(0x57); 60];
        cmds.extend([0x55, 0x53, 0x51, 0x38, 0x62, 0x64, 0x67].map(Some));
        cmds.extend([Some(0x67); 20]);
        cmds.extend([0x64, 0x61, 0x52, 0x57].map(Some));
        assert!(play(&mut d, &cmds).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn a_jolt_in_the_force_is_felt_once() {
        for (p, rest, hit) in [(FfProtocol::Stcc, 0x51, 0x57), (LAMP, 0x20, 0xc0)] {
            let mut d = Driver::new(p);
            assert!(play(&mut d, &[Some(rest); 20]).iter().all(|&s| s == 0.0));
            assert_eq!(play(&mut d, &[Some(hit); 2]), [0.0, 0.0]);
            let s = play(&mut d, &[Some(rest); 20]);
            assert!(s[0] >= JOLT_SWING);
            assert_eq!(s.iter().filter(|&&x| x > 0.0).count(), PULSE_FRAMES as usize);
        }
    }

    #[test]
    fn small_wobbles_and_lamps_are_silent() {
        let mut d = Driver::new(LAMP);
        let cmds: Vec<_> = (0..60).map(|i| Some(if i % 2 == 0 { 0x80 } else { 0xac })).collect();
        assert!(play(&mut d, &cmds).iter().all(|&s| s == 0.0));
        let lamps: Vec<_> = (0..60).map(|i| Some((i % 4) << 2)).collect();
        assert!(play(&mut d, &lamps).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn rally_crashes_last_as_long_as_they_are_sent() {
        let mut d = Driver::new(FfProtocol::Rally);
        assert!(play(&mut d, &[Some(0x9e); 20]).iter().all(|&s| s == 0.0));
        let s = play(&mut d, &[Some(0x9f); 32]);
        assert!(s.iter().all(|&x| x == 1.0));
        assert!(play(&mut d, &[Some(0x9e); 20]).iter().all(|&s| s == 0.0));
        // A short one is still felt.
        play(&mut d, &[Some(0xdf)]);
        let s = play(&mut d, &[Some(0xde); 20]);
        assert_eq!(s.iter().filter(|&&x| x > 0.0).count(), PULSE_FRAMES as usize - 1);
    }

    /// A bump from the game's RAM plays as a car's in `daytona` does, does
    /// not weaken a crash, and steering is silent beside it.
    #[test]
    fn rally_bumps_are_felt_and_its_steering_is_not() {
        let bumps = romset::games::bumps::bumps("srallyc");
        let mut r = Run::new(FfProtocol::Rally, bumps, Mode::Rumble, None);
        let (speed, wall, car) = (0x20_b0b4, 0x21_42c8, 0x20_afa4);
        let mut go = |cmd: u8, ram: &[(u32, u32)]| {
            let bump = r.bump(|at, _| Some(ram.iter().find(|x| x.0 == at).map_or(0, |x| x.1)));
            r.frame(None, None, &[cmd], bump, 0.0).0
        };
        for cmd in [0xc0, 0x98, 0xd8, 0x98, 0xc0] {
            assert_eq!(go(cmd, &[(speed, 9), (car, 80)]).now, 0.0, "the force thrown about");
        }
        let hit = go(0x85, &[(speed, 9), (car, 0)]);
        assert_eq!(hit.bump.map(|b| b.name), Some("car"));
        assert_eq!(hit.motors, Driver::new(FfProtocol::Daytona).frame(&[0x53], None, 0.0, 100).motors);
        let felt = (0..20).filter(|_| go(0x85, &[(speed, 9), (car, 1)]).now > 0.0).count();
        assert_eq!(felt, PULSE_FRAMES as usize - 1);
        // A hard one: the touch, then the game's crash command.
        assert!(go(0xc0, &[(speed, 9), (wall, 1)]).now < 0.5);
        assert_eq!(go(0x9f, &[(speed, 9), (wall, 1)]).now, 1.0);
        go(0x9f, &[(speed, 9), (wall, 0), (car, 40)]);
        assert_eq!(go(0x9f, &[(speed, 9), (car, 0)]).now, 1.0, "a car hit in it does not weaken it");
        // A stage being set up.
        assert_eq!(go(0xc0, &[(car, 99)]).bump, None);
        assert_eq!(go(0xc0, &[(car, 0)]).bump, None);
    }

    /// In `stcc` a jolt says how hard the wall just hit was; one from
    /// steering or a kerb is silent.
    #[test]
    fn a_jolt_grades_a_bump_in_stcc() {
        let mut r = Run::new(FfProtocol::Stcc, romset::games::bumps::bumps("stcc"), Mode::Rumble, None);
        let mut go = |cmd: u8, wall: u32| {
            let bump = r.bump(|at, _| Some(if at == 0x20_acc8 { wall } else { 0 }));
            r.frame(None, None, &[cmd], bump, 0.0).0.now
        };
        for cmd in [0x38, 0x38, 0x66, 0x66, 0x38, 0x38] {
            assert_eq!(go(cmd, 0), 0.0, "no bump");
        }
        (0..12).for_each(|_| {
            go(0x38, 0);
        });
        assert_eq!(go(0x38, 10), romset::bumps::LIGHT);
        let hardest = [0x66, 0x66, 0x38, 0x38].map(|c| go(c, 9)).into_iter().fold(0.0, f32::max);
        assert!(hardest > 0.8, "{hardest}");
    }

    #[test]
    fn a_second_kick_soon_after_the_first_pulses_again() {
        let mut d = Driver::new(FfProtocol::Rally);
        play(&mut d, &[Some(0x9e); 20]);
        play(&mut d, &[Some(0x9f)]);
        play(&mut d, &[Some(0x9e); 5]);
        play(&mut d, &[Some(0x9f)]);
        let s = play(&mut d, &[Some(0x9e); 20]);
        assert_eq!(s.iter().filter(|&&x| x > 0.0).count(), PULSE_FRAMES as usize - 1);
    }

    #[test]
    fn indy500_kicks_fade_with_the_game() {
        let mut d = Driver::new(FfProtocol::Indy500);
        let s = play(&mut d, &[0x54, 0x53, 0x53, 0x52, 0x52, 0x51, 0x51, 0x50, 0xb0, 0xa0, 0x35].map(Some));
        assert!(s[0] > s[1] && s[1] > s[3] && s[3] > s[5] && s[6] > 0.0);
        // The game's fade ends before the shortest pulse does.
        assert!(s[7..].iter().all(|&x| x == s[6]));
        assert!(play(&mut d, &[Some(0x35); 4])[1..].iter().all(|&x| x == 0.0));
        // Its layers alone, grass or road, play nothing.
        let s = play(&mut d, &[0xb7, 0xa3, 0x40, 0x40, 0xb0, 0xa0, 0x35, 0x35].map(Some));
        assert!(s.iter().all(|&x| x == 0.0));
    }

    /// Along a wall the kicks go on; the rumble goes down after a second and
    /// is whole again for the next wall.
    #[test]
    fn a_long_scrape_in_indy500_goes_down() {
        let mut d = Driver::new(FfProtocol::Indy500);
        let mut go = |c: u8| d.frame(&[c], None, 0.0, 100).motors.strong;
        let mut frame = |i: u32| go(if i % 28 < 24 { 0x54 } else { 0x35 });
        let first = frame(0);
        // (Silent in the four frames without a kick.)
        assert!((1..SCRAPE_FRAMES).all(|i| [0, first].contains(&frame(i))));
        let later: Vec<u16> = (SCRAPE_FRAMES..300).map(&mut frame).collect();
        assert!(later[1..].iter().all(|&m| m < first / 3 * 2) && later.iter().any(|&m| m > 0), "{later:?}");
        (0..40).for_each(|_| {
            go(0x35);
        });
        assert_eq!(go(0x54), first);
    }

    /// The same where the touches are read from RAM; a hard hit in it plays
    /// whole, and touches half a second apart (a car leant on) stay as they are.
    #[test]
    fn a_long_scrape_of_bumps_goes_down_but_a_crash_does_not() {
        let list = romset::games::bumps::bumps("sgt24h").list;
        let named = |n| list.iter().find(|b| b.name == n).unwrap();
        let (light, crash) = (named("wall"), named("crash"));
        let mut d = Driver { jolts: Jolts::Silent, ..Driver::new(FfProtocol::Rally) };
        let mut go = |b: Option<&'static Bump>| d.frame(&[], b, 0.0, 100).motors.strong;
        let first = go(Some(light));
        let mut along = |frames: u32| (0..frames).map(|i| go((i % 3 == 2).then_some(light))).collect::<Vec<_>>();
        assert!(along(SCRAPE_FRAMES - 1).iter().all(|&m| m == first));
        assert!(along(200)[3..].iter().all(|&m| m > 0 && m < first / 3 * 2));
        assert_eq!(go(Some(crash)), 65535);
        (0..40).for_each(|_| {
            go(None);
        });
        assert!((0..300).all(|i| [0, first].contains(&go((i % 31 == 0).then_some(light)))));
    }

    #[test]
    fn daytona_plays_hits_and_not_the_speed() {
        let mut d = Driver::new(FfProtocol::Daytona);
        let s = play(&mut d, &[0x27, 0x24, 0x20, 0x38, 0x3c, 0x10, 0x32].map(Some));
        assert!(s.iter().all(|&x| x == 0.0));
        const LONG: usize = (PULSE_FRAMES + TAIL_FRAMES) as usize;
        let mut hit = vec![Some(0x57), Some(0x38)];
        hit.extend([None; LONG]);
        let s = play(&mut d, &hit);
        assert_eq!(s[..LONG], [1.0; LONG]);
        assert_eq!(s[LONG..], [0.0; 2]);
        // A car: both of its commands.
        assert!(play(&mut d, &[Some(0x52), Some(0x42)]).iter().all(|&x| x > 0.0));
        // The ground command with level 0 is nothing.
        assert_eq!(play(&mut Driver::new(FfProtocol::Daytona), &[Some(0x60)]), [0.0]);
    }

    #[test]
    fn a_light_hit_turns_the_motors_and_a_hard_one_fades() {
        let level = |cmd: u8| {
            let mut d = Driver::new(FfProtocol::Daytona);
            let mut out = vec![d.frame(&[cmd], None, 0.0, 100).motors.strong as f32 / 65535.0];
            out.extend((0..30).map(|_| d.frame(&[], None, 0.0, 100).motors.strong as f32 / 65535.0));
            out.into_iter().take_while(|&m| m > 0.0).collect::<Vec<_>>()
        };
        let car = level(0x53);
        assert_eq!(car.len(), PULSE_FRAMES as usize);
        assert!(car.iter().all(|m| (m - 0.8).abs() < 0.01), "{car:?}");
        let wall = level(0x57);
        assert_eq!(wall.len(), (PULSE_FRAMES + TAIL_FRAMES) as usize);
        assert!(wall[0] == 1.0 && wall[PULSE_FRAMES as usize] < 0.61 && *wall.last().unwrap() < 0.36, "{wall:?}");
    }

    const SURFACE: romset::Surface = romset::Surface { name: "rough", bits: 4, level: 1.0 };

    fn on(left: bool, right: bool, speed: f32) -> Option<Under> {
        let s = |on: bool| on.then_some(&SURFACE);
        Some(Under { left: s(left), right: s(right), speed })
    }

    #[test]
    fn ground_grows_with_speed_and_one_side_is_lighter() {
        let level = |u: Option<Under>| ground_level(&u.unwrap());
        assert_eq!(level(on(true, true, 0.0)), GROUND_SLOW);
        assert_eq!(level(on(true, true, 1.0)), GROUND_FAST);
        assert!(level(on(true, false, 1.0)) < GROUND_FAST);
        assert_eq!(level(on(true, false, 1.0)), level(on(false, true, 1.0)));
    }

    #[test]
    fn ground_drives_the_small_motor_and_stops_on_the_road() {
        let mut g = GroundRumble::default();
        for _ in 0..30 {
            g.frame(on(true, true, 1.0));
        }
        let m = g.under_event(Motors::OFF, 100);
        assert_eq!((m.strong, m.weak), (0, motors(GROUND_FAST, 100).weak));
        // A hit over it is as it was without it.
        let hit = motors(1.0, 100);
        assert_eq!(g.under_event(hit, 100), hit);
        g.frame(None);
        assert_eq!(g.under_event(Motors::OFF, 100), Motors::OFF);
    }

    #[test]
    fn a_short_touch_of_ground_is_held_to_be_felt() {
        let mut g = GroundRumble::default();
        g.frame(on(true, false, 1.0));
        let felt = (0..20).filter(|_| {
            g.frame(None);
            g.level > 0.0
        });
        assert_eq!(felt.count() as u32, GROUND_LEAST_FRAMES - 1);
    }

    #[test]
    fn the_games_ground_taps_are_not_played_over_the_ground() {
        static TABLE: Ground = Ground {
            kinds: romset::Kinds::Bits,
            left: &[(0, 4)],
            right: &[(4, 4)],
            surfaces: &[SURFACE],
            speed: romset::Speed::Kmh((8, 4)),
            moving: 1,
            fast: 100,
            only_while: ((12, 4), 1, 1),
            covers_uncenter: true,
        };
        let mut r = Run::new(FfProtocol::Daytona, Bumps::NONE, Mode::Rumble, None);
        r.set_ground(Some(&TABLE));
        let mut go = |ground: u32, cmds: &[u8]| {
            r.read_ground(|at, _| Some([ground, 0, 100, 1][at as usize / 4]));
            r.frame(None, None, cmds, None, 0.0).0
        };
        let s = go(4, &[0x42]);
        assert_eq!((s.now, s.motors.strong), (0.0, 0));
        assert!(s.motors.weak > 0);
        // A wall is played over it.
        assert_eq!(go(4, &[0x57]).motors, motors(1.0, 100));
        // On the road the command plays as before (a car contact's).
        r.stop();
        assert_eq!(r.frame(None, None, &[], None, 0.0).0.motors, Motors::OFF);
        r.read_ground(|_, _| Some(0));
        assert!(r.frame(None, None, &[0x42], None, 0.0).0.now > 0.0);
    }

    /// `Rally2`'s games send their force on every frame of a race, `srally2`
    /// with a random shake of the road in it: none of it is a pad's.
    #[test]
    fn rally2_s_force_is_no_rumble() {
        for id in ["srally2", "eca", "ecau", "ecaj", "ecap"] {
            let p = romset::games::m3_force_feedback(id).unwrap();
            let mut r = Run::new(p, romset::games::bumps::bumps(id), Mode::Rumble, Some(100));
            for c in [0x48, 0x00, 0x08, 0x00, 0x7f, 0x3f, 0x7f, 0x3f, 0xc1, 0x54, 0xd1].repeat(20) {
                assert_eq!(r.frame(None, None, &[c], None, 0.0).0.motors, Motors::OFF, "{id} {c:#x}");
            }
        }
    }

    /// A racer's vibration along a wall, or on the grass, settles after a
    /// second as a Model 2 game's scrape does; a fish's pull does not.
    #[test]
    fn a_long_vibration_settles() {
        for (p, settles) in
            [(FfProtocol::Nibble { side_full: 14, sided: true, from: 1 }, true), (FfProtocol::RodBoard, false)]
        {
            let on = if settles { 0x3c } else { 0x5c };
            let mut d = Driver::new(p);
            let first = d.frame(&[on], None, 0.0, 100).motors;
            let mut last = first;
            for _ in 0..SCRAPE_FRAMES + 5 {
                last = d.frame(&[], None, 0.0, 100).motors;
            }
            assert_eq!(last, if settles { motors(0.8 * SCRAPE_LEVEL, 100) } else { first });
            d.frame(&[if settles { 0x30 } else { 0x50 }], None, 0.0, 100);
            assert_eq!(d.frame(&[on], None, 0.0, 100).motors, first, "a new one is whole");
        }
    }

    /// The Model 3 nibble protocol: the vibration held through the other
    /// classes, kicks as events that end on their own, and a new game state
    /// stopping everything.
    #[test]
    fn nibble_keeps_levels_and_ends_pulses() {
        let mut d = Driver::new(FfProtocol::Nibble { side_full: 7, sided: false, from: 1 });
        let held = d.frame(&[0x3f], None, 0.0, 100).motors;
        assert_eq!(held, Motors { strong: 65535, weak: 65535 });
        // Other classes, and frames with nothing: no change.
        for b in [&[0x10][..], &[], &[0x2b, 0x05], &[0x90], &[0x50]] {
            let s = d.frame(b, None, 0.0, 100);
            assert_eq!(s.motors, held, "{b:x?}");
        }
        assert!(log_line(1, &d.frame(&[0x12], None, 0.0, 100), "none").contains("decoded=[=]"));
        // `0x30` ends the vibration.
        assert_eq!(d.frame(&[0x30], None, 0.0, 100).motors, Motors::OFF);
        // A kick: a pulse that ends by itself after PULSE_FRAMES, whatever
        // the game sends (or does not) in between.
        let s = d.frame(&[0x63], None, 0.0, 100);
        assert!(s.now > 0.0 && s.motors.strong > 0);
        for k in 1..PULSE_FRAMES {
            assert!(d.frame(if k == 2 { &[0x30, 0x12] } else { &[] }, None, 0.0, 100).motors.strong > 0, "{k}");
        }
        assert_eq!(d.frame(&[], None, 0.0, 100).motors, Motors::OFF);
        // A kick over a weaker vibration, then the vibration again.
        d.frame(&[0x33], None, 0.0, 100);
        assert_eq!(d.frame(&[0x4f], None, 0.0, 100).now, 1.0);
        // (A hard one fades out over its tail.)
        for _ in 1..PULSE_FRAMES + TAIL_FRAMES {
            d.frame(&[], None, 0.0, 100);
        }
        assert!((d.frame(&[], None, 0.0, 100).now - 3.0 / 15.0).abs() < 1e-6);
        // A new game state stops the vibration and a kick at once.
        d.frame(&[0x67], None, 0.0, 100);
        let s = d.frame(&[0xc9], None, 0.0, 100);
        assert_eq!((s.motors, s.decoded[0]), (Motors::OFF, Decoded::Stop));
        assert!(log_line(1, &s, "none").contains("decoded=[x]"));
        assert_eq!(d.frame(&[], None, 0.0, 100).motors, Motors::OFF);
    }

    /// A kick plays on both motors alike, whichever side it pushes
    /// (`motors`: a pad's motors differ in feel, not in side).
    #[test]
    fn nibble_kicks_play_both_motors() {
        let mut d = Driver::new(FfProtocol::Nibble { side_full: 7, sided: true, from: 1 });
        for c in [0x57, 0x67, 0x47] {
            let m = d.frame(&[c], None, 0.0, 100).motors;
            assert!(m.strong > 0 && m.strong == m.weak, "{c:#x}: {m:?}");
        }
    }

    #[test]
    fn pause_stops_everything() {
        let mut d = Driver::new(FfProtocol::Rally);
        d.frame(&[0x9f], None, 0.0, 100);
        assert_eq!(d.pause(), Motors::OFF);
        assert_eq!(d.frame(&[], None, 0.0, 100).motors, Motors::OFF);
    }

    #[test]
    fn a_weaker_hit_does_not_cut_a_stronger_one_short() {
        for weak in [0x53, 0x42] {
            let mut d = Driver::new(FfProtocol::Daytona);
            let mut cmds = vec![Some(0x57), Some(weak)];
            cmds.extend([None; PULSE_FRAMES as usize - 2]);
            let s = play(&mut d, &cmds);
            assert_eq!(s, [1.0; PULSE_FRAMES as usize], "{weak:#x}");
            // In its tail the weak one plays, and a stronger one takes over at once.
            let s = play(&mut d, &[Some(weak), Some(0x57)]);
            assert!(s[0] > 0.0 && s[0] < 0.5 && s[1] == 1.0);
        }
    }

    #[test]
    fn a_jolt_from_a_tap_of_the_wheel_is_silent() {
        // The force follows the wheel there and back, then swings on.
        let force = [0x20, 0x20, 0xc0, 0xc0, 0x20, 0xc0, 0x20, 0x20];
        let run = |wheel: [f32; 8]| {
            let mut d = Driver::new(LAMP);
            force.iter().zip(wheel).any(|(&f, w)| d.frame(&[f], None, w, 100).now > 0.0)
        };
        assert!(!run([0.0, 0.3, 0.3, 0.3, 0.0, 0.0, 0.0, 0.0]));
        // The same force with the wheel still, held to a side or turned slowly is a bump.
        assert!(run([0.0; 8]));
        assert!(run([0.6; 8]));
        assert!(run([0.0, 0.01, 0.02, 0.03, 0.04, 0.05, 0.06, 0.07]));
        // A hit the game names is felt whatever the wheel does.
        let mut d = Driver::new(FfProtocol::Rally);
        d.frame(&[0x80], None, 0.0, 100);
        assert_eq!(d.frame(&[0x9f], None, 1.0, 100).now, 1.0);
    }

    #[test]
    fn motors_stop_when_no_game_frame_comes() {
        let mut r = Run::new(FfProtocol::Daytona, Bumps::NONE, Mode::Rumble, None);
        let t0 = Instant::now();
        assert_eq!(r.watch(t0), None);
        r.frame(None, None, &[0x57], None, 0.0);
        let at = r.watch(t0).expect("the motors run");
        assert!(at >= t0 + SILENCE);
        assert_eq!(r.watch(at), None);
        // Stopped, not held back: the next frame has none of the hit left.
        assert_eq!(r.frame(None, None, &[], None, 0.0).0.motors, Motors::OFF);
        // Frames that keep coming put it off; the hit's end needs no watch.
        for _ in 0..PULSE_FRAMES {
            r.frame(None, None, &[0x57], None, 0.0);
        }
        assert!(r.watch(Instant::now()).is_some());
        for _ in 0..PULSE_FRAMES + TAIL_FRAMES {
            r.frame(None, None, &[], None, 0.0);
        }
        assert_eq!(r.watch(Instant::now()), None);
    }

    #[test]
    fn a_state_loaded_in_mid_kick_starts_silent() {
        let mut r = Run::new(FfProtocol::Daytona, Bumps::NONE, Mode::Rumble, None);
        assert_ne!(r.frame(None, None, &[0x57], None, 0.0).0.motors, Motors::OFF);
        // (`App::load_file`.)
        r.stop();
        assert_eq!(r.frame(None, None, &[], None, 0.0).0.motors, Motors::OFF);
    }

    #[test]
    fn unknown_commands_make_no_rumble() {
        let mut d = Driver::new(FfProtocol::Rally);
        assert_eq!(d.frame(&[0x42], None, 0.0, 100).motors, Motors::OFF);
    }

    #[test]
    fn family_table_falls_back() {
        assert_eq!(family_mult("Mystery Pad", Some(0x1234), None), (1.0, "default"));
        assert_eq!(family_mult("Xbox Wireless", Some(0x045e), Some(0x0b12)).1, "Xbox");
        assert_eq!(family_mult("Some Xbox clone", None, None).1, "by name: xbox");
    }

    #[test]
    fn small_requests_are_raised_to_the_minimum_level() {
        let m = motors(0.1, 100);
        assert_eq!(m.strong, (MIN_LEVEL * 65535.0).round() as u16);
        assert_eq!(motors(0.1, 0), Motors::OFF);
    }

    #[test]
    fn the_force_feedback_thread_starts_only_when_needed() {
        // Built with it at start-up (a setting asked): used as it is.
        assert_eq!(host(true, false), Host::Main);
        assert_eq!(host(true, true), Host::Main);
        // Not: the first need builds the second gilrs, once.
        assert_eq!(host(false, false), Host::Build);
        assert_eq!(host(false, true), Host::Own);
        // Once built it is kept for the life of the process: gilrs 0.11 has
        // no way to stop its force feedback thread, so dropping the instance
        // would leak the thread, and each rebuild another.
    }

    #[test]
    fn pads_are_found_again_in_another_gilrs() {
        let k = |n: &str| (n.to_string(), "u".to_string());
        let from = [(10, k("A")), (11, k("B")), (12, k("A"))];
        let to = [(0usize, k("B")), (1, k("A")), (2, k("A"))];
        assert_eq!(translate(&from, 11, &to), Some(0));
        // Identical pads: the first is the first, the second the second.
        assert_eq!(translate(&from, 10, &to), Some(1));
        assert_eq!(translate(&from, 12, &to), Some(2));
        // One the other does not have, or does not know.
        assert_eq!(translate(&from, 11, &to[1..]), None);
        assert_eq!(translate(&from, 99, &to), None);
    }

    #[test]
    fn the_listed_effects_of_made_up_bit_sets() {
        // 64-bit words, highest first: bit 0x50 is bit 16 of the second word.
        let of = |bits: &[u32]| {
            let mut w = [0u64; 2];
            bits.iter().for_each(|b| w[(b / 64) as usize] |= 1 << (b % 64));
            ff_listed(&format!("{:x} {:x}\n", w[1], w[0]), 64).unwrap()
        };
        assert_eq!(of(&[0x50]), "rumble");
        // A pad that emulates the periodic effects from its motors.
        assert_eq!(of(&[0x50, 0x51, 0x58, 0x59, 0x5a, 0x60]), "rumble, periodic, gain");
        // A wheel with a constant force and no rumble effect.
        assert_eq!(of(&[0x52, 0x53, 0x60]), "constant, gain");
        assert_eq!(of(&[0x58]), "no rumble, periodic, constant or gain");
        // No motors at all: the kernel writes a single 0.
        assert_eq!(ff_listed("0\n", 64).unwrap(), "no rumble, periodic, constant or gain");
        // A 32-bit build reads 32-bit words.
        assert_eq!(ff_listed("10000 0 0\n", 32).unwrap(), "rumble");
        assert_eq!(ff_listed("", 64), None);
        assert_eq!(ff_listed("not hex", 64), None);
    }

    /// gilrs-core 0.6.8 from crates.io refuses a Linux pad that lists
    /// FF_RUMBLE alone (the root Cargo.toml's `[patch.crates-io]`).
    #[test]
    fn the_rumble_fix_is_in_the_build() {
        let lock = include_str!("../../../Cargo.lock").replace("\r\n", "\n");
        let core = lock.split("[[package]]").find(|p| p.contains("name = \"gilrs-core\"\n")).unwrap();
        assert!(
            core.contains("rev=3510dccdc66b25870c21e1c40b0abed07eea947a"),
            "gilrs-core is no longer the commit with the rumble fix. If it is a release that has \
             merge request 178, remove the patch and this test; if not, restore the patch:\n{core}"
        );
    }

    #[test]
    fn test_rumble_follows_the_gain() {
        assert_eq!(gain_for(None, "Pad", None, None), GAIN_DEFAULT);
        assert_eq!(gain_for(Some(40), "Pad", None, None), 40);
        assert_eq!(test_motors(100), Motors { strong: 65535, weak: 65535 });
        assert_eq!(test_motors(0), Motors::OFF);
        assert_eq!(test_motors(50).strong, 32768);
    }

    #[test]
    fn mode_parses() {
        assert_eq!(Mode::parse("rumble"), Some(Mode::Rumble));
        assert_eq!(Mode::parse("Off"), Some(Mode::Off));
        assert_eq!(Mode::parse("wheel"), None);
    }

    #[test]
    fn log_lines_show_raw_and_motors() {
        let mut d = Driver::new(FfProtocol::Rally);
        let s = d.frame(&[0xdf], None, 0.0, 100);
        let l = log_line(12, &s, "none");
        assert_eq!(l, "12 raw=df decoded=[kick:-1.00] now=1.00 motors=65535/65535 sink=none");
        assert_eq!(raw_line(7, &[0x1f, 0x93]), "7 raw=1f,93 not decoded");
    }
}
