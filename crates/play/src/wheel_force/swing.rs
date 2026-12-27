//! The swing guard: tells a wheel that drives itself back and forth from a
//! driver who weaves. Both look alike while the centring plays, since it
//! always points at the middle. What tells them apart: with none of our force
//! on it, a wheel cannot turn back by itself. So on suspicion the centring is
//! let go for a moment, and a wheel that still turns back is in someone's
//! hands. Pure: time is passed in. Numbers are our own.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// A reversal counts when the wheel swung this far since the last one.
const DEGREES: f32 = 10.0;
const BACK: f32 = 2.0;
const COUNT: usize = 4;
/// So many within this. (Wide, for a big swing is slow; a driver's is told
/// apart below.)
const WINDOW: Duration = Duration::from_secs(6);
/// With the game's own kicks, which are not let go to find out.
const WINDOW_KICKS: Duration = Duration::from_millis(1500);
/// Kicks that go on with the swing this long after the halving: stopped.
const GRACE: Duration = Duration::from_secs(1);
/// A swing whose turns come in by this much over them is dying down by itself:
/// letting go would only stretch it.
const DYING: f32 = 0.8;
/// The centring is let go this long at most, to see who turns the wheel; a
/// slow swing's, for this many of its halves.
const LET_GO: Duration = Duration::from_millis(1200);
const LET_GO_HALVES: f32 = 1.3;
/// A turn back counts as a hand's from this long after our last force (the
/// wheel and its driver are late).
const SETTLE: Duration = Duration::from_millis(200);
/// And short of the axis' end by this part of it: a wheel that rolls on may
/// bounce there.
const NEAR_END: f32 = 0.9;
/// Nor does a wheel gather speed with nothing on it: by this, degrees a
/// second, measured over so long.
const FASTER: f32 = 30.0;
const PACE: Duration = Duration::from_millis(100);
/// After a hand was seen the centring is not let go again for this long.
const TRUST: Duration = Duration::from_secs(10);
/// Nobody seen to turn it, so many times, with no rest from swinging as long as this
/// (beside the letting go; or this many halves of the swing): it drives
/// itself. (Once, or after a rest, is a driver who had just stopped weaving. A
/// wheel that drives itself starts again as the centring returns.)
const NOBODY: u8 = 3;
const REST: Duration = Duration::from_millis(1200);
const REST_HALVES: f32 = 2.5;
/// A halved force is whole again when the wheel has not swung for this long
/// (or for so many halves of a slow swing). The next trip then stops it.
const CALM: Duration = Duration::from_secs(3);
const CALM_HALVES: f32 = 6.0;
/// A stopped force comes back only to a hand: a turn back, or a wheel that
/// moves by this after it lay still for so long.
const STILL: Duration = Duration::from_secs(1);
const MOVED: f32 = 3.0;
/// The centring comes back over this.
const RETURN: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Free,
    Halved,
    Stopped,
}

/// Our force on the wheel at a moment, before any halving.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ours {
    /// The kick, right positive as the wheel turns under it.
    pub kick: f32,
    pub centring: bool,
}

struct Turn {
    at: Instant,
    /// Which way we pushed then; 0: not at all.
    force: f32,
    kick: bool,
    /// How far it came from the turn before, degrees.
    span: f32,
}

pub struct Guard {
    level: Level,
    /// When the level was last changed.
    since: Option<Instant>,
    /// It has been halved before, with no hand seen since.
    again: bool,
    /// The wheel has a centring of its own that we cannot take away: a turn
    /// back says nothing of a hand.
    pub own_pull: bool,
    /// Where it was, when, and its slowest since nothing of ours acts.
    pace: Option<(f32, Instant, f32)>,
    /// Where it lies, and since when, with nothing of ours acting.
    lies: Option<(f32, Instant)>,
    /// The way the wheel is going, its furthest point, when, and the one
    /// before.
    way: f32,
    extreme: f32,
    reached: Option<Instant>,
    before: f32,
    turns: VecDeque<Turn>,
    turned: Option<Instant>,
    /// When it was last seen swinging, or let go for it.
    swung: Option<Instant>,
    /// Since when nothing of ours acts.
    idle: Option<Instant>,
    /// The centring is let go since; whether a kick came meanwhile.
    let_go: Option<(Instant, bool)>,
    /// The longest half of the swing it was let go for.
    half: Duration,
    /// A hand turned it, at.
    hand: Option<Instant>,
    /// How often it was let go and nobody turned it, with no rest between.
    nobody: u8,
    share: f32,
}

