//! `--stick-log FILE`: what a pad's sticks and triggers read, a CSV line a
//! game frame, and a summary of how noisy each stick is at rest, for
//! measuring a real pad (docs/play.md "Measuring a pad"); both boards' games
//! (`make pad-test` reads it to check a pad's sticks reach the game). Each
//! line ends with what the named devices give the game ([`Devices`]: a
//! wheel's steering and pedals, and the buttons they hold), so a wheel is
//! checked the same way (`make wheel-test`).

use crate::controls::Tuning;
use crate::joy::{Joy, WheelTuning};
use romset::bindings::Slot;
use romset::controls::RoleKind;
use romset::{Bindings, PadAxis};
use std::io::Write;

/// The stick axes, with the names the log gives them.
const AXES: [(PadAxis, &str); 4] = [
    (PadAxis::LeftStickX, "lx"),
    (PadAxis::LeftStickY, "ly"),
    (PadAxis::RightStickX, "rx"),
    (PadAxis::RightStickY, "ry"),
];

/// A raw reading under this is the stick at rest.
const REST: f32 = 0.15;

/// What one axis read near rest.
#[derive(Clone, Copy, Debug, Default)]
struct Rest {
    n: u64,
    sum: f64,
    sum_sq: f64,
    /// The largest |raw| seen at rest.
    max: f32,
    /// The smoothed readings at those frames (steering axes).
    smoothed_sum_sq: f64,
}

impl Rest {
    fn add(&mut self, raw: f32, smoothed: Option<f32>) {
        if raw.abs() >= REST {
            return;
        }
        self.n += 1;
        self.sum += raw as f64;
        self.sum_sq += (raw as f64) * (raw as f64);
        self.max = self.max.max(raw.abs());
        if let Some(s) = smoothed {
            self.smoothed_sum_sq += (s as f64) * (s as f64);
        }
    }

    fn mean(&self) -> f64 {
        self.sum / self.n.max(1) as f64
    }

    fn sd(&self) -> f64 {
        let m = self.mean();
        (self.sum_sq / self.n.max(1) as f64 - m * m).max(0.0).sqrt()
    }
}

/// What the named devices give the game in a frame, read as it reads
/// them (`Joy::axis`, `Joy::button`, through the game's bindings: its own
/// lines, then its kind's profile): its steering, accelerator and brake
/// (the analogs with those roles, the one turned furthest of their
/// devices' elements), and how many of its buttons a device holds. None
/// where no device is bound.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Devices {
    pub steer: Option<f32>,
    pub gas: Option<f32>,
    pub brake: Option<f32>,
    pub buttons: Option<u32>,
}

impl Devices {
    /// Either board's game with bindings `b` (`joy` None: the devices are
    /// not the game's now, as in a menu).
    pub fn of(joy: Option<&Joy>, b: &Bindings, wheel: WheelTuning, tuning: Tuning) -> Devices {
        let Some(joy) = joy else { return Devices::default() };
        let c = b.controls();
        let role = |r: RoleKind| {
            let i = (0..c.analogs.len()).find(|&i| c.role_of(c.analogs[i].name).is_some_and(|x| x.kind == r))?;
            let tokens = b.joy_for(Slot::Axis(i));
            let reads = tokens.iter().map(|t| joy.axis(t, c.axis_use(i), wheel, tuning));
            (!tokens.is_empty()).then(|| reads.fold(0.0f32, |m, v| if v.abs() > m.abs() { v } else { m }))
        };
        let slots: Vec<Slot> = b.slots().iter().map(|s| s.0).filter(|s| !matches!(s, Slot::Axis(_))).collect();
        let bound: Vec<&[romset::bindings::joy::JoyToken]> =
            slots.iter().map(|&s| b.joy_for(s)).filter(|v| !v.is_empty()).collect();
        let buttons =
            (!bound.is_empty()).then(|| bound.iter().filter(|v| v.iter().any(|t| joy.button(t))).count() as u32);
        Devices { steer: role(RoleKind::Steer), gas: role(RoleKind::Gas), brake: role(RoleKind::Brake), buttons }
    }
}

pub struct StickLog {
    out: std::io::BufWriter<std::fs::File>,
    rest: [Rest; 4],
    /// Which axes steer in this game.
    steering: [bool; 4],
    /// Lines, and those with a pad read.
    lines: u64,
    frames: u64,
    failed: bool,
}

impl StickLog {
    pub fn create(path: &std::path::Path) -> std::io::Result<StickLog> {
        let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut head = String::from("frame");
        for (_, n) in AXES {
            head += &format!(",{n}_raw,{n}_tuned,{n}_smoothed");
        }
        head += ",lt_raw,rt_raw,steer_dev,gas_dev,brake_dev,buttons_dev";
        writeln!(out, "{head}")?;
        Ok(StickLog { out, rest: Default::default(), steering: [false; 4], lines: 0, frames: 0, failed: false })
    }

    /// A game starts: which of the sticks steer in it.
    pub fn game(&mut self, steering: impl Fn(PadAxis) -> bool) {
        self.steering = AXES.map(|(a, _)| steering(a));
    }

