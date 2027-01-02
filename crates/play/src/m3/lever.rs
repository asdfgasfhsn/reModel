//! A lever that aims a sight (`swtrilgy`'s, `romset::games::model3::
//! LeverSight`), worked as a gun is: a pad's stick, its d-pad or the arrows
//! move the sight and it stays where they leave it, or the stick points it
//! (`stick_aim`), and the mouse puts it where it is. The game moves the
//! sight with the lever as it stands, so a stick straight on the lever
//! throws the sight back to the middle as it is let go.
//!
//! Only while the game aims with it: in a menu or a duel, where the lever is
//! thrown one way or another, a stick is the lever ([`super::feel`]). A flight
//! stick set up as one (`feel::From::Device`) always is.

use super::feel::{From, Held};
use model3::controls::Control;
use romset::games::model3::LeverSight;

/// The board's picture, points.
const PICTURE: [f32; 2] = [496.0, 384.0];
/// How far a stick pushed all the way moves the sight in a frame, points:
/// the whole picture in about a second, as a gun's (`StickCursor`).
const SPEED: f32 = 9.5;

/// What the game has the lever do now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Use {
    #[default]
    Menu,
    Aim,
    Duel,
}

#[derive(Clone, Debug)]
pub struct Lever {
    sight: &'static LeverSight,
    /// The lever's two controls, across and down.
    at: [usize; 2],
    usage: Use,
    /// Where the sight is, the board's points.
    sight_at: [f32; 2],
    /// The mouse had it last, and its place then.
    mouse: bool,
    seen: Option<[f32; 2]>,
}

impl Lever {
    /// `set`'s, whose board has `controls`.
    pub fn of(set: &str, controls: &[Control]) -> Option<Lever> {
        let sight = romset::games::model3::lever_sight(set)?;
        let at = |name| controls.iter().position(|c| c.name == name);
        let at = [at("stickx")?, at("sticky")?];
        Some(Lever { sight, at, usage: Use::Menu, sight_at: middle(sight), mouse: false, seen: None })
    }

    /// Read from the board what the lever is for, `ram` a byte of its RAM.
    pub fn read(&mut self, ram: impl Fn(u32) -> Option<u8>) -> Use {
        let usage = match ram(self.sight.state).map(|v| v & self.sight.bits) {
            Some(v) if v == self.sight.aims => Use::Aim,
            Some(v) if v == self.sight.duel => Use::Duel,
            _ => Use::Menu,
        };
        // A stage starts with the sight in the middle, but the mouse's is
        // where the mouse is.
        if usage != self.usage && !self.mouse {
            self.sight_at = middle(self.sight);
        }
        self.usage = usage;
        usage
    }

    /// One frame: the lever's amounts (`model3::controls::set`'s) put in
    /// `out`, where the sight is aimed; else `out`, the controls' own, is
    /// left as it is.
    pub fn step(&mut self, held: &Held, out: &mut [f32]) {
        if held.mouse != self.seen {
            self.seen = held.mouse;
            self.mouse = held.mouse.is_some();
        }
        let analog = self.at.map(|k| held.analog.get(k).copied().unwrap_or_default());
        if self.usage == Use::Menu || analog.iter().any(|a| a.from == From::Device) {
            return;
        }
        let keys = self.at.map(|k| held.digital.get(k).copied().unwrap_or(0.0));
        let push = round(analog.map(|a| a.v), |v| held.tuning.stick.apply(v));
        let pushed = push != [0.0; 2] || keys != [0.0; 2];
        if pushed {
            self.mouse = false;
        }
        let ends = [self.sight.across, self.sight.down].map(|t| (t[0].1, t[t.len() - 1].1));
        if let (true, Some(at)) = (self.mouse, held.mouse) {
            self.sight_at = [0, 1].map(|i| (at[i] * PICTURE[i]).clamp(ends[i].0, ends[i].1));
        } else if self.usage == Use::Duel {
            return;
        } else if held.stick_moves {
            // Slower than the push near the middle, for a small correction.
            let fine = round(push, |v| v * v.sqrt());
            for i in 0..2 {
                let by = (fine[i] + keys[i]).clamp(-1.0, 1.0) * SPEED;
                self.sight_at[i] = (self.sight_at[i] + by).clamp(ends[i].0, ends[i].1);
            }
        } else {
            let middle = middle(self.sight);
            for i in 0..2 {
                let to = (push[i] + keys[i]).clamp(-1.0, 1.0);
                let end = if to < 0.0 { ends[i].0 } else { ends[i].1 };
                self.sight_at[i] = middle[i] + (end - middle[i]) * to.abs();
            }
        }
        for (i, table) in [self.sight.across, self.sight.down].into_iter().enumerate() {
            out[self.at[i]] = ((lever(table, self.sight_at[i]) - 128.0) / 127.0).clamp(-1.0, 1.0);
        }
    }
}

