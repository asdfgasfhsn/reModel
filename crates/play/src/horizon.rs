//! The horizon under Channels and the Wall: where `backdrop`'s grid is and
//! what colour it is, eased towards what the launcher shows. It slides with
//! the chosen game, takes the colour of its kind, and comes to rest when
//! left alone, after which it asks for no redraws.

use crate::backdrop::CYAN;
use crate::kit::motion::{Pace, Value};
use crate::look::Palette;
use romset::Kind;

/// Whether the horizon moves (`horizon` in play-settings.txt).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Setting {
    #[default]
    Moving,
    Still,
    Off,
}

impl Setting {
    pub const ALL: [Setting; 3] = [Setting::Moving, Setting::Still, Setting::Off];

    pub fn label(self) -> &'static str {
        match self {
            Setting::Moving => "Moving",
            Setting::Still => "Still",
            Setting::Off => "Off",
        }
    }

    /// The name the settings file keeps it under.
    pub fn name(self) -> &'static str {
        match self {
            Setting::Moving => "moving",
            Setting::Still => "still",
            Setting::Off => "off",
        }
    }

    pub fn parse(v: &str) -> Option<Setting> {
        Setting::ALL.into_iter().find(|s| v.eq_ignore_ascii_case(s.name()))
    }
}

/// The floor's scroll, grid squares a second.
const SCROLL: f32 = 0.18;
/// It slides this far, in grid squares, for a game to either side.
const SLIDE: f32 = 0.45;
/// Left alone this long, it eases to a stop (seconds).
pub const REST_AFTER: f32 = 7.0;

/// The lines' colour for a kind of game.
pub fn tint_of(kind: Option<Kind>) -> [f32; 3] {
    match kind {
        None | Some(Kind::Racing) => CYAN,
        Some(Kind::Fighting) => [1.0, 0.2, 0.27],
        Some(Kind::Shooting) => [1.0, 0.69, 0.18],
        Some(Kind::Sports) => [0.2, 0.85, 0.45],
    }
}

/// What the printed ground's colours are for, in `Roles`' order: the ground,
/// a second ground (kept for another pattern; dot land has no use for it),
/// the land, the near ridge, the far ridge with the horizon's first row of dots, and the
/// sun (the second row's ink too).
pub const ROLES: usize = 6;
/// The printed ground's colour for each role, 0..1.
pub type Roles = [[f32; 3]; ROLES];

/// The printed ground for a kind of game, from a look's three inks on its
/// paper and navy (`ground`, `floor`, `floor-2`, `floor-line`): the kind says
/// which ink does which job, and no page needs a fourth. `quiet`: behind a
/// page of words, the same scene barely printed on the navy.
pub fn roles(p: &Palette, kind: Option<Kind>, quiet: bool) -> Roles {
    let [paper, navy, red, yellow] = [p.ground, p.floor, p.floor_2, p.floor_line].map(crate::look::unit3);
    let [dim, dim_2] = [p.floor_quiet, p.floor_quiet_2].map(crate::look::unit3);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    let kind = kind.unwrap_or(Kind::Racing);
    let (own, other) = match kind {
        Kind::Racing | Kind::Fighting => (red, yellow),
        Kind::Shooting | Kind::Sports => (yellow, red),
    };
    if quiet {
        let land = mix(navy, own, 0.24);
        [navy, dim_2, land, land, dim, mix(navy, other, 0.2)]
    } else if ground_is_own_ink(kind) {
        [own, mix(own, navy, 0.14), navy, navy, paper, other]
    } else {
        [navy, dim_2, own, own, paper, other]
    }
}

/// Whether the kind prints its ink as the ground, with navy land on it
/// (fighting on red, sports on yellow), rather than the reverse.
fn ground_is_own_ink(kind: Kind) -> bool {
    matches!(kind, Kind::Fighting | Kind::Sports)
}

/// What the launcher shows, for the horizon to follow.
#[derive(Clone, Copy, Debug, Default)]
pub struct Target {
    pub setting: Setting,
    pub level: f32,
    pub kind: Option<Kind>,
    /// The printed ground's colours, for a look that prints one.
    pub roles: Option<Roles>,
    /// The chosen game's place, and how many there are.
    pub at: Option<(usize, usize)>,
    /// Seconds since the last press or movement.
    pub idle: f32,
    /// Menus don't move: nothing slides or scrolls, the colour fades.
    pub reduced: bool,
}

