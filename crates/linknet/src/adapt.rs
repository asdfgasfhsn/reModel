//! The decision rule for an adaptive link delay D (docs/hw/link-board.md section 12.7): the
//! session host watches how often frame boundaries are held and how late the other hosts'
//! packets run, raises D when stalls cluster and lowers it, one frame at a time, after a long
//! calm spell. It only decides; the change itself is agreed at a frame by the records
//! (`NodeRec::change`) and applied by the hub, the same on every host.
//!
//! The rule works on a clock the caller passes in (milliseconds), so tests run it on a
//! made-up one.

use std::collections::VecDeque;

/// The longest D the rule picks, and the shortest it lowers to (a fixed D can be any 1 to 60).
pub const AUTO_MAX: usize = 8;
pub const AUTO_MIN: usize = 2;

/// The first boundaries a host passes are not counted (about 5 s): the machines load and warm up
/// at different speeds, and a held boundary then is a late start, not a poor network. By
/// boundaries, not by time since the session was made: a host that loads slowly stalls later in
/// wall time than one that loads fast.
pub const WARMUP_BOUNDARIES: u32 = 300;

/// A frame, ms.
const FRAME_MS: f32 = 1000.0 / 60.0;
/// The window the raise looks at, and the fewest boundaries it needs to say anything.
const RAISE_WINDOW_S: u64 = 4;
const RAISE_MIN_BOUNDARIES: u32 = 120;
/// Held share (percent) over the window above which D goes up; and the lower share above which
/// it goes up when the pings also say the slack is too small.
const RAISE_PCT: f32 = 10.0;
const WEAK_RAISE_PCT: f32 = 3.0;
/// After a change nothing is decided for this long (the window starts empty then too).
const COOLDOWN_MS: u64 = 4_000;
/// D is lowered after this long without a raise, over a window this calm (percent held).
const LOWER_AFTER_MS: u64 = 25_000;
const LOWER_WINDOW_S: u64 = 20;
const LOWER_PCT: f32 = 0.5;
/// A lowering is undone at once (D up a frame, whatever the pings or "ahead" say) if, within this
/// long of it, this host is held on more than `UNDO_PCT` percent of its boundaries over the
/// window. indy500 with 4 nodes on loopback: D 3 to 2 at a ping 95th percentile of 33 ms, then
/// 16 to 32% held on every machine for good, as the held shares the others report count only
/// the boundaries that begin a run of holds, and nothing raised D again.
const UNDO_MS: u64 = 40_000;
const UNDO_PCT: f32 = 8.0;
/// A raise within this long of a lowering doubles the wait before the next lowering (up to x8);
/// each stretch this long without a raise or a lowering halves the doubling.
const FLAP_MS: u64 = 60_000;
const FORGET_MS: u64 = 150_000;
/// After a raise, while the pings say D already covers the network, a raise that did not bring
/// the held share down is not tried again for this long: holds that more D did not cure are not
/// jitter the pings would show (a machine that makes fewer frames than the others is waited for
/// at any D). rc6 took D from 2 to 8 that way, then minutes to come back. A raise after which the
/// share fell (to under `FUTILE_FELL` of what it was) leaves the next one allowed: a lost record
/// waiting for its resend is in no ping's 95th percentile.
const FUTILE_MS: u64 = 120_000;
const FUTILE_FELL: f32 = 0.7;
/// D goes up a frame when the last `RAISE_WINDOW_S` seconds spent this share of their time (percent)
/// in holds averaging a frame or more, on few of the boundaries (a machine waiting for a slow
/// peer is held on many, a few ms each): late packets the pings' 95th percentile does not
/// ask D for (Over Rev, rc6: 12% of the time in holds of 33 ms on 7% of boundaries, D = 3 or 4).
const TIME_RAISE_PCT: f32 = 5.0;
const TIME_RAISE_MEAN_MS: f32 = FRAME_MS;
const TIME_RAISE_MAX_BOUNDARY_PCT: f32 = 30.0;

