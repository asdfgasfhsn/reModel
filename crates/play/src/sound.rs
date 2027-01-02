//! The sound boards on their own thread, playing through the system's audio
//! API (cpal). The game sends commands in order over one channel, so a save
//! request sees the boards exactly as the machine is when it's made.
//!
//! One [`Sound`] for both boards: the Model 2 player drives it from its
//! redraws, the Model 3 player from its board model's thread (`m3`); the
//! sound thread, the audio device, its queue ([`Queue`], [`output`]), the
//! rate control that keeps the queue fed at the game's pace ([`Rate`]),
//! pausing, levels and save states are the same code. Only the boards'
//! own emulation differs, behind [`Board`].

use crate::watch;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};

/// Audio the queue should hold (seconds) while the game's frames come
/// steadily; output starts once it does.
pub const AUDIO_TARGET: f64 = 0.05;
/// The most it grows to when frames come unevenly (seconds), and how much
/// longer than the longest recent gap between redraws it holds, so a
/// frame that takes two or three refreshes drains the queue without
/// emptying it, and without the pitch bending to match.
const AUDIO_TARGET_MAX: f64 = 0.15;
const GAP_HEADROOM: f64 = 1.25;
/// The target the queue starts at (seconds): the first seconds of a game
/// stall the redraws (code and shaders warming up) before the gaps have been
/// seen; it settles to the gaps' own target within a second or two.
const AUDIO_TARGET_START: f64 = 0.1;
/// Seconds the longest recent gap is remembered for.
const GAP_MEMORY: f64 = 8.0;
/// A gap between redraws longer than this (seconds) is a hitch, not a
/// slow game.
const STALL: f64 = 0.1;
/// Seconds the target takes to follow it.
const TARGET_TAU: f64 = 0.5;
/// A network game: the audio's pace ignores a hold shorter than this many
/// frames (about 100 ms) for the other machines' records. Another player's
/// Wi-Fi hiccup is a pause in the game, not a slow game: the queue covers it
/// as far as it is deep (`net_floor`: a hold of `NET_FLOOR_HOLD_FRAMES` frames
/// at its low point; a longer one can run it dry once, and then `Aim` deepens
/// it), where following it as `Pace` follows a slow geometrizer would bend the
/// pitch down at every cluster of them. A hold that
/// lasts longer is followed, but the pitch goes no lower than
/// `NET_PITCH_CAP_CENTS`; a game that is steadily behind with nothing held
/// (a slow computer or peer: `NetFeed::steady`) is followed as in a
/// single-player game, without the cap.
pub const NET_SHORT_HOLD_FRAMES: f64 = 6.0;

/// A network game's sound queue floor (`net_floor`): at its low point (just
/// after the device's pull, just before the next frame's audio) the queue
/// still holds a hold of `NET_FLOOR_HOLD_FRAMES` frames, with `NET_MARGIN`
/// seconds to spare. These two set the margin against running dry: the rate
/// control holds the low point at the floor less the pull and a frame
/// (`Aim::level`), so the pull cancels out and the low point is these two
/// whatever pull the device is measured at (in the model, a pull read as one
/// callback gave the same low point and no more underruns). The pull sets
/// only the floor and target reported, and the queue's depth above the low point.
pub const NET_FLOOR_HOLD_FRAMES: f64 = 3.0;
pub const NET_MARGIN: f64 = 0.010;

/// A network game's floor (seconds) for a device that pulls `burst` seconds
/// at once: the queue's peak, just after a frame's audio went in, is its low
/// point plus that pull plus that frame, and the low point must hold
/// `NET_FLOOR_HOLD_FRAMES` frames and `NET_MARGIN` (about 100 ms with a
/// device that pulls 21 ms at once). Never above `AUDIO_TARGET_MAX`.
pub fn net_floor(burst: f64) -> f64 {
    (burst + (1.0 + NET_FLOOR_HOLD_FRAMES) / model2::pacing::FPS + NET_MARGIN).min(AUDIO_TARGET_MAX)
}

/// A spike on the link (`Aim::net_tick`): more than `SPIKE_SHARE` of the
/// boundaries of the last second held (at least `SPIKE_BOUNDARIES` of them
/// passed), a hold longer than the floor covers (over `NET_FLOOR_HOLD_FRAMES`
/// frames) or an underrun. While one lasts the queue's aim is
/// `AUDIO_TARGET_MAX`, so the holds after the first drain a deeper queue and
/// a stretch of trouble runs it dry and re-primes it fewer times (a hold's
/// audio is gone for good, and the trim gives back only 3% between holds); it
/// goes back to the floor `SPIKE_CALM` seconds after the last.
pub const SPIKE_SHARE: f64 = 0.03;
pub const SPIKE_BOUNDARIES: u64 = 20;
pub const SPIKE_CALM: f64 = 10.0;
/// Seconds at the start of a session in which no spike is counted: the
/// game start has the machines wait for each other and the audio device
/// start up (the network panel also holds its verdict for the first 10 s).
pub const NET_STARTUP: f64 = 10.0;

/// The output device's pull (`Device`): a callback that starts less than
/// `BURST_JOIN` seconds after the one before, and less than half the one
/// before's own length, is part of the same pull (PipeWire and CoreAudio ask
/// for two or more buffers back to back). The second rule keeps a device
/// whose own callbacks come every 2 ms or less (PipeWire or JACK at a
/// 64-frame quantum, 1.3 ms at 48 kHz) from joining each callback to the one
/// before for ever. The first `BURST_GRACE` seconds of callbacks are a stream
/// starting (a device fills its own buffer at once): their pulls are taken as
/// single callbacks and forgotten after, so for that second the pull, and a
/// network game's floor with it, can read as high as the device's first fill
/// (up to `AUDIO_TARGET_MAX`), which only deepens the start. The largest pull
/// is kept, and forgotten over `BURST_MEMORY` seconds: a device that keeps
/// pulling the same keeps it as it is; a one-off (the callback thread held
/// up, then caught up) fades.
pub const BURST_JOIN: f64 = 0.002;
pub const BURST_GRACE: f64 = 1.0;
pub const BURST_MEMORY: f64 = 60.0;
/// A network game's floor is logged when it rises by a millisecond or more,
/// and when it falls by this much (seconds): a one-off catch-up pull fades
/// over `BURST_MEMORY` a millisecond at a time.
const FLOOR_LOG_FALL: f64 = 0.005;
/// The queue's low point is the least left after a callback over the last
/// one to two of these (seconds).
const LOW_WINDOW: f64 = 0.5;

/// What the output device's callbacks show (`fill`): how much it pulls at
/// once, and the least audio left in the queue after a pull.
#[derive(Clone, Debug)]
pub struct Device {
    /// Seconds (the callbacks' clock) of the first callback, and the last,
    /// with the last one's length.
    first: Option<f64>,
    last: f64,
    last_secs: f64,
    /// The pull going on (seconds, callbacks), and the largest (decaying) with when it was last decayed.
    cur: (f64, u32),
    burst: (f64, u32),
    burst_at: f64,
    /// The largest single callback (seconds), as `burst` but never decaying.
    period: f64,
    /// Past the grace: pulls are joined from then on.
    settled: bool,
    /// The largest pull the log was told of.
    told: f64,
    /// The least queued after a callback in the window before last and the last one, and when that one started.
    low: [f64; 2],
    low_at: f64,
}

impl Default for Device {
    fn default() -> Device {
        Device {
            first: None,
            last: 0.0,
            last_secs: 0.0,
            cur: (0.0, 0),
            burst: (0.0, 0),
            burst_at: 0.0,
            period: 0.0,
            settled: false,
            told: 0.0,
            low: [f64::INFINITY; 2],
            low_at: 0.0,
        }
    }
}

impl Device {
    /// A callback at `now` seconds asking for `secs` of audio.
    fn callback(&mut self, now: f64, secs: f64) {
        let first = *self.first.get_or_insert(now);
        if !self.settled && now - first >= BURST_GRACE {
            // The stream's start is over: what it pulled then says nothing of the device.
            self.settled = true;
            self.burst = (0.0, 0);
            self.period = 0.0;
        }
        let gap = now - self.last;
        if self.settled && self.cur.1 > 0 && gap < BURST_JOIN && gap < self.last_secs / 2.0 {
            self.cur = (self.cur.0 + secs, self.cur.1 + 1);
        } else {
            self.cur = (secs, 1);
        }
        self.last = now;
        self.last_secs = secs;
        self.period = self.period.max(secs);
        self.burst.0 *= (-(now - self.burst_at).max(0.0) / BURST_MEMORY).exp();
        self.burst_at = now;
        if self.cur.0 >= self.burst.0 {
            self.burst = self.cur;
        }
        if now - self.low_at >= LOW_WINDOW {
            let last = if now - self.low_at < 2.0 * LOW_WINDOW { self.low[1] } else { f64::INFINITY };
            self.low = [last, f64::INFINITY];
            self.low_at = now;
        }
    }

    /// `queued` seconds were left in the queue after a callback that played.
    fn left(&mut self, queued: f64) {
        self.low[1] = self.low[1].min(queued);
    }

    /// The queue starts playing (again): the low points before, down to a
    /// dry callback's nothing, say nothing of the queue it is now.
    fn primed(&mut self) {
        self.low = [f64::INFINITY; 2];
    }

    /// The most the device pulls at once (seconds; the stream's first
    /// `BURST_GRACE` seconds: the largest single callback so far).
    pub fn burst(&self) -> f64 {
        self.burst.0
    }

    /// The largest single callback (seconds).
    pub fn period(&self) -> f64 {
        self.period
    }

    /// The least audio left in the queue after a callback over the last
    /// `LOW_WINDOW` or two (seconds; None while nothing played in them).
    pub fn low_point(&self) -> Option<f64> {
        let low = self.low[0].min(self.low[1]);
        low.is_finite().then_some(low)
    }

    /// The device's pull, once known (a second past the grace) and again
    /// whenever it grows by a millisecond or more: (seconds, callbacks).
    fn news(&mut self) -> Option<(f64, u32)> {
        let known = self.settled && self.first.is_some_and(|f| self.last - f >= 2.0 * BURST_GRACE);
        (known && self.burst.0 >= self.told + 0.001).then(|| {
            self.told = self.burst.0;
            self.burst
        })
    }
}

/// The queue's target (seconds): what the queue holds at its peak, just
/// after a frame's audio went in. It holds the longest recent redraw gap with
/// headroom, the device's pull and one callback more, and never less than the
/// floor: `AUDIO_TARGET`, or in a network game `net_floor` (`AUDIO_TARGET_MAX`
/// during a spike). In a network game the rate control holds the queue's low
/// point, not its peak, at the target less the pull and a frame
/// (`Aim::level`), so the low point keeps its margin whatever the phase of
/// the device's pulls and the redraws.
#[derive(Clone, Debug)]
pub struct Aim {
    /// The longest recent gap between redraws (seconds, decaying), and the
    /// longest since the log last asked.
    gap: f64,
    worst_gap: f64,
    target: f64,
    net: Option<NetAim>,
}

