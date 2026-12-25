//! The horizon under Channels and the Wall: where `backdrop`'s grid is and
//! what colour it is, eased towards what the launcher shows. It slides with
//! the chosen game, takes the colour of its kind, and comes to rest when
//! left alone, after which it asks for no redraws.

use crate::backdrop::CYAN;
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

/// What the launcher shows, for the horizon to follow.
#[derive(Clone, Copy, Debug, Default)]
pub struct Target {
    pub setting: Setting,
    pub level: f32,
    pub kind: Option<Kind>,
    /// The chosen game's place, and how many there are.
    pub at: Option<(usize, usize)>,
    /// Seconds since the last press or movement.
    pub idle: f32,
}

/// The horizon as it is now.
#[derive(Clone, Copy, Debug)]
pub struct Horizon {
    pub phase: f32,
    pub drift: f32,
    pub offset: f32,
    pub tint: [f32; 3],
    pub level: f32,
    speed: f32,
    offset_to: f32,
    at: Option<(usize, usize)>,
    /// Something is under way that the slow scroll is not.
    easing: bool,
    drawn: bool,
}

impl Default for Horizon {
    fn default() -> Self {
        Horizon {
            phase: 0.0,
            drift: 0.0,
            offset: 0.0,
            tint: CYAN,
            level: 0.0,
            speed: 0.0,
            offset_to: 0.0,
            at: None,
            easing: false,
            drawn: false,
        }
    }
}

/// `from` part of the way to `to`, `dt` seconds on, with time constant
/// `tau`; there once within `near`.
fn approach(from: f32, to: f32, dt: f32, tau: f32, near: f32) -> f32 {
    let v = from + (to - from) * (1.0 - (-dt / tau).exp());
    if (to - v).abs() < near {
        to
    } else {
        v
    }
}

impl Horizon {
    /// Classic's backdrop: cyan, still in its place, scrolling for good.
    pub fn classic(phase: f32, drift: f32, level: f32) -> Horizon {
        Horizon { phase, drift, level, ..Default::default() }
    }

    /// `dt` seconds on, towards `to`.
    pub fn step(&mut self, dt: f32, to: &Target) {
        // (A long gap is a launcher that was not redrawn, not a long slide.)
        let dt = dt.clamp(0.0, 0.1);
        if let (Some((was, n)), Some((now, m))) = (self.at, to.at) {
            // One game's slide whichever way round the list is shorter.
            if n == m && was != now && n > 1 {
                let on = (now + n - was) % n <= n / 2;
                self.offset_to += if on { SLIDE } else { -SLIDE };
            }
        }
        self.at = to.at;
        let level = if to.setting == Setting::Off { 0.0 } else { to.level };
        let tint = tint_of(to.kind);
        let scroll = if to.setting == Setting::Moving && to.idle < REST_AFTER { SCROLL } else { 0.0 };
        if !self.drawn || to.setting != Setting::Moving {
            // The first picture, and a still floor, are simply there.
            (self.offset, self.tint, self.level, self.speed) = (self.offset_to, tint, level, scroll);
            self.drawn = true;
        }
        self.offset = approach(self.offset, self.offset_to, dt, 0.09, 0.002);
        for (v, t) in self.tint.iter_mut().zip(tint) {
            *v = approach(*v, t, dt, 0.18, 0.004);
        }
        self.level = approach(self.level, level, dt, 0.09, 0.004);
        self.speed = approach(self.speed, scroll, dt, 0.35, 0.004);
        self.phase = (self.phase + self.speed * dt).fract();
        self.drift = (self.drift + self.speed * dt * 0.022) % 1000.0;
        self.easing = self.offset != self.offset_to || self.tint != tint || self.level != level;
    }

    /// It is sliding or changing colour: it wants every refresh.
    pub fn easing(&self) -> bool {
        self.easing
    }

    /// Nothing about it will change until the launcher does.
    pub fn at_rest(&self) -> bool {
        !self.easing && self.speed == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(h: &mut Horizon, seconds: f32, to: &Target) {
        for _ in 0..(seconds * 60.0) as usize {
            h.step(1.0 / 60.0, to);
        }
    }

    fn at(game: usize, idle: f32) -> Target {
        Target { level: 0.85, at: Some((game, 10)), idle, ..Target::default() }
    }

    #[test]
    fn it_slides_a_game_either_way_round_and_takes_the_kinds_colour() {
        let mut h = Horizon::default();
        h.step(0.016, &at(0, 0.0));
        assert_eq!((h.offset, h.level, h.tint), (0.0, 0.85, CYAN));
        let on = Target { kind: Some(Kind::Fighting), ..at(1, 0.0) };
        h.step(0.016, &on);
        assert!(h.easing() && h.offset > 0.0 && h.offset < SLIDE);
        run(&mut h, 2.0, &on);
        assert_eq!((h.offset, h.tint, h.easing()), (SLIDE, tint_of(Some(Kind::Fighting)), false));
        // From the first to the last is one game back.
        run(&mut h, 2.0, &at(0, 0.0));
        run(&mut h, 2.0, &at(9, 0.0));
        assert!((h.offset + SLIDE).abs() < 1e-4, "{}", h.offset);
    }

    #[test]
    fn left_alone_it_stops_and_stays() {
        let mut h = Horizon::default();
        run(&mut h, 3.0, &at(0, 1.0));
        assert!(!h.at_rest(), "moving");
        run(&mut h, 4.0, &at(0, REST_AFTER + 1.0));
        assert!(h.at_rest());
        let was = (h.phase, h.drift, h.offset);
        run(&mut h, 2.0, &at(0, REST_AFTER + 3.0));
        assert_eq!((h.phase, h.drift, h.offset), was);
    }

    #[test]
    fn still_and_off_do_not_move() {
        for setting in [Setting::Still, Setting::Off] {
            let mut h = Horizon::default();
            let to = |game| Target { setting, ..at(game, 0.0) };
            h.step(0.016, &to(0));
            h.step(0.016, &to(1));
            assert!(h.at_rest(), "{setting:?}");
            assert_eq!(h.phase, 0.0);
            assert_eq!(h.level > 0.0, setting == Setting::Still);
        }
        for s in Setting::ALL {
            assert_eq!(Setting::parse(s.name()), Some(s));
        }
    }
}
