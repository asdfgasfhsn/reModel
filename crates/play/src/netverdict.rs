//! What a network game says about itself (docs/play.md, "The network
//! badge and panel"): the verdict (is the link fine, and if not, which
//! machine is the cause), the counters kept in every network game, and the
//! texts made from them: the `net.txt` of a report, the perf-log lines.
//!
//! The verdict is a pure function of facts this machine has, each the same
//! measure on every machine (docs/hw/link-board.md 12.10): every machine's
//! held share (its own and the ones the peers send, all over the same 4 s) and
//! its frames made against the frames due with its waits left out (so a slow
//! machine reads low on every screen, and one held by it does not); the
//! lateness of the records (the pairs' half-sums, which no machine's speed or
//! schedule moves); each machine's schedule against this one's (the offset);
//! and the wait in progress. A network verdict needs lateness evidence, a slow
//! one a machine that makes too few frames, an ahead or lining-up one an
//! offset.

use std::collections::VecDeque;
use std::fmt::Write as _;

/// Speed (percent of the arcade clock) under which the session is slow, and the share of its
/// frames due (percent) under which a machine is the slow one.
pub const SLOW_BELOW: f64 = 98.5;
/// Held share (percent) from which a machine is called held, and from which it shows red.
pub const HELD_NOTE: f64 = 10.0;
pub const HELD_RED: f64 = 30.0;
/// A machine whose schedule is at least this many frames ahead of the furthest behind, and held,
/// runs ahead; under it, a held machine ahead by an offset the schedule slip acts on
/// (`pacing::Slip::LEAST`) is being lined up.
pub const LEAD_MIN: f64 = 0.5;
/// A wait in progress this long (s) is records not coming at all (the panel's "Waiting for" too).
pub const SILENT_S: f64 = 0.25;
/// Boundaries in the strip: ten seconds at the arcade clock.
pub const STRIP: usize = 575;

/// The start of a session, in boundaries (ten seconds at the arcade clock), in which no verdict
/// is shown: the windows it is read from (held share 4 s, speed and frames made 5 s, the
/// lateness) and a steady offset between two machines starting apart all settle in it.
pub const WARM: u64 = STRIP as u64;

/// Whether `boundaries` passed is still the start.
pub fn warming(boundaries: u64) -> bool {
    boundaries < WARM
}

/// One other machine, as this one sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    /// Its host index in the session (stable when another host leaves).
    pub host: usize,
    pub name: String,
    /// The share of its boundaries it says it held (percent, the last 4 s).
    pub held_pct: f64,
    /// Its frames made against due, its waits left out (percent), as it says.
    pub made_pct: Option<f64>,
    /// How far its schedule is ahead of the machine furthest behind, ms (None: not measured).
    pub lead_ms: Option<f64>,
    /// The longest stop of its game of the last few seconds, s, as it says
    /// (`linknet::driver::STOP_MIN`; issue #54).
    pub stopped_s: Option<f64>,
}

/// What [`decide`] reads.
#[derive(Clone, Debug)]
pub struct Input<'a> {
    /// The session's speed, percent of the arcade clock, once measured.
    pub speed: Option<f64>,
    /// This machine's emulation time per frame, ms, and its redraws a second (for the wording of
    /// a slow machine's line).
    pub emulate_ms: Option<f64>,
    pub redraws: Option<f64>,
    /// This machine's host index in the session (ties between machines go to the lowest).
    pub host: usize,
    /// This machine's held share (percent, the last 4 s: the measure the peers send), its frames
    /// made against due, and how far its schedule is ahead of the furthest behind (ms).
    pub held_pct: f64,
    pub made_pct: Option<f64>,
    pub lead_ms: Option<f64>,
    /// The longest stop of this machine's game of the last few seconds, s.
    pub stopped_s: Option<f64>,
    /// How long the boundary now held has waited, s.
    pub waiting_s: Option<f64>,
    /// D now.
    pub delay: usize,
    /// The worst pair: the D its half-sum needs (unclamped) and the half-sum, frames.
    pub need: Option<(usize, f64)>,
    /// The pair whose records of the last 5 s came latest beyond the D of those seconds (the
    /// least), of every pair of the session.
    pub spike: Option<Spike>,
    pub peers: &'a [Machine],
    /// The game's frame period, ms.
    pub frame_ms: f64,
    /// How far this machine's schedule was moved later in the last ten seconds, ms: the correction in
    /// progress (for the line that says the machines are being lined up), not the session's total.
    pub slip_ms: f64,
}

/// A pair of machines whose records came later than D covered: the largest half-sum of the last
/// 5 s (ms), from the rows every machine sends, so every machine finds the same pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spike {
    pub a: Who,
    pub b: Who,
    pub worst_ms: f64,
}

/// An emulation time a frame (ms) under which a machine that still makes too few frames is not
/// held up by its CPU: over half the arcade's frame period it might be.
pub const FAST_EMULATION_MS: f64 = 1000.0 / 57.52 * 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fine,
    Ahead,
    Slow,
    /// A machine's game stopped for a moment (issue #54): no slowness, no network.
    Stopped,
    Network,
}

/// Which verdict, finer than its [`Kind`]: each has its own line, and a change between two of the
/// same kind is a change (it settles and is logged).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    /// Fine.
    Fine,
    Alone,
    /// A machine a little ahead, the schedule slip moving it.
    Lining,
    /// Held, or slow, with no cause found yet.
    Settling,
    /// Ahead.
    Ahead,
    /// Slow.
    Slow,
    /// A machine's game stopped for a moment, and every machine waited for it.
    Stopped,
    /// Network: the link needs more D than is set.
    Late,
    /// Network: records beyond what D covers, now and then.
    Spikes,
    /// Network: no records for a while.
    Silent,
}

/// The machine a verdict is about: this one, or another by its host index in the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Me,
    Peer(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub kind: Kind,
    pub case: Case,
    pub who: Option<Who>,
    /// The last row of the Network section: "Ahead", "Slow", "Network" or "Others".
    pub label: &'static str,
    pub row: String,
    /// The badge's cause, "" when fine.
    pub cause: String,
    /// The sentence of the report and the log.
    pub line: String,
}

impl Verdict {
    pub fn wrong(&self) -> bool {
        self.kind != Kind::Fine
    }

    /// What tells two verdicts apart (a change of it settles, and is logged).
    pub fn key(&self) -> (Case, Option<Who>) {
        (self.case, self.who)
    }

    /// The verdict before there is one.
    pub fn starting() -> Verdict {
        fine(Case::Fine, "level".into(), "Network starting.".into())
    }
}

fn fine(case: Case, row: String, line: String) -> Verdict {
    Verdict { kind: Kind::Fine, case, who: None, label: "Others", row, cause: String::new(), line }
}

fn network(case: Case, row: String, cause: String, line: String) -> Verdict {
    Verdict { kind: Kind::Network, case, who: None, label: "Network", row, cause, line }
}

fn who_name(i: &Input, w: Who, cap: bool) -> String {
    match w {
        Who::Me if cap => "This machine".into(),
        Who::Me => "this machine".into(),
        Who::Peer(h) => i.peers.iter().find(|m| m.host == h).map_or_else(|| p(h), |m| m.name.clone()),
    }
}

/// Frames of `ms`, of `i`'s game.
fn frames(i: &Input, ms: f64) -> f64 {
    ms / i.frame_ms
}

/// The status while this machine waits `secs` for records: "Waiting for P1" (the one other
/// machine, or "the other players"), with the seconds from 2 s on, so a long wait (the silence
/// timeout is 12 s) says it is going on and for how long.
pub fn waiting_text(others: &[&str], secs: f64) -> String {
    let who = match others {
        [p] => (*p).to_string(),
        _ => "the other players".to_string(),
    };
    if secs >= 2.0 {
        format!("Waiting for {who} · {secs:.0} s")
    } else {
        format!("Waiting for {who}")
    }
}

