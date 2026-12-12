//! Controller rumble from the games' force feedback commands (stage 1 of
//! docs/force-feedback.md, issue #25). Off by default.
//!
//! The split: `romset::feedback` decodes a game's drive-board bytes into a
//! generic `Feedback` (strength, side, pulse); this module turns that into
//! two motor magnitudes (`motors`), keeps the per-frame state (`Driver`:
//! levels held, pulses decaying, pause) and drives the pad through gilrs'
//! rumble effects (`Output`). Nothing here touches emulation: the bytes are
//! read from a diagnostics tap on the bus (`Bus::ff_tap`).

use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Repeat};
use gilrs::{GamepadId, Gilrs};
use romset::{Feedback, FfProtocol};

/// `force_feedback`: what the games' commands do to the controller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Nothing is sent to any device.
    #[default]
    Off,
    /// The pad's rumble motors (Linux and Windows; the gamepad has to
    /// support force feedback).
    Rumble,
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
            "off" | "false" | "no" | "0" => Some(Mode::Off),
            "rumble" | "on" | "true" | "yes" => Some(Mode::Rumble),
            _ => None,
        }
    }
}

/// The gain when `ff_gain` is `auto`, in percent, before the family's
/// multiplier. A judgement call, not from a source.
pub const GAIN_DEFAULT: u8 = 70;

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
    motors(&Feedback { strength: 1.0, side: None, pulse: false }, gain)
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

/// What a request makes the motors do at `gain` percent (clamped to 100).
/// Both motors get the strength; where the game gives a side, the motor
/// on the other side is turned down by up to half (left is the strong
/// motor's side, right the weak one's, as on most pads). A guess at what
/// feels right, not measured.
pub fn motors(f: &Feedback, gain: u8) -> Motors {
    let m = (f.strength.clamp(0.0, 1.0) * gain.min(100) as f32 / 100.0).clamp(0.0, 1.0);
    let m = if m > 0.0 { m.max(MIN_LEVEL) } else { 0.0 };
    let side = f.side.unwrap_or(0.0).clamp(-1.0, 1.0);
    let strong = m * (1.0 - 0.5 * side.max(0.0));
    let weak = m * (1.0 - 0.5 * (-side).max(0.0));
    let u = |x: f32| (x * u16::MAX as f32).round().clamp(0.0, u16::MAX as f32) as u16;
    Motors { strong: u(strong), weak: u(weak) }
}

/// How long a pulse (a one-off command) is felt, in frames: 6 is 100 ms.
/// gilrs updates every 50 ms, so shorter pulses are lost. GUESS, to tune.
pub const PULSE_FRAMES: u32 = 6;

/// One frame's outcome, for the log.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The command bytes the game wrote this frame.
    pub raw: Vec<u8>,
    /// What each decoded to (`None`: not decoded, no rumble).
    pub decoded: Vec<Option<Feedback>>,
    /// The request in force after the frame.
    pub now: Feedback,
    /// The motors that request makes.
    pub motors: Motors,
}

/// The per-frame state of one game's rumble.
#[derive(Clone, Debug)]
pub struct Driver {
    protocol: FfProtocol,
    /// The level the game last stated (continuous protocols).
    level: Feedback,
    /// A pulse and the frames it has left.
    pulse: Option<(Feedback, u32)>,
}

impl Driver {
    pub fn new(protocol: FfProtocol) -> Driver {
        Driver { protocol, level: Feedback::NONE, pulse: None }
    }

    /// The request in force now: the pulse if one is running and stronger
    /// than the level, else the level.
    fn current(&self) -> Feedback {
        match self.pulse {
            Some((p, left)) if left > 0 && p.strength >= self.level.strength => p,
            _ => self.level,
        }
    }

