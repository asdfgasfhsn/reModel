//! The ground under the player's wheels, for the rumble only: which of a
//! game's rough grounds each side of the car is on and how fast it goes,
//! read from the game's RAM once a frame. The tables are per game
//! (`games/ground.rs`); what a pad's motors make of it is the player's rule
//! (`crates/play/src/ff.rs`).
//!
//! Read-only: nothing here touches emulation or a state hash.

/// A value in the game's memory: address and bytes (1, 2 or 4).
pub type Word = (u32, u8);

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
    /// The ground words of the left wheels and of the right.
    pub left: &'static [Word],
    pub right: &'static [Word],
    pub surfaces: &'static [Surface],
    /// The car's speed, the speed from which it moves, and the speed from
    /// which the rumble grows no more.
    pub speed: Word,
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
    /// The ground of the frame that ended, or `None` with the car on the
    /// road, standing, or not being driven. `peek` reads so many bytes at an
    /// address, without side effects.
    pub fn under(&self, peek: impl Fn(u32, usize) -> Option<u32>) -> Option<Under> {
        let get = |w: Word| peek(w.0, w.1 as usize);
        let (gate, from, to) = self.only_while;
        let speed = get(self.speed)?;
        if !(from..=to).contains(&get(gate)?) || speed < self.moving {
            return None;
        }
        // The most felt of the grounds a side's wheels are on.
        let side = |words: &[Word]| {
            let bits = words.iter().filter_map(|&w| get(w)).fold(0, |a, b| a | b);
            self.surfaces.iter().filter(|s| s.bits & bits != 0).max_by(|a, b| a.level.total_cmp(&b.level))
        };
        let (left, right) = (side(self.left), side(self.right));
        let range = self.fast.saturating_sub(self.moving).max(1);
        let speed = ((speed - self.moving) as f32 / range as f32).min(1.0);
        (left.is_some() || right.is_some()).then_some(Under { left, right, speed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: Ground = Ground {
        left: &[(0, 4), (4, 4)],
        right: &[(8, 4)],
        surfaces: &[Surface { name: "a", bits: 0x0c, level: 1.0 }, Surface { name: "b", bits: 0x100, level: 0.5 }],
        speed: (12, 4),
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

    #[test]
    fn standing_or_not_driven_is_silent() {
        assert_eq!(under([4, 4, 4, 9, 5]), None);
        assert_eq!(under([4, 4, 4, 60, 0]), None);
        assert_eq!(under([4, 4, 4, 60, 101]), None);
        assert_eq!(G.under(|_, _| None), None);
    }
}