    /// One frame: `raw` the pad's readings (`PadAxis::ALL` order), `smoothed`
    /// what steering reads ([`crate::steer::SteerFilter::step`]'s result). The tuned value
    /// is past the steering tuning on an axis that steers, else the stick's;
    /// the smoothed one is left empty on an axis that doesn't steer, and on
    /// every axis without `smoothed` (a Model 3 set's steering is smoothed
    /// on its board model's thread, `m3::feel`, not where the pads are read).
    /// Then the triggers' raw readings, then what the named devices give
    /// (`devices`). Without a pad (`raw` None) its fields are empty.
    pub fn frame(
        &mut self,
        frame: u64,
        raw: Option<&[f32; 8]>,
        smoothed: Option<&[f32; 8]>,
        tuning: Tuning,
        devices: Devices,
    ) {
        let mut line = format!("{frame}");
        let at = |v: Option<f32>| v.map_or(String::new(), |v| format!("{v:.4}"));
        let dev = [devices.steer, devices.gas, devices.brake].map(at).join(",");
        let dev = format!(",{dev},{}", devices.buttons.map_or(String::new(), |n| n.to_string()));
        self.lines += 1;
        let Some(raw) = raw else {
            if writeln!(self.out, "{line}{}{dev}", ",".repeat(AXES.len() * 3 + 2)).is_err() && !self.failed {
                self.failed = true;
                eprintln!("--stick-log: can't write");
            }
            return;
        };
        for (k, (a, _)) in AXES.iter().enumerate() {
            let i = PadAxis::ALL.iter().position(|x| x == a).unwrap_or(0);
            let steers = self.steering[k];
            let tuned = tuning.for_axis(*a, steers).apply(raw[i]);
            let sm = smoothed.filter(|_| steers).map(|s| s[i]);
            line += &format!(",{:.4},{:.4},", raw[i], tuned);
            if let Some(s) = sm {
                line += &format!("{s:.4}");
            }
            self.rest[k].add(raw[i], sm);
        }
        for a in [PadAxis::LeftTrigger, PadAxis::RightTrigger] {
            let i = PadAxis::ALL.iter().position(|x| *x == a).unwrap_or(0);
            line += &format!(",{:.4}", raw[i]);
        }
        self.frames += 1;
        if writeln!(self.out, "{line}{dev}").is_err() && !self.failed {
            self.failed = true;
            eprintln!("--stick-log: can't write");
        }
    }

    /// The summary: per axis near rest, the mean and standard deviation of
    /// the raw reading and the largest offset from zero.
    pub fn summary(&mut self) -> String {
        let _ = self.out.flush();
        let mut s = format!("stick log     {} frames; at rest (raw under {:.0}%):\n", self.frames, REST * 100.0);
        if self.frames == 0 {
            s += &format!(
                "  no gamepad was read in its {} lines (connect one and press a button; keys aren't logged)\n",
                self.lines
            );
            return s;
        }
        for (k, (_, n)) in AXES.iter().enumerate() {
            let r = &self.rest[k];
            if r.n == 0 {
                s += &format!("  {n}  no frames at rest\n");
                continue;
            }
            s += &format!(
                "  {n}  {} frames, mean {:+.2}%, sd {:.2}%, largest offset {:.2}%",
                r.n,
                r.mean() * 100.0,
                r.sd() * 100.0,
                r.max * 100.0
            );
            if self.steering[k] {
                s += &format!(" (steering: smoothed rms {:.2}%)", (r.smoothed_sum_sq / r.n as f64).sqrt() * 100.0);
            }
            s += "\n";
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_statistics_ignore_deflected_frames() {
        // Scratch is out/scratch, not /tmp (RAM-backed here).
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("stick-log-test-{}.csv", std::process::id()));
        let mut log = StickLog::create(&path).unwrap();
        log.game(|a| a == PadAxis::LeftStickX);
        let t = Tuning::default();
        for (f, v) in [0.02f32, -0.02, 0.02, -0.02, 0.9, 0.8].into_iter().enumerate() {
            let mut raw = [0.0; 8];
            raw[1] = v;
            log.frame(f as u64, Some(&raw), Some(&raw), t, Devices::default());
        }
        let r = log.rest[0];
        assert_eq!(r.n, 4);
        assert!(r.mean().abs() < 1e-6);
        assert!((r.sd() - 0.02).abs() < 1e-6);
        assert!((r.max - 0.02).abs() < 1e-6);
        let text = log.summary();
        assert!(text.contains("lx  4 frames") && text.contains("steering"), "{text}");
        let csv = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(csv.starts_with("frame,lx_raw,lx_tuned,lx_smoothed,ly_raw"));
        assert_eq!(csv.lines().count(), 7);
        // Non-steering axes have an empty smoothed column.
        assert!(csv.lines().nth(1).unwrap().contains(",,"));
        // The triggers, then the named devices, end each line.
        assert!(csv.lines().next().unwrap().ends_with(",lt_raw,rt_raw,steer_dev,gas_dev,brake_dev,buttons_dev"));
        assert!(csv.lines().nth(1).unwrap().ends_with(",,,,"), "no device bound");
    }

    /// A line with no pad has its fields empty and the devices' readings;
    /// the summary says no pad was read.
    #[test]
    fn a_line_without_a_pad_has_the_devices() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("stick-log-devices-{}.csv", std::process::id()));
        let mut log = StickLog::create(&path).unwrap();
        let d = Devices { steer: Some(-1.0), gas: Some(0.5), brake: None, buttons: Some(1) };
        log.frame(7, None, None, Tuning::default(), d);
        assert!(log.summary().contains("no gamepad was read in its 1 lines"));
        let csv = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let head: Vec<&str> = csv.lines().next().unwrap().split(',').collect();
        let line: Vec<&str> = csv.lines().nth(1).unwrap().split(',').collect();
        assert_eq!(head.len(), line.len(), "{csv}");
        let field = |n: &str| line[head.iter().position(|h| *h == n).unwrap()];
        assert_eq!((field("frame"), field("lx_raw"), field("rt_raw")), ("7", "", ""));
        assert_eq!(
            (field("steer_dev"), field("gas_dev"), field("brake_dev"), field("buttons_dev")),
            ("-1.0000", "0.5000", "", "1")
        );
    }
}
