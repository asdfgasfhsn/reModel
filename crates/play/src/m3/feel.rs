//! How the Model 3 player's dials follow the hands on them: the Model 2
//! player's tuning (`crate::controls::Tuning`, the Steering and pedals
//! page) and steering feel (`crate::steer`), with the same meaning.
//!
//! The window says what each control is held at ([`Held`]): by the keys,
//! the mouse and the pad's buttons (`digital`), and by a pad's stick or
//! trigger (`analog`, raw, and which it is). The board model's thread
//! turns that into each control's amount once a frame ([`Hands::step`]),
//! as the Model 2 player steps its steering filter once an emulated frame:
//!
//! - A wheel that steers ([`steers`]: the driving games' `wheel`) on a
//!   stick goes through the steering feel: the steering response, the
//!   smoothing and the turn-in and return rates (`steer::SteerAxis`). The
//!   game's own dead band is not known for any Model 3 game, so the
//!   feels' skip over it does nothing here.
//! - Any other dial on a stick (`skichamp`'s, `bass`'s) takes the stick
//!   response, a pedal or a dial on a trigger the pedal response: a stick
//!   or a trigger is the player's position, never ramped.
//! - Keys and buttons turn a dial out and back by its key ramp
//!   (`romset::KeyRamp`, the manifest's: `model3_controls::KEY_RAMP`, a
//!   hand on a wheel), stepped as the Model 2 player steps its manifests'
//!   (`daytona`'s wheel). Their amount and a stick's add up for a wheel;
//!   for a pedal the larger counts.
//! - A gun's aim is where it points at once, whatever points it.
//! - A named device's axis (a wheel, a pedal: `crate::joy`) is where it
//!   is, as on Model 2: past its calibration and the wheel tuning when it
//!   is read (`Joy::axis`), never the steering feel, a stick's.
//!
//! A run with a `--keys` script leaves the dials to the script, so none of
//! this changes a scripted run.

use super::lever::{self, Lever};
use crate::controls::Tuning;
use crate::steer::SteerAxis;
use model3::controls::{Control, Kind};
use romset::KeyRamp;

/// What a pad's analog input on a dial is, or a named device's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum From {
    #[default]
    None,
    Stick,
    Trigger,
    /// A named device's axis, its tuning already had.
    Device,
}

/// A pad's analog input on a dial: its raw reading (a stick's -1 to 1, the
/// binding's way round; a trigger's 0 to 1, or less than 0 for the
/// other way of a wheel) and which.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Analog {
    pub v: f32,
    pub from: From,
}

/// What the window holds of each control (by the game's controls' order),
/// for the board model's thread.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub digital: Vec<f32>,
    /// A pad's presses let go before the board model read them (a tap
    /// shorter than a frame, `padhub`): read as held once, by the board
    /// model's next read (`take_taps`), where `digital` holds nothing.
    /// The board model runs on its own thread, so the window cannot know
    /// when the game reads, as the Model 2 player does (it reads its
    /// game's inputs itself, `controls::Taps`): the read spends them here.
    pub tapped: Vec<f32>,
    pub analog: Vec<Analog>,
    /// The player's tuning for the game, the steering feel set aside while
    /// F6 has it so.
    pub tuning: Tuning,
    /// A stick moves a lever's sight, which stays (`stick_aim`: else it
    /// points), and where the mouse last was, as shares of the board's
    /// picture (`super::lever`).
    pub stick_moves: bool,
    pub mouse: Option<[f32; 2]>,
}

impl Held {
    pub fn new(n: usize) -> Held {
        Held {
            digital: vec![0.0; n],
            tapped: vec![0.0; n],
            analog: vec![Analog::default(); n],
            tuning: Tuning::default(),
            stick_moves: false,
            mouse: None,
        }
    }

    /// Nothing held (a network game's menu open: its game runs on with the
    /// controls let go).
    pub fn release(&mut self) {
        self.digital.fill(0.0);
        self.tapped.fill(0.0);
        self.analog.fill(Analog::default());
    }

    /// The board model's read: what is held, the taps held over with it;
    /// the taps are spent.
    pub fn take_taps(&mut self) -> Held {
        let mut read = self.clone();
        for (d, t) in read.digital.iter_mut().zip(std::mem::take(&mut self.tapped)) {
            if *d == 0.0 {
                *d = t;
            }
        }
        self.tapped = vec![0.0; read.digital.len()];
        read.tapped = Vec::new();
        read
    }
}

/// Whether `c` steers: a driving game's wheel (Model 2's manifests mark
/// such an input `steering`). Other dials on a wheel's kind (a ski
/// cabinet's, a fishing rod's) are sticks that aim.
pub fn steers(c: &Control) -> bool {
    matches!(c.kind, Kind::Wheel(..)) && c.name == "wheel"
}

/// The board model's side: each dial's key ramp and where the keys have
/// it, and the steering feel of each wheel.
#[derive(Clone, Debug, Default)]
pub struct Hands {
    ramp: Vec<f32>,
    ramps: Vec<Option<KeyRamp>>,
    steer: Vec<SteerAxis>,
    /// A lever that aims a sight.
    lever: Option<Lever>,
}

