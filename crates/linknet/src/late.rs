//! How late the others' records arrive (the link review's proposal A; docs/hw/link-board.md
//! section 12.10). Each host stamps its own record of frame f when it publishes it and every
//! peer's record of frame f when it arrives; the lateness of host j's records at host i is
//!
//! ```text
//! L_ij(f) = arrival_i(j, f) - publish_i(f)     (negative when j is ahead)
//! ```
//!
//! Host i passes its boundaries without waiting for j exactly when `L_ij <= (D - 1)` frames. For
//! one pair and the same frame, `L_ij(f) + L_ji(f)` is the transit one way plus the other,
//! whatever the clocks' offsets and whoever is held or paused (the publish times cancel), and
//! `(L_ij(f) - L_ji(f)) / 2` is the offset between the two schedules. So the half-sum says what D
//! the link needs and nothing else: a slow machine, a schedule offset, a change of D or a pause
//! does not move it.
//!
//! The sum is made frame by frame: each data packet carries the sender's lateness of the
//! receiver's records for one recent frame (`wire::Data::stamps`), and the receiver adds its own
//! for the same frame. (Adding two percentiles each taken over its own window instead mixes the
//! offset before and after a change: a slow peer or a change of D read as a frame of lateness for
//! the window's length.) Each host keeps the last [`WINDOW`] half-sums per peer and sends their
//! 99th percentile in every packet (`wire::Data::late`, quarter frames); any host can then work
//! out every pair ([`pairs`]) and the D they need ([`target`]). [`LateRule`] is the rule that
//! will set D from it; for now it runs in the shadow of the present rule (`adapt::Auto`) and is
//! only logged.

use std::collections::VecDeque;
use std::time::Instant;

use crate::wire::{LATE_UNKNOWN, STAMP_NONE};

/// The game's frame period, ms.
pub const FRAME_MS: f64 = 1000.0 / model2::pacing::FPS;
/// Half-sums kept per peer (about 9 s of frames).
pub const WINDOW: usize = 512;
/// The fewest half-sums a percentile is given from.
pub const MIN_SAMPLES: usize = 64;
/// The percentile of the half-sum that D covers (the owner's choice: dense spikes, those that
/// hit more than about one record in a hundred, are covered by D; rarer ones are left to the
/// sound queue).
pub const PERCENTILE: f64 = 0.99;
/// Frames of slack on top of the measured half-sum.
pub const MARGIN: f64 = 0.25;
/// Frames before this are not measured: at the start a machine still loading its game does not
/// read the network, so its arrival stamps are late by the load.
pub const WARMUP_FRAMES: u64 = 300;
/// Frames kept by frame number (more than any two machines are apart: 8 frames of lag and D,
/// and the frames a stamp spends on its way back).
const KEEP: usize = 512;

/// The rule's pace: a raise at most this often, a lowering after the target has stayed below D
/// this long.
pub const RAISE_EVERY_MS: u64 = 1000;
pub const LOWER_AFTER_MS: u64 = 30_000;

/// Values by frame, the last [`KEEP`] frames.
#[derive(Clone)]
struct Ring<T: Copy>(Vec<Option<(u64, T)>>);

impl<T: Copy> Ring<T> {
    fn new() -> Ring<T> {
        Ring(vec![None; KEEP])
    }

    fn put(&mut self, frame: u64, v: T) {
        self.0[frame as usize % KEEP] = Some((frame, v));
    }

    fn get(&self, frame: u64) -> Option<T> {
        self.0[frame as usize % KEEP].filter(|s| s.0 == frame).map(|s| s.1)
    }
}

/// A histogram of half-sums, whole frames: bucket 0 is a frame or more below zero (none, on a
/// sane clock), bucket `k` up to `k - 1` frames, the last [`Hist::BUCKETS`]` - 2` frames or more.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hist(pub [u64; Hist::BUCKETS]);

impl Hist {
    pub const BUCKETS: usize = 12;

    /// The bucket of `ms`.
    pub fn bucket(ms: f64) -> usize {
        ((ms / FRAME_MS).ceil() + 1.0).clamp(0.0, (Self::BUCKETS - 1) as f64) as usize
    }

