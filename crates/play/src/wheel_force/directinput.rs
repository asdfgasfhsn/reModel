//! Wheel force on Windows: DirectInput as a [`Backend`], its calls behind
//! [`Di`] so that everything here runs against a fake on any system
//! (`directinput/win.rs` is the real one). Written from Microsoft's
//! documentation; no wheel has ever been driven by it.
//!
//! The wheel is taken (exclusive, foreground) only while something is to
//! play, so Windows unloads the effects itself when the window loses the
//! focus. Every effect ends by itself after the lease, and is stopped and
//! unloaded as well. Autocentre is off while the wheel is taken and put back
//! after. Each step is logged, with the HRESULT of what fails.

use super::backend::{lost, unplugged, Backend, Caps, Effect, Params, LEASE_MS};
use std::io;

#[cfg(windows)]
pub mod win;

/// DirectInput's full force (`DI_FFNOMINALMAX`).
pub const DI_MAX: i32 = 10_000;
/// An effect's length, in DirectInput's microseconds: never `INFINITE`.
pub const LEASE_US: u32 = LEASE_MS as u32 * 1000;

/// A failed call's HRESULT.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hr(pub u32);

impl Hr {
    pub const INPUT_LOST: Hr = Hr(0x8007_001E);
    pub const NOT_ACQUIRED: Hr = Hr(0x8007_000C);
    pub const NOT_EXCLUSIVE: Hr = Hr(0x8004_0205);
    /// `DIERR_OTHERAPPHASPRIO`: not in front, or another program has it.
    pub const OTHER_APP: Hr = Hr(0x8007_0005);
    pub const UNPLUGGED: Hr = Hr(0x8004_0209);

    /// The wheel was taken from us, or cannot be taken now.
    fn is_lost(self) -> bool {
        [Hr::INPUT_LOST, Hr::NOT_ACQUIRED, Hr::NOT_EXCLUSIVE, Hr::OTHER_APP].contains(&self)
    }

    fn error(self, what: &str) -> io::Error {
        let why = format!("{what} failed with {self}");
        if self.is_lost() {
            lost(why)
        } else if self == Hr::UNPLUGGED {
            unplugged(why)
        } else {
            io::Error::other(why)
        }
    }
}

impl std::fmt::Display for Hr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "0x{:08X}", self.0)
    }
}

/// An effect's parameters in DirectInput's units. A constant force's
/// direction is 0 and its magnitude says the side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Constant(i32),
    Spring { coefficient: i32, saturation: u32 },
}

/// The calls on one device, and nothing more.
pub trait Di {
    /// Whether the device lists this effect.
    fn offers(&mut self, e: Effect) -> bool;
    /// `DIPROP_AUTOCENTER`, on or off.
    fn autocentre(&mut self) -> Result<bool, Hr>;
    /// Only while not acquired.
    fn set_autocentre(&mut self, on: bool) -> Result<(), Hr>;
    fn acquire(&mut self) -> Result<(), Hr>;
    fn unacquire(&mut self) -> Result<(), Hr>;
    /// Make the effect, `lease_us` long, not yet started.
    fn create(&mut self, e: Effect, s: Shape, lease_us: u32) -> Result<(), Hr>;
    /// Change the made effect's parameters.
    fn set(&mut self, e: Effect, s: Shape) -> Result<(), Hr>;
    /// Play it once, from its beginning.
    fn start(&mut self, e: Effect) -> Result<(), Hr>;
    fn stop(&mut self, e: Effect) -> Result<(), Hr>;
    /// Take it off the device and let it go.
    fn unload(&mut self, e: Effect) -> Result<(), Hr>;
    /// Stop all that plays of ours.
    fn stop_all(&mut self) -> Result<(), Hr>;
    /// The steering axis, -1 to 1 of its range.
    fn position(&mut self) -> Result<f32, Hr>;
    /// `GetForceFeedbackState`'s flags. (This and the two below only read,
    /// for the log.)
    fn state(&mut self) -> Result<u32, Hr>;
    /// `DIPROP_FFGAIN`, of [`DI_MAX`].
    fn gain(&mut self) -> Result<u32, Hr>;
    /// `GetEffectStatus`'s flags of a made effect.
    fn status(&mut self, e: Effect) -> Result<u32, Hr>;
}

/// `GetForceFeedbackState`'s flags (`DIGFFS_*`), in words.
fn state_words(flags: u32) -> String {
    const WORDS: [(u32, &str); 12] = [
        (0x1, "empty"),
        (0x2, "stopped"),
        (0x4, "paused"),
        (0x10, "actuators on"),
        (0x20, "actuators off"),
        (0x40, "power on"),
        (0x80, "power off"),
        (0x100, "safety switch on"),
        (0x200, "safety switch off"),
        (0x400, "user switch on"),
        (0x800, "user switch off"),
        (0x8000_0000, "device lost"),
    ];
    let said: Vec<&str> = WORDS.iter().filter(|w| flags & w.0 != 0).map(|w| w.1).collect();
    format!("0x{flags:08X} ({})", if said.is_empty() { "nothing said".into() } else { said.join(", ") })
}