/// A network game's part of `Aim`. Network link play links Model 2
/// boards only, so only a Model 2 set's sound has one (`Sound::set_net_play`);
/// the rest of `Aim` and `Device` is every board's.
#[derive(Clone, Debug)]
struct NetAim {
    /// `REMODEL_TEST_NET_AUDIO_MS`: a floor fixed by a test, no spikes.
    fixed: Option<f64>,
    /// The floor from the device's pull, and the floor the log was last told of.
    floor: f64,
    told: f64,
    /// Seconds (the redraws' clock), and the last trouble's.
    clock: f64,
    trouble_at: f64,
    spike: bool,
    underruns: u64,
    in_hold: bool,
    busy: bool,
    /// (clock, held boundaries, boundaries) over the last second.
    seen: std::collections::VecDeque<(f64, u64, u64)>,
    /// Trouble left out at the start (seconds into the session, what), for the log.
    ignored: Vec<(f64, &'static str)>,
}

impl Default for Aim {
    fn default() -> Aim {
        Aim { gap: 0.0, worst_gap: 0.0, target: AUDIO_TARGET_START, net: None }
    }
}

impl Aim {
    /// A network game's aim; `fixed`: a floor (seconds) fixed by a test.
    pub fn set_net(&mut self, fixed: Option<f64>) {
        self.net = Some(NetAim {
            fixed: fixed.map(|f| f.min(AUDIO_TARGET_MAX)),
            floor: fixed.unwrap_or(net_floor(0.0)).min(AUDIO_TARGET_MAX),
            told: 0.0,
            clock: 0.0,
            trouble_at: f64::NEG_INFINITY,
            spike: false,
            underruns: 0,
            in_hold: false,
            busy: false,
            seen: Default::default(),
            ignored: Vec::new(),
        });
        self.target = self.target.max(self.floor());
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    /// The least the target is now.
    pub fn floor(&self) -> f64 {
        match &self.net {
            None => AUDIO_TARGET,
            Some(n) if n.spike => AUDIO_TARGET_MAX,
            Some(n) => n.floor,
        }
    }

    /// A network game's floor outside a spike (None: not a network game).
    pub fn net_floor(&self) -> Option<f64> {
        self.net.as_ref().map(|n| n.fixed.unwrap_or(n.floor))
    }

    /// In a spike (a network game).
    #[cfg(test)]
    pub fn spike(&self) -> bool {
        self.net.as_ref().is_some_and(|n| n.spike)
    }

    /// The longest redraw gap since this was last asked (seconds).
    pub fn take_worst_gap(&mut self) -> f64 {
        std::mem::take(&mut self.worst_gap)
    }

    /// A redraw `dt` seconds after the last, with the device as `dev` shows
    /// it: the target, followed over `TARGET_TAU`.
    pub fn redraw(&mut self, dt: f64, dev: &Device) -> f64 {
        if dt > 0.0 && dt <= model2::pacing::Pace::GAP {
            self.gap = (self.gap * (-dt / GAP_MEMORY).exp()).max(dt);
            self.worst_gap = self.worst_gap.max(dt);
            if let Some(n) = &mut self.net {
                n.floor = n.fixed.unwrap_or_else(|| net_floor(dev.burst()));
            }
            let goal = (self.gap * GAP_HEADROOM + dev.burst() + dev.period()).clamp(self.floor(), AUDIO_TARGET_MAX);
            self.target += (goal - self.target) * (dt / TARGET_TAU).min(1.0);
        }
        self.target
    }

    /// The queue's level for the rate control, against `target`. A network
    /// game: its low point plus the device's pull and a frame, what it holds
    /// at its peak when the low point is where the target puts it (`queued`,
    /// the seconds queued or still being made, before the device has
    /// played). A single-player game: `queued`, read just after a redraw's
    /// audio went in, near the peak (its 50 ms target was measured so; held at
    /// the low point its queue would sit 3 to 25 ms lower, with a smaller margin).
    pub fn level(&self, dev: &Device, queued: f64) -> f64 {
        match dev.low_point() {
            Some(low) if self.net.is_some() => low + dev.burst() + 1.0 / model2::pacing::FPS,
            _ => queued,
        }
    }

    /// A network game, once a redraw: `dt` seconds passed, the lockstep hold
    /// has lasted `held_frames` frames (None: not held; a hold that ended
    /// since the last redraw counts by its length), `holds` the boundaries
    /// held and passed so far, `underruns` the device's so far. Returns the
    /// floor (seconds) and why when it rose by 1 ms or more or fell by
    /// `FLOOR_LOG_FALL`, for the log.
    pub fn net_tick(
        &mut self,
        dt: f64,
        held_frames: Option<f64>,
        holds: (u64, u64),
        underruns: u64,
    ) -> Option<(f64, &'static str)> {
        let n = self.net.as_mut()?;
        n.clock += dt;
        let clock = n.clock;
        n.seen.push_back((clock, holds.0, holds.1));
        while n.seen.len() > 2 && n.seen[1].0 <= clock - 1.0 {
            n.seen.pop_front();
        }
        let (_, h0, b0) = n.seen[0];
        let passed = holds.1.saturating_sub(b0);
        let busy = passed >= SPIKE_BOUNDARIES && holds.0.saturating_sub(h0) as f64 > SPIKE_SHARE * passed as f64;
        let long = held_frames.is_some_and(|h| h > NET_FLOOR_HOLD_FRAMES);
        let new_underrun = underruns > n.underruns;
        let why = if new_underrun {
            Some("audio underrun")
        } else if long {
            Some("hold of over 3 frames")
        } else if busy {
            Some("over 3% of a second's boundaries held")
        } else {
            None
        };
        let fresh = new_underrun || (long && !n.in_hold) || (busy && !n.busy);
        (n.underruns, n.in_hold, n.busy) = (underruns, long, busy);
        if n.fixed.is_some() {
            return None;
        }
        if clock < NET_STARTUP {
            if let Some(why) = why.filter(|_| fresh) {
                n.ignored.push((clock, why));
            }
            return None;
        }
        if let Some(why) = why {
            n.trouble_at = clock;
            if !n.spike {
                n.spike = true;
                return Some((AUDIO_TARGET_MAX, why));
            }
        } else if n.spike && clock - n.trouble_at >= SPIKE_CALM {
            n.spike = false;
            n.told = n.floor;
            return Some((n.floor, "calm"));
        }
        if !n.spike && (n.floor - n.told >= 0.001 || n.told - n.floor >= FLOOR_LOG_FALL) {
            n.told = n.floor;
            return Some((n.floor, "the audio device's pull"));
        }
        None
    }

    /// Trouble `net_tick` left out as the session started, since last asked.
    pub fn take_ignored(&mut self) -> Vec<(f64, &'static str)> {
        self.net.as_mut().map(|n| std::mem::take(&mut n.ignored)).unwrap_or_default()
    }
}

/// One redraw's steering of the queue (`Sound::set_speed`, and the model
/// tests): the target for the queue, and the resampler's step unless the
/// redraw came after a hitch (`STALL`: a pause in the game, not the game
/// running slow; it would show to the rate control as a few frames run of
/// many due and drag the pitch down for seconds after, so it is left to the
/// queue). `queued`: seconds queued or still being made.
#[allow(clippy::too_many_arguments)]
pub fn steer(
    aim: &mut Aim,
    pace: &mut model2::pacing::Pace,
    dev: &Device,
    queued: f64,
    speed: f64,
    dt: f64,
    ran: f64,
    due: f64,
) -> (f64, Option<f64>) {
    let target = aim.redraw(dt, dev);
    if dt > STALL {
        return (target, None);
    }
    (target, Some(pace.update(dt, speed, ran, due, Some(aim.level(dev, queued)), target)))
}

/// A network game: the most (cents) the pace may pull the audio's pitch
/// down. `REMODEL_TEST_NET_PITCH_CAP_CENTS=N` (test only) sets another
/// cap; 0 or `off` turns this and the queue rule off (the pace is followed
/// as in a single-player game).
pub const NET_PITCH_CAP_CENTS: f64 = 100.0;

fn net_pitch_cap_cents() -> Option<f64> {
    match std::env::var("REMODEL_TEST_NET_PITCH_CAP_CENTS") {
        Err(_) => Some(NET_PITCH_CAP_CENTS),
        Ok(v) if v.eq_ignore_ascii_case("off") => None,
        Ok(v) => match v.parse::<f64>() {
            Ok(c) if c.is_finite() && c >= 0.0 => (c > 0.0).then_some(c),
            _ => {
                println!("REMODEL_TEST_NET_PITCH_CAP_CENTS={v:?} is not a number of cents (or off): {NET_PITCH_CAP_CENTS} is used");
                Some(NET_PITCH_CAP_CENTS)
            }
        },
    }
}

/// Targets queued before playing starts (`Queue::prime`). `REMODEL_TEST_PRIME`
/// sets it, to measure the choice (docs/play.md, "Frame pacing after a pause").
fn prime_targets() -> f64 {
    std::env::var("REMODEL_TEST_PRIME").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0)
}

/// The frames run to give `Sound::set_speed` for a network game that ran
/// `ran` of `due` frames in a redraw: all of `due` while the machine is
/// held for the network (`held`: how many frames long the hold has lasted so
/// far) for less than `NET_SHORT_HOLD_FRAMES`, else what really ran.
pub fn net_feed(ran: f64, due: f64, held: Option<f64>) -> f64 {
    match held {
        Some(h) if h < NET_SHORT_HOLD_FRAMES => ran.max(due),
        _ => ran,
    }
}

/// What `net_feed` forgives, kept to hiccups: the frames due and the frames
/// really run, over the last few seconds (`Self::TAU`). A game that runs
/// less than `Self::ON_PACE` of what fell due over them is not having a
/// hiccup but running slower than the clock (a machine ahead of the others,
/// waiting for them at every boundary, or a slow peer): its audio must be made
/// at the rate its frames are, or the queue drains at the difference.
#[derive(Clone, Debug, Default)]
pub struct NetFeed {
    ran: f64,
    due: f64,
    /// The current second's frames run and due, and for each of the last
    /// `Self::SECONDS` whole seconds whether it ran under `Self::STEADY_PACE`
    /// of what fell due (the newest in bit 0), for `steady`.
    win: (f64, f64, f64),
    /// The longest hold (frames) in the current second.
    win_hold: f64,
    low: u32,
    seconds: u32,
    steady: bool,
}

impl NetFeed {
    /// Time constant (seconds) of the sums, and the share of frames due that
    /// must have run for holds to be forgiven (the rate control's own `ON_PACE`).
    pub const TAU: f64 = 5.0;
    pub const ON_PACE: f64 = model2::pacing::Pace::ON_PACE;
    /// Steady slowness, as against Wi-Fi trouble. A slow peer or a slow
    /// machine makes seconds that run under `STEADY_PACE` of the frames due
    /// with no hold of `STEADY_HOLD` frames or more (the machine that waits
    /// holds a frame at each boundary; the slow one is not held at
    /// all). Trouble on the link holds for several frames at a time, in
    /// clusters (at the game's start, 20 redraws a second held for 2 to 5
    /// frames, now and then 6 or more, at 74 to 88% of the frames due). At
    /// least `STEADY_OF` of the last `SECONDS` seconds like that is steady
    /// slowness, and only then is the pitch left to follow the game below the
    /// cap (`Pace::set_net_slow`); it ends when fewer than `STEADY_OFF` are.
    pub const STEADY_HOLD: f64 = 1.5;
    pub const SECONDS: u32 = 6;
    pub const STEADY_PACE: f64 = 0.95;
    pub const STEADY_OF: u32 = 5;
    pub const STEADY_OFF: u32 = 3;

    /// The game has been steadily slower than the clock for seconds on end
    /// (a slow peer, a machine waiting at every boundary), not having
    /// hiccups (`Self::SECONDS`).
    pub fn steady(&self) -> bool {
        self.steady
    }

    /// As `net_feed`, for a redraw `dt` seconds after the last, with the
    /// history of what really ran.
    #[cfg(test)]
    pub fn feed(&mut self, dt: f64, ran: f64, due: f64, held: Option<f64>) -> f64 {
        self.feed_longest(dt, ran, due, held, held)
    }

    /// `feed`, with the longest hold (frames) there was since the last redraw,
    /// the one still on or one that ended between redraws (`held` is only the
    /// one still on): what `steady` judges by, since a 2-frame hold that ends
    /// before the redraw is seen as under a frame or not at all at 60 Hz.
    pub fn feed_longest(&mut self, dt: f64, ran: f64, due: f64, held: Option<f64>, longest: Option<f64>) -> f64 {
        let longest = match (held, longest) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        // A gap (a stall, a pause) and a long hold (a lost connection: followed as it ran, and
        // the rate control's own business) say nothing of the steady rate: left out, so they
        // don't keep the sums low for seconds after.
        let long = held.is_some_and(|h| h >= NET_SHORT_HOLD_FRAMES);
        // A long hold is trouble on the link, whatever the rate was: the cap is on again
        // at once (the rate control would take it for the game stopping, and with the
        // cap off follow it down without limit), and the seconds before it no longer
        // count: steady slowness has to be seen again.
        if longest.is_some_and(|h| h >= NET_SHORT_HOLD_FRAMES) {
            self.steady = false;
            self.low = 0;
        }
        if dt <= model2::pacing::Pace::GAP && !long {
            let k = (-dt / Self::TAU).exp();
            self.ran = self.ran * k + ran;
            self.due = self.due * k + due;
        }
        // Seconds for `steady`: every redraw but a gap counts, the longest hold
        // in each second with it.
        if dt <= model2::pacing::Pace::GAP {
            self.win = (self.win.0 + ran, self.win.1 + due, self.win.2 + dt);
            self.win_hold = self.win_hold.max(longest.unwrap_or(0.0));
            if self.win.2 >= 1.0 {
                let low = self.win.1 > 0.0
                    && self.win.0 < self.win.1 * Self::STEADY_PACE
                    && self.win_hold < Self::STEADY_HOLD;
                self.win_hold = 0.0;
                self.low = (self.low << 1 | u32::from(low)) & ((1 << Self::SECONDS) - 1);
                self.seconds = (self.seconds + 1).min(Self::SECONDS);
                self.win = (0.0, 0.0, 0.0);
                let n = self.low.count_ones();
                self.steady = if self.steady {
                    n >= Self::STEADY_OFF
                } else {
                    self.seconds >= Self::SECONDS && n >= Self::STEADY_OF
                };
            }
        }
        // Under a few seconds of history (200 frames due) can't tell a hiccup from a drain.
        let slow = self.due > 200.0 && self.ran < self.due * Self::ON_PACE;
        if slow {
            ran
        } else {
            net_feed(ran, due, held)
        }
    }
}

/// The frames run to give `Sound::set_speed` for a game that is not a
/// network one, in a redraw that had `due` frames' time (smooth: the
/// redraw's seconds times the game's rate) and left `late` of the frames it
/// owed unrun (the time it dropped, 0 while it kept up): the time less the
/// time dropped (it can be negative for one redraw: a whole frame lost in a
/// redraw of a fraction of one; only its sum over redraws counts). Counting the frames run instead sets a whole number
/// against a smooth one: with redraws faster than the game's frames (the
/// mailbox present mode: 100 to 400 a redraw second) a frame runs up to a
/// redraw late, the rate it makes swings by several percent as that beats
/// against the redraws, and the pace, which only counts downward, read it
/// as the game running slow (`make pace-sim`, crates/model2/tests/pace_sim.rs).
pub fn kept_feed(due: f64, late: f64) -> f64 {
    due - late
}

/// Most audio queued before the oldest is dropped (seconds).
const AUDIO_MAX: f64 = 0.25;

/// Audio queue shared with the output callback: interleaved stereo at the
/// device's rate.
#[derive(Default)]
pub struct Queue {
    samples: std::collections::VecDeque<f32>,
    pub underruns: u64,
    /// Playing (else filling up to `AUDIO_TARGET` first).
    primed: bool,
    /// Samples per second (per channel) at the device.
    rate: f64,
    /// Seconds queued before playing (again) after running dry.
    target: f64,
    /// The device's pulls and the queue's low point (`Device`); the target
    /// holds one pull before a gap ends and one callback of slack more than
    /// the gap (`Aim`).
    pub device: Device,
    /// When the first callback came: the callbacks' clock.
    started: Option<std::time::Instant>,
    /// When the audio last ran dry.
    dry_at: Option<std::time::Instant>,
    /// The game is paused (the menu, photo mode): the device plays silence
    /// and leaves the queue as it is, so it is neither drained nor counted
    /// as dry, and plays on from the same place at resume.
    paused: bool,
    /// Playing (again) starts at this many targets of frames queued. The
    /// target already holds the longest recent redraw gap with headroom and
    /// two device periods (`Sound::set_speed`). Measured (docs/play.md, "Frame
    /// pacing after a pause"): 1.0 and 0.5 leave the pitch within 1 cent after
    /// a stall, 2.0 overfills (+7 to +10 cents for the rest of the run).
    prime: f64,
    /// When it first ran dry (the first few times), for a report.
    pub dry_first: Vec<std::time::Instant>,
}

impl Queue {
    /// An empty queue for a device at `rate` samples a second.
    fn new(rate: f64) -> Queue {
        Queue { rate, target: AUDIO_TARGET_START, prime: prime_targets(), ..Queue::default() }
    }

