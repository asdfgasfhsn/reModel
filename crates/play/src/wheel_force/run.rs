//! The first run from the screens: the push test, the stop input and the
//! strength, as a state machine polled once a frame. The pages only show it
//! and pass on what the player does. The only forces are its own pushes, each
//! announced [`WARNING`] ahead.

use super::engine::PULSE_MAX;
use super::output::{Failed, Output, Pushed};
use super::push_test::{PushTest, Side, Step, MOVED_DEGREES, NOT_MOVED, STEP_DEGREES};
use super::Caps;
use super::{Saved, Stop};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The rest between telling the player and a push.
pub const WARNING: Duration = Duration::from_secs(3);
/// The longest a pulse is watched: its ramps and hold, and a little.
pub const WATCH: Duration = Duration::from_millis(1200);
/// The stop step's push ends by itself after this: nobody may be there.
pub const HOLD_LONGEST: Duration = Duration::from_secs(10);
/// An answer by turning the wheel: this far, held this long. (Degrees as the
/// swing detector counts them: an unset rotation counts wide.)
pub const TURN_DEGREES: f32 = 45.0;
pub const TURN_HELD: Duration = Duration::from_millis(700);
/// A turn that answers is also this far out on its side of the centre, and has
/// travelled this far since the question: a wheel left where an earlier turn
/// or a push put it, or only brought back, answers nothing.
const TURN_SIDE_DEGREES: f32 = 20.0;
const TURN_TRAVEL_DEGREES: f32 = 20.0;
/// How long after its time a push not yet reported as sent is waited for.
const SENT_WAIT: Duration = Duration::from_secs(1);
/// Pushes in a row that could not be sent before the test gives up.
const UNSENT_MOST: u8 = 3;
/// A push that reached this much of its level was sent.
const REACHED: f32 = 0.95;

/// A line of the test's in `play.log`.
fn log(line: &str) {
    note(&format!("test {line}"));
}

/// A line of wheel force's in `play.log`.
pub(super) fn note(line: &str) {
    println!("wheel force   {line}");
    #[cfg(test)]
    LOGGED.with_borrow_mut(|l| l.push(line.trim_start_matches("test ").to_string()));
}

// (What this thread logged, for the tests.)
#[cfg(test)]
thread_local!(pub static LOGGED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) });

/// What the axis saw of the push now asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Moved,
    /// Read, and nothing moved.
    Still,
    /// Never read: nothing can be said of it.
    Unread,
}

/// The step, as the header names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Before,
    Direction,
    StopKey,
    Strength,
    /// The test failed, or the wheel would not take a command.
    Failed(String),
}

/// Where the current push is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Push {
    None,
    /// "Hands back on the wheel": it comes at this time.
    Warning(Instant),
    Pushing {
        until: Instant,
        from: Option<f32>,
        moved: f32,
    },
    /// Direction: waiting to be told which way it went.
    Asking {
        moved: f32,
        /// A turn being held.
        turned: Option<(Side, Instant)>,
    },
    /// Stop step: the steady push, since then.
    Holding(Instant),
    /// Stop step: it went on too long and was ended.
    Rested,
}

pub struct FirstRun {
    pub usb: (u16, u16),
    pub path: PathBuf,
    pub name: String,
    /// The wheel's settings as the run leaves them.
    pub saved: Saved,
    out: Output,
    pub stage: Stage,
    pub push: Push,
    test: PushTest,
    pulses: u32,
    /// Strength's try: its second push.
    pub second: bool,
    /// Turning the wheel answers the direction question (not on Windows:
    /// there only the keys and buttons do).
    pub turns: bool,
    /// A turn did not count, and no answer has come since: the player is told how.
    pub uncounted: bool,
    /// Where the wheel was before the push now playing or asked about.
    before: Option<f32>,
    /// The furthest left and right it has been since the question.
    since_asked: Option<(f32, f32)>,
    /// Since when the wheel has been turned without having been turned there
    /// since the question.
    held_over: Option<Instant>,
    /// Wheel button presses have asked for this push again.
    pub repeated: bool,
    /// This push is stronger: the last did not move the wheel.
    pub stepped: bool,
    /// The push before this one was not sent: it comes again.
    pub unsent: bool,
    unsent_in_a_row: u8,
    /// The test failed with nothing moved or felt: what to check is said.
    pub unmoved: bool,
    /// The pushes so far, and the level of the one playing.
    pushes: u32,
    asked: f32,
    /// Where the wheel was first and last read during the push.
    read: Option<(f32, f32)>,
    /// The wheel was read during some push.
    ever_read: bool,
    opened: Instant,
    said_open: bool,
    /// "Go on" was pressed while the wheel was still opening.
    go: bool,
}

