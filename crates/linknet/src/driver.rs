//! The frame-boundary exchange of a networked link: what `LinkHub::exchange`
//! does for machines in one process, with the other hosts' records coming over
//! the session. The host runs its frame, calls [`NetLink::boundary`], and if
//! that says [`Step::Stalled`] runs nothing and calls it again (after other
//! work, or a short sleep) until it says done: the others' records for the
//! frame the delay asks for are then in and the machine goes on, exactly as
//! it would in a same-process run with the same delay.

use crate::late::{self, DelayRule, Pair};
use crate::session::{End, Event, Session};
use crate::wire::{Params, MADE_UNKNOWN};
use model2::link::{HubLog, LinkHub, LinkPort, NodeRec};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The machines a host runs, as the boundary exchange sees them: what each local node shows
/// the link at a boundary, and the others' records written into them once it passes. The
/// player's and the headless run's are the emulated buses; the simulator's ([`crate::sim`])
/// make up their records.
pub trait Machines {
    /// Local node `node` (the `k`th local one) at boundary `frame`: its record, put in `hub`.
    fn record(&mut self, hub: &mut LinkHub, k: usize, node: usize, frame: u64) -> NodeRec;
    /// Boundary `frame` passes: give the local nodes what their views hold.
    fn apply(&mut self, hub: &mut LinkHub, local: &[usize], frame: u64) -> HubLog;
}

impl<P: LinkPort + ?Sized> Machines for [&mut P] {
    fn record(&mut self, hub: &mut LinkHub, k: usize, node: usize, frame: u64) -> NodeRec {
        hub.put_local(node, frame, &*self[k])
    }

    fn apply(&mut self, hub: &mut LinkHub, local: &[usize], frame: u64) -> HubLog {
        let mut local: Vec<(usize, &mut P)> = local.iter().copied().zip(self.iter_mut().map(|b| &mut **b)).collect();
        hub.apply(frame, &mut local)
    }
}

pub enum Step {
    /// The boundary was passed; the hub's log lines.
    Done(HubLog),
    /// The others' records for this boundary have not all arrived.
    Stalled,
    /// The session is over.
    End(End),
}

#[derive(Clone, Debug, Default)]
pub struct StallStats {
    /// Boundaries that had to wait, and the time spent waiting (all, and the longest).
    pub stalls: u64,
    pub stall_time: Duration,
    pub longest: Duration,
    pub boundaries: u64,
    /// The first long wait in the warm-up ([`START_WAIT`]): the others' game loading. It is kept
    /// here, not in the counts above; a second one is a stall like any other.
    pub start_wait: Duration,
}

impl StallStats {
    /// Whether a wait of `d` that has just ended is the start wait ([`START_WAIT`]): the first one
    /// this long in the warm-up. It is then kept in `start_wait`, and the caller leaves it out of
    /// the stall counts.
    pub fn take_start_wait(&mut self, d: Duration) -> bool {
        let is = d >= START_WAIT && self.boundaries < WARMUP_BOUNDARIES as u64 && self.start_wait.is_zero();
        if is {
            self.start_wait = d;
        }
        is
    }
}

/// Something the player should tell the user about the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// A player left (`lost`: its connection went silent); the survivors are agreeing the drop frame.
    Left { host: usize, name: String, lost: bool },
    /// The survivors agreed the drop frame of a player who left: from the next frame its node is frozen.
    Dropped { host: usize, name: String, frame: u64 },
    /// The session host announced that D becomes `d` from boundary `from` (every host switches
    /// there); `old` is the D in force before the change.
    DelayChange { from: u64, old: usize, d: usize, announced_at: u64 },
}

/// The first boundaries a host passes (about 5 s) are left out of the held share it reports: the
/// machines load and warm up at different speeds, and a held boundary then is a late start, not a
/// poor network. By boundaries, not by time since the session was made: a host that loads slowly
/// stalls later in wall time than one that loads fast.
pub const WARMUP_BOUNDARIES: u32 = 300;

