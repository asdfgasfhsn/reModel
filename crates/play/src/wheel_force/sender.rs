//! A [`Command`] as writes to a [`Backend`]: one constant force, its lease,
//! sending only what changed, the rates, and the wheel's own autocentre: off
//! while we play, and back after.

use super::backend::{Backend, Caps, Effect, Params, DIRECTION, RENEW_MS};
use super::device::Driver;
use super::engine::{Command, Limits};
use std::io;
use std::time::{Duration, Instant};

const RENEW: Duration = Duration::from_millis(RENEW_MS as u64);
/// At least this long between changed levels on `hid-logitech-hidpp`.
const HIDPP_GAP: Duration = Duration::from_millis(17);
/// A strong autocentre comes back over this long.
const RESTORE_RAMP: Duration = Duration::from_millis(500);

/// A part of full force as the kernel's level: the last step before the
/// device, so the cap is held here whatever came before. What is no number is
/// no force.
fn signed(v: f32) -> i16 {
    let most = Limits::default().total;
    if v.is_finite() {
        (v.clamp(-most, most) * 32767.0).round() as i16
    } else {
        0
    }
}

pub struct Sender<B: Backend> {
    pub backend: B,
    /// Constant levels written to the device so far.
    pub uploads: u32,
    caps: Caps,
    driver: Driver,
    /// The constant level playing, and when it was uploaded and renewed.
    level: Option<i16>,
    uploaded: Option<Instant>,
    renewed: Option<Instant>,
    /// Autocentre as we last set it; None: never written.
    auto: Option<u16>,
}

impl<B: Backend> Sender<B> {
    pub fn new(backend: B, driver: Driver) -> Sender<B> {
        let caps = backend.caps();
        Sender { backend, uploads: 0, caps, driver, level: None, uploaded: None, renewed: None, auto: None }
    }

    /// We turn the wheel's own centring off: to be marked before that, for a
    /// killed run to be put right after.
    pub fn changes_autocentre(&self) -> bool {
        self.caps.autocentre || self.backend.turns_autocentre_off()
    }

    /// The level last sent, as a part of full, right positive.
    pub fn sent(&self) -> f32 {
        -f32::from(self.level.unwrap_or(0)) / 32767.0
    }

    pub fn apply(&mut self, c: &Command, now: Instant) -> io::Result<()> {
        if !c.on {
            return self.stop();
        }
        if self.caps.autocentre && self.auto != Some(0) {
            self.set_auto(0)?;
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
        (self.uploaded, self.renewed) = (None, None);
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