/// Whether the wheel at `at` is far enough `way` (1 right, -1 left) from
/// `before` the push, and of the centre, to be a turn that way.
fn turned_far(at: f32, before: f32, way: f32) -> bool {
    (at - before) * way >= TURN_DEGREES && at * way >= TURN_SIDE_DEGREES
}

/// Where the wheel is, degrees: for the axis' answer and for the player's.
#[derive(Clone, Copy, Debug, Default)]
pub struct At {
    pub degrees: Option<f32>,
    pub wide: Option<f32>,
    /// -1 to 1 of its whole turn.
    pub position: Option<f32>,
}

impl FirstRun {
    pub fn new(out: Output, usb: (u16, u16), path: PathBuf, name: String, saved: Saved) -> FirstRun {
        out.tell(|i| i.keep = true);
        FirstRun {
            usb,
            path,
            name,
            saved,
            out,
            stage: Stage::Before,
            push: Push::None,
            test: PushTest::default(),
            pulses: 0,
            second: false,
            turns: true,
            uncounted: false,
            before: None,
            since_asked: None,
            held_over: None,
            repeated: false,
            stepped: false,
            unsent: false,
            unsent_in_a_row: 0,
            unmoved: false,
            pushes: 0,
            asked: 0.0,
            read: None,
            ever_read: false,
            opened: Instant::now(),
            said_open: false,
            go: false,
        }
    }

    /// The device is open: the pushes can be sent.
    pub fn ready(&self) -> bool {
        self.caps().is_some()
    }

    /// What the axis saw, while the direction is asked.
    pub fn seen(&self) -> Option<Seen> {
        let Push::Asking { moved, .. } = self.push else { return None };
        (self.stage == Stage::Direction).then(|| match self.read {
            _ if moved.abs() >= STEP_DEGREES => Seen::Moved,
            Some(_) => Seen::Still,
            None => Seen::Unread,
        })
    }

    /// The test ends here without passing.
    pub fn fail(&mut self, why: String) {
        log(&format!("failed: {why}"));
        self.stage = Stage::Failed(why);
    }

    /// A button of the wheel at the direction or the stop step. It never
    /// pushes at one level for ever: a push that moved nothing is followed by a
    /// stronger one, and at the strongest a second press is "I felt nothing".
    pub fn wheel_pressed(&mut self, now: Instant) {
        let top = self.test.level() >= PULSE_MAX;
        match self.seen() {
            Some(Seen::Still) if top && self.repeated => {
                log("input: a wheel button again, with nothing seen to move");
                self.answer(None, now);
            }
            // (Not seen: it cannot step up, so it stops repeating.)
            Some(Seen::Unread) if self.repeated => {}
            seen => {
                self.repeated |= seen == Some(Seen::Unread) || (seen == Some(Seen::Still) && top);
                self.again(now);
            }
        }
    }

    /// What the wheel offers, once open.
    pub fn caps(&self) -> Option<Caps> {
        self.out.report().caps
    }

    /// The side a turn of the wheel, now at `at`, answers: far enough from
    /// where it was before the push, on that side of the centre, and turned
    /// that way since the question.
    fn turned_to(&mut self, at: Option<f32>) -> Option<Side> {
        let at = at?;
        let before = *self.before.get_or_insert(at);
        let (left, right) = self.since_asked.get_or_insert((at, at));
        (*left, *right) = (left.min(at), right.max(at));
        let (travelled_right, travelled_left) = (at - *left, *right - at);
        [(Side::Right, 1.0, travelled_right), (Side::Left, -1.0, travelled_left)].into_iter().find_map(
            |(side, way, travelled)| (turned_far(at, before, way) && travelled >= TURN_TRAVEL_DEGREES).then_some(side),
        )
    }

