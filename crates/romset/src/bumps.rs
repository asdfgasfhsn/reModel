//! Bumps a game knows of but does not tell its drive board, or tells it in
//! a way a pad cannot use: read from the game's RAM once a frame, for the
//! rumble only. The lists are per game (`games/bumps.rs`).
//!
//! Read-only: nothing here touches emulation or a state hash.

/// One kind of bump: a RAM value and what it does when the game has one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bump {
    /// What bumps ("wall", "car"), for the log.
    pub name: &'static str,
    /// The value, of `size` bytes (1, 2 or 4), in the board's byte order.
    pub at: u32,
    pub size: u8,
    pub when: When,
    /// Only while the `u32` here is not 0 (a clock, a speed), so that what
    /// the game does to `at` as it sets up a race is no bump.
    pub only_while: Option<u32>,
    /// How hard, 0 to 1, on the scale of the drive commands
    /// ([`crate::Feedback::strength`]); [`LIGHT`] for a light one.
    pub strength: f32,
}

/// A light bump: as `daytona` tells its drive board of a car (`0x53`).
pub const LIGHT: f32 = 3.0 / 7.0;

/// The step from one frame to the next that is a bump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// It becomes this value, from any other.
    Becomes(u32),
    /// It leaves 0 (a contact flag, a timer set by the hit).
    Starts,
    /// A count of the frames since the last hit goes back to 0, from this
    /// or more.
    Restarts(u32),
    /// It rises to this or more, from less: the size of a blow the game
    /// keeps, one bump per grade.
    Reaches(u32),
    /// It goes down, from this or less: a health that is full at this. The
    /// last blow may take it below 0, which reads as more than full.
    Falls(u32),
    /// It goes down by this or more at once, but not to below 0: a big hit.
    Loses(u32),
    /// Any of these bits is set, with none of them set before: one kind of
    /// contact in a word of several.
    Sets(u32),
    /// An `f32`, these its bits: its size, whichever its sign, rises to this
    /// or more, from less.
    Surges(u32),
}

impl When {
    fn is(self, before: u32, now: u32) -> bool {
        match self {
            When::Becomes(v) => now == v && before != v,
            When::Starts => now != 0 && before == 0,
            When::Restarts(from) => now == 0 && before >= from && before != 0,
            When::Reaches(size) => now >= size && before < size,
            When::Loses(much) => before.saturating_sub(now) >= much,
            When::Sets(bits) => now & bits != 0 && before & bits == 0,
            // (Without the sign an `f32`'s bits are in the order of its size.)
            When::Surges(size) => now << 1 >= size << 1 && before << 1 < size << 1,
            When::Falls(full) => (1..=full).contains(&before) && (now < before || now > full),
        }
    }
}

/// What a jolt in the steering force (there and back in a few frames) is to a
/// game's rumble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jolts {
    /// A hit: nothing better is known.
    Hit,
    /// How hard the bump just played was, and nothing without one (steering,
    /// kerbs and grass jolt too).
    Grade,
    /// Nothing: the bumps say all there is.
    Silent,
}

/// What a game's bumps are, and whether they are all it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bumps {
    pub list: &'static [Bump],
    pub jolts: Jolts,
    /// For any bump one of these values must also be from `.1` to `.2` (none:
    /// always), for a game in which nothing that is just 0 or not says that
    /// the player is driving.
    pub and_while: &'static [(crate::ground::Word, u32, u32)],
}

impl Bumps {
    pub const NONE: Bumps = Bumps { list: &[], jolts: Jolts::Hit, and_while: &[] };

    /// The words the bumps are read from, for a board whose memory is read
    /// on another thread than the rumble's.
    pub fn words(&self) -> impl Iterator<Item = crate::ground::Word> {
        let of = |b: &Bump| [Some((b.at, b.size)), b.only_while.map(|at| (at, 4))];
        let list: &'static [Bump] = self.list;
        let gates: &'static [(crate::ground::Word, u32, u32)] = self.and_while;
        list.iter().flat_map(of).flatten().chain(gates.iter().map(|g| g.0))
    }