    /// Bucket `k`'s label (frames).
    pub fn label(k: usize) -> String {
        match k {
            0 => "<=-1".into(),
            k if k == Self::BUCKETS - 1 => format!(">{}", k - 2),
            k => format!("{}..{}", k as i64 - 2, k - 1),
        }
    }

    pub fn total(&self) -> u64 {
        self.0.iter().sum()
    }
}

/// One host's stamps, its lateness of each peer's records, the peers' of its own, and the
/// half-sums they make.
pub struct Lateness {
    me: usize,
    published: Ring<Instant>,
    /// By host: arrivals of its records (its first node's).
    arrived: Vec<Ring<Instant>>,
    /// By host: `L_me,h` (ms) by frame, and the newest frame of it.
    mine: Vec<Ring<f32>>,
    newest: Vec<Option<u64>>,
    /// By host: `L_h,me` (ms) by frame, as host h sent it.
    theirs: Vec<Ring<f32>>,
    /// By host: the last [`WINDOW`] half-sums and half-differences (ms).
    halves: Vec<VecDeque<f32>>,
    offsets: Vec<VecDeque<f32>>,
    /// By host, every half-sum made in the session.
    pub hist: Vec<Hist>,
    gone: Vec<bool>,
}

impl Lateness {
    pub fn new(hosts: usize, me: usize) -> Lateness {
        Lateness {
            me,
            published: Ring::new(),
            arrived: vec![Ring::new(); hosts],
            mine: vec![Ring::new(); hosts],
            newest: vec![None; hosts],
            theirs: vec![Ring::new(); hosts],
            halves: vec![VecDeque::new(); hosts],
            offsets: vec![VecDeque::new(); hosts],
            hist: vec![Hist::default(); hosts],
            gone: vec![false; hosts],
        }
    }

    fn hosts(&self) -> usize {
        self.arrived.len()
    }

    /// This host published its record of `frame` at `now`.
    pub fn publish(&mut self, frame: u64, now: Instant) {
        if self.published.get(frame).is_some() {
            return;
        }
        self.published.put(frame, now);
        for h in 0..self.hosts() {
            if let Some(a) = self.arrived[h].get(frame) {
                let ms = now.saturating_duration_since(a).as_secs_f64() * 1000.0;
                self.mine(h, frame, -ms);
            }
        }
    }

    /// Host `h`'s record of `frame` arrived at `now`.
    pub fn arrive(&mut self, h: usize, frame: u64, now: Instant) {
        if h == self.me || h >= self.hosts() || self.arrived[h].get(frame).is_some() {
            return;
        }
        self.arrived[h].put(frame, now);
        if let Some(p) = self.published.get(frame) {
            self.mine(h, frame, now.saturating_duration_since(p).as_secs_f64() * 1000.0);
        }
    }

    /// `L_me,h(frame)` is known.
    fn mine(&mut self, h: usize, frame: u64, ms: f64) {
        if frame < WARMUP_FRAMES || self.gone[h] {
            return;
        }
        self.mine[h].put(frame, ms as f32);
        if self.newest[h].is_none_or(|n| n < frame) {
            self.newest[h] = Some(frame);
        }
        if let Some(t) = self.theirs[h].get(frame) {
            self.pair(h, ms as f32, t);
        }
    }

    /// Host `h` says its lateness of this host's record of `frame` was `ms`.
    pub fn heard(&mut self, h: usize, frame: u64, ms: f32) {
        if h == self.me || h >= self.hosts() || frame < WARMUP_FRAMES || self.gone[h] {
            return;
        }
        if self.theirs[h].get(frame).is_some() {
            // The same stamp again (it rides in every packet until a newer frame's is made).
            return;
        }
        self.theirs[h].put(frame, ms);
        if let Some(m) = self.mine[h].get(frame) {
            self.pair(h, m, ms);
        }
    }

    /// Both sides of frame f of the pair with host `h`: a half-sum.
    fn pair(&mut self, h: usize, mine: f32, theirs: f32) {
        let half = (mine + theirs) / 2.0;
        for (w, v) in [(&mut self.halves[h], half), (&mut self.offsets[h], (mine - theirs) / 2.0)] {
            w.push_back(v);
            while w.len() > WINDOW {
                w.pop_front();
            }
        }
        self.hist[h].0[Hist::bucket(half as f64)] += 1;
    }

