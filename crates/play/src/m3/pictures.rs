//! The listed pictures on their way from the lister to the window.
//!
//! Following the display, the window shows them oldest first, one a
//! refresh (one every other refresh at 120 Hz), from a queue of at most
//! `DEPTH`: a picture that comes a little after the refresh it was made
//! for is shown a refresh late, rather than its refresh repeating the
//! picture before and the next refresh dropping it for the newer one.
//! A picture is shown at most a refresh later than it could be; a third
//! drops the oldest. On the board's clock (variable refresh, exact speed,
//! another display rate) the window shows the newest, the rest dropped.

use std::collections::VecDeque;

/// Pictures the queue holds at most while following the display.
pub(super) const DEPTH: usize = 2;

/// A picture dropped from the queue hands what it carried for the ones
/// after it (the texture sheets, sent only when they changed) to the next.
pub(super) trait Carry {
    fn carry(&mut self, older: Self);
}

pub(super) struct Pictures<T> {
    queue: VecDeque<T>,
    /// Presents since the last picture was taken.
    since: u32,
    /// Pictures dropped (never shown), and those taken from a queue of
    /// two or more (shown a refresh later than they could have been).
    pub dropped: u64,
    pub queued: u64,
}

impl<T> Default for Pictures<T> {
    fn default() -> Self {
        Pictures { queue: VecDeque::new(), since: 0, dropped: 0, queued: 0 }
    }
}

impl<T: Carry> Pictures<T> {
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// The lister's newest picture; `follow`: the board model follows the
    /// display (queued), else it replaces any not yet shown.
    pub fn push(&mut self, p: T, follow: bool) {
        self.queue.push_back(p);
        self.trim(if follow { DEPTH } else { 1 });
    }

    fn trim(&mut self, keep: usize) {
        while self.queue.len() > keep.max(1) {
            let old = self.queue.pop_front().unwrap();
            self.queue.front_mut().unwrap().carry(old);
            self.dropped += 1;
        }
    }

    /// The picture for a present, None to show the one before again:
    /// following the display at `per_refresh` game frames a refresh, the
    /// oldest once that many presents have gone by since the last (or the
    /// queue is full); else the newest.
    pub fn take(&mut self, per_refresh: Option<f64>) -> Option<T> {
        self.since = self.since.saturating_add(1);
        match per_refresh {
            Some(k) => {
                let every = (1.0 / k).round().max(1.0) as u32;
                if self.queue.is_empty() || (self.since < every && self.queue.len() < DEPTH) {
                    return None;
                }
                self.queued += u64::from(self.queue.len() >= 2);
            }
            None => self.trim(1),
        }
        self.since = 0;
        self.queue.pop_front()
    }

    /// The newest, the rest dropped (the end of the run).
    pub fn newest(&mut self) -> Option<T> {
        self.trim(1);
        self.queue.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Follow, Shared};
    use super::*;
    use crate::pacing::{Presents, Shown};
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    #[derive(Debug, PartialEq)]
    struct P(u64, Option<u32>);
    impl Carry for P {
        fn carry(&mut self, older: P) {
            self.1 = self.1.or(older.1);
        }
    }

    #[test]
    fn following_shows_the_oldest_a_refresh_and_drops_only_past_the_depth() {
        let mut q = Pictures::default();
        assert_eq!(q.take(Some(1.0)), None);
        q.push(P(1, Some(7)), true);
        q.push(P(2, None), true);
        // Two waiting: the oldest, from a queue of two.
        assert_eq!(q.take(Some(1.0)), Some(P(1, Some(7))));
        assert_eq!((q.queued, q.dropped), (1, 0));
        q.push(P(3, Some(8)), true);
        q.push(P(4, None), true);
        // A third drops the oldest, its sheets kept by the next.
        assert_eq!(q.dropped, 1);
        assert_eq!(q.take(Some(1.0)), Some(P(3, Some(8))));
        assert_eq!(q.take(Some(1.0)), Some(P(4, None)));
        // At 120 Hz a picture every other present, sooner when the queue is full.
        q.push(P(5, None), true);
        assert_eq!(q.take(Some(0.5)), None);
        assert_eq!(q.take(Some(0.5)), Some(P(5, None)));
        q.push(P(6, None), true);
        q.push(P(7, None), true);
        assert_eq!(q.take(Some(0.5)), Some(P(6, None)));
        // On the clock: the newest, the rest dropped with their sheets carried.
        q.push(P(8, Some(9)), false);
        q.push(P(9, None), false);
        assert_eq!(q.take(None), Some(P(9, Some(9))));
        assert_eq!(q.dropped, 3);
    }

