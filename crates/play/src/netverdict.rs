//! What a network game says about itself (docs/play.md, "The network
//! badge and panel"): the verdict (is the link fine, and if not, which
//! machine is the cause), the counters kept in every network game, and the
//! texts made from them: the `net.txt` of a report, the perf-log lines.
//!
//! The verdict is a pure function of numbers this machine has: its own held
//! share and speed, each peer's held share (which the peers send) and the
//! newest frame each has said it made. No other machine's pacing is known
//! here, so a peer that is ahead is named without a reason. The thresholds
//! come from the approved mock-up; "too slow" and "network" have no measured
//! case yet and are marked as such in docs/play.md.

use std::collections::VecDeque;
use std::fmt::Write as _;

/// Speed (percent of the arcade clock) under which the session is slow.
pub const SLOW_BELOW: f64 = 98.5;
/// Held share (percent) from which a machine is called held, and from which it shows red.
pub const HELD_NOTE: f64 = 10.0;
pub const HELD_RED: f64 = 30.0;
/// A machine is ahead of the others by at least this many frames.
pub const LEAD_MIN: f64 = 0.5;
/// Boundaries in the strip: ten seconds at the arcade clock.
pub const STRIP: usize = 575;

/// The start of a session, in boundaries (ten seconds at the arcade clock), in which no verdict
/// is shown: the windows it is read from (held share 10 s, speed 5 s, the peers' share 4 s) and a
/// steady offset between two machines starting apart all settle in it.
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
    /// The share of its boundaries it says it held (percent).
    pub held_pct: f64,
    /// Frames it is ahead of the slowest machine, smoothed.
    pub lead: f64,
    pub rtt_ms: Option<f64>,
}

/// What [`decide`] reads.
#[derive(Clone, Debug)]
pub struct Input<'a> {
    /// The session's speed, percent of the arcade clock, once measured.
    pub speed: Option<f64>,
    /// This machine's emulation time per frame, ms.
    pub emulate_ms: Option<f64>,
    /// This machine's held share (percent, last 10 s), and how far ahead it is.
    pub held_pct: f64,
    pub lead: f64,
    /// D now, and the D the round trip's 95th percentile asks for.
    pub delay: usize,
    pub asks: Option<usize>,
    /// The worst round trip, ms.
    pub rtt_ms: Option<f64>,
    pub peers: &'a [Machine],
    /// The rate of the display this machine follows, if it follows one.
    pub display_hz: Option<f64>,
    /// A steady offset is being corrected (the schedule is slipping, or has just): a machine
    /// held for it is not reported as ahead.
    pub suppress_ahead: bool,
    /// How far this machine's schedule was moved later in the last ten seconds, ms: the correction in
    /// progress (for the line that says the machines are being lined up), not the session's total.
    pub slip_ms: f64,
    /// How many times a second this machine redraws (over the speed's window), once measured.
    pub redraws: Option<f64>,
    /// The share of the last seconds this machine spent waiting for the others' records
    /// (percent), and the mean wait, ms.
    pub hold_time_pct: Option<f64>,
    pub hold_mean_ms: Option<f64>,
    /// The worst round trip's 95th percentile, ms.
    pub p95_ms: Option<f64>,
}

/// A machine that loses at least this share of its time (percent) to holds, each lasting about a
/// frame or more, on few of its boundaries, is slowed by late packets: not by its display, and not
/// by a slow peer, which holds this one on a third of its boundaries or more (the rc6 Sega Rally
/// host at 62%: held 34%, holds of 17 ms and over).
pub const SPIKE_TIME_PCT: f64 = 5.0;
/// (Under the 16.7 ms the delay's time trigger asks for on purpose: the verdict explains a loss
/// already seen, so it is a little more ready to name it than D is to change.)
pub const SPIKE_MEAN_MS: f64 = 12.0;
pub const SPIKE_MAX_HELD_PCT: f64 = 15.0;

/// An emulation time a frame (ms) under which a machine that still makes too few frames is not
/// held up by its CPU: over half the arcade's frame period it might be.
pub const FAST_EMULATION_MS: f64 = 1000.0 / 57.52 * 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fine,
    Ahead,
    Slow,
    Network,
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
}

fn who_name(i: &Input, w: Who, cap: bool) -> String {
    match w {
        Who::Me if cap => "This machine".into(),
        Who::Me => "this machine".into(),
        Who::Peer(h) => i.peers.iter().find(|m| m.host == h).map_or_else(|| p(h), |m| m.name.clone()),
    }
}