/// The verdict for `i`, in this order:
///
/// 1. Network, no records: a wait in progress of [`SILENT_S`] or more. First, so that figures
///    gone stale (a machine the others have dropped, which sits on its last frame) never read
///    as a machine that is slow.
/// 2. Slow: the session is under [`SLOW_BELOW`] percent speed and a machine makes under
///    [`SLOW_BELOW`] percent of its frames due: the one making fewest is named, on every machine.
///    A stop is left out of the frames made (see 3), so a pause is never slowness.
/// 3. Paused (`Kind::Stopped`): a machine's game ran nothing for `linknet::driver::STOP_MIN` or more in the last
///    few seconds (a stalled PC; every machine waited for it, as lockstep requires): the one
///    stopped longest is named with the stop's length, on every machine. The stop is left out of
///    its frames made against due (as a wait is), so it never reads as slow (issue #54); a
///    machine slow all the time still is (1).
/// 4. With the session slow or a machine held on over [`HELD_NOTE`] percent: Network when the
///    worst pair's half-sum needs more D than is set.
/// 5. With the session slow or a machine held: Network spikes when records of any pair of the
///    last 5 s came later than the D of those seconds covered. (Before Ahead: a machine whose
///    own pairs are clean, waiting for two that wait for each other, is ahead of them because of
///    the network.)
/// 6. With a machine held on over [`HELD_NOTE`] percent, the one held most: ahead when its
///    schedule is [`LEAD_MIN`] frames or more ahead of the furthest behind.
/// 7. With a machine held: lining up when the one held most is ahead by an offset the slip acts
///    on; else (or slow) settling, no cause found yet.
/// 8. Otherwise fine.
pub fn decide(i: &Input) -> Verdict {
    // Alone (the others have left) there is no one to wait for or be ahead of.
    if i.peers.is_empty() {
        return fine(Case::Alone, "alone".into(), "Racing on alone.".into());
    }
    if let Some(w) = i.waiting_s.filter(|w| *w >= SILENT_S) {
        let whose = match i.peers {
            [p] => format!("{}'s", p.name),
            _ => "the others'".to_string(),
        };
        return network(
            Case::Silent,
            format!("no records for {w:.1} s"),
            format!("No records for {w:.0} s"),
            format!(
                "No records: this machine has waited {w:.1} s for {whose}. The network, or a machine that has stopped."
            ),
        );
    }
    let slow = i.speed.filter(|s| *s < SLOW_BELOW);
    if let Some(speed) = slow {
        // Every machine's figure as the peers have it (whole percent, `wire::Data::made_pct`),
        // this one's too, and a tie to the lowest host: every machine names the same one.
        let mut made = vec![(i.host, Who::Me, i.made_pct.map(|m| f64::from(linknet::wire::made_byte(m))))];
        made.extend(i.peers.iter().map(|m| (m.host, Who::Peer(m.host), m.made_pct)));
        let fewest = made
            .into_iter()
            .filter_map(|(h, w, m)| Some((h, w, m.filter(|m| *m < SLOW_BELOW)?)))
            .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        if let Some((_, who, made)) = fewest {
            return slow_verdict(i, who, speed, made);
        }
    }
    if let Some(v) = stopped(i) {
        return v;
    }
    let worst_held = i.peers.iter().map(|p| p.held_pct).fold(i.held_pct, f64::max);
    let held = worst_held > HELD_NOTE;
    if slow.is_some() || held {
        if let Some((need, half)) = i.need.filter(|n| n.0 > i.delay) {
            return network(
                Case::Late,
                format!("needs D {need} · D {}", i.delay),
                format!("Network slow · needs D {need}"),
                format!(
                    "The network is slower than D allows: the records arrive {half:.2} frames late both ways, which needs D = {need}, and D is {}; {worst_held:.0}% of frames are held.",
                    i.delay
                ),
            );
        }
        if let Some(v) = spikes(i, worst_held) {
            return v;
        }
    }
    if held {
        // The machine held most (this one on a tie), and how far ahead it is.
        let (who, h, lead) = i
            .peers
            .iter()
            .map(|m| (Who::Peer(m.host), m.held_pct, m.lead_ms))
            .fold((Who::Me, i.held_pct, i.lead_ms), |a, b| if b.1 > a.1 { b } else { a });
        let name = who_name(i, who, false);
        if let Some(lead) = lead.filter(|l| frames(i, *l) >= LEAD_MIN) {
            let f = frames(i, lead);
            let line = match who {
                Who::Me => format!(
                    "This machine runs ahead of the others by {f:.1} frames (held {h:.0}%, makes {} of its frames due): check its pacing. Network fine.",
                    i.made_pct.map_or("-".into(), |m| format!("{m:.0}%"))
                ),
                Who::Peer(_) => format!("{name} runs ahead by {f:.1} frames (held {h:.0}%): check its pacing. Network fine."),
            };
            let cause = match who {
                Who::Me => "This machine ahead · check its pacing".to_string(),
                Who::Peer(_) => format!("{name} ahead · check its pacing"),
            };
            return Verdict {
                kind: Kind::Ahead,
                case: Case::Ahead,
                who: Some(who),
                label: "Ahead",
                row: format!("{name} · held {h:.0}% · +{f:.1}"),
                cause,
                line,
            };
        }
        if let Some(lead) = lead.filter(|l| *l >= crate::pacing::Slip::LEAST.as_secs_f64() * 1000.0) {
            let cap = who_name(i, who, true);
            // The slip is this machine's own: its figure goes only with a line about this machine.
            let line = match who {
                Who::Me if i.slip_ms >= 1.0 => format!(
                    "{cap} is a little ahead ({lead:.0} ms, held {h:.0}%); lining the machines up (schedule moved {:.0} ms in the last 10 s).",
                    i.slip_ms
                ),
                Who::Me => format!("{cap} is a little ahead ({lead:.0} ms, held {h:.0}%)."),
                Who::Peer(_) => {
                    format!("{cap} is a little ahead ({lead:.0} ms, held {h:.0}%); the machines are lining up.")
                }
            };
            return fine(Case::Lining, format!("lining up · {name} held {h:.0}%"), line);
        }
    }
    if slow.is_some() || held {
        // Held with no cause found, or slow while a machine's frames made are not known yet: not
        // "fine", though nothing is shown as wrong yet. (Slow with every machine making its
        // frames and nothing held is a passing dip: the network is fine and no machine is short.)
        let unknown = i.made_pct.is_none() || i.peers.iter().any(|p| p.made_pct.is_none());
        let line = match slow {
            _ if held => format!("Settling: {worst_held:.0}% of frames held, no cause found yet."),
            Some(s) if unknown => format!("Settling: this machine makes {s:.0}% of the frames, no cause found yet."),
            _ => {
                return fine(
                    Case::Fine,
                    format!("level · held {worst_held:.0}%"),
                    format!("Network fine: {worst_held:.1}% of frames held."),
                )
            }
        };
        return fine(Case::Settling, format!("level · held {worst_held:.0}%"), line);
    }
    fine(
        Case::Fine,
        format!("level · held {worst_held:.0}%"),
        format!("Network fine: {worst_held:.1}% of frames held."),
    )
}

/// Stopped, when a machine's game stopped in the last few seconds: the longest stop (a tie to the
/// lowest host).
fn stopped(i: &Input) -> Option<Verdict> {
    let mut all = vec![(i.host, Who::Me, i.stopped_s)];
    all.extend(i.peers.iter().map(|m| (m.host, Who::Peer(m.host), m.stopped_s)));
    let (_, who, secs) = all
        .into_iter()
        .filter_map(|(h, w, s)| Some((h, w, s?)))
        .max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.cmp(&a.0)))?;
    let name = who_name(i, who, false);
    let cap = who_name(i, who, true);
    let line = match who {
        Who::Me => format!(
            "{cap} paused for {secs:.1} s (its program didn't run; often background software): the others waited for it. Not counted as slowness; if it happens often, look at what else this machine runs."
        ),
        Who::Peer(_) => format!(
            "{cap} paused for {secs:.1} s (its program didn't run; often background software): every machine waited for it. Not counted as slowness; its own screen says the same."
        ),
    };
    Some(Verdict {
        kind: Kind::Stopped,
        case: Case::Stopped,
        who: Some(who),
        label: "Paused",
        row: format!("{name} · paused {secs:.1} s"),
        cause: format!("{cap} paused for {secs:.1} s"),
        line,
    })
}

