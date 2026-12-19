//! Test-only network faults: what a datagram's journey does to it, modelled on
//! a home Wi-Fi link (added delay and jitter, independent and bursty loss,
//! duplication, reordering, stalls where nothing arrives and then everything
//! does), with conditions that can change over a run and named presets.
//!
//! Everything is a function of the seed and the sequence of sends and their
//! times (a virtual clock in milliseconds that [`Shaper::shape`] is given), so
//! a test can replay it exactly.
//!
//! Syntax (`REMODEL_NET_FAULTS`, `remodel link-net --faults`): comma-separated
//! `key=value` items and preset names, e.g. `wifi-busy,seed=3,loss=2`.
//!
//! | key | meaning |
//! |---|---|
//! | `latency=MS`, `jitter=MS` | added one-way delay, plus up to this much more, random |
//! | `loss=PCT` | independent loss |
//! | `dup=PCT` | a datagram is sent twice |
//! | `burst=PCT` | chance per datagram of entering the bad state |
//! | `burstlen=N` | mean datagrams spent in it (default 5) |
//! | `burstloss=PCT` | loss while in it (default 80) |
//! | `reorder=PCT` | chance a datagram is held back `reordms` (default 10 ms) more |
//! | `stall=MS` | a stall: nothing is delivered for about this long, then all of it at once |
//! | `stallevery=S` | mean seconds between stalls (default 10 when `stall` is set) |
//! | `seed=N` | the random seed |
//! | `cycle=1` | with phases: start again after the last one |
//!
//! Phases: `;`-separated segments. The first (before any `;`) is the base:
//! the seed, the cycle flag and the conditions every phase starts from. Each
//! later segment is `SECONDS:ITEMS`: those conditions for that long, from the
//! base (or from nothing, if the segment names a preset). `clean` is a
//! preset with no faults. After the last phase its conditions stay, unless
//! `cycle=1`. E.g. `seed=3,cycle=1;20:clean;15:wifi-bad`.

use std::collections::VecDeque;

/// Faults applied to every datagram sent (not to what is received).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Faults {
    /// Added one-way delay and up to this much more, random, in milliseconds.
    pub latency_ms: f32,
    pub jitter_ms: f32,
    /// Percent of datagrams dropped / sent twice.
    pub loss_pct: f32,
    pub dup_pct: f32,
    pub seed: u64,
    /// Burst loss (a good and a bad state): the chance per datagram of
    /// entering the bad state (percent), the mean datagrams spent in it
    /// (0: 5) and the loss in it (percent; 0: 80).
    pub burst_pct: f32,
    pub burst_len: f32,
    pub burst_loss_pct: f32,
    /// Reordering: the chance a datagram is held back by `reorder_ms` more (0: 10).
    pub reorder_pct: f32,
    pub reorder_ms: f32,
    /// Stalls: about this long each (ms), about this many seconds apart (0: 10).
    pub stall_ms: f32,
    pub stall_every_s: f32,
    /// Conditions that change: each lasts this many seconds; the fields above (but the
    /// seed) are replaced while it does. Empty: the fields above all the time.
    pub phases: Vec<(f32, Faults)>,
    /// Start the phases again after the last.
    pub cycle: bool,
    /// A test of desync detection: flip a bit of the record received for this frame (0: none).
    pub corrupt_frame: u64,
    /// A test of the leave agreement: this host's own records from this frame on are not
    /// sent to the given host (it holds fewer of them than the others do).
    pub starve: Option<(usize, u64)>,
}

impl Faults {
    /// Whether datagrams are touched at all.
    pub fn any(&self) -> bool {
        self.shapes() || self.phases.iter().any(|(_, p)| p.shapes())
    }

    fn shapes(&self) -> bool {
        self.latency_ms > 0.0
            || self.jitter_ms > 0.0
            || self.loss_pct > 0.0
            || self.dup_pct > 0.0
            || self.burst_pct > 0.0
            || self.reorder_pct > 0.0
            || self.stall_ms > 0.0
    }

    /// The long-run share of datagrams lost (percent), independent loss and bursts together.
    pub fn effective_loss_pct(&self) -> f32 {
        if self.burst_pct <= 0.0 {
            return self.loss_pct;
        }
        let len = if self.burst_len >= 1.0 { self.burst_len } else { 5.0 };
        let bl = if self.burst_loss_pct > 0.0 { self.burst_loss_pct } else { 80.0 };
        let (p, q) = (self.burst_pct / 100.0, 1.0 / len);
        let bad = p / (p + q);
        bad * bl + (1.0 - bad) * self.loss_pct
    }

