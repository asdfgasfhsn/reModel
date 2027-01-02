//! Steering smoothing: an adaptive low-pass on a pad stick that steers.
//!
//! A pad stick's reading wanders by a couple of percent even held still, and
//! a game that points its wheels straight at the wheel position every frame
//! (Daytona) turns that into car twitch. The filter is the One Euro filter
//! (Casiez, Roussel and Vogel, "1 Euro Filter: A Simple Speed-based
//! Low-pass Filter for Noisy Input in Interactive Systems", CHI 2012),
//! written from the paper's description: a first-order low-pass whose
//! cutoff rises with the (itself smoothed) speed of the signal, so a still
//! stick is smoothed heavily and a flick is hardly delayed.
//!
//! On top of that, a steering feel ([`Feel`]): a rate limit on how fast the
//! steering position follows the stick ([`slew`]) and, with the game's own
//! dead band known, a skip over it (`romset::AnalogInput::value_past_dead`).
//!
//! One step is one emulated frame with a fixed time step, never wall time,
//! so the same inputs always give the same outputs.

use crate::controls::{Curve, Response, Tuning};
use romset::PadAxis;

/// Seconds a step stands for: one game frame.
const DT: f32 = 1.0 / 60.0;

/// How much steering is smoothed (the Controls page's "Steering smoothing").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Smoothing {
    Off,
    #[default]
    Light,
    Medium,
    Strong,
}

/// The player's steering feel, per game (the Controls page's "Steering
/// feel"): what the sticks do on the way to the game's steering input.
/// Pad sticks only; wheels, keys and other analog inputs are unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feel {
    /// The tuning rows as they are (dead zone, sensitivity, curve,
    /// smoothing), nothing else: how steering read before 0.20.0.
    Direct,
    /// Gentle rate limit and a skip over the game's dead band; the default
    /// from 0.20.0 (playtested).
    #[default]
    Smooth,
    /// A stronger rate limit, like a wheel that has to be turned.
    Arcade,
    /// The player's own: the tuning rows, and the two rates.
    Custom,
}

impl Feel {
    pub const ALL: [Feel; 4] = [Feel::Direct, Feel::Smooth, Feel::Arcade, Feel::Custom];

    pub fn name(self) -> &'static str {
        match self {
            Feel::Direct => "direct",
            Feel::Smooth => "smooth",
            Feel::Arcade => "arcade",
            Feel::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Feel::Direct => "Direct",
            Feel::Smooth => "Smooth",
            Feel::Arcade => "Arcade",
            Feel::Custom => "Custom",
        }
    }

    pub fn parse(s: &str) -> Option<Feel> {
        Feel::ALL.into_iter().find(|c| c.name() == s)
    }

    /// What the feel does, in a sentence or two for the Steering and rumble
    /// page; a preset's frames are its [`Tuning::shaping`]'s.
    pub fn help(self) -> String {
        let p = Tuning { feel: self, ..Tuning::default() }.shaping();
        match self {
            Feel::Direct => "The stick goes straight to the game, through your dead zone, sensitivity, curve and \
                             smoothing. How steering read before 0.20."
                .to_string(),
            Feel::Smooth | Feel::Arcade => {
                let name = if self == Feel::Smooth { "Big flicks ease in" } else { "Heavier, like a cabinet wheel" };
                format!(
                    "{name}: full lock in {} frames, back to centre in {}. Small corrections stay instant, and the \
                     game's own dead zone is skipped.",
                    p.turn, p.back
                )
            }
            Feel::Custom => "Your own dead zone, sensitivity, curve and smoothing, plus how fast it turns in and \
                             returns. The game's own dead zone is skipped."
                .to_string(),
        }
    }
}

/// With the game's dead band skipped, a smoothed reading under this (of the
/// travel; Daytona's band is 6% of its span) from a stick back in the dead
/// zone is the stick at rest.
const REST_SNAP: f32 = 0.05;

/// The most frames a rate can take to cross the full travel (0: no limit).
pub const MAX_RATE: u8 = 30;