/// The horizon as it is now: what `backdrop` draws, and what it is on the way
/// to, on the kit's motion (`kit::motion`; times are seconds from any start).
#[derive(Clone, Copy, Debug)]
pub struct Horizon {
    pub phase: f32,
    pub drift: f32,
    pub offset: f32,
    pub tint: [f32; 3],
    pub level: f32,
    pub roles: Roles,
    inks: [[Value; 3]; ROLES],
    slide: Value,
    colour: [Value; 3],
    bright: Value,
    speed: Value,
    at: Option<(usize, usize)>,
    /// When it was last stepped.
    last: Option<f64>,
}

impl Default for Horizon {
    fn default() -> Self {
        Horizon {
            phase: 0.0,
            drift: 0.0,
            offset: 0.0,
            tint: CYAN,
            level: 0.0,
            roles: Roles::default(),
            inks: Default::default(),
            slide: Value::default(),
            colour: CYAN.map(Value::at_rest),
            bright: Value::default(),
            speed: Value::default(),
            at: None,
            last: None,
        }
    }
}

impl Horizon {
    /// Where the printed ground has come to at `now` (its phase and drift),
    /// for a start that goes on from the launcher's.
    pub fn on(&self, now: f64, moves: bool) -> (f32, f32) {
        let dt = self.last.filter(|_| moves).map_or(0.0, |was| (now - was).max(0.0)) as f32;
        ((self.phase + SCROLL * dt) % 2.0, (self.drift + SCROLL * dt * 0.022) % 1000.0)
    }

    /// Where it is at `now`, on the way to `to`.
    pub fn step(&mut self, now: f64, to: &Target) {
        // (A long gap is a launcher that was not redrawn, not a long scroll.)
        let dt = self.last.map_or(0.0, |was| (now - was).clamp(0.0, 0.1)) as f32;
        let level = if to.setting == Setting::Off { 0.0 } else { to.level };
        let tint = tint_of(to.kind);
        let moves = to.setting == Setting::Moving && !to.reduced;
        let scroll = if moves && to.idle < REST_AFTER { SCROLL } else { 0.0 };
        let mut slide = self.slide.target();
        if let (Some((was, n)), Some((at, m))) = (self.at, to.at) {
            // One game's slide whichever way round the list is shorter.
            if n == m && was != at && n > 1 {
                slide += if (at + n - was) % n <= n / 2 { SLIDE } else { -SLIDE };
            }
        }
        self.at = to.at;
        let roles = to.roles.unwrap_or_default();
        if self.last.replace(now).is_none() {
            self.inks = roles.map(|c| c.map(Value::at_rest));
            // The first picture is simply there.
            self.bright.jump(level);
            self.speed.jump(scroll);
            self.colour = tint.map(Value::at_rest);
        }
        if moves {
            self.slide.travel(slide, Pace::Shift, now, false);
            self.bright.fade(level, Pace::Shift, now, false);
            self.speed.travel(scroll, Pace::Launch, now, false);
        } else {
            self.slide.jump(slide);
            self.bright.fade(level, Pace::Shift, now, true);
            self.speed.jump(0.0);
        }
        for (v, t) in self.colour.iter_mut().zip(tint) {
            v.fade(t, Pace::Launch, now, to.reduced);
        }
        for (v, t) in self.inks.iter_mut().flatten().zip(roles.into_iter().flatten()) {
            v.fade(t, Pace::Shift, now, to.reduced);
        }
        self.offset = self.slide.get(now);
        self.level = self.bright.get(now);
        self.tint = std::array::from_fn(|i| self.colour[i].get(now));
        self.roles = std::array::from_fn(|i| std::array::from_fn(|c| self.inks[i][c].get(now)));
        let speed = self.speed.get(now);
        // (Two squares long: the printed floor's bands are every other one.)
        self.phase = (self.phase + speed * dt) % 2.0;
        self.drift = (self.drift + speed * dt * 0.022) % 1000.0;
    }