    /// Say why once the wheel has been held turned, as for an answer, without
    /// having gone there since the question.
    fn note_held_over(&mut self, at: Option<f32>, now: Instant) {
        let held =
            at.zip(self.before).is_some_and(|(at, before)| [1.0, -1.0].iter().any(|&w| turned_far(at, before, w)));
        if !held {
            self.held_over = None;
        } else if now.duration_since(*self.held_over.get_or_insert(now)) >= TURN_HELD {
            self.uncounted = true;
        }
    }

    pub fn test(&self) -> &PushTest {
        &self.test
    }

    /// The step's number, from 0.
    pub fn at(&self) -> usize {
        match self.stage {
            Stage::Before => 0,
            Stage::Direction | Stage::Failed(_) => 1,
            Stage::StopKey => 2,
            Stage::Strength => 3,
        }
    }

    /// The side and strength (of full) of the push now warned of or playing.
    pub fn pushing(&self) -> Option<(Side, f32)> {
        match (&self.stage, self.push) {
            (_, Push::None | Push::Rested) => None,
            (Stage::Direction, _) => match self.test.step() {
                Step::Pulse { side, level } => Some((side, level)),
                _ => None,
            },
            (Stage::StopKey, _) => Some((Side::Left, self.hold_level())),
            (Stage::Strength, _) => Some((if self.second { Side::Right } else { Side::Left }, self.try_level())),
            _ => None,
        }
    }

    fn hold_level(&self) -> f32 {
        match self.test.step() {
            // (What moved this wheel: less would not be felt.)
            Step::Passed { .. } => self.test.level(),
            _ => 0.0,
        }
    }

    /// Strength's try: the chosen strength, but no harder than a test push.
    pub fn try_level(&self) -> f32 {
        (f32::from(self.saved.tune().strength) / 100.0).min(PULSE_MAX)
    }

    /// `side` as a game's force would go to this wheel.
    fn corrected(&self, side: Side, level: f32) -> f32 {
        let push = if side == Side::Left { -level } else { level };
        if self.saved.invert {
            -push
        } else {
            push
        }
    }

    fn pulse(&mut self, push: f32) {
        self.pulses += 1;
        self.asked = push.abs();
        let number = self.pulses;
        self.out.tell(|i| i.pulse = (number, push));
    }

    /// Every push of ours ends now.
    pub fn hush(&mut self) {
        self.out.tell(|i| i.hold = None);
        self.pulse(0.0);
        self.push = Push::None;
    }

    fn warn(&mut self, now: Instant) {
        self.push = Push::Warning(now + WARNING);
    }

    /// "Go on".
    pub fn go_on(&mut self, now: Instant) {
        if self.stage != Stage::Before {
            return;
        }
        if !self.ready() {
            // (Not lost: it takes effect once the wheel is open.)
            if !std::mem::replace(&mut self.go, true) {
                log("input: go on, kept until the wheel is open");
            }
            return;
        }
        log("input: go on");
        self.stage = Stage::Direction;
        self.warn(now);
    }

    /// "Go on" was pressed and waits for the wheel.
    pub fn waiting(&self) -> bool {
        self.go && self.stage == Stage::Before
    }

