//! The Linux backend: evdev force feedback. The device is opened read-write,
//! close-on-exec (as every `std` file is), so closing it, however the player
//! ends, erases our effects. Gain is never written.

use super::backend::of_range;
use super::backend::{Backend, Caps, Effect, Params, LEASE_MS};
use evdev::raw_stream::RawDevice;
use evdev::{
    AbsoluteAxisCode, FFCondition, FFEffect, FFEffectCode, FFEffectData, FFEffectKind, FFEnvelope, FFReplay, FFTrigger,
};
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;

pub struct Evdev {
    // (Before the device: the effects are erased while it is open.)
    effects: [Option<FFEffect>; 2],
    device: RawDevice,
}

fn slot(e: Effect) -> usize {
    match e {
        Effect::Constant => 0,
        Effect::Spring => 1,
    }
}

/// A failed call into the log, and on as it was (its code says what it is).
fn said(what: &str, e: io::Error) -> io::Error {
    println!("wheel force   evdev: {what} failed: {e}");
    e
}

fn data(p: Params) -> FFEffectData {
    let condition = |coefficient: i16, saturation: u16| {
        let c = FFCondition {
            right_saturation: saturation,
            left_saturation: saturation,
            right_coefficient: coefficient,
            left_coefficient: coefficient,
            deadband: 0,
            center: 0,
        };
        [c, c]
    };
    let none = FFEnvelope { attack_length: 0, attack_level: 0, fade_length: 0, fade_level: 0 };
    let (direction, kind) = match p {
        Params::Constant { direction, level } => (direction, FFEffectKind::Constant { level, envelope: none }),
        Params::Spring { coefficient, saturation } => {
            (0, FFEffectKind::Spring { condition: condition(coefficient, saturation) })
        }
    };
    FFEffectData {
        direction,
        trigger: FFTrigger { button: 0, interval: 0 },
        replay: FFReplay { length: LEASE_MS, delay: 0 },
        kind,
    }
}

impl Evdev {
    pub fn open(path: &Path) -> Result<Evdev, String> {
        let at = path.display();
        let file = std::fs::OpenOptions::new().read(true).write(true).open(path).map_err(|e| {
            if e.kind() == io::ErrorKind::PermissionDenied {
                format!(
                    "No permission to write to the wheel. Log in at the computer itself and plug the wheel in again; \
                     if that does not help, the system's udev rules for wheels are missing ({at})"
                )
            } else {
                format!("{at}: {e}")
            }
        })?;
        let device = RawDevice::from_fd(OwnedFd::from(file)).map_err(|e| format!("{at}: {e}"))?;
        println!("wheel force   evdev: opened {at}");
        Ok(Evdev { effects: [None, None], device })
    }
}

impl Evdev {
    /// The open device's vendor and product.
    pub fn usb(&self) -> (u16, u16) {
        let id = self.device.input_id();
        (id.vendor(), id.product())
    }
}

impl AsRawFd for Evdev {
    fn as_raw_fd(&self) -> std::os::fd::RawFd {
        self.device.as_raw_fd()
    }
}

impl Backend for Evdev {
    fn caps(&self) -> Caps {
        let has = |c| self.device.supported_ff().is_some_and(|s| s.contains(c));
        Caps {
            constant: has(FFEffectCode::FF_CONSTANT),
            spring: has(FFEffectCode::FF_SPRING),
            autocentre: has(FFEffectCode::FF_AUTOCENTER),
            effects: self.device.max_ff_effects(),
            own_pull: false,
        }
    }

    fn upload(&mut self, p: Params) -> io::Result<()> {
        let at = &mut self.effects[slot(p.effect())];
        match at {
            Some(e) => e.update(data(p)).map_err(|e| said("changing an effect", e)),
            None => {
                *at = Some(self.device.upload_ff_effect(data(p)).map_err(|e| said("uploading an effect", e))?);
                Ok(())
            }
        }
    }

    fn play(&mut self, e: Effect) -> io::Result<()> {
        self.effects[slot(e)].as_mut().map_or(Ok(()), |e| e.play(1).map_err(|e| said("playing an effect", e)))
    }

    fn stop(&mut self, e: Effect) -> io::Result<()> {
        self.effects[slot(e)].as_mut().map_or(Ok(()), FFEffect::stop)
    }

    fn autocentre(&mut self, value: u16) -> io::Result<()> {
        self.device.set_ff_autocenter(value)
    }

    /// The kernel's present value (`EVIOCGABS`): no event is taken from
    /// anyone else reading the device.
    fn position(&mut self, code: Option<u16>) -> Option<io::Result<f32>> {
        let code = code?;
        let has = self.device.supported_absolute_axes().is_some_and(|a| a.contains(AbsoluteAxisCode(code)));
        has.then(|| {
            let axis = self.device.get_abs_state()?[usize::from(code)];
            Ok(of_range(axis.value, axis.minimum, axis.maximum))
        })
    }
}