/// `GetEffectStatus`'s flags (`DIEGES_*`), in words.
fn status_words(flags: u32) -> &'static str {
    match flags & 3 {
        0 => "not playing",
        1 => "playing",
        2 => "not playing, emulated",
        _ => "playing, emulated",
    }
}

fn log(line: &str) {
    println!("wheel force   dinput: {line}");
    #[cfg(test)]
    LOGGED.with_borrow_mut(|l| l.push(line.to_string()));
}

// (What this thread logged, for the tests.)
#[cfg(test)]
thread_local!(static LOGGED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) });

pub struct DiWheel<D: Di> {
    pub(super) di: D,
    constant: bool,
    spring: bool,
    /// Autocentre as it was when the device was opened; None: not reported.
    was: Option<bool>,
    /// We turned autocentre off and have not put it back.
    changed: bool,
    /// Turning it off failed.
    stuck: bool,
    held: bool,
    /// The effects made and not yet unloaded: constant, spring.
    made: [bool; 2],
    /// The last failure logged, so that each is said once.
    said: Option<Hr>,
    /// What was last logged of each playing effect.
    told: [Option<String>; 2],
}

fn slot(e: Effect) -> usize {
    match e {
        Effect::Constant => 0,
        Effect::Spring => 1,
    }
}

impl<D: Di> DiWheel<D> {
    pub fn new(mut di: D) -> DiWheel<D> {
        let (constant, spring) = (di.offers(Effect::Constant), di.offers(Effect::Spring));
        let was = di.autocentre();
        let yes = |b| if b { "yes" } else { "no" };
        let centre = match was {
            Ok(true) => "on".into(),
            Ok(false) => "off".into(),
            Err(e) => format!("not reported ({e})"),
        };
        log(&format!("offers constant force: {}, spring: {}; autocentre {centre}", yes(constant), yes(spring)));
        DiWheel {
            di,
            constant,
            spring,
            was: was.ok(),
            changed: false,
            stuck: false,
            held: false,
            made: [false; 2],
            said: None,
            told: [None, None],
        }
    }

    fn state_said(&mut self) -> String {
        match self.di.state() {
            Ok(flags) => state_words(flags),
            Err(e) => format!("not read ({e})"),
        }
    }

    /// What the system says of the wheel and of a started effect, into the
    /// log when it changes. A query that fails is said and nothing more.
    fn tell(&mut self, e: Effect) {
        let status = match self.di.status(e) {
            Ok(flags) => status_words(flags).to_string(),
            Err(hr) => format!("status not read ({hr})"),
        };
        let name = match e {
            Effect::Constant => "constant force",
            Effect::Spring => "spring",
        };
        let line = format!("{name}: {status}; force feedback state {}", self.state_said());
        if self.told[slot(e)].as_ref() != Some(&line) {
            log(&line);
            self.told[slot(e)] = Some(line);
        }
    }

    /// Log a failure once, and hand it on.
    fn failed(&mut self, what: &str, hr: Hr) -> io::Error {
        if self.said.replace(hr) != Some(hr) {
            log(&format!("{what} failed with {hr}"));
        }
        if hr.is_lost() {
            self.held = false;
        }
        hr.error(what)
    }

    fn held(&self) -> io::Result<()> {
        if self.held {
            Ok(())
        } else {
            Err(lost("the wheel is not taken"))
        }
    }

    fn put_autocentre_back(&mut self) -> io::Result<()> {
        if !self.changed {
            return Ok(());
        }
        match self.di.set_autocentre(true) {
            Ok(()) => {
                self.changed = false;
                // (A wheel's own software may not follow: what was asked.)
                log("autocentre asked back on");
                Ok(())
            }
            Err(e) => Err(self.failed("putting autocentre back", e)),
        }
    }
}

impl<D: Di> Backend for DiWheel<D> {
    fn steep_spring(&self) -> bool {
        true
    }

    fn caps(&self) -> Caps {
        // (DirectInput says nothing of how many it holds: our two, if both
        // are listed. Autocentre is on or off only: not our centring.)
        let own_pull = self.was.is_none() || self.stuck;
        Caps { constant: self.constant, spring: self.spring, autocentre: false, effects: 2, own_pull }
    }

