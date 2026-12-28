//! The steering board EPR-18261 (`indy500`, `stcc`): what its commands ask of
//! the motor, in two halves.
//!
//! [`Commands`] is what the game last told it. It changes only with the
//! game's bytes, belongs to the emulated machine and is in its save state.
//! [`Motion`] is what the board makes of that while the rim turns: the
//! vibration's clock, its look at the rim's speed. It lives with whoever
//! plays the force (the player), follows a real wheel, is never saved, and
//! no emulated thing ever reads it.
//!
//! What each byte does is second-hand and unconfirmed unless
//! docs/force-feedback.md, section 9, says otherwise; the choices of our own
//! are marked here.

/// The most the motor gives, in the board's own units.
pub const FULL: f32 = 63.0;
/// How often [`Motion::step`] is to be called for each emulated second.
pub const RATE: u32 = 500;
/// The middle of the 0 to 255 wheel reading.
pub const MIDDLE: u8 = 0x80;

/// The offset after power-up and after a reset command.
const OFFSET_RESET: u8 = 2;
/// And after a weak centring command.
const OFFSET_WEAK: u8 = 1;
/// Weak centring at most, of [`FULL`].
const WEAK_MOST: f32 = 2.0;
/// [`Motion::step`]s between two looks at the rim's speed: 36 ms.
const LOOK: u32 = 36 * RATE / 1000;
/// One unit of a vibration's side: 32 ms.
const SIDE: u32 = 32 * RATE / 1000;
/// The vibration grows by one for every so many steps from the centre.
const WIDER: f32 = 8.0;

/// The effect chosen last. `n` is a command's low three bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Brake(u8),
    /// The spring, and the one half as steep.
    Centre(u8),
    Soft(u8),
    Outwards(u8),
    Left(u8),
    Right(u8),
    /// The weak centring of an idle board.
    Weak,
}

/// What the game last told the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Commands {
    /// The byte that chose the effect ([`Commands::effect`]).
    chosen: u8,
    /// Added to every power, 1 to 9.
    offset: u8,
    /// The wheel's centre as told, one digit at a time.
    centre: u8,
    /// The vibration: how long each side lasts and how strong it is; none if
    /// either is 0.
    side: u8,
    size: u8,
}

/// `chosen` for no effect, and for the weak centring.
const NONE: u8 = 0x10;
const WEAK: u8 = 0x00;

impl Default for Commands {
    fn default() -> Self {
        Commands { chosen: NONE, offset: OFFSET_RESET, centre: MIDDLE, side: 0, size: 0 }
    }
}

impl Commands {
    /// A board of which only the offset is known (a save state from before
    /// the rest was kept): it waits for the next command.
    pub fn with_offset(offset: u8) -> Commands {
        Commands { offset, ..Commands::default() }
    }

    /// The game wrote `v`. A command holds until another replaces it.
    pub fn command(&mut self, v: u8) {
        let n = v & 7;
        match v {
            0x00 | 0x02..=0x05 => (self.chosen, self.offset) = (WEAK, OFFSET_WEAK),
            0x01 | 0x08..=0x0f => *self = Commands { centre: self.centre, ..Commands::default() },
            0x10..=0x1f => (self.chosen, self.side, self.size) = (NONE, 0, 0),
            0x20..=0x6f => self.chosen = v,
            0x70..=0x7f => self.offset = 2 + (v & 0xf) / 2,
            0x90..=0x9f => self.centre = (self.centre & 0x0f) | (v << 4),
            0xc0..=0xcf => self.centre = (self.centre & 0xf0) | (v & 0x0f),
            0xa0..=0xaf => self.side = n,
            0xb0..=0xbf => self.size = n,
            // (`06`, `07`, the questions `80`-`84` and what no game sends.)
            _ => {}
        }
    }

    pub fn effect(&self) -> Effect {
        let n = self.chosen & 7;
        match self.chosen {
            0x20..=0x2f => Effect::Brake(n),
            0x30..=0x37 => Effect::Centre(n),
            0x38..=0x3f => Effect::Soft(n),
            0x40..=0x4f => Effect::Outwards(n),
            0x50..=0x5f => Effect::Left(n),
            0x60..=0x6f => Effect::Right(n),
            WEAK => Effect::Weak,
            _ => Effect::None,
        }
    }

    pub fn offset(&self) -> u8 {
        self.offset
    }

    /// The wheel's centre. `FF` is what a game keeps that asked a board that
    /// was not there, so it is never real.
    pub fn centre(&self) -> u8 {
        if self.centre == 0xff {
            MIDDLE
        } else {
            self.centre
        }
    }

