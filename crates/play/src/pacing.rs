//! A cheap running record of how a session paced, for Report a problem
//! (`pacing.txt`) when `--perf-log` was not on: two fixed-size histograms
//! (the time between redraws, and the host's emulation time per game
//! frame), a few counters, and how long the session has run. Nothing here
//! grows with the session; the percentiles are read off the buckets, so
//! they are right to a bucket's width (a quarter of a millisecond).

use std::time::{Duration, Instant};

/// Bucket width in milliseconds, and the buckets: up to 64 ms; anything
/// longer counts in the last bucket and in `worst`.
const STEP_MS: f64 = 0.25;
const BUCKETS: usize = 256;

#[derive(Clone)]
pub struct Hist {
    n: [u32; BUCKETS],
    count: u64,
    worst: f64,
}

impl Default for Hist {
    fn default() -> Self {
        Hist { n: [0; BUCKETS], count: 0, worst: 0.0 }
    }
}

impl Hist {
    pub fn add(&mut self, ms: f64) {
        let i = ((ms / STEP_MS) as usize).min(BUCKETS - 1);
        self.n[i] = self.n[i].saturating_add(1);
        self.count += 1;
        self.worst = self.worst.max(ms);
    }

    /// The `p`th percentile (0 to 1), in milliseconds: the middle of the
    /// bucket it falls in; None for an empty histogram.
    pub fn percentile(&self, p: f64) -> Option<f64> {
        if self.count == 0 {
            return None;
        }
        let want = ((self.count as f64 * p).ceil() as u64).clamp(1, self.count);
        let mut seen = 0u64;
        for (i, &c) in self.n.iter().enumerate() {
            seen += c as u64;
            if seen >= want {
                // The last bucket is open-ended: say the worst there.
                return Some(if i == BUCKETS - 1 { self.worst } else { (i as f64 + 0.5) * STEP_MS });
            }
        }
        Some(self.worst)
    }

    fn line(&self, name: &str) -> String {
        match (self.percentile(0.5), self.percentile(0.95), self.percentile(0.99)) {
            (Some(m), Some(a), Some(b)) => format!(
                "{name:<13}median {m:.2}, p95 {a:.2}, p99 {b:.2}, worst {:.1} (ms, over {} samples)",
                self.worst, self.count
            ),
            _ => format!("{name:<13}no samples yet"),
        }
    }
}

/// One game session's pacing.
pub struct Pacing {
    started: Instant,
    last: Option<Instant>,
    paused_since: Option<Instant>,
    paused: Duration,
    /// Time between one redraw and the next (not across a pause).
    pub interval: Hist,
    /// Emulation time per game frame, a redraw's time shared among its frames.
    pub emulate: Hist,
    frames: u64,
    /// Frames emulated in more than the game's frame period.
    slow: u64,
    /// Redraws that came more than 25 and more than 50 ms after the last.
    over_25: u64,
    over_50: u64,
}

impl Pacing {
    pub fn new(now: Instant) -> Pacing {
        Pacing {
            started: now,
            last: None,
            paused_since: None,
            paused: Duration::ZERO,
            interval: Hist::default(),
            emulate: Hist::default(),
            frames: 0,
            slow: 0,
            over_25: 0,
            over_50: 0,
        }
    }

    /// The game is paused (a menu, photo mode, the launcher): the gap to
    /// the next redraw is not a stall.
    pub fn pause(&mut self, now: Instant) {
        self.last = None;
        self.paused_since.get_or_insert(now);
    }

    /// A redraw that ran `ran` frames, `emulate` of host time in all;
    /// `period_ms` is the game's frame period (the budget).
    pub fn redraw(&mut self, now: Instant, ran: u32, emulate: Duration, period_ms: f64) {
        if let Some(p) = self.paused_since.take() {
            self.paused += now.saturating_duration_since(p);
        }
        // Every redraw counts for the interval, one that ran no frame too: a
        // display faster than the game (60 Hz against 57.5) has such redraws
        // by design, and timing only those that ran frames would count each
        // as a 33 ms stall.
        if let Some(l) = self.last {
            let ms = now.saturating_duration_since(l).as_secs_f64() * 1000.0;
            self.interval.add(ms);
            self.over_25 += (ms > 25.0) as u64;
            self.over_50 += (ms > 50.0) as u64;
        }
        self.last = Some(now);
        if ran == 0 {
            return;
        }
        let per = emulate.as_secs_f64() * 1000.0 / ran as f64;
        for _ in 0..ran {
            self.emulate.add(per);
        }
        self.frames += ran as u64;
        if per > period_ms {
            self.slow += ran as u64;
        }
    }