/// The shortest wait that counts as a held boundary (in the stall counts and the held share):
/// shorter ones are noise from the half-millisecond retry.
pub const HELD_MIN: std::time::Duration = std::time::Duration::from_millis(1);
/// The first wait this long in the first [`WARMUP_BOUNDARIES`] boundaries is the others' game
/// still loading (a slow machine, seconds), not a hold: it is left out of the stall counts and the
/// verdict, as the warm-up is, and kept in [`StallStats::start_wait`]. Only the first: a later long
/// wait, even in the warm-up, is an outage and counts.
pub const START_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// What the lateness says the link needs (docs/hw/link-board.md 12.10), worked out at every
/// boundary passed on every host (the session host's [`DelayRule`] sets D from it).
#[derive(Clone, Debug, Default)]
pub struct Need {
    /// Every pair measured both ways, as this host's lateness rows have it.
    pub pairs: Vec<Pair>,
    /// The D the pairs need, within the range D may move in (the session's, within the
    /// profile's ceiling; with a fixed D, 1 to 60).
    pub target: Option<usize>,
}

/// The share of boundaries held over the last few seconds, every held boundary counted, the first
/// [`WARMUP_BOUNDARIES`] left out: what this host tells the others (`wire::Data::held_pct`).
#[derive(Clone, Debug, Default)]
pub struct HeldShare {
    /// (second, boundaries, held), the last few seconds.
    secs: VecDeque<(u64, u32, u32)>,
    seen: u32,
}

impl HeldShare {
    /// Seconds the share is over, and the fewest boundaries it is given from.
    pub const SPAN_S: u64 = 4;
    pub const MIN: u32 = 30;

    /// A boundary passed at `now_ms`, held or not.
    pub fn record(&mut self, now_ms: u64, held: bool) {
        if self.seen < WARMUP_BOUNDARIES {
            self.seen += 1;
            return;
        }
        let sec = now_ms / 1000;
        match self.secs.back_mut() {
            Some(b) if b.0 == sec => {
                b.1 += 1;
                b.2 += held as u32;
            }
            _ => self.secs.push_back((sec, 1, held as u32)),
        }
        while self.secs.front().is_some_and(|b| b.0 + Self::SPAN_S <= sec) {
            self.secs.pop_front();
        }
    }

    /// The percent held over the last [`HeldShare::SPAN_S`] seconds up to `now_ms` (0 with
    /// fewer than [`HeldShare::MIN`] boundaries).
    pub fn pct(&self, now_ms: u64) -> u8 {
        let sec = now_ms / 1000;
        let (b, h) = self.secs.iter().filter(|k| k.0 + Self::SPAN_S > sec).fold((0, 0), |a, k| (a.0 + k.1, a.1 + k.2));
        if b < Self::MIN {
            return 0;
        }
        (h as f32 * 100.0 / b as f32).round().min(100.0) as u8
    }
}

/// This host's frames made against the frames its clock made due, over the last few seconds, the
/// time it spent waiting for the others' records (a wait in progress too) and its stops
/// ([`STOP_MIN`]) left out: what says
/// whether this machine keeps the arcade's pace when nothing holds it (`wire::Data::made_pct`,
/// the verdict's Slow). A machine held by a slow peer makes all it is let make (100%); the slow
/// machine makes less (90% for one at 90% speed), whatever the others do; one that runs fast makes
/// more; one whose game stopped a moment makes its frames outside the stop. A pause of this
/// machine starts the window again.
#[derive(Clone, Debug, Default)]
pub struct MadeShare {
    /// (ms into the session, boundaries passed, ms waited in all), a sample at least
    /// [`MadeShare::EVERY_MS`] apart, one kept from before the span.
    samples: VecDeque<(f64, u64, f64)>,
}

impl MadeShare {
    /// The span it is over, the least it is given from (ms), and how far apart samples are kept.
    pub const SPAN_MS: f64 = 5000.0;
    pub const MIN_MS: f64 = 2000.0;
    const EVERY_MS: f64 = 250.0;