    /// Pseudo-random numbers in [0, 1), the same each run.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
        /// `mean` ms give or take `spread`, and with chance `p` a tail of
        /// `tail.0` to `tail.1` ms more.
        fn ms(&mut self, mean: f64, spread: f64, p: f64, tail: (f64, f64)) -> f64 {
            let mut t = mean + spread * (2.0 * self.next() - 1.0);
            if self.next() < p {
                t += tail.0 + (tail.1 - tail.0) * self.next();
            }
            t.max(0.1) / 1000.0
        }
    }

    /// How late the window's redraws start after their cue (the
    /// compositor's frame callback, or the present before): up to
    /// `jitter` ms, and with chance `late` `late_ms` more (the main
    /// thread busy with events, the menu's egui, the compositor).
    struct Redraws {
        jitter: f64,
        late: f64,
        late_ms: (f64, f64),
    }

    /// The board model's and the lister's time a picture (ms): mean,
    /// give or take, chance of a tail, the tail.
    type Times = (f64, f64, f64, (f64, f64));

    /// How the window paces and shows.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Design {
        /// As before: each redraw held for the compositor's frame
        /// callback (`pre_present_notify`), nothing queued ahead; the
        /// newest picture shown, a single slot.
        Before,
        /// The surface paces the redraws (a present queued ahead, frame
        /// latency 2, as the Model 2 player's) and the pictures queue.
        Queue,
        /// And each redraw waits up to a refresh for its own picture
        /// before it presents (not taken: see the test).
        Wait,
    }

    #[derive(Debug, Default)]
    struct Outcome {
        /// What `--stats` counts (`pacing::Presents`, from when the
        /// presents are made), with the pictures never presented.
        counted: Shown,
        lost: u64,
        /// On the screen (presents shown in order, a refresh each at the
        /// soonest, as Fifo does): the refreshes that showed no new
        /// picture.
        repeats: u64,
        /// Refreshes from a picture's being due to its being on the
        /// screen, on average.
        latency: f64,
    }

    /// The Model 3 player's pipeline, event by event: the window's redraws
    /// count refreshes (`Follow::tick`, the player's own), the board model
    /// runs the frames due one after another, each picture's scene goes to
    /// the lister through a slot that replaces, and its list to the window
    /// through `Pictures`. A present goes on the screen at the first vblank
    /// after it is made and after the present before's (Fifo); the
    /// window's next redraw starts on its cue (`Design`), a texture coming
    /// once the image two presents back is off the screen.
    fn run(hz: f64, secs: f64, redraws: &Redraws, board: Times, list: Times, design: Design) -> Outcome {
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        let shared = Shared::default();
        shared.per_refresh.store(1f64.to_bits(), Ordering::Relaxed);
        let mut follow = Follow::default();
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let vblank = |v: u64| v as f64 / hz;
        const DRAW: f64 = 0.0015;
        let (mut presents, mut pics) = (Presents::default(), Pictures::<P>::default());
        let fifo = design != Design::Before;
        // The board model's frame and the lister's picture under way (when
        // they end, and when the frame was due), the scene slot.
        let (mut boarding, mut listing, mut scene) = (None::<(f64, f64)>, None::<(f64, f64)>, None::<f64>);
        let (mut lost_scenes, mut made) = (0u64, 0u64);
        let mut dues = std::collections::HashMap::new();
        // The next redraw's start; a redraw waiting for its picture (until
        // when); the vblank the last present went on.
        let mut redraw = Some(vblank(1));
        let mut waiting = None::<f64>;
        let mut shown = 0u64;
        let (mut first, mut new_shown, mut latency) = (None::<u64>, 0u64, 0.0);
        let end = secs;
        loop {
            let next = [boarding.map(|b| b.0), listing.map(|l| l.0), redraw, waiting]
                .into_iter()
                .flatten()
                .fold(f64::INFINITY, f64::min);
            if next > end {
                break;
            }
            let t = next;
            if boarding.is_some_and(|b| b.0 == t) {
                let due = boarding.take().unwrap().1;
                lost_scenes += u64::from(scene.replace(due).is_some());
            } else if listing.is_some_and(|l| l.0 == t) {
                let due = listing.take().unwrap().1;
                made += 1;
                dues.insert(made, due);
                pics.push(P(made, None), fifo);
            } else if redraw == Some(t) {
                // The texture has come: a refresh counted.
                redraw = None;
                follow.tick(&shared, at(t), hz, 1.0);
                waiting = Some(if design == Design::Wait { t + 1.0 / hz } else { t });
            }
            if listing.is_none() {
                if let Some(due) = scene.take() {
                    listing = Some((t + rng.ms(list.0, list.1, list.2, list.3), due));
                }
            }
            if boarding.is_none() {
                let mut ticks = shared.ticks.lock().unwrap();
                if ticks.owed > 0 {
                    ticks.owed -= 1;
                    let due = ticks.at.map_or(t, |a| a.duration_since(t0).as_secs_f64());
                    boarding = Some((t + rng.ms(board.0, board.1, board.2, board.3), due));
                }
            }
            // A redraw presents once its picture is listed, or its wait is up.
            let drained = boarding.is_none() && listing.is_none() && scene.is_none();
            if waiting.is_some_and(|w| drained || w <= t) {
                waiting = None;
                let p = pics.take(fifo.then_some(1.0));
                let made_at = t + DRAW;
                presents.present(at(made_at), hz, p.is_some());
                let v = ((made_at * hz).floor() as u64 + 1).max(shown + 1);
                first.get_or_insert(v);
                if let Some(P(id, _)) = p {
                    new_shown += 1;
                    latency += v as f64 - dues[&id] * hz;
                }
                let shown_before = std::mem::replace(&mut shown, v);
                let mut late = redraws.jitter * rng.next();
                if rng.next() < redraws.late {
                    late += redraws.late_ms.0 + (redraws.late_ms.1 - redraws.late_ms.0) * rng.next();
                }
                redraw = Some(match design {
                    // The frame callback: once this present is on the screen.
                    Design::Before => vblank(v) + 0.0005 + late / 1000.0,
                    // The surface's texture: once the image two presents
                    // back is off the screen (frame latency 2).
                    _ => (made_at + 0.0002 + late / 1000.0).max(vblank(shown_before) + 0.0003),
                });
            }
        }
        let refreshes = first.map_or(0, |f| shown - f + 1);
        Outcome {
            counted: presents.total,
            lost: lost_scenes + pics.dropped,
            repeats: refreshes.saturating_sub(new_shown),
            latency: latency / new_shown.max(1) as f64,
        }
    }

    /// The board model's time and the lister's as the Daytona 2 run had
    /// them (6.4 and 4.1 ms a picture on average, a few frames over a
    /// refresh), and with no tails.
    const BOARD: Times = (6.4, 2.0, 0.04, (4.0, 12.0));
    const LIST: Times = (4.1, 1.0, 0.02, (3.0, 10.0));
    const STEADY: (Times, Times) = ((6.4, 0.5, 0.0, (0.0, 0.0)), (4.1, 0.3, 0.0, (0.0, 0.0)));

    #[test]
    fn late_pictures_and_late_redraws_repeat_and_drop_and_the_queue_does_not() {
        let hz = 59.95;
        let on_time = Redraws { jitter: 1.0, late: 0.0, late_ms: (0.0, 0.0) };
        // Redraws a few ms late now and then, a few by more than a refresh.
        let late = Redraws { jitter: 1.0, late: 0.1, late_ms: (4.0, 22.0) };
        let cases = [
            ("steady", &on_time, STEADY.0, STEADY.1),
            ("late pictures (B)", &on_time, BOARD, LIST),
            ("late redraws (A)", &late, STEADY.0, STEADY.1),
            ("both", &late, BOARD, LIST),
        ];
        for (name, redraws, board, list) in cases {
            let [before, queue, wait] =
                [Design::Before, Design::Queue, Design::Wait].map(|d| run(hz, 600.0, redraws, board, list, d));
            for (d, o) in [("before", &before), ("queue", &queue), ("wait", &wait)] {
                eprintln!(
                    "{name:18} {d:6}: screen {:4} repeated, {:4} lost; counted {:4} repeated, {:4} dropped; \
                     {:.2} refreshes to the screen",
                    o.repeats,
                    o.lost,
                    o.counted.repeats,
                    o.counted.drops + o.lost,
                    o.latency
                );
            }
            // Now (`Queue`): next to nothing seen twice or lost, a refresh
            // later than before, and a second refresh once a picture has
            // come late (until a frame without one).
            assert!(queue.repeats <= 10 && queue.lost <= 5, "{name}: {queue:?}");
            if name == "steady" {
                assert!(before.repeats <= 3 && before.lost == 0, "{name}: {before:?}");
                assert!(queue.latency < before.latency + 1.1, "{name}: {queue:?} against {before:?}");
            } else {
                assert!(before.repeats > 100 && before.lost > 100, "{name}: {before:?}");
                assert!(queue.latency < before.latency + 2.1, "{name}: {queue:?} against {before:?}");
            }
            // Waiting in each redraw for its own picture keeps the latency
            // but spends the present queued ahead on it: late redraws then
            // miss their refreshes again.
            if name == "late redraws (A)" {
                assert!(wait.lost > 100, "{name}: {wait:?}");
            }
        }
    }
}