fn middle(s: &LeverSight) -> [f32; 2] {
    [s.across, s.down].map(middle_of)
}

/// The lever's value that puts the sight at `at`.
fn lever(table: &[(u8, f32)], at: f32) -> f32 {
    if at == middle_of(table) {
        return 128.0;
    }
    let part = table.windows(2).find(|w| w[0].1 < w[1].1 && at <= w[1].1);
    let Some(&[(v0, p0), (v1, p1)]) = part else { return f32::from(table[table.len() - 1].0) };
    let (v0, v1) = (f32::from(v0), f32::from(v1));
    v0 + (v1 - v0) * ((at - p0) / (p1 - p0)).clamp(0.0, 1.0)
}

/// Where the sight is over the part of the travel that is the middle.
fn middle_of(table: &[(u8, f32)]) -> f32 {
    table.windows(2).find(|w| w[0].1 == w[1].1).map_or(f32::NAN, |w| w[0].1)
}

/// `v`'s length through `f`, its direction kept: a dead zone of each axis on
/// its own would hold a stick moved near upright to upright.
fn round(v: [f32; 2], f: impl Fn(f32) -> f32) -> [f32; 2] {
    let long = v[0].hypot(v[1]);
    if long == 0.0 {
        return v;
    }
    let by = f(long.min(1.0)) / long;
    v.map(|v| v * by)
}

#[cfg(test)]
mod tests {
    use super::super::feel::{Analog, Hands};
    use super::*;

    struct Rig {
        controls: Vec<Control>,
        hands: Hands,
        held: Held,
        state: u8,
    }

    impl Rig {
        fn new() -> Rig {
            let controls = model3::controls::of("swtrilgy");
            let mut held = Held::new(controls.len());
            held.stick_moves = true;
            Rig { hands: Hands::of("swtrilgy", &controls), held, controls, state: 0xef }
        }

        fn k(&self, name: &str) -> usize {
            self.controls.iter().position(|c| c.name == name).unwrap()
        }

        /// The stick at `x`, `y` for `frames`: the lever's dials then.
        fn stick(&mut self, x: f32, y: f32, frames: usize) -> [u8; 2] {
            for (name, v) in [("stickx", x), ("sticky", y)] {
                let k = self.k(name);
                self.held.analog[k] = Analog { v, from: From::Stick };
            }
            let mut dials = [0; 2];
            for _ in 0..frames {
                let state = self.state;
                self.hands.read(|a| (a == 0x23b7e2).then_some(state));
                let out = self.hands.step(&self.controls, &self.held);
                let mut inputs = model3::inputs::Inputs::default();
                for (c, v) in self.controls.iter().zip(&out) {
                    model3::controls::set(&mut inputs, c, *v);
                }
                dials = [inputs.dials[1], inputs.dials[0]];
            }
            dials
        }
    }

    /// Moved, the sight stays where the stick leaves it, and its first move
    /// from the middle is past the part of the lever the game ignores.
    #[test]
    fn the_sight_stays_where_it_is_left() {
        let mut r = Rig::new();
        assert_eq!(r.stick(0.0, 0.0, 1), [128, 128]);
        let at = r.stick(1.0, 0.0, 2);
        assert!(at[0] > 133 && at[1] == 128, "{at:?}");
        let at = r.stick(1.0, 0.0, 10);
        assert_eq!(r.stick(0.0, 0.0, 30), at);
        assert_eq!(r.stick(-1.0, -1.0, 200), [1, 1], "and no further than its ends");
        // The d-pad and the arrows too.
        let k = r.k("stickx");
        r.held.digital[k] = 1.0;
        let at = r.stick(0.0, 0.0, 20);
        r.held.digital[k] = 0.0;
        assert!(at[0] > 60 && r.stick(0.0, 0.0, 30) == at);
    }