    /// Tests: wait, in real time, until the device's thread has caught up with
    /// the screen: opened the wheel (`opening`), seen what it was told, and,
    /// while a push plays, sent it, or finished it once the screen's clock is
    /// past it.
    #[cfg(test)]
    pub fn keep_up(&self, now: Instant, opening: bool) {
        let from = self.out.report().ticks;
        let start = Instant::now();
        loop {
            let r = self.out.report();
            if r.failed.is_some() {
                return;
            }
            let opened = r.caps.is_some() || !opening;
            let seen = r.caps.is_none() || r.ticks >= from + 2;
            let push = match self.push {
                Push::Pushing { until, .. } => {
                    self.asked == 0.0
                        || r.push.as_ref().filter(|p| p.number == self.pulses).is_some_and(|p| {
                            p.done || p.cut.is_some() || (now < until && p.peak >= self.asked * REACHED)
                        })
                }
                _ => true,
            };
            if opened && seen && push {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "the wheel's thread did not catch up in a minute: open {opened}, ticking {seen}, push {push}: {:?}",
                r.push
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The player saw the wheel go there; None: felt nothing.
    pub fn answer(&mut self, saw: Option<Side>, now: Instant) {
        let Push::Asking { moved, .. } = self.push else { return };
        log(&format!("answered: {}", saw.map_or("nothing", Side::name)));
        (self.uncounted, self.repeated, self.stepped) = (false, false, false);
        let level = self.test.level();
        self.test.answer(moved, saw);
        self.stepped = self.test.level() > level;
        match self.test.step() {
            Step::Pulse { .. } => self.warn(now),
            Step::Passed { invert } => {
                self.saved.invert = invert;
                self.saved.min = self.test.floor();
                self.saved.known = self.test.known();
                if self.saved.strength.is_none() || self.saved.strength_auto == Some(true) {
                    (self.saved.strength, self.saved.strength_auto) =
                        (Some(super::engine::STRENGTH_DEFAULT), Some(true));
                }
                log(&match self.saved.min {
                    0 => "weak kicks: sent as they are (no push was seen to leave the wheel still)".into(),
                    min => format!("weak kicks: start at {min}%, where this wheel begins to move"),
                });
                log(&format!("direction found: {}", if invert { "reversed" } else { "left is left" }));
                // (Passed: force is on from here, stopped by F10, whatever
                // becomes of the screens.)
                (self.saved.on, self.saved.tested) = (true, true);
                log(&format!(
                    "passed: wheel force on, strength {}%, {} stops it",
                    self.saved.tune().strength,
                    self.saved.stop.name()
                ));
                self.stage = Stage::StopKey;
                self.warn(now);
            }
            Step::Failed(why) => {
                self.unmoved = why == NOT_MOVED;
                // (A wheel never read is not said to have stood still.)
                let why = match self.ever_read {
                    false if self.unmoved => "no push was felt, and reModel could not see the wheel's position",
                    _ => why,
                };
                self.fail(format!("The test failed: {why}."));
                self.hush();
            }
        }
    }

    /// The steady push ends while the player is asked something.
    pub fn rest(&mut self) {
        if self.stage == Stage::StopKey {
            self.hush();
            self.push = Push::Rested;
        }
    }

    /// Tests: the device's thread stops where it is.
    #[cfg(test)]
    pub fn freeze(&self) {
        self.out.tell(|i| i.freeze = true);
    }

    /// Tests: a machine that runs the device's thread late is no reason to
    /// stop (`Inbox::steady`).
    #[cfg(test)]
    pub fn steady(&self) {
        self.out.tell(|i| i.steady = true);
    }

    /// The same push once more.
    pub fn again(&mut self, now: Instant) {
        let asked = matches!(self.push, Push::Asking { .. } | Push::Rested);
        if asked && matches!(self.stage, Stage::Direction | Stage::StopKey) {
            log("input: push again");
            // (A wheel that did not move gets a stronger one.)
            self.stepped = self.seen() == Some(Seen::Still) && self.test.stronger();
            if self.stepped {
                log(&format!("the wheel hardly moved: stepping up to {:.0}%", self.test.level() * 100.0));
            }
            self.warn(now);
        }
    }

    /// The stop input was chosen (F10: kept as it is, and practised).
    pub fn chose(&mut self, stop: Stop) {
        if self.stage == Stage::StopKey {
            self.saved.stop = stop;
            log(&format!("input: stop with {}", stop.name()));
            self.next();
        }
    }

    /// Past the stop step, with the stop input as it is.
    pub fn next(&mut self) {
        if self.stage == Stage::StopKey {
            self.hush();
            self.stage = Stage::Strength;
        }
    }

    /// Strength's "Try it": a push left, then one right.
    pub fn try_it(&mut self, now: Instant) {
        if self.stage == Stage::Strength && self.push == Push::None {
            self.second = false;
            self.warn(now);
        }
    }

    pub fn set_strength(&mut self, percent: u8) {
        if self.stage == Stage::Strength {
            self.saved.strength = Some(percent.min(super::engine::STRENGTH_MAX));
            self.saved.strength_auto = Some(false);
        }
    }

    /// "Turn wheel force on": what to keep.
    pub fn finish(mut self) -> Option<Saved> {
        (self.stage == Stage::Strength).then(|| {
            self.hush();
            log(&format!("kept on, strength {}%", self.saved.tune().strength));
            self.saved
        })
    }

    /// Time passing. `Err`: the run is over, and why.
    pub fn poll(&mut self, now: Instant, at: At, focused: bool) -> Result<(), Failed> {
        self.out.tell(|i| (i.unfocused, i.steer) = (!focused, at.position));
        if let Some(c) = self.caps().filter(|_| !std::mem::replace(&mut self.said_open, true)) {
            let yes = |b| if b { "yes" } else { "no" };
            let (v, p) = self.usb;
            log(&format!(
                "on {} {v:04x}:{p:04x}: constant {}, autocentre {}, {} effects, open took {} ms",
                self.name,
                yes(c.constant),
                yes(c.autocentre),
                c.effects,
                self.opened.elapsed().as_millis()
            ));
        } else if self.caps().is_none() {
            self.said_open = false;
        }
        if let Some(failed) = self.out.report().failed {
            self.hush();
            return Err(failed);
        }
        if self.waiting() && self.ready() {
            self.go_on(now);
        }
        // (Out of focus nothing plays: the wait starts again once back.)
        if !focused {
            if matches!(self.push, Push::Warning(_) | Push::Pushing { .. } | Push::Holding(_)) {
                if matches!(self.push, Push::Pushing { .. }) {
                    log("push not sent whole: the window lost the focus");
                }
                self.out.tell(|i| i.hold = None);
                self.warn(now);
            }
            return Ok(());
        }
        match self.push {
            Push::Warning(when) if now >= when => {
                if self.stage == Stage::StopKey {
                    self.push = Push::Holding(now);
                    log(&format!("stop-key push: left {:.0}%, steady", self.hold_level() * 100.0));
                    self.hold();
                } else if let Some((side, level)) = self.pushing() {
                    let push = match self.stage {
                        Stage::Direction if side == Side::Left => -level,
                        Stage::Direction => level,
                        _ => self.corrected(side, level),
                    };
                    self.pulse(push);
                    self.before = at.wide;
                    self.pushes += 1;
                    self.read = at.degrees.map(|d| (d, d));
                    self.push = Push::Pushing { until: now + WATCH, from: at.degrees, moved: 0.0 };
                }
            }
            Push::Pushing { until, from, moved } => {
                // (An axis not yet heard from starts where it is first heard.)
                let from = from.or(at.degrees);
                let here = at.degrees.zip(from).map_or(0.0, |(a, b)| a - b);
                let moved = if here.abs() > moved.abs() { here } else { moved };
                self.read = from.zip(at.degrees).or(self.read);
                let sent = if now < until { None } else { self.sent(now >= until + SENT_WAIT) };
                let Some(sent) = sent else {
                    self.push = Push::Pushing { until, from, moved };
                    return Ok(());
                };
                self.log_push(&sent, moved);
                // (One given up on must not turn up in the next warning.)
                if sent.is_err() {
                    self.hush();
                }
                if self.stage == Stage::Direction {
                    self.unsent = sent.is_err();
                    if let Err(why) = sent {
                        // (Not asked about: the same push once more.)
                        self.unsent_in_a_row += 1;
                        if self.unsent_in_a_row >= UNSENT_MOST {
                            self.fail(format!("The push could not be sent: {}.", why.0));
                            self.hush();
                        } else {
                            self.warn(now);
                        }
                        return Ok(());
                    }
                    self.unsent_in_a_row = 0;
                    self.ever_read |= self.read.is_some();
                    (self.since_asked, self.held_over) = (None, None);
                    self.push = Push::Asking { moved, turned: None };
                } else if std::mem::replace(&mut self.second, true) {
                    (self.push, self.second) = (Push::None, false);
                } else {
                    self.warn(now);
                }
            }
            Push::Asking { moved, turned } if self.turns => {
                let turned = self.turned_to(at.wide).map(|s| match turned {
                    Some((was, since)) if was == s => (s, since),
                    _ => (s, now),
                });
                self.push = Push::Asking { moved, turned };
                if turned.is_none() {
                    self.note_held_over(at.wide, now);
                }
                if let Some((side, since)) = turned {
                    if now.duration_since(since) >= TURN_HELD {
                        // (Against what the axis saw during the push: the same
                        // push again, rather than an answer either way.)
                        let saw = (moved.abs() > MOVED_DEGREES).then_some(moved > 0.0);
                        if saw.is_some_and(|right| right != (side == Side::Right)) {
                            log(&format!("input: turned {}, against the axis: pushing again", side.name()));
                            self.uncounted = true;
                            self.warn(now);
                        } else {
                            log(&format!("input: turned {}", side.name()));
                            self.answer(Some(side), now);
                        }
                    }
                }
            }
            Push::Holding(since) if now.duration_since(since) >= HOLD_LONGEST => {
                self.hush();
                self.push = Push::Rested;
            }
            Push::Holding(_) => self.hold(),
            _ => {}
        }
        Ok(())
    }

    /// Whether the push now ending reached the wheel: what was written of it,
    /// or why not. None: not known yet, and there is still time (`last`: none).
    fn sent(&self, last: bool) -> Option<Result<Pushed, (String, Pushed)>> {
        let got = self.out.report().push.filter(|p| p.number == self.pulses);
        match got {
            // (A try at no strength sends nothing.)
            _ if self.asked == 0.0 => Some(Ok(Pushed::default())),
            Some(p) if p.cut.is_some() => Some(Err((p.cut.clone().unwrap_or_default(), p))),
            // (Only a push that has ended is asked about: an answer is never
            // given to one still on its way.)
            Some(p) if p.done && p.peak >= self.asked * REACHED => Some(Ok(p)),
            got if last || got.as_ref().is_some_and(|p| p.done) => {
                let why = match &got {
                    Some(p) if p.done => "it did not reach its strength",
                    Some(_) => "it was too late",
                    None => "the wheel did not answer",
                };
                Some(Err((why.into(), got.unwrap_or_default())))
            }
            _ => None,
        }
    }

    fn log_push(&self, sent: &Result<Pushed, (String, Pushed)>, moved: f32) {
        let side = match (&self.stage, self.pushing()) {
            (Stage::Strength, _) if self.second => "right",
            (Stage::Strength, _) => "left",
            (_, Some((side, _))) => side.name(),
            _ => "?",
        };
        let what = match sent {
            Ok(p) => format!("sent peak {:.1}%, {} uploads", p.peak * 100.0, p.uploads),
            Err((why, p)) => {
                format!("not sent: {why} (peak {:.1}%, {} uploads)", p.peak * 100.0, p.uploads)
            }
        };
        let axis = match self.read {
            Some((a, b)) => format!("axis moved {moved:.1} degrees ({a:.1} to {b:.1})"),
            None => "axis not read".into(),
        };
        log(&format!("push {} {side} {:.0}%: {what}, {axis}", self.pushes, self.asked * 100.0));
    }

    /// Ask for the steady push once more (it ends if we stop asking).
    fn hold(&mut self) {
        let push = self.corrected(Side::Left, self.hold_level());
        self.out.tell(|i| i.hold = Some((Instant::now(), push)));
    }
}

impl Drop for FirstRun {
    fn drop(&mut self) {
        // (Passed and failed are said where they happen.)
        if !matches!(self.stage, Stage::Failed(_)) && !self.saved.tested {
            log(&format!("left at step {} of 4", self.at() + 1));
        }
    }
}