    /// Queue interleaved stereo samples, dropping the oldest past
    /// `AUDIO_MAX`.
    pub fn push(&mut self, samples: impl IntoIterator<Item = f32>) {
        self.samples.extend(samples);
        let max = (AUDIO_MAX * self.rate) as usize * 2;
        let excess = self.samples.len().saturating_sub(max) & !1;
        self.samples.drain(..excess);
    }

    /// Drop what is queued (a state loaded: it is of another time) and
    /// fill up to the target again before playing.
    pub fn clear(&mut self) {
        self.samples.clear();
        self.primed = false;
    }

    /// Seconds queued.
    fn seconds(&self) -> f64 {
        self.samples.len() as f64 / 2.0 / self.rate
    }

    /// The game paused, or running again: silence plays meanwhile, and the
    /// queue is kept as it is.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }
}

/// An audio device's stream, playing for as long as it is kept: the
/// watchdog expects its callback to beat meanwhile (`watch::audio_opened`),
/// and no longer once it has gone, whichever player opened it.
pub struct Stream(Option<cpal::Stream>);

impl Stream {
    fn new(stream: cpal::Stream) -> Stream {
        watch::audio_opened();
        Stream(Some(stream))
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // The stream first: no callback beats after the watchdog is told.
        drop(self.0.take());
        watch::audio_closed();
    }
}

/// The audio device's stream, playing from its queue, and its rate.
pub struct Output {
    pub stream: Stream,
    pub queue: Arc<Mutex<Queue>>,
    pub rate: u32,
}

/// Open the default audio device and start it playing from a new queue.
pub fn output() -> Result<Output, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    crate::log::step("audio");
    let device = cpal::default_host().default_output_device().ok_or("no audio output device")?;
    let supported = device.default_output_config().map_err(|e| format!("audio: {e}"))?;
    let rate = supported.sample_rate();
    let channels = supported.channels() as usize;
    let config = supported.config();
    // For the log: the device, once (and again if it changes).
    {
        static LAST: Mutex<String> = Mutex::new(String::new());
        let name = device.description().map_or_else(|_| "an unnamed device".to_string(), |d| d.name().to_string());
        let line = format!(
            "{name}, {rate} Hz, {channels} channels, {:?}, buffer {:?}",
            supported.sample_format(),
            supported.buffer_size()
        );
        crate::report::facts().audio = line.clone();
        let mut last = LAST.lock().unwrap();
        if *last != line {
            println!("audio         {line}");
            *last = line;
        }
    }
    let queue = Arc::new(Mutex::new(Queue::new(rate as f64)));
    let q = queue.clone();
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| fill(&q, out, channels, |v| v),
            |e| eprintln!("audio: {e}"),
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            config,
            move |out: &mut [i16], _: &cpal::OutputCallbackInfo| {
                fill(&q, out, channels, |v| (v * 32767.0).clamp(-32768.0, 32767.0) as i16)
            },
            |e| eprintln!("audio: {e}"),
            None,
        ),
        f => return Err(format!("audio: unsupported sample format {f:?}")),
    }
    .map_err(|e| format!("audio: {e}"))?;
    stream.play().map_err(|e| format!("audio: {e}"))?;
    Ok(Output { stream: Stream::new(stream), queue, rate })
}

/// The rate control: the resampler's step that keeps the queue at its
/// target while the game runs at its speed, following the game's actual
/// pace when it persistently can't keep it (`model2::pacing::Pace`), and
/// the target, which grows while redraws (or frames) come unevenly.
#[derive(Default)]
pub struct Rate {
    pace: model2::pacing::Pace,
    /// The queue's target (`Aim`): from the redraw gaps and the device's
    /// pull, and in a network game its floor.
    aim: Aim,
    /// The lowest and highest pitch set since the status line last took
    /// them (the step over the game's speed; 1: its own pitch), for the
    /// log (issue #24).
    pitch: Option<(f64, f64)>,
}

impl Rate {
    /// The game's speed relative to real time is `speed` (1 = exact), and
    /// in the `dt` seconds since the last call it ran `ran` frames of the
    /// `due` it should have; `in_flight`: seconds of audio asked for and
    /// still being made. Sets the queue's target (`steer`); the resampler's
    /// step, or None after a hitch (left to the queue).
    pub fn update(&mut self, q: &Mutex<Queue>, speed: f64, dt: f64, ran: f64, due: f64, in_flight: f64) -> Option<f64> {
        let (dev, in_queue) = {
            let q = q.lock().unwrap();
            (q.device.clone(), q.seconds())
        };
        let (target, step) = steer(&mut self.aim, &mut self.pace, &dev, in_queue + in_flight, speed, dt, ran, due);
        q.lock().unwrap().target = target;
        let step = step?;
        if speed > 0.0 {
            let p = step / speed;
            self.pitch = Some(self.pitch.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))));
        }
        Some(step)
    }

    /// Start the pace again from the game's own speed (after a pause: what
    /// it measured is from before).
    pub fn restart(&mut self) {
        self.pace.reset();
    }
}

/// A set's sound boards as the sound thread runs them: the one part of the
/// sound that is each board family's own. Everything else (the thread, the
/// commands from the game in order, the resampler and the device queue,
/// the levels, pausing, save states, the rate control and the watchdog) is
/// [`Sound`]'s, the same for every board, so Model 2 and Model 3 play
/// their sound one way; only what makes the samples differs (a Model 2
/// board is driven by the sound link's timed bytes, a Model 3 one by a
/// frame's MIDI bytes), so it alone sits behind this trait.
pub trait Board: Send + 'static {
    /// What the game sent the boards since the last feed: one frame's.
    type Feed: Send + 'static;
    /// The boards' output rate (stereo samples a second).
    const RATE: u32;
    /// Take `feed` and append what the boards make for it to `pcm`
    /// (interleaved stereo at `RATE`).
    fn feed(&mut self, feed: Self::Feed, pcm: &mut Vec<i16>);
    /// Stereo samples made so far, as the game counts what it has asked
    /// for (`Sound::feed`): the audio still being made is the difference.
    fn samples(&self) -> u64;
    /// The boards' state.
    fn save(&self) -> Vec<u8>;
    /// Go on from a state `save` made.
    fn load(&mut self, saved: &[u8]) -> Result<(), String>;
    /// The sound board's and the music board's levels, in dB.
    fn set_mix(&mut self, sound_db: f32, music_db: f32);
    /// What the resampled output is multiplied by (1: as made): the level
    /// of boards whose own mix does not have it (`set_mix`).
    fn level(&self) -> f32 {
        1.0
    }
}

/// A Model 2 set's sound boards: fed the sound link's bytes with the
/// cycle each was written at (as `Model2Bus::uart_log`) and the cycle to
/// render up to.
impl Board for model2::audio::Live {
    type Feed = (Vec<(u64, bool, u8)>, u64);
    const RATE: u32 = model2::audio::RATE;

    fn feed(&mut self, (bytes, until): Self::Feed, pcm: &mut Vec<i16>) {
        model2::audio::Live::feed(self, &bytes, until, pcm);
    }

    fn samples(&self) -> u64 {
        model2::audio::Live::samples(self)
    }

    fn save(&self) -> Vec<u8> {
        ::state::to_bytes(self)
    }

    fn load(&mut self, saved: &[u8]) -> Result<(), String> {
        model2::audio::load_state(self, saved)
    }

    fn set_mix(&mut self, sound_db: f32, music_db: f32) {
        model2::audio::Live::set_mix(self, sound_db, music_db);
    }
}

/// What the game's side tells the sound thread, in order: so a state is
/// saved or loaded after the frames before it and before those after, in
/// step with the machine's.
enum Command<F> {
    /// A frame's bytes for the boards.
    Feed(F),
    /// Reply with the boards' state.
    Save(mpsc::Sender<Vec<u8>>),
    /// Restore the boards' state (and drop queued audio); reply Ok or why not.
    Load(Vec<u8>, mpsc::Sender<Result<(), String>>),
    /// The boards powered off and on (Start the game over): as they were when the
    /// thread started, before any frame (and queued audio dropped).
    Reset,
    /// Mix in dB: sound board, music board.
    Mix(f32, f32),
    /// Left and right gain on everything the boards make (linked play:
    /// each machine's level and place in the mix).
    Gain(f32, f32),
}

/// The sound as it goes, shared by the game's side, the sound thread and
/// whoever reports on it (the overlay, the end of a run).
struct Heard {
    queue: Arc<Mutex<Queue>>,
    /// Game samples per real-time sample (f64 bits): the game's speed
    /// relative to real time, times the drift correction.
    ratio: AtomicU64,
    /// Stereo samples (at the boards' rate) the game asked for, and the
    /// boards have made.
    asked: AtomicU64,
    made: AtomicU64,
    work: Mutex<Work>,
    since: std::time::Instant,
    /// The device's rate and the boards'.
    rate: u32,
    board_rate: u32,
}

impl Heard {
    /// Seconds of audio asked for and not yet made (no lock).
    fn in_flight(&self) -> f64 {
        let (asked, made) = (self.asked.load(Ordering::Relaxed), self.made.load(Ordering::Relaxed));
        asked.saturating_sub(made) as f64 / self.board_rate as f64
    }
}

/// What the sound thread did, for the end of a run's report.
#[derive(Clone, Copy, Default)]
pub struct Work {
    /// Seconds of sound made at the boards' rate.
    pub made: f64,
    /// Seconds the boards' models took, in all and at most a feed.
    pub busy: f64,
    pub longest: f64,
    /// The loudest sample queued for the device (1.0: full scale), after
    /// the gain and the level: whether the boards are heard, and how loud.
    pub peak: f32,
}

/// The sound for the threads that only look at it or set its levels
/// (a menu, an overlay, the end of a run) while another drives it
/// (`Sound`); the thread ends once neither has a way to it.
pub struct Handle<B: Board> {
    heard: Arc<Heard>,
    commands: mpsc::Sender<Command<B::Feed>>,
}

impl<B: Board> Clone for Handle<B> {
    fn clone(&self) -> Self {
        Handle { heard: self.heard.clone(), commands: self.commands.clone() }
    }
}

impl<B: Board> Handle<B> {
    /// Seconds of audio queued or still being made.
    pub fn queued(&self) -> f64 {
        let h = &self.heard;
        h.queue.lock().unwrap().seconds() + h.in_flight()
    }

    /// The performance overlay's audio facts (one lock): the queue's fill and
    /// aim, underruns since the device started, the resampler's step and
    /// the rates.
    pub fn overlay_facts(&self) -> crate::overlay::Audio {
        let h = &self.heard;
        let (in_queue, aim, underruns) = {
            let q = h.queue.lock().unwrap();
            (q.seconds(), q.target, q.underruns)
        };
        crate::overlay::Audio {
            queued: in_queue + h.in_flight(),
            aim,
            underruns,
            ratio: f64::from_bits(h.ratio.load(Ordering::Relaxed)),
            from: h.board_rate,
            to: h.rate,
        }
    }

    /// What the sound thread did so far, the device's rate, its underruns
    /// and when it first ran dry (seconds from the start).
    pub fn report(&self) -> (Work, u32, u64, Vec<f32>) {
        let h = &self.heard;
        let work = *h.work.lock().unwrap();
        let q = h.queue.lock().unwrap();
        let at = q.dry_first.iter().map(|t| t.saturating_duration_since(h.since).as_secs_f32()).collect();
        (work, h.rate, q.underruns, at)
    }

    pub fn set_mix(&self, sfx: f32, music: f32) {
        let _ = self.commands.send(Command::Mix(sfx, music));
    }

    /// Scale the left and right output (1.0 each: as made).
    pub fn set_gain(&self, left: f32, right: f32) {
        let _ = self.commands.send(Command::Gain(left, right));
    }
}

