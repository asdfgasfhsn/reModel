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
//! receiver's records for the frames measured since its last packet to it, oldest first, up to
//! `wire::MAX_STAMPS` (`wire::Data::stamps`), and the receiver adds its own for the same frames.
//! Every frame measured is sent once: a burst of records that arrive together (a stall, loss
//! recovery) is measured and sent whole, not only its newest and least late frame, so both ends
//! of a pair form the same half-sums (but for packets lost). (Adding two percentiles each taken
//! over its own window instead mixes the offset before and after a change: a slow peer or a
//! change of D read as a frame of lateness for the window's length.) Each host keeps the newest
//! half-sums per peer and sends the session's [`Profile`] percentile of them in every packet
//! (`wire::Data::late`, quarter frames); any host can then work out every pair ([`pairs`]) and the
//! D they need ([`target`]). [`DelayRule`] sets D from it on the session host
//! (docs/hw/link-board.md section 12.7).
//!
//! The rule has two profiles, chosen by the session host and carried to the others in the start
//! packet (`wire::Params::profile`), the same numbers and code with other values ([`Tuning`]):
//! **Sharp** (the default) covers the 95th percentile of about the last 10 s, never sets D above 5
//! and comes down once the last 5 s of lateness have fitted a lower D for 2 s (the 2 s keep a
//! percentile at the edge of a frame from moving D back and forth): spikes beyond it are short
//! holds.
//! **Smooth** covers the 99th percentile of the last 512 frames up to D 8 and comes down a frame
//! once the target has stayed lower for 30 s: dense spikes are covered by D for longer.

use std::collections::VecDeque;
use std::time::Instant;

use crate::wire::{LATE_UNKNOWN, MAX_STAMPS};

/// `a - b` in ms, negative when `a` is the earlier.
fn ms_after(a: Instant, b: Instant) -> f64 {
    match a.checked_duration_since(b) {
        Some(d) => d.as_secs_f64() * 1000.0,
        None => -(b.duration_since(a).as_secs_f64() * 1000.0),
    }
}

/// The fewest half-sums a percentile is given from.
pub const MIN_SAMPLES: usize = 64;
/// Frames of slack on top of the measured half-sum.
pub const MARGIN: f64 = 0.25;
/// The range D follows the network in, unless the session says otherwise (the player's
/// Automatic): the shortest D the rule lowers to and the longest it picks (a fixed D can be any
/// 1 to 60). A profile's [`Tuning::ceiling`] may stop it lower.
pub const AUTO_MIN: usize = 2;
pub const AUTO_MAX: usize = 8;

/// The numbers of a delay profile: what the hosts measure and how the session host moves D on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// The percentile of the half-sum D covers.
    pub pct: f64,
    /// The newest half-sums the percentile is taken over, and the newest of those it must hold
    /// over too (the smaller of the two percentiles is sent: a spike counts while it is both dense
    /// over the window and still going on). `recent` <= `window`.
    pub window: usize,
    pub recent: usize,
    /// The largest D the rule sets (within the session's range).
    pub ceiling: usize,
    /// A raise at most this often (0: whenever the target is above D).
    pub raise_every_ms: u64,
    /// D comes down a frame once the target has stayed at or below D - 1 this long (with a short
    /// `recent`, most of the calm the rule waits for is in the percentile).
    pub calm_ms: u64,
}

/// How the session host's D follows the lateness (`--net-delay`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profile {
    /// Fast to come down, at most D 5; dense spikes beyond that are short holds.
    #[default]
    Sharp,
    /// Covers dense spikes with D (up to 8) and keeps it 30 s after.
    Smooth,
}

impl Profile {
    pub const ALL: [Profile; 2] = [Profile::Sharp, Profile::Smooth];

    pub fn tuning(self) -> Tuning {
        match self {
            // About 10 s and 5 s of frames at 57.524 Hz.
            Profile::Sharp => {
                Tuning { pct: 0.95, window: 575, recent: 288, ceiling: 5, raise_every_ms: 0, calm_ms: 2000 }
            }
            Profile::Smooth => {
                Tuning { pct: 0.99, window: 512, recent: 512, ceiling: AUTO_MAX, raise_every_ms: 1000, calm_ms: 30_000 }
            }
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Profile::Sharp => "sharp",
            Profile::Smooth => "smooth",
        }
    }

    pub fn parse(s: &str) -> Option<Profile> {
        Profile::ALL.into_iter().find(|p| p.name() == s.trim().to_ascii_lowercase())
    }

    /// Its byte in the start packet.
    pub fn code(self) -> u8 {
        match self {
            Profile::Sharp => 0,
            Profile::Smooth => 1,
        }
    }

    pub fn from_code(b: u8) -> Option<Profile> {
        Profile::ALL.into_iter().find(|p| p.code() == b)
    }
}