    /// The game's byte as it is from power-on, and as it is from the second
    /// start on, with the memory it kept.
    #[test]
    fn the_sight_is_aimed_on_a_first_start_and_on_later_ones() {
        let sight = romset::games::model3::lever_sight("swtrilgy").unwrap();
        let of = |v: u8| {
            let mut l = Lever { sight, at: [0, 1], usage: Use::Menu, sight_at: [0.0; 2], mouse: false, seen: None };
            l.read(|_| Some(v))
        };
        for (usage, values) in [
            (Use::Aim, &[0xef, 0x67][..]),
            (Use::Duel, &[0xcf, 0x47]),
            // (The stage select, a stage's introduction, its end, the attract mode.)
            (Use::Menu, &[0xbf, 0x37, 0xff, 0x77, 0xaf, 0x27, 0x9a, 0x12, 0x32, 0x07, 0x03, 0x00]),
        ] {
            for v in values {
                assert_eq!(of(*v), usage, "{v:#x}");
            }
        }
    }

    /// A small push is a slow one, and a push a little off upright goes a
    /// little off upright.
    #[test]
    fn a_small_push_is_slow_and_goes_its_own_way() {
        let moved = |x, y| {
            let mut r = Rig::new();
            r.stick(x, y, 10);
            let at = r.hands.lever().unwrap().sight_at;
            [at[0] - 247.5, at[1] - 191.5]
        };
        let (full, half) = (moved(0.0, 1.0), moved(0.0, 0.5));
        assert!(half[1] > 1.0 && half[1] < full[1] * 0.35, "{half:?} {full:?}");
        let off = moved(0.1, 0.9);
        assert!((off[0] / off[1] - 0.1 / 0.9).abs() < 0.01, "{off:?}");
    }

    /// Pointing, the sight is where the stick is, and in the middle with it.
    #[test]
    fn a_stick_can_point() {
        let mut r = Rig::new();
        r.held.stick_moves = false;
        assert_eq!(r.stick(1.0, 0.0, 1), [255, 128]);
        assert!((134..160).contains(&r.stick(0.3, 0.0, 1)[0]));
        assert_eq!(r.stick(0.0, 0.0, 1), [128, 128]);
    }

    /// In a menu, a scene or a duel the stick is the lever; and a stage
    /// starts in the middle again.
    #[test]
    fn a_menu_and_a_duel_have_the_lever() {
        for state in [0xbf, 0xcf, 0xaf] {
            let mut r = Rig::new();
            r.stick(1.0, 0.0, 10);
            r.state = state;
            assert_eq!(r.stick(1.0, 0.0, 1)[0], 255);
            assert_eq!(r.stick(0.0, 0.0, 1), [128, 128]);
            r.state = 0xef;
            assert_eq!(r.stick(0.0, 0.0, 1), [128, 128]);
        }
    }

    /// The mouse puts the sight under it until a stick is pushed, in a duel
    /// too; in a menu it does nothing.
    #[test]
    fn the_mouse_aims() {
        let mut r = Rig::new();
        r.held.mouse = Some([302.5 / 496.0, 219.0 / 384.0]);
        assert_eq!(r.stick(0.0, 0.0, 1), [166, 156]);
        r.state = 0xcf;
        assert_eq!(r.stick(0.0, 0.0, 1), [166, 156]);
        r.state = 0xbf;
        assert_eq!(r.stick(0.0, 0.0, 1), [128, 128]);
        r.state = 0xef;
        assert_eq!(r.stick(0.0, 0.0, 1), [166, 156]);
        let at = r.stick(1.0, 0.0, 3);
        assert!(at[0] > 166 && r.stick(0.0, 0.0, 3) == at, "the stick's from there");
        r.held.mouse = Some([0.0, 2.0]);
        assert_eq!(r.stick(0.0, 0.0, 1), [1, 255]);
    }

    /// A flight stick set up as one is the lever, as it stands.
    #[test]
    fn a_flight_stick_is_the_lever() {
        let mut r = Rig::new();
        for name in ["stickx", "sticky"] {
            let k = r.k(name);
            r.held.analog[k] = Analog { v: 0.5, from: From::Device };
        }
        r.hands.read(|_| Some(0xef));
        let out = r.hands.step(&r.controls, &r.held);
        assert_eq!(out[r.k("stickx")], 0.5);
    }

    /// Every place the sight can go is a lever's value, in order, and each
    /// measured one its own.
    #[test]
    fn the_curves_run_one_way() {
        let s = romset::games::model3::lever_sight("swtrilgy").unwrap();
        for t in [s.across, s.down] {
            for &(v, p) in t.iter().filter(|(_, p)| *p != middle_of(t)) {
                assert!((lever(t, p) - f32::from(v)).abs() < 0.01, "{v} {p}");
            }
            let mut was = -1.0;
            for i in 0..5000 {
                let v = lever(t, i as f32 / 10.0);
                assert!(v >= was);
                was = v;
            }
        }
    }
}