/// What a feel does to a steering stick, in the order it is applied: the
/// response, the smoothing, then the rates; the dead-band skip is the
/// game input's, after all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shaping {
    pub response: Response,
    pub smooth: Smoothing,
    /// Frames from centre to full lock (turning in), 0 for no limit.
    pub turn: u8,
    /// Frames from full lock to centre (returning), 0 for no limit.
    pub back: u8,
    /// Skip the game's own dead band.
    pub skip: bool,
}

impl Tuning {
    /// What the steering feel makes of the tuning: Direct and Custom use
    /// the player's rows, the presets their own numbers (chosen with the
    /// synthetic traces in `feel_on_synthetic_sticks`, docs/play.md).
    pub fn shaping(&self) -> Shaping {
        let preset = |turn, back| Shaping {
            response: Response { dead: 5, sens: 100, curve: Curve::Fine },
            smooth: Smoothing::Light,
            turn,
            back,
            skip: true,
        };
        match self.feel {
            Feel::Direct => Shaping { response: self.steer, smooth: self.smooth, turn: 0, back: 0, skip: false },
            Feel::Smooth => preset(10, 6),
            Feel::Arcade => preset(16, 8),
            Feel::Custom => Shaping {
                response: self.steer,
                smooth: self.smooth,
                turn: self.turn.min(MAX_RATE),
                back: self.back.min(MAX_RATE),
                skip: true,
            },
        }
    }

    /// This tuning with the steering feel set aside (the quick A/B toggle)
    /// or as it is.
    pub fn with_feel_bypassed(mut self, bypass: bool) -> Tuning {
        if bypass {
            self.feel = Feel::Direct;
        }
        self
    }
}

/// The steering position one frame on: it moves toward `target` by at most
/// `1 / turn` of the travel when that is further from centre and `1 / back`
/// when it is nearer (0 frames: no limit), and a move smaller than that
/// goes straight through, so small corrections are not delayed. Across the
/// centre the way back is spent first.
pub fn slew(pos: f32, target: f32, turn: u8, back: u8) -> f32 {
    if turn == 0 && back == 0 {
        return target;
    }
    let step = |frames: u8| if frames == 0 { f32::INFINITY } else { 1.0 / frames as f32 };
    let (turn, back) = (step(turn), step(back));
    if pos == 0.0 || target == 0.0 || pos * target > 0.0 {
        let rate = if target.abs() > pos.abs() { turn } else { back };
        return if (target - pos).abs() <= rate { target } else { pos + rate.copysign(target - pos) };
    }
    // The other side: back to centre first, then what is left of the frame turning in.
    if pos.abs() > back {
        return pos - back.copysign(pos);
    }
    let spare = if back.is_finite() { 1.0 - pos.abs() / back } else { 1.0 };
    let room = if turn.is_finite() { turn * spare } else { f32::INFINITY };
    target.abs().min(room).copysign(target)
}

/// The filter's parameters (the paper's names), for the level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Cutoff in Hz while the stick is still: lower smooths more.
    pub min_cutoff: f32,
    /// How much the cutoff rises with speed (Hz per unit a second): higher
    /// lags less on a fast move.
    pub beta: f32,
    /// Cutoff in Hz of the speed estimate.
    pub d_cutoff: f32,
}

impl Smoothing {
    pub const ALL: [Smoothing; 4] = [Smoothing::Off, Smoothing::Light, Smoothing::Medium, Smoothing::Strong];

    pub fn name(self) -> &'static str {
        match self {
            Smoothing::Off => "off",
            Smoothing::Light => "light",
            Smoothing::Medium => "medium",
            Smoothing::Strong => "strong",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Smoothing::Off => "Off",
            Smoothing::Light => "Light",
            Smoothing::Medium => "Medium",
            Smoothing::Strong => "Strong",
        }
    }

    pub fn parse(s: &str) -> Option<Smoothing> {
        Smoothing::ALL.into_iter().find(|c| c.name() == s)
    }

    /// The parameters, chosen from the synthetic signal in the tests below
    /// (`levels_on_a_synthetic_stick`; numbers in docs/play.md): the jitter
    /// left while holding and the frames of lag on a flick at each level.
    pub fn params(self) -> Option<Params> {
        let p = |min_cutoff, beta| Some(Params { min_cutoff, beta, d_cutoff: 1.0 });
        match self {
            Smoothing::Off => None,
            Smoothing::Light => p(1.5, 2.0),
            Smoothing::Medium => p(1.0, 1.0),
            Smoothing::Strong => p(0.5, 0.5),
        }
    }
}