/// Frames kept by frame number (more than any two machines are apart: 8 frames of lag and D,
/// and the frames a stamp spends on its way back).
const KEEP: usize = 512;
/// Frames measured and not yet sent, kept per peer at most (the oldest go first: a peer not sent
/// to for this long is gone or about to be).
const PENDING: usize = 256;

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
/// sane clock), bucket `k` (1 to [`Hist::BUCKETS`]` - 2`) over `k - 2` frames up to `k - 1`, the
/// last over [`Hist::BUCKETS`]` - 3` (9) frames.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hist(pub [u64; Hist::BUCKETS]);

impl Hist {
    pub const BUCKETS: usize = 12;

    /// The bucket of `ms`, frames of `frame_ms`.
    pub fn bucket(ms: f64, frame_ms: f64) -> usize {
        ((ms / frame_ms).ceil() + 1.0).clamp(0.0, (Self::BUCKETS - 1) as f64) as usize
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
    /// The game's frame period, ms: what the half-sums are counted in.
    pub frame_ms: f64,
    /// The session's profile: what percentile of how many half-sums is sent.
    pub tuning: Tuning,
    published: Ring<Instant>,
    /// By host: arrivals of its records (its first node's).
    arrived: Vec<Ring<Instant>>,
    /// By host: `L_me,h` (ms) by frame, and the frames of it not yet sent to host h, oldest first.
    mine: Vec<Ring<f32>>,
    unsent: Vec<VecDeque<u64>>,
    /// By host: `L_h,me` (ms) by frame, as host h sent it.
    theirs: Vec<Ring<f32>>,
    /// By host: the last [`Tuning::window`] half-sums and half-differences (ms).
    halves: Vec<VecDeque<f32>>,
    offsets: Vec<VecDeque<f32>>,
    /// By host, every half-sum made in the session.
    pub hist: Vec<Hist>,
    gone: Vec<bool>,
    /// The first frame measured ([`Lateness::begin`]): None, nothing measured yet.
    from: Option<u64>,
}

impl Lateness {
    pub fn new(hosts: usize, me: usize, profile: Profile, frame_ms: f64) -> Lateness {
        Lateness {
            me,
            frame_ms,
            tuning: profile.tuning(),
            published: Ring::new(),
            arrived: vec![Ring::new(); hosts],
            mine: vec![Ring::new(); hosts],
            unsent: vec![VecDeque::new(); hosts],
            theirs: vec![Ring::new(); hosts],
            halves: vec![VecDeque::new(); hosts],
            offsets: vec![VecDeque::new(); hosts],
            hist: vec![Hist::default(); hosts],
            gone: vec![false; hosts],
            from: None,
        }
    }

    /// Measure from `frame` on (the first call counts): the link is up. Before it the games
    /// are still loading, and a machine loading its game reads the network late by the load
    /// (its pump hitches), which is not the network.
    pub fn begin(&mut self, frame: u64) {
        self.from.get_or_insert(frame);
    }