    /// A line for the logs: what is in force.
    pub fn describe(&self) -> String {
        let one = |f: &Faults| {
            format!(
                "delay {}+{} ms, loss {:.1}%, dup {}%, reorder {}%, stall {} ms every {} s",
                f.latency_ms,
                f.jitter_ms,
                f.effective_loss_pct(),
                f.dup_pct,
                f.reorder_pct,
                f.stall_ms,
                if f.stall_every_s > 0.0 { f.stall_every_s } else { 10.0 }
            )
        };
        if self.phases.is_empty() {
            return format!("{}, seed {}", one(self), self.seed);
        }
        let ph: Vec<String> = self.phases.iter().map(|(s, f)| format!("{s} s: {}", one(f))).collect();
        format!("seed {}{}, phases [{}]", self.seed, if self.cycle { ", cycling" } else { "" }, ph.join("; "))
    }

    /// The conditions in force `t_ms` into the run.
    fn at(&self, t_ms: f64) -> &Faults {
        if self.phases.is_empty() {
            return self;
        }
        let total: f64 = self.phases.iter().map(|p| p.0 as f64 * 1000.0).sum();
        let mut t = t_ms;
        if self.cycle && total > 0.0 {
            t %= total;
        }
        for (secs, f) in &self.phases {
            let d = *secs as f64 * 1000.0;
            if t < d {
                return f;
            }
            t -= d;
        }
        &self.phases[self.phases.len() - 1].1
    }

    /// The named presets: a home LAN on Wi-Fi, from a good link to a poor one.
    /// The numbers are plausible, not measured (docs/play.md, "Test hooks").
    pub fn preset(name: &str) -> Option<Faults> {
        let f = |latency_ms, jitter_ms, loss_pct| Faults { latency_ms, jitter_ms, loss_pct, ..Faults::default() };
        Some(match name {
            "clean" => Faults::default(),
            "wifi-good" => f(2.0, 4.0, 0.1),
            "wifi-busy" => Faults {
                burst_pct: 0.5,
                burst_len: 4.0,
                burst_loss_pct: 60.0,
                reorder_pct: 0.5,
                reorder_ms: 8.0,
                ..f(4.0, 12.0, 0.3)
            },
            "wifi-bad" => Faults {
                dup_pct: 0.5,
                burst_pct: 1.5,
                burst_len: 8.0,
                burst_loss_pct: 80.0,
                reorder_pct: 2.0,
                reorder_ms: 20.0,
                ..f(8.0, 30.0, 1.5)
            },
            // wifi-busy with a stall of 150 ms about every 8 s (a scan, power save).
            "wifi-spiky" => Faults { stall_ms: 150.0, stall_every_s: 8.0, ..Faults::preset("wifi-busy")? },
            // Over Rev's mid-race spike as two machines on Wi-Fi measured it (0.21.0-rc6 logs: the
            // round trip 25 ms, rising to about 62 ms on average with a 95th percentile of about
            // 93 ms, in bursts): 40 s at 12.5 ms each way, then 20 s of bursts (2 s at 18.8 ms plus
            // up to 33.7 ms, 0.5 s back at 12.5 ms; over the 20 s a round trip of 62 ms on average,
            // 93 ms at the 95th percentile), and again, every minute. A whole timeline: used alone
            // (a seed may be added), not as a phase.
            "overrev-spike" => {
                let base = f(12.5, 0.0, 0.0);
                let burst = f(18.8, 33.7, 0.0);
                let mut phases = vec![(40.0, base.clone())];
                for _ in 0..8 {
                    phases.push((2.0, burst.clone()));
                    phases.push((0.5, base.clone()));
                }
                Faults { phases, cycle: true, ..base }
            }
            _ => return None,
        })
    }

    /// Parse a spec (see the module's docs); what does not parse is ignored.
    pub fn parse(spec: &str) -> Faults {
        Faults::parse_checked(spec).unwrap_or_else(|e| e.0)
    }

