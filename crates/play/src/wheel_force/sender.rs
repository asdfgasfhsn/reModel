//! A [`Command`] as writes to a [`Backend`]: the lease, sending only what
//! changed, and the rates.

use super::backend::{Backend, Caps, Effect, Params, DIRECTION, RENEW_MS};
use super::device::Driver;
use super::engine::Command;
use std::io;
use std::time::{Duration, Instant};

const RENEW: Duration = Duration::from_millis(RENEW_MS as u64);
/// At least this long between changed levels on `hid-logitech-hidpp`.
const HIDPP_GAP: Duration = Duration::from_millis(17);

/// A part of full force (0 to 1) as the kernel's signed and unsigned levels.
fn signed(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

pub struct Sender<B: Backend> {
    pub backend: B,
    caps: Caps,
    driver: Driver,
    /// The constant level playing, and when it was uploaded and renewed.
    level: Option<i16>,
    uploaded: Option<Instant>,
    renewed: Option<Instant>,
    /// The spring plays.
    spring: bool,
    spring_at: Option<Instant>,
    /// Autocentre as we last set it; None: never written.
    auto: Option<u16>,
    auto_at: Option<Instant>,
}

impl<B: Backend> Sender<B> {
    pub fn new(backend: B, driver: Driver) -> Sender<B> {
        let caps = backend.caps();
        Sender {
            backend,
            caps,
            driver,
            level: None,
            uploaded: None,
            renewed: None,
            spring: false,
            spring_at: None,
            auto: None,
            auto_at: None,
        }
    }

    /// Centring is by autocentre (not written yet).
    pub fn centres_by_autocentre(&self) -> bool {
        false
    }

    /// The level last sent, as a part of full, right positive.
    pub fn sent(&self) -> f32 {
        -f32::from(self.level.unwrap_or(0)) / 32767.0
    }

    pub fn apply(&mut self, c: &Command, now: Instant) -> io::Result<()> {
        if !c.on {
            return self.stop();
        }
        self.constant(-signed(c.push), now)?;
        Ok(())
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
        }
        if renew {
            self.backend.play(Effect::Constant)?;
            self.renewed = Some(now);
        }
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
        result
    }

    /// Stop.
    pub fn close(&mut self) -> io::Result<()> {
        self.stop()
    }
}