    /// A boundary passed: `boundaries` in all, `waited_ms` spent waiting in all, at `now_ms`.
    pub fn record(&mut self, now_ms: f64, boundaries: u64, waited_ms: f64) {
        if self.samples.back().is_some_and(|b| now_ms - b.0 < Self::EVERY_MS) {
            return;
        }
        self.samples.push_back((now_ms, boundaries, waited_ms));
        while self.samples.len() > 1 && now_ms - self.samples[1].0 >= Self::SPAN_MS {
            self.samples.pop_front();
        }
    }

    /// Start again (after a pause).
    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// The percent made against due at `now_ms` with `boundaries` passed and `waited_ms` waited
    /// in all (a wait in progress included), at `fps` frames due a second; None over less than
    /// [`MadeShare::MIN_MS`] of time not spent waiting.
    pub fn pct(&self, now_ms: f64, boundaries: u64, waited_ms: f64, fps: f64) -> Option<f64> {
        let a = self.samples.front()?;
        let ran_ms = (now_ms - a.0) - (waited_ms - a.2);
        (ran_ms >= Self::MIN_MS).then(|| boundaries.saturating_sub(a.1) as f64 / (ran_ms / 1000.0 * fps) * 100.0)
    }
}

/// A gap this long between two calls into the link (a boundary tried, a pump, a keepalive) is a
/// stop of this machine's game: its main thread ran nothing at all (a PC stalled, a window
/// dragged; issue #54). A running machine calls every few milliseconds (the pacer pumps every
/// 2 ms), a slow one every frame, a paused one keeps the session alive. The others wait for a
/// stopped machine, as lockstep requires; the stop is left out of its frames due, as a wait is
/// ([`MadeShare`]), so a one-off stop is not slowness, and the others are told of it
/// (`wire::Data::stopped`) for [`STOP_NEWS`].
///
/// 60 ms is a bit over three frames: the pauses seen on a tester's PC (70 to 230 ms, issue #45)
/// are stops, where at 250 ms they read as a machine making 96 to 98% of its frames. A machine
/// too slow to give 60 ms between two calls (under 17 frames a second) would be all stops, so a
/// gap under [`STOP_SURE`] that follows another gap of [`STOP_MIN`] or more, with no call
/// between them, is a slow frame, not a stop.
pub const STOP_MIN: Duration = Duration::from_millis(60);
/// A gap this long is a stop even right after another gap.
pub const STOP_SURE: Duration = Duration::from_millis(250);
/// How long after a stop it is told to the others (and the verdict names it).
pub const STOP_NEWS: Duration = Duration::from_secs(5);

/// This machine's stops ([`STOP_MIN`]).
#[derive(Clone, Debug, Default)]
pub struct Stops {
    last_call: Option<Instant>,
    /// The last gap was one of [`STOP_MIN`] or more.
    after_gap: bool,
    /// (when it ended, how long), those of the last [`STOP_NEWS`].
    recent: VecDeque<(Instant, Duration)>,
    /// Stops in all, and their time.
    pub count: u64,
    pub total: Duration,
}

impl Stops {
    /// A call into the link at `now`: the stop it ends, if the last call was [`STOP_MIN`] or
    /// more before (none before the first call).
    pub fn call(&mut self, now: Instant) -> Option<Duration> {
        let last = self.last_call.replace(now)?;
        while self.recent.front().is_some_and(|r| now.saturating_duration_since(r.0) > STOP_NEWS) {
            self.recent.pop_front();
        }
        let gap = now.saturating_duration_since(last);
        let long = gap >= STOP_MIN;
        let after_gap = std::mem::replace(&mut self.after_gap, long);
        if !long || (after_gap && gap < STOP_SURE) {
            return None;
        }
        self.recent.push_back((now, gap));
        self.count += 1;
        self.total += gap;
        Some(gap)
    }