    /// The summary, the text of `pacing.txt`. `underruns`: the audio's.
    pub fn text(&self, now: Instant, underruns: Option<u64>) -> String {
        let mut paused = self.paused;
        if let Some(p) = self.paused_since {
            paused += now.saturating_duration_since(p);
        }
        let total = now.saturating_duration_since(self.started);
        let mut s = String::new();
        s.push_str(&format!(
            "Session      {} since the game started, {} of it paused (menus, photo mode)\n",
            clock(total),
            clock(paused)
        ));
        s.push_str(&format!("Frames       {} emulated\n", self.frames));
        s.push_str(&format!("{}\n", self.interval.line("Redraws")));
        s.push_str(&format!("{}\n", self.emulate.line("Emulation")));
        s.push_str(&format!("Slow frames  {} emulated slower than the game's frame period\n", self.slow));
        s.push_str(&format!("Late redraws {} over 25 ms after the last, {} over 50 ms\n", self.over_25, self.over_50));
        s.push_str(&match underruns {
            Some(n) => format!("Audio        {n} underruns (the audio ran dry)\n"),
            None => "Audio        no sound in this session\n".to_string(),
        });
        s.push_str(
            "\nA running record kept without --perf-log: Redraws is the time between redraws, Emulation the\n\
             host's time per game frame. Percentiles are read from quarter-millisecond buckets.\n",
        );
        s
    }
}

fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{} h {:02} min {:02} s", s / 3600, s % 3600 / 60, s % 60)
    } else if s >= 60 {
        format!("{} min {:02} s", s / 60, s % 60)
    } else {
        format!("{s} s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_come_off_the_buckets() {
        let mut h = Hist::default();
        assert_eq!(h.percentile(0.5), None);
        for _ in 0..98 {
            h.add(16.6);
        }
        h.add(40.0);
        h.add(300.0);
        let m = h.percentile(0.5).unwrap();
        assert!((m - 16.6).abs() < 0.25, "{m}");
        assert!((h.percentile(0.99).unwrap() - 40.1).abs() < 0.3);
        // The longest is the exact worst, not a bucket.
        assert_eq!(h.percentile(1.0), Some(300.0));
        assert_eq!(h.count, 100);
    }

    #[test]
    fn a_session_is_summarised_and_a_pause_is_not_a_stall() {
        let t0 = Instant::now();
        let mut p = Pacing::new(t0);
        let ms = Duration::from_millis;
        p.redraw(t0 + ms(10), 1, ms(5), 17.4);
        p.redraw(t0 + ms(27), 1, ms(5), 17.4);
        p.redraw(t0 + ms(44), 2, ms(40), 17.4);
        // A pause of ten seconds, then the first redraw after it.
        p.pause(t0 + ms(50));
        p.redraw(t0 + ms(10_050), 1, ms(5), 17.4);
        p.redraw(t0 + ms(10_067), 1, ms(5), 17.4);
        assert_eq!(p.interval.count, 3, "no interval across the pause, nor for the first redraw");
        assert_eq!(p.over_50, 0);
        let t = p.text(t0 + ms(10_100), Some(2));
        assert!(t.contains("Frames       6 emulated"), "{t}");
        assert!(t.contains("Slow frames  2 "), "{t}");
        assert!(t.contains("10 s of it paused"), "{t}");
        assert!(t.contains("Audio        2 underruns"), "{t}");
        assert!(t.contains("median 17.1"), "{t}");
        assert!(p.text(t0, None).contains("no sound"));
    }

    #[test]
    fn a_redraw_that_runs_no_frame_is_not_a_stall() {
        // A 60 Hz display under a 57.5 Hz game: now and then a redraw runs nothing.
        let t0 = Instant::now();
        let mut p = Pacing::new(t0);
        let ms = Duration::from_micros;
        for i in 0..48u64 {
            p.redraw(t0 + ms(i * 16_667), if i % 24 == 23 { 0 } else { 1 }, ms(4_000), 17.4);
        }
        assert_eq!((p.interval.count, p.over_25, p.frames), (47, 0, 46));
    }
}