    /// Parse a spec, naming the first thing wrong with it (the faults hold the rest).
    pub fn parse_checked(spec: &str) -> Result<Faults, Box<(Faults, String)>> {
        let mut err = None;
        let mut segs = spec.split(';');
        let mut base = Faults::default();
        apply_items(&mut base, segs.next().unwrap_or(""), false, &mut err);
        let seed = base.seed;
        let cycle = base.cycle;
        for seg in segs {
            let (secs, items) = match seg.split_once(':') {
                Some((s, rest)) => (s.trim().trim_end_matches('s').parse::<f32>(), rest),
                None => (Err("".parse::<f32>().unwrap_err()), seg),
            };
            let Ok(secs) = secs else {
                err.get_or_insert(format!("phase '{}' wants SECONDS:ITEMS", seg.trim()));
                continue;
            };
            let mut p = Faults { phases: Vec::new(), ..base.clone() };
            if items.split(',').any(|i| Faults::preset(i.trim()).is_some()) {
                p = Faults::default();
            }
            apply_items(&mut p, items, true, &mut err);
            p.seed = seed;
            p.cycle = false;
            base.phases.push((secs.max(0.0), p));
        }
        base.seed = seed;
        base.cycle = cycle;
        match err {
            None => Ok(base),
            Some(e) => Err(Box::new((base, e))),
        }
    }
}

fn apply_items(f: &mut Faults, items: &str, in_phase: bool, err: &mut Option<String>) {
    for item in items.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let Some((k, v)) = item.split_once('=') else {
            match Faults::preset(item) {
                Some(p) => {
                    // (A preset that is a timeline of its own cycles as it says.)
                    let (seed, cycle) = (f.seed, f.cycle || p.cycle);
                    *f = Faults { corrupt_frame: f.corrupt_frame, starve: f.starve, seed, cycle, ..p };
                }
                None => {
                    err.get_or_insert(format!("unknown preset '{item}'"));
                }
            }
            continue;
        };
        let Some(n) = v.trim().parse::<f32>().ok().filter(|n| n.is_finite() && *n >= 0.0) else {
            err.get_or_insert(format!("'{item}': not a finite number of 0 or more"));
            continue;
        };
        if in_phase && matches!(k.trim(), "seed" | "cycle") {
            err.get_or_insert(format!("'{item}': the seed and cycle are set before the first ';', not in a phase"));
            continue;
        }
        match k.trim() {
            "latency" => f.latency_ms = n,
            "jitter" => f.jitter_ms = n,
            "loss" => f.loss_pct = n,
            "dup" => f.dup_pct = n,
            "burst" => f.burst_pct = n,
            "burstlen" => f.burst_len = n,
            "burstloss" => f.burst_loss_pct = n,
            "reorder" => f.reorder_pct = n,
            "reordms" => f.reorder_ms = n,
            "stall" => f.stall_ms = n,
            "stallevery" => f.stall_every_s = n,
            "seed" => f.seed = v.trim().parse::<u64>().unwrap_or(n as u64),
            "cycle" => f.cycle = n != 0.0,
            other => {
                err.get_or_insert(format!("unknown fault '{other}'"));
            }
        }
    }
}

/// Decides each datagram's fate from the faults, a seed and a clock.
pub struct Shaper {
    faults: Faults,
    rng: u64,
    /// The stall schedule has its own random stream, so it depends on the seed
    /// and the time only, not on how many datagrams were sent.
    stall_rng: u64,
    bad: bool,
    /// The stall now or next, in ms on the clock: (start, end).
    stall: Option<(f64, f64)>,
    /// Datagrams dropped.
    pub lost: u64,
}