/// The verdict for `i`: Slow is looked for first (a session under [`SLOW_BELOW`] percent speed
/// is waiting for its slowest machine, the one held least), then a link that asks for more D
/// than is set while frames are held, then a machine held on [`HELD_NOTE`] percent of frames
/// that is ahead of the others; a machine held on [`HELD_RED`] percent with no cause found is
/// the network's. Otherwise fine.
pub fn decide(i: &Input) -> Verdict {
    // Alone (the others have left) there is no one to wait for or be ahead of.
    if i.peers.is_empty() {
        return Verdict {
            kind: Kind::Fine,
            who: None,
            label: "Others",
            row: "alone".into(),
            cause: String::new(),
            line: "Racing on alone.".into(),
        };
    }
    let most_peer = i.peers.iter().map(|p| p.held_pct).fold(0.0, f64::max);
    // Slow because of waits that are few and long: the network's spikes, though few boundaries
    // are held (Over Rev, rc6: 89.5% speed, held on 7% of boundaries, 12% of the time, 33 ms a hold).
    if let (Some(speed), Some(t), Some(m)) = (i.speed.filter(|s| *s < SLOW_BELOW), i.hold_time_pct, i.hold_mean_ms) {
        if t >= SPIKE_TIME_PCT && m >= SPIKE_MEAN_MS && i.held_pct < SPIKE_MAX_HELD_PCT {
            let rtt = i.p95_ms.or(i.rtt_ms).map_or("-".to_string(), |r| format!("{r:.0} ms"));
            return Verdict {
                kind: Kind::Network,
                who: None,
                label: "Network",
                row: format!("held {t:.0}% of the time · {m:.0} ms a hold"),
                cause: format!("Network spikes · {t:.0}% of the time held"),
                line: format!(
                    "Network spikes: this machine makes {speed:.0}% of the frames, waiting {t:.0}% of its time for the others' records in holds of {m:.0} ms on {:.0}% of boundaries (round trip p95 {rtt}, D = {}).",
                    i.held_pct, i.delay
                ),
            };
        }
    }
    if let Some(speed) = i.speed.filter(|s| *s < SLOW_BELOW) {
        // The machine the others wait for: held least. This one unless a peer is held less
        // while this one is held.
        let slowest_peer = i.peers.iter().min_by(|a, b| a.held_pct.total_cmp(&b.held_pct));
        let who = match slowest_peer {
            Some(m) if i.held_pct > HELD_NOTE && m.held_pct < i.held_pct => Who::Peer(m.host),
            _ => Who::Me,
        };
        let (row, cause, line) = match who {
            Who::Me => {
                let ms = i.emulate_ms.map_or(String::new(), |m| format!(" · {m:.1} ms"));
                let others = match i.peers {
                    [p] => p.name.clone(),
                    _ => "the others".to_string(),
                };
                let verb = if i.peers.len() == 1 { "waits" } else { "wait" };
                // Fast emulation and not held itself: neither its emulation nor a wait for the others
                // holds it down (they wait for it, it waits for none), so what paces its redraws
                // (display, compositor, presenting, drawing) is suspected. Said with what is known.
                let line = match i.emulate_ms.filter(|m| *m < FAST_EMULATION_MS && i.held_pct <= HELD_NOTE) {
                    Some(m) => {
                        let redraws = i.redraws.map_or(String::new(), |r| format!(", {r:.0} redraws a second"));
                        format!(
                            "This machine makes {speed:.0}% of the frames ({m:.1} ms a frame{redraws}) and is held on {:.0}% of boundaries: its emulation is fast and nothing holds it, so check its display or pacing. {others} {verb}.",
                            i.held_pct
                        )
                    }
                    None => {
                        let each = i.emulate_ms.map_or(String::new(), |m| format!("{m:.1} ms a frame, "));
                        format!("This machine is too slow ({each}{speed:.0}% speed): {others} {verb}.")
                    }
                };
                (format!("this machine · {speed:.1}%{ms}"), format!("This machine too slow · {speed:.0}% speed"), line)
            }
            Who::Peer(h) => {
                let m = i.peers.iter().find(|m| m.host == h).expect("a peer of the input");
                (
                    format!("{} · {speed:.1}% speed · held {:.0}%", m.name, m.held_pct),
                    format!("{} too slow · {speed:.0}% speed", m.name),
                    format!(
                        "{} is too slow ({speed:.0}% speed): this machine waits on {:.0}% of frames. Its own screen says why.",
                        m.name, i.held_pct
                    ),
                )
            }
        };
        return Verdict { kind: Kind::Slow, who: Some(who), label: "Slow", row, cause, line };
    }
    let worst_held = i.held_pct.max(most_peer);
    if worst_held > HELD_NOTE {
        // The round trip asks for more than is set: the link, not a machine.
        if let Some(asks) = i.asks.filter(|a| *a > i.delay) {
            let rtt = i.rtt_ms.map_or("-".to_string(), |r| format!("{r:.0} ms"));
            return Verdict {
                kind: Kind::Network,
                who: None,
                label: "Network",
                row: format!("round trip {rtt} · asks D {asks}"),
                cause: format!("Network trouble · round trip {rtt}"),
                line: format!(
                    "Network trouble: the round trip ({rtt}) asks for a delay of {asks} and {} is set; {worst_held:.0}% of frames are held.",
                    i.delay
                ),
            };
        }
        // The machine held most that is ahead of the others.
        let mut cand: Vec<(Who, f64, f64)> = vec![(Who::Me, i.held_pct, i.lead)];
        cand.extend(i.peers.iter().map(|m| (Who::Peer(m.host), m.held_pct, m.lead)));
        let ahead = cand
            .into_iter()
            .filter(|(_, held, lead)| *held > HELD_NOTE && *lead >= LEAD_MIN)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((who, held, lead)) = ahead.filter(|_| !i.suppress_ahead) {
            let name = who_name(i, who, false);
            let cause = match who {
                Who::Me => match i.display_hz {
                    Some(hz) => format!("This machine ahead · {hz:.0} Hz display"),
                    None => "This machine ahead · check its pacing".to_string(),
                },
                Who::Peer(_) => format!("{name} ahead · check its display or pacing"),
            };
            let line = match who {
                Who::Me => match i.display_hz {
                    Some(hz) => format!(
                        "This machine runs ahead (held {held:.0}%): it follows its {hz:.0} Hz display. Network fine."
                    ),
                    None => format!("This machine runs ahead (held {held:.0}%): check its pacing. Network fine."),
                },
                Who::Peer(_) => {
                    format!("{name} runs ahead (held {held:.0}%): check its display or pacing. Network fine.")
                }
            };
            return Verdict {
                kind: Kind::Ahead,
                who: Some(who),
                label: "Ahead",
                row: format!("{name} · held {held:.0}% · +{lead:.1}"),
                cause,
                line,
            };
        }
        if worst_held > HELD_RED && !(i.suppress_ahead && ahead.is_some()) {
            return Verdict {
                kind: Kind::Network,
                who: None,
                label: "Network",
                row: format!("held {worst_held:.0}% · no machine ahead"),
                cause: format!("Held on {worst_held:.0}% of frames"),
                line: format!(
                    "Frames are held on {worst_held:.0}% of boundaries and no machine is ahead or slow: look at the network."
                ),
            };
        }
    }
    // A steady offset the schedule slip is correcting (a machine early by a few ms, not a frame): said
    // plainly and not as a fault, whoever is held most.
    if i.suppress_ahead && worst_held > HELD_NOTE {
        let (who, held) = if i.held_pct >= most_peer {
            (Who::Me, i.held_pct)
        } else {
            let m = i.peers.iter().max_by(|a, b| a.held_pct.total_cmp(&b.held_pct)).expect("a peer is held most");
            (Who::Peer(m.host), m.held_pct)
        };
        let name = who_name(i, who, true);
        // The slip is this machine's own: its figure goes only with a line about this machine.
        let line = match who {
            Who::Me if i.slip_ms >= 1.0 => format!(
                "{name} is a little ahead (held {held:.0}%); lining the machines up (schedule moved {:.0} ms in the last 10 s).",
                i.slip_ms
            ),
            Who::Me => format!("{name} is a little ahead (held {held:.0}%); lining the machines up (a schedule move is due)."),
            Who::Peer(_) => format!("{name} is a little ahead (held {held:.0}%); the machines are lining up."),
        };
        return Verdict {
            kind: Kind::Fine,
            who: None,
            label: "Others",
            row: format!("lining up · {name} held {held:.0}%"),
            cause: String::new(),
            line,
        };
    }
    // Held on a share that is not nothing, with no cause named (a steady offset is being corrected,
    // or no one is ahead): not "fine", though nothing is shown as wrong yet.
    let line = if worst_held > HELD_NOTE {
        format!("Settling: {worst_held:.0}% of frames held, no cause found yet.")
    } else {
        format!("Network fine: {:.1}% of frames held.", i.held_pct)
    };
    Verdict {
        kind: Kind::Fine,
        who: None,
        label: "Others",
        row: format!("level · most held {most_peer:.0}%"),
        cause: String::new(),
        line,
    }
}