/// How long the game's side waits for the sound thread to save or load
/// before going on without it.
const REPLY_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// A set's sound: its boards on a thread of their own, playing through the
/// audio device, and the rate control that keeps the device's queue fed at
/// the game's pace. Driven from the thread that runs the game (the frames'
/// bytes, the speed, pausing, save states); `handle` gives the others a
/// view of it. Model 2 and Model 3 alike: only the boards differ (`Board`).
pub struct Sound<B: Board = model2::audio::Live> {
    stream: Option<Stream>,
    /// The sound thread (it ends once every way to it has gone).
    thread: Option<std::thread::JoinHandle<()>>,
    pub queue: Arc<Mutex<Queue>>,
    pub rate: u32,
    handle: Handle<B>,
    /// The rate control: follows the game's actual pace, holds the queue
    /// at its target.
    control: Rate,
    /// What `pause` last told the device queue.
    paused: bool,
}

impl Sound<model2::audio::Live> {
    /// A Model 2 set's sound boards, at the mix given (dB: sound board,
    /// music board).
    pub fn new(roms: &romset::RomSet, mix: (f32, f32)) -> Result<Self, String> {
        let mut live = model2::audio::Live::new(roms);
        live.set_mix(mix.0, mix.1);
        Sound::start(live)
    }

    /// Send the sound link bytes written since the last call.
    pub fn send(&mut self, bus: &mut model2::Model2Bus) {
        let asked = Self::asked_at(bus);
        self.feed((std::mem::take(&mut bus.uart_log), bus.now), asked);
    }

    /// Restore the boards (for a machine just loaded at `bus`).
    pub fn load(&mut self, bytes: Vec<u8>, bus: &model2::Model2Bus) -> Result<(), String> {
        self.at(bus);
        self.restore(bytes)
    }

    /// The boards are at the state of a machine loaded at `bus` (a
    /// preview's, started at its state: `Sound::start` then this).
    pub fn at(&mut self, bus: &model2::Model2Bus) {
        self.handle.heard.asked.store(Self::asked_at(bus), Ordering::Relaxed);
    }

    /// A Sound with no device and no boards behind it, and what reads the
    /// mixes it has been sent.
    #[cfg(test)]
    pub fn deaf() -> (Self, impl Fn() -> Vec<(f32, f32)>) {
        let queue: Arc<Mutex<Queue>> = Default::default();
        let heard = Arc::new(Heard {
            queue: queue.clone(),
            ratio: AtomicU64::new(1f64.to_bits()),
            asked: AtomicU64::new(0),
            made: AtomicU64::new(0),
            work: Default::default(),
            since: std::time::Instant::now(),
            rate: 48_000,
            board_rate: model2::audio::RATE,
        });
        let (commands, rx) = mpsc::channel();
        let sound = Sound {
            stream: None,
            thread: None,
            queue,
            rate: 48_000,
            handle: Handle { heard, commands },
            control: Rate::default(),
            paused: false,
        };
        let mixes = move || {
            let mix = |c| match c {
                Command::Mix(sfx, music) => Some((sfx, music)),
                _ => None,
            };
            rx.try_iter().filter_map(mix).collect()
        };
        (sound, mixes)
    }

    /// The boards' samples the machine at `bus` has asked for since boot.
    fn asked_at(bus: &model2::Model2Bus) -> u64 {
        (bus.now as u128 * model2::audio::RATE as u128 / model2::bus::CPU_HZ as u128) as u64
    }
}

impl<B: Board> Sound<B> {
    /// Open the default audio device and start `boards` on the sound thread.
    pub fn start(boards: B) -> Result<Sound<B>, String> {
        let Output { stream, queue, rate } = output()?;
        let heard = Arc::new(Heard {
            queue: queue.clone(),
            ratio: AtomicU64::new(1f64.to_bits()),
            asked: AtomicU64::new(0),
            made: AtomicU64::new(boards.samples()),
            work: Default::default(),
            since: std::time::Instant::now(),
            rate,
            board_rate: B::RATE,
        });
        let (commands, rx) = mpsc::channel();
        let h = heard.clone();
        let thread = std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || run(boards, &rx, &h))
            .map_err(|e| format!("sound thread: {e}"))?;
        Ok(Sound {
            stream: Some(stream),
            thread: Some(thread),
            queue,
            rate,
            handle: Handle { heard, commands },
            control: Rate::default(),
            paused: false,
        })
    }

    /// A view of the sound for another thread.
    pub fn handle(&self) -> Handle<B> {
        self.handle.clone()
    }

    /// The audio device's stream, for a player that keeps it on the thread
    /// that opened it while this goes to the one that runs the game (the
    /// device plays for as long as the stream is kept).
    pub fn take_stream(&mut self) -> Option<Stream> {
        self.stream.take()
    }

    /// The sound thread, for a player that joins its threads as it ends
    /// (else it ends on its own once this and every handle have gone).
    pub fn take_thread(&mut self) -> Option<std::thread::JoinHandle<()>> {
        self.thread.take()
    }

    /// The game stopped (the menu, photo mode) or runs again. Paused, the
    /// device queue is held as it is and silence plays, so the stream
    /// neither runs dry (an underrun, and a refill with the pitch bending
    /// to it at resume) nor loses its place.
    pub fn pause(&mut self, paused: bool) {
        if self.paused != paused {
            self.paused = paused;
            self.queue.lock().unwrap().set_paused(paused);
            if !paused {
                // The rate control's pace and queue levels are from before the
                // pause: start them again from the game's own speed.
                self.control.restart();
            }
        }
    }

    /// This is a network game's audio: the queue is kept deeper (`net_floor`)
    /// to ride out short holds for the other machines. (Network link play is
    /// Model 2's alone: the Model 3 player never calls this.)
    pub fn set_net_play(&mut self) {
        // `REMODEL_TEST_NET_AUDIO_MS=N` (test only) holds the floor at N ms, to
        // measure the choice (docs/play.md, "Network play"); else it adapts.
        let fixed = std::env::var("REMODEL_TEST_NET_AUDIO_MS").ok().and_then(|v| match v.parse::<f64>() {
            Ok(ms) if ms.is_finite() && ms > 0.0 => Some(ms),
            _ => {
                println!("REMODEL_TEST_NET_AUDIO_MS={v:?} is not a number of milliseconds above 0: the floor adapts");
                None
            }
        });
        let c = &mut self.control;
        c.aim.set_net(fixed.map(|ms| ms / 1000.0));
        self.queue.lock().unwrap().target = c.aim.target();
        c.pace.set_net(net_pitch_cap_cents());
        // `REMODEL_TEST_NET_TRIM=F` (test only): the trim below the target, 0.01 for the old 1%.
        if let Ok(v) = std::env::var("REMODEL_TEST_NET_TRIM") {
            match v.parse::<f64>() {
                Ok(t) if (0.0..=0.1).contains(&t) => c.pace.set_net_trim(t),
                _ => println!("REMODEL_TEST_NET_TRIM={v:?} is not a trim from 0 to 0.1 (0.03 is the default, 0.01 the old 1%): the default is used"),
            }
        }
    }

    /// A network game, once a redraw: `dt` seconds passed, the lockstep hold
    /// has lasted `held_frames` frames (None: not held), `holds` the
    /// boundaries held and passed so far (`Aim::net_tick`). Returns the new
    /// floor (seconds) and why when it changed, for the log.
    pub fn net_tick(&mut self, dt: f64, held_frames: Option<f64>, holds: (u64, u64)) -> Option<(f64, &'static str)> {
        let underruns = self.queue.lock().unwrap().underruns;
        self.control.aim.net_tick(dt, held_frames, holds, underruns)
    }

    /// Trouble `net_tick` left out as the session started, since last asked.
    pub fn take_ignored_trouble(&mut self) -> Vec<(f64, &'static str)> {
        self.control.aim.take_ignored()
    }

    /// The device's pull (seconds, callbacks back to back), once known and
    /// again when it grows (`Device`), with a network game's floor outside a
    /// spike (seconds), for the log.
    pub fn take_device_news(&mut self) -> Option<(f64, u32, Option<f64>)> {
        let (pull, calls) = self.queue.lock().unwrap().device.news()?;
        Some((pull, calls, self.control.aim.net_floor()))
    }

    /// Set the game's speed relative to real time (1 = exact), after `dt`
    /// seconds in which it ran `ran` frames of the `due` it should have:
    /// the audio plays at that speed, held at the queue target (`Aim`:
    /// `AUDIO_TARGET`, deeper while redraws come unevenly) and
    /// slowed with the game once it persistently can't keep it
    /// (`model2::pacing::Pace`).
    pub fn set_speed(&mut self, speed: f64, dt: f64, ran: f64, due: f64) {
        let in_flight = self.handle.heard.in_flight();
        if let Some(step) = self.control.update(&self.queue, speed, dt, ran, due, in_flight) {
            self.handle.heard.ratio.store(step.to_bits(), Ordering::Relaxed);
        }
    }

    /// A network game's game is steadily slow (`NetFeed::steady`): its pitch
    /// follows it without the cap (`Pace::set_net_slow`).
    pub fn set_net_slow(&mut self, slow: bool) {
        self.control.pace.set_net_slow(slow);
    }

    /// The pitch's range since the last call, in cents from the game's own
    /// (None before the rate control has run).
    pub fn take_pitch(&mut self) -> Option<(f64, f64)> {
        self.control.pitch.take().map(|(lo, hi)| (1200.0 * lo.log2(), 1200.0 * hi.log2()))
    }

    /// The resampler's step now (1: the game at its own speed).
    pub fn step(&self) -> f64 {
        f64::from_bits(self.handle.heard.ratio.load(Ordering::Relaxed))
    }

    /// For the log: seconds in the device's queue alone, how long ago it last
    /// ran dry, and the longest redraw gap since this was last called
    /// (seconds). `queued` counts audio still being made too, and is read
    /// after the redraw's own audio went in, so it never shows the low point.
    pub fn dry_report(&mut self) -> (f64, Option<f64>, f64) {
        let q = self.queue.lock().unwrap();
        let in_queue = q.seconds();
        let ago = q.dry_at.map(|t| t.elapsed().as_secs_f64());
        drop(q);
        (in_queue, ago, self.control.aim.take_worst_gap())
    }

    /// The performance overlay's audio facts (`Handle::overlay_facts`).
    pub fn overlay_facts(&self) -> crate::overlay::Audio {
        self.handle.overlay_facts()
    }

    /// Seconds of audio queued or still being made.
    pub fn queued(&self) -> f64 {
        self.handle.queued()
    }

    /// The boards' samples the game has asked for so far.
    pub fn asked(&self) -> u64 {
        self.handle.heard.asked.load(Ordering::Relaxed)
    }

    /// A frame's bytes for the boards, by the end of which the game has
    /// asked for `asked` samples (at the boards' rate) in all.
    pub fn feed(&mut self, feed: B::Feed, asked: u64) {
        self.handle.heard.asked.store(asked, Ordering::Relaxed);
        let _ = self.handle.commands.send(Command::Feed(feed));
    }

    /// The boards' state once they've caught up with everything sent: None
    /// if the sound thread does not answer.
    pub fn state(&self) -> Option<Vec<u8>> {
        let (tx, rx) = mpsc::channel();
        self.handle.commands.send(Command::Save(tx)).ok()?;
        rx.recv_timeout(REPLY_WAIT).ok()
    }

    /// The boards' state, empty if the sound thread does not answer.
    pub fn save(&self) -> Vec<u8> {
        self.state().unwrap_or_default()
    }

    /// Go on from the boards' `state` (queued audio dropped), once they've
    /// caught up with everything sent; why not if it would not.
    pub fn restore(&mut self, state: Vec<u8>) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        let _ = self.handle.commands.send(Command::Load(state, tx));
        rx.recv_timeout(REPLY_WAIT).map_err(|_| "the sound thread did not answer".to_string())?
    }

    /// The boards powered off and on: as they were at the start (Reset
    /// game, on both boards). The game's machine is at power-on too: it
    /// has asked for nothing yet.
    pub fn reset(&self) {
        self.handle.heard.asked.store(0, Ordering::Relaxed);
        let _ = self.handle.commands.send(Command::Reset);
    }

    pub fn set_mix(&self, sfx: f32, music: f32) {
        self.handle.set_mix(sfx, music);
    }

    /// Scale the left and right output (1.0 each: as made).
    pub fn set_gain(&self, left: f32, right: f32) {
        self.handle.set_gain(left, right);
    }
}