/// The held share of frame boundaries, by whole seconds of the caller's clock.
///
/// A host that runs ahead of the others (its clock a shade fast) waits for them at every
/// boundary, one after another: that is not the network being late, and a longer D would only
/// let it run further ahead. So the meter also counts the boundaries that begin a run of holds
/// (the previous boundary passed freely): stalls that come and go. A network too slow for D
/// holds every boundary too; the pings tell that apart (see [`Auto::decide`]).
#[derive(Clone, Debug, Default)]
pub struct Meter {
    /// (second, boundaries, held, held after a boundary that was not held, ms held).
    buckets: VecDeque<(u64, u32, u32, u32, f32)>,
    last_held: bool,
    /// Boundaries seen, the first `WARMUP_BOUNDARIES` of them not counted.
    seen: u32,
}

impl Meter {
    /// One boundary passed at `now_ms`; `held` if it had to wait for another host.
    pub fn record(&mut self, now_ms: u64, held: bool) {
        self.record_ms(now_ms, held.then_some(0.0));
    }

    /// The same with the hold's length in ms (`None`: not held).
    pub fn record_ms(&mut self, now_ms: u64, hold_ms: Option<f32>) {
        let held = hold_ms.is_some();
        if self.seen < WARMUP_BOUNDARIES {
            self.seen += 1;
            return;
        }
        let sec = now_ms / 1000;
        let start = held && !self.last_held;
        self.last_held = held;
        match self.buckets.back_mut() {
            Some(b) if b.0 == sec => {
                b.1 += 1;
                b.2 += held as u32;
                b.3 += start as u32;
                b.4 += hold_ms.unwrap_or(0.0);
            }
            _ => self.buckets.push_back((sec, 1, held as u32, start as u32, hold_ms.unwrap_or(0.0))),
        }
        while self.buckets.front().is_some_and(|b| b.0 + 60 < sec) {
            self.buckets.pop_front();
        }
    }

    /// Forget everything (after a change of D: what came before says nothing about the new one).
    pub fn clear(&mut self) {
        self.buckets.clear();
        self.last_held = false;
    }

    /// The percent of boundaries held over the last `secs` whole seconds up to `now_ms`, if
    /// they held at least `min` boundaries.
    pub fn share(&self, now_ms: u64, secs: u64, min: u32) -> Option<f32> {
        self.share_of(now_ms, secs, min, false)
    }

    /// The same, counting only the held boundaries that follow a boundary passed freely.
    pub fn start_share(&self, now_ms: u64, secs: u64, min: u32) -> Option<f32> {
        self.share_of(now_ms, secs, min, true)
    }

    fn share_of(&self, now_ms: u64, secs: u64, min: u32, starts: bool) -> Option<f32> {
        let sec = now_ms / 1000;
        let (mut b, mut h) = (0u32, 0u32);
        for k in self.buckets.iter().filter(|k| k.0 + secs > sec) {
            b += k.1;
            h += if starts { k.3 } else { k.2 };
        }
        (b >= min).then(|| h as f32 * 100.0 / b as f32)
    }

    /// The share of the last `secs` seconds (the current one part of it) spent in holds, percent;
    /// the mean hold, ms; and the share of boundaries held, percent: if at least `min` boundaries
    /// were seen and some were held.
    pub fn time_share(&self, now_ms: u64, secs: u64, min: u32) -> Option<(f32, f32, f32)> {
        let sec = now_ms / 1000;
        let (mut b, mut h, mut ms) = (0u32, 0u32, 0f32);
        for k in self.buckets.iter().filter(|k| k.0 + secs > sec) {
            b += k.1;
            h += k.2;
            ms += k.4;
        }
        let span = ((secs - 1) * 1000 + now_ms % 1000) as f32;
        (b >= min && h > 0).then(|| (ms * 100.0 / span, ms / h as f32, h as f32 * 100.0 / b as f32))
    }

    /// The share the session reports to the other hosts (the last few seconds), percent: every
    /// held boundary when `all` (the slack is short by the pings), else those that begin a run.
    pub fn report(&self, now_ms: u64, all: bool) -> u8 {
        self.share_of(now_ms, RAISE_WINDOW_S, 30, !all).map_or(0, |p| p.round().min(100.0) as u8)
    }
}