/// How far ahead of the slowest machine each is, in frames: `mine` is this machine's newest
/// frame and `theirs` each peer's newest as last heard with its one-way delay in frames
/// (a packet is that old when it arrives). Index 0 is this machine, then the peers in order.
pub fn leads(mine: u64, theirs: &[(u64, f64)]) -> Vec<f64> {
    let mut all = vec![mine as f64];
    all.extend(theirs.iter().map(|&(f, ow)| f as f64 + ow));
    let low = all.iter().copied().fold(f64::MAX, f64::min);
    all.iter().map(|f| f - low).collect()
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
    pub game: &'a str,
    pub secs: f64,
    pub frame: u64,
    pub speed: Option<f64>,
    pub panel: &'a Panel,
    pub rows: &'a [Row],
    pub auto_range: Option<(usize, usize)>,
    pub delays: &'a [DelayRec],
    pub holds: &'a Holds,
    pub boundaries: u64,
    pub stalls: u64,
    pub stall_secs: f64,
    pub longest_ms: f64,
    pub waited_for: Option<usize>,
    pub audio: Option<AudioNote>,
    pub sent: (u64, u64),
    pub received: (u64, u64),
    pub resends: u64,
    pub dups: u64,
    pub bad: u64,
    /// Names of the hosts by index, for the anonymising: P-number is host + 1.
    pub names: &'a [String],
    /// The lateness rule in shadow ([`late_txt`]).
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

fn p(host: usize) -> String {
    format!("P{}", host + 1)
}

/// The report's wording of a sentence: the players' names are P-numbers.
pub fn anonymised(s: &str, names: &[String], me: usize) -> String {
    let mut out = s.replace("This machine", &p(me)).replace("this machine", &p(me));
    // Longest names first, so a name that holds another is replaced whole.
    let mut order: Vec<usize> = (0..names.len()).collect();
    order.sort_by_key(|&h| std::cmp::Reverse(names[h].len()));
    for h in order {
        if !names[h].is_empty() && h != me {
            out = out.replace(&names[h], &p(h));
        }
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
        match (r.panel.auto, r.auto_range) {
            (true, Some((lo, hi))) => format!("automatic {lo}..{hi}"),
            (true, None) => "automatic".to_string(),
            _ => "fixed".to_string(),
        },
        d as f64 * 1000.0 / model2::pacing::FPS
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

/// The perf-log's line a second of the lateness rule in shadow (docs/hw/link-board.md 12.10): D
/// in force, the D the rule would have set (the session host's only), the target, each pair's
/// half-sum (99th percentile, frames) and this machine's offset against each other one (ms,
/// positive: this one ahead).
pub fn late_line(stamp: &str, d: usize, sh: &linknet::Shadow, offsets: &[(usize, f64)]) -> String {
    let off: Vec<String> = offsets.iter().map(|(h, ms)| format!("{} {ms:+.1}", p(*h))).collect();
    format!(
        "{stamp}late          D {d} shadow {} target {} pairs {} offset {}",
        opt(sh.rule.as_ref().map(|r| r.d)),
        opt(sh.target),
        pair_text(&sh.pairs),
        if off.is_empty() { "-".into() } else { off.join(" ") }
    )
}

/// The perf-log's line for a change the lateness rule in shadow would have made: the D in force
/// and the target as they were at that moment.
pub fn late_rule_line(c: &linknet::LateChange) -> String {
    format!(
        "late rule     shadow D -> {} at {:.1} s (D in force {}, target {})",
        c.d,
        c.ms as f64 / 1000.0,
        c.in_force,
        opt(c.target)
    )
}

/// The perf-log's lines for the changes in `changes` (the shadow rule's last 64) not yet logged:
/// those after `seen` ms, which then moves to the newest. Each change is logged once.
pub fn late_rule_lines(changes: &[linknet::LateChange], seen: &mut Option<u64>) -> Vec<String> {
    let last = *seen;
    let new: Vec<String> = changes.iter().filter(|c| last.is_none_or(|s| c.ms > s)).map(late_rule_line).collect();
    if let Some(c) = changes.last().filter(|_| !new.is_empty()) {
        *seen = Some(c.ms);
    }
    new
}

/// The lateness section of `net.txt`: the shadow rule's target and D, its changes, the pairs,
/// and per other machine the offset and the histogram of half-sums (whole frames).
pub fn late_txt(sh: &linknet::Shadow, offsets: &[(usize, f64)], hists: &[(usize, linknet::late::Hist)]) -> Vec<String> {
    let mut v = vec![format!(
        "lateness (the coming delay rule, not yet in charge) target D {}, its D {}; pairs (half-sum, frames) {}",
        opt(sh.target),
        opt(sh.rule.as_ref().map(|r| r.d)),
        pair_text(&sh.pairs)
    )];
    if !sh.changes.is_empty() {
        let c: Vec<String> = sh.changes.iter().map(|c| format!("D {} at {:.1} s", c.d, c.ms as f64 / 1000.0)).collect();
        v.push(format!("  its changes  {}", c.join(", ")));
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(name: &str, held: f64, lead: f64) -> Machine {
        peer_at(1, name, held, lead)
    }

    fn peer_at(host: usize, name: &str, held: f64, lead: f64) -> Machine {
        Machine { host, name: name.into(), held_pct: held, lead, rtt_ms: Some(1.0) }
    }

    fn input<'a>(peers: &'a [Machine]) -> Input<'a> {
        Input {
            speed: Some(100.0),
            emulate_ms: Some(3.1),
            held_pct: 0.0,
            lead: 0.0,
            delay: 2,
            asks: Some(2),
            rtt_ms: Some(1.0),
            peers,
            display_hz: None,
            suppress_ahead: false,
            slip_ms: 0.0,
            redraws: None,
            hold_time_pct: None,
            hold_mean_ms: None,
            p95_ms: None,
        }
    }

    #[test]
    fn a_healthy_link_is_fine_and_says_so() {
        let peers = [peer("Venom", 0.0, 0.1)];
        let v = decide(&input(&peers));
        assert_eq!(v.kind, Kind::Fine);
        assert!(v.cause.is_empty() && !v.wrong());
        assert_eq!(v.label, "Others");
        assert_eq!(v.row, "level · most held 0%");
        assert_eq!(v.line, "Network fine: 0.0% of frames held.");
    }

    #[test]
    fn a_held_machine_that_runs_ahead_is_named_from_either_side() {
        // #45: the machine on the display's clock is held on 95% of frames, 7 frames ahead.
        let peers = [peer("Sam", 0.0, 0.0)];
        let me = Input { held_pct: 95.0, lead: 7.0, delay: 8, ..input(&peers) };
        let v = decide(&me);
        assert_eq!((v.kind, v.who), (Kind::Ahead, Some(Who::Me)));
        assert_eq!(v.cause, "This machine ahead · check its pacing");
        assert_eq!(v.row, "this machine · held 95% · +7.0");
        let me = Input { display_hz: Some(60.0), ..me };
        assert_eq!(decide(&me).cause, "This machine ahead · 60 Hz display");

        let peers = [peer("Venom", 95.0, 7.0)];
        let host = Input { delay: 8, ..input(&peers) };
        let v = decide(&host);
        assert_eq!((v.kind, v.who), (Kind::Ahead, Some(Who::Peer(1))));
        assert_eq!(v.cause, "Venom ahead · check its display or pacing");
        assert_eq!(v.line, "Venom runs ahead (held 95%): check its display or pacing. Network fine.");
    }

    #[test]
    fn a_session_under_speed_names_the_machine_the_others_wait_for() {
        // This machine is held on nothing, the other on 88%: this one is slow.
        let peers = [peer("Sam", 88.0, 7.0)];
        let me = Input { speed: Some(92.0), delay: 8, ..input(&peers) };
        let v = decide(&me);
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Me)));
        assert_eq!(v.cause, "This machine too slow · 92% speed");
        assert_eq!(v.row, "this machine · 92.0% · 3.1 ms");
        // 3.1 ms a frame is no slow CPU, and this machine is held on nothing: not called a slow machine.
        assert_eq!(
            v.line,
            "This machine makes 92% of the frames (3.1 ms a frame) and is held on 0% of boundaries: its emulation is fast and nothing holds it, so check its display or pacing. Sam waits."
        );
        let slow_cpu = Input { emulate_ms: Some(14.0), ..me.clone() };
        assert_eq!(decide(&slow_cpu).line, "This machine is too slow (14.0 ms a frame, 92% speed): Sam waits.");
        // Seen from the other machine: held on 88%, so the peer held least is the cause.
        let peers = [peer("Venom", 0.0, 0.0)];
        let host = Input { speed: Some(92.0), held_pct: 88.0, lead: 7.0, delay: 8, ..input(&peers) };
        let v = decide(&host);
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Peer(1))));
        assert_eq!(v.cause, "Venom too slow · 92% speed");
        assert_eq!(v.row, "Venom · 92.0% speed · held 0%");
        assert_eq!(
            v.line,
            "Venom is too slow (92% speed): this machine waits on 88% of frames. Its own screen says why."
        );
    }

    #[test]
    fn a_fast_machine_that_makes_few_frames_is_named_by_its_redraws_not_called_network_fine() {
        // rc6, Sega Rally's boot: 62% speed, 0.2 ms a frame, held on nothing, 47 redraws a second;
        // the other machine, held on a third, was told "P2 is too slow ... Network fine".
        let peers = [peer("P1", 35.0, 8.0)];
        let me = Input { speed: Some(62.0), emulate_ms: Some(0.2), redraws: Some(47.0), delay: 6, ..input(&peers) };
        let v = decide(&me);
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Me)));
        assert!(v.line.contains("0.2 ms a frame, 47 redraws a second"), "{}", v.line);
        assert!(v.line.contains("its emulation is fast"), "{}", v.line);
        assert!(!v.line.contains("Network fine") && !v.line.contains("too slow ("), "{}", v.line);
        // The other machine's side says whose screen to look at, not that the network is fine.
        let peers = [peer("P2", 0.0, 0.0)];
        let host = Input { speed: Some(62.0), held_pct: 35.0, lead: 8.0, delay: 6, ..input(&peers) };
        let v = decide(&host);
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Peer(1))));
        assert!(!v.line.contains("Network fine"), "{}", v.line);
    }

    #[test]
    fn few_long_holds_that_cost_a_tenth_of_the_time_are_the_networks_spikes() {
        // Over Rev, rc6, mid-race, joiner log 675.7 to 706.0 s: 89.5% speed, 1.6 ms a frame, 60
        // redraws a second, 113 holds in 30 s (7% of boundaries), 12% of the time, 33 ms each, round
        // trip p95 93 ms; each machine said its own display, or the other, was the cause.
        let peers = [peer("P1", 6.0, 0.5)];
        let me = Input {
            speed: Some(89.5),
            emulate_ms: Some(1.6),
            redraws: Some(60.0),
            held_pct: 7.0,
            hold_time_pct: Some(12.0),
            hold_mean_ms: Some(33.0),
            p95_ms: Some(93.0),
            delay: 4,
            ..input(&peers)
        };
        let v = decide(&me);
        assert_eq!((v.kind, v.who), (Kind::Network, None));
        assert!(v.line.starts_with("Network spikes"), "{}", v.line);
        assert!(!v.line.contains("display"), "{}", v.line);
        // The rc6 Sega Rally boot, seen from the host that waited for a joiner at 62%: held on 34%
        // of boundaries for 17 ms and over, 25% of the time. Still a slow peer, named.
        let peers = [peer("P2", 0.0, 0.0)];
        let host = Input {
            speed: Some(62.0),
            held_pct: 34.0,
            lead: 8.0,
            hold_time_pct: Some(25.0),
            hold_mean_ms: Some(20.0),
            delay: 6,
            ..input(&peers)
        };
        let v = decide(&host);
        assert_eq!((v.kind, v.who), (Kind::Slow, Some(Who::Peer(1))));
        assert!(v.line.starts_with("P2 is too slow"), "{}", v.line);
        // Full speed: nothing to say.
        assert_eq!(decide(&Input { speed: Some(100.0), ..me }).kind, Kind::Fine);
    }

    #[test]
    fn slow_is_looked_for_before_ahead_and_needs_a_speed() {
        // The same held 88% with full speed is "ahead", with an unmeasured speed too.
        let peers = [peer("Venom", 0.0, 0.0)];
        let held = Input { held_pct: 88.0, lead: 7.0, delay: 8, ..input(&peers) };
        assert_eq!(decide(&held).kind, Kind::Ahead);
        assert_eq!(decide(&Input { speed: None, ..held.clone() }).kind, Kind::Ahead);
        assert_eq!(decide(&Input { speed: Some(92.0), ..held }).kind, Kind::Slow);
        // Speed in tolerance is not slow.
        assert_eq!(decide(&Input { speed: Some(98.6), ..input(&peers) }).kind, Kind::Fine);
        assert_eq!(decide(&Input { speed: Some(98.4), ..input(&peers) }).kind, Kind::Slow);
    }

    #[test]
    fn a_link_that_asks_for_more_delay_than_is_set_is_the_network() {
        let peers = [peer("Venom", 0.0, 0.0)];
        let i = Input { held_pct: 40.0, lead: 3.0, delay: 4, asks: Some(7), rtt_ms: Some(110.0), ..input(&peers) };
        let v = decide(&i);
        assert_eq!((v.kind, v.who), (Kind::Network, None));
        assert_eq!(v.cause, "Network trouble · round trip 110 ms");
        // A hold that the round trip does not explain, with no machine ahead, is still reported, but only when large.
        let i = Input { held_pct: 40.0, asks: Some(2), ..input(&peers) };
        assert_eq!(decide(&i).kind, Kind::Network);
        assert_eq!(decide(&i).cause, "Held on 40% of frames");
        let i = Input { held_pct: 20.0, asks: Some(2), ..input(&peers) };
        assert_eq!(decide(&i).kind, Kind::Fine, "between 10 and 30% with no cause is only yellow");
    }

    #[test]
    fn no_verdict_is_shown_for_the_first_ten_seconds() {
        assert!(warming(0) && warming(574));
        assert!(!warming(575));
        assert!(WARM as f64 / model2::pacing::FPS > 9.9);
    }

    #[test]
    fn a_peer_is_named_by_its_host_not_its_place_in_the_list() {
        // Host 1 has left: the one peer left is host 2 and the verdict is about it.
        let peers = [peer_at(2, "Cy", 95.0, 7.0)];
        let v = decide(&Input { delay: 8, ..input(&peers) });
        assert_eq!(v.who, Some(Who::Peer(2)));
        assert_eq!(v.cause, "Cy ahead · check its display or pacing");
        let calm = [peer_at(2, "Cy", 0.0, 0.0)];
        let slow = decide(&Input { speed: Some(92.0), held_pct: 88.0, ..input(&calm) });
        assert_eq!((slow.kind, slow.who), (Kind::Slow, Some(Who::Peer(2))));
        // Two peers: the one held most is named, whichever place it has.
        let peers = [peer_at(1, "Bo", 0.0, 0.0), peer_at(3, "Dee", 60.0, 4.0)];
        assert_eq!(decide(&Input { delay: 8, ..input(&peers) }).who, Some(Who::Peer(3)));
    }

    #[test]
    fn a_steady_offset_being_corrected_is_not_ahead_and_alone_is_fine() {
        let peers = [peer("Venom", 0.0, 0.0)];
        let held = Input { held_pct: 90.0, lead: 3.0, delay: 4, ..input(&peers) };
        assert_eq!(decide(&held).kind, Kind::Ahead);
        let v = decide(&Input { suppress_ahead: true, ..held.clone() });
        assert_eq!(v.kind, Kind::Fine, "no Network verdict either: the slip is fixing it");
        assert!(!v.line.contains("Network fine"), "held on 90%: not called fine: {}", v.line);
        assert!(v.line.contains("a little ahead") && v.line.contains("lining the machines up"), "{}", v.line);
        assert!(!v.line.contains("Settling") && !v.line.contains("check its"), "{}", v.line);
        // A sub-frame offset (lead under 0.5), held 22%: named the same, not "Settling".
        let small = Input { held_pct: 22.0, lead: 0.2, delay: 2, suppress_ahead: true, slip_ms: 13.2, ..input(&peers) };
        let v = decide(&small);
        assert_eq!(v.kind, Kind::Fine);
        assert_eq!(v.line, "This machine is a little ahead (held 22%); lining the machines up (schedule moved 13 ms in the last 10 s).");
        // A peer held most while this machine slips: the peer is named, with none of this machine's figure.
        let theirs = [peer_at(1, "Cy", 30.0, 0.2)];
        let v = decide(&Input {
            held_pct: 12.0,
            lead: 0.2,
            delay: 2,
            suppress_ahead: true,
            slip_ms: 13.2,
            ..input(&theirs)
        });
        assert_eq!(v.line, "Cy is a little ahead (held 30%); the machines are lining up.");
        assert!(!v.line.contains(" ms"), "{}", v.line);
        let v = decide(&Input { suppress_ahead: false, ..small });
        assert!(v.line.starts_with("Settling"), "without the slip it is still unexplained: {}", v.line);
        // A slow session is not an offset, and a link that asks for more is still the network.
        assert_eq!(decide(&Input { suppress_ahead: true, speed: Some(92.0), ..held.clone() }).kind, Kind::Slow);
        let alone = decide(&Input { speed: Some(90.0), held_pct: 90.0, ..input(&[]) });
        assert_eq!((alone.kind, alone.row.as_str()), (Kind::Fine, "alone"));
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
    fn a_hold_under_the_threshold_is_not_a_problem() {
        let peers = [peer("Venom", 10.0, 3.0)];
        let i = Input { held_pct: 10.0, lead: 3.0, ..input(&peers) };
        let v = decide(&i);
        assert_eq!(v.kind, Kind::Fine);
        assert_eq!(v.row, "level · most held 10%");
    }

    #[test]
    fn the_lead_is_against_the_slowest_machine() {
        // Mine is 7 frames past a peer whose newest frame arrived one frame old.
        let l = leads(1007, &[(1000, 1.0), (1006, 1.0)]);
        assert_eq!(l, [6.0, 0.0, 6.0]);
        assert_eq!(leads(10, &[]), [0.0]);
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
                who: Some(Who::Peer(1)),
                label: "Ahead",
                row: String::new(),
                cause: String::new(),
                line: "Venom runs ahead (held 95%): check its display or pacing. Network fine.".into(),
            },
            players: 2,
            delay: 8,
            auto: true,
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
        let sh = linknet::Shadow {
            pairs: vec![linknet::late::Pair { a: 0, b: 1, half: 0.5, need: 2 }],
            target: Some(2),
            rule: Some(linknet::late::LateRule::new(3, 2, 8)),
            changes: vec![linknet::LateChange { ms: 40_000, d: 3, in_force: 2, target: Some(3) }],
        };
        assert_eq!(late_rule_line(&sh.changes[0]), "late rule     shadow D -> 3 at 40.0 s (D in force 2, target 3)");
        // Each change is logged once, however often the lines are taken.
        let mut seen = None;
        let mut changes = sh.changes.clone();
        assert_eq!(late_rule_lines(&changes, &mut seen), vec![late_rule_line(&changes[0])]);
        assert_eq!(late_rule_lines(&changes, &mut seen), Vec::<String>::new());
        changes.push(linknet::LateChange { ms: 41_000, d: 4, in_force: 2, target: Some(4) });
        assert_eq!(late_rule_lines(&changes, &mut seen), vec![late_rule_line(&changes[1])]);
        assert_eq!((late_rule_lines(&changes, &mut seen).len(), seen), (0, Some(41_000)));
        let late = late_txt(&sh, &[(1, -2.5)], &[(1, hist)]);
        assert_eq!(
            late_line("", 4, &sh, &[(1, -2.5)]),
            "late          D 4 shadow 3 target 2 pairs P1-P2 0.50 offset P2 -2.5"
        );
        let t = net_txt(&Report {
            version: "0.0",
            proto: 5,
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
        assert!(t.contains("delay    automatic 2..8, now 8"), "{t}");
        assert!(t.contains("frame    262   2 -> 4   P2 held 95% of 4 s"), "{t}");
        assert!(t.contains("P1 *     host"), "{t}");
        assert!(
            t.contains("target D 2, its D 3; pairs (half-sum, frames) P1-P2 0.50\n  its changes  D 3 at 40.0 s\n"),
            "{t}"
        );
        assert!(t.contains("  with P2  offset -2.5 ms; half-sums by frames  0..1 900   1..2 4\n"), "{t}");
    }
}