/// The sound thread: run the boards a command at a time, in the order the
/// game sent them, until every way to it has gone; the watchdog sees it
/// as `watch::SOUND`.
fn run<B: Board>(mut boards: B, rx: &mpsc::Receiver<Command<B::Feed>>, h: &Heard) {
    // The boards at power-on, for Start the game over.
    let power_on = boards.save();
    let mut pcm = Vec::new();
    // The boards' rate to the device's, times the rate control's step.
    let base = B::RATE as f64 / h.rate as f64;
    let mut resampler = model2::audio::Resampler::default();
    let mut gain = (1.0f32, 1.0f32);
    let restarted = |boards: &B| {
        h.made.store(boards.samples(), Ordering::Relaxed);
        // Nothing queued: what was made before is of another time, and the
        // queue fills up to the target again before playing, not an underrun
        // on the first callback.
        h.queue.lock().unwrap().clear();
    };
    loop {
        watch::idle!(watch::SOUND, "waiting for a command");
        let Ok(command) = rx.recv() else { break };
        watch::run!(watch::SOUND, "running a command");
        watch::test_hang(&watch::SOUND);
        match command {
            Command::Feed(feed) => {
                pcm.clear();
                let started = std::time::Instant::now();
                boards.feed(feed, &mut pcm);
                let took = started.elapsed().as_secs_f64();
                if gain != (1.0, 1.0) {
                    for lr in pcm.as_chunks_mut::<2>().0 {
                        lr[0] = (lr[0] as f32 * gain.0) as i16;
                        lr[1] = (lr[1] as f32 * gain.1) as i16;
                    }
                }
                h.made.store(boards.samples(), Ordering::Relaxed);
                let step = base * f64::from_bits(h.ratio.load(Ordering::Relaxed));
                let mut out = Vec::with_capacity(pcm.len() * 2);
                resampler.run(&pcm, step, &mut out);
                let level = boards.level();
                let peak = out.iter().fold(0f32, |p, v| p.max(v.abs())) * level;
                h.queue.lock().unwrap().push(out.into_iter().map(|v| v * level));
                let mut w = h.work.lock().unwrap();
                w.peak = w.peak.max(peak);
                w.made += (pcm.len() / 2) as f64 / B::RATE as f64;
                w.busy += took;
                w.longest = w.longest.max(took);
            }
            Command::Save(reply) => {
                let _ = reply.send(boards.save());
            }
            Command::Load(bytes, reply) => {
                let result = boards.load(&bytes);
                restarted(&boards);
                let _ = reply.send(result);
            }
            Command::Reset => {
                if let Err(e) = boards.load(&power_on) {
                    eprintln!("reset: the sound boards: {e}");
                }
                restarted(&boards);
            }
            Command::Mix(sfx, music) => boards.set_mix(sfx, music),
            Command::Gain(l, r) => gain = (l, r),
        }
    }
}

/// Copy queued audio into a device buffer of `channels` channels.
fn fill<T: Copy>(q: &Mutex<Queue>, out: &mut [T], channels: usize, conv: impl Fn(f32) -> T) {
    watch::test_hang(&watch::AUDIO);
    watch::run!(watch::AUDIO, "in the audio callback");
    let mut q = q.lock().unwrap();
    let now = q.started.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f64();
    pull(&mut q, out, channels, conv, now);
    watch::run!(watch::AUDIO, "waiting for the next audio callback");
}