/// The smoothing factor of a low-pass with cutoff `fc` Hz at one step.
fn alpha(fc: f32) -> f32 {
    let tau = 1.0 / (2.0 * std::f32::consts::PI * fc);
    1.0 / (1.0 + tau / DT)
}

/// One signal's filter.
#[derive(Clone, Copy, Debug, Default)]
pub struct OneEuro {
    /// The last smoothed value and speed; None before the first step.
    last: Option<(f32, f32)>,
}

impl OneEuro {
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// Let go of the signal: at rest, no speed.
    pub fn rest(&mut self) {
        self.last = Some((0.0, 0.0));
    }

    /// The smoothed `x` after one more frame. The first reading after a
    /// reset passes through.
    pub fn step(&mut self, x: f32, p: Params) -> f32 {
        let Some((prev, dx_prev)) = self.last else {
            self.last = Some((x, 0.0));
            return x;
        };
        let dx = dx_prev + alpha(p.d_cutoff) * ((x - prev) / DT - dx_prev);
        let fc = p.min_cutoff + p.beta * dx.abs();
        let out = prev + alpha(fc) * (x - prev);
        self.last = Some((out, dx));
        out
    }
}

/// One steering axis through a feel: its filter, and where the rate limit
/// has the steering. The Model 3 player steps one for each wheel on a
/// stick; [`SteerFilter`] holds one for each stick axis of a pad.
#[derive(Clone, Copy, Debug, Default)]
pub struct SteerAxis {
    euro: OneEuro,
    pos: f32,
}

impl SteerAxis {
    pub fn reset(&mut self) {
        *self = SteerAxis::default();
    }

    /// One frame of the stick at `raw` (-1 to 1, before any tuning) through
    /// `shaping`: the response, the smoothing, then the rates.
    pub fn step(&mut self, raw: f32, shaping: &Shaping) -> f32 {
        let tuned = shaping.response.apply(raw);
        let smoothed = match shaping.smooth.params() {
            Some(p) => self.euro.step(tuned, p),
            None => {
                self.euro.reset();
                tuned
            }
        };
        // A stick let go into the dead zone: the filter's tail is not
        // movement, and with the game's dead band skipped it would show
        // (a few steps for a dozen frames); it is at rest under this.
        let smoothed = if shaping.skip && tuned == 0.0 && smoothed.abs() < REST_SNAP {
            self.euro.rest();
            0.0
        } else {
            smoothed
        };
        self.pos = slew(self.pos, smoothed, shaping.turn, shaping.back);
        self.pos
    }
}

/// The filters of one player's stick axes (the four sticks', in
/// `PadAxis::ALL` order of the stick ones).
#[derive(Clone, Copy, Debug, Default)]
pub struct SteerFilter {
    axes: [SteerAxis; 4],
}

/// The stick axes a filter holds.
const STICKS: [PadAxis; 4] = [PadAxis::LeftStickX, PadAxis::LeftStickY, PadAxis::RightStickX, PadAxis::RightStickY];

impl SteerFilter {
    pub fn reset(&mut self) {
        *self = SteerFilter::default();
    }