    /// What to tell host `h` (`wire::Data::stamps`), with `latest` the sender's newest frame:
    /// its record of the newest frame measured here and how late it was, in quarter ms.
    pub fn stamp_for(&self, h: usize, latest: u64) -> (u8, i16) {
        let Some(f) = self.newest.get(h).copied().flatten().filter(|&f| f <= latest && latest - f < 255) else {
            return STAMP_NONE;
        };
        match self.mine[h].get(f) {
            // A lateness beyond what the field holds (seconds: a pause) is not sent.
            Some(ms) if (ms * 4.0).abs() < i16::MAX as f32 => ((latest - f) as u8, (ms * 4.0).round() as i16),
            _ => STAMP_NONE,
        }
    }

    /// Host `h` has left: its half-sums go, and it is measured no more.
    pub fn forget(&mut self, h: usize) {
        if let Some(g) = self.gone.get_mut(h) {
            *g = true;
            self.halves[h].clear();
            self.offsets[h].clear();
        }
    }

    /// The half-sums of the pair with host `h` held now, ms, oldest first.
    pub fn halves(&self, h: usize) -> impl Iterator<Item = f32> + '_ {
        self.halves[h].iter().copied()
    }

    /// The [`PERCENTILE`] of the pair with host `h`'s half-sum, ms, once [`MIN_SAMPLES`] are in.
    pub fn quantile_ms(&self, h: usize) -> Option<f64> {
        quantile(self.halves.get(h)?, PERCENTILE)
    }

    /// The median offset of this host's schedule against host `h`'s, ms: positive when this host
    /// is ahead (host h's records arrive later here than this host's there).
    pub fn offset_ms(&self, h: usize) -> Option<f64> {
        quantile(self.offsets.get(h)?, 0.5)
    }

    /// What this host sends (`wire::Data::late`): by host, the percentile in quarter frames,
    /// its own 0, a host not measured [`LATE_UNKNOWN`].
    pub fn row(&self) -> Vec<i8> {
        (0..self.hosts())
            .map(|h| if h == self.me { 0 } else { self.quantile_ms(h).map_or(LATE_UNKNOWN, quarters) })
            .collect()
    }
}