    /// The longest stop that ended within [`STOP_NEWS`] of `now`.
    pub fn longest(&self, now: Instant) -> Option<Duration> {
        self.recent.iter().filter(|r| now.saturating_duration_since(r.0) <= STOP_NEWS).map(|r| r.1).max()
    }
}

/// A stop's length as [`crate::wire::Data::stopped`] carries it (hundredths of a second).
pub fn stop_cs(d: Duration) -> u16 {
    (d.as_secs_f64() * 100.0).round().clamp(1.0, u16::MAX as f64) as u16
}

pub struct NetLink {
    pub hub: LinkHub,
    pub sess: Session,
    /// What has happened since the player last took it ([`NetLink::take_notices`]).
    notices: Vec<Notice>,
    local: Vec<usize>,
    put_frame: u64,
    /// The one hold timer: since when the boundary now held has waited (not across a pause of
    /// this machine), and whether another machine said it was paused during the wait.
    waiting_since: Option<Instant>,
    wait_paused: bool,
    /// The wait that ended at the last boundary passed, if it counts as one (not the start
    /// wait, not a pause of any machine; shorter than `HELD_MIN` included).
    pub last_wait: Option<Duration>,
    pub stalls: StallStats,
    /// The session host's rule for an adaptive D (None: D is fixed, or this host does not decide),
    /// and a scripted plan of `(frame, D)` announcements (a test).
    pub rule: Option<DelayRule>,
    pub plan: Vec<(u64, usize)>,
    /// What the lateness says the link needs, and the range its target is kept in.
    pub need: Need,
    range: (usize, usize),
    /// The held share of boundaries, for the other hosts.
    pub held: HeldShare,
    /// Frames made against due, and the time waited in all (every wait, ms) it leaves out.
    pub made: MadeShare,
    /// The time left out of the frames due in all, ms: every wait for the others, every stop.
    waited_ms: f64,
    /// This machine's stops (its game ran nothing for a moment).
    pub stops: Stops,
    began: Instant,
    /// The D in force at the last boundary passed.
    cur_d: usize,
    /// The delay changes the hub knows, as `(from, d)`, for the session's log.
    pub history: Vec<(u64, usize)>,
    seen_changes: usize,
}

impl NetLink {
    pub fn new(mut hub: LinkHub, sess: Session) -> NetLink {
        // Records are kept a while for the session's own resends and checks.
        hub.keep = 0;
        let local = sess.local_nodes().to_vec();
        let cur_d = hub.delay;
        let began = sess.now();
        let profile = sess.params.profile;
        // A fixed D's target is not kept in any profile's range: it says what the link needs
        // (the verdict's "needs D 7" with D fixed at 5), and nothing acts on it.
        let range = sess.adaptive.map_or((1, 60), |(lo, hi)| {
            let r = DelayRule::new(profile, lo, hi);
            (r.lo, r.hi)
        });
        let rule = sess.adaptive.filter(|_| sess.me == 0).map(|(lo, hi)| DelayRule::new(profile, lo, hi));
        NetLink {
            rule,
            need: Need::default(),
            range,
            held: HeldShare::default(),
            made: MadeShare::default(),
            waited_ms: 0.0,
            stops: Stops::default(),
            hub,
            sess,
            notices: Vec::new(),
            local,
            put_frame: 0,
            waiting_since: None,
            wait_paused: false,
            last_wait: None,
            stalls: StallStats::default(),
            plan: Vec::new(),
            began,
            cur_d,
            history: Vec::new(),
            seen_changes: 0,
        }
    }

    fn now_ms(&self) -> u64 {
        (self.sess.now() - self.began).as_millis() as u64
    }

    fn now_f(&self) -> f64 {
        (self.sess.now() - self.began).as_secs_f64() * 1000.0
    }