/// `fill`, for a callback at `now` seconds (the callbacks' own clock; the
/// model tests' made-up one).
fn pull<T: Copy>(q: &mut Queue, out: &mut [T], channels: usize, conv: impl Fn(f32) -> T, now: f64) {
    let rate = q.rate;
    q.device.callback(now, (out.len() / channels) as f64 / rate);
    if q.paused {
        out.iter_mut().for_each(|s| *s = conv(0.0));
        return;
    }
    if !q.primed && (q.samples.len() / 2) as f64 >= q.target * q.rate * q.prime {
        q.primed = true;
        q.device.primed();
    }
    if !q.primed {
        out.iter_mut().for_each(|s| *s = conv(0.0));
        return;
    }
    let mut dry = false;
    for frame in out.chunks_mut(channels) {
        let (l, r) = match (q.samples.pop_front(), q.samples.pop_front()) {
            (Some(l), Some(r)) => (l, r),
            _ => {
                dry = true;
                (0.0, 0.0)
            }
        };
        for (c, s) in frame.iter_mut().enumerate() {
            *s = conv(if c % 2 == 0 { l } else { r });
        }
    }
    q.device.left(q.samples.len() as f64 / 2.0 / rate);
    if dry {
        q.underruns += 1;
        let now = std::time::Instant::now();
        q.dry_at = Some(now);
        if q.dry_first.len() < 24 {
            q.dry_first.push(now);
        }
        q.primed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model2::pacing::Pace;

    /// A network game's floor with a device that pulls 1024 frames at 48 kHz at once.
    const NET_TARGET: f64 = 0.1013;
    /// The low point a network game's floor keeps: a hold of `NET_FLOOR_HOLD_FRAMES` and `NET_MARGIN`.
    const NET_LOW: f64 = NET_FLOOR_HOLD_FRAMES / model2::pacing::FPS + NET_MARGIN;

    /// Playing (again) starts at one full target queued, counted in frames:
    /// the queue holds interleaved left, right samples, so half the target
    /// in frames (the samples counted as frames) must not start it.
    #[test]
    fn reprime_waits_for_a_full_target_of_frames() {
        let q = Mutex::new(Queue { rate: 1000.0, target: 0.1, prime: 1.0, ..Queue::default() });
        let mut out = [1.0f32; 8];
        // 100 frames wanted; 60 queued (120 samples): not yet, silence out.
        q.lock().unwrap().samples.extend(std::iter::repeat_n(0.5, 120));
        fill(&q, &mut out, 2, |v| v);
        assert!(!q.lock().unwrap().primed, "started at 60% of the target");
        assert!(out.iter().all(|s| *s == 0.0));
        assert_eq!(q.lock().unwrap().samples.len(), 120, "nothing played before the prime");
        // 100 frames queued (200 samples): plays.
        q.lock().unwrap().samples.extend(std::iter::repeat_n(0.5, 80));
        fill(&q, &mut out, 2, |v| v);
        assert!(q.lock().unwrap().primed);
        assert!(out.iter().all(|s| *s == 0.5));
        // Running dry re-primes: a half-target refill does not restart it.
        let mut big = [0.0f32; 1000];
        fill(&q, &mut big, 2, |v| v);
        assert!(!q.lock().unwrap().primed && q.lock().unwrap().underruns == 1);
        q.lock().unwrap().samples.extend(std::iter::repeat_n(0.5, 100));
        fill(&q, &mut out, 2, |v| v);
        assert!(!q.lock().unwrap().primed);
    }

    /// Boards that make `n` samples of value `v` for a feed of (n, v); their
    /// state is the last value.
    struct Fake {
        last: i16,
        made: u64,
        level: f32,
    }

    impl Board for Fake {
        type Feed = (usize, i16);
        const RATE: u32 = 44_100;
        fn feed(&mut self, (n, v): (usize, i16), pcm: &mut Vec<i16>) {
            pcm.extend(std::iter::repeat_n(v, n * 2));
            self.last = v;
            self.made += n as u64;
        }
        fn samples(&self) -> u64 {
            self.made
        }
        fn save(&self) -> Vec<u8> {
            self.last.to_le_bytes().to_vec()
        }
        fn load(&mut self, saved: &[u8]) -> Result<(), String> {
            self.last = i16::from_le_bytes(saved.try_into().map_err(|_| "not a state")?);
            Ok(())
        }
        fn set_mix(&mut self, sound_db: f32, _: f32) {
            self.level = 10f32.powf(sound_db / 20.0);
        }
        fn level(&self) -> f32 {
            self.level
        }
    }

    type FakeTo = mpsc::Sender<Command<(usize, i16)>>;

    /// The shared sound thread with `Fake` boards, without an audio device.
    fn fake_thread() -> (FakeTo, Arc<Heard>, std::thread::JoinHandle<()>) {
        let heard = Arc::new(Heard {
            queue: Arc::new(Mutex::new(Queue::new(44_100.0))),
            ratio: AtomicU64::new(1f64.to_bits()),
            asked: AtomicU64::new(0),
            made: AtomicU64::new(0),
            work: Default::default(),
            since: std::time::Instant::now(),
            rate: 44_100,
            board_rate: 44_100,
        });
        let (tx, rx) = mpsc::channel();
        let h = heard.clone();
        let t = std::thread::spawn(move || run(Fake { last: 7, made: 0, level: 1.0 }, &rx, &h));
        (tx, heard, t)
    }

    #[test]
    fn the_sound_thread_runs_commands_in_order_for_any_board() {
        let (tx, h, t) = fake_thread();
        let state = |tx: &FakeTo| {
            let (r, rx) = mpsc::channel();
            tx.send(Command::Save(r)).unwrap();
            rx.recv().unwrap()
        };
        tx.send(Command::Feed((735, 100))).unwrap();
        // A save sees the boards after the frames sent before it.
        assert_eq!(state(&tx), 100i16.to_le_bytes());
        assert_eq!(h.made.load(Ordering::Relaxed), 735);
        assert!(h.queue.lock().unwrap().seconds() > 0.0);
        // Loading drops what was queued, as Reset does, which goes back to power-on.
        let (r, rx) = mpsc::channel();
        tx.send(Command::Load(5i16.to_le_bytes().to_vec(), r)).unwrap();
        assert_eq!(rx.recv().unwrap(), Ok(()));
        assert_eq!(h.queue.lock().unwrap().seconds(), 0.0);
        assert_eq!(state(&tx), 5i16.to_le_bytes());
        tx.send(Command::Reset).unwrap();
        assert_eq!(state(&tx), 7i16.to_le_bytes());
        // The boards' level scales the output after resampling; a gain the i16 samples.
        tx.send(Command::Mix(-6.0206, 0.0)).unwrap();
        tx.send(Command::Gain(1.0, 0.0)).unwrap();
        tx.send(Command::Feed((2000, 1000))).unwrap();
        state(&tx);
        let q = h.queue.lock().unwrap();
        let (l, r) = (q.samples[q.samples.len() - 2], q.samples[q.samples.len() - 1]);
        assert!((l - 500.0 / 32768.0).abs() < 1e-3 && r == 0.0, "{l} {r}");
        drop(q);
        let w = *h.work.lock().unwrap();
        assert!((w.made - 2735.0 / 44_100.0).abs() < 1e-9, "{}", w.made);
        // The thread ends once every way to it has gone.
        drop(tx);
        t.join().unwrap();
    }

    #[test]
    fn short_holds_are_not_slowness_and_long_ones_are() {
        assert_eq!(net_feed(0.0, 1.0, Some(2.0)), 1.0);
        assert_eq!(net_feed(1.0, 2.0, Some(5.9)), 2.0);
        // Held for 100 ms or more: as it ran.
        assert_eq!(net_feed(0.0, 1.0, Some(6.0)), 0.0);
        // Behind with nothing held (a slow computer): as it ran.
        assert_eq!(net_feed(1.0, 2.0, None), 1.0);
        // Never less than it ran (a catch-up redraw).
        assert_eq!(net_feed(2.0, 1.0, Some(1.0)), 2.0);
    }

    #[test]
    fn a_long_hold_or_gap_does_not_leave_the_feed_latched() {
        let mut f = NetFeed::default();
        let dt = 1.0 / 60.0;
        for _ in 0..600 {
            f.feed(dt, 1.0, 1.0, None);
        }
        // A second held (60 redraws, the hold growing), then a stall of 3 s.
        for i in 0..60 {
            assert_eq!(f.feed(dt, 0.0, 1.0, Some((i + 1) as f64)), if i < 5 { 1.0 } else { 0.0 });
        }
        f.feed(3.0, 0.0, 180.0, None);
        // Short holds are forgiven again at once.
        assert_eq!(f.feed(dt, 0.0, 1.0, Some(2.0)), 1.0);
    }

    /// 60 redraws a second for `secs`, the game held for the network for the first
    /// `burst` redraws of every `every`; returns how far below 1 the audio step
    /// goes (cents).
    fn spread(secs: f64, burst: usize, every: usize, ruled: bool) -> f64 {
        let mut feed = NetFeed::default();
        let mut pace = Pace::default();
        let dt = 1.0 / 60.0;
        let mut lo = f64::MAX;
        for i in 0..(secs * 60.0) as usize {
            let held = i % every < burst;
            let hold_frames = (i % every + 1) as f64;
            let (ran, due) = (if held { 0.0 } else { 1.0 }, 1.0);
            let ran = if ruled { feed.feed(dt, ran, due, held.then_some(hold_frames)) } else { ran };
            // The queue is not what is under test: it stays at its target.
            let step = pace.update(dt, 1.0, ran, due, Some(NET_TARGET), NET_TARGET);
            lo = lo.min(step);
        }
        -1200.0 * lo.log2()
    }

    #[test]
    fn short_hold_clusters_leave_the_audio_rate_alone() {
        // Four redraws held out of every 300 (a hiccup every five seconds): the pace as it ran bends the pitch down; with the rule it
        // does not move.
        let before = spread(60.0, 4, 300, false);
        let after = spread(60.0, 4, 300, true);
        assert!(before > 5.0, "{before} cents without the rule");
        assert!(after < 1.0, "{after} cents with it");
        // Held at every redraw it falls due for, a few percent of them (a machine ahead of
        // the others): not forgiven for long, so the audio is made at the rate the frames are.
        let drain = spread(60.0, 1, 12, true);
        assert!(drain > 30.0, "{drain} cents for a sustained 8% deficit");
        // A hold that goes on (a lost connection: a second held of every two) is followed.
        let long = spread(60.0, 60, 120, true);
        assert!(long > 30.0, "{long} cents");
    }

    #[test]
    fn a_network_session_caps_the_pitch_and_a_single_one_does_not() {
        // The same hold fed as `NetFeed` gives it (a 300 ms hold is ran=0), through
        // the Pace a network session sets up in `set_net_play` and one it does not.
        let run = |net: Option<f64>| {
            let mut feed = NetFeed::default();
            let mut pace = Pace::default();
            pace.set_net(net);
            let dt = 1.0 / 60.0;
            let mut lo = 0.0f64;
            for i in 0..1200 {
                let held = (300..318).contains(&i);
                let hold_frames = (i - 299) as f64;
                let ran = feed.feed(dt, if held { 0.0 } else { 1.0 }, 1.0, held.then_some(hold_frames));
                // A queue short of its target, as after a hold that drained it.
                let q = if (300..400).contains(&i) { NET_TARGET * 0.4 } else { NET_TARGET };
                lo = lo.min(1200.0 * pace.update(dt, 1.0, ran, 1.0, Some(q), NET_TARGET).log2());
            }
            lo
        };
        let net = run(Some(NET_PITCH_CAP_CENTS));
        assert!(net >= -NET_PITCH_CAP_CENTS - 53.0, "{net} cents");
        assert!(run(None) < net - 20.0, "{} cents without it", run(None));
    }

    /// A network game with periodic forgiven holds of `frames` frames, `share`
    /// of the time held in all, against a model queue (output seconds; dry is an
    /// underrun and re-primes to the target) with `target` as its target. Returns
    /// (underruns after the first 20 s of 120, lowest queue after them in seconds,
    /// lowest pitch in cents over the whole 120 s, the first 20 s included).
    fn refill_run(share: f64, frames: usize, target: f64) -> (u32, f64, f64) {
        let dt = 1.0 / 60.0;
        let fps = model2::pacing::FPS;
        let every = (frames as f64 / 60.0 / share / dt).round() as usize;
        let mut pace = Pace::default();
        pace.set_net(Some(NET_PITCH_CAP_CENTS));
        let mut feed = NetFeed::default();
        let (mut q, mut under, mut lowest, mut lo) = (target, 0, f64::MAX, 0.0f64);
        for i in 0..120 * 60 {
            let k = i % every;
            let held = k < frames;
            let due = fps * dt;
            // The hold is forgiven (short): the game makes no frames, the feed says it did.
            let ran = if held { 0.0 } else { due };
            let fed = feed.feed(dt, ran, due, held.then_some((k + 1) as f64));
            pace.set_net_slow(feed.steady());
            let step = pace.update(dt, 1.0, fed, due, Some(q), target);
            q += ran / fps / step - dt;
            if q < 0.0 {
                q = target;
                if i > 20 * 60 {
                    under += 1;
                }
            } else if i > 20 * 60 {
                lowest = lowest.min(q);
            }
            lo = lo.min(1200.0 * step.log2());
        }
        (under, lowest, lo)
    }

    #[test]
    fn the_queue_refills_while_up_to_three_percent_is_held() {
        // Forgiven holds of 2, 3 and 4 frames at 0.5 to 2% of the time held, against the
        // 101 ms floor a device that pulls 21 ms at once gives, and 2- and 3-frame ones
        // against the low point that floor keeps (`NET_LOW`: what is left after the
        // device's pull, the queue's level in this model; 4-frame holds are deeper than
        // the floor covers and make a spike), and 3% held with one-frame holds. The 1%
        // trim ran dry from about 1%; the trim of twice the offset below the target, up
        // to 3%, balances them all.
        let mut cases = vec![];
        for frames in [2, 3, 4] {
            for share in [0.005, 0.01, 0.02] {
                cases.push((NET_TARGET, share, frames));
                if frames < 4 {
                    cases.push((NET_LOW, share, frames));
                }
            }
        }
        cases.extend([(NET_TARGET, 0.03, 1), (NET_LOW, 0.03, 1)]);
        for (target, share, frames) in cases {
            let (under, lowest, lo) = refill_run(share, frames, target);
            assert_eq!(under, 0, "{target} {share} {frames}f: {under} underruns, lowest queue {lowest}");
            assert!(lowest > 0.005, "{target} {share} {frames}f: lowest queue {lowest}");
            assert!(lo > -NET_PITCH_CAP_CENTS - 53.0, "{target} {share} {frames}f: {lo} cents");
        }
    }

    #[test]
    fn steady_network_slowness_is_followed_without_the_cap() {
        // A machine making 90% of the frames due, nothing held, against a model
        // queue (output seconds; dry: an underrun, and it re-primes to the target).
        let run = |exempt: bool| {
            let mut feed = NetFeed::default();
            let mut pace = Pace::default();
            pace.set_net(Some(NET_PITCH_CAP_CENTS));
            let dt = 1.0 / 60.0;
            let due = model2::pacing::FPS * dt;
            let (mut q, mut under, mut lo) = (NET_TARGET, 0, 0.0f64);
            for i in 0..60 * 60 {
                let ran = feed.feed(dt, due * 0.9, due, None);
                if exempt {
                    pace.set_net_slow(feed.steady());
                }
                let step = pace.update(dt, 1.0, ran, due, Some(q), NET_TARGET);
                q += ran / model2::pacing::FPS / step - dt;
                if q < 0.0 {
                    q = NET_TARGET;
                    if i > 20 * 60 {
                        under += 1;
                    }
                }
                lo = lo.min(1200.0 * step.log2());
            }
            (under, lo)
        };
        let (under, lo) = run(true);
        assert!(under <= 1, "{under} underruns in the last 40 s");
        assert!(lo < -NET_PITCH_CAP_CENTS - 40.0, "{lo} cents: followed past the cap");
        // Held to the cap alone, the queue would run dry again and again.
        let (under, _) = run(false);
        assert!(under > 5, "{under} underruns without the exemption");
    }

    #[test]
    fn clusters_of_holds_are_not_steady_slowness() {
        // A hold of 18 redraws (the game making none) every 4 s, and every 2 s with
        // 12 redraws: some seconds low, most not; only a run of low seconds is steady.
        for (burst, every) in [(18, 240), (12, 120)] {
            let mut feed = NetFeed::default();
            let dt = 1.0 / 60.0;
            let mut ever = false;
            for i in 0..60 * 120 {
                let held = i % every < burst;
                let frames = (i % every + 1) as f64;
                feed.feed(dt, if held { 0.0 } else { 1.0 }, 1.0, held.then_some(frames.min(5.0)));
                ever |= feed.steady();
            }
            assert!(!ever, "{burst} of {every}");
        }
        // Every other redraw held (half the frames): steady.
        let mut feed = NetFeed::default();
        for i in 0..60 * 20 {
            feed.feed(1.0 / 60.0, f64::from(i % 2), 1.0, None);
        }
        assert!(feed.steady());
    }

    #[test]
    fn holds_of_several_frames_are_trouble_at_any_rate_and_one_frame_holds_are_steady() {
        // The game start's shape measured in a phased run: 20 redraws a second
        // held for 3 frames (the game making 70% of the frames due), a long hold
        // now and then. Never steady, so the cap stays on.
        let mut feed = NetFeed::default();
        let dt = 1.0 / 60.0;
        let mut ever = false;
        for i in 0..60 * 30 {
            let held = i % 3 == 0 && (i / 60) % 2 == 0 || i % 60 < 20;
            let hold = if i % 600 == 5 { 8.0 } else { 3.0 };
            feed.feed(dt, if held { 0.0 } else { 1.0 }, 1.0, held.then_some(hold));
            ever |= feed.steady();
        }
        assert!(!ever);
        // A peer that is slow: the waiting machine makes 90% of the frames, held a frame at
        // the redraws that make none; the slow one makes the same and is never held. Both steady.
        for held_one in [true, false] {
            let mut feed = NetFeed::default();
            for i in 0..60 * 30 {
                let held = held_one && i % 10 == 0;
                feed.feed(dt, if i % 10 == 0 { 0.0 } else { 1.0 }, 1.0, held.then_some(1.0));
            }
            assert!(feed.steady(), "held a frame: {held_one}");
        }
    }

    #[test]
    fn a_long_hold_ends_steady_slowness_at_once_and_it_has_to_be_seen_again() {
        let dt = 1.0 / 60.0;
        let mut feed = NetFeed::default();
        let run = |feed: &mut NetFeed, from: usize, to: usize| {
            for i in from..to {
                feed.feed(dt, if i % 10 == 0 { 0.0 } else { 1.0 }, 1.0, None);
            }
        };
        run(&mut feed, 0, 60 * 30);
        assert!(feed.steady());
        feed.feed(dt, 0.0, 1.0, Some(NET_SHORT_HOLD_FRAMES));
        assert!(!feed.steady());
        // Not back at the end of that second, nor after a few more: the seconds
        // before the hold no longer count.
        run(&mut feed, 0, 60 * 3);
        assert!(!feed.steady());
        run(&mut feed, 0, 60 * 3);
        assert!(feed.steady());
        // One that ended between redraws counts as much.
        feed.feed_longest(dt, 1.0, 1.0, None, Some(NET_SHORT_HOLD_FRAMES));
        assert!(!feed.steady());
    }

    #[test]
    fn two_frame_holds_that_end_between_redraws_at_60_hz_are_not_steady() {
        // The game making 90% of its frames at 60 redraws a second: a hold of 2 frames
        // every so often, which ends before the next redraw (that one sees at most
        // one still on). Steady only if the redraw's own view were what is judged.
        let dt = 1.0 / 60.0;
        let (mut seen, mut longest) = (NetFeed::default(), NetFeed::default());
        for i in 0..60 * 30 {
            let h = i % 10 == 0;
            let ran = if h { 0.0 } else { 1.0 };
            seen.feed(dt, ran, 1.0, h.then_some(0.9));
            longest.feed_longest(dt, ran, 1.0, h.then_some(0.9), h.then_some(2.0));
        }
        assert!(seen.steady());
        assert!(!longest.steady());
    }

    /// The device side of a model session (`sim`): `calls` callbacks of `frames`
    /// frames back to back (0.1 ms apart) every `every` seconds, at `rate`.
    #[derive(Clone, Copy, Debug)]
    struct Dev {
        rate: f64,
        calls: usize,
        frames: usize,
        every: f64,
    }

    /// PipeWire through ALSA at a 1024 quantum (two 512-frame callbacks back to back),
    /// a 2048 quantum, and CoreAudio at 44.1 kHz.
    const PIPEWIRE: Dev = Dev { rate: 48000.0, calls: 2, frames: 512, every: 1024.0 / 48000.0 };
    const PIPEWIRE_2048: Dev = Dev { rate: 48000.0, calls: 1, frames: 2048, every: 2048.0 / 48000.0 };
    const COREAUDIO: Dev = Dev { rate: 44100.0, calls: 1, frames: 1024, every: 1024.0 / 44100.0 };
    /// Low-latency devices: PipeWire or JACK at a 64- and 128-frame quantum.
    const QUANTUM_64: Dev = Dev { rate: 48000.0, calls: 1, frames: 64, every: 64.0 / 48000.0 };
    const QUANTUM_128: Dev = Dev { rate: 48000.0, calls: 1, frames: 128, every: 128.0 / 48000.0 };

    /// A model session's game: single-player, a network game, or one whose floor is
    /// the device's (`net_floor`) fixed, with no spikes (to show what they do).
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Net {
        Single,
        On,
        NoSpikes,
    }

    #[derive(Debug, Default)]
    struct SimOut {
        underruns: u64,
        /// Queued (ms, the device's queue, averaged over time) and its lowest after a
        /// callback that played, from 20 s on and outside the 10 s after each hold.
        steady_ms: f64,
        low_ms: f64,
        /// The target (ms) at the end, and the seconds after `calm_from` until it was
        /// back within 1 ms of the floor for good (None: never).
        target_ms: f64,
        floor_ms: f64,
        back_after: Option<f64>,
    }

    /// A model session of `secs` seconds through the real queue (`pull`, the
    /// device's measures), `Aim`, `Pace` and `NetFeed`, on a made-up clock: the
    /// device `dev` pulling, redraws at `hz` running the arcade's frames, each
    /// redraw's audio going into the queue `render` seconds after it at the
    /// resampler's step (the sound thread making it; counted as queued, still
    /// being made, meanwhile, as `Sound::queued` does). `holds` (start, seconds):
    /// the game held for the network (a network game: `net`), its frames'
    /// schedule moved on, not made up. `stalls` (start, seconds): the machine's
    /// own stall, no redraw in it, and the frames that fell due in it caught up
    /// at the redraw after (not a hold: no spike counts it).
    ///
    /// `jitter` (seconds; 0: all on the beat): each pull's first callback and
    /// each redraw come up to that late (never before the one before), the
    /// back-to-back callbacks of a pull up to 0.5 ms apart, and the audio of a
    /// redraw takes half to one and a half times `render` to make (in turn).
    #[allow(clippy::too_many_arguments)]
    fn sim(
        dev: Dev,
        hz: f64,
        render: f64,
        jitter: f64,
        net: Net,
        secs: f64,
        holds: &[(f64, f64)],
        stalls: &[(f64, f64)],
        calm_from: f64,
    ) -> SimOut {
        let mut seed = 0x5eed_u32;
        let mut random = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 8) as f64 / (1u32 << 24) as f64
        };
        let fps = model2::pacing::FPS;
        let mut q = Queue { rate: dev.rate, target: AUDIO_TARGET_START, prime: 1.0, ..Queue::default() };
        let (mut aim, mut pace, mut feed) = (Aim::default(), Pace::default(), NetFeed::default());
        match net {
            Net::Single => {}
            // The floor the device's pull gives, fixed: `Aim` with no spikes.
            Net::NoSpikes => aim.set_net(Some(net_floor(dev.calls as f64 * dev.frames as f64 / dev.rate))),
            Net::On => aim.set_net(None),
        }
        let net = net != Net::Single;
        if net {
            pace.set_net(Some(NET_PITCH_CAP_CENTS));
        }
        q.target = aim.target();
        let mut out = vec![0f32; dev.frames * 2];
        let beat = 1.0 / hz;
        let (mut t_cb, mut burst_at, mut call, mut t_rd) = (0.0f64, 0.0f64, 0usize, beat);
        let (mut rd_beat, mut rd_last) = (beat, 0.0f64);
        let (mut step, mut owed, mut part) = (1.0f64, 0.0f64, 0.0f64);
        let (mut held_b, mut bounds) = (0u64, 0u64);
        let mut r = SimOut { low_ms: f64::INFINITY, ..SimOut::default() };
        let (mut area, mut area_t, mut last_t) = (0.0f64, 0.0f64, 0.0f64);
        let steady = |t: f64| t >= 20.0 && !holds.iter().chain(stalls).any(|h| t >= h.0 && t < h.0 + h.1 + 10.0);
        let mut back_at: Option<f64> = None;
        let mut making = std::collections::VecDeque::<(f64, usize)>::new();
        let max = (AUDIO_MAX * dev.rate) as usize * 2;
        while t_rd < secs {
            let made_at = making.front().map_or(f64::INFINITY, |m| m.0);
            let t = t_cb.min(t_rd).min(made_at);
            let queued = q.samples.len() as f64 / 2.0 / dev.rate;
            if steady(last_t) {
                area += queued * (t - last_t);
                area_t += t - last_t;
            }
            last_t = t;
            if made_at <= t_cb.min(t_rd) {
                let (_, n) = making.pop_front().unwrap();
                q.samples.extend(std::iter::repeat_n(0.5f32, 2 * n));
                let excess = q.samples.len().saturating_sub(max);
                q.samples.drain(..excess);
                continue;
            }
            if t_cb <= t_rd {
                let primed = q.primed;
                pull(&mut q, &mut out, 2, |v| v, t_cb);
                if primed && q.primed && steady(t_cb) {
                    r.low_ms = r.low_ms.min(q.samples.len() as f64 / 2.0 / dev.rate * 1000.0);
                }
                call += 1;
                if call < dev.calls {
                    t_cb += 0.0001 + if jitter > 0.0 { random() * 0.0004 } else { 0.0 };
                } else {
                    call = 0;
                    burst_at += dev.every;
                    t_cb = (burst_at + random() * jitter).max(t_cb + 0.0001);
                }
                continue;
            }
            // A redraw: the frames that fell due outside the holds run.
            let dt = t_rd - rd_last;
            let (from, to) = (rd_last, t_rd);
            let held_time: f64 = holds.iter().map(|h| (to.min(h.0 + h.1) - from.max(h.0)).max(0.0)).sum();
            owed += (dt - held_time) * fps;
            let ran = owed.floor();
            owed -= ran;
            let now = holds.iter().find(|h| to >= h.0 && to < h.0 + h.1).map(|h| (to - h.0) * fps);
            let ended = holds
                .iter()
                .filter(|h| h.0 + h.1 > from && h.0 + h.1 <= to)
                .map(|h| h.1 * fps)
                .fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))));
            let held_frames = now.into_iter().chain(ended).reduce(f64::max);
            held_b += holds.iter().filter(|h| h.0 >= from && h.0 < to).count() as u64;
            bounds += ran as u64;
            part += ran / fps / step * dev.rate;
            let n = part.floor();
            part -= n;
            if n > 0.0 {
                let took = if jitter > 0.0 { render * (0.5 + random()) } else { render };
                let after = making.back().map_or(0.0, |m| m.0);
                making.push_back(((t_rd + took).max(after), n as usize));
            }
            let due = dt * fps;
            let fed = if net {
                let f = feed.feed_longest(dt, ran, due, now, held_frames);
                pace.set_net_slow(feed.steady());
                f
            } else {
                kept_feed(due, 0.0)
            };
            let in_flight = making.iter().map(|m| m.1).sum::<usize>() as f64 / dev.rate;
            let queued = q.samples.len() as f64 / 2.0 / dev.rate + in_flight;
            let dev_now = q.device.clone();
            let (target, s) = steer(&mut aim, &mut pace, &dev_now, queued, 1.0, dt, fed, due);
            q.target = target;
            if let Some(s) = s {
                step = s;
            }
            if net {
                aim.net_tick(dt, held_frames, (held_b, bounds), q.underruns);
            }
            if t_rd >= calm_from {
                let at_floor = (aim.target() - aim.floor()).abs() < 0.001 && !aim.spike();
                back_at = match (at_floor, back_at) {
                    (true, None) => Some(t_rd),
                    (true, b) => b,
                    (false, _) => None,
                };
            }
            rd_last = t_rd;
            rd_beat += beat;
            t_rd = (rd_beat + random() * jitter).max(t_rd + 0.0005);
            // A stall that starts before the next redraw: that redraw comes `st.1` after
            // this one, and the beat goes on from there.
            if let Some(st) = stalls.iter().find(|st| st.0 >= rd_last && st.0 < t_rd) {
                t_rd = rd_last + st.1;
                while rd_beat <= t_rd {
                    rd_beat += beat;
                }
            }
        }
        r.underruns = q.underruns;
        r.steady_ms = area / area_t.max(1e-9) * 1000.0;
        r.target_ms = aim.target() * 1000.0;
        r.floor_ms = aim.floor() * 1000.0;
        r.back_after = back_at.map(|b| b - calm_from);
        r
    }

    /// Holds at random times (every 4 to 12 s from 15 s on) of 1, 2 or 3 frames, and one
    /// of 57 ms every minute (a machine's own stall in the owner's third race).
    fn random_holds(secs: f64, seed: u32) -> Vec<(f64, f64)> {
        let mut seed = seed;
        let mut random = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 8) as f64 / (1u32 << 24) as f64
        };
        let (mut t, mut holds, mut minute) = (15.0, vec![], 1.0);
        while t < secs - 5.0 {
            let frames = 1.0 + (random() * 3.0).floor();
            if t >= minute * 60.0 {
                holds.push((t, 0.057));
                minute += 1.0;
            } else {
                holds.push((t, frames / model2::pacing::FPS));
            }
            t += 4.0 + random() * 8.0;
        }
        holds
    }

    /// A stretch of trouble (race 2's pattern, drawn out): from `from` for `secs`, holds of
    /// 3 to 6 frames, 0.6 to 1.4 s apart.
    fn trouble(from: f64, secs: f64, seed: u32) -> Vec<(f64, f64)> {
        let mut seed = seed;
        let mut random = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 8) as f64 / (1u32 << 24) as f64
        };
        let (mut t, mut holds) = (from, vec![]);
        while t < from + secs {
            let frames = 3.0 + (random() * 4.0).floor();
            holds.push((t, frames / model2::pacing::FPS));
            t += frames / model2::pacing::FPS + 0.6 + random() * 0.8;
        }
        holds
    }

    /// The sound thread's time to make a redraw's audio, in the model sessions (assumed:
    /// it is not measured in the players' logs).
    const RENDER: f64 = 0.006;
    /// How late a callback or a redraw comes in the model sessions that jitter (seconds).
    const JITTER: f64 = 0.002;

    const CASES: [(&str, Dev, f64); 6] = [
        ("PipeWire 2x512 60 Hz", PIPEWIRE, 60.0),
        ("PipeWire 2x512 120 Hz", PIPEWIRE, 120.0),
        ("PipeWire 2048 60 Hz", PIPEWIRE_2048, 60.0),
        ("PipeWire 2048 120 Hz", PIPEWIRE_2048, 120.0),
        ("CoreAudio 1024 44.1k 60 Hz", COREAUDIO, 60.0),
        ("CoreAudio 1024 44.1k 120 Hz", COREAUDIO, 120.0),
    ];

    #[test]
    fn the_device_pull_joins_callbacks_back_to_back_and_the_low_point_is_after_them() {
        let mut d = Device::default();
        // The stream's start: a whole buffer at once, then the device's own rhythm.
        d.callback(0.0, 0.085);
        let mut t = 0.0;
        for _ in 0..200 {
            t += 0.0213;
            d.callback(t, 0.0107);
            d.left(0.05);
            d.callback(t + 0.0001, 0.0107);
            d.left(0.04);
        }
        assert!((d.burst() - 0.0213).abs() < 1e-4, "{}", d.burst());
        assert!((d.period() - 0.0107).abs() < 1e-4, "{}", d.period());
        assert_eq!(d.low_point(), Some(0.04));
        assert_eq!(d.news().map(|n| n.1), Some(2));
        assert_eq!(d.news(), None, "told once");
        // Callbacks 2 ms or more apart are pulls of their own.
        let mut d = Device::default();
        for i in 0..200 {
            d.callback(i as f64 * 0.0107, 0.0107);
        }
        assert!((d.burst() - 0.0107).abs() < 1e-4, "{}", d.burst());
    }

    #[test]
    fn a_device_whose_callbacks_come_every_2_ms_or_less_pulls_one_callback_at_a_time() {
        // PipeWire or JACK at 64, 96 and 128 frames (1.3, 2.0 and 2.7 ms at 48 kHz), for
        // 10 s on the callbacks' own clock: each callback is a pull of its own (joined
        // to the one before, a 64-frame device's pull grew without end, 9 s after 10 s),
        // and the log is told of it once.
        for frames in [64.0, 96.0, 128.0] {
            let period = frames / 48000.0;
            let mut d = Device::default();
            let (mut t, mut told) = (0.0, 0);
            while t < 10.0 {
                d.callback(t, period);
                d.left(0.04);
                told += usize::from(d.news().is_some());
                t += period;
            }
            assert!((d.burst() - period).abs() < 1e-6, "{frames} frames: pull {} ms", d.burst() * 1000.0);
            assert_eq!(told, 1, "{frames} frames");
        }
    }

    #[test]
    fn sound_on_a_low_latency_device_keeps_its_latency() {
        // A single-player game on a 64- and a 128-frame device, callbacks and redraws
        // jittered by 0.5 ms: the target stays at the 50 ms floor (it went to 150 ms when
        // every callback was joined into one pull), no underrun. A network game: the floor
        // is a callback or two over a frame, a 3-frame hold and the margin (77 ms).
        let lowest = (1.0 + NET_FLOOR_HOLD_FRAMES) / model2::pacing::FPS + NET_MARGIN;
        let mut fails = vec![];
        for (name, dev) in [("64 frames", QUANTUM_64), ("128 frames", QUANTUM_128)] {
            let s = sim(dev, 60.0, RENDER, 0.0005, Net::Single, 60.0, &[], &[], 60.0);
            let n = sim(dev, 60.0, RENDER, 0.0005, Net::On, 60.0, &[], &[], 60.0);
            eprintln!(
                "{name}: single player target {:.1} ms, {} underruns; network floor {:.1} ms, {} underruns",
                s.target_ms, s.underruns, n.floor_ms, n.underruns
            );
            if s.target_ms > AUDIO_TARGET * 1000.0 + 1.0 || s.underruns > 0 {
                fails.push(format!("{name}: target {:.1} ms, {} underruns", s.target_ms, s.underruns));
            }
            if n.floor_ms > lowest * 1000.0 + 6.0 || n.underruns > 0 {
                fails.push(format!("{name}: network floor {:.1} ms, {} underruns", n.floor_ms, n.underruns));
            }
        }
        assert!(fails.is_empty(), "{fails:?}");
    }

    #[test]
    fn a_queue_primed_again_forgets_the_low_point_of_the_dry_callback() {
        let mut q = Queue { rate: 1000.0, target: 0.1, prime: 1.0, ..Queue::default() };
        let mut out = [0f32; 20];
        q.samples.extend(std::iter::repeat_n(0.5, 200));
        pull(&mut q, &mut out, 2, |v| v, 0.0);
        // Runs dry: the 90 frames left go, and nothing is left.
        let mut big = [0f32; 400];
        pull(&mut q, &mut big, 2, |v| v, 0.01);
        assert_eq!(q.underruns, 1);
        // Primed again with 150 frames, 140 left after the callback: that is the low point,
        // not the dry callback's nothing (the level would read 0 for up to a second and
        // trim the pitch its full 3% with the queue already full), nor the 90 ms before.
        q.samples.extend(std::iter::repeat_n(0.5, 300));
        pull(&mut q, &mut out, 2, |v| v, 0.02);
        assert!(q.primed);
        let low = q.device.low_point().unwrap();
        assert!((low - 0.14).abs() < 1e-9, "{low}");
    }

    #[test]
    fn a_one_off_catch_up_pull_is_logged_rising_and_not_at_every_millisecond_it_fades() {
        // PipeWire's 1024 quantum (two callbacks back to back), and at 20 s the callback
        // thread held up and caught up: six callbacks back to back. The floor rises with
        // that pull, and fades back over `BURST_MEMORY`: the log hears of the rise and of
        // falls of 5 ms, not of each millisecond (about 30 lines before).
        let mut dev = Device::default();
        let mut aim = Aim::default();
        aim.set_net(None);
        let (period, dt) = (512.0 / 48000.0, 1.0 / 60.0);
        let (mut t_cb, mut t, mut b) = (0.0, 0.0, (0u64, 0u64));
        let mut lines = vec![];
        let mut caught_up = false;
        while t < 200.0 {
            while t_cb <= t {
                let calls = if !caught_up && t_cb >= 20.0 {
                    caught_up = true;
                    6
                } else {
                    2
                };
                for k in 0..calls {
                    dev.callback(t_cb + k as f64 * 0.0001, period);
                }
                t_cb += 2.0 * period;
            }
            aim.redraw(dt, &dev);
            b.1 += 1;
            if let Some(c) = aim.net_tick(dt, None, b, 0) {
                lines.push(c);
            }
            t += dt;
        }
        let rises = lines.windows(2).filter(|w| w[1].0 > w[0].0).count();
        assert!(caught_up && rises == 1, "{lines:?}");
        assert!(lines.len() <= 12, "{} lines: {lines:?}", lines.len());
        let last = lines.last().unwrap().0;
        assert!((last - net_floor(2.0 * period)).abs() < FLOOR_LOG_FALL + 0.001, "{lines:?}");
    }

    #[test]
    fn network_sound_rides_out_holds_of_up_to_3_frames_with_any_device_and_redraw_rate() {
        // Ten minutes each, holds as `random_holds` (its 57 ms holds, 3.3 frames, each start
        // a spike), callbacks, redraws and the sound thread's work jittered (`JITTER`): no
        // underrun, and in steady play the low point holds a 3-frame hold (`net_floor`),
        // never under 10 ms, and no more than the margin (5 ms) over it.
        let secs = 600.0;
        let mut fails = vec![];
        for (i, (name, dev, hz)) in CASES.into_iter().enumerate() {
            let r = sim(dev, hz, RENDER, JITTER, Net::On, secs, &random_holds(secs, 7 + i as u32), &[], secs);
            let s = sim(dev, hz, RENDER, 0.0, Net::On, 120.0, &[], &[], 120.0);
            let j = sim(dev, hz, RENDER, JITTER, Net::On, 120.0, &[], &[], 120.0);
            eprintln!(
                "{name}: {} underruns with holds and jitter; steady {:.1} ms queued, low point {:.1} ms, floor {:.1} ms; jittered {:.1} ms, low point {:.1} ms",
                r.underruns, s.steady_ms, s.low_ms, s.floor_ms, j.steady_ms, j.low_ms
            );
            if r.underruns > 0 || s.underruns > 0 || j.underruns > 0 {
                fails.push(format!(
                    "{name}: {} underruns with holds, {} steady, {} steady with jitter",
                    r.underruns, s.underruns, j.underruns
                ));
            }
            // Held where the floor puts it (a hold and the margin), not by the queue's peak:
            // read just after a redraw's audio went in, the peak held the low point up to
            // 16 ms higher than it needs to be with the larger pulls and at 120 Hz.
            let hold = NET_FLOOR_HOLD_FRAMES / model2::pacing::FPS * 1000.0;
            if s.low_ms < 10.0 || s.low_ms < hold || s.low_ms > NET_LOW * 1000.0 + 5.0 {
                fails.push(format!("{name}: low point {:.1} ms", s.low_ms));
            }
        }
        assert!(fails.is_empty(), "{fails:?}");
    }

    #[test]
    fn a_burst_of_holds_runs_dry_once_at_most_and_the_aim_is_back_at_the_floor_soon_after() {
        // 200 ms of Wi-Fi trouble at 60 s: four holds of 2 frames a frame apart, and one
        // 200 ms hold. At most one underrun; the queue's aim is back at the floor within
        // 30 s of the calm.
        let f = 1.0 / model2::pacing::FPS;
        let bursts = [
            ("four 2-frame holds", (0..4).map(|k| (60.0 + k as f64 * 3.0 * f, 2.0 * f)).collect::<Vec<_>>()),
            ("one 200 ms hold", vec![(60.0, 0.2)]),
        ];
        let mut fails = vec![];
        for (name, dev, hz) in CASES {
            for (what, holds) in &bursts {
                let r = sim(dev, hz, RENDER, JITTER, Net::On, 120.0, holds, &[], 60.2);
                eprintln!(
                    "{name}, {what}: {} underruns, aim back at the floor {:?} s after the calm ({:.1} ms, floor {:.1} ms)",
                    r.underruns, r.back_after, r.target_ms, r.floor_ms
                );
                if r.underruns > 1 || r.back_after.is_none_or(|b| b > 30.0) {
                    fails.push(format!("{name}, {what}: {} underruns, back after {:?}", r.underruns, r.back_after));
                }
            }
        }
        assert!(fails.is_empty(), "{fails:?}");
    }

    #[test]
    fn a_machines_own_57_ms_stall_is_ridden_out_unless_a_hold_came_just_before() {
        // The owner's third race: the host's 57 ms was a redraw gap of its own (its frames
        // caught up at the redraw after; no hold, so no spike), while the other machine
        // was held for it. One every 20 s for five minutes, jittered: no underrun (the low
        // point's 3 frames and 10 ms are 62 ms; the stall and the sound thread's work 60
        // to 66 ms, as the redraws fall). Half a second after a hold of 3 frames, not yet
        // given back by the trim (about 15 ms of its 52), the two are more than the floor
        // covers: 6 to 10 of the 14 ran dry (printed, not judged).
        let stalls: Vec<_> = (1..15).map(|k| (20.0 * k as f64, 0.057)).collect();
        let f = 1.0 / model2::pacing::FPS;
        let after_hold: Vec<_> = stalls.iter().map(|s| (s.0 - 0.5, 3.0 * f)).collect();
        let mut fails = vec![];
        for (name, dev, hz) in CASES {
            let r = sim(dev, hz, RENDER, JITTER, Net::On, 300.0, &[], &stalls, 300.0);
            let h = sim(dev, hz, RENDER, JITTER, Net::On, 300.0, &after_hold, &stalls, 300.0);
            eprintln!(
                "{name}: 14 stalls of 57 ms: {} underruns; each half a second after a 3-frame hold: {}",
                r.underruns, h.underruns
            );
            if r.underruns > 0 {
                fails.push(format!("{name}: {} underruns", r.underruns));
            }
        }
        assert!(fails.is_empty(), "{fails:?}");
    }

    #[test]
    fn a_spike_runs_the_queue_dry_fewer_times_in_a_stretch_of_trouble() {
        // 10 s of holds of 3 to 6 frames, 0.6 to 1.4 s apart, from 60 s. Each takes 52 to
        // 104 ms of audio for good (the frames' schedule moves on), more than the 3%
        // trim gives back between them (18 to 42 ms), so the queue runs dry with or
        // without the spike. With it, the queue re-primes to a deeper target and runs dry
        // fewer times: 2 to 4 a case where the floor fixed with no spike gives 3 to 6
        // (17 against 27 over the six cases).
        let mut fails = vec![];
        for (i, (name, dev, hz)) in CASES.into_iter().enumerate() {
            let holds = trouble(60.0, 10.0, 3 + i as u32);
            let on = sim(dev, hz, RENDER, JITTER, Net::On, 90.0, &holds, &[], 90.0);
            let off = sim(dev, hz, RENDER, JITTER, Net::NoSpikes, 90.0, &holds, &[], 90.0);
            eprintln!(
                "{name}, {} holds in 10 s: {} underruns with the spike, {} without",
                holds.len(),
                on.underruns,
                off.underruns
            );
            if on.underruns > 4 || on.underruns >= off.underruns {
                fails.push(format!("{name}: {} underruns with the spike, {} without", on.underruns, off.underruns));
            }
        }
        assert!(fails.is_empty(), "{fails:?}");
    }

    #[test]
    fn single_player_sound_keeps_its_latency_and_runs_steady() {
        // The same devices in a single-player game, and redraws at 30 Hz: no underrun in
        // steady play, and the target holds the redraw gap with its headroom, a whole pull
        // of the device and a callback more (two 512-frame callbacks were taken for one
        // pull of 10.7 ms, so the target came 10.7 ms short of that).
        let mut fails = vec![];
        let s = sim(PIPEWIRE, 30.0, RENDER, 0.0, Net::Single, 60.0, &[], &[], 60.0);
        let want = (GAP_HEADROOM / 30.0 + 2.0 * 512.0 / 48000.0 + 512.0 / 48000.0) * 1000.0;
        eprintln!(
            "PipeWire 2x512 30 Hz, single player: target {:.1} ms (want {want:.1}), {} underruns",
            s.target_ms, s.underruns
        );
        if s.target_ms < want - 0.5 || s.underruns > 0 {
            fails.push(format!("30 Hz: target {:.1} ms, {} underruns", s.target_ms, s.underruns));
        }
        for (name, dev, hz) in CASES {
            let s = sim(dev, hz, RENDER, JITTER, Net::Single, 120.0, &[], &[], 120.0);
            eprintln!(
                "{name}, single player: steady {:.1} ms queued, low point {:.1} ms, {} underruns",
                s.steady_ms, s.low_ms, s.underruns
            );
            if s.underruns > 0 || s.low_ms < 5.0 {
                fails.push(format!("{name}: {} underruns, low point {:.1} ms", s.underruns, s.low_ms));
            }
        }
        assert!(fails.is_empty(), "{fails:?}");
    }

    #[test]
    fn a_spike_deepens_the_aim_and_a_calm_brings_it_back_to_the_floor() {
        // A device that pulls 1024 frames at 48 kHz at once: the floor holds that pull, a
        // frame and a hold of 3 frames with 10 ms to spare.
        let mut dev = Device::default();
        for i in 0..400 {
            dev.callback(i as f64 * 0.02133, 0.01067);
            dev.callback(i as f64 * 0.02133 + 0.0001, 0.01067);
        }
        let fps = model2::pacing::FPS;
        assert!((net_floor(dev.burst()) - (0.02133 + 4.0 / fps + NET_MARGIN)).abs() < 1e-4);
        let start = || {
            let mut aim = Aim::default();
            aim.set_net(None);
            aim
        };
        // Once a redraw at 60 Hz for `secs` from `t`: `held(redraw)` gives the hold now (frames)
        // and whether a boundary was held; underruns as `under`. Returns the changes.
        let run =
            |aim: &mut Aim, secs: f64, b: &mut (u64, u64), under: u64, held: &dyn Fn(usize) -> (Option<f64>, bool)| {
                let mut changes = vec![];
                for i in 0..(secs * 60.0) as usize {
                    aim.redraw(1.0 / 60.0, &dev);
                    let (h, hb) = held(i);
                    b.1 += 1;
                    b.0 += u64::from(hb);
                    if let Some(c) = aim.net_tick(1.0 / 60.0, h, *b, under) {
                        changes.push(c);
                    }
                }
                changes
            };
        let calm = |_: usize| (None, false);
        let floor = net_floor(dev.burst());
        // The session's start: trouble is noted, not acted on; then the floor is told once.
        let mut aim = start();
        let mut b = (0, 0);
        assert!(run(&mut aim, 5.0, &mut b, 1, &|i| ((i == 60).then_some(5.0), i == 60)).is_empty());
        assert_eq!(aim.take_ignored().len(), 2, "the underrun and the hold, left out");
        let got = run(&mut aim, 10.0, &mut b, 1, &calm);
        assert_eq!(got.len(), 1);
        assert!((got[0].0 - floor).abs() < 1e-9 && (aim.floor() - floor).abs() < 1e-9, "{got:?}");
        // A boundary held in 90 (at most 2% of a second's): calm. One in 20 (5%): a spike, the aim 150 ms.
        assert!(run(&mut aim, 5.0, &mut b, 1, &|i| (None, i % 90 == 0)).is_empty());
        let got = run(&mut aim, 2.0, &mut b, 1, &|i| (None, i % 20 == 0));
        assert_eq!(got, vec![(AUDIO_TARGET_MAX, "over 3% of a second's boundaries held")]);
        assert_eq!(aim.floor(), AUDIO_TARGET_MAX);
        // Back at the floor 10 s after the last trouble, and the target follows it there.
        let got = run(&mut aim, 9.0, &mut b, 1, &calm);
        assert!(got.is_empty(), "{got:?}");
        let got = run(&mut aim, 2.0, &mut b, 1, &calm);
        assert_eq!(got, vec![(floor, "calm")]);
        run(&mut aim, 5.0, &mut b, 1, &calm);
        assert!((aim.target() - floor).abs() < 0.001, "{}", aim.target());
        // A hold of 3 frames is covered; one of more is a spike; so is an underrun.
        assert!(run(&mut aim, 2.0, &mut b, 1, &|i| ((i == 10).then_some(3.0), i == 10)).is_empty());
        let got = run(&mut aim, 2.0, &mut b, 1, &|i| ((i == 10).then_some(3.5), i == 10));
        assert_eq!(got, vec![(AUDIO_TARGET_MAX, "hold of over 3 frames")]);
        run(&mut aim, 12.0, &mut b, 1, &calm);
        assert_eq!(aim.floor(), floor);
        let got = run(&mut aim, 2.0, &mut b, 2, &calm);
        assert_eq!(got, vec![(AUDIO_TARGET_MAX, "audio underrun")]);
        // A floor fixed by a test: no spike.
        let mut aim = Aim::default();
        aim.set_net(Some(0.07));
        let mut b = (0, 0);
        assert!(run(&mut aim, 30.0, &mut b, 3, &|i| (Some(8.0), i % 10 == 0)).is_empty());
        assert_eq!(aim.floor(), 0.07);
    }
}
