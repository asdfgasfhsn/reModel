//! The clock the session, the lobby and the driver read: the system's in a real game, a
//! made-up one in the simulator ([`crate::sim`]), so a test runs minutes of a session in a
//! fraction of a second and the same way every time.
//!
//! Times are `Instant`s either way: a simulated clock counts from an `Instant` taken when it is
//! made, so every duration the code works out is exactly the simulated one.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Where "now" comes from.
pub trait Clock: Send + Sync {
    fn now(&self) -> Instant;
}

/// A clock shared by everything of one machine (and in the simulator, of every machine).
pub type SharedClock = Arc<dyn Clock>;

/// The system's monotonic clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// The system clock, shared.
pub fn system() -> SharedClock {
    Arc::new(SystemClock)
}

/// A clock that moves only when told to ([`SimClock::set`]).
#[derive(Debug)]
pub struct SimClock {
    base: Instant,
    ns: AtomicU64,
}

impl SimClock {
    pub fn new() -> Arc<SimClock> {
        Arc::new(SimClock { base: Instant::now(), ns: AtomicU64::new(0) })
    }

    /// The time since the clock was made.
    pub fn elapsed(&self) -> Duration {
        Duration::from_nanos(self.ns.load(Ordering::Relaxed))
    }

    /// Move to `t` since the clock was made (never back).
    pub fn set(&self, t: Duration) {
        self.ns.fetch_max(t.as_nanos() as u64, Ordering::Relaxed);
    }

    /// The `Instant` of `t` since the clock was made.
    pub fn at(&self, t: Duration) -> Instant {
        self.base + t
    }

    /// The time since the clock was made of `i`.
    pub fn since_start(&self, i: Instant) -> Duration {
        i.saturating_duration_since(self.base)
    }
}

impl Clock for SimClock {
    fn now(&self) -> Instant {
        self.base + self.elapsed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sim_clock_moves_only_forward_and_only_when_told() {
        let c = SimClock::new();
        let t0 = c.now();
        assert_eq!(c.now(), t0);
        c.set(Duration::from_millis(5));
        assert_eq!(c.now() - t0, Duration::from_millis(5));
        c.set(Duration::from_millis(2));
        assert_eq!(c.elapsed(), Duration::from_millis(5), "never back");
    }
}