    /// This host's frames made against due over the last few seconds (percent, [`MadeShare`]),
    /// a wait in progress left out as well.
    pub fn made_pct(&self) -> Option<f64> {
        let open = self.held_for().map_or(0.0, |w| w.as_secs_f64() * 1000.0);
        self.made.pct(self.now_f(), self.stalls.boundaries, self.waited_ms + open, self.sess.fps)
    }

    /// The delay D in force at the last boundary this host passed.
    pub fn delay(&self) -> usize {
        self.cur_d
    }

    /// The range D may move in on this session (the session's, within the profile's ceiling;
    /// with a fixed D, 1 to 60), the target's.
    pub fn delay_range(&self) -> (usize, usize) {
        self.range
    }

    /// The D it will be, when a change is announced and not yet reached.
    pub fn delay_next(&self) -> Option<usize> {
        self.hub.changes().last().filter(|c| c.from > self.put_frame).map(|c| c.d)
    }

    /// Whether this host is the one that decides D (the session host).
    pub fn decides(&self) -> bool {
        self.sess.me == 0
    }

    /// The change this host announces with its record of `frame`, if any: `(from, D)`.
    fn pick_change(&mut self, frame: u64) -> Option<(u64, u8)> {
        // One change at a time: the last one has taken effect and this host has noticed (the
        // boundary that reaches it passes after this record is made, so wait a frame more).
        if !self.decides() || self.hub.change_pending(frame) || self.cur_d != self.hub.delay_at(frame) || frame < 2 {
            return None;
        }
        let d = self.hub.delay_at(frame);
        let want = match self.plan.first().copied() {
            Some((at, n)) if at <= frame => {
                self.plan.remove(0);
                Some(n)
            }
            Some(_) => None,
            None => {
                let now = self.now_ms();
                self.rule.as_mut().and_then(|r| r.decide(now, d))
            }
        };
        let n = want?.clamp(1, 60);
        // Every other host holds this record before it passes the boundary D - 1 frames on, so
        // `from` a frame or two beyond that reaches no host too late.
        (n != d).then_some((frame + d as u64 + 1, n as u8))
    }

    pub fn params(&self) -> &Params {
        &self.sess.params
    }

    /// The local nodes (in the order `buses` is given to [`NetLink::boundary`]).
    pub fn local_nodes(&self) -> &[usize] {
        &self.local
    }

    /// The machines have run frame `frame - 1` (`frame` counts from 1, as `Machine::frames`
    /// does): make their records, send them, and pass the boundary if the
    /// others' have arrived.
    pub fn boundary<P: LinkPort + ?Sized>(&mut self, frame: u64, buses: &mut [&mut P]) -> Step {
        assert_eq!(buses.len(), self.local.len());
        self.step(frame, buses)
    }