/// Network spikes, when records of the last seconds came later than D covered.
fn spikes(i: &Input, worst_held: f64) -> Option<Verdict> {
    let s = i.spike?;
    // With two machines there is one pair: naming it says nothing.
    let between = match i.peers {
        [_] => String::new(),
        _ => format!(" between {} and {}", who_name(i, s.a, false), who_name(i, s.b, false)),
    };
    Some(network(
        Case::Spikes,
        format!("up to {:.0} ms late · D {}", s.worst_ms, i.delay),
        format!("Network spikes · up to {:.0} ms late", s.worst_ms),
        format!(
            "Network spikes: records{between} came up to {:.0} ms late both ways in the last 5 s, later than D covered (D = {} now); this machine makes {} of the frames, {worst_held:.0}% are held.",
            s.worst_ms,
            i.delay,
            i.speed.map_or("-".into(), |s| format!("{s:.0}%"))
        ),
    ))
}

/// The Slow verdict about `who`, who makes `made` percent of its frames, the session at `speed`.
fn slow_verdict(i: &Input, who: Who, speed: f64, made: f64) -> Verdict {
    let (row, cause, line) = match who {
        Who::Me => {
            let ms = i.emulate_ms.map_or(String::new(), |m| format!(" · {m:.1} ms"));
            let others = match i.peers {
                [p] => p.name.clone(),
                _ => "the others".to_string(),
            };
            let verb = if i.peers.len() == 1 { "waits" } else { "wait" };
            // Fast emulation: its emulation does not hold it down, so what paces its frames
            // (the main thread kept from them by drawing, presenting, the compositor) is suspected.
            let line = match i.emulate_ms.filter(|m| *m < FAST_EMULATION_MS) {
                Some(m) => {
                    let redraws = i.redraws.map_or(String::new(), |r| format!(", {r:.0} redraws a second"));
                    format!(
                        "This machine makes {made:.0}% of its frames due ({m:.1} ms a frame{redraws}): its emulation is fast, so check its display or pacing. {others} {verb}."
                    )
                }
                None => {
                    let each = i.emulate_ms.map_or(String::new(), |m| format!("{m:.1} ms a frame, "));
                    format!("This machine is too slow ({each}{made:.0}% of its frames due): {others} {verb}.")
                }
            };
            (format!("this machine · {speed:.1}%{ms}"), format!("This machine too slow · {speed:.0}% speed"), line)
        }
        Who::Peer(h) => {
            let m = i.peers.iter().find(|m| m.host == h).expect("a peer of the input");
            (
                format!("{} · {speed:.1}% speed · makes {made:.0}%", m.name),
                format!("{} too slow · {speed:.0}% speed", m.name),
                format!(
                    "{} is too slow (it makes {made:.0}% of its frames due, {speed:.0}% speed): this machine waits for it. Its own screen says why.",
                    m.name
                ),
            )
        }
    };
    Verdict { kind: Kind::Slow, case: Case::Slow, who: Some(who), label: "Slow", row, cause, line }
}

/// Each machine's schedule ahead of the one furthest behind, ms: this machine's first, then by
/// `offsets` (this machine's offset against each other, ms, positive when this one is ahead; None:
/// not measured) in the same order.
pub fn leads_ms(offsets: &[Option<f64>]) -> (f64, Vec<Option<f64>>) {
    // Where each schedule is against this machine's (later is behind).
    let pos: Vec<Option<f64>> = offsets.iter().map(|o| o.map(|o| -o)).collect();
    let low = pos.iter().flatten().copied().fold(0.0, f64::min);
    (-low, pos.into_iter().map(|x| x.map(|x| x - low)).collect())
}

/// A value smoothed over the samples it is fed (an exponential average).
#[derive(Clone, Copy, Debug, Default)]
pub struct Smooth(Option<f64>);

impl Smooth {
    /// The time constant, seconds: 0.1 of the way per sample at the arcade's 57.52 Hz.
    pub const TAU: f64 = 0.165;

    /// A sample `dt` seconds after the last: the average moves by `1 - exp(-dt / TAU)` of the way.
    pub fn feed(&mut self, v: f64, dt: f64) -> f64 {
        let a = 1.0 - (-dt.max(0.0) / Self::TAU).exp();
        let n = self.0.map_or(v, |o| o + (v - o) * a);
        self.0 = Some(n);
        n
    }
    pub fn get(&self) -> Option<f64> {
        self.0
    }
}

/// The session's speed from the frames made: percent of the arcade clock over the last
/// `SPAN` seconds, once at least `MIN` seconds are held.
#[derive(Default)]
pub struct SpeedMeter {
    samples: VecDeque<(f64, u64)>,
}

impl SpeedMeter {
    pub const SPAN: f64 = 5.0;
    pub const MIN: f64 = 2.0;

    pub fn sample(&mut self, at: f64, frames: u64) {
        if self.samples.back().is_some_and(|b| at - b.0 < 0.25) {
            return;
        }
        self.samples.push_back((at, frames));
        while self.samples.len() > 1 && at - self.samples[1].0 >= Self::SPAN {
            self.samples.pop_front();
        }
    }

    pub fn percent(&self, fps: f64) -> Option<f64> {
        let (a, b) = (self.samples.front()?, self.samples.back()?);
        (b.0 - a.0 >= Self::MIN).then(|| (b.1.saturating_sub(a.1)) as f64 / (b.0 - a.0) / fps * 100.0)
    }
}

/// Holds counted in every network game (a fixed-size record, kept without `--perf-log`).
#[derive(Clone, Debug, Default)]
pub struct Holds {
    /// Holds of 1 to 2 ms, 2 to 5, 5 to 17, and over 17 ms.
    pub buckets: [u64; 4],
    /// The longest holds as (frame, ms), longest first.
    pub longest: Vec<(u64, f32)>,
    /// A hold's length per boundary of the last ten seconds, in tenths of a millisecond (0: none).
    pub strip: VecDeque<u16>,
}

impl Holds {
    const LONGEST: usize = 12;

    /// A boundary passed at `frame` after holding `held` (None: it did not wait, or not as long as a hold).
    pub fn note(&mut self, frame: u64, held: Option<f64>) {
        if self.strip.len() >= STRIP {
            self.strip.pop_front();
        }
        self.strip.push_back(held.map_or(0, |ms| (ms * 10.0).clamp(1.0, 65535.0) as u16));
        let Some(ms) = held else { return };
        let b = match ms {
            m if m < 2.0 => 0,
            m if m < 5.0 => 1,
            m if m < 17.0 => 2,
            _ => 3,
        };
        self.buckets[b] += 1;
        let at = self.longest.iter().position(|l| (l.1 as f64) < ms).unwrap_or(self.longest.len());
        if at < Self::LONGEST {
            self.longest.insert(at, (frame, ms as f32));
            self.longest.truncate(Self::LONGEST);
        }
    }

    /// Boundaries of the strip that were held.
    pub fn strip_held(&self) -> usize {
        self.strip.iter().filter(|v| **v > 0).count()
    }
}

/// A delay change as it happened.
#[derive(Clone, Debug)]
pub struct DelayRec {
    pub from: u64,
    pub old: usize,
    pub new: usize,
    pub why: String,
}

/// What the overlay's Network section and the badge draw, made each redraw.
#[derive(Clone, Debug)]
pub struct Panel {
    pub verdict: Verdict,
    pub players: usize,
    pub delay: usize,
    pub auto: bool,
    /// How D follows the network (the session host's choice).
    pub profile: linknet::Profile,
    pub at_limit: bool,
    pub held_pct: f64,
    pub held_count: usize,
    pub rtt_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub strip: Vec<u16>,
    pub speed: Option<f64>,
    /// The boundary has been held a quarter second or more, for this machine.
    pub waiting: Option<String>,
}

/// One machine's row of `net.txt`: names are written P1 to P8 by host.
#[derive(Clone, Debug)]
pub struct Row {
    pub host: usize,
    pub me: bool,
    pub role: &'static str,
    pub held_pct: f64,
    pub lead: f64,
    pub rtt_ms: Option<f64>,
}