    /// It is sliding or changing colour: it wants every refresh.
    pub fn easing(&self, now: f64) -> bool {
        self.slide.moving(now)
            || self.bright.moving(now)
            || self.colour.iter().chain(self.inks.iter().flatten()).any(|c| c.moving(now))
    }

    /// Nothing about it will change until the launcher does.
    pub fn at_rest(&self, now: f64) -> bool {
        !self.easing(now) && !self.speed.moving(now) && self.speed.target() == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `seconds` of 60 Hz from `now`.
    fn run(h: &mut Horizon, now: &mut f64, seconds: f64, to: &Target) {
        for _ in 0..(seconds * 60.0) as usize {
            *now += 1.0 / 60.0;
            h.step(*now, to);
        }
    }

    fn at(game: usize, idle: f32) -> Target {
        Target { level: 0.85, at: Some((game, 10)), idle, ..Target::default() }
    }

    #[test]
    fn it_slides_a_game_either_way_round_and_takes_the_kinds_colour() {
        let (mut h, mut now) = (Horizon::default(), 0.0);
        h.step(now, &at(0, 0.0));
        assert_eq!((h.offset, h.level, h.tint), (0.0, 0.85, CYAN));
        let on = Target { kind: Some(Kind::Fighting), ..at(1, 0.0) };
        run(&mut h, &mut now, 0.1, &on);
        assert!(h.easing(now) && h.offset > 0.0 && h.offset < SLIDE);
        run(&mut h, &mut now, 1.0, &on);
        assert_eq!((h.offset, h.tint, h.easing(now)), (SLIDE, tint_of(Some(Kind::Fighting)), false));
        // From the first to the last is one game back.
        run(&mut h, &mut now, 1.0, &at(0, 0.0));
        run(&mut h, &mut now, 1.0, &at(9, 0.0));
        assert!((h.offset + SLIDE).abs() < 1e-4, "{}", h.offset);
    }

    #[test]
    fn a_kind_of_game_says_which_ink_prints_the_ground() {
        let page = crate::look::Look::ThreeInks.palette();
        let [paper, navy, red, yellow] =
            [page.ground, page.floor, page.floor_2, page.floor_line].map(crate::look::unit3);
        let full = |k| roles(&page, Some(k), false);
        let jobs = |r: Roles| [r[0], r[2], r[4], r[5]];
        assert_eq!(jobs(full(Kind::Racing)), [navy, red, paper, yellow]);
        assert_eq!(jobs(full(Kind::Fighting)), [red, navy, paper, yellow]);
        assert_eq!(jobs(full(Kind::Shooting)), [navy, yellow, paper, red]);
        assert_eq!(jobs(full(Kind::Sports)), [yellow, navy, paper, red]);
        for kind in Kind::ALL {
            assert_eq!(roles(&page, Some(kind), true)[0], navy, "quiet pages sit on navy");
        }
    }

    #[test]
    fn left_alone_it_stops_and_stays() {
        let (mut h, mut now) = (Horizon::default(), 0.0);
        run(&mut h, &mut now, 3.0, &at(0, 1.0));
        assert!(!h.at_rest(now), "moving");
        run(&mut h, &mut now, 2.0, &at(0, REST_AFTER + 1.0));
        assert!(h.at_rest(now));
        let was = (h.phase, h.drift, h.offset);
        run(&mut h, &mut now, 2.0, &at(0, REST_AFTER + 3.0));
        assert_eq!((h.phase, h.drift, h.offset), was);
    }

    #[test]
    fn still_off_and_reduced_motion_do_not_move() {
        let still = |setting, reduced| (setting, reduced);
        for (setting, reduced) in
            [still(Setting::Still, false), still(Setting::Off, false), still(Setting::Moving, true)]
        {
            let (mut h, mut now) = (Horizon::default(), 0.0);
            let to = |game| Target { setting, reduced, ..at(game, 0.0) };
            h.step(now, &to(0));
            run(&mut h, &mut now, 0.5, &to(1));
            assert!(h.at_rest(now), "{setting:?}");
            assert_eq!((h.phase, h.offset), (0.0, SLIDE), "{setting:?}");
            assert_eq!(h.level > 0.0, setting != Setting::Off);
        }
        for s in Setting::ALL {
            assert_eq!(Setting::parse(s.name()), Some(s));
        }
    }
}