    /// The same for any [`Machines`].
    pub fn step<M: Machines + ?Sized>(&mut self, frame: u64, machines: &mut M) -> Step {
        self.woke();
        self.sess.paused = false;
        if self.put_frame != frame {
            let change = self.pick_change(frame);
            for (k, &node) in self.local.clone().iter().enumerate() {
                let mut rec = machines.record(&mut self.hub, k, node, frame);
                if let (0, Some((from, d))) = (k, change) {
                    rec.change = Some((from, d));
                    self.hub.schedule_delay(from, d as usize);
                    self.note_changes(frame);
                }
                self.sess.publish(node, frame, rec);
            }
            self.put_frame = frame;
            self.stalls.boundaries += 1;
        }
        self.take_events();
        // Only an error (a state mismatch) ends the session: a player who leaves does not.
        if let Some(e) = &self.sess.end {
            return Step::End(e.clone());
        }
        if !self.hub.has_all(frame, &self.local) {
            let now = self.sess.now();
            self.waiting_since.get_or_insert(now);
            // Waiting on a machine that is paused is a pause, not a hold (pace-3).
            self.wait_paused |= self.sess.peer_paused();
            return Step::Stalled;
        }
        // A wait under `HELD_MIN` is timing noise (the held frame is tried every half
        // millisecond), not a hold.
        let now_i = self.sess.now();
        let waited = self.waiting_since.take().map(|t| now_i - t);
        // Every wait is left out of the frames due (a pause's, the start's too): it is no
        // slowness of this machine.
        self.waited_ms += waited.map_or(0.0, |w| w.as_secs_f64() * 1000.0);
        let paused = std::mem::take(&mut self.wait_paused);
        let start_wait = !paused && waited.is_some_and(|d| self.stalls.take_start_wait(d));
        self.last_wait = waited.filter(|_| !start_wait && !paused);
        let held = self.last_wait.filter(|d| *d >= HELD_MIN).inspect(|&d| {
            self.stalls.stalls += 1;
            self.stalls.stall_time += d;
            self.stalls.longest = self.stalls.longest.max(d);
        });
        let now = self.now_ms();
        // A change takes effect at this boundary.
        self.cur_d = self.hub.delay_at(frame);
        // Every held boundary counts in what the others are told (protocol 7).
        self.held.record(now, held.is_some());
        self.sess.held_pct = self.held.pct(now);
        let now_f = self.now_f();
        self.made.record(now_f, self.stalls.boundaries, self.waited_ms);
        self.sess.made_pct = self.made_pct().map_or(MADE_UNKNOWN, crate::wire::made_byte);
        if self.sess.lateness.from().is_none() && self.link_up(frame) {
            self.sess.lateness.begin(frame);
        }
        self.need_step(now);
        Step::Done(machines.apply(&mut self.hub, &self.local, frame))
    }

    /// Whether every node's record that the local views take at boundary `frame` says its board
    /// has started (what the hub's "link ready" waits for): the lateness is measured from the
    /// first such boundary on (`late::Lateness::begin`). A node that has left does not count.
    fn link_up(&self, frame: u64) -> bool {
        let hub = &self.hub;
        self.local.iter().all(|&j| {
            hub.view_frame(j, frame).is_some_and(|vf| {
                (0..hub.nodes).all(|i| hub.left_at(i).is_some() || hub.rec(i, vf).is_some_and(|r| r.started))
            })
        })
    }

    /// What the pairs need at a boundary passed, `now` ms into the session; the rule is told.
    fn need_step(&mut self, now: u64) {
        self.need.pairs = late::pairs(&self.sess.late_rows());
        self.need.target = late::target(&self.need.pairs, self.range.0, self.range.1);
        if let Some(r) = self.rule.as_mut() {
            r.observe(now, self.need.target);
        }
    }

    /// While the machine is not running (a menu over the game): keep the session
    /// alive and take what arrives, so the others see a host that is only paused.
    pub fn keepalive(&mut self) {
        // The others are told (`wire::FLAG_PAUSED`), and a wait in progress starts again when
        // the game runs again: a pause is not a hold.
        self.woke();
        self.sess.paused = true;
        self.waiting_since = None;
        self.wait_paused = false;
        self.made.clear();
        self.take_events();
    }

    /// Pump the session between boundaries (acknowledgements, pings and resends on time, the
    /// others' records into the hub as they come).
    pub fn pump(&mut self) {
        self.woke();
        self.sess.paused = false;
        self.take_events();
    }

    /// A call into the link: a stop that it ends ([`STOP_MIN`]) is left out of the frames due and
    /// out of a wait in progress (the stop is no wait for the others), and what the others are
    /// told of this machine's stops is brought up to date.
    fn woke(&mut self) {
        let now = self.sess.now();
        if let Some(gap) = self.stops.call(now) {
            self.waited_ms += gap.as_secs_f64() * 1000.0;
            if let Some(t) = self.waiting_since.as_mut() {
                *t = (*t + gap).min(now);
            }
        }
        self.sess.stopped = self.stops.longest(now).map_or(0, stop_cs);
    }

    /// The longest stop of this machine's game of the last [`STOP_NEWS`], if any.
    pub fn stopped(&self) -> Option<Duration> {
        self.stops.longest(self.sess.now())
    }