/// The `p` quantile of `s`, once it holds [`MIN_SAMPLES`].
fn quantile(s: &VecDeque<f32>, p: f64) -> Option<f64> {
    if s.len() < MIN_SAMPLES {
        return None;
    }
    let mut v: Vec<f32> = s.iter().copied().collect();
    let k = ((p * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1;
    let (_, x, _) = v.select_nth_unstable_by(k, f32::total_cmp);
    Some(*x as f64)
}

/// `ms` in quarter frames, rounded, saturating (never [`LATE_UNKNOWN`]).
pub fn quarters(ms: f64) -> i8 {
    (ms / FRAME_MS * 4.0).round().clamp(-127.0, 127.0) as i8
}

/// The D a half-sum of `half` frames needs: `1 + ceil(half + MARGIN)`, at least 1.
pub fn need(half: f64) -> usize {
    1 + (half + MARGIN).ceil().max(0.0) as usize
}

/// One pair of hosts as their rows say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub a: usize,
    pub b: usize,
    /// The percentile of the pair's half-sum, frames: the link's need.
    pub half: f64,
    /// The D the pair needs ([`need`]).
    pub need: usize,
}

/// Every pair measured, from the hosts' rows (`rows[h]`: host h's row, as it sent it; None: host
/// h has left). Both ends of a pair measure it; the larger of the two is taken.
pub fn pairs(rows: &[Option<Vec<i8>>]) -> Vec<Pair> {
    let q = |a: usize, b: usize| rows[a].as_ref().and_then(|r| r.get(b).copied()).filter(|&x| x != LATE_UNKNOWN);
    let mut out = Vec::new();
    for a in 0..rows.len() {
        for b in a + 1..rows.len() {
            if rows[a].is_none() || rows[b].is_none() {
                continue;
            }
            if let Some(x) = q(a, b).into_iter().chain(q(b, a)).max() {
                let half = x as f64 / 4.0;
                out.push(Pair { a, b, half, need: need(half) });
            }
        }
    }
    out
}

/// The D the pairs need: the largest need, within `lo..=hi`; None while no pair is measured.
pub fn target(pairs: &[Pair], lo: usize, hi: usize) -> Option<usize> {
    pairs.iter().map(|p| p.need).max().map(|n| n.clamp(lo, hi))
}

/// The delay rule of proposal A: raise to the target at once (at most once every
/// [`RAISE_EVERY_MS`]), lower by one once the target has stayed at or below D - 1 for
/// [`LOWER_AFTER_MS`]. Nothing else: the measure does not depend on D, so a raise cannot be
/// futile and a lowering needs no undo.
#[derive(Clone, Debug)]
pub struct LateRule {
    /// The D the rule has set.
    pub d: usize,
    pub lo: usize,
    pub hi: usize,
    changed_at: Option<u64>,
    calm_since: Option<u64>,
}

impl LateRule {
    pub fn new(d: usize, lo: usize, hi: usize) -> LateRule {
        LateRule { d, lo, hi, changed_at: None, calm_since: None }
    }

    /// At `now` ms the target is `target`: the new D, if the rule changes it.
    pub fn step(&mut self, now: u64, target: Option<usize>) -> Option<usize> {
        let Some(t) = target else {
            // Nothing measured (the start, everyone else gone): no change, and no calm.
            self.calm_since = None;
            return None;
        };
        let t = t.clamp(self.lo, self.hi);
        if t > self.d {
            self.calm_since = None;
            if self.changed_at.is_none_or(|c| now >= c + RAISE_EVERY_MS) {
                self.d = t;
                self.changed_at = Some(now);
                return Some(t);
            }
            return None;
        }
        if t < self.d {
            let since = *self.calm_since.get_or_insert(now);
            if now >= since + LOWER_AFTER_MS {
                self.d -= 1;
                self.changed_at = Some(now);
                // Another step down needs another calm stretch.
                self.calm_since = Some(now);
                return Some(self.d);
            }
        } else {
            self.calm_since = None;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn ms(x: f64) -> Duration {
        Duration::from_secs_f64(x / 1000.0)
    }

    /// Two hosts' stamps of the frames `from..from + n`: host 1's schedule `ahead` ms ahead of
    /// host 0's, `t01`/`t10` ms of transit each way (frame by frame).
    fn feed(
        l: &mut [Lateness; 2],
        t0: Instant,
        from: u64,
        n: u64,
        ahead: impl Fn(u64) -> f64,
        t01: impl Fn(u64) -> f64,
        t10: impl Fn(u64) -> f64,
    ) {
        for f in from..from + n {
            let p0 = 1000.0 + f as f64 * FRAME_MS;
            let p1 = p0 - ahead(f);
            // Every stamp in time order on each host.
            let mut ev0 = [(p0, true), (p1 + t10(f), false)];
            let mut ev1 = [(p1, true), (p0 + t01(f), false)];
            ev0.sort_by(|a, b| a.0.total_cmp(&b.0));
            ev1.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (t, own) in ev0 {
                if own {
                    l[0].publish(f, t0 + ms(t))
                } else {
                    l[0].arrive(1, f, t0 + ms(t))
                }
            }
            for (t, own) in ev1 {
                if own {
                    l[1].publish(f, t0 + ms(t))
                } else {
                    l[1].arrive(0, f, t0 + ms(t))
                }
            }
            // Each tells the other its newest lateness (as a data packet would), the quarter ms
            // the wire has.
            for (a, b) in [(0, 1), (1, 0)] {
                let (back, q) = l[a].stamp_for(b, f);
                if (back, q) != STAMP_NONE {
                    l[b].heard(a, f - back as u64, q as f32 / 4.0);
                }
            }
        }
    }

    #[test]
    fn the_half_sum_is_the_transit_whatever_the_offset() {
        let t0 = Instant::now();
        let mut l = [Lateness::new(2, 0), Lateness::new(2, 1)];
        // Host 1 6 ms ahead, then (a slow machine, a change of D, a pause) 40 ms behind; 3 ms
        // one way, 5 the other.
        let ahead = |f: u64| if f < 700 { 6.0 } else { -40.0 };
        feed(&mut l, t0, 1, 1000, ahead, |_| 3.0, |_| 5.0);
        for (h, x) in [(1, &l[0]), (0, &l[1])] {
            let n = x.halves(h).count();
            assert_eq!(n, WINDOW, "every frame from the warm-up on, the last {WINDOW}");
            assert!(
                x.halves(h).all(|v| (v - 4.0).abs() < 0.2),
                "host {}: {:?}",
                1 - h,
                x.halves(h).collect::<Vec<_>>()
            );
            assert!((x.quantile_ms(h).unwrap() - 4.0).abs() < 0.2);
            assert_eq!(x.row()[h], quarters(4.0));
            assert_eq!(x.hist[h].0[Hist::bucket(4.0)], 1000 - WARMUP_FRAMES + 1);
        }
        // The offset: host 0 is 40 ms ahead now (host 1's records arrive later at host 0).
        assert!((l[0].offset_ms(1).unwrap() - 41.0).abs() < 0.3, "{:?}", l[0].offset_ms(1));
        assert!((l[1].offset_ms(0).unwrap() + 41.0).abs() < 0.3, "{:?}", l[1].offset_ms(0));
        // Taking the two sides' percentiles each over its own window would have read the change
        // of offset as lateness: host 0's newest of host 1 late by 40 + 5, host 1's of host 0's
        // oldest in the window early by 6 - 3, a half-sum of about 21 ms, over a frame.
    }

    #[test]
    fn the_start_a_leaver_and_old_or_far_stamps() {
        let t0 = Instant::now();
        let mut l = [Lateness::new(2, 0), Lateness::new(2, 1)];
        feed(&mut l, t0, 1, WARMUP_FRAMES - 1, |_| 0.0, |_| 5000.0, |_| 5000.0);
        assert_eq!(l[0].halves(1).count(), 0, "the warm-up is not measured");
        assert_eq!(l[0].stamp_for(1, WARMUP_FRAMES), STAMP_NONE);
        // A lateness of seconds is not sent (the field holds 8 s), nor one 255 frames back.
        feed(&mut l, t0, WARMUP_FRAMES, 1, |_| 0.0, |_| 9000.0, |_| 1.0);
        assert_eq!(l[1].stamp_for(0, WARMUP_FRAMES), STAMP_NONE);
        assert_ne!(l[0].stamp_for(1, WARMUP_FRAMES), STAMP_NONE);
        assert_eq!(l[0].stamp_for(1, WARMUP_FRAMES + 255), STAMP_NONE);
        assert_eq!(l[0].stamp_for(1, WARMUP_FRAMES - 1), STAMP_NONE, "not a frame after latest");
        // A stamp heard twice counts once.
        let mut m = Lateness::new(2, 0);
        m.publish(WARMUP_FRAMES, t0);
        m.arrive(1, WARMUP_FRAMES, t0 + ms(2.0));
        m.heard(1, WARMUP_FRAMES, 4.0);
        m.heard(1, WARMUP_FRAMES, 4.0);
        assert_eq!(m.halves(1).collect::<Vec<_>>(), vec![3.0]);
        // A leaver.
        m.forget(1);
        assert_eq!(m.halves(1).count(), 0);
        m.publish(WARMUP_FRAMES + 1, t0);
        m.arrive(1, WARMUP_FRAMES + 1, t0);
        m.heard(1, WARMUP_FRAMES + 1, 0.0);
        assert_eq!(m.halves(1).count(), 0);
        // Its own records are not measured.
        m.arrive(0, WARMUP_FRAMES + 2, t0);
        m.heard(0, WARMUP_FRAMES + 2, 0.0);
        assert_eq!(m.halves(0).count(), 0);
    }

    #[test]
    fn the_percentile_covers_dense_spikes_not_rare_ones() {
        let t0 = Instant::now();
        let mut l = [Lateness::new(2, 0), Lateness::new(2, 1)];
        let spikes = |every: u64| move |f: u64| if every > 0 && f.is_multiple_of(every) { 78.0 } else { 2.0 };
        let mut f = WARMUP_FRAMES;
        let mut run = |l: &mut [Lateness; 2], n: u64, every: u64| {
            feed(l, t0, f, n, |_| 0.0, spikes(every), |_| 2.0);
            f += n;
        };
        run(&mut l, MIN_SAMPLES as u64 - 1, 0);
        assert_eq!(l[0].quantile_ms(1), None, "too few");
        // One record in 200 late by 78 ms: under the percentile.
        run(&mut l, WINDOW as u64, 200);
        assert!((l[0].quantile_ms(1).unwrap() - 2.0).abs() < 0.2);
        // One in 50: covered (a half-sum of 40 ms).
        run(&mut l, WINDOW as u64, 50);
        assert!((l[0].quantile_ms(1).unwrap() - 40.0).abs() < 0.2);
        // The window is the last 512: calm again.
        run(&mut l, WINDOW as u64, 0);
        assert!((l[0].quantile_ms(1).unwrap() - 2.0).abs() < 0.2);
    }

    #[test]
    fn the_need_and_the_pairs() {
        // D 2 covers lateness up to a frame; the margin is a quarter frame.
        assert_eq!(need(0.0), 2);
        assert_eq!(need(0.75), 2);
        assert_eq!(need(0.76), 3);
        assert_eq!(need(-3.0), 1);
        // 50 ms each way: about 2.9 frames, D 5.
        assert_eq!(need(50.0 / FRAME_MS), 5);
        assert_eq!(quarters(FRAME_MS), 4);
        assert_eq!(quarters(-1e9), -127);
        assert_eq!(quarters(1e9), 127);
        let u = LATE_UNKNOWN;
        // Pair (0, 1) measured at both ends (the larger counts), (0, 2) at one, (1, 2) at
        // neither, host 3 gone.
        let rows = vec![Some(vec![0, 3, 2, 9]), Some(vec![5, 0, u, 9]), Some(vec![u, u, 0, 9]), None];
        let p = pairs(&rows);
        assert_eq!(p, vec![Pair { a: 0, b: 1, half: 1.25, need: 3 }, Pair { a: 0, b: 2, half: 0.5, need: 2 }]);
        assert_eq!(target(&p, 2, 8), Some(3));
        let far = vec![Some(vec![0, 12]), Some(vec![12, 0])];
        assert_eq!(target(&pairs(&far), 2, 8), Some(5));
        assert_eq!(target(&pairs(&far), 2, 4), Some(4));
        assert_eq!(target(&[], 2, 8), None);
    }

    #[test]
    fn the_rule_raises_at_once_and_lowers_after_a_calm_stretch() {
        let mut r = LateRule::new(2, 2, 8);
        assert_eq!(r.step(0, Some(2)), None);
        assert_eq!(r.step(100, Some(5)), Some(5), "straight to the target");
        assert_eq!(r.step(600, Some(6)), None, "a second between raises");
        assert_eq!(r.step(1100, Some(6)), Some(6));
        assert_eq!(r.step(1200, Some(20)), None);
        assert_eq!(r.step(2200, Some(20)), Some(8), "within the range");
        // Lower: the target at or below D - 1 for 30 s, then one step, then another 30 s.
        assert_eq!(r.step(3000, Some(2)), None);
        assert_eq!(r.step(32_999, Some(2)), None);
        assert_eq!(r.step(33_000, Some(2)), Some(7));
        assert_eq!(r.step(62_999, Some(2)), None);
        assert_eq!(r.step(63_000, Some(2)), Some(6));
        // The target back at D breaks the calm.
        assert_eq!(r.step(70_000, Some(6)), None);
        assert_eq!(r.step(93_000, Some(5)), None);
        assert_eq!(r.step(100_000, Some(5)), None);
        assert_eq!(r.step(122_999, Some(5)), None);
        assert_eq!(r.step(123_000, Some(5)), Some(5));
        // Nothing measured: no change, and the calm starts again.
        assert_eq!(r.step(130_000, Some(2)), None);
        assert_eq!(r.step(140_000, None), None);
        assert_eq!(r.step(165_000, Some(2)), None);
        assert_eq!(r.step(194_999, Some(2)), None);
        assert_eq!(r.step(195_000, Some(2)), Some(4));
        // Never below the range.
        let mut low = LateRule::new(2, 2, 8);
        assert_eq!(low.step(0, Some(1)), None);
        assert_eq!(low.step(60_000, Some(1)), None);
    }
}
