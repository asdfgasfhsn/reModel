//! The ground under the player's wheels, for the rumble only: which of a
//! game's rough grounds each side of the car is on and how fast it goes,
//! read from the game's RAM once a frame. The tables are per game
//! (`games/ground.rs`); what a pad's motors make of it is the player's rule
//! (`crates/play/src/ff.rs`).
//!
//! Read-only: nothing here touches emulation or a state hash.

/// A value in the game's memory: address and bytes (1, 2 or 4).
pub type Word = (u32, u8);

/// How a ground word names the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kinds {
    /// A bit for each ground.
    Bits,
    /// The ground's number, 0 to 31: number n counts as bit n.
    Number,
    /// Numbers for both sides in one byte: the left wheel's in the low four
    /// bits, the right one's in the high four.
    Pair,
}

impl Kinds {
    fn bits(self, word: u32, right: bool) -> u32 {
        match self {
            Kinds::Bits => word,
            Kinds::Number => 1u32.checked_shl(word).unwrap_or(0),
            Kinds::Pair => 1 << (word >> if right { 4 } else { 0 } & 0xf),
        }
    }
}

/// How a game keeps the car's speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    /// A whole number of km/h.
    Kmh(Word),
    /// An `f32` of metres a frame, taken as 60 frames a second (the games'
    /// own speedometers do).
    PerFrame(u32),
    /// An `f32` of metres a second.
    PerSecond(u32),
}

impl Speed {
    fn kmh(self, peek: impl Fn(u32, usize) -> Option<u32>) -> Option<u32> {
        match self {
            Speed::Kmh(w) => peek(w.0, w.1 as usize),
            // (A negative one, or no number, is 0.)
            Speed::PerFrame(at) => peek(at, 4).map(|v| (f32::from_bits(v) * 216.0) as u32),
            Speed::PerSecond(at) => peek(at, 4).map(|v| (f32::from_bits(v) * 3.6) as u32),
        }
    }
}

/// One ground a driver feels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// What it is ("grass", "kerb"), for the log.
    pub name: &'static str,
    /// The wheel is on it when its ground word has any of these bits.
    pub bits: u32,
    /// How much it is felt, on the scale of the rumble's rough ground (1).
    pub level: f32,
}

/// Where a game says what its wheels are on. A ground not listed (the road)
/// is silent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    /// How the ground words are to be read.
    pub kinds: Kinds,
    /// The ground words of the left wheels and of the right.
    pub left: &'static [Word],
    pub right: &'static [Word],
    pub surfaces: &'static [Surface],
    /// The car's speed, the speed from which it moves, and the speed from
    /// which the rumble grows no more (km/h).
    pub speed: Speed,
    pub moving: u32,
    pub fast: u32,
    /// The game is being driven while this is from `.1` to `.2`.
    pub only_while: (Word, u32, u32),
    /// The game also tells its drive board of rough ground, as taps of
    /// UNCENTERING: they are not played while the ground rumble is.
    pub covers_uncenter: bool,
}

/// What the wheels are on in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Under {
    pub left: Option<&'static Surface>,
    pub right: Option<&'static Surface>,
    /// 0 (just moving) to 1 (fast).
    pub speed: f32,
}

impl Ground {
    /// The words the ground is read from (as [`crate::Bumps::words`]).
    pub fn words(&'static self) -> impl Iterator<Item = Word> {
        let speed = match self.speed {
            Speed::Kmh(w) => w,
            Speed::PerFrame(at) | Speed::PerSecond(at) => (at, 4),
        };
        self.left.iter().chain(self.right).copied().chain([speed, self.only_while.0])
    }