    /// How long the boundary now held has waited, if it is held (from the end of a pause of
    /// this machine, if one came in between).
    pub fn held_for(&self) -> Option<Duration> {
        self.waiting_since.map(|t| self.sess.now().saturating_duration_since(t))
    }

    /// Pump the session and take what it brought: records into the hub, a player's leaving
    /// into a notice, an agreed drop frame into the hub (the node is frozen after it).
    fn take_events(&mut self) {
        for ev in self.sess.pump() {
            match ev {
                Event::Rec { node, frame, rec } => {
                    self.hub.put(node, frame, rec);
                    self.note_changes(frame);
                }
                Event::Left { host, name, lost } => self.notices.push(Notice::Left { host, name, lost }),
                Event::Dropped { host, frame } => {
                    for &node in self.sess.nodes_of_host(host) {
                        self.hub.leave(node, frame);
                    }
                    let name = self.sess.name_of(host);
                    self.notices.push(Notice::Dropped { host, name, frame });
                }
            }
        }
    }

    /// Notice the delay changes the hub has learnt since last looked.
    fn note_changes(&mut self, announced_at: u64) {
        while self.seen_changes < self.hub.changes().len() {
            let c = self.hub.changes()[self.seen_changes];
            let old = if self.seen_changes == 0 { self.hub.delay } else { self.hub.changes()[self.seen_changes - 1].d };
            self.seen_changes += 1;
            self.history.push((c.from, c.d));
            self.notices.push(Notice::DelayChange { from: c.from, old, d: c.d, announced_at });
        }
    }