    pub fn vibrates(&self) -> bool {
        self.side != 0 && self.size != 0
    }

    /// Nothing plays but a pull to the middle: no push, no outward force, no
    /// vibration.
    pub fn only_centres(&self) -> bool {
        self.damps() && !self.vibrates()
    }

    /// The effects the board itself damps.
    pub fn damps(&self) -> bool {
        matches!(self.effect(), Effect::Centre(_) | Effect::Soft(_) | Effect::Weak)
    }

    /// The power of a command's `n`, of [`FULL`].
    fn power(&self, n: u8) -> f32 {
        2.0 * (2.0 * f32::from(n) + f32::from(self.offset))
    }
}

state::fields!(Commands { chosen, offset, centre, side, size });

/// What the motor does for one step, in [`FULL`]s, right positive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Power {
    /// The effect and the vibration.
    pub force: f32,
    /// A brake: this much at most against the rim's movement, none at rest.
    pub brake: f32,
    /// The board's own damping, as a force.
    pub damping: f32,
}

/// The board's own movement; starts afresh whenever the force does.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    /// What the spring last gave: a rim exactly on the centre keeps it.
    force: f32,
    /// Where the rim was at the last look, and steps since.
    looked: Option<f32>,
    since: u32,
    damping: f32,
    /// The vibration's side (right?) and steps spent on it.
    right: bool,
    spent: u32,
    vibrating: bool,
}

impl Motion {
    /// The next 1/[`RATE`] s with the rim at `at`, in steps of the game's
    /// wheel reading from its middle, right positive, with fractions.
    pub fn step(&mut self, c: &Commands, at: f32) -> Power {
        // (No further than the reading itself goes: past it the spring's
        // curve would turn over.)
        let at = at.clamp(-128.0, 127.0);
        let out = at + f32::from(MIDDLE) - f32::from(c.centre());
        let spring =
            |half_turn: f32, most: f32| (128.0 * (std::f32::consts::PI * out / half_turn).sin()).clamp(-most, most);
        let centred = out == 0.0;
        self.force = match c.effect() {
            Effect::None | Effect::Brake(_) => 0.0,
            Effect::Left(n) => -c.power(n),
            Effect::Right(n) => c.power(n),
            Effect::Outwards(n) => c.power(n).copysign(if centred { 1.0 } else { out }),
            Effect::Centre(_) | Effect::Soft(_) | Effect::Weak if centred => self.force,
            Effect::Centre(n) => -spring(256.0, c.power(n)),
            Effect::Soft(n) => -spring(512.0, c.power(n)),
            Effect::Weak => -spring(512.0, WEAK_MOST),
        };
        let shake = self.shake(c, out);
        self.look(at);
        // (While it vibrates only one side is damped: which of the two is our
        // choice. No game we run does both.)
        let damped = c.damps() && !(c.vibrates() && self.right);
        Power {
            force: (self.force + shake).clamp(-FULL, FULL),
            brake: match c.effect() {
                // (Half of the power on the whole, as it is chopped.)
                Effect::Brake(n) => c.power(n) / 2.0,
                _ => 0.0,
            },
            damping: if damped { self.damping } else { 0.0 },
        }
    }

    /// The vibration's part: a square push that changes sides, left first.
    fn shake(&mut self, c: &Commands, out: f32) -> f32 {
        if !std::mem::replace(&mut self.vibrating, c.vibrates()) {
            (self.right, self.spent) = (false, 0);
        }
        if !self.vibrating {
            return 0.0;
        }
        if self.spent >= u32::from(c.side) * SIDE {
            (self.right, self.spent) = (!self.right, 0);
        }
        self.spent += 1;
        let size = f32::from(c.size) + 1.0 + (out.abs() / WIDER).floor();
        if self.right {
            size
        } else {
            -size
        }
    }