    /// The ground of the frame that ended, or `None` with the car on the
    /// road, standing, or not being driven. `peek` reads so many bytes at an
    /// address, without side effects.
    pub fn under(&self, peek: impl Fn(u32, usize) -> Option<u32>) -> Option<Under> {
        let get = |w: Word| peek(w.0, w.1 as usize);
        let (gate, from, to) = self.only_while;
        let speed = self.speed.kmh(&peek)?;
        if !(from..=to).contains(&get(gate)?) || speed < self.moving {
            return None;
        }
        // The most felt of the grounds a side's wheels are on.
        let side = |words: &[Word], right: bool| {
            let bits = words.iter().filter_map(|&w| get(w)).fold(0, |a, v| a | self.kinds.bits(v, right));
            self.surfaces.iter().filter(|s| s.bits & bits != 0).max_by(|a, b| a.level.total_cmp(&b.level))
        };
        let (left, right) = (side(self.left, false), side(self.right, true));
        let range = self.fast.saturating_sub(self.moving).max(1);
        let speed = ((speed - self.moving) as f32 / range as f32).min(1.0);
        (left.is_some() || right.is_some()).then_some(Under { left, right, speed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: Ground = Ground {
        kinds: Kinds::Bits,
        left: &[(0, 4), (4, 4)],
        right: &[(8, 4)],
        surfaces: &[Surface { name: "a", bits: 0x0c, level: 1.0 }, Surface { name: "b", bits: 0x100, level: 0.5 }],
        speed: Speed::Kmh((12, 4)),
        moving: 10,
        fast: 110,
        only_while: ((16, 4), 1, 100),
        covers_uncenter: false,
    };

    /// Words: left, left, right, speed, gate.
    fn under(w: [u32; 5]) -> Option<(Option<&'static str>, Option<&'static str>, f32)> {
        let u = G.under(|at, _| w.get(at as usize / 4).copied())?;
        Some((u.left.map(|s| s.name), u.right.map(|s| s.name), u.speed))
    }

    #[test]
    fn each_side_takes_its_most_felt_ground() {
        assert_eq!(under([1, 1, 1, 60, 5]), None, "the road");
        assert_eq!(under([1, 0x100, 1, 60, 5]), Some((Some("b"), None, 0.5)));
        assert_eq!(under([4, 0x100, 8, 500, 5]), Some((Some("a"), Some("a"), 1.0)));
        assert_eq!(under([1, 1, 0x100, 10, 5]), Some((None, Some("b"), 0.0)));
    }

    /// `indy500` keeps a number a wheel, `srallyc` two in a byte.
    #[test]
    fn grounds_by_number() {
        let names = |g: Ground, w: [u32; 5]| {
            let u = g.under(|at, _| w.get(at as usize / 4).copied()).unwrap_or_default();
            (u.left.map(|s| s.name), u.right.map(|s| s.name))
        };
        let g = Ground { kinds: Kinds::Number, ..G };
        assert_eq!(names(g, [1, 2, 8, 60, 5]), (Some("a"), Some("b")));
        assert_eq!(names(g, [0, 1, 99, 60, 5]), (None, None));
        let g = Ground { kinds: Kinds::Pair, left: &[(0, 1), (4, 1)], right: &[(0, 1), (4, 1)], ..G };
        assert_eq!(names(g, [0x20, 0x00, 0, 60, 5]), (None, Some("a")));
        assert_eq!(names(g, [0x02, 0x80, 0, 60, 5]), (Some("a"), Some("b")));
        assert_eq!(names(g, [0x01, 0x10, 0, 60, 5]), (None, None));
    }

    #[test]
    fn speed_in_metres_a_frame() {
        let s = Speed::PerFrame(0);
        assert_eq!(s.kmh(|_, _| Some(1.0f32.to_bits())), Some(216));
        assert_eq!(s.kmh(|_, _| Some((-1.0f32).to_bits())), Some(0));
        assert_eq!(s.kmh(|_, _| Some(f32::NAN.to_bits())), Some(0));
        assert_eq!(s.kmh(|_, _| None), None);
        assert_eq!(Speed::PerSecond(0).kmh(|_, _| Some(25.0f32.to_bits())), Some(90));
    }

    #[test]
    fn every_word_read_is_listed() {
        let want = [(0, 4), (4, 4), (8, 4), (12, 4), (16, 4)];
        assert_eq!(G.words().collect::<Vec<_>>(), want);
        let listed = |at, n: usize| want.contains(&(at, n as u8)).then_some(60);
        assert!(Ground { kinds: Kinds::Bits, ..G }.under(listed).is_some());
    }

    #[test]
    fn standing_or_not_driven_is_silent() {
        assert_eq!(under([4, 4, 4, 9, 5]), None);
        assert_eq!(under([4, 4, 4, 60, 0]), None);
        assert_eq!(under([4, 4, 4, 60, 101]), None);
        assert_eq!(G.under(|_, _| None), None);
    }
}