impl Default for Guard {
    fn default() -> Self {
        Guard {
            level: Level::Free,
            since: None,
            again: false,
            own_pull: false,
            lies: None,
            pace: None,
            way: 0.0,
            extreme: 0.0,
            reached: None,
            before: 0.0,
            turns: VecDeque::new(),
            turned: None,
            swung: None,
            idle: None,
            let_go: None,
            half: Duration::ZERO,
            hand: None,
            nobody: 0,
            share: 1.0,
        }
    }
}

impl Guard {
    pub fn level(&self) -> Level {
        self.level
    }

    #[cfg(test)]
    pub fn saw_a_hand(&self) -> bool {
        self.hand.is_some()
    }

    /// The part of the centring to send: none while it is let go, and rising
    /// again after.
    pub fn centring(&self) -> f32 {
        self.share
    }

    /// Carried over from an earlier output of the same game.
    pub fn carry(&mut self, level: Level) {
        (self.level, self.since) = (level, None);
    }

    /// The game paused, jumped or stalled: what was seen of the swing is
    /// old. The level stays.
    pub fn forget(&mut self) {
        self.turns.clear();
        (self.way, self.idle, self.lies, self.pace) = (0.0, None, None, None);
        (self.let_go, self.nobody) = (None, 0);
        self.share = 1.0;
    }

    /// The wheel is at `at` (degrees, right positive, its axis ending at `end`)
    /// with `ours` asked of it.
    pub fn step(&mut self, at: f32, end: f32, ours: Ours, now: Instant, dt: Duration) {
        let since = |t: Instant| now.saturating_duration_since(t);
        let from = *self.since.get_or_insert(now);
        let centring = ours.centring && self.let_go.is_none();
        let acting = self.level != Level::Stopped && (ours.kick != 0.0 || centring);
        self.idle = if acting { None } else { self.idle.or(Some(now)) };
        let picked_up = self.picked_up(at, now);
        let faster = self.faster(at, end, now) && !self.own_pull;
        let hand = self.track(at, now).is_some_and(|(out, span, reached)| {
            let hand = !self.own_pull
                && out < end * NEAR_END
                && self.idle.is_some_and(|t| reached.saturating_duration_since(t) >= SETTLE);
            let force = match () {
                () if !acting => 0.0,
                () if ours.kick != 0.0 => ours.kick.signum(),
                () => -at.signum(),
            };
            self.turns.push_back(Turn { at: now, force, kick: ours.kick != 0.0, span });
            if self
                .turned
                .replace(now)
                .is_some_and(|t| since(t) > self.let_go_for() + REST.max(self.half.mul_f32(REST_HALVES)))
            {
                self.nobody = 0;
            }
            hand
        });
        while self.turns.front().is_some_and(|t| since(t.at) > WINDOW) {
            self.turns.pop_front();
        }
        if hand
            || (faster && (self.let_go.is_some() || self.level == Level::Stopped))
            || (picked_up && self.level == Level::Stopped)
        {
            (self.hand, self.let_go, self.nobody, self.again) = (Some(now), None, 0, false);
            self.turns.clear();
            self.set(Level::Free, now);
        } else if self.level == Level::Halved
            && self.let_go.is_none()
            && since(self.swung.map_or(from, |t| t.max(from))) >= CALM.max(self.half.mul_f32(CALM_HALVES))
        {
            self.set(Level::Free, now);
        } else if self.level != Level::Stopped {
            self.judge(ours, now);
        }
        self.share =
            if self.let_go.is_some() { 0.0 } else { (self.share + dt.as_secs_f32() / RETURN.as_secs_f32()).min(1.0) };
    }

    /// With nothing of ours on it, the wheel lay still and now moves.
    fn picked_up(&mut self, at: f32, now: Instant) -> bool {
        if self.idle.is_none() {
            self.lies = None;
            return false;
        }
        let (was, since) = *self.lies.get_or_insert((at, now));
        if (at - was).abs() < MOVED {
            return false;
        }
        self.lies = Some((at, now));
        now.saturating_duration_since(since) >= STILL
    }