fn next_rand(s: &mut u64) -> f32 {
    // xorshift64*
    *s ^= *s >> 12;
    *s ^= *s << 25;
    *s ^= *s >> 27;
    ((s.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32) / (1u64 << 24) as f32
}

impl Shaper {
    pub fn new(faults: Faults) -> Shaper {
        let mix = faults.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        Shaper {
            rng: mix | 1,
            stall_rng: mix.rotate_left(17) ^ 0xd6e8_feb8_6659_fd93 | 1,
            faults,
            bad: false,
            stall: None,
            lost: 0,
        }
    }

    pub fn faults(&self) -> &Faults {
        &self.faults
    }

    fn rand(&mut self) -> f32 {
        next_rand(&mut self.rng)
    }

    /// The stall covering or following `t`, made from the conditions then in force.
    fn stall_at(&mut self, c: &Faults, t: f64) -> Option<(f64, f64)> {
        if c.stall_ms <= 0.0 {
            self.stall = None;
            return None;
        }
        let every = if c.stall_every_s > 0.0 { c.stall_every_s as f64 } else { 10.0 } * 1000.0;
        let mut cur = self.stall;
        // Start the schedule at the beginning of the run, then step past stalls that are over.
        let mut from = cur.map_or(0.0, |s| s.1);
        while cur.is_none_or(|s| s.1 <= t) {
            let gap = every * (0.5 + next_rand(&mut self.stall_rng) as f64);
            let len = c.stall_ms as f64 * (0.75 + 0.5 * next_rand(&mut self.stall_rng) as f64);
            let start = from + gap;
            cur = Some((start, start + len));
            from = start + len;
        }
        self.stall = cur;
        cur
    }

    /// What happens to a datagram sent `t_ms` into the run: the delays, in
    /// milliseconds from now, at which each copy arrives (none: lost).
    pub fn shape(&mut self, t_ms: f64) -> Vec<f64> {
        let c = self.faults.at(t_ms).clone();
        // Gilbert-Elliott: a good and a bad state, each datagram a step.
        if c.burst_pct > 0.0 {
            let len = if c.burst_len >= 1.0 { c.burst_len } else { 5.0 };
            if self.bad {
                if self.rand() * 1.0 < 1.0 / len {
                    self.bad = false;
                }
            } else if self.rand() * 100.0 < c.burst_pct {
                self.bad = true;
            }
        } else {
            self.bad = false;
        }
        let loss = if self.bad {
            if c.burst_loss_pct > 0.0 {
                c.burst_loss_pct
            } else {
                80.0
            }
        } else {
            c.loss_pct
        };
        if self.rand() * 100.0 < loss {
            self.lost += 1;
            return Vec::new();
        }
        let copies = 1 + (self.rand() * 100.0 < c.dup_pct) as usize;
        let stall = self.stall_at(&c, t_ms);
        let mut out = Vec::with_capacity(copies);
        for _ in 0..copies {
            let mut ms = (c.latency_ms + self.rand() * c.jitter_ms) as f64;
            if c.reorder_pct > 0.0 && self.rand() * 100.0 < c.reorder_pct {
                ms += (if c.reorder_ms > 0.0 { c.reorder_ms } else { 10.0 } * (0.5 + self.rand())) as f64;
            }
            if let Some((s, e)) = stall {
                // Held in the stall, it comes out with the rest when the stall ends.
                if t_ms + ms >= s && t_ms + ms < e {
                    ms = e - t_ms;
                }
            }
            out.push(ms);
        }
        out
    }
}

/// Datagrams in flight, released as the clock passes their due time, in due order.
pub struct Pipe<T> {
    q: VecDeque<(f64, u64, T)>,
    n: u64,
}

impl<T> Default for Pipe<T> {
    fn default() -> Self {
        Pipe { q: VecDeque::new(), n: 0 }
    }
}

impl<T> Pipe<T> {
    pub fn push(&mut self, due_ms: f64, item: T) {
        self.n += 1;
        let at = self.q.partition_point(|(d, n, _)| (*d, *n) <= (due_ms, self.n));
        self.q.insert(at, (due_ms, self.n, item));
    }

    pub fn pop_due(&mut self, now_ms: f64) -> Option<T> {
        (self.q.front()?.0 <= now_ms).then(|| self.q.pop_front().map(|x| x.2))?
    }

    pub fn is_empty(&self) -> bool {
        self.q.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 100 datagrams a second for `secs`, through a shaper: (sent time, delays).
    fn run(f: Faults, secs: f64) -> Vec<(f64, Vec<f64>)> {
        let mut s = Shaper::new(f);
        (0..(secs * 100.0) as usize).map(|i| (i as f64 * 10.0, 0.0)).map(|(t, _)| (t, s.shape(t))).collect()
    }

    #[test]
    fn the_same_seed_gives_the_same_fate() {
        let f = Faults::parse("wifi-spiky,seed=5");
        assert_eq!(run(f.clone(), 60.0), run(f.clone(), 60.0));
        let g = Faults::parse("wifi-spiky,seed=6");
        assert_ne!(run(f, 60.0), run(g, 60.0));
    }

    #[test]
    fn independent_loss_is_near_its_percent() {
        let r = run(Faults::parse("loss=10,seed=1"), 300.0);
        let lost = r.iter().filter(|(_, d)| d.is_empty()).count() as f64 / r.len() as f64;
        assert!((lost - 0.10).abs() < 0.01, "{lost}");
    }

    #[test]
    fn burst_loss_comes_in_runs_of_about_the_length() {
        // Enter 2% a datagram, stay 10 on average, 100% loss in it.
        let r = run(Faults::parse("burst=2,burstlen=10,burstloss=100,seed=3"), 600.0);
        let mut runs = Vec::new();
        let mut cur = 0;
        for (_, d) in &r {
            if d.is_empty() {
                cur += 1;
            } else if cur > 0 {
                runs.push(cur);
                cur = 0;
            }
        }
        let mean = runs.iter().sum::<u32>() as f64 / runs.len() as f64;
        assert!((mean - 10.0).abs() < 1.5, "mean run {mean} over {} runs", runs.len());
        // The long-run share in the bad state: p / (p + 1/len) = 0.02 / (0.02 + 0.1).
        let lost = r.iter().filter(|(_, d)| d.is_empty()).count() as f64 / r.len() as f64;
        assert!((lost - 1.0 / 6.0).abs() < 0.02, "{lost}");
        // Independent loss at the same rate has short runs.
        let ind = run(Faults::parse("loss=16.7,seed=3"), 600.0);
        let mut longest = 0;
        let mut cur = 0;
        for (_, d) in &ind {
            cur = if d.is_empty() { cur + 1 } else { 0 };
            longest = longest.max(cur);
        }
        assert!(longest < 12, "{longest}");
    }

    #[test]
    fn reordering_delivers_some_datagrams_after_the_next() {
        let r = run(Faults::parse("latency=5,reorder=20,reordms=30,seed=2"), 60.0);
        let arrivals: Vec<f64> = r.iter().map(|(t, d)| t + d[0]).collect();
        let swapped = arrivals.windows(2).filter(|w| w[1] < w[0]).count();
        let held = r.iter().filter(|(_, d)| d[0] > 15.0).count();
        assert!(swapped > 0 && held > 0, "{swapped} {held}");
        let share = held as f64 / r.len() as f64;
        assert!((share - 0.20).abs() < 0.03, "{share}");
        // None without it.
        let r = run(Faults::parse("latency=5,seed=2"), 60.0);
        assert!(r.windows(2).all(|w| w[0].0 + w[0].1[0] <= w[1].0 + w[1].1[0]));
    }

    #[test]
    fn a_stall_holds_everything_and_releases_it_at_once() {
        let r = run(Faults::parse("latency=1,stall=500,stallevery=5,seed=4"), 60.0);
        let arrivals: Vec<f64> = r.iter().map(|(t, d)| t + d[0]).collect();
        // Gaps: a run of equal arrival times is a stall's release.
        let mut stalls = 0;
        let mut i = 0;
        while i < arrivals.len() {
            let j = arrivals[i..].iter().take_while(|a| (**a - arrivals[i]).abs() < 1e-6).count();
            if j >= 20 {
                stalls += 1;
                // Everything sent during the stall came out together, at its end.
                assert!(r[i].0 + 1.0 <= arrivals[i] - 300.0, "first held datagram waited");
            }
            i += j;
        }
        assert!((6..=20).contains(&stalls), "{stalls} stalls in 60 s at one every 5");
        // Nothing is lost and nothing arrives early.
        assert!(r.iter().all(|(_, d)| d.len() == 1 && d[0] >= 1.0));
        // Arrival order is the send order.
        assert!(arrivals.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn phases_switch_conditions_and_cycle() {
        let f = Faults::parse("seed=1;2:clean;2:loss=100;2:latency=40");
        let at = |t: f64| f.at(t).clone();
        assert!(!at(1000.0).any());
        assert_eq!(at(3000.0).loss_pct, 100.0);
        assert_eq!(at(5000.0).latency_ms, 40.0);
        assert_eq!(at(60_000.0).latency_ms, 40.0, "the last phase stays");
        let r = run(f, 6.0);
        assert!(r[..200].iter().all(|(_, d)| d == &[0.0]));
        assert!(r[200..400].iter().all(|(_, d)| d.is_empty()));
        assert!(r[400..].iter().all(|(_, d)| d == &[40.0]));
        let c = Faults::parse("seed=1,cycle=1;2:clean;2:loss=100");
        assert_eq!(c.at(5000.0).loss_pct, 0.0);
        assert_eq!(c.at(7000.0).loss_pct, 100.0);
        // A phase starts from the base unless it names a preset.
        let p = Faults::parse("latency=7;1:loss=2;1:wifi-good");
        assert_eq!((p.at(0.0).latency_ms, p.at(0.0).loss_pct), (7.0, 2.0));
        assert_eq!(p.at(1500.0).latency_ms, 2.0);
    }

    #[test]
    fn presets_parse_and_options_override_them() {
        for n in ["clean", "wifi-good", "wifi-busy", "wifi-bad", "wifi-spiky", "overrev-spike"] {
            assert!(Faults::parse_checked(n).is_ok(), "{n}");
        }
        assert!(!Faults::parse("clean").any());
        let b = Faults::parse("wifi-busy,seed=3");
        assert_eq!(b.seed, 3);
        assert_eq!(b, Faults { seed: 3, ..Faults::preset("wifi-busy").unwrap() });
        let o = Faults::parse("wifi-busy,loss=2,jitter=1,seed=3");
        assert_eq!((o.loss_pct, o.jitter_ms, o.latency_ms), (2.0, 1.0, 4.0));
        // Order: an option before a preset is replaced by it, the seed is kept.
        assert_eq!(Faults::parse("seed=9,wifi-bad").seed, 9);
        assert!(Faults::parse("wifi-spiky").stall_ms > 0.0);
        let (partial, e) = *Faults::parse_checked("loss=1,wifi-nope,bogus=1").unwrap_err();
        assert!(e.contains("wifi-nope") && partial.loss_pct == 1.0, "{e}");
        for bad in ["loss=nan", "latency=inf", "loss=-1", "seed=3;2:seed=4", "seed=3;2:cycle=1,loss=1"] {
            assert!(Faults::parse_checked(bad).is_err(), "{bad}");
        }
        assert!(Faults::parse_checked("wifi-bad;2:loss=1").is_ok());
        let e = |n: &str| Faults::preset(n).unwrap().effective_loss_pct();
        assert!(
            (e("wifi-busy") - 1.47).abs() < 0.05 && (e("wifi-bad") - 9.9).abs() < 0.1,
            "{} {}",
            e("wifi-busy"),
            e("wifi-bad")
        );
        let f = Faults::parse("latency=5, jitter=10,loss=1,seed=7,bogus=1");
        assert_eq!((f.latency_ms, f.jitter_ms, f.loss_pct, f.seed), (5.0, 10.0, 1.0, 7));
        assert!(!Faults::parse("").any());
    }

    #[test]
    fn the_over_rev_spike_has_the_measured_round_trips() {
        let f = Faults::parse("overrev-spike,seed=4");
        assert!(Faults::parse_checked("overrev-spike").is_ok());
        assert!(f.cycle && f.seed == 4);
        // Round trips: one datagram each way, sent at the same moment, through two shapers.
        let rtts = |from: f64, to: f64| {
            let (mut a, mut b) = (Shaper::new(f.clone()), Shaper::new(Faults { seed: 5, ..f.clone() }));
            let mut v: Vec<f64> = Vec::new();
            let mut t = from;
            while t < to {
                v.push(a.shape(t)[0] + b.shape(t)[0]);
                t += 5.0;
            }
            v.sort_by(f64::total_cmp);
            v
        };
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let p95 = |v: &[f64]| v[v.len() * 95 / 100];
        // Calm for 40 s (25 ms), then the spike's 20 s (about 62 ms, 93 at the 95th percentile),
        // then calm again, every minute.
        let calm = rtts(0.0, 40_000.0);
        assert!((mean(&calm) - 25.0).abs() < 0.01 && (p95(&calm) - 25.0).abs() < 0.01);
        let spike = rtts(40_000.0, 60_000.0);
        assert!((mean(&spike) - 62.0).abs() < 2.0, "mean {}", mean(&spike));
        assert!((p95(&spike) - 93.0).abs() < 3.0, "95th percentile {}", p95(&spike));
        let again = rtts(100_000.0, 120_000.0);
        assert!((mean(&again) - 62.0).abs() < 2.0, "the next minute's: {}", mean(&again));
        assert!((mean(&rtts(60_000.0, 100_000.0)) - 25.0).abs() < 0.01);
    }

    #[test]
    fn the_pipe_releases_in_due_order() {
        let mut p = Pipe::default();
        p.push(5.0, 'b');
        p.push(2.0, 'a');
        p.push(5.0, 'c');
        assert_eq!(p.pop_due(1.0), None);
        assert_eq!(p.pop_due(5.0), Some('a'));
        assert_eq!((p.pop_due(5.0), p.pop_due(5.0), p.pop_due(5.0)), (Some('b'), Some('c'), None));
        assert!(p.is_empty());
    }
}