    /// Every [`LOOK`] steps: one against each step the rim has moved.
    fn look(&mut self, at: f32) {
        let was = *self.looked.get_or_insert(at);
        self.since += 1;
        if self.since >= LOOK {
            self.damping = (was - at).clamp(-FULL, FULL);
            (self.looked, self.since) = (Some(at), 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(bytes: &[u8]) -> Commands {
        let mut c = Commands::default();
        bytes.iter().for_each(|&b| c.command(b));
        c
    }

    /// The force of a still rim at `out` steps.
    fn at(c: &Commands, out: f32) -> f32 {
        let p = Motion::default().step(c, out);
        assert_eq!(p.damping, 0.0);
        p.force
    }

    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 1.0, "{a} is not {b}");
    }

    /// T1: every row of the command table (offset 2, as after power-up).
    #[test]
    fn t01_pushes_have_a_side_and_a_power() {
        for n in 0..8u8 {
            for offset in 1..=9u8 {
                let mut c = Commands::with_offset(offset);
                let p = f32::from(2 * (2 * n + offset));
                for out in [-112.0, 0.0, 40.5] {
                    c.command(0x50 | n);
                    assert_eq!(at(&c, out), -p);
                    c.command(0x60 | n);
                    assert_eq!(at(&c, out), p);
                }
            }
        }
    }

    #[test]
    fn t01_centring_is_a_sine_cut_off_at_its_power() {
        for n in 0..8u8 {
            let p = f32::from(2 * (2 * n + 2));
            for (base, half_turn) in [(0x30, 256.0f32), (0x38, 512.0)] {
                let c = told(&[base | n]);
                for out in (-112..=112).filter(|&d| d != 0) {
                    let d = out as f32;
                    let full = 128.0 * (180.0 * d.abs() / half_turn).to_radians().sin();
                    near(at(&c, d), -full.min(p).copysign(d));
                }
            }
        }
        // Near the centre 1.6 and 0.8 for each step.
        assert!((at(&told(&[0x37]), 1.0) + 1.57).abs() < 0.01);
        assert!((at(&told(&[0x3f]), 1.0) + 0.785).abs() < 0.01);
        // However far a home wheel turns, never outwards.
        for out in [128.0, 200.0, 300.0, 1000.0] {
            assert!(at(&told(&[0x35]), out) <= 0.0 && at(&told(&[0x35]), -out) >= 0.0);
        }
    }

    #[test]
    fn t01_a_rim_on_the_centre_keeps_the_force_there_was() {
        let (mut c, mut m) = (told(&[0x64]), Motion::default());
        assert_eq!(m.step(&c, 0.0).force, 20.0);
        c.command(0x35);
        assert_eq!(m.step(&c, 0.0).force, 20.0);
        near(m.step(&c, 0.1).force, 0.0);
        near(m.step(&c, 0.0).force, 0.0);
    }

    #[test]
    fn t01_outwards_from_either_side_and_right_from_the_centre() {
        let c = told(&[0x73, 0x40]);
        assert_eq!([-50.0, -0.1, 0.0, 0.1, 50.0].map(|d| at(&c, d)), [-6.0, -6.0, 6.0, 6.0, 6.0]);
    }

    #[test]
    fn t01_a_brake_is_half_its_power_and_no_push() {
        for n in 0..8u8 {
            let p = Motion::default().step(&told(&[0x20 | n]), 30.0);
            assert_eq!((p.force, p.brake), (0.0, f32::from(2 * n + 2)));
        }
    }

    #[test]
    fn t01_stops_settings_and_what_does_nothing() {
        let running = [0x73, 0x98, 0xc4, 0xa3, 0xb7, 0x35];
        let before = told(&running);
        assert!(before.vibrates() && before.offset() == 3 && before.centre() == 0x84);
        let after = |b: u8| {
            let mut c = before;
            c.command(b);
            c
        };
        // `1x`: neither force nor vibration; the settings stay.
        for b in 0x10..=0x1f {
            let c = after(b);
            assert_eq!((c.effect(), c.vibrates(), c.offset(), c.centre()), (Effect::None, false, 3, 0x84));
        }
        // A reset: all but the centre.
        for b in std::iter::once(0x01).chain(0x08..=0x0f) {
            let c = after(b);
            assert_eq!((c.effect(), c.vibrates(), c.offset(), c.centre()), (Effect::None, false, 2, 0x84), "{b:02x}");
        }
        // Weak centring: 2 at most, the offset 1 after it, the vibration on.
        for b in [0x00, 0x02, 0x03, 0x04, 0x05] {
            let c = after(b);
            assert_eq!((c.effect(), c.vibrates(), c.offset()), (Effect::Weak, true, 1), "{b:02x}");
            let c = told(&[b]);
            assert_eq!((at(&c, 60.0), at(&c, -60.0)), (-2.0, 2.0));
        }
        // Nothing at all.
        for b in [0x06, 0x07].into_iter().chain(0x80..=0x8f).chain(0xd0..=0xff) {
            assert_eq!(after(b), before, "{b:02x}");
        }
        // The offset, which leaves the effect alone.
        for b in 0x70..=0x7fu8 {
            let c = after(b);
            assert_eq!((c.offset(), c.effect()), (2 + (b & 0xf) / 2, before.effect()));
        }
        assert_eq!([0x71, 0x73, 0x76].map(|b| after(b).offset()), [2, 3, 5]);
        assert_eq!(told(&[]).offset(), 2);
    }

    #[test]
    fn t01_the_centre_comes_in_two_digits() {
        let mut c = told(&[0x98, 0xc0]);
        assert_eq!(c.centre(), 0x80);
        c.command(0x99);
        c.command(0xc3);
        assert_eq!(c.centre(), 0x93);
        c.command(0x35);
        near(at(&c, 19.0), 0.0);
        // Off a board that was not there: the middle.
        c.command(0x9f);
        c.command(0xcf);
        assert_eq!(c.centre(), 0x80);
    }

    /// The offset as our games leave it: 1 in the selection, 3 in the race.
    #[test]
    fn t08_the_offset_as_the_games_set_it() {
        let mut c = told(&[0x01, 0x0a, 0x98, 0xc0, 0x10, 0x01, 0x10, 0x07, 0x71, 0x03]);
        assert_eq!(c.offset(), 1);
        [0x07, 0x30, 0x73, 0xb0, 0xa0, 0x35, 0x35].iter().for_each(|&b| c.command(b));
        assert_eq!(c.offset(), 3);
        assert_eq!(told(&[0x00, 0x98, 0x30, 0x34]).offset(), 1, "Touring Car");
    }

    /// T2: the road never dips on `B0` or `A0`, and never fades.
    #[test]
    fn t02_the_road_is_steady() {
        let (mut c, mut m) = (told(&[0x73]), Motion::default());
        c.command(0x35);
        for frame in 0..600 {
            for _ in 0..8 {
                assert_eq!(m.step(&c, 30.0), Power { force: -26.0, ..Power::default() }, "{frame}");
            }
            c.command([0xb0, 0xa0, 0x35, 0x35][frame % 4]);
        }
        near(at(&c, 17.0), -26.0);
        near(at(&c, 10.0), -15.6);
        c.command(0x30);
        assert_eq!(at(&c, 4.0), -6.0);
    }

    /// T2: grass at the centre, 6 outwards with 8 either way, 96 ms a side.
    #[test]
    fn t02_grass_rocks_from_side_to_side() {
        let (mut c, mut m) = (told(&[0x73, 0xb7, 0xa3, 0x40]), Motion::default());
        let mut sides: Vec<(f32, u32)> = Vec::new();
        for step in 0..RATE {
            if step % 8 == 0 {
                // (Sent again and again: it does not start anew.)
                c.command([0xb7, 0xa3, 0x40, 0x40][(step / 8 % 4) as usize]);
            }
            let f = m.step(&c, 0.0).force;
            match sides.last_mut() {
                Some((was, n)) if *was == f => *n += 1,
                _ => sides.push((f, 1)),
            }
        }
        assert_eq!(sides[0].0, -2.0, "left first");
        for (i, &(f, n)) in sides.iter().enumerate().take(sides.len() - 1) {
            assert_eq!((f, n), (if i % 2 == 0 { -2.0 } else { 14.0 }, 96 * RATE / 1000));
        }
        // Wider out it is stronger: 12 at 32 steps, 22 at the lock.
        let most = |out: f32| {
            let mut m = Motion::default();
            (0..RATE).map(|_| m.step(&c, out).force).fold(0.0, f32::max) - 6.0
        };
        assert_eq!((most(32.0), most(112.0)), (12.0, 22.0));
    }

    /// The damping: 1 of 63 for each step moved in 36 ms, on a spring only.
    #[test]
    fn t01_a_spring_is_damped_and_a_push_is_not() {
        for (byte, damps) in [(0x35, true), (0x3d, true), (0x03, true), (0x54, false), (0x40, false), (0x25, false)] {
            let (c, mut m) = (told(&[byte]), Motion::default());
            let mut last = Power::default();
            for i in 0..100 {
                // (100 steps a second to the right.)
                last = m.step(&c, i as f32 * 0.2);
            }
            let want = if damps { -3.6 } else { 0.0 };
            assert!((last.damping - want).abs() < 0.3, "{byte:02x}: {}", last.damping);
        }
    }

    #[test]
    fn a_command_holds_for_ever() {
        let (c, mut m) = (told(&[0x54]), Motion::default());
        assert!((0..60 * RATE).all(|_| m.step(&c, 3.0).force == -20.0));
    }

    /// A damaged state file can hold any number.
    #[test]
    fn no_state_breaks_the_sums() {
        for chosen in 0..=255 {
            for n in [16, 127, 255] {
                let c = Commands { chosen, offset: n, centre: n, side: n, size: n };
                let mut m = Motion::default();
                for at in [-112.0, 0.0, 112.0] {
                    let p = m.step(&c, at);
                    assert!(p.force.is_finite() && p.brake.is_finite() && p.damping.is_finite());
                }
            }
        }
    }
}