    /// The notices since the last call.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    /// After the last boundary: keep the session going until the other hosts
    /// hold everything of ours they will need (or `limit` passes), then say goodbye.
    /// Returns when it is time to stop.
    pub fn linger(&mut self, last: u64, limit: Duration) {
        let t = Instant::now();
        while t.elapsed() < limit && self.sess.end.is_none() && self.sess.acked_by_all() < last {
            let _ = self.sess.pump();
            std::thread::sleep(Duration::from_micros(200));
        }
        self.sess.bye("finished");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_held_share_counts_every_held_boundary_of_the_last_4_s_after_the_warm_up() {
        let mut h = HeldShare::default();
        // The warm-up's holds are not counted.
        for i in 0..WARMUP_BOUNDARIES as u64 {
            h.record(i * 17, true);
        }
        assert_eq!(h.pct(5100), 0);
        // From 6 s: a quarter held for 4 s, then none; every held boundary counts (runs too).
        let at = |i: u64| 6000 + i * 1000 / 60;
        for i in 0..240 {
            h.record(at(i), i % 4 < 1);
        }
        assert_eq!(h.pct(at(239)), 25);
        for i in 240..420 {
            h.record(at(i), false);
        }
        // 9 to 12 s: the last held second only (15 of 240).
        assert_eq!(h.pct(at(419)), 6);
        for i in 420..480 {
            h.record(at(i), false);
        }
        assert_eq!(h.pct(at(479)), 0);
        // Too few boundaries say nothing.
        let mut few = HeldShare { seen: WARMUP_BOUNDARIES, ..HeldShare::default() };
        for i in 0..HeldShare::MIN - 1 {
            few.record(i as u64 * 100, true);
        }
        assert_eq!(few.pct(2900), 0);
        few.record(2950, true);
        assert_eq!(few.pct(2950), 100);
    }

    #[test]
    fn frames_made_leave_the_waits_out_and_name_a_slow_machine() {
        let fps = model2::pacing::FPS;
        let period = 1000.0 / fps;
        // Boundaries passed one a frame period (`speed` of it), `wait` ms of each spent waiting.
        let run = |speed: f64, wait: f64, secs: f64| {
            let mut m = MadeShare::default();
            let (mut t, mut waited, mut b) = (0.0, 0.0, 0u64);
            while t < secs * 1000.0 {
                t += period / speed + wait;
                waited += wait;
                b += 1;
                m.record(t, b, waited);
            }
            (m, t, b, waited)
        };
        let pct = |(m, t, b, w): (MadeShare, f64, u64, f64)| m.pct(t, b, w, fps).unwrap();
        assert!((pct(run(1.0, 0.0, 8.0)) - 100.0).abs() < 0.5);
        // Held 9 ms at every boundary (a slow peer, the network): all it was let make.
        assert!((pct(run(1.0, 9.0, 8.0)) - 100.0).abs() < 0.5);
        // A machine at 90% of the clock makes 90%, held or not; one at 110% makes 110%.
        assert!((pct(run(0.9, 0.0, 8.0)) - 90.0).abs() < 0.5);
        assert!((pct(run(0.9, 3.0, 8.0)) - 90.0).abs() < 0.5);
        assert!((pct(run(1.1, 2.0, 8.0)) - 110.0).abs() < 0.5);
        // A wait in progress is left out too: 3 s into a wait the share is still 100%.
        let (m, t, b, w) = run(1.0, 0.0, 8.0);
        assert!((m.pct(t + 3000.0, b, w + 3000.0, fps).unwrap() - 100.0).abs() < 0.5);
        // Counted without it, the same 3 s read as a slow machine.
        assert!(m.pct(t + 3000.0, b, w, fps).unwrap() < 70.0);
        // Too little time, and after a pause (cleared): nothing.
        let (m, t, b, w) = run(1.0, 0.0, 1.5);
        assert_eq!(m.pct(t, b, w, fps), None);
        let (mut m, t, b, w) = run(1.0, 0.0, 8.0);
        m.clear();
        assert_eq!(m.pct(t, b, w, fps), None);
    }

    #[test]
    fn only_the_first_long_wait_at_the_start_is_not_a_hold() {
        let ms = Duration::from_millis;
        let mut st = StallStats { boundaries: 3, ..Default::default() };
        // A short wait is no start wait.
        assert!(!st.take_start_wait(ms(40)));
        // The others' game still loading: 12 s at boundary 3 is no hold.
        assert!(st.take_start_wait(Duration::from_secs(12)));
        assert_eq!(st.start_wait, Duration::from_secs(12));
        // A second long wait in the warm-up is an outage: it counts.
        st.boundaries = 40;
        assert!(!st.take_start_wait(ms(1500)));
        // And a long wait once the session is warm.
        let mut warm = StallStats { boundaries: 300, ..Default::default() };
        assert!(!warm.take_start_wait(Duration::from_secs(12)));
    }
    #[test]
    fn a_pause_of_70_to_230_ms_is_a_stop_and_a_slow_frame_is_not() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        // A running machine calls every 2 ms: no stops. A pause of 70 ms and one of 230 ms (what
        // a tester's PC did, issue #45) are stops, 50 ms is not.
        let mut s = Stops::default();
        let mut now = t0;
        let mut seen = Vec::new();
        for gap in [2, 2, 70, 2, 230, 2, 50, 2, 59, 2, 60] {
            now += ms(gap);
            seen.push(s.call(now).map(|d| d.as_millis()));
        }
        assert_eq!(seen, [None, None, Some(70), None, Some(230), None, None, None, None, None, Some(60)]);
        assert_eq!(s.count, 3);
        assert_eq!(s.longest(now), Some(ms(230)));
        // A machine whose frames take 90 ms each (11 a second) is slow, not stopped: only a
        // gap of STOP_SURE or more counts when it follows another long one.
        let mut s = Stops::default();
        let mut now = t0;
        let mut n = 0;
        for _ in 0..40 {
            now += ms(90);
            n += usize::from(s.call(now).is_some());
        }
        assert_eq!(n, 1, "only the first of the long gaps counts");
        now += ms(400);
        assert_eq!(s.call(now), Some(ms(400)), "a real stop among slow frames");
    }
}