/// What D the pings alone ask for: the 95th percentile of the one-way delay, in frames, plus one.
pub fn delay_for_p95(one_way_ms: f32) -> usize {
    (one_way_ms / FRAME_MS).ceil().max(0.0) as usize + 1
}

/// The session host's decision.
#[derive(Clone, Debug)]
pub struct Auto {
    pub min: usize,
    pub max: usize,
    /// Frames of slack kept over what the pings ask for when lowering: 1 with more than two hosts
    /// (a peer's link to a third is not in this host's pings), else 0.
    pub margin: usize,
    /// When D last changed (the effect's boundary reached) and when it last went down.
    last_change_ms: Option<u64>,
    last_lower_ms: Option<u64>,
    /// When the doubled wait was last halved for a long calm.
    last_forget_ms: Option<u64>,
    /// How long to wait after a change before lowering, times the flap backoff.
    backoff: u64,
    last_raise_ms: Option<u64>,
    /// The held share (percent) that made the last raise.
    raise_pct: f32,
    /// Whether that share counted every held boundary (else only those that begin a run of holds).
    raise_all: bool,
    /// The last raise was made on time held (and the share of time then, percent).
    raise_by_time: Option<f32>,
}

impl Default for Auto {
    fn default() -> Self {
        Auto::new(AUTO_MIN, AUTO_MAX)
    }
}

impl Auto {
    pub fn new(min: usize, max: usize) -> Auto {
        Auto {
            min: min.max(1),
            max: max.clamp(min.max(1), 60),
            margin: 0,
            last_change_ms: None,
            last_lower_ms: None,
            last_forget_ms: None,
            backoff: 1,
            last_raise_ms: None,
            raise_pct: 0.0,
            raise_all: true,
            raise_by_time: None,
        }
    }

    /// D changed at `now_ms` from `old` to `new` (as the boundary reached it).
    pub fn changed(&mut self, now_ms: u64, old: usize, new: usize) {
        self.last_change_ms = Some(now_ms);
        if new < old {
            self.last_lower_ms = Some(now_ms);
            // The time-held raise is not the last word any more: a new D starts afresh.
            self.raise_by_time = None;
        } else if new > old {
            // Raised soon after a lowering: that lowering was a mistake, wait longer for the next.
            if self.last_lower_ms.is_some_and(|t| now_ms.saturating_sub(t) < FLAP_MS) {
                self.backoff = (self.backoff * 2).min(8);
            }
            self.last_raise_ms = Some(now_ms);
        }
    }