    /// With nothing of ours on it, the wheel gathers speed. (Not by its end,
    /// where it may bounce, and not over a turn back, which reads as slow.)
    fn faster(&mut self, at: f32, end: f32, now: Instant) -> bool {
        if !self.idle.is_some_and(|t| now.saturating_duration_since(t) >= SETTLE) {
            self.pace = None;
            return false;
        }
        let (was, then, slowest) = *self.pace.get_or_insert((at, now, f32::MAX));
        let turned = self.reached.is_some_and(|t| now.saturating_duration_since(t) < PACE && self.extreme != at);
        if turned || at.abs() >= end * NEAR_END {
            self.pace = Some((at, now, slowest));
            return false;
        }
        let time = now.saturating_duration_since(then);
        if time < PACE {
            return false;
        }
        let speed = (at - was).abs() / time.as_secs_f32();
        self.pace = Some((at, now, slowest.min(speed)));
        speed > slowest + FASTER
    }

    fn let_go_for(&self) -> Duration {
        LET_GO.max(self.half.mul_f32(LET_GO_HALVES))
    }

    fn judge(&mut self, ours: Ours, now: Instant) {
        let within = |t: Option<Instant>, d: Duration| t.is_some_and(|t| now.saturating_duration_since(t) < d);
        let for_long = self.let_go_for();
        if let Some((at, kicked)) = &mut self.let_go {
            *kicked |= ours.kick != 0.0;
            if now.saturating_duration_since(*at) < for_long {
                return;
            }
            let kicked = *kicked;
            (self.let_go, self.swung) = (None, Some(now));
            self.turns.clear();
            // (A kick may have held it up: nothing was learnt.)
            if kicked {
                return;
            }
            self.nobody = self.nobody.saturating_add(1);
            // (After one trip a swing that goes on needs no more proof.)
            if self.nobody >= NOBODY || self.again {
                self.worse(now);
            }
            return;
        }
        let last = self.turns.len().saturating_sub(COUNT);
        let swinging = self.turns.len() >= COUNT
            && self.turns.iter().skip(last).zip(self.turns.iter().skip(last + 1)).all(|(a, b)| a.force * b.force < 0.0);
        if !swinging {
            return;
        }
        self.swung = self.turned;
        // (The widest of them: the first after a start is seen in part.)
        let widest = self.turns.iter().skip(last).map(|t| t.span).fold(0.0, f32::max);
        let dying = self.turns.back().is_some_and(|t| t.span < widest * DYING);
        if self.turns.iter().skip(last).all(|t| t.kick) {
            if !within(self.turns.get(last).map(|t| t.at), WINDOW_KICKS) {
                return;
            }
            // (The game's own kicks: they are not let go to find out.)
            let went_on = |s: Instant| self.turned.is_some_and(|t| t.saturating_duration_since(s) >= GRACE / 2);
            if self.level == Level::Free || (!within(self.since, GRACE) && self.since.is_some_and(went_on)) {
                self.worse(now);
            }
        } else if !within(self.hand, TRUST) && !dying {
            let times = self.turns.iter().skip(last).map(|t| t.at);
            self.half = times.clone().zip(times.skip(1)).map(|(a, b)| b.duration_since(a)).max().unwrap_or_default();
            self.let_go = Some((now, false));
        }
    }

    fn worse(&mut self, now: Instant) {
        let first = self.level == Level::Free && !self.again;
        self.again = true;
        self.set(if first { Level::Halved } else { Level::Stopped }, now);
    }

    fn set(&mut self, level: Level, now: Instant) {
        if self.level != level {
            (self.level, self.since) = (level, Some(now));
        }
    }

    /// Note where the wheel is; at a turn back after a swing wide enough, how
    /// far out it was, how far it came and when it was there.
    fn track(&mut self, at: f32, now: Instant) -> Option<(f32, f32, Instant)> {
        if self.way == 0.0 {
            (self.way, self.extreme, self.before, self.reached) = (1.0, at, at, Some(now));
        }
        if (at - self.extreme) * self.way > 0.0 {
            (self.extreme, self.reached) = (at, Some(now));
        } else if (self.extreme - at) * self.way > BACK {
            let span = (self.extreme - self.before).abs();
            let turn = (self.extreme.abs(), span, self.reached.unwrap_or(now));
            (self.before, self.extreme, self.reached, self.way) = (self.extreme, at, Some(now), -self.way);
            return (span > DEGREES).then_some(turn);
        }
        None
    }
}