    /// One frame: each stick axis of `raw` (a pad's readings in
    /// `PadAxis::ALL` order) through the steering tuning, then the
    /// smoothing. `None` for a pad that isn't there lets go of the state.
    /// Returns the smoothed readings in `PadAxis::ALL` order (non-stick
    /// slots 0).
    pub fn step(&mut self, raw: Option<&[f32; 8]>, tuning: Tuning) -> [f32; 8] {
        let mut out = [0.0; 8];
        let Some(raw) = raw else {
            self.reset();
            return out;
        };
        let shaping = tuning.shaping();
        for (i, a) in PadAxis::ALL.into_iter().enumerate() {
            let Some(k) = STICKS.iter().position(|s| *s == a) else { continue };
            out[i] = self.axes[k].step(raw[i], &shaping);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deterministic noise in -1 to 1.
    struct Noise(u32);
    impl Noise {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(1103515245).wrapping_add(12345) & 0x7fff_ffff;
            self.0 as f32 / 0x7fff_ffff as f32 * 2.0 - 1.0
        }
    }

    const NOISE: f32 = 0.03;

    fn sd(v: &[f32]) -> f32 {
        let m = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt()
    }

    fn first_at(v: &[f32], level: f32) -> usize {
        v.iter().position(|x| *x >= level).unwrap()
    }

    /// What one level does to the three synthetic signals: the jitter left
    /// holding (standard deviation), the frames from the start of a flick to
    /// 90% (`raw` for the unfiltered stick), and the mean and spread of the
    /// error on a slow sweep.
    struct Result {
        hold: f32,
        flick: usize,
        sweep_bias: f32,
        sweep_sd: f32,
    }

    fn run(level: Smoothing) -> Result {
        let go = |sig: &[f32]| -> Vec<f32> {
            let (mut f, mut out) = (OneEuro::default(), Vec::new());
            for x in sig {
                out.push(match level.params() {
                    Some(p) => f.step(*x, p),
                    None => *x,
                });
            }
            out
        };
        let mut n = Noise(12345);
        // Holding at 0.5 for 10 s with 3% noise (the first 2 s settle).
        let hold: Vec<f32> = (0..600).map(|_| 0.5 + NOISE * n.next()).collect();
        let hold = sd(&go(&hold)[120..]);
        // A flick: still at 0 for a second, then to full in 4 frames.
        let mut n = Noise(12345);
        let flick: Vec<f32> = (0..240)
            .map(|i| {
                let t = i - 60;
                let base = if t < 0 { 0.0 } else { ((t + 1) as f32 / 4.0).min(1.0) };
                (base + NOISE * n.next()).clamp(-1.0, 1.0)
            })
            .collect();
        let flick = first_at(&go(&flick)[60..], 0.9);
        // A slow sweep from 0 to full over 5 s.
        let mut n = Noise(12345);
        let sweep: Vec<f32> = (0..300).map(|i| i as f32 / 299.0 + NOISE * n.next()).collect();
        let err: Vec<f32> = go(&sweep).iter().enumerate().map(|(i, o)| o - i as f32 / 299.0).skip(30).collect();
        Result { hold, flick, sweep_bias: err.iter().sum::<f32>() / err.len() as f32, sweep_sd: sd(&err) }
    }

    /// The table in docs/play.md and why the levels are what they are. Run
    /// with `--nocapture` to print it.
    #[test]
    fn levels_on_a_synthetic_stick() {
        let off = run(Smoothing::Off);
        let mut table = String::from(
            "level   min_cutoff  beta  d_cutoff  hold_sd  jitter_cut  flick_frames  extra_lag  sweep_bias  sweep_sd\n",
        );
        for l in Smoothing::ALL {
            let r = run(l);
            let (mc, b, dc) = l.params().map_or((0.0, 0.0, 0.0), |p| (p.min_cutoff, p.beta, p.d_cutoff));
            table += &format!(
                "{:<7} {:>10.2} {:>5.2} {:>9.2} {:>8.4} {:>10.0}% {:>13} {:>10} {:>11.4} {:>9.4}\n",
                l.label(),
                mc,
                b,
                dc,
                r.hold,
                (1.0 - r.hold / off.hold) * 100.0,
                r.flick,
                r.flick - off.flick,
                r.sweep_bias,
                r.sweep_sd
            );
        }
        println!("{table}");
        if let Ok(path) = std::env::var("STEER_TABLE") {
            std::fs::write(path, &table).unwrap();
        }
        // Light: at least half the jitter gone, at most a frame of lag.
        let light = run(Smoothing::Light);
        assert!(light.hold < off.hold * 0.5, "{} vs {}", light.hold, off.hold);
        assert!(light.flick - off.flick <= 1);
        // Each level smooths more and lags no less than the one before.
        let all: Vec<Result> = Smoothing::ALL.into_iter().map(run).collect();
        for w in all.windows(2) {
            assert!(w[1].hold < w[0].hold);
            assert!(w[1].flick >= w[0].flick);
        }
        // Medium and Strong still follow a flick within a few frames.
        assert!(all[3].flick - off.flick <= 3);
    }

    #[test]
    fn steady_input_passes_through() {
        for l in Smoothing::ALL {
            let Some(p) = l.params() else { continue };
            let mut f = OneEuro::default();
            let out = (0..300).map(|_| f.step(0.6, p)).last().unwrap();
            assert!((out - 0.6).abs() < 1e-5, "{l:?}: {out}");
            // The first reading after a reset is itself.
            f.reset();
            assert_eq!(f.step(-0.4, p), -0.4);
        }
    }

    #[test]
    fn noise_is_reduced_and_a_step_follows() {
        let p = Smoothing::Light.params().unwrap();
        let mut n = Noise(7);
        let mut f = OneEuro::default();
        let raw: Vec<f32> = (0..400).map(|_| 0.4 + 0.025 * n.next()).collect();
        let out: Vec<f32> = raw.iter().map(|x| f.step(*x, p)).collect();
        assert!(sd(&out[100..]) < sd(&raw[100..]) * 0.5);
        // A jump from 0 to full in one frame is at 90% within 3.
        let mut f = OneEuro::default();
        (0..60).for_each(|_| {
            f.step(0.0, p);
        });
        let frames = (1..).find(|_| f.step(1.0, p) >= 0.9).unwrap();
        assert!(frames <= 3, "{frames}");
    }

    #[test]
    fn same_inputs_same_outputs() {
        let run = || {
            let mut n = Noise(99);
            let mut f = SteerFilter::default();
            let t = Tuning::default();
            (0..120)
                .map(|_| {
                    let mut raw = [0.0; 8];
                    raw[1] = 0.5 + 0.03 * n.next();
                    f.step(Some(&raw), t)[1].to_bits()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn off_is_the_tuned_value_and_no_pad_resets() {
        let mut t = Tuning { feel: Feel::Direct, smooth: Smoothing::Off, ..Tuning::default() };
        let mut f = SteerFilter::default();
        let mut raw = [0.0; 8];
        raw[1] = 0.7;
        assert_eq!(f.step(Some(&raw), t)[1], t.steer.apply(0.7));
        t.smooth = Smoothing::Strong;
        f.step(Some(&raw), t);
        f.step(None, t);
        // After the reset the first reading passes through, however strong.
        raw[1] = -0.9;
        assert_eq!(f.step(Some(&raw), t)[1], t.steer.apply(-0.9));
    }

    #[test]
    fn slew_passes_small_moves_and_limits_big_ones() {
        // Under a step (1/10 out, 1/6 back): straight through.
        assert_eq!(slew(0.0, 0.08, 10, 6), 0.08);
        assert_eq!(slew(0.5, 0.45, 10, 6), 0.45);
        // Over it: one step.
        assert!((slew(0.0, 1.0, 10, 6) - 0.1).abs() < 1e-6);
        assert!((slew(1.0, 0.0, 10, 6) - (1.0 - 1.0 / 6.0)).abs() < 1e-6);
        assert!((slew(-0.2, -1.0, 10, 6) + 0.3).abs() < 1e-6);
        // Full lock in 10 frames, back in 6.
        let (mut p, mut n) = (0.0, 0);
        while p < 1.0 {
            p = slew(p, 1.0, 10, 6);
            n += 1;
        }
        assert_eq!(n, 10);
        n = 0;
        while p > 0.0 {
            p = slew(p, 0.0, 10, 6);
            n += 1;
        }
        assert_eq!(n, 6);
        // Across the centre: the way back first, then turning in with what is left.
        let p = slew(0.1, -1.0, 10, 6);
        assert!(p < 0.0 && p > -0.1, "{p}");
        assert!((slew(0.5, -1.0, 10, 6) - (0.5 - 1.0 / 6.0)).abs() < 1e-6);
        // No limit is the target, exactly; one rate off limits only the other way.
        assert_eq!(slew(0.123, -0.777, 0, 0), -0.777);
        assert_eq!(slew(0.2, 1.0, 0, 6), 1.0);
        assert!((slew(1.0, 0.0, 0, 6) - (1.0 - 1.0 / 6.0)).abs() < 1e-6);
    }

    /// Direct is how steering always read: the response and the filter, no
    /// rate and no skip.
    #[test]
    fn direct_is_the_old_chain() {
        assert_eq!(Tuning::default().feel, Feel::Smooth);
        let t = Tuning { feel: Feel::Direct, ..Tuning::default() };
        let s = t.shaping();
        assert_eq!((s.response, s.smooth, s.turn, s.back, s.skip), (t.steer, t.smooth, 0, 0, false));
        let mut n = Noise(5);
        let (mut f, mut g) = (SteerFilter::default(), (OneEuro::default(), 0));
        let p = t.smooth.params().unwrap();
        for _ in 0..200 {
            let mut raw = [0.0; 8];
            raw[1] = (n.next() * 0.9).clamp(-1.0, 1.0);
            let old = g.0.step(t.steer.apply(raw[1]), p);
            g.1 += 1;
            assert_eq!(f.step(Some(&raw), t)[1].to_bits(), old.to_bits());
        }
        // The toggle sets the feel aside.
        let a = Tuning { feel: Feel::Smooth, ..t };
        assert_eq!(a.with_feel_bypassed(true).feel, Feel::Direct);
        assert_eq!(a.with_feel_bypassed(false).feel, Feel::Smooth);
    }

    /// The game's steering for a wheel byte: Daytona's own dead zone of 5,
    /// then one step to 75 at full lock (docs/games/daytona.md).
    fn steering_of(byte: u8) -> f32 {
        let d = byte as i32 - 128;
        if d.abs() <= 5 {
            0.0
        } else {
            ((d.abs() - 5).min(75) as f32 / 75.0).copysign(d as f32)
        }
    }

    /// A trace of the left stick's x through a feel and Daytona's wheel:
    /// what the game's steering is each frame.
    fn through(feel: Feel, x: &[f32]) -> Vec<f32> {
        let wheel = romset::games::DAYTONA.controls.analogs.iter().find(|a| a.steering).unwrap();
        let t = Tuning { feel, ..Tuning::default() };
        let skip = t.shaping().skip;
        let mut f = SteerFilter::default();
        x.iter()
            .map(|v| {
                let mut raw = [0.0; 8];
                raw[1] = *v;
                let d = f.step(Some(&raw), t)[1];
                steering_of(if skip { wheel.value_past_dead(d) } else { wheel.value(d) })
            })
            .collect()
    }

    fn frames_to(v: &[f32], from: usize, level: f32) -> Option<usize> {
        v[from..].iter().position(|x| x.abs() >= level)
    }

    /// What each feel does to synthetic stick traces at 60 Hz, as the game's
    /// steering (Daytona's wheel, past its own dead zone). Run with
    /// `make steer-feel` to print the table (docs/play.md, "Steering feel").
    #[test]
    fn feel_on_synthetic_sticks() {
        // A flick to full in 3 frames after half a second, held, then let go in 3.
        let ramp = |a: f32, b: f32, n: usize| (1..=n).map(move |i| a + (b - a) * i as f32 / n as f32);
        let mut flick = vec![0.0; 30];
        flick.extend(ramp(0.0, 1.0, 3));
        flick.extend(vec![1.0; 60]);
        let release_at = flick.len();
        flick.extend(ramp(1.0, 0.0, 3));
        flick.extend(vec![0.0; 60]);
        // Slalom: left and right at 1 Hz, 80% of the stick.
        let slalom: Vec<f32> = (0..240).map(|i| 0.8 * (i as f32 / 60.0 * std::f32::consts::TAU).sin()).collect();
        // Nudges: 10% right for 25 frames, back, 10% left, back.
        let mut nudge = vec![0.0; 20];
        for s in [0.1, 0.0, -0.1, 0.0] {
            nudge.extend(vec![s; 25]);
        }
        // Hold at 50% with 3% noise.
        let mut n = Noise(12345);
        let hold: Vec<f32> = (0..600).map(|_| 0.5 + NOISE * n.next()).collect();
        let mut table = String::from(
            "feel     t90  to_centre  overshoot  max_step  dead_band  nudge10  nudge_lag  slalom_peak  slalom_lag  hold_sd\n         fr   fr         %lock      %lock/fr  %stick     %lock    fr         %lock        fr          %lock\n",
        );
        let mut rows = Vec::new();
        for feel in [Feel::Direct, Feel::Smooth, Feel::Arcade] {
            let f = through(feel, &flick);
            let t90 = frames_to(&f, 30, 0.9).unwrap();
            let centre = f[release_at..].iter().position(|x| *x == 0.0).unwrap();
            let overshoot = (f.iter().fold(0.0f32, |m, x| m.max(x.abs())) - 1.0).max(0.0);
            let max_step = f.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            // The smallest stick deflection the game steers for: a slow sweep, filter at rest.
            let sweep: Vec<f32> = (0..1000).map(|i| i as f32 / 999.0).collect();
            let dead = through(feel, &sweep).iter().position(|x| *x > 0.0).map_or(100.0, |i| i as f32 / 9.99);
            let ng = through(feel, &nudge);
            let level = ng[20 + 24];
            let lag = if level > 0.0 { frames_to(&ng, 20, level * 0.9).map(|v| v as f32) } else { None };
            let sl = through(feel, &slalom);
            let (peak, at) =
                sl[60..120].iter().enumerate().fold((0.0f32, 0), |m, (i, x)| if *x > m.0 { (*x, i) } else { m });
            let in_at =
                slalom[60..120].iter().enumerate().fold((0.0f32, 0), |m, (i, x)| if *x > m.0 { (*x, i) } else { m }).1;
            let h = through(feel, &hold);
            let hold_sd = sd(&h[120..]);
            table += &format!(
                "{:<8} {:>3} {:>9} {:>10.1} {:>9.1} {:>10.1} {:>8.1} {:>10} {:>12.0} {:>11} {:>8.2}\n",
                feel.label(),
                t90,
                centre,
                overshoot * 100.0,
                max_step * 100.0,
                dead,
                level * 100.0,
                lag.map_or("-".to_string(), |l| format!("{l:.0}")),
                peak * 100.0,
                at as i32 - in_at as i32,
                hold_sd * 100.0
            );
            rows.push((t90, centre, max_step, dead, level, lag, peak, at as i32 - in_at as i32));
        }
        println!("{table}");
        if let Ok(path) = std::env::var("STEER_FEEL_TABLE") {
            std::fs::write(path, &table).unwrap();
        }
        let [d, s, a] = [&rows[0], &rows[1], &rows[2]];
        // Direct reaches full lock in a few frames and sits behind a wide dead band.
        assert!(d.0 <= 6 && d.3 > 15.0, "{d:?}");
        // Smooth: 10 frames to lock, 6 back (within filter lag), the dead band about the dead zone's.
        assert!((9..=12).contains(&s.0) && s.1 <= 8, "{s:?}");
        assert!(s.3 <= 7.5 && s.3 < d.3 / 2.0, "{s:?}");
        // Arcade is slower than Smooth, both smaller steps than Direct.
        assert!(a.0 > s.0 && a.1 > s.1 && a.2 < s.2 && s.2 < d.2, "{rows:?}");
        // A 10% nudge: nothing in Direct (inside the game's dead band), a
        // response in the others. Their lag is the smoothing filter's (Light
        // trails a slow small move by several frames); the rate adds none.
        assert!(d.4 == 0.0 && s.4 > 0.0 && a.4 > 0.0);
        assert_eq!(s.5, a.5);
        assert!(s.5.unwrap() <= 8.0, "{rows:?}");
        // The slalom still reaches most of its width; the rate costs little phase.
        assert!(s.6 > 0.6 && a.6 > 0.4, "{rows:?}");
    }
}