    /// The first frame measured, once [`Lateness::begin`] has been called.
    pub fn from(&self) -> Option<u64> {
        self.from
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
                self.mine(h, frame, ms_after(a, now));
            }
        }
    }

    /// Host `h`'s record of `frame` arrived at `at`. The session stamps a record with the
    /// time the socket was last read empty, the earliest it can have come (session.rs,
    /// `seen_from`), which can be before this host's publish of the frame even when the record
    /// is read after it: the lateness is then negative, as when it is read first
    /// ([`Lateness::publish`]), so one arrival is valued the same whichever is read first.
    /// That stamp makes the measure optimistic by up to the gap between two reads (a pump
    /// during a frame's emulation can be several ms late, against the quarter frame
    /// [`MARGIN`]); it was chosen over the time read, which counted a busy machine's frame
    /// time as the network's.
    pub fn arrive(&mut self, h: usize, frame: u64, at: Instant) {
        if h == self.me || h >= self.hosts() || self.arrived[h].get(frame).is_some() {
            return;
        }
        self.arrived[h].put(frame, at);
        if let Some(p) = self.published.get(frame) {
            self.mine(h, frame, ms_after(at, p));
        }
    }

    /// `L_me,h(frame)` is known.
    fn mine(&mut self, h: usize, frame: u64, ms: f64) {
        if self.from.is_none_or(|s| frame < s) || self.gone[h] {
            return;
        }
        self.mine[h].put(frame, ms as f32);
        let q = &mut self.unsent[h];
        if q.len() >= PENDING {
            q.pop_front();
        }
        q.push_back(frame);
        if let Some(t) = self.theirs[h].get(frame) {
            self.pair(h, ms as f32, t);
        }
    }

    /// Host `h` says its lateness of this host's record of `frame` was `ms`. (A frame before
    /// [`Lateness::begin`]'s needs no check here: [`Lateness::mine`] keeps none, so it makes no
    /// pair.)
    pub fn heard(&mut self, h: usize, frame: u64, ms: f32) {
        if h == self.me || h >= self.hosts() || self.gone[h] {
            return;
        }
        if self.theirs[h].get(frame).is_some() {
            // The same stamp again (a packet sent twice).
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
        let keep = self.tuning.window;
        for (w, v) in [(&mut self.halves[h], half), (&mut self.offsets[h], (mine - theirs) / 2.0)] {
            w.push_back(v);
            while w.len() > keep {
                w.pop_front();
            }
        }
        self.hist[h].0[Hist::bucket(half as f64, self.frame_ms)] += 1;
    }

    /// What to tell host `h` in the packet now sent to it (`wire::Data::stamps`), with `latest`
    /// the sender's newest frame: its records of the frames measured here since the last packet
    /// to it, oldest first, [`MAX_STAMPS`] at most (the rest go in the next), each as (frames
    /// before `latest`, quarter ms late). Each is sent once.
    pub fn take_stamps(&mut self, h: usize, latest: u64) -> Vec<(u8, i16)> {
        let mut out = Vec::new();
        let Some(q) = self.unsent.get_mut(h) else { return out };
        while out.len() < MAX_STAMPS {
            let Some(f) = q.pop_front() else { break };
            match self.mine[h].get(f) {
                // Too far back for the field (a peer not sent to for seconds), or a lateness
                // beyond what it holds (seconds: a pause): not sent.
                Some(ms) if f <= latest && latest - f <= u8::MAX as u64 && (ms * 4.0).abs() < i16::MAX as f32 => {
                    out.push(((latest - f) as u8, (ms * 4.0).round() as i16))
                }
                _ => {}
            }
        }
        out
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

    /// The pair with host `h`'s half-sum as the profile reads it, ms, once [`MIN_SAMPLES`] are
    /// in: its percentile over the window or over the newest `recent` half-sums, the smaller.
    pub fn quantile_ms(&self, h: usize) -> Option<f64> {
        let s = self.halves.get(h)?;
        let t = &self.tuning;
        let all = quantile(s, s.len(), t.pct)?;
        Some(quantile(s, t.recent, t.pct).map_or(all, |r| r.min(all)))
    }

    /// The largest of the newest [`BEYOND_SPAN`] half-sums of the pair with host `h`, ms, once
    /// [`MIN_SAMPLES`] are in: the verdict's evidence that the network, not a machine, held
    /// frames (a percentile that fits D leaves the records beyond it to holds). A record of the
    /// pair needed more than a D exactly when this needs more ([`need`] rises with the half-sum).
    pub fn worst_ms(&self, h: usize) -> Option<f64> {
        let s = self.halves.get(h).filter(|s| s.len() >= MIN_SAMPLES)?;
        s.iter().skip(s.len().saturating_sub(BEYOND_SPAN)).copied().reduce(f32::max).map(f64::from)
    }

    /// The median offset of this host's schedule against host `h`'s over the newest
    /// [`OFFSET_SPAN`] frames, ms: positive when this host is ahead (host h's records arrive later
    /// here than this host's there).
    pub fn offset_ms(&self, h: usize) -> Option<f64> {
        let s = self.offsets.get(h)?;
        quantile(s, OFFSET_SPAN, 0.5)
    }

    /// What this host sends (`wire::Data::late`): by host, the percentile in quarter frames,
    /// its own 0, a host not measured [`LATE_UNKNOWN`].
    pub fn row(&self) -> Vec<i8> {
        (0..self.hosts())
            .map(|h| {
                if h == self.me {
                    0
                } else {
                    self.quantile_ms(h).map_or(LATE_UNKNOWN, |ms| quarters(ms, self.frame_ms))
                }
            })
            .collect()
    }

    /// What this host sends (`wire::Data::worst`): by host, [`Lateness::worst_ms`] in quarter
    /// frames, its own 0, a host not measured [`LATE_UNKNOWN`].
    pub fn worst_row(&self) -> Vec<i8> {
        (0..self.hosts())
            .map(
                |h| {
                    if h == self.me {
                        0
                    } else {
                        self.worst_ms(h).map_or(LATE_UNKNOWN, |ms| quarters(ms, self.frame_ms))
                    }
                },
            )
            .collect()
    }
}

/// The offsets [`Lateness::offset_ms`] is the median of: about the last 2 s (a schedule that
/// moves, a machine on a fast clock, shows within them; a median of fewer is jitter's).
pub const OFFSET_SPAN: usize = 115;

/// The half-sums [`Lateness::worst_ms`] reads: about the last 5 s at the arcade's clock (the
/// verdict's speed is over 5 s).
pub const BEYOND_SPAN: usize = 288;

/// The `p` quantile of the newest `n` of `s`, once it holds [`MIN_SAMPLES`].
fn quantile(s: &VecDeque<f32>, n: usize, p: f64) -> Option<f64> {
    if s.len() < MIN_SAMPLES {
        return None;
    }
    let mut v: Vec<f32> = s.iter().skip(s.len().saturating_sub(n)).copied().collect();
    let k = ((p * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1;
    let (_, x, _) = v.select_nth_unstable_by(k, f32::total_cmp);
    Some(*x as f64)
}

/// `ms` in quarter frames of `frame_ms`, rounded up (a half-sum sent rounded down would eat into
/// [`MARGIN`]), saturating (never [`LATE_UNKNOWN`]).
pub fn quarters(ms: f64, frame_ms: f64) -> i8 {
    (ms / frame_ms * 4.0).ceil().clamp(-127.0, 127.0) as i8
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

/// The session host's delay rule (proposal A of the link review): it is told the target at every
/// boundary passed ([`DelayRule::observe`]) and asked for a change when one may be announced
/// ([`DelayRule::decide`]). Up to the target as soon as it is above D (at most once every
/// [`Tuning::raise_every_ms`]); down a frame once the target has stayed at or below D - 1 for
/// [`Tuning::calm_ms`], and again at the next chance if it has stayed at or below D - 2 as long.
/// Nothing else: the measure does not depend on D, so a raise cannot be futile and a lowering
/// needs no undo.
#[derive(Clone, Debug)]
pub struct DelayRule {
    pub profile: Profile,
    tuning: Tuning,
    /// The range it moves D in: the session's, with the profile's ceiling.
    pub lo: usize,
    pub hi: usize,
    /// The target last observed, within the range.
    pub target: Option<usize>,
    /// By level `l`, when the target was last above `l` (ms).
    above: Vec<Option<u64>>,
    /// Since when a target has been observed without a gap (none: nothing measured).
    since: Option<u64>,
    raised_at: Option<u64>,
}

impl DelayRule {
    /// D within `lo..=hi` (the profile's ceiling may stop it lower).
    pub fn new(profile: Profile, lo: usize, hi: usize) -> DelayRule {
        let t = profile.tuning();
        let lo = lo.clamp(1, 60);
        let hi = hi.min(t.ceiling).clamp(lo, 60);
        DelayRule { profile, tuning: t, lo, hi, target: None, above: vec![None; hi + 1], since: None, raised_at: None }
    }

    /// The target at `now` ms (None: nothing measured, the start or everyone else gone: no
    /// change, and the calm starts again).
    pub fn observe(&mut self, now: u64, target: Option<usize>) {
        self.target = target.map(|t| t.clamp(self.lo, self.hi));
        match self.target {
            None => self.since = None,
            Some(t) => {
                self.since.get_or_insert(now);
                for a in &mut self.above[..t] {
                    *a = Some(now);
                }
            }
        }
    }

    /// With D = `d` in force at `now` ms: the D to change to, if any.
    pub fn decide(&mut self, now: u64, d: usize) -> Option<usize> {
        let t = self.target?;
        if t > d {
            if self.raised_at.is_some_and(|r| now < r + self.tuning.raise_every_ms) {
                return None;
            }
            self.raised_at = Some(now);
            return Some(t);
        }
        if t < d && d > self.lo {
            let level = (d - 1).min(self.hi);
            let calm_from = self.above[level].into_iter().chain(self.since).max()?;
            if now >= calm_from + self.tuning.calm_ms {
                return Some(d - 1);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The arcade's frame period, ms.
    const FRAME_MS: f64 = 1000.0 / model2::pacing::FPS;

    fn ms(x: f64) -> Duration {
        Duration::from_secs_f64(x / 1000.0)
    }

    /// The frame the link comes up at in these tests ([`Lateness::begin`]).
    const START: u64 = 300;

    /// Two hosts of a session of `profile`, measuring from [`START`].
    fn two_of(profile: Profile) -> [Lateness; 2] {
        let mut l = [Lateness::new(2, 0, profile, FRAME_MS), Lateness::new(2, 1, profile, FRAME_MS)];
        l.iter_mut().for_each(|x| x.begin(START));
        l
    }

    /// The same, Smooth (the window all the percentile's).
    fn two() -> [Lateness; 2] {
        two_of(Profile::Smooth)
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
            // Each tells the other what it has measured (as a data packet would), the quarter ms
            // the wire has.
            for (a, b) in [(0, 1), (1, 0)] {
                tell(l, a, b, f);
            }
        }
    }

    /// Host `a`'s packet to host `b`, sent when `a`'s newest frame is `latest`: its stamps.
    fn tell(l: &mut [Lateness; 2], a: usize, b: usize, latest: u64) -> usize {
        let st = l[a].take_stamps(b, latest);
        for &(back, q) in &st {
            l[b].heard(a, latest - back as u64, q as f32 / 4.0);
        }
        st.len()
    }

    #[test]
    fn worst_is_the_largest_recent_half_sum_on_both_ends() {
        let t0 = Instant::now();
        let mut l = two();
        assert_eq!(l[0].worst_ms(1), None, "nothing measured");
        assert_eq!(l[0].worst_row(), vec![0, LATE_UNKNOWN]);
        // 3 ms each way, then 30 frames at 40 ms one way (a half-sum of 21.5 ms: D 3), then calm
        // again for 100 frames, host 1 12 ms behind throughout (the offset does not count).
        let t01 = |f: u64| if (700..730).contains(&f) { 40.0 } else { 3.0 };
        feed(&mut l, t0, 1, 829, |_| -12.0, t01, |_| 3.0);
        for (x, h) in [(&l[0], 1), (&l[1], 0)] {
            let w = x.worst_ms(h).unwrap();
            assert!((w - 21.5).abs() < 0.3, "{w}");
            assert_eq!(need(w / FRAME_MS), 3);
        }
        // Sent in quarter frames, rounded up: the pair it makes from either end's row needs the
        // same D as the half-sum itself.
        let rows = [Some(l[0].worst_row()), Some(l[1].worst_row())];
        assert_eq!(pairs(&rows)[0].need, 3, "{rows:?}");
        // Only the newest BEYOND_SPAN: 300 calm frames later the spike has gone.
        feed(&mut l, t0, 830, 300, |_| -12.0, |_| 3.0, |_| 3.0);
        assert!(l[0].worst_ms(1).unwrap() < 3.5);
        // Rounding up to quarter frames never changes the need (need adds a quarter, then rounds up).
        for k in 0..4000 {
            let half = k as f64 * 0.0031 - 1.0;
            assert_eq!(need(quarters(half * FRAME_MS, FRAME_MS) as f64 / 4.0), need(half), "{half}");
        }
    }

    #[test]
    fn the_half_sum_is_the_transit_whatever_the_offset() {
        let t0 = Instant::now();
        let mut l = two();
        // Host 1 6 ms ahead, then (a slow machine, a change of D, a pause) 40 ms behind; 3 ms
        // one way, 5 the other.
        let ahead = |f: u64| if f < 700 { 6.0 } else { -40.0 };
        feed(&mut l, t0, 1, 1000, ahead, |_| 3.0, |_| 5.0);
        for (h, x) in [(1, &l[0]), (0, &l[1])] {
            let n = x.halves(h).count();
            let w = Profile::Smooth.tuning().window;
            assert_eq!(n, w, "every frame from the link up on, the last {w}");
            assert!(
                x.halves(h).all(|v| (v - 4.0).abs() < 0.2),
                "host {}: {:?}",
                1 - h,
                x.halves(h).collect::<Vec<_>>()
            );
            assert!((x.quantile_ms(h).unwrap() - 4.0).abs() < 0.2);
            assert_eq!(x.row()[h], quarters(4.0, FRAME_MS));
            assert_eq!(x.hist[h].0[Hist::bucket(4.0, FRAME_MS)], 1000 - START + 1);
        }
        // The offset: host 0 is 40 ms ahead now (host 1's records arrive later at host 0).
        assert!((l[0].offset_ms(1).unwrap() - 41.0).abs() < 0.3, "{:?}", l[0].offset_ms(1));
        assert!((l[1].offset_ms(0).unwrap() + 41.0).abs() < 0.3, "{:?}", l[1].offset_ms(0));
        // Taking the two sides' percentiles each over its own window would have read the change
        // of offset as lateness: host 0's newest of host 1 late by 40 + 5, host 1's of host 0's
        // oldest in the window early by 6 - 3, a half-sum of about 21 ms, over a frame.
    }

    #[test]
    fn an_arrival_stamped_before_the_publish_is_early_whichever_is_read_first() {
        // The session stamps a record with the time the socket was last read empty, which can
        // be before this host's publish of the frame though the record is read after it.
        let t0 = Instant::now();
        let mut l = Lateness::new(2, 0, Profile::Sharp, FRAME_MS);
        l.begin(1);
        // Read first: the publish comes 5 ms after the arrival's stamp.
        l.arrive(1, 1, t0);
        l.publish(1, t0 + ms(5.0));
        // Read after the publish, stamped 5 ms before it.
        l.publish(2, t0 + ms(5.0));
        l.arrive(1, 2, t0);
        let near = |v: Option<f32>| v.is_some_and(|v| (v + 5.0).abs() < 0.01);
        assert!(near(l.mine[1].get(1)), "{:?}", l.mine[1].get(1));
        assert!(near(l.mine[1].get(2)), "read after the publish: {:?}", l.mine[1].get(2));
    }

    #[test]
    fn the_start_a_leaver_and_old_or_far_stamps() {
        let t0 = Instant::now();
        // Before the link is up nothing is measured (a machine loading its game reads the
        // network late by the load).
        let mut l = [Lateness::new(2, 0, Profile::Sharp, FRAME_MS), Lateness::new(2, 1, Profile::Sharp, FRAME_MS)];
        feed(&mut l, t0, 1, START - 1, |_| 0.0, |_| 5000.0, |_| 5000.0);
        assert_eq!(l[0].halves(1).count(), 0, "nothing is measured before the link is up");
        assert_eq!(l[0].take_stamps(1, START), vec![]);
        // From the frame the link comes up at; the first call counts.
        l.iter_mut().for_each(|x| x.begin(START));
        l[0].begin(START + 50);
        assert_eq!(l[0].from(), Some(START));
        // A lateness of seconds is not sent (the field holds 8 s).
        let one = |l: &mut [Lateness; 2], f: u64, t01: f64| {
            let p = 1000.0 + f as f64 * FRAME_MS;
            l[0].publish(f, t0 + ms(p));
            l[0].arrive(1, f, t0 + ms(p + t01));
        };
        one(&mut l, START, 9000.0);
        assert_eq!(l[0].take_stamps(1, START), vec![]);
        // 255 frames back is sent, 256 is not; nor a frame after latest; each once.
        for (f, latest, want) in
            [(400, 655, vec![(255, 4)]), (401, 657, vec![]), (402, 401, vec![]), (403, 403, vec![(0, 4)])]
        {
            one(&mut l, f, 1.0);
            assert_eq!(l[0].take_stamps(1, latest), want, "frame {f}, latest {latest}");
            assert_eq!(l[0].take_stamps(1, latest), vec![], "sent once");
        }
        // A stamp heard twice counts once.
        let mut m = Lateness::new(2, 0, Profile::Sharp, FRAME_MS);
        m.begin(START);
        m.publish(START, t0);
        m.arrive(1, START, t0 + ms(2.0));
        m.heard(1, START, 4.0);
        m.heard(1, START, 4.0);
        assert_eq!(m.halves(1).collect::<Vec<_>>(), vec![3.0]);
        // A leaver.
        m.forget(1);
        assert_eq!(m.halves(1).count(), 0);
        m.publish(START + 1, t0);
        m.arrive(1, START + 1, t0);
        m.heard(1, START + 1, 0.0);
        assert_eq!(m.halves(1).count(), 0);
        // Its own records are not measured.
        m.arrive(0, START + 2, t0);
        m.heard(0, START + 2, 0.0);
        assert_eq!(m.halves(0).count(), 0);
    }

    #[test]
    fn a_burst_of_records_is_measured_whole_at_both_ends() {
        // Host 1's records to host 0 stall 100 ms once a second and then arrive together; each
        // host publishes a frame every frame period and sends a packet with it. Both ends must
        // form the same half-sums: the stalled frames' too, not only each burst's newest (and
        // least late) one.
        let t0 = Instant::now();
        let mut l = two();
        let p = |f: u64| 1000.0 + f as f64 * FRAME_MS;
        let stall_end = |t: f64| {
            let s = t.rem_euclid(1000.0);
            (s < 100.0).then_some(t - s + 100.0)
        };
        // (time, host, frame, own): an own record published (and a packet sent), or the other's
        // arriving.
        let mut ev: Vec<(f64, usize, u64, bool)> = Vec::new();
        for f in 1..2000 {
            ev.push((p(f), 0, f, true));
            ev.push((p(f), 1, f, true));
            ev.push((p(f) + 2.0, 1, f, false));
            ev.push((stall_end(p(f)).unwrap_or(p(f)) + 2.0, 0, f, false));
        }
        ev.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.3.cmp(&a.3)));
        let mut sent = 0;
        for (t, h, f, own) in ev {
            if own {
                l[h].publish(f, t0 + ms(t));
                sent = sent.max(tell(&mut l, h, 1 - h, f));
            } else {
                l[h].arrive(1 - h, f, t0 + ms(t));
            }
        }
        assert!(sent > 1, "a burst is sent in one packet");
        assert!(l[0].hist[1].0[Hist::bucket(50.0, FRAME_MS)] > 50, "setup: stalled frames {:?}", l[0].hist[1]);
        assert_eq!(l[0].hist[1], l[1].hist[0], "the same half-sums at both ends");
        let (q0, q1) = (l[0].quantile_ms(1).unwrap(), l[1].quantile_ms(0).unwrap());
        assert!(q0 > 40.0 && (q0 - q1).abs() < 0.2, "{q0} {q1}");
    }

    #[test]
    fn the_buckets() {
        let f = FRAME_MS;
        for (frames, k) in
            [(-3.0, 0), (-1.0, 0), (-0.5, 1), (0.0, 1), (0.5, 2), (1.0, 2), (1.01, 3), (8.9, 10), (9.5, 11), (40.0, 11)]
        {
            assert_eq!(Hist::bucket(frames * f, FRAME_MS), k, "{frames} frames");
        }
        let labels: Vec<String> = [0, 1, 2, 10, 11].into_iter().map(Hist::label).collect();
        assert_eq!(labels, ["<=-1", "-1..0", "0..1", "8..9", ">9"]);
    }

    #[test]
    fn the_percentile_covers_dense_spikes_not_rare_ones() {
        // Smooth: the 99th percentile of the last 512.
        let t0 = Instant::now();
        let mut l = two();
        let w = Profile::Smooth.tuning().window as u64;
        let spikes = |every: u64| move |f: u64| if every > 0 && f.is_multiple_of(every) { 78.0 } else { 2.0 };
        let mut f = START;
        let mut run = |l: &mut [Lateness; 2], n: u64, every: u64| {
            feed(l, t0, f, n, |_| 0.0, spikes(every), |_| 2.0);
            f += n;
        };
        run(&mut l, MIN_SAMPLES as u64 - 1, 0);
        assert_eq!(l[0].quantile_ms(1), None, "too few");
        // One record in 200 late by 78 ms: under the percentile.
        run(&mut l, w, 200);
        assert!((l[0].quantile_ms(1).unwrap() - 2.0).abs() < 0.2);
        // One in 50: covered (a half-sum of 40 ms).
        run(&mut l, w, 50);
        assert!((l[0].quantile_ms(1).unwrap() - 40.0).abs() < 0.2);
        // The window is the last 512: calm again.
        run(&mut l, w, 0);
        assert!((l[0].quantile_ms(1).unwrap() - 2.0).abs() < 0.2);
    }

    #[test]
    fn sharp_covers_spikes_dense_over_10_s_and_still_going_on() {
        // Sharp: the 95th percentile of the last 575 (about 10 s), and of the newest 288 (5 s).
        let t0 = Instant::now();
        let mut l = two_of(Profile::Sharp);
        let (w, r) = (Profile::Sharp.tuning().window as u64, Profile::Sharp.tuning().recent as u64);
        assert_eq!((w, r), (575, 288));
        let spikes = |every: u64| move |f: u64| if every > 0 && f.is_multiple_of(every) { 78.0 } else { 2.0 };
        let mut f = START;
        let mut run = |l: &mut [Lateness; 2], n: u64, every: u64| {
            feed(l, t0, f, n, |_| 0.0, spikes(every), |_| 2.0);
            f += n;
        };
        let q = |l: &[Lateness; 2]| l[0].quantile_ms(1).unwrap();
        // One record in 50: not covered (Smooth's 99th percentile covers it).
        run(&mut l, w, 50);
        assert!((q(&l) - 2.0).abs() < 0.2, "{}", q(&l));
        // One in 10: covered.
        run(&mut l, w, 10);
        assert!((q(&l) - 40.0).abs() < 0.2, "{}", q(&l));
        // Every record late, then calm: the percentile of the window holds the spikes for nearly
        // 10 s, but the newest 5 s's is calm once under 5% of them are late.
        run(&mut l, w, 1);
        run(&mut l, r - 15, 0);
        assert!((q(&l) - 40.0).abs() < 0.2, "the newest 288 not calm yet: {}", q(&l));
        run(&mut l, 15, 0);
        assert!((q(&l) - 2.0).abs() < 0.2, "5 s calm: {}", q(&l));
        // A burst of 20 late records (a third of a second) after calm: dense in the newest 5 s,
        // not over 10 s (20 of 575 is under 5%): not covered. Twice that is.
        run(&mut l, w, 0);
        feed(&mut l, t0, f, 20, |_| 0.0, |_| 78.0, |_| 2.0);
        f += 20;
        assert!((q(&l) - 2.0).abs() < 0.2, "{}", q(&l));
        feed(&mut l, t0, f, 20, |_| 0.0, |_| 78.0, |_| 2.0);
        assert!((q(&l) - 40.0).abs() < 0.2, "{}", q(&l));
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
        assert_eq!(quarters(FRAME_MS, FRAME_MS), 4);
        // Rounded up: 0.8 frames is sent as 1.0 and needs D 3, as 0.8 does.
        assert_eq!(quarters(0.8 * FRAME_MS, FRAME_MS), 4);
        assert_eq!(need(quarters(0.8 * FRAME_MS, FRAME_MS) as f64 / 4.0), need(0.8));
        assert_eq!(quarters(-0.3 * FRAME_MS, FRAME_MS), -1);
        assert_eq!(quarters(-1e9, FRAME_MS), -127);
        assert_eq!(quarters(1e9, FRAME_MS), 127);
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
    fn the_profiles_by_name_and_code() {
        assert_eq!(Profile::default(), Profile::Sharp);
        for p in Profile::ALL {
            assert_eq!(Profile::parse(p.name()), Some(p));
            assert_eq!(Profile::from_code(p.code()), Some(p));
            let t = p.tuning();
            assert!(t.recent <= t.window && t.recent >= MIN_SAMPLES && t.ceiling <= AUTO_MAX);
        }
        assert_eq!(Profile::parse(" Smooth "), Some(Profile::Smooth));
        assert_eq!((Profile::parse("soft"), Profile::from_code(2)), (None, None));
        assert_eq!((Profile::Sharp.tuning().pct, Profile::Smooth.tuning().pct), (0.95, 0.99));
        assert_eq!((Profile::Sharp.tuning().ceiling, Profile::Smooth.tuning().ceiling), (5, 8));
    }

    /// `rule` told `target` at `now` and asked with `d` in force.
    fn at(rule: &mut DelayRule, now: u64, d: usize, target: Option<usize>) -> Option<usize> {
        rule.observe(now, target);
        rule.decide(now, d)
    }

    #[test]
    fn smooth_raises_at_once_and_lowers_after_30_s_at_or_below_d_minus_1() {
        let mut r = DelayRule::new(Profile::Smooth, 2, 8);
        assert_eq!(r.decide(0, 2), None, "nothing measured");
        assert_eq!(at(&mut r, 0, 2, Some(2)), None);
        assert_eq!(at(&mut r, 100, 2, Some(5)), Some(5), "straight to the target");
        assert_eq!(at(&mut r, 600, 5, Some(6)), None, "a second between raises");
        assert_eq!(at(&mut r, 1100, 5, Some(6)), Some(6));
        assert_eq!(at(&mut r, 2100, 6, Some(20)), Some(8), "within the range");
        // Down a frame once the target has stayed at or below D - 1 for 30 s (it was 8 at 2.1 s).
        assert_eq!(at(&mut r, 3000, 8, Some(7)), None);
        assert_eq!(at(&mut r, 32_099, 8, Some(7)), None);
        assert_eq!(at(&mut r, 32_100, 8, Some(7)), Some(7));
        // At D - 1 now: no further.
        assert_eq!(at(&mut r, 34_000, 7, Some(7)), None);
        // The target falls to 2: 7 to 6 30 s after it was last 7, then every step at once (the
        // lower levels have held as long), not 30 s each.
        assert_eq!(at(&mut r, 40_000, 7, Some(2)), None);
        assert_eq!(at(&mut r, 63_999, 7, Some(2)), None);
        assert_eq!(at(&mut r, 64_000, 7, Some(2)), Some(6));
        assert_eq!(at(&mut r, 64_100, 6, Some(2)), Some(5));
        assert_eq!(at(&mut r, 64_200, 5, Some(2)), Some(4));
        // The target back above a level breaks that level's calm: 4 to 3 needs 30 s at or below 3.
        assert_eq!(at(&mut r, 71_000, 4, Some(4)), None);
        assert_eq!(at(&mut r, 72_000, 4, Some(3)), None);
        assert_eq!(at(&mut r, 100_999, 4, Some(3)), None);
        assert_eq!(at(&mut r, 101_000, 4, Some(3)), Some(3));
        // Nothing measured: no change, and the calm starts again.
        assert_eq!(at(&mut r, 102_000, 3, Some(3)), None);
        assert_eq!(at(&mut r, 120_000, 3, None), None);
        assert_eq!(at(&mut r, 125_000, 3, Some(2)), None);
        assert_eq!(at(&mut r, 154_999, 3, Some(2)), None);
        assert_eq!(at(&mut r, 155_000, 3, Some(2)), Some(2));
        // Never below the range.
        assert_eq!(at(&mut r, 300_000, 2, Some(1)), None);
    }

    #[test]
    fn sharp_raises_at_once_up_to_5_and_lowers_2_s_after_the_target_does() {
        let mut r = DelayRule::new(Profile::Sharp, 2, 8);
        assert_eq!((r.lo, r.hi), (2, 5), "the profile's ceiling");
        assert_eq!(DelayRule::new(Profile::Sharp, 2, 3).hi, 3, "a narrower range stays");
        assert_eq!(at(&mut r, 0, 2, Some(3)), Some(3));
        assert_eq!(at(&mut r, 50, 3, Some(4)), Some(4), "no wait between raises");
        assert_eq!(at(&mut r, 100, 4, Some(9)), Some(5), "at most 5");
        assert_eq!(r.target, Some(5));
        assert_eq!(at(&mut r, 200, 5, Some(9)), None);
        // The target (5 s of calm in it already) down: 2 s later, one frame at a time, then each
        // at once while the target has been lower for 2 s.
        assert_eq!(at(&mut r, 8999, 5, Some(5)), None);
        assert_eq!(at(&mut r, 9000, 5, Some(2)), None);
        assert_eq!(at(&mut r, 10_998, 5, Some(2)), None);
        assert_eq!(at(&mut r, 10_999, 5, Some(2)), Some(4));
        assert_eq!(at(&mut r, 11_100, 4, Some(2)), Some(3));
        // A target back at 3 for a moment: the next lowering waits 2 s from it.
        assert_eq!(at(&mut r, 11_200, 3, Some(3)), None);
        assert_eq!(at(&mut r, 11_300, 3, Some(2)), None);
        assert_eq!(at(&mut r, 13_199, 3, Some(2)), None);
        assert_eq!(at(&mut r, 13_200, 3, Some(2)), Some(2));
        assert_eq!(at(&mut r, 13_300, 2, Some(2)), None);
        // A D above the ceiling (a lobby's) comes down to it.
        let mut r = DelayRule::new(Profile::Sharp, 2, 8);
        assert_eq!(at(&mut r, 0, 7, Some(9)), None);
        assert_eq!(at(&mut r, 2000, 7, Some(9)), Some(6));
    }
}
