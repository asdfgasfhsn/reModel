//! A [`Command`] as writes to a [`Backend`]: the lease, sending only what
//! changed, the rates, autocentre and its restore.

use super::backend::{Backend, Caps, Effect, Params, DIRECTION, RENEW_MS};
use super::device::Driver;
use super::engine::{Command, CENTRING_MAX, TOTAL_MAX};
use std::io;
use std::time::{Duration, Instant};

const RENEW: Duration = Duration::from_millis(RENEW_MS as u64);
/// At least this long between changed levels on `hid-logitech-hidpp`.
const HIDPP_GAP: Duration = Duration::from_millis(17);
/// A strong autocentre comes back over this long.
const RESTORE_RAMP: Duration = Duration::from_millis(500);

/// A part of full force (0 to 1) as the kernel's signed and unsigned levels.
fn signed(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

fn unsigned(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

pub struct Sender<B: Backend> {
    pub backend: B,
    /// [`super::engine::Limits::total`], again: room for the centring.
    pub total: f32,
    /// Constant levels written to the device so far.
    pub uploads: u32,
    caps: Caps,
    driver: Driver,
    /// The constant level playing, and when it was uploaded and renewed.
    level: Option<i16>,
    uploaded: Option<Instant>,
    renewed: Option<Instant>,
    /// The spring plays.
    spring: bool,
    spring_at: Option<Instant>,
    /// Its coefficient and saturation.
    sprung: (i16, u16),
    /// Autocentre as we last set it; None: never written.
    auto: Option<u16>,
    auto_at: Option<Instant>,
}

impl<B: Backend> Sender<B> {
    pub fn new(backend: B, driver: Driver) -> Sender<B> {
        let caps = backend.caps();
        Sender {
            backend,
            total: TOTAL_MAX,
            uploads: 0,
            caps,
            driver,
            level: None,
            uploaded: None,
            renewed: None,
            spring: false,
            spring_at: None,
            sprung: (0, 0),
            auto: None,
            auto_at: None,
        }
    }

    /// Centring is by autocentre, which outlives us: to be marked, so the
    /// next start can put it back.
    pub fn centres_by_autocentre(&self) -> bool {
        !self.spring_works() && self.caps.autocentre
    }

    fn spring_works(&self) -> bool {
        self.caps.spring && self.caps.effects >= 2
    }

    /// Autocentre will be changed, by us or by the backend: to be marked.
    pub fn changes_autocentre(&self) -> bool {
        self.centres_by_autocentre() || self.backend.turns_autocentre_off()
    }

    /// The level last sent, as a part of full, right positive.
    pub fn sent(&self) -> f32 {
        -f32::from(self.level.unwrap_or(0)) / 32767.0
    }

    pub fn apply(&mut self, c: &Command, now: Instant) -> io::Result<()> {
        if !c.on {
            return self.stop();
        }
        // Autocentre off while we play, unless it is our centring.
        if self.caps.autocentre && !self.centres_by_autocentre() && self.auto != Some(0) {
            self.set_auto(0)?;
        }
        // Centring first, in the room left by the push asked for and the one
        // still playing: it goes down before the push goes up, and up only
        // after the push went down.
        let room = (self.total - c.push.abs().max(self.sent().abs())).clamp(0.0, CENTRING_MAX);
        let centring = c.centring.clamp(0.0, CENTRING_MAX).min(room);
        if self.spring_works() {
            self.condition(centring, room, now)?;
        } else if self.caps.autocentre {
            let v = unsigned(centring);
            let due = self.auto_at.is_none_or(|t| now.duration_since(t) >= RENEW);
            // (Down at once.)
            if self.auto != Some(v) && (due || self.auto.is_some_and(|a| v < a)) {
                self.set_auto(v)?;
                self.auto_at = Some(now);
            }
        }
        self.constant(-signed(c.push), now)
    }

    fn constant(&mut self, level: i16, now: Instant) -> io::Result<()> {
        let renew = self.renewed.is_none_or(|t| now.duration_since(t) >= RENEW);
        let gap = if self.driver == Driver::HidPp { HIDPP_GAP } else { Duration::ZERO };
        let change = self.level != Some(level) && self.uploaded.is_none_or(|t| now.duration_since(t) >= gap);
        if renew || change {
            // A renewal inside the gap repeats the level already there.
            let level = if change || self.level.is_none() { level } else { self.level.unwrap_or(0) };
            self.backend.upload(Params::Constant { direction: DIRECTION, level })?;
            (self.level, self.uploaded) = (Some(level), Some(now));
            self.uploads += 1;
        }
        if renew {
            self.backend.play(Effect::Constant)?;
            self.renewed = Some(now);
        }
        Ok(())
    }

    /// The spring: at most 10 times a second, an upload and a play; at once
    /// when it must be weaker.
    fn condition(&mut self, centring: f32, room: f32, now: Instant) -> io::Result<()> {
        if !self.spring && centring == 0.0 {
            return Ok(());
        }
        // (Both coefficients positive: a negative one would drive the wheel.)
        let (coefficient, saturation) = if !self.backend.steep_spring() {
            (signed(centring).max(0), unsigned(room))
        } else if centring > 0.0 {
            // (As steep as it goes, up to the centring and no further.)
            (i16::MAX, unsigned(centring.min(room)))
        } else {
            (0, 0)
        };
        let weaker = self.spring && (coefficient < self.sprung.0 || saturation < self.sprung.1);
        if !weaker && self.spring_at.is_some_and(|t| now.duration_since(t) < RENEW) {
            return Ok(());
        }
        self.backend.upload(Params::Spring { coefficient, saturation })?;
        self.sprung = (coefficient, saturation);
        self.backend.play(Effect::Spring)?;
        (self.spring, self.spring_at) = (true, Some(now));
        Ok(())
    }

    fn set_auto(&mut self, v: u16) -> io::Result<()> {
        self.backend.autocentre(v)?;
        self.auto = Some(v);
        Ok(())
    }

    /// Everything to nothing, at once: no rate limit on the way down. All is
    /// tried even if one fails.
    pub fn stop(&mut self) -> io::Result<()> {
        let mut result = Ok(());
        let mut keep = |r: io::Result<()>| {
            if result.is_ok() {
                result = r;
            }
        };
        if self.level.take().is_some() {
            keep(self.backend.upload(Params::Constant { direction: DIRECTION, level: 0 }));
            keep(self.backend.stop(Effect::Constant));
        }
        (self.uploaded, self.renewed, self.spring_at, self.auto_at) = (None, None, None, None);
        if std::mem::take(&mut self.spring) {
            keep(self.backend.stop(Effect::Spring));
        }
        if self.auto.is_some_and(|v| v != 0) {
            keep(self.set_auto(0));
        }
        result
    }

    /// Stop, and leave autocentre as the wheel had it at plug-in; a strong
    /// one comes back over [`RESTORE_RAMP`].
    pub fn close(&mut self) -> io::Result<()> {
        let stopped = self.stop().and(self.backend.release()).and(self.backend.put_back());
        let back = self.driver.autocentre_default();
        if self.auto.is_some_and(|v| v != back) {
            let steps: u32 = if back > u16::MAX / 2 { 10 } else { 1 };
            for i in 1..=steps {
                if steps > 1 {
                    std::thread::sleep(RESTORE_RAMP / steps);
                }
                self.set_auto((u32::from(back) * i / steps) as u16)?;
            }
        }
        stopped
    }
}