    /// Whether the player drives, as far as [`Bumps::and_while`] says.
    pub fn driving(&self, peek: impl Fn(u32, usize) -> Option<u32>) -> bool {
        let holds = |&((at, size), from, to): &_| peek(at, size as usize).is_some_and(|v| (from..=to).contains(&v));
        self.and_while.is_empty() || self.and_while.iter().any(holds)
    }
}

/// Follows a game's bumps from frame to frame.
#[derive(Clone, Debug)]
pub struct BumpReader {
    bumps: Bumps,
    before: Vec<Option<u32>>,
}

impl BumpReader {
    pub fn new(bumps: Bumps) -> BumpReader {
        BumpReader { bumps, before: vec![None; bumps.list.len()] }
    }

    pub fn bumps(&self) -> Bumps {
        self.bumps
    }

    /// The hardest bump of the frame that ended, if there was one; `peek`
    /// reads so many bytes at an address, without side effects.
    pub fn frame(&mut self, peek: impl Fn(u32, usize) -> Option<u32>) -> Option<&'static Bump> {
        let mut hardest: Option<&'static Bump> = None;
        let driving = self.bumps.driving(&peek);
        for (b, before) in self.bumps.list.iter().zip(&mut self.before) {
            let now = peek(b.at, b.size as usize);
            let last = std::mem::replace(before, now);
            let (Some(last), Some(now)) = (last, now) else { continue };
            let on = driving && b.only_while.is_none_or(|at| peek(at, 4).is_some_and(|v| v != 0));
            if on && b.when.is(last, now) && hardest.is_none_or(|h| b.strength > h.strength) {
                hardest = Some(b);
            }
        }
        hardest
    }

    /// The next frame does not follow the last one (a state load): it only
    /// sets where the values start from.
    pub fn forget(&mut self) {
        self.before.fill(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn bump(name: &'static str, at: u32, when: When, strength: f32) -> Bump {
        Bump { name, at, size: 4, when, only_while: Some(0), strength }
    }

    const LIST: Bumps = Bumps {
        list: &[
            bump("wall", 4, When::Becomes(1), 0.5),
            bump("car", 8, When::Restarts(30), 0.4),
            bump("flag", 12, When::Starts, 0.3),
        ],
        jolts: Jolts::Silent,
        and_while: &[],
    };

    /// The bumps over frames of (gate, wall, car, flag).
    fn play(r: &mut BumpReader, frames: &[[u32; 4]]) -> Vec<Option<&'static str>> {
        frames.iter().map(|f| r.frame(|at, _| f.get(at as usize / 4).copied()).map(|b| b.name)).collect()
    }

    #[test]
    fn each_kind_is_felt_once() {
        let mut r = BumpReader::new(LIST);
        let f = [[1, 0, 31, 0], [1, 1, 32, 0], [1, 1, 33, 0], [1, 0, 0, 0], [1, 0, 1, 7], [1, 0, 2, 6]];
        assert_eq!(play(&mut r, &f), [None, Some("wall"), None, Some("car"), Some("flag"), None]);
        assert_eq!(play(&mut r, &[[1, 0, 29, 0], [1, 0, 0, 0]]), [None, None], "a count that had only begun");
        assert_eq!(play(&mut r, &[[1, 0, 40, 0], [1, 1, 0, 3]]), [None, Some("wall")], "the hardest of a frame");
    }

    #[test]
    fn a_size_picks_the_grade() {
        const SIZES: Bumps = Bumps {
            list: &[
                bump("light", 4, When::Starts, 0.4),
                bump("middle", 4, When::Reaches(8), 0.7),
                bump("hard", 4, When::Reaches(10), 1.0),
            ],
            jolts: Jolts::Hit,
            and_while: &[],
        };
        let mut r = BumpReader::new(SIZES);
        let f = [0, 6, 5, 0, 9, 8, 0, 11, 10, 9, 10].map(|size| [1, size, 0, 0]);
        let mut want = [None; 11];
        (want[1], want[4], want[7], want[10]) = (Some("light"), Some("middle"), Some("hard"), Some("hard"));
        assert_eq!(play(&mut r, &f), want);
    }

    #[test]
    fn both_gates_must_be_open() {
        const TWO: Bumps = Bumps { and_while: &[((12, 4), 1, 2)], ..LIST };
        for (gate, second, felt) in [(1, 1, true), (1, 2, true), (1, 0, false), (1, 3, false), (0, 1, false)] {
            let mut r = BumpReader::new(TWO);
            play(&mut r, &[[gate, 0, 1, second]]);
            assert_eq!(play(&mut r, &[[gate, 1, 2, second]]), [felt.then_some("wall")], "{gate} {second}");
        }
    }

    #[test]
    fn contacts_that_share_a_word() {
        const FLAGS: Bumps = Bumps {
            list: &[bump("wall", 4, When::Sets(1), 0.6), bump("bike", 4, When::Sets(0x1e), 0.4)],
            jolts: Jolts::Silent,
            and_while: &[],
        };
        let mut r = BumpReader::new(FLAGS);
        // A bike, a wall while still on it, another bike, off; then both.
        let f = [0, 4, 5, 9, 0, 0x20, 3].map(|c| [1, c, 0, 0]);
        let want = [None, Some("bike"), Some("wall"), None, None, None, Some("wall")];
        assert_eq!(play(&mut r, &f), want);
    }

    /// A push to either side (`srally2`'s): what counts is how hard.
    #[test]
    fn a_push_of_either_sign() {
        const PUSH: Bumps = Bumps {
            list: &[bump("hit", 4, When::Surges(0.07f32.to_bits()), 0.7)],
            jolts: Jolts::Silent,
            and_while: &[((8, 2), 1, 1)],
        };
        let f = [0.0f32, 0.03, -0.08, 0.1, -0.02, 0.07, -0.0].map(|p| [1, p.to_bits(), 1, 0]);
        let felt: Vec<_> = play(&mut BumpReader::new(PUSH), &f).iter().map(|b| b.is_some()).collect();
        assert_eq!(felt, [false, false, true, false, false, true, false]);
        assert_eq!(PUSH.words().collect::<Vec<_>>(), [(4, 4), (0, 4), (8, 2)]);
    }

    #[test]
    fn a_big_hit_is_harder() {
        const ARMOUR: Bumps = Bumps {
            list: &[bump("hit", 4, When::Falls(400), 0.4), bump("big hit", 4, When::Loses(30), 0.7)],
            jolts: Jolts::Silent,
            and_while: &[],
        };
        let f = [400, 392, 342, 342, 400, 1, 0].map(|a| [1, a, 0, 0]);
        let want = [None, Some("hit"), Some("big hit"), None, None, Some("big hit"), Some("hit")];
        assert_eq!(play(&mut BumpReader::new(ARMOUR), &f), want);
    }

    #[test]
    fn a_health_that_goes_down() {
        const HEALTH: Bumps =
            Bumps { list: &[bump("damage", 4, When::Falls(208), 0.7)], jolts: Jolts::Silent, and_while: &[] };
        let mut r = BumpReader::new(HEALTH);
        // Filled up, hit, the same, healed, and the last blow past 0; then
        // the count that is no health, and a new game.
        let f = [0, 208, 202, 202, 208, 5, 0xff, 0xfd, 0, 208].map(|hp| [1, hp, 0, 0]);
        let felt: Vec<_> = play(&mut r, &f).iter().map(|b| b.is_some()).collect();
        assert_eq!(felt, [false, false, true, false, false, true, true, false, false, false]);
    }

    #[test]
    fn nothing_outside_a_race_or_across_a_load() {
        let mut r = BumpReader::new(LIST);
        assert_eq!(play(&mut r, &[[0, 0, 99, 0], [0, 1, 0, 1], [1, 1, 0, 1]]), [None; 3]);
        play(&mut r, &[[1, 0, 99, 0]]);
        r.forget();
        assert_eq!(play(&mut r, &[[1, 1, 0, 1]]), [None]);
        assert_eq!(BumpReader::new(Bumps::NONE).frame(|_, _| Some(1)), None);
        assert_eq!(BumpReader::new(LIST).frame(|_, _| None), None, "not readable");
    }
}