/// Everything `net.txt` is made of.
pub struct Report<'a> {
    pub version: &'a str,
    pub proto: u8,
    /// The game's frames a second.
    pub fps: f64,
    pub game: &'a str,
    pub secs: f64,
    pub frame: u64,
    pub speed: Option<f64>,
    pub panel: &'a Panel,
    pub rows: &'a [Row],
    /// The automatic D's range (None: D is fixed).
    pub auto_range: Option<(usize, usize)>,
    pub delays: &'a [DelayRec],
    pub holds: &'a Holds,
    pub boundaries: u64,
    pub stalls: u64,
    pub stall_secs: f64,
    pub longest_ms: f64,
    /// This machine's stops (its game ran nothing for a moment): how many, and their time, s.
    pub stops: (u64, f64),
    pub waited_for: Option<usize>,
    pub audio: Option<AudioNote>,
    pub sent: (u64, u64),
    pub received: (u64, u64),
    pub resends: u64,
    pub dups: u64,
    pub bad: u64,
    /// Names of the hosts by index, for the anonymising: P-number is host + 1.
    pub names: &'a [String],
    /// What the lateness says the link needs ([`late_txt`]).
    pub late: &'a [String],
}

/// The audio's side, for the report.
#[derive(Clone, Copy, Debug)]
pub struct AudioNote {
    pub queued_ms: f64,
    pub aim_ms: f64,
    pub underruns: u64,
    pub step: f64,
}

impl From<crate::overlay::Audio> for AudioNote {
    fn from(a: crate::overlay::Audio) -> AudioNote {
        AudioNote { queued_ms: a.queued * 1000.0, aim_ms: a.aim * 1000.0, underruns: a.underruns, step: a.ratio }
    }
}

fn p(host: usize) -> String {
    format!("P{}", host + 1)
}

/// The report's wording of a sentence: the players' names are P-numbers.
/// Only whole words are names, so a player called "a" leaves the rest of
/// the sentence readable; and it is one pass, so what was put in is never
/// taken for a name.
pub fn anonymised(s: &str, names: &[String], me: usize) -> String {
    let mut wanted: Vec<(&str, usize)> = vec![("This machine", me), ("this machine", me)];
    wanted.extend(names.iter().enumerate().filter(|(h, n)| *h != me && !n.is_empty()).map(|(h, n)| (n.as_str(), h)));
    // Longest first, so a name that holds another is replaced whole.
    wanted.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut out = String::with_capacity(s.len());
    let mut before = None;
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let hit = wanted.iter().find(|(n, _)| {
            rest.strip_prefix(n).is_some_and(|after| {
                !(letter(before) && letter(n.chars().next()))
                    && !(letter(n.chars().next_back()) && letter(after.chars().next()))
            })
        });
        let len = match hit {
            Some((n, h)) => {
                out.push_str(&p(*h));
                n.len()
            }
            None => {
                out.push(c);
                c.len_utf8()
            }
        };
        before = rest[..len].chars().next_back();
        rest = &rest[len..];
    }
    out
}

fn pitch(step: f64) -> String {
    format!("{:+.1}%", (step - 1.0) * 100.0)
}

/// `net.txt`: the session's network record, in a form a person can read.
pub fn net_txt(r: &Report) -> String {
    let me = r.rows.iter().find(|x| x.me).map_or(0, |x| x.host);
    let mut t = String::new();
    let _ = writeln!(t, "reModel {} network link play, protocol {}", r.version, r.proto);
    let _ = writeln!(
        t,
        "game {}, {} players, this machine: {} ({})",
        r.game,
        r.panel.players,
        p(me),
        r.rows.iter().find(|x| x.me).map_or("", |x| x.role)
    );
    let _ = writeln!(t, "session {:.0} min {:.0} s, frame {}", (r.secs / 60.0).floor(), r.secs % 60.0, r.frame);
    let _ = writeln!(t, "verdict  {}", anonymised(&r.panel.verdict.line, r.names, me));
    let _ = writeln!(t);
    let _ = writeln!(t, "machine  role    held    lead   round trip");
    for x in r.rows {
        let _ = writeln!(
            t,
            "{:<9}{:<8}{:>4.0}%  {:>+6.1}   {}",
            format!("{}{}", p(x.host), if x.me { " *" } else { "" }),
            x.role,
            x.held_pct,
            x.lead,
            if x.me { "-".to_string() } else { x.rtt_ms.map_or("?".to_string(), |v| format!("{v:.0} ms")) }
        );
    }
    let _ = writeln!(
        t,
        "this machine's speed {}",
        r.speed.map_or("not measured".to_string(), |s| format!("{s:.1}% of the arcade clock"))
    );
    let _ = writeln!(t);
    let d = r.panel.delay;
    let _ = writeln!(
        t,
        "delay    {}, now {d} ({:.0} ms)",
        match r.auto_range {
            Some((lo, hi)) => format!("automatic ({}) {lo}..{hi}", r.panel.profile.name()),
            None => "fixed".to_string(),
        },
        d as f64 * 1000.0 / r.fps
    );
    for c in r.delays {
        let _ = writeln!(t, "  frame {:>6}   {} -> {}   {}", c.from, c.old, c.new, anonymised(&c.why, r.names, me));
    }
    for l in r.late {
        let _ = writeln!(t, "{l}");
    }
    let h = r.holds;
    let _ = writeln!(
        t,
        "holds    {} of {} boundaries ({:.1}%), {:.1} s in all, longest {:.1} ms",
        r.stalls,
        r.boundaries,
        r.stalls as f64 * 100.0 / r.boundaries.max(1) as f64,
        r.stall_secs,
        r.longest_ms
    );
    if r.stops.0 > 0 {
        let _ = writeln!(
            t,
            "stops    {}, {:.1} s in all (this machine's game ran nothing; the others waited)",
            r.stops.0, r.stops.1
        );
    }
    let under1 = r.boundaries.saturating_sub(h.buckets.iter().sum::<u64>());
    let _ = writeln!(
        t,
        "  by length  under 1 ms {under1}   1-2 ms {}   2-5 ms {}   5-17 ms {}   over 17 ms {}",
        h.buckets[0], h.buckets[1], h.buckets[2], h.buckets[3]
    );
    if !h.longest.is_empty() {
        let l: Vec<String> = h.longest.iter().map(|(f, ms)| format!("{ms:.1} ms at {f}")).collect();
        let _ = writeln!(t, "  longest    {}", l.join(", "));
    }
    if let Some(w) = r.waited_for.filter(|_| r.stalls > 0) {
        let _ = writeln!(t, "  waited for {} ({} holds)", p(w), r.stalls);
    }
    match r.audio {
        Some(a) => {
            let _ = writeln!(
                t,
                "audio    queue {:.0} ms (aim {:.0}), underruns {}, step {:.4} over the arcade clock ({})",
                a.queued_ms,
                a.aim_ms,
                a.underruns,
                a.step,
                pitch(a.step)
            );
        }
        None => {
            let _ = writeln!(t, "audio    none");
        }
    }
    let _ = writeln!(
        t,
        "traffic  sent {} packets {}, received {} packets {}; resend timer fired {}, duplicates {}, malformed {}",
        r.sent.0,
        bytes(r.sent.1),
        r.received.0,
        bytes(r.received.1),
        r.resends,
        r.dups,
        r.bad
    );
    t
}