    /// One game frame: the commands it wrote, and what the motors do for
    /// the next one at `gain` percent. A frame with no command holds the
    /// level; a command not decoded makes the level nothing (and leaves a
    /// running pulse alone).
    pub fn frame(&mut self, cmds: &[u8], gain: u8) -> Step {
        let mut decoded = Vec::with_capacity(cmds.len());
        if let Some((_, left)) = &mut self.pulse {
            *left = left.saturating_sub(1);
        }
        for &c in cmds {
            let d = self.protocol.decode(c);
            decoded.push(d);
            match d {
                Some(f) if f.pulse => self.pulse = Some((f, PULSE_FRAMES)),
                Some(f) => self.level = f,
                None => self.level = Feedback::NONE,
            }
        }
        let now = self.current();
        Step { raw: cmds.to_vec(), decoded, now, motors: motors(&now, gain) }
    }

    /// Paused, left or quitting: everything stops and nothing is held.
    pub fn pause(&mut self) -> Motors {
        self.level = Feedback::NONE;
        self.pulse = None;
        Motors::OFF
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
    mode: Mode,
    /// The `ff_gain` setting (`None`: by the pad's family).
    gain_setting: Option<u8>,
    /// The gain in use, percent.
    gain: u8,
    output: Option<Output>,
    /// The pad an output was last tried for (so a pad without force
    /// feedback is reported once, not each frame).
    tried: Option<GamepadId>,
}

impl Run {
    pub fn new(protocol: FfProtocol, mode: Mode, gain: Option<u8>) -> Run {
        Run {
            driver: Driver::new(protocol),
            mode,
            gain_setting: gain,
            gain: gain.unwrap_or(GAIN_DEFAULT),
            output: None,
            tried: None,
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

    /// One game frame with the commands the game wrote in it; `pad` is
    /// the pad that drives the cabinet. Returns the step and where the
    /// motors went (`off`: the setting is off, `none`: no usable pad,
    /// `pad`).
    pub fn frame(&mut self, gilrs: Option<&mut Gilrs>, pad: Option<GamepadId>, cmds: &[u8]) -> (Step, &'static str) {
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
        let step = self.driver.frame(cmds, self.gain);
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
        let (name, vendor, product, ff) = {
            let p = g.gamepad(id);
            (p.name().to_string(), p.vendor_id(), p.product_id(), p.is_ff_supported())
        };
        let (mult, family) = family_mult(&name, vendor, product);
        self.gain = gain_for(self.gain_setting, &name, vendor, product);
        let ids = format!("{:04x}:{:04x}", vendor.unwrap_or(0), product.unwrap_or(0));
        match Output::new(g, id) {
            Ok(o) => {
                let src = self.gain_setting.map_or("auto".to_string(), |n| format!("setting {n}"));
                println!(
                    "ff            rumble on {name} ({ids}, force feedback supported), gain {}% ({src} x family {family} {mult})",
                    self.gain
                );
                self.output = Some(o);
            }
            Err(e) => println!("ff            {name} ({ids}, force feedback {ff}): {e}; no rumble"),
        }
    }

    /// Stop the motors and forget what the game asked (paused, left,
    /// quitting).
    pub fn stop(&mut self) {
        let m = self.driver.pause();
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
            None => "-".to_string(),
            Some(f) => feedback_text(f),
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "{frame} raw={raw} decoded=[{dec}] now={} motors={}/{} sink={sink}",
        feedback_text(&step.now),
        step.motors.strong,
        step.motors.weak
    )
}

fn feedback_text(f: &Feedback) -> String {
    let side = f.side.map_or("none".to_string(), |s| format!("{s:+.0}"));
    format!("{:.2}@{side}{}", f.strength, if f.pulse { "p" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fb(strength: f32, side: Option<f32>) -> Feedback {
        Feedback { strength, side, pulse: false }
    }

    #[test]
    fn motors_follow_strength_and_gain() {
        assert_eq!(motors(&fb(1.0, None), 100), Motors { strong: 65535, weak: 65535 });
        assert_eq!(motors(&fb(0.0, None), 100), Motors::OFF);
        assert_eq!(motors(&fb(1.0, None), 0), Motors::OFF);
        let half = motors(&fb(1.0, None), 50);
        assert_eq!((half.strong, half.weak), (32768, 32768));
        let quarter = motors(&fb(0.5, None), 50);
        assert_eq!(quarter.strong, 16384);
    }

    #[test]
    fn motors_clamp() {
        assert_eq!(motors(&fb(3.0, None), 250), Motors { strong: 65535, weak: 65535 });
        assert_eq!(motors(&fb(-1.0, Some(-5.0)), 100), Motors::OFF);
        assert_eq!(motors(&fb(f32::NAN, None), 100).strong, 0);
    }

    #[test]
    fn side_biases_the_motors() {
        let left = motors(&fb(1.0, Some(-1.0)), 100);
        assert_eq!((left.strong, left.weak), (65535, 32768));
        let right = motors(&fb(1.0, Some(1.0)), 100);
        assert_eq!((right.strong, right.weak), (32768, 65535));
        let mid = motors(&fb(1.0, Some(0.0)), 100);
        assert_eq!((mid.strong, mid.weak), (65535, 65535));
    }

    #[test]
    fn wheel_levels_hold_and_stop() {
        let mut d = Driver::new(FfProtocol::Wheel);
        let s = d.frame(&[0x67], 100);
        assert_eq!(s.motors.strong, 65535);
        assert_eq!(s.decoded.len(), 1);
        // A frame without a command holds the level.
        assert_eq!(d.frame(&[], 100).motors, s.motors);
        // A mode byte or one not decoded ends it.
        assert_eq!(d.frame(&[0x38], 100).motors, Motors::OFF);
        d.frame(&[0x67], 100);
        let s = d.frame(&[0xa0], 100);
        assert_eq!((s.decoded[0], s.motors), (None, Motors::OFF));
    }

    #[test]
    fn daytona_pulses_last_a_few_frames() {
        let mut d = Driver::new(FfProtocol::Daytona);
        assert!(d.frame(&[0x27], 100).motors.strong > 0);
        for _ in 0..PULSE_FRAMES - 1 {
            assert!(d.frame(&[], 100).motors.strong > 0);
        }
        assert_eq!(d.frame(&[], 100).motors, Motors::OFF);
        // An unknown command does not cut a pulse short.
        d.frame(&[0x23], 100);
        assert!(d.frame(&[0x3c], 100).motors.strong > 0);
    }

    #[test]
    fn pause_stops_everything() {
        let mut d = Driver::new(FfProtocol::Wheel);
        d.frame(&[0x65], 100);
        assert_eq!(d.pause(), Motors::OFF);
        assert_eq!(d.frame(&[], 100).motors, Motors::OFF);
        let mut d = Driver::new(FfProtocol::Daytona);
        d.frame(&[0x27], 100);
        d.pause();
        assert_eq!(d.frame(&[], 100).motors, Motors::OFF);
    }

    #[test]
    fn unknown_commands_make_no_rumble() {
        let mut d = Driver::new(FfProtocol::Rally);
        assert_eq!(d.frame(&[0x42], 100).motors, Motors::OFF);
    }

    #[test]
    fn family_table_falls_back() {
        assert_eq!(family_mult("Mystery Pad", Some(0x1234), None), (1.0, "default"));
        assert_eq!(family_mult("Xbox Wireless", Some(0x045e), Some(0x0b12)).1, "Xbox");
        assert_eq!(family_mult("Some Xbox clone", None, None).1, "by name: xbox");
    }

    #[test]
    fn small_requests_are_raised_to_the_minimum_level() {
        let m = motors(&fb(0.1, None), 100);
        assert_eq!(m.strong, (MIN_LEVEL * 65535.0).round() as u16);
        assert_eq!(motors(&fb(0.1, None), 0), Motors::OFF);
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
        let mut d = Driver::new(FfProtocol::Wheel);
        let s = d.frame(&[0x61], 100);
        let l = log_line(12, &s, "none");
        assert!(l.starts_with("12 raw=61 decoded=[0.14@-1] "), "{l}");
        assert!(l.ends_with("sink=none"), "{l}");
    }
}