    fn acquire(&mut self) -> io::Result<()> {
        if self.held {
            return Ok(());
        }
        // (Before it is taken: a property cannot be set afterwards.)
        if self.was == Some(true) && !self.changed {
            match self.di.set_autocentre(false) {
                Ok(()) => {
                    (self.changed, self.stuck) = (true, false);
                    log("autocentre asked off");
                }
                // (It then adds to ours; ours is still capped.)
                Err(e) => {
                    self.stuck = true;
                    let _ = self.failed("turning autocentre off", e);
                }
            }
        }
        match self.di.acquire() {
            Ok(()) => {
                (self.held, self.said) = (true, None);
                log("acquired (exclusive, foreground)");
                let gain = match self.di.gain() {
                    Ok(n) => format!("{n} of {DI_MAX}"),
                    Err(e) => format!("not read ({e})"),
                };
                let state = self.state_said();
                log(&format!("force feedback gain {gain}, state {state}"));
                Ok(())
            }
            Err(e) => Err(self.failed("Acquire", e)),
        }
    }

    /// Stop and unload everything and give the wheel back; autocentre stays
    /// off until [`Backend::put_back`]. All is tried whatever fails.
    fn release(&mut self) -> io::Result<()> {
        let was_held = self.held;
        let used = was_held || self.made != [false; 2];
        if !used {
            return Ok(());
        }
        for e in [Effect::Constant, Effect::Spring] {
            if std::mem::take(&mut self.made[slot(e)]) {
                // (After the wheel was lost these fail: said, not handed on.)
                if let Err(hr) = self.di.stop(e) {
                    let _ = self.failed("Stop", hr);
                }
                if let Err(hr) = self.di.unload(e) {
                    let _ = self.failed("Unload", hr);
                }
            }
        }
        if was_held {
            if let Err(hr) = self.di.stop_all() {
                let _ = self.failed("stopping all effects", hr);
            }
        }
        if let Err(hr) = self.di.unacquire() {
            let _ = self.failed("Unacquire", hr);
        }
        self.held = false;
        self.told = [None, None];
        log("stopped, unloaded and released");
        Ok(())
    }

    /// Last, when the wheel is closed: on or off is all there is, so it
    /// comes back at once, as late as it can.
    fn put_back(&mut self) -> io::Result<()> {
        self.put_autocentre_back()
    }

    fn upload(&mut self, p: Params) -> io::Result<()> {
        self.held()?;
        let to_di = |v: i64, full: i64| (v * i64::from(DI_MAX) / full) as i32;
        let shape = match p {
            // (Positive pushes left, as the level does: the sign is kept.)
            Params::Constant { level, .. } => Shape::Constant(to_di(level.into(), 32767).clamp(-DI_MAX, DI_MAX)),
            // (Never a negative coefficient: it would drive the wheel.)
            Params::Spring { coefficient, saturation } => Shape::Spring {
                coefficient: to_di(coefficient.max(0).into(), 32767),
                saturation: to_di(saturation.into(), 65535) as u32,
            },
        };
        let e = p.effect();
        let done = if self.made[slot(e)] { self.di.set(e, shape) } else { self.di.create(e, shape, LEASE_US) };
        match done {
            Ok(()) => {
                self.made[slot(e)] = true;
                Ok(())
            }
            Err(hr) => Err(self.failed("sending an effect", hr)),
        }
    }

    fn play(&mut self, e: Effect) -> io::Result<()> {
        self.held()?;
        self.di.start(e).map_err(|hr| self.failed("Start", hr))?;
        self.tell(e);
        Ok(())
    }

    fn stop(&mut self, e: Effect) -> io::Result<()> {
        if !self.made[slot(e)] {
            return Ok(());
        }
        self.told[slot(e)] = None;
        self.di.stop(e).map_err(|hr| self.failed("Stop", hr))
    }

    /// Not ours to set: see [`Backend::acquire`].
    fn autocentre(&mut self, _value: u16) -> io::Result<()> {
        Ok(())
    }

    fn position(&mut self, _code: Option<u16>) -> Option<io::Result<f32>> {
        if !self.held {
            return Some(Err(lost("the wheel is not taken")));
        }
        Some(self.di.position().map_err(|hr| self.failed("reading the steering", hr)))
    }

    fn turns_autocentre_off(&self) -> bool {
        self.was == Some(true)
    }

    fn restore(&mut self, _default: u16) -> io::Result<()> {
        // (A marker is written only for a wheel whose autocentre was on.)
        self.di.set_autocentre(true).map_err(|hr| self.failed("putting autocentre back", hr))
    }
}

impl<D: Di> Drop for DiWheel<D> {
    fn drop(&mut self) {
        let _ = self.release();
        let _ = self.put_back();
    }
}

#[cfg(test)]
mod tests;