fn bytes(n: u64) -> String {
    if n < 1 << 10 {
        format!("{n} B")
    } else if n < 1 << 20 {
        format!("{:.1} kB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / (1u64 << 20) as f64)
    }
}

fn pair_text(pairs: &[linknet::late::Pair]) -> String {
    if pairs.is_empty() {
        return "-".into();
    }
    pairs.iter().map(|x| format!("{}-{} {:.2}", p(x.a), p(x.b), x.half)).collect::<Vec<_>>().join(" ")
}

fn opt(x: Option<usize>) -> String {
    x.map_or("-".into(), |x| x.to_string())
}

/// The perf-log's line a second of what the lateness says (docs/hw/link-board.md 12.10): D in
/// force, the target (the D the pairs need), the delay profile, each pair's half-sum (the
/// profile's percentile, frames) and this machine's offset against each other one (ms, positive:
/// this one ahead).
pub fn late_line(
    stamp: &str,
    d: usize,
    need: &linknet::Need,
    profile: linknet::Profile,
    offsets: &[(usize, f64)],
) -> String {
    let off: Vec<String> = offsets.iter().map(|(h, ms)| format!("{} {ms:+.1}", p(*h))).collect();
    format!(
        "{stamp}late          D {d} target {} profile {} pairs {} offset {}",
        opt(need.target),
        profile.name(),
        pair_text(&need.pairs),
        if off.is_empty() { "-".into() } else { off.join(" ") }
    )
}

/// The lateness section of `net.txt`: the target and the profile, the pairs, and per other
/// machine the offset and the histogram of half-sums (whole frames).
pub fn late_txt(
    need: &linknet::Need,
    profile: linknet::Profile,
    offsets: &[(usize, f64)],
    hists: &[(usize, linknet::late::Hist)],
) -> Vec<String> {
    let t = profile.tuning();
    let mut v = vec![format!(
        "lateness target D {} ({}: the {:.0}th percentile of the half-sum); pairs (half-sum, frames) {}",
        opt(need.target),
        profile.name(),
        t.pct * 100.0,
        pair_text(&need.pairs)
    )];
    for (h, hist) in hists {
        let b: Vec<String> = hist
            .0
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .map(|(k, n)| format!("{} {n}", linknet::late::Hist::label(k)))
            .collect();
        let off = offsets.iter().find(|o| o.0 == *h).map_or("-".into(), |o| format!("{:+.1} ms", o.1));
        v.push(format!(
            "  with {}  offset {off}; half-sums by frames  {}",
            p(*h),
            if b.is_empty() { "none yet".into() } else { b.join("   ") }
        ));
    }
    v
}

/// The perf-log's line a second.
#[allow(clippy::too_many_arguments)]
pub fn perf_net_line(
    stamp: &str,
    frame: u64,
    panel: &Panel,
    lead: f64,
    queued_ms: f64,
    step: f64,
    underruns: u64,
    extra: &str,
) -> String {
    format!(
        "{stamp}net           frame {frame} D {} held {:.1}% lead {lead:+.1} rtt {} p95 {} queued_ms {queued_ms:.0} audio_step {step:.4} underruns {underruns} {extra}",
        panel.delay,
        panel.held_pct,
        panel.rtt_ms.map_or("-".to_string(), |v| format!("{v:.1}")),
        panel.p95_ms.map_or("-".to_string(), |v| format!("{v:.1}")),
    )
}

/// A change of D in words (`--perf-log`'s `delay` line, net.txt): lowered ("calm") or raised,
/// what the lateness asked for (the delay rule's reason, when this machine knows it), then
/// the held share (not a reason: the delay rule does not read it).
pub fn delay_why(lower: bool, late: Option<String>, held: &str) -> String {
    let head = if lower { "calm" } else { "raised" };
    match late {
        Some(l) => format!("{head}: {l}; {held}"),
        None => format!("{head}; {held}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: f64 = 1000.0 / model2::pacing::FPS;

    #[test]
    fn a_short_name_is_replaced_only_where_it_stands_alone() {
        let names: Vec<String> = ["Alex", "a", "P1", "Sam", "Sam B"].map(String::from).to_vec();
        let f = |s: &str| anonymised(s, &names, 0);
        assert_eq!(f("waiting for a: late packets"), "waiting for P2: late packets");
        assert_eq!(f("This machine waits for P1"), "P1 waits for P3");
        assert_eq!(f("Sam B's packets, then Sam's"), "P5's packets, then P4's");
        assert_eq!(f("Samples from Sam, caf\u{e9}"), "Samples from P4, caf\u{e9}");
    }

    #[test]
    fn a_delay_change_names_the_lateness_first_and_the_held_share_after() {
        let late = || Some("the lateness asks for 4 (Alex and P2: 2.50 frames)".to_string());
        assert_eq!(
            delay_why(true, late(), "this machine held 0% of 4 s"),
            "calm: the lateness asks for 4 (Alex and P2: 2.50 frames); this machine held 0% of 4 s"
        );
        assert_eq!(
            delay_why(false, late(), "P2 held 12% of 4 s"),
            "raised: the lateness asks for 4 (Alex and P2: 2.50 frames); P2 held 12% of 4 s"
        );
        assert_eq!(delay_why(false, None, "P2 held 12% of 4 s"), "raised; P2 held 12% of 4 s");
    }

    /// A peer held `held`%, making `made`% of its frames, `lead` frames ahead of the furthest behind.
    fn peer_at(host: usize, name: &str, held: f64, made: f64, lead: f64) -> Machine {
        Machine {
            host,
            name: name.into(),
            held_pct: held,
            made_pct: Some(made),
            lead_ms: Some(lead * F),
            stopped_s: None,
        }
    }

    fn peer(name: &str, held: f64, made: f64, lead: f64) -> Machine {
        peer_at(1, name, held, made, lead)
    }

    fn input<'a>(peers: &'a [Machine]) -> Input<'a> {
        Input {
            speed: Some(100.0),
            emulate_ms: Some(3.1),
            redraws: None,
            host: 0,
            held_pct: 0.0,
            made_pct: Some(100.0),
            lead_ms: Some(0.0),
            stopped_s: None,
            waiting_s: None,
            delay: 2,
            need: Some((2, 0.3)),
            spike: None,
            peers,
            frame_ms: F,
            slip_ms: 0.0,
        }
    }

    /// The input with this machine held `held`% and `lead` frames ahead.
    fn held<'a>(peers: &'a [Machine], held: f64, lead: f64) -> Input<'a> {
        Input { held_pct: held, lead_ms: Some(lead * F), ..input(peers) }
    }

    #[test]
    fn a_stop_names_the_machine_and_its_length_and_slowness_comes_first() {
        // Issue #54: P3 stopped 1.1 s, P2 0.4 s; every machine names P3, this one too.
        let peers = [
            Machine { stopped_s: Some(0.4), ..peer_at(1, "Venom", 0.0, 100.0, 0.0) },
            Machine { stopped_s: Some(1.1), ..peer_at(2, "Sam", 0.0, 100.0, 0.0) },
        ];
        let v = decide(&Input { speed: Some(80.0), ..input(&peers) });
        assert_eq!((v.kind, v.case, v.who), (Kind::Stopped, Case::Stopped, Some(Who::Peer(2))));
        assert_eq!(v.cause, "Sam paused for 1.1 s");
        assert_eq!(v.row, "Sam · paused 1.1 s");
        assert!(
            v.line.starts_with("Sam paused for 1.1 s (its program didn't run; often background software)") && v.wrong(),
            "{}",
            v.line
        );
        let v = decide(&Input { stopped_s: Some(1.1), ..input(&peers) });
        assert_eq!(v.who, Some(Who::Me), "a tie goes to the lowest host");
        assert!(v.line.starts_with("This machine paused for 1.1 s (its program didn't run"), "{}", v.line);
        // A machine that makes too few frames is slow, a stop or not.
        let slow = [Machine { stopped_s: Some(1.1), ..peer_at(2, "Sam", 0.0, 90.0, 0.0) }];
        assert_eq!(decide(&Input { speed: Some(90.0), ..input(&slow) }).case, Case::Slow);
    }

    #[test]
    fn a_short_pause_reads_as_a_pause_not_as_slowness() {
        // Issue #45: P2's main thread paused 0.2 s; the session's speed over 5 s fell to 97%, but
        // the frames made leave the pause out (it is a stop), so P2 makes all it is due.
        let peers = [Machine { stopped_s: Some(0.2), ..peer_at(1, "P2", 0.0, 100.0, 0.0) }];
        let v = decide(&Input { speed: Some(97.0), ..input(&peers) });
        assert_eq!((v.kind, v.case, v.who), (Kind::Stopped, Case::Stopped, Some(Who::Peer(1))));
        assert_eq!(v.cause, "P2 paused for 0.2 s");
        assert!(
            v.line.starts_with("P2 paused for 0.2 s (its program didn't run; often background software)"),
            "{}",
            v.line
        );
        assert!(!v.line.contains("too slow") && !v.line.contains("display or pacing"), "{}", v.line);
        // The same on its own screen.
        let p2 = [peer_at(1, "P2", 0.0, 100.0, 0.0)];
        let v = decide(&Input { speed: Some(97.0), stopped_s: Some(0.2), ..input(&p2) });
        assert_eq!(v.case, Case::Stopped);
        assert!(v
            .line
            .starts_with("This machine paused for 0.2 s (its program didn't run; often background software)"));
        // Several pauses of different lengths: the longest is named.
        let peers = [Machine { stopped_s: Some(0.23), ..peer_at(1, "P2", 0.0, 100.0, 0.0) }];
        assert_eq!(decide(&Input { stopped_s: Some(0.07), ..input(&peers) }).cause, "P2 paused for 0.2 s");
        // A genuinely slow machine (it makes 92% of its frames with no stop, or with one) stays
        // "too slow": sustained shortfall is not a pause.
        let slow = [peer_at(1, "P2", 0.0, 92.0, 0.0)];
        let v = decide(&Input { speed: Some(92.0), ..input(&slow) });
        assert_eq!((v.case, v.who), (Case::Slow, Some(Who::Peer(1))));
        assert!(v.line.contains("is too slow"), "{}", v.line);
        let slow = [Machine { stopped_s: Some(0.2), ..peer_at(1, "P2", 0.0, 96.0, 0.0) }];
        assert_eq!(decide(&Input { speed: Some(96.0), ..input(&slow) }).case, Case::Slow);
        // A fast machine with fast emulation that is slow stays slow too (the display hint is
        // for a sustained shortfall only).
        let sam = [peer("Sam", 0.0, 100.0, 0.0)];
        let me = Input { speed: Some(95.0), made_pct: Some(95.0), emulate_ms: Some(1.4), ..input(&sam) };
        assert!(decide(&me).line.contains("check its display or pacing"));
    }

    #[test]
    fn a_wait_for_records_outranks_a_stale_slow_figure() {
        // Issue #45: the others dropped this machine; it sits on its frame, the figures it holds
        // (P2 at 98%, 0% speed) are stale. "No records" must win over "too slow".
        let peers = [peer_at(1, "P2", 0.0, 98.0, 0.0)];
        let stale = Input { speed: Some(0.0), waiting_s: Some(138.0), ..input(&peers) };
        let v = decide(&stale);
        assert_eq!((v.kind, v.case), (Kind::Network, Case::Silent), "{}", v.line);
        assert!(v.line.starts_with("No records: this machine has waited 138.0 s for P2's"), "{}", v.line);
        // And over a stop still in the news.
        let stopped = [Machine { stopped_s: Some(0.2), ..peer_at(1, "P2", 0.0, 98.0, 0.0) }];
        assert_eq!(decide(&Input { waiting_s: Some(3.0), ..input(&stopped) }).case, Case::Silent);
        // Not waiting any more: slow again, as before.
        let p2 = [peer_at(1, "P2", 0.0, 90.0, 0.0)];
        assert_eq!(decide(&Input { speed: Some(90.0), ..input(&p2) }).case, Case::Slow);
    }

    #[test]
    fn a_healthy_link_is_fine_and_says_so() {
        let peers = [peer("Venom", 0.0, 100.0, 0.1)];
        let v = decide(&input(&peers));
        assert_eq!((v.kind, v.case), (Kind::Fine, Case::Fine));
        assert!(v.cause.is_empty() && !v.wrong());
        assert_eq!(v.label, "Others");
        assert_eq!(v.row, "level · held 0%");
        assert_eq!(v.line, "Network fine: 0.0% of frames held.");
    }

    #[test]
    fn the_slow_machine_is_the_one_that_makes_too_few_frames_on_every_machine() {
        // The joiner makes 92% of its frames; the host, held on 88% waiting for it, makes all it is let.
        let joiner_seen = [peer("Venom", 0.0, 92.0, 0.0)];
        let host = Input { speed: Some(92.0), ..held(&joiner_seen, 88.0, 1.0) };
        let v = decide(&host);
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Peer(1))));
        assert_eq!(v.cause, "Venom too slow · 92% speed");
        assert_eq!(v.row, "Venom · 92.0% speed · makes 92%");
        assert_eq!(
            v.line,
            "Venom is too slow (it makes 92% of its frames due, 92% speed): this machine waits for it. Its own screen says why."
        );
        let host_seen = [peer("Sam", 88.0, 100.0, 1.0)];
        let joiner = Input { speed: Some(92.0), made_pct: Some(92.0), emulate_ms: Some(14.0), ..input(&host_seen) };
        let v = decide(&joiner);
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Me)));
        assert_eq!(v.cause, "This machine too slow · 92% speed");
        assert_eq!(v.row, "this machine · 92.0% · 14.0 ms");
        assert_eq!(v.line, "This machine is too slow (14.0 ms a frame, 92% of its frames due): Sam waits.");
        // verdict-4: a peer slow by under 1 ms a frame holds this machine on few boundaries (5%);
        // the held share (rc7: "held least") named this machine on both; the frames made name the peer.
        let slight = [peer("Venom", 0.0, 97.5, 0.0)];
        let v = decide(&Input { speed: Some(97.5), held_pct: 5.0, ..input(&slight) });
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Peer(1))));
        // verdict-2, three machines: the one making fewest frames is named, whoever is held least.
        let peers = [peer_at(1, "Bo", 25.0, 100.0, 0.5), peer_at(2, "Cy", 0.0, 90.0, 0.0)];
        let v = decide(&Input { speed: Some(90.0), held_pct: 30.0, ..input(&peers) });
        assert_eq!(v.who, Some(Who::Peer(2)));
        // Two machines nearly as slow: host 0 makes 90.3%, host 1 90.4%, each sending 90. Each
        // compares the figures the other has (whole percent) and a tie goes to the lowest host,
        // so both name host 0 (unrounded, each named the other).
        let on_0 = [peer_at(1, "Bo", 0.0, 90.0, 0.0)];
        let v = decide(&Input { speed: Some(90.0), made_pct: Some(90.3), ..input(&on_0) });
        assert_eq!(v.who, Some(Who::Me));
        let on_1 = [peer_at(0, "Al", 0.0, 90.0, 0.0)];
        let v = decide(&Input { speed: Some(90.0), host: 1, made_pct: Some(90.4), ..input(&on_1) });
        assert_eq!(v.who, Some(Who::Peer(0)));
    }

    #[test]
    fn a_fast_machine_that_makes_few_frames_is_named_by_its_redraws() {
        // rc6, Sega Rally's boot: 62% speed, 0.2 ms a frame, 47 redraws a second.
        let peers = [peer("P1", 35.0, 100.0, 8.0)];
        let me = Input {
            speed: Some(62.0),
            made_pct: Some(62.0),
            emulate_ms: Some(0.2),
            redraws: Some(47.0),
            delay: 6,
            ..input(&peers)
        };
        let v = decide(&me);
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Me)));
        assert_eq!(
            v.line,
            "This machine makes 62% of its frames due (0.2 ms a frame, 47 redraws a second): its emulation is fast, so check its display or pacing. P1 waits."
        );
    }

    #[test]
    fn slow_needs_both_a_slow_session_and_a_machine_that_makes_too_few_frames() {
        let peers = [peer("Venom", 0.0, 100.0, 0.0)];
        // Session speed at the edge, every machine making its frames, nothing held: a dip, fine
        // (four players booting on one machine read 97 to 98% for a few seconds).
        assert_eq!(decide(&Input { speed: Some(98.4), ..input(&peers) }).case, Case::Fine);
        // A peer's frames made not known yet: no cause found yet.
        let unknown = [Machine { made_pct: None, ..peer("Venom", 0.0, 100.0, 0.0) }];
        let v = decide(&Input { speed: Some(98.4), ..input(&unknown) });
        assert_eq!(v.case, Case::Settling);
        assert_eq!(v.line, "Settling: this machine makes 98% of the frames, no cause found yet.");
        // This machine at the edge.
        let made = |m: f64| decide(&Input { speed: Some(98.4), made_pct: Some(m), ..input(&peers) }).case;
        assert_eq!(made(98.4), Case::Slow);
        assert_eq!(made(98.6), Case::Fine);
        // A machine short of frames with the session at speed: nothing slow.
        assert_eq!(decide(&Input { speed: Some(98.6), made_pct: Some(90.0), ..input(&peers) }).case, Case::Fine);
        assert_eq!(decide(&Input { speed: None, made_pct: Some(90.0), ..input(&peers) }).case, Case::Fine);
        // Slow comes before ahead.
        let v = decide(&Input { speed: Some(92.0), ..held(&[peer("Venom", 0.0, 92.0, 0.0)], 88.0, 7.0) });
        assert_eq!(v.kind, Kind::Slow);
    }

    #[test]
    fn a_wait_in_progress_is_records_not_coming_not_this_machine_slow() {
        // verdict-3: 1.5 s into a wait, speed falls; the frames made leave the wait out (100%), so
        // no machine is slow: the records are not coming.
        let peers = [peer("Venom", 0.0, 100.0, 0.0)];
        let v = decide(&Input { speed: Some(70.0), waiting_s: Some(1.5), ..input(&peers) });
        assert_eq!((v.kind, v.case, v.who), (Kind::Network, Case::Silent, None));
        assert_eq!(
            v.line,
            "No records: this machine has waited 1.5 s for Venom's. The network, or a machine that has stopped."
        );
        assert_eq!(v.cause, "No records for 2 s");
        // The edge.
        let at = |w: f64| decide(&Input { waiting_s: Some(w), ..input(&peers) }).case;
        assert_eq!(at(SILENT_S), Case::Silent);
        assert_eq!(at(SILENT_S - 0.01), Case::Fine);
    }

    #[test]
    fn the_network_is_named_only_on_lateness_evidence() {
        let peers = [peer("Venom", 6.0, 100.0, 0.0)];
        // verdict-6, Over Rev (rc6): 89.5% speed, held on 7% of boundaries, every machine making
        // its frames. With no record later than D covers it is not the network.
        let overrev = Input { speed: Some(89.5), held_pct: 7.0, delay: 4, ..input(&peers) };
        assert_eq!(decide(&overrev).kind, Kind::Fine);
        // The records that came late: Network spikes, with the figures.
        let spike = Some(Spike { a: Who::Me, b: Who::Peer(1), worst_ms: 33.4 });
        let v = decide(&Input { spike, ..overrev.clone() });
        assert_eq!((v.kind, v.case), (Kind::Network, Case::Spikes));
        assert_eq!(v.cause, "Network spikes · up to 33 ms late");
        assert_eq!(v.row, "up to 33 ms late · D 4");
        assert_eq!(
            v.line,
            "Network spikes: records came up to 33 ms late both ways in the last 5 s, later than D covered (D = 4 now); this machine makes 90% of the frames, 7% are held."
        );
        // With three machines the pair is named, also when this machine is not in it.
        let three = [peer_at(1, "Venom", 6.0, 100.0, 0.0), peer_at(2, "Sam", 0.0, 100.0, 0.0)];
        let spike = Some(Spike { a: Who::Peer(1), b: Who::Peer(2), worst_ms: 95.0 });
        let v = decide(&Input { spike, ..Input { peers: &three, ..overrev.clone() } });
        assert_eq!(v.case, Case::Spikes);
        assert!(
            v.line.starts_with("Network spikes: records between Venom and Sam came up to 95 ms late"),
            "{}",
            v.line
        );
        // Ahead of two that wait for each other's late records: the network, not this machine.
        let v = decide(&Input { spike, ..held(&three, 60.0, 2.0) });
        assert_eq!((v.case, v.who), (Case::Spikes, None));
        // Late records with nothing held and the session at speed: nothing to say.
        assert_eq!(decide(&Input { spike, ..input(&peers) }).case, Case::Fine);
        // The worst pair needs more D than is set (a fixed D, or at the profile's ceiling).
        let late = Input { held_pct: 40.0, delay: 5, need: Some((7, 4.9)), ..input(&peers) };
        let v = decide(&late);
        assert_eq!((v.kind, v.case), (Kind::Network, Case::Late));
        assert_eq!(v.cause, "Network slow · needs D 7");
        assert_eq!(
            v.line,
            "The network is slower than D allows: the records arrive 4.90 frames late both ways, which needs D = 7, and D is 5; 40% of frames are held."
        );
        // A need that D meets is not evidence.
        assert_eq!(decide(&Input { need: Some((5, 3.5)), ..late.clone() }).case, Case::Settling);
    }

    #[test]
    fn a_held_machine_that_runs_ahead_is_named_from_either_side() {
        // A machine on a faster clock than the others: held on 95% of frames, 3 frames ahead.
        let peers = [peer("Sam", 0.0, 100.0, 0.0)];
        let v = decide(&Input { made_pct: Some(110.0), ..held(&peers, 95.0, 3.0) });
        assert_eq!((v.kind, v.case, v.who), (Kind::Ahead, Case::Ahead, Some(Who::Me)));
        assert_eq!(v.cause, "This machine ahead · check its pacing");
        assert_eq!(v.row, "this machine · held 95% · +3.0");
        assert_eq!(
            v.line,
            "This machine runs ahead of the others by 3.0 frames (held 95%, makes 110% of its frames due): check its pacing. Network fine."
        );
        let peers = [peer("Venom", 95.0, 110.0, 3.0)];
        let v = decide(&input(&peers));
        assert_eq!((v.kind, v.who), (Kind::Ahead, Some(Who::Peer(1))));
        assert_eq!(v.cause, "Venom ahead · check its pacing");
        assert_eq!(v.line, "Venom runs ahead by 3.0 frames (held 95%): check its pacing. Network fine.");
    }

    #[test]
    fn ahead_starts_at_lead_min_and_held_note() {
        let peers = [peer("Venom", 0.0, 100.0, 0.0)];
        // LEAD_MIN: just under it a held machine is being lined up, from it on it runs ahead.
        assert_eq!(decide(&held(&peers, 50.0, LEAD_MIN - 0.01)).case, Case::Lining);
        assert_eq!(decide(&held(&peers, 50.0, LEAD_MIN)).case, Case::Ahead);
        let peer_lead = |l: f64| decide(&input(&[peer("Venom", 50.0, 100.0, l)])).case;
        assert_eq!(peer_lead(LEAD_MIN - 0.01), Case::Lining);
        assert_eq!(peer_lead(LEAD_MIN), Case::Ahead);
        // HELD_NOTE: held on it is not held; just over it is.
        assert_eq!(decide(&held(&peers, HELD_NOTE, 3.0)).case, Case::Fine);
        assert_eq!(decide(&held(&peers, HELD_NOTE + 0.1, 3.0)).case, Case::Ahead);
        let peer_held = |h: f64| decide(&input(&[peer("Venom", h, 100.0, 3.0)])).case;
        assert_eq!(peer_held(HELD_NOTE), Case::Fine);
        assert_eq!(peer_held(HELD_NOTE + 0.1), Case::Ahead);
    }

    #[test]
    fn a_small_offset_is_lining_up_with_no_promise_and_no_network() {
        let peers = [peer("Venom", 0.0, 100.0, 0.0)];
        // A sub-frame offset (0.2 frames, 3.5 ms), held 22%, the slip moving the schedule.
        let small = Input { slip_ms: 13.2, ..held(&peers, 22.0, 0.2) };
        let v = decide(&small);
        assert_eq!((v.kind, v.case), (Kind::Fine, Case::Lining));
        assert_eq!(v.row, "lining up · this machine held 22%");
        assert_eq!(
            v.line,
            "This machine is a little ahead (3 ms, held 22%); lining the machines up (schedule moved 13 ms in the last 10 s)."
        );
        // verdict-1: no move made: no move promised.
        let v = decide(&Input { slip_ms: 0.0, ..small.clone() });
        assert_eq!(v.line, "This machine is a little ahead (3 ms, held 22%).");
        // verdict-5: held over 30% on a sub-frame offset is still lining up, not the network.
        assert_eq!(decide(&held(&peers, 45.0, 0.2)).case, Case::Lining);
        // A peer held most: the peer is named, with none of this machine's figure.
        let theirs = [peer("Cy", 30.0, 100.0, 0.2)];
        let v = decide(&Input { slip_ms: 13.2, ..held(&theirs, 12.0, 0.0) });
        assert_eq!(v.line, "Cy is a little ahead (3 ms, held 30%); the machines are lining up.");
        // An offset under what the slip acts on is no offset: held with no cause.
        let tiny = (crate::pacing::Slip::LEAST.as_secs_f64() * 1000.0 - 0.5) / F;
        assert_eq!(decide(&held(&peers, 22.0, tiny)).case, Case::Settling);
    }

    #[test]
    fn every_case_has_its_own_key_and_settling_says_one_figure() {
        let peers = [peer("Venom", 12.0, 100.0, 0.0)];
        // verdict-8: the row and the line say the worst held share.
        let v = decide(&held(&peers, 25.0, 0.0));
        assert_eq!(v.case, Case::Settling);
        assert_eq!(v.row, "level · held 25%");
        assert_eq!(v.line, "Settling: 25% of frames held, no cause found yet.");
        // verdict-7: fine, settling, lining up and alone are all Fine, each its own key.
        let calm = [peer("Venom", 0.0, 100.0, 0.0)];
        let all = [decide(&input(&calm)), v, decide(&held(&peers, 25.0, 0.2)), decide(&input(&[]))];
        assert_eq!(
            all.iter().map(|v| v.case).collect::<Vec<_>>(),
            [Case::Fine, Case::Settling, Case::Lining, Case::Alone]
        );
        assert!(all.iter().all(|v| v.kind == Kind::Fine), "{all:?}");
        let keys: Vec<_> = all.iter().map(|v| v.key()).collect();
        for (a, x) in keys.iter().enumerate() {
            for y in &keys[a + 1..] {
                assert_ne!(x, y);
            }
        }
        let alone = decide(&Input { speed: Some(90.0), ..held(&[], 90.0, 0.0) });
        assert_eq!((alone.kind, alone.case, alone.row.as_str()), (Kind::Fine, Case::Alone, "alone"));
    }

    #[test]
    fn a_peer_is_named_by_its_host_not_its_place_in_the_list() {
        // Host 1 has left: the one peer left is host 2 and the verdict is about it.
        let peers = [peer_at(2, "Cy", 95.0, 100.0, 3.0)];
        let v = decide(&input(&peers));
        assert_eq!(v.who, Some(Who::Peer(2)));
        assert_eq!(v.cause, "Cy ahead · check its pacing");
        let slow = [peer_at(2, "Cy", 0.0, 90.0, 0.0)];
        let v = decide(&Input { speed: Some(90.0), ..held(&slow, 88.0, 1.0) });
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Peer(2))));
        // Two peers: the one held most is named, whichever place it has.
        let peers = [peer_at(1, "Bo", 0.0, 100.0, 0.0), peer_at(3, "Dee", 60.0, 100.0, 4.0)];
        assert_eq!(decide(&input(&peers)).who, Some(Who::Peer(3)));
    }

    #[test]
    fn the_leads_are_against_the_schedule_furthest_behind() {
        // Peer 1 10 ms ahead of this machine (this one's offset against it -10), peer 2 5 ms behind.
        let (me, them) = leads_ms(&[Some(-10.0), Some(5.0), None]);
        assert_eq!(me, 5.0);
        assert_eq!(them, [Some(15.0), Some(0.0), None]);
        assert_eq!(leads_ms(&[]), (0.0, vec![]));
    }

    #[test]
    fn no_verdict_is_shown_for_the_first_ten_seconds() {
        assert!(warming(0) && warming(574));
        assert!(!warming(575));
        assert!(WARM as f64 / model2::pacing::FPS > 9.9);
    }

    #[test]
    fn the_average_has_the_same_time_constant_at_any_rate() {
        // A step from 0 to 1 sampled at 57.52 Hz and at 144 Hz is the same a second later.
        let run = |hz: f64| {
            let mut s = Smooth::default();
            s.feed(0.0, 0.0);
            let n = hz as usize;
            (0..n).map(|_| s.feed(1.0, 1.0 / hz)).last().unwrap()
        };
        assert!((run(57.52) - run(144.0)).abs() < 0.001);
        // One sample at the arcade rate moves it a tenth of the way.
        let mut s = Smooth::default();
        s.feed(0.0, 0.0);
        assert!((s.feed(1.0, 1.0 / 57.52) - 0.1).abs() < 0.001);
    }

    #[test]
    fn the_speed_is_the_frames_made_over_the_last_seconds() {
        let mut m = SpeedMeter::default();
        assert_eq!(m.percent(60.0), None);
        for i in 0..=40 {
            m.sample(i as f64 * 0.25, (i as f64 * 0.25 * 55.2) as u64);
        }
        let s = m.percent(60.0).unwrap();
        assert!((s - 92.0).abs() < 0.5, "{s}");
        // Faster afterwards: the old rate falls out of the five seconds.
        for i in 41..=100 {
            m.sample(i as f64 * 0.25, (10.0 * 55.2 + (i as f64 * 0.25 - 10.0) * 60.0) as u64);
        }
        assert!((m.percent(60.0).unwrap() - 100.0).abs() < 0.5);
    }

    #[test]
    fn holds_are_counted_by_length_and_the_longest_kept() {
        let mut h = Holds::default();
        for (f, ms) in [(1, None), (2, Some(1.2)), (3, Some(3.0)), (4, Some(9.0)), (5, Some(25.0)), (6, Some(1.9))] {
            h.note(f, ms);
        }
        assert_eq!(h.buckets, [2, 1, 1, 1]);
        assert_eq!(h.longest[0], (5, 25.0));
        assert_eq!(h.longest.len(), 5);
        assert_eq!(h.strip_held(), 5);
        for f in 0..2000 {
            h.note(f, (f % 7 == 0).then_some(1.5 + (f % 50) as f64));
        }
        assert_eq!(h.strip.len(), STRIP);
        assert_eq!(h.longest.len(), Holds::LONGEST);
        assert!(h.longest.windows(2).all(|w| w[0].1 >= w[1].1));
    }

    #[test]
    fn net_txt_writes_players_as_numbers() {
        let panel = Panel {
            verdict: Verdict {
                kind: Kind::Ahead,
                case: Case::Ahead,
                who: Some(Who::Peer(1)),
                label: "Ahead",
                row: String::new(),
                cause: String::new(),
                line: "Venom runs ahead (held 95%): check its display or pacing. Network fine.".into(),
            },
            players: 2,
            delay: 8,
            auto: true,
            profile: linknet::Profile::Smooth,
            at_limit: true,
            held_pct: 0.0,
            held_count: 0,
            rtt_ms: Some(1.0),
            p95_ms: Some(1.2),
            strip: vec![],
            speed: Some(100.0),
            waiting: None,
        };
        let names = vec!["Sam".to_string(), "Venom".to_string()];
        let rows = [
            Row { host: 0, me: true, role: "host", held_pct: 0.0, lead: 0.0, rtt_ms: None },
            Row { host: 1, me: false, role: "joiner", held_pct: 95.0, lead: 7.0, rtt_ms: Some(1.0) },
        ];
        let delays = [DelayRec { from: 262, old: 2, new: 4, why: "Venom held 95% of 4 s".into() }];
        let holds = Holds::default();
        let mut hist = linknet::late::Hist::default();
        hist.0[2] = 900;
        hist.0[3] = 4;
        let need =
            linknet::Need { pairs: vec![linknet::late::Pair { a: 0, b: 1, half: 0.5, need: 2 }], target: Some(2) };
        let late = late_txt(&need, linknet::Profile::Sharp, &[(1, -2.5)], &[(1, hist)]);
        assert_eq!(
            late_line("", 4, &need, linknet::Profile::Smooth, &[(1, -2.5)]),
            "late          D 4 target 2 profile smooth pairs P1-P2 0.50 offset P2 -2.5"
        );
        let t = net_txt(&Report {
            version: "0.0",
            proto: 5,
            fps: model2::pacing::FPS,
            game: "daytona",
            secs: 216.0,
            frame: 12430,
            speed: Some(100.0),
            panel: &panel,
            rows: &rows,
            auto_range: Some((2, 8)),
            delays: &delays,
            holds: &holds,
            boundaries: 12430,
            stalls: 0,
            stall_secs: 0.0,
            longest_ms: 0.0,
            stops: (2, 1.5),
            waited_for: Some(1),
            audio: None,
            sent: (10, 2048),
            received: (10, 2048),
            resends: 0,
            dups: 0,
            bad: 0,
            names: &names,
            late: &late,
        });
        assert!(!t.contains("Venom") && !t.contains("Sam"), "{t}");
        assert!(t.contains("P2 runs ahead (held 95%)"), "{t}");
        assert!(t.contains("delay    automatic (smooth) 2..8, now 8"), "{t}");
        assert!(t.contains("stops    2, 1.5 s in all"), "{t}");
        assert!(t.contains("frame    262   2 -> 4   P2 held 95% of 4 s"), "{t}");
        assert!(t.contains("P1 *     host"), "{t}");
        assert!(
            t.contains("lateness target D 2 (sharp: the 95th percentile of the half-sum); pairs (half-sum, frames) P1-P2 0.50\n"),
            "{t}"
        );
        assert!(t.contains("  with P2  offset -2.5 ms; half-sums by frames  0..1 900   1..2 4\n"), "{t}");
    }
}