impl Hands {
    /// With each control's key ramp (by the controls' order; None: the
    /// keys put it where they hold it at once).
    pub fn new(ramps: Vec<Option<KeyRamp>>) -> Hands {
        let n = ramps.len();
        Hands { ramp: vec![0.0; n], ramps, steer: vec![SteerAxis::default(); n], lever: None }
    }

    /// Set `set`'s, whose board has `controls`: the key ramps its
    /// manifest gives (`binds::Layout::key_ramps`).
    pub fn of(set: &str, controls: &[Control]) -> Hands {
        let hands = Hands::new(super::binds::Layout::of_set(set, controls).key_ramps(controls));
        Hands { lever: Lever::of(set, controls), ..hands }
    }

    /// Before a frame, what the game has its lever do (`super::lever`),
    /// `ram` a byte of the board's RAM.
    pub fn read(&mut self, ram: impl Fn(u32) -> Option<u8>) -> lever::Use {
        self.lever.as_mut().map(|l| l.read(ram)).unwrap_or_default()
    }

    #[cfg(test)]
    pub fn lever(&self) -> Option<&Lever> {
        self.lever.as_ref()
    }

    /// One frame: the amount each of `controls` is held at
    /// (`model3::controls::set`'s), from what the window holds.
    pub fn step(&mut self, controls: &[Control], held: &Held) -> Vec<f32> {
        let shaping = held.tuning.shaping();
        let n = controls.len();
        self.ramp.resize(n, 0.0);
        self.ramps.resize(n, None);
        self.steer.resize(n, SteerAxis::default());
        let mut out = vec![0.0; n];
        for (k, c) in controls.iter().enumerate() {
            let digital = held.digital.get(k).copied().unwrap_or(0.0);
            let analog = held.analog.get(k).copied().unwrap_or_default();
            out[k] = match c.kind {
                Kind::Switch(..) => digital,
                Kind::Aim(..) => (digital + analog.v).clamp(-1.0, 1.0),
                Kind::Wheel(..) | Kind::Pedal(..) => {
                    let ramp = &mut self.ramp[k];
                    let keys = match self.ramps[k] {
                        Some(r) => r.step(ramp, digital),
                        None => digital,
                    };
                    let pad = match analog.from {
                        From::Stick if steers(c) => self.steer[k].step(analog.v, &shaping),
                        From::Stick => held.tuning.stick.apply(analog.v),
                        From::Trigger => held.tuning.pedal.apply(analog.v),
                        From::Device => analog.v,
                        From::None => 0.0,
                    };
                    if analog.from != From::Stick || !steers(c) {
                        self.steer[k].reset();
                    }
                    match c.kind {
                        Kind::Pedal(..) => keys.max(pad).clamp(0.0, 1.0),
                        _ => (keys + pad).clamp(-1.0, 1.0),
                    }
                }
            };
        }
        if let Some(lever) = &mut self.lever {
            lever.step(held, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    /// A tap is read once by the board model, where nothing holds the
    /// control, and is spent by that read.
    #[test]
    fn a_tap_is_held_for_the_board_models_next_read_only() {
        let mut held = Held::new(2);
        held.tapped[0] = 1.0;
        held.digital[1] = 0.5;
        held.tapped[1] = 1.0;
        let read = held.take_taps();
        assert_eq!(read.digital, [1.0, 0.5], "a control held reads as held");
        assert_eq!(held.take_taps().digital, [0.0, 0.5], "spent");
    }

    use super::*;
    use crate::steer::Feel;

    fn daytona() -> Vec<Control> {
        model3::controls::of("daytona2")
    }

    fn at(controls: &[Control], name: &str) -> usize {
        controls.iter().position(|c| c.name == name).unwrap()
    }

    /// Only the driving games' wheel steers.
    #[test]
    fn the_wheel_steers_and_other_dials_do_not() {
        for set in ["daytona2", "srally2", "scud", "harley", "lemans24", "eca", "ecap"] {
            let c = model3::controls::of(set);
            assert_eq!(c.iter().filter(|c| steers(c)).count(), 1, "{set}");
        }
        for set in ["skichamp", "vf3a", "lostwsga"] {
            assert!(!model3::controls::of(set).iter().any(steers), "{set}");
        }
    }

    /// The keys turn the wheel out over the manifest's key ramp (8
    /// frames) and back the same, whatever the feel: the feel is the
    /// sticks'. A pedal's keys press it in the same; a switch is held at
    /// once.
    #[test]
    fn keys_ramp_as_the_manifest_says() {
        let c = daytona();
        let (w, a) = (at(&c, "wheel"), at(&c, "accelerator"));
        assert_eq!(romset::games::model3_controls::KEY_RAMP, KeyRamp { attack: 8, release: 8 });
        for feel in Feel::ALL {
            let mut hands = Hands::of("daytona2", &c);
            let mut held = Held::new(c.len());
            held.tuning.feel = feel;
            held.digital[w] = 1.0;
            held.digital[a] = 1.0;
            let out: Vec<Vec<f32>> = (0..10).map(|_| hands.step(&c, &held)).collect();
            for k in [w, a] {
                let o: Vec<f32> = out.iter().map(|f| f[k]).collect();
                assert!((o[0] - 0.125).abs() < 1e-6 && (o[6] - 0.875).abs() < 1e-5 && o[7] == 1.0, "{o:?}");
            }
            held.digital[w] = 0.0;
            assert!((hands.step(&c, &held)[w] - 0.875).abs() < 1e-5);
        }
        let v = at(&c, "view1");
        let mut held = Held::new(c.len());
        held.digital[v] = 1.0;
        assert_eq!(Hands::of("daytona2", &c).step(&c, &held)[v], 1.0);
    }

    /// A stick on the wheel goes through the steering feel, as the Model 2
    /// player's `SteerFilter` takes it (the same numbers): Direct with no
    /// smoothing is the steering response alone, Smooth eases a flick in
    /// over its frames.
    #[test]
    fn a_stick_on_the_wheel_has_the_feel() {
        let c = daytona();
        let w = at(&c, "wheel");
        let mut held = Held::new(c.len());
        held.analog[w] = Analog { v: 1.0, from: From::Stick };
        // Direct, no smoothing: the response (Fine, 8% dead), at once.
        held.tuning.feel = Feel::Direct;
        held.tuning.smooth = crate::steer::Smoothing::Off;
        let mut hands = Hands::of("daytona2", &c);
        assert_eq!(hands.step(&c, &held)[w], 1.0);
        held.analog[w].v = -0.5;
        let want = Tuning::default().steer.apply(-0.5);
        assert!((hands.step(&c, &held)[w] - want).abs() < 1e-6);
        // Smooth: full lock in its frames, no sooner; the same as Model 2's.
        let mut held = Held::new(c.len());
        held.analog[w] = Analog { v: 1.0, from: From::Stick };
        let mut hands = Hands::of("daytona2", &c);
        let mut m2 = crate::steer::SteerFilter::default();
        let x = romset::PadAxis::ALL.iter().position(|a| *a == romset::PadAxis::LeftStickX).unwrap();
        let mut raw = [0.0; 8];
        raw[x] = 1.0;
        let turn = held.tuning.shaping().turn as usize;
        for i in 0..turn + 4 {
            let got = hands.step(&c, &held)[w];
            assert_eq!(got, m2.step(Some(&raw), held.tuning)[x], "frame {i}");
            if i + 1 < turn {
                assert!(got < 1.0, "frame {i}: {got}");
            }
        }
        assert_eq!(hands.step(&c, &held)[w], 1.0);
    }

    /// A trigger on a pedal is where it is pressed, through the pedal
    /// response; keys on it ramp; the larger counts.
    #[test]
    fn pedals_take_the_trigger_at_once() {
        let c = daytona();
        let a = at(&c, "accelerator");
        let mut hands = Hands::of("daytona2", &c);
        let mut held = Held::new(c.len());
        held.analog[a] = Analog { v: 0.7, from: From::Trigger };
        assert!((hands.step(&c, &held)[a] - 0.7).abs() < 1e-6);
        held.tuning.pedal.dead = 10;
        let want = held.tuning.pedal.apply(0.7);
        assert!((hands.step(&c, &held)[a] - want).abs() < 1e-6);
        held.analog[a] = Analog::default();
        held.digital[a] = 1.0;
        let first = hands.step(&c, &held)[a];
        assert!(first < 0.5, "{first}");
    }

    /// A named device's axis is where it is (its tuning had where it was
    /// read), on a wheel or a pedal, and resets the stick's feel.
    #[test]
    fn a_named_devices_axis_is_where_it_is() {
        let c = daytona();
        let (w, a) = (at(&c, "wheel"), at(&c, "accelerator"));
        let mut hands = Hands::of("daytona2", &c);
        let mut held = Held::new(c.len());
        held.analog[w] = Analog { v: -0.3, from: From::Device };
        held.analog[a] = Analog { v: 0.6, from: From::Device };
        let out = hands.step(&c, &held);
        assert!((out[w] + 0.3).abs() < 1e-6 && (out[a] - 0.6).abs() < 1e-6, "{out:?}");
    }

    /// The same hands give the same amounts: a frame's amount depends on
    /// what was held and the frames before, never the time.
    #[test]
    fn the_same_hands_give_the_same_amounts() {
        let c = daytona();
        let w = at(&c, "wheel");
        let run = || {
            let mut hands = Hands::of("daytona2", &c);
            let mut held = Held::new(c.len());
            (0..120)
                .map(|i| {
                    held.analog[w] = Analog { v: ((i as f32) * 0.1).sin(), from: From::Stick };
                    held.digital[w] = if i % 30 < 10 { 1.0 } else { 0.0 };
                    hands.step(&c, &held)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }
}