    /// The D to change to now, if any, with D = `d` in force: from the held share of this
    /// host (`meter`), the largest share a peer reports and the pings' one-way 95th percentile.
    pub fn decide(
        &mut self,
        now_ms: u64,
        d: usize,
        meter: &Meter,
        peer_pct: u8,
        p95_one_way_ms: Option<f32>,
    ) -> Option<usize> {
        if self.last_change_ms.is_some_and(|t| now_ms.saturating_sub(t) < COOLDOWN_MS) {
            return None;
        }
        // A long calm (no raise, lowering or earlier forgetting for FORGET_MS) halves the doubled wait
        // one step: a lowering that keeps being undone comes back every few minutes at most, not every
        // FORGET_MS plus the wait.
        let calm_since = [self.last_raise_ms, self.last_lower_ms, self.last_forget_ms].into_iter().flatten().max();
        if self.backoff > 1 && calm_since.is_none_or(|t| now_ms.saturating_sub(t) > FORGET_MS) {
            self.backoff /= 2;
            self.last_forget_ms = Some(now_ms);
        }
        let need = p95_one_way_ms.map(delay_for_p95);
        // A lowering that brought holds is undone now: the pings were not the whole story.
        if d < self.max && self.last_lower_ms.is_some_and(|t| now_ms.saturating_sub(t) < UNDO_MS) {
            let own_all = meter.share(now_ms, RAISE_WINDOW_S, RAISE_MIN_BOUNDARIES);
            if own_all.is_some_and(|p| p > UNDO_PCT) {
                self.raise_pct = own_all.unwrap_or(0.0);
                self.raise_all = true;
                self.raise_by_time = None;
                return Some(d + 1);
            }
        }
        // Holds that run on boundary after boundary (this host ahead of the others, waiting for
        // them at every one) say nothing of the network unless the pings say D is too short for
        // it; with no pings yet, count them all.
        let all = need.is_none_or(|n| n > d);
        let own = if all {
            meter.share(now_ms, RAISE_WINDOW_S, RAISE_MIN_BOUNDARIES)
        } else {
            meter.start_share(now_ms, RAISE_WINDOW_S, RAISE_MIN_BOUNDARIES)
        };
        let recent = own.map(|p| p.max(peer_pct as f32));
        // Time in long holds on few boundaries: more D, though the pings say it is enough, unless
        // the last raise was made on this and the time held did not fall.
        if d < self.max {
            if let Some((t, mean, bp)) = meter.time_share(now_ms, RAISE_WINDOW_S, RAISE_MIN_BOUNDARIES) {
                let again = self.raise_by_time.is_some_and(|then| {
                    self.last_raise_ms.is_some_and(|at| now_ms.saturating_sub(at) < FUTILE_MS)
                        && t >= then * FUTILE_FELL
                });
                if t >= TIME_RAISE_PCT && mean >= TIME_RAISE_MEAN_MS && bp < TIME_RAISE_MAX_BOUNDARY_PCT && !again {
                    self.raise_by_time = Some(t);
                    return Some(d + 1);
                }
            }
        }
        // A raise that did not stop the holds, with the pings saying D is enough: not the network.
        // The share now is measured as the one that made the raise was (all holds, or run starts).
        let futile = |p: f32| {
            let same = if self.raise_all {
                meter.share(now_ms, RAISE_WINDOW_S, RAISE_MIN_BOUNDARIES)
            } else {
                meter.start_share(now_ms, RAISE_WINDOW_S, RAISE_MIN_BOUNDARIES)
            };
            let now_pct = same.map_or(p, |s| s.max(peer_pct as f32));
            need.is_some_and(|n| n <= d)
                && self.last_raise_ms.is_some_and(|t| now_ms.saturating_sub(t) < FUTILE_MS)
                && now_pct >= self.raise_pct * FUTILE_FELL
        };
        if let Some(p) = recent.filter(|p| !futile(*p)) {
            if d < self.max {
                // Stalls cluster: up one frame, or two when more than 30% of the boundaries are held;
                // a smaller share raises it only when the pings say the slack is short too.
                let step = if p > 30.0 { 2 } else { 1 };
                let weak = p > WEAK_RAISE_PCT && need.is_some_and(|n| n > d);
                if p > RAISE_PCT || weak {
                    let want = if p > RAISE_PCT { (d + step).max(need.unwrap_or(0).min(d + 2)) } else { d + 1 };
                    self.raise_pct = p;
                    self.raise_by_time = None;
                    self.raise_all = all;
                    return Some(want.min(self.max));
                }
            }
        }
        // Lowering: a long spell without a change or a stall, one frame at a time.
        if d > self.min {
            let since = self.last_change_ms.unwrap_or(0);
            let wait = LOWER_AFTER_MS * self.backoff;
            if now_ms.saturating_sub(since) >= wait && peer_pct == 0 {
                let calm = meter.share(now_ms, LOWER_WINDOW_S, 60 * LOWER_WINDOW_S as u32 * 3 / 4);
                if calm.is_some_and(|p| p <= LOWER_PCT) && need.is_none_or(|n| n + self.margin < d) {
                    return Some(d - 1);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run `secs` seconds of 60 boundaries a second from `t0`, holding every `every`th
    /// (0: none), through `auto` at D = `d`; returns the first decision and its time.
    fn run(
        auto: &mut Auto,
        meter: &mut Meter,
        t0: u64,
        secs: u64,
        d: usize,
        every: u32,
        p95: Option<f32>,
    ) -> Option<(u64, usize)> {
        for i in 0..secs * 60 {
            let now = t0 + i * 1000 / 60;
            meter.record(now, every > 0 && (i as u32).is_multiple_of(every));
            if i % 6 == 0 {
                if let Some(n) = auto.decide(now, d, meter, 0, p95) {
                    return Some((now, n));
                }
            }
        }
        None
    }

    #[test]
    fn a_clean_network_never_raises_d() {
        let (mut a, mut m) = (Auto::default(), Meter::default());
        // Pings of 14 ms one way look like a short slack at D = 2, but nothing is held.
        assert_eq!(run(&mut a, &mut m, 0, 120, 2, 0, Some(18.0)), None);
        // One held boundary in 200 is noise.
        assert_eq!(run(&mut a, &mut m, 200_000, 60, 2, 200, Some(18.0)), None);
    }

    #[test]
    fn clustered_stalls_raise_d_within_seconds() {
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let (at, d) = run(&mut a, &mut m, 0, 20, 2, 3, None).expect("a third held");
        assert_eq!(d, 4, "over 30% held: two frames");
        assert!(at <= 7_200, "{at}");
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let (_, d) = run(&mut a, &mut m, 0, 20, 2, 6, None).expect("a sixth held");
        assert_eq!(d, 3, "10 to 30% held: one frame");
        // Up to the pings' D when more is asked, but at most two at once.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let (_, d) = run(&mut a, &mut m, 0, 20, 2, 5, Some(80.0)).unwrap();
        assert_eq!(d, 4);
        // A few stalls with short slack by the pings: one frame.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let (_, d) = run(&mut a, &mut m, 0, 30, 2, 25, Some(40.0)).unwrap();
        assert_eq!(d, 3);
        // The same few stalls with slack to spare: nothing.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        assert_eq!(run(&mut a, &mut m, 0, 30, 4, 25, Some(40.0)), None);
    }

    #[test]
    fn holds_that_a_raise_did_not_cure_do_not_ratchet_d() {
        // A machine that makes 62% of the frames: the other is held on a third of its boundaries
        // at any D, and the pings (40 ms one way: D = 4) say D = 4 is enough.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let mut d = 2usize;
        let mut changes: Vec<(u64, usize)> = Vec::new();
        for i in 0..60 * 100u64 {
            let now = i * 1000 / 60;
            m.record(now, i % 3 == 0);
            if i % 6 == 0 {
                if let Some(n) = a.decide(now, d, &m, 0, Some(40.0)) {
                    a.changed(now, d, n);
                    m.clear();
                    changes.push((now, n));
                    d = n;
                }
            }
        }
        assert_eq!(d, 4, "the first raise is the pings' own, then it stops: {changes:?}");
        assert_eq!(changes.len(), 1, "{changes:?}");
        // A raise after which the share fell a long way is not futile: the next one is allowed.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        a.raise_pct = 33.0;
        a.changed(0, 2, 4);
        for i in 0..60 * 20u64 {
            m.record(10_000 + i * 1000 / 60, i % 8 == 0);
        }
        assert_eq!(a.decide(30_000, 4, &m, 0, Some(40.0)), Some(5), "13% held after 33%");
        a.raise_pct = 14.0;
        assert_eq!(a.decide(30_000, 4, &m, 0, Some(40.0)), None, "13% after 14% did not help");
        // The share is compared as it was measured: a raise made on every hold (pings short) and
        // judged later by run starts alone would see a fall that is not one.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        a.raise_pct = 33.0;
        a.raise_all = true;
        a.changed(0, 2, 4);
        // Held on two boundaries of every six: 33% of all, 17% are run starts (over the threshold
        // alone, but under 70% of 33%): the share did not fall, so the raise is judged futile.
        for i in 0..60 * 20u64 {
            m.record(10_000 + i * 1000 / 60, i % 6 < 2);
        }
        assert_eq!(a.decide(30_000, 4, &m, 0, Some(40.0)), None, "33% before, 33% now");
        // Pings that ask for more are still the network's: it goes on up.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        a.changed(0, 2, 4);
        for i in 0..60 * 20u64 {
            m.record(10_000 + i * 1000 / 60, i % 3 == 0);
        }
        assert_eq!(a.decide(30_000, 4, &m, 0, Some(90.0)), Some(6));
    }

    /// 57.5 boundaries a second for `secs` seconds from `t0` with D = `d` (pings fine for it):
    /// `hold(i)` is the hold in ms at boundary `i`; the changes `auto` makes are applied.
    fn run_ms(
        auto: &mut Auto,
        meter: &mut Meter,
        t0: u64,
        secs: u64,
        d: &mut usize,
        hold: impl Fn(u64) -> Option<f32>,
    ) -> Vec<(u64, usize)> {
        let mut changes = Vec::new();
        for i in 0..secs * 575 / 10 {
            let now = t0 + i * 10_000 / 575;
            meter.record_ms(now, hold(i));
            if i % 6 == 0 {
                if let Some(n) = auto.decide(now, *d, meter, 0, Some(40.0)) {
                    auto.changed(now, *d, n);
                    meter.clear();
                    changes.push((now - t0, n));
                    *d = n;
                }
            }
        }
        changes
    }

    #[test]
    fn few_long_holds_that_cost_a_tenth_of_the_time_raise_d_though_the_pings_are_fine() {
        // Over Rev, rc6, mid-race, joiner log 675.7 to 706.0 s: 113 holds in 30 s (3.7 a second, 7% of
        // the boundaries), 33 ms each, 12% of the time; pings (40 ms one way) ask D = 4, which was set.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let mut d = 4usize;
        // One hold of 33 ms in every 16 boundaries.
        let changes = run_ms(&mut a, &mut m, 0, 40, &mut d, |i| (i % 16 == 3).then_some(33.0));
        let first = changes.first().expect("D went up");
        assert_eq!(first.1, 5, "{changes:?}");
        assert!(first.0 <= 14_000, "within the warm-up and a window: {changes:?}");
        // The holds go on whatever D is: one raise, not a ratchet to the top.
        assert_eq!(changes.len(), 1, "{changes:?}");
        // A clean link never raises it.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let mut d = 4usize;
        assert!(run_ms(&mut a, &mut m, 0, 60, &mut d, |_| None).is_empty());
        // A slow peer: held on a third of the boundaries, 17 ms each, in runs (few run starts): not it.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let mut d = 4usize;
        assert!(run_ms(&mut a, &mut m, 0, 40, &mut d, |i| (i % 18 < 6).then_some(17.0)).is_empty());
    }

    #[test]
    fn spikes_that_return_after_a_calm_lowering_raise_d_again_promptly() {
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let mut d = 4usize;
        let spiky = |i: u64| (i % 16 == 3).then_some(33.0);
        let c = run_ms(&mut a, &mut m, 0, 20, &mut d, spiky);
        assert_eq!(d, 5, "{c:?}");
        // Calm until the automatic delay lowers D again.
        let t = 20_000;
        let c = run_ms(&mut a, &mut m, t, 60, &mut d, |_| None);
        assert_eq!(d, 4, "lowered: {c:?}");
        // The spikes return: D goes up again within the cooldown and a window, not minutes.
        let t2 = t + 60_000;
        let c = run_ms(&mut a, &mut m, t2, 20, &mut d, spiky);
        assert_eq!(d, 5, "{c:?}");
        assert!(c.first().is_some_and(|x| x.0 <= 14_000), "{c:?}");
    }

    #[test]
    fn a_full_window_of_returning_spikes_after_a_lowering_is_not_judged_by_the_old_raise() {
        // As above, but the decision first looks once the window is full of the returning
        // spikes, so their time share equals the one that made the first raise: the old raise
        // must not count as futile against the new D.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let mut d = 4usize;
        let spiky = |i: u64| (i % 16 == 3).then_some(33.0);
        run_ms(&mut a, &mut m, 0, 20, &mut d, spiky);
        assert_eq!(d, 5);
        run_ms(&mut a, &mut m, 20_000, 60, &mut d, |_| None);
        assert_eq!(d, 4);
        let t2 = 80_000u64;
        let n = 5 * 575 / 10;
        for i in 0..n {
            m.record_ms(t2 + i * 10_000 / 575, spiky(i));
        }
        let now = t2 + n * 10_000 / 575;
        assert!(now < 7_000 + FUTILE_MS, "still inside the first raise's futile window");
        assert_eq!(a.decide(now, d, &m, 0, Some(40.0)), Some(5));
    }

    #[test]
    fn a_mildly_slow_peer_holding_a_fifth_of_the_boundaries_does_not_ratchet_d() {
        // Held on 20% of boundaries (in runs of two, a frame each), ~1 frame a hold: the time
        // trigger may raise once (it cannot tell this from spikes) but never ratchets: the holds
        // do not fall, so the next raise waits for FUTILE_MS.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let mut d = 4usize;
        let c = run_ms(&mut a, &mut m, 0, 100, &mut d, |i| (i % 10 < 2).then_some(17.0));
        assert!(c.len() <= 1, "{c:?}");
        assert!(d <= 5, "{d}");
    }

    #[test]
    fn running_ahead_is_not_a_poor_network() {
        // A host a hair fast: held at every boundary, the pings fine for D = 2.
        let (mut a, mut m) = (Auto::default(), Meter::default());
        for i in 0..60 * 30u64 {
            m.record(6_000 + i * 1000 / 60, i > 0);
        }
        assert_eq!(a.decide(36_000, 2, &m, 0, Some(5.0)), None);
        // The same holds with pings that say D is too short: a network too slow for it.
        assert_eq!(a.decide(36_000, 2, &m, 0, Some(60.0)), Some(4));
        // And with no pings yet, they count.
        assert_eq!(a.decide(36_000, 2, &m, 0, None), Some(4));
    }

    #[test]
    fn nothing_is_decided_while_the_session_warms_up() {
        let (mut a, mut m) = (Auto::default(), Meter::default());
        // Held at every other boundary for the first 300, then clean: the stalls are not counted,
        // wherever they fall in time.
        for i in 0..300u64 {
            m.record(20_000 + i * 1000 / 60, i % 2 == 0);
        }
        for i in 300..600u64 {
            m.record(20_000 + i * 1000 / 60, false);
        }
        assert_eq!(a.decide(30_000, 2, &m, 0, None), None);
        // The same stalls after them count.
        for i in 600..900u64 {
            m.record(20_000 + i * 1000 / 60, i % 2 == 0);
        }
        assert!(a.decide(35_000, 2, &m, 0, None).is_some());
    }

    #[test]
    fn a_peers_stalls_count_and_d_is_clamped() {
        let (mut a, mut m) = (Auto::default(), Meter::default());
        for i in 0..600u64 {
            m.record(i * 1000 / 60, false);
        }
        assert_eq!(a.decide(9000, 3, &m, 25, None), Some(4), "the peer is held a quarter of the time");
        assert_eq!(a.decide(9000, 8, &m, 60, None), None, "already at the top");
        assert_eq!(Auto::new(2, 99).max, 60);
        assert_eq!(Auto::new(0, 0).min, 1);
    }

    #[test]
    fn it_waits_after_a_change_and_does_not_flap() {
        let (mut a, mut m) = (Auto::default(), Meter::default());
        let mut t = 0u64;
        let mut d = 2usize;
        let mut changes: Vec<(u64, usize)> = Vec::new();
        // Stormy for 20 s, then calm for 10 minutes, then stormy again for 20 s, then calm.
        for (secs, every) in [(20u64, 3u32), (600, 0), (20, 3), (600, 0)] {
            for i in 0..secs * 60 {
                let now = t + i * 1000 / 60;
                // The storm's effect: held boundaries fall off as D grows (a made-up network).
                let held = every > 0 && (i as u32).is_multiple_of(every) && d < 5;
                m.record(now, held);
                if i % 6 == 0 {
                    if let Some(n) = a.decide(now, d, &m, 0, None) {
                        a.changed(now, d, n);
                        m.clear();
                        changes.push((now, n));
                        d = n;
                    }
                }
            }
            t += secs * 1000;
        }
        // Never twice within the cooldown, only by one down, never beyond the clamp.
        for w in changes.windows(2) {
            assert!(w[1].0 - w[0].0 >= COOLDOWN_MS, "{changes:?}");
            if w[1].1 < w[0].1 {
                assert_eq!(w[1].1 + 1, w[0].1, "{changes:?}");
            }
        }
        assert!(changes.iter().all(|c| (AUTO_MIN..=AUTO_MAX).contains(&c.1)), "{changes:?}");
        // It went up in the first storm, came back down one frame at a time, went up again, and ended low.
        assert!(changes.len() >= 6 && changes.len() <= 12, "{changes:?}");
        assert_eq!(d, AUTO_MIN, "{changes:?}");
    }

    #[test]
    fn a_lowering_that_is_undone_makes_the_next_wait_longer() {
        let mut a = Auto::default();
        a.changed(0, 4, 3);
        a.changed(10_000, 3, 4);
        assert_eq!(a.backoff, 2);
        a.changed(30_000, 4, 3);
        a.changed(40_000, 3, 4);
        assert_eq!(a.backoff, 4);
        // A raise long after a lowering is a new storm, not a flap.
        let mut b = Auto::default();
        b.changed(0, 4, 3);
        b.changed(200_000, 3, 4);
        assert_eq!(b.backoff, 1);
        // With the doubled wait, a calm minute does not lower yet.
        let mut m = Meter::default();
        for i in 0..60 * 40u64 {
            m.record(40_000 + i * 1000 / 60, false);
        }
        assert_eq!(a.decide(80_000, 4, &m, 0, None), None);
        for i in 0..60 * 80u64 {
            m.record(80_000 + i * 1000 / 60, false);
        }
        assert_eq!(a.decide(40_000 + 25_000 * 4 + 1000, 4, &m, 0, None), Some(3));
    }

    #[test]
    fn a_lowering_that_brings_holds_is_undone_at_once() {
        // indy500, 4 nodes: D 3 to 2 with pings that say 2 is enough, then holds in runs on a third
        // of the boundaries (few run starts, so the pings-fine rule saw "a machine ahead").
        let (mut a, mut m) = (Auto::default(), Meter::default());
        for i in 0..400u64 {
            m.record(i * 1000 / 60, false);
        }
        a.changed(100_000, 3, 2);
        m.clear();
        for i in 0..60 * 8u64 {
            m.record(100_000 + i * 1000 / 60, i % 18 < 6);
        }
        assert_eq!(a.decide(108_000, 2, &m, 0, Some(8.0)), Some(3), "a third held after a lowering: back up");
        // The same holds with no lowering just before are judged as before: pings fine, runs, not the network.
        let mut b = Auto::default();
        b.changed(0, 3, 2);
        assert_eq!(b.decide(200_000, 2, &m, 0, Some(8.0)), None);
    }

    #[test]
    fn lowering_keeps_a_frame_of_slack_with_more_than_two_hosts() {
        let mut m = Meter::default();
        for i in 0..60 * 60u64 {
            m.record(i * 1000 / 60, false);
        }
        // Pings of 16 ms one way ask for D = 2: D = 3 is lowered with two hosts, kept with three or more.
        let mut a = Auto::default();
        assert_eq!(a.decide(60_000, 3, &m, 0, Some(16.0)), Some(2));
        let mut b = Auto { margin: 1, ..Auto::default() };
        assert_eq!(b.decide(60_000, 3, &m, 0, Some(16.0)), None);
        assert_eq!(b.decide(60_000, 4, &m, 0, Some(16.0)), Some(3));
    }

    #[test]
    fn the_doubled_wait_is_forgotten_one_halving_per_calm_stretch() {
        let mut a = Auto::default();
        a.changed(0, 4, 3);
        a.changed(10_000, 3, 4);
        a.changed(30_000, 4, 3);
        a.changed(40_000, 3, 4);
        assert_eq!(a.backoff, 4);
        let m = Meter::default();
        a.decide(100_000, 4, &m, 0, None);
        assert_eq!(a.backoff, 4, "not calm for long enough yet");
        a.decide(40_000 + FORGET_MS + 1, 4, &m, 0, None);
        assert_eq!(a.backoff, 2, "one stretch of calm: one halving, not all at once");
        a.decide(40_000 + FORGET_MS + 60_000, 4, &m, 0, None);
        assert_eq!(a.backoff, 2);
        a.decide(40_000 + 2 * FORGET_MS + 2, 4, &m, 0, None);
        assert_eq!(a.backoff, 1);
    }
}
