//! The sound boards on their own thread, playing through the system's audio
//! API (cpal). The game sends commands in order over one channel, so a save
//! request sees the boards exactly as the machine is when it's made.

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
/// as far as it is deep (`NetFloor`: 58 ms to start, so the first hold of
/// roughly 60 to 100 ms after a quiet stretch can still run it dry once,
/// and then the floor rises), where following it as `Pace` follows a slow
/// geometrizer would bend the pitch down at every cluster of them. A hold that
/// lasts longer is followed, but the pitch goes no lower than
/// `NET_PITCH_CAP_CENTS`; a game that is steadily behind with nothing held
/// (a slow computer or peer: `NetFeed::steady`) is followed as in a
/// single-player game, without the cap.
pub const NET_SHORT_HOLD_FRAMES: f64 = 6.0;
/// The queue a network game's audio holds at the least (seconds) once
/// `NetFloor` has seen trouble: the time a short hold can run it down by,
/// with the redraw gaps' headroom.
pub const NET_AUDIO_TARGET: f64 = 0.08;

/// A network game's floor: it starts at `NET_FLOOR_BASE` and `NetFloor`
/// raises it to `NET_AUDIO_TARGET` on trouble (an underrun, a hold of more
/// than `NET_FLOOR_HOLD_FRAMES` frames), keeps it there for `NET_FLOOR_RAISED`
/// seconds after the last, then steps it down by `NET_FLOOR_STEP` after each
/// `NET_FLOOR_STEADY` quiet seconds, back to the base. An underrun outside a
/// long hold says the floor it came at is too shallow for this machine's
/// audio device: the floor never steps below one step above it again in the
/// session (a 58 ms floor ran dry every 150 s on a Linux PC, 2026-12-20).
pub const NET_FLOOR_BASE: f64 = 0.058;
pub const NET_FLOOR_HOLD_FRAMES: f64 = 3.0;
pub const NET_FLOOR_RAISED: f64 = 60.0;
pub const NET_FLOOR_STEADY: f64 = 30.0;
pub const NET_FLOOR_STEP: f64 = 0.010;
/// Seconds at the start of a session in which trouble is not counted: the
/// game start has the machines wait for each other and the audio device
/// start up (the network panel also holds its verdict for the first 10 s).
pub const NET_FLOOR_STARTUP: f64 = 10.0;

/// What `Sound` does with a network game's queue floor (seconds): a small
/// state machine driven by the time and the events. It only chooses the
/// floor; the queue reaches it as it reaches any target (`Sound::set_speed`:
/// the target eases over about half a second and the rate control nudges the
/// queue to it, never a jump), so a change is a gentle drift, not a pitch step.
#[derive(Clone, Debug)]
pub struct NetFloor {
    base: f64,
    raised: f64,
    floor: f64,
    /// Seconds (the clock given to `update`) of the last trouble, and of the last step down.
    trouble_at: f64,
    stepped_at: f64,
    underruns: u64,
    in_hold: bool,
    /// The lowest the floor steps down to: the base, raised past any floor
    /// that ran dry outside a long hold.
    least: f64,
    /// What the last change was for, for the log.
    pub reason: &'static str,
    /// Trouble left out at the start (seconds into the session, what), for the log.
    pub ignored: Vec<(f64, &'static str)>,
}

impl NetFloor {
    pub fn new(base: f64, raised: f64) -> NetFloor {
        NetFloor {
            base,
            raised,
            floor: base,
            trouble_at: f64::NEG_INFINITY,
            stepped_at: 0.0,
            underruns: 0,
            in_hold: false,
            least: base,
            reason: "",
            ignored: Vec::new(),
        }
    }

    pub fn floor(&self) -> f64 {
        self.floor
    }

    /// The lowest the floor steps down to now.
    #[cfg(test)]
    pub fn least(&self) -> f64 {
        self.least
    }

    /// At `now` seconds: the device's underruns so far and the network hold's
    /// length now in frames (None: not held). Returns the new floor when it changed.
    pub fn update(&mut self, now: f64, underruns: u64, held_frames: Option<f64>) -> Option<f64> {
        let long = held_frames.is_some_and(|h| h > NET_FLOOR_HOLD_FRAMES);
        let new_underrun = underruns > self.underruns;
        let trouble = new_underrun || (long && !self.in_hold);
        self.underruns = underruns;
        self.in_hold = long;
        if now < NET_FLOOR_STARTUP {
            if trouble {
                self.ignored.push((now, if new_underrun { "audio underrun" } else { "hold of over 3 frames" }));
            }
            return None;
        }
        let was = self.floor;
        if trouble {
            self.reason = if new_underrun { "audio underrun" } else { "hold of over 3 frames" };
            if new_underrun && !long {
                // Not a hold's doing: this machine needs more than the floor it ran dry at.
                self.least = (self.floor + NET_FLOOR_STEP).min(self.raised).max(self.least);
                if self.least > self.base {
                    self.reason = "audio underrun; the floor it ran dry at is not used again";
                }
            }
            self.trouble_at = now;
            self.floor = self.raised;
        } else if long {
            // A hold that goes on is still trouble: the raise is not over while it lasts.
            self.trouble_at = now;
        } else if self.floor > self.least
            && now - self.trouble_at >= NET_FLOOR_RAISED
            && now - self.stepped_at.max(self.trouble_at + NET_FLOOR_RAISED - NET_FLOOR_STEADY) >= NET_FLOOR_STEADY
        {
            self.floor = (self.floor - NET_FLOOR_STEP).max(self.least);
            self.reason = "calm";
            self.stepped_at = now;
        }
        if trouble {
            self.stepped_at = now;
        }
        (self.floor != was).then_some(self.floor)
    }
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

/// One frame's sound link bytes (as `Model2Bus::uart_log`) and the cycle
/// to render up to.
type Link = (Vec<(u64, bool, u8)>, u64);

enum Command {
    Link(Link),
    /// Reply with the boards' state.
    Save(mpsc::Sender<Vec<u8>>),
    /// Restore the boards' state (and drop queued audio); reply Ok or why not.
    Load(Vec<u8>, mpsc::Sender<Result<(), String>>),
    /// Mix in dB: sound board, music board.
    Mix(f32, f32),
    /// Left and right gain on everything the boards make (linked play:
    /// each machine's level and place in the mix).
    Gain(f32, f32),
}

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
    /// The device's callback period (seconds; the longest seen): the queue
    /// drains in steps this long (one before a gap ends, one more of slack),
    /// so it must hold two of them more than the gap.
    period: f64,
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
}

pub struct Sound {
    _stream: cpal::Stream,
    pub queue: Arc<Mutex<Queue>>,
    commands: mpsc::Sender<Command>,
    /// Output samples (44.1 kHz, since boot) the game asked for, and the
    /// boards have made.
    asked: u64,
    made: Arc<AtomicU64>,
    pub rate: u32,
    /// Game samples per real-time sample (f64 bits): the game's speed
    /// relative to real time, times the drift correction.
    ratio: Arc<AtomicU64>,
    /// The rate control: follows the game's actual pace, holds the queue
    /// at `AUDIO_TARGET`.
    pace: model2::pacing::Pace,
    /// The longest recent gap between redraws (seconds, decaying), and the
    /// queue target it sets.
    gap: f64,
    target: f64,
    /// The least the target is (`AUDIO_TARGET`; deeper in a network game).
    floor: f64,
    /// A network game's floor control, and its clock (the redraws' seconds).
    net_floor: Option<NetFloor>,
    clock: f64,
    /// The lowest and highest pitch the rate control set since the status
    /// line last took them (the step over the game's speed; 1: its own
    /// pitch), for the log (issue #24).
    pitch: Option<(f64, f64)>,
    /// The longest gap between redraws since the log last said (seconds).
    worst_gap: f64,
    /// What `pause` last told the device queue.
    paused: bool,
}

impl Drop for Sound {
    fn drop(&mut self) {
        watch::audio_closed();
    }
}

impl Sound {
    pub fn new(roms: &romset::RomSet, mix: (f32, f32)) -> Result<Sound, String> {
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
        let queue = Arc::new(Mutex::new(Queue {
            rate: rate as f64,
            target: AUDIO_TARGET_START,
            prime: prime_targets(),
            ..Queue::default()
        }));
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

        let (commands, rx) = mpsc::channel::<Command>();
        let made = Arc::new(AtomicU64::new(0));
        let mut live = model2::audio::Live::new(roms);
        live.set_mix(mix.0, mix.1);
        let ratio = Arc::new(AtomicU64::new(1f64.to_bits()));
        let (q, m, r) = (queue.clone(), made.clone(), ratio.clone());
        std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || {
                let mut pcm = Vec::new();
                // Game time at 44.1 kHz to the device rate.
                let base = model2::audio::RATE as f64 / rate as f64;
                let mut resampler = model2::audio::Resampler::default();
                let max = (AUDIO_MAX * rate as f64) as usize * 2;
                let mut gain = (1.0f32, 1.0f32);
                loop {
                    watch::idle!(watch::SOUND, "waiting for a command");
                    let Ok(command) = rx.recv() else { break };
                    watch::run!(watch::SOUND, "running a command");
                    match command {
                        Command::Link((bytes, until)) => {
                            pcm.clear();
                            live.feed(&bytes, until, &mut pcm);
                            if gain != (1.0, 1.0) {
                                for lr in pcm.as_chunks_mut::<2>().0 {
                                    lr[0] = (lr[0] as f32 * gain.0) as i16;
                                    lr[1] = (lr[1] as f32 * gain.1) as i16;
                                }
                            }
                            m.store(live.samples(), Ordering::Relaxed);
                            let step = base * f64::from_bits(r.load(Ordering::Relaxed));
                            let mut out = Vec::with_capacity(pcm.len() * 2);
                            resampler.run(&pcm, step, &mut out);
                            let mut q = q.lock().unwrap();
                            q.samples.extend(out);
                            let excess = q.samples.len().saturating_sub(max);
                            q.samples.drain(..excess);
                        }
                        Command::Save(reply) => {
                            let _ = reply.send(state::to_bytes(&live));
                        }
                        Command::Load(bytes, reply) => {
                            let result = model2::audio::load_state(&mut live, &bytes);
                            m.store(live.samples(), Ordering::Relaxed);
                            {
                                // Nothing queued: fill up to the target again before
                                // playing, not an underrun on the first callback.
                                let mut q = q.lock().unwrap();
                                q.samples.clear();
                                q.primed = false;
                            }
                            let _ = reply.send(result);
                        }
                        Command::Mix(sfx, music) => live.set_mix(sfx, music),
                        Command::Gain(l, r) => gain = (l, r),
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        watch::audio_opened();
        Ok(Sound {
            _stream: stream,
            queue,
            commands,
            asked: 0,
            made,
            rate,
            ratio,
            pace: Default::default(),
            gap: 0.0,
            target: AUDIO_TARGET_START,
            floor: AUDIO_TARGET,
            net_floor: None,
            clock: 0.0,
            worst_gap: 0.0,
            pitch: None,
            paused: false,
        })
    }

    /// The game stopped (the menu, photo mode) or runs again. Paused, the
    /// device queue is held as it is and silence plays, so the stream
    /// neither runs dry (an underrun, and a refill with the pitch bending
    /// to it at resume) nor loses its place.
    pub fn pause(&mut self, paused: bool) {
        if self.paused != paused {
            self.paused = paused;
            self.queue.lock().unwrap().paused = paused;
            if !paused {
                // The rate control's pace and queue levels are from before the
                // pause: start them again from the game's own speed.
                self.pace.reset();
            }
        }
    }

    /// This is a network game's audio: the queue is kept deeper (`NET_AUDIO_TARGET`)
    /// to ride out short holds for the other machines.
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
        match fixed {
            Some(ms) => self.floor = (ms / 1000.0).min(AUDIO_TARGET_MAX),
            None => {
                let nf = NetFloor::new(NET_FLOOR_BASE, NET_AUDIO_TARGET);
                self.floor = nf.floor();
                self.net_floor = Some(nf);
            }
        }
        self.target = self.target.max(self.floor);
        self.queue.lock().unwrap().target = self.target;
        self.pace.set_net(net_pitch_cap_cents());
        // `REMODEL_TEST_NET_TRIM=F` (test only): the trim below the target, 0.01 for the old 1%.
        if let Ok(v) = std::env::var("REMODEL_TEST_NET_TRIM") {
            match v.parse::<f64>() {
                Ok(t) if (0.0..=0.1).contains(&t) => self.pace.set_net_trim(t),
                _ => println!("REMODEL_TEST_NET_TRIM={v:?} is not a trim from 0 to 0.1 (0.03 is the default, 0.01 the old 1%): the default is used"),
            }
        }
    }

    /// A network game, once a redraw: `dt` seconds passed and the lockstep
    /// hold has lasted `held_frames` frames (None: not held). Returns the new
    /// floor (seconds) when it changed, for the log.
    pub fn net_floor_tick(&mut self, dt: f64, held_frames: Option<f64>) -> Option<(f64, &'static str)> {
        self.net_floor.as_ref()?;
        self.clock += dt;
        let underruns = self.queue.lock().unwrap().underruns;
        let nf = self.net_floor.as_mut()?;
        let new = nf.update(self.clock, underruns, held_frames)?;
        let reason = nf.reason;
        self.floor = new;
        Some((new, reason))
    }

    /// Trouble `net_floor_tick` left out as the session started, since last asked.
    pub fn take_ignored_trouble(&mut self) -> Vec<(f64, &'static str)> {
        self.net_floor.as_mut().map(|nf| std::mem::take(&mut nf.ignored)).unwrap_or_default()
    }

    /// Set the game's speed relative to real time (1 = exact), after `dt`
    /// seconds in which it ran `ran` frames of the `due` it should have:
    /// the audio plays at that speed, held at the queue target (`AUDIO_TARGET`,
    /// deeper while redraws come unevenly) and
    /// slowed with the game once it persistently can't keep it
    /// (`model2::pacing::Pace`).
    pub fn set_speed(&mut self, speed: f64, dt: f64, ran: f64, due: f64) {
        // Redraws that come further apart than usual (a slow draw, a frame
        // that takes several refreshes) need a deeper queue; the rate control's
        // patience scales with it.
        if dt > 0.0 && dt <= model2::pacing::Pace::GAP {
            self.gap = (self.gap * (-dt / GAP_MEMORY).exp()).max(dt);
            self.worst_gap = self.worst_gap.max(dt);
            let period = self.queue.lock().unwrap().period;
            let goal = (self.gap * GAP_HEADROOM + 2.0 * period).clamp(self.floor, AUDIO_TARGET_MAX);
            self.target += (goal - self.target) * (dt / TARGET_TAU).min(1.0);
            self.queue.lock().unwrap().target = self.target;
        }
        // A hitch (a driver or window-system stall) is a pause in the game,
        // not the game running slow: it would show to the rate control as a
        // few frames run of many due and drag the pitch down for seconds
        // after, so it is left to the queue.
        if dt > STALL {
            return;
        }
        let step = self.pace.update(dt, speed, ran, due, Some(self.queued()), self.target);
        self.ratio.store(step.to_bits(), Ordering::Relaxed);
        if speed > 0.0 {
            let p = step / speed;
            self.pitch = Some(self.pitch.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))));
        }
    }

    /// A network game's game is steadily slow (`NetFeed::steady`): its pitch
    /// follows it without the cap (`Pace::set_net_slow`).
    pub fn set_net_slow(&mut self, slow: bool) {
        self.pace.set_net_slow(slow);
    }

    /// The pitch's range since the last call, in cents from the game's own
    /// (None before the rate control has run).
    pub fn take_pitch(&mut self) -> Option<(f64, f64)> {
        self.pitch.take().map(|(lo, hi)| (1200.0 * lo.log2(), 1200.0 * hi.log2()))
    }

    /// The resampler's step now (1: the game at its own speed).
    pub fn step(&self) -> f64 {
        f64::from_bits(self.ratio.load(Ordering::Relaxed))
    }

    /// For the log: seconds in the device's queue alone, how long ago it last
    /// ran dry, and the longest redraw gap since this was last called
    /// (seconds). `queued` counts audio still being made too, and is read
    /// after the redraw's own audio went in, so it never shows the low point.
    pub fn dry_report(&mut self) -> (f64, Option<f64>, f64) {
        let q = self.queue.lock().unwrap();
        let in_queue = q.samples.len() as f64 / 2.0 / self.rate as f64;
        let ago = q.dry_at.map(|t| t.elapsed().as_secs_f64());
        drop(q);
        (in_queue, ago, std::mem::take(&mut self.worst_gap))
    }

    /// The performance overlay's audio facts (one lock): the queue's fill and
    /// aim, underruns since the device started, the resampler's step and
    /// the rates.
    pub fn overlay_facts(&self) -> crate::overlay::Audio {
        let (in_queue, underruns) = {
            let q = self.queue.lock().unwrap();
            (q.samples.len() as f64 / 2.0 / self.rate as f64, q.underruns)
        };
        crate::overlay::Audio {
            queued: in_queue + self.in_flight(),
            aim: self.target,
            underruns,
            ratio: self.step(),
            from: model2::audio::RATE,
            to: self.rate,
        }
    }

    /// Seconds of audio queued or still being made.
    pub fn queued(&self) -> f64 {
        let in_queue = self.queue.lock().unwrap().samples.len() as f64 / 2.0 / self.rate as f64;
        in_queue + self.in_flight()
    }

    /// Seconds of audio asked for and not yet made (no lock).
    fn in_flight(&self) -> f64 {
        self.asked.saturating_sub(self.made.load(Ordering::Relaxed)) as f64 / model2::audio::RATE as f64
    }

    /// Send the sound link bytes written since the last call.
    pub fn send(&mut self, bus: &mut model2::Model2Bus) {
        self.asked = (bus.now as u128 * model2::audio::RATE as u128 / model2::bus::CPU_HZ as u128) as u64;
        let _ = self.commands.send(Command::Link((std::mem::take(&mut bus.uart_log), bus.now)));
    }

    /// The boards' state, once they've caught up with everything sent.
    pub fn save(&self) -> Vec<u8> {
        let (tx, rx) = mpsc::channel();
        let _ = self.commands.send(Command::Save(tx));
        rx.recv().unwrap_or_default()
    }

    /// Restore the boards (for a machine just loaded at `bus`).
    pub fn load(&mut self, bytes: Vec<u8>, bus: &model2::Model2Bus) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        let _ = self.commands.send(Command::Load(bytes, tx));
        self.asked = (bus.now as u128 * model2::audio::RATE as u128 / model2::bus::CPU_HZ as u128) as u64;
        rx.recv().map_err(|_| "sound thread stopped".to_string())?
    }

    pub fn set_mix(&self, sfx: f32, music: f32) {
        let _ = self.commands.send(Command::Mix(sfx, music));
    }

    /// Scale the left and right output (1.0 each: as made).
    pub fn set_gain(&self, left: f32, right: f32) {
        let _ = self.commands.send(Command::Gain(left, right));
    }
}

/// Copy queued audio into a device buffer of `channels` channels.
fn fill<T: Copy>(q: &Mutex<Queue>, out: &mut [T], channels: usize, conv: impl Fn(f32) -> T) {
    watch::test_hang(&watch::AUDIO);
    watch::run!(watch::AUDIO, "in the audio callback");
    let mut q = q.lock().unwrap();
    q.period = q.period.max(out.len() as f64 / channels as f64 / q.rate);
    if q.paused {
        out.iter_mut().for_each(|s| *s = conv(0.0));
        return;
    }
    if !q.primed && (q.samples.len() / 2) as f64 >= q.target * q.rate * q.prime {
        q.primed = true;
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
    if dry {
        q.underruns += 1;
        q.dry_at = Some(std::time::Instant::now());
        q.primed = false;
    }
    watch::run!(watch::AUDIO, "waiting for the next audio callback");
}

#[cfg(test)]
mod tests {
    use super::*;
    use model2::pacing::Pace;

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
            let step = pace.update(dt, 1.0, ran, due, Some(NET_AUDIO_TARGET), NET_AUDIO_TARGET);
            lo = lo.min(step);
        }
        -1200.0 * lo.log2()
    }

    /// Drive a `NetFloor` once a second from `from` to `to`, with `events`
    /// (second, underruns so far, hold frames); the floors it returned.
    fn run_floor(nf: &mut NetFloor, from: u32, to: u32, ev: &[(u32, u64, Option<f64>)]) -> Vec<(u32, f64)> {
        let mut out = vec![];
        let mut u = 0;
        for t in from..to {
            let mut h = None;
            if let Some(&(_, uu, hh)) = ev.iter().find(|e| e.0 == t) {
                (u, h) = (uu, hh);
            }
            if let Some(f) = nf.update(t as f64, u.max(nf.underruns), h) {
                out.push((t, f));
            }
        }
        out
    }

    #[test]
    fn net_floor_raises_on_trouble_and_steps_back_down() {
        let mut nf = NetFloor::new(NET_FLOOR_BASE, NET_AUDIO_TARGET);
        // Quiet and short holds (3 frames) change nothing.
        assert!(run_floor(&mut nf, 0, 120, &[(10, 0, Some(3.0))]).is_empty());
        assert_eq!(nf.floor(), NET_FLOOR_BASE);
        // An underrun raises it at once; nothing else for a minute, then 10 ms steps every 30 s.
        let got = run_floor(&mut nf, 120, 400, &[(130, 1, None)]);
        let at: Vec<u32> = got.iter().map(|g| g.0).collect();
        assert_eq!(got[0], (130, NET_AUDIO_TARGET));
        // It ran dry at the base, so it stops one step above it.
        assert_eq!(at, vec![130, 190, 220]);
        assert!((nf.floor() - (NET_FLOOR_BASE + NET_FLOOR_STEP)).abs() < 1e-9);
        assert!(got.windows(2).all(|w| (w[0].1 - w[1].1).abs() <= NET_FLOOR_STEP + 1e-9 || w[1].1 == NET_AUDIO_TARGET));
        assert!(got.iter().all(|g| g.1 >= NET_FLOOR_BASE && g.1 <= NET_AUDIO_TARGET));
    }

    #[test]
    fn net_floor_does_not_step_back_below_a_floor_that_ran_dry() {
        // The 2026-12-20 race: after each underrun the floor stepped 80 -> 70 -> 60 -> 58 ms
        // and the device ran dry at 58 again, every 150 s. Now it stops at 68 after the first.
        let mut nf = NetFloor::new(NET_FLOOR_BASE, NET_AUDIO_TARGET);
        let got = run_floor(&mut nf, 0, 400, &[(40, 1, None)]);
        assert_eq!(got[0], (40, NET_AUDIO_TARGET));
        assert!((nf.least() - (NET_FLOOR_BASE + NET_FLOOR_STEP)).abs() < 1e-9);
        assert!((nf.floor() - nf.least()).abs() < 1e-9, "{got:?}");
        assert!(got.iter().all(|g| g.1 >= nf.least() - 1e-9), "{got:?}");
        assert_eq!(nf.reason, "calm");
        // Dry again at 68: one more step up.
        run_floor(&mut nf, 400, 800, &[(410, 2, None)]);
        assert!((nf.floor() - (NET_FLOOR_BASE + 2.0 * NET_FLOOR_STEP)).abs() < 1e-9);
        // Never above the raised floor, however often it runs dry.
        for (i, t) in (800..1400).step_by(100).enumerate() {
            run_floor(&mut nf, t, t + 100, &[(t + 1, 3 + i as u64, None)]);
        }
        assert!(nf.least() <= NET_AUDIO_TARGET + 1e-9);
        // An underrun inside a long hold is the hold's doing: it raises the floor
        // for a while but the floor still steps back to the base.
        let mut nf = NetFloor::new(NET_FLOOR_BASE, NET_AUDIO_TARGET);
        run_floor(&mut nf, 0, 400, &[(40, 0, Some(9.0)), (41, 1, Some(10.0)), (42, 1, None)]);
        assert_eq!(nf.least(), NET_FLOOR_BASE);
        assert_eq!(nf.floor(), NET_FLOOR_BASE);
    }

    #[test]
    fn net_floor_ignores_trouble_while_the_session_starts() {
        let mut nf = NetFloor::new(NET_FLOOR_BASE, NET_AUDIO_TARGET);
        // A game-start hold and an underrun in the first seconds change nothing, and a
        // hold that goes on past the start is not counted as a new one.
        let got = run_floor(&mut nf, 0, 30, &[(3, 0, Some(9.0)), (4, 1, None), (9, 1, Some(5.0)), (10, 1, Some(6.0))]);
        assert!(got.is_empty(), "{got:?}");
        assert_eq!(nf.floor(), NET_FLOOR_BASE);
        // The same after it does.
        assert_eq!(run_floor(&mut nf, 30, 40, &[(33, 2, None)]), vec![(33, NET_AUDIO_TARGET)]);
        assert!(nf.reason.starts_with("audio underrun"), "{}", nf.reason);
    }

    #[test]
    fn net_floor_counts_a_hold_that_ended_between_redraws() {
        // The caller gives the longest hold that completed since the last redraw as a
        // hold length for that redraw: a 4-frame one is trouble, a 3-frame one is not.
        let mut nf = NetFloor::new(NET_FLOOR_BASE, NET_AUDIO_TARGET);
        assert!(run_floor(&mut nf, 0, 40, &[(20, 0, Some(3.0))]).is_empty());
        assert_eq!(run_floor(&mut nf, 40, 50, &[(45, 0, Some(4.0))]), vec![(45, NET_AUDIO_TARGET)]);
        assert_eq!(nf.reason, "hold of over 3 frames");
    }

    #[test]
    fn net_floor_long_hold_raises_and_more_trouble_extends() {
        let mut nf = NetFloor::new(NET_FLOOR_BASE, NET_AUDIO_TARGET);
        let got = run_floor(&mut nf, 0, 50, &[(15, 0, Some(4.0))]);
        assert_eq!(got, vec![(15, NET_AUDIO_TARGET)]);
        // Another hold 50 s later: the minute starts again, so no step down at 65.
        let got = run_floor(&mut nf, 50, 120, &[(55, 0, Some(9.0)), (56, 0, Some(10.0))]);
        assert!(got.iter().all(|g| g.0 >= 116), "{got:?}");
        assert_eq!(got[0], (116, NET_AUDIO_TARGET - NET_FLOOR_STEP));
    }

    #[test]
    fn net_floor_never_leaves_its_bounds() {
        let mut nf = NetFloor::new(NET_FLOOR_BASE, NET_AUDIO_TARGET);
        for t in 0..2000u32 {
            let u = (t / 7) as u64 * u64::from(t % 3 == 0);
            nf.update(t as f64, u, (t % 11 == 0).then_some(8.0));
            assert!((NET_FLOOR_BASE..=NET_AUDIO_TARGET).contains(&nf.floor()));
        }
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
                let q = if (300..400).contains(&i) { NET_AUDIO_TARGET * 0.4 } else { NET_AUDIO_TARGET };
                lo = lo.min(1200.0 * pace.update(dt, 1.0, ran, 1.0, Some(q), NET_AUDIO_TARGET).log2());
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
        // 80 ms target a raised floor gives (a hold over `NET_FLOOR_HOLD_FRAMES` raises it,
        // so 4-frame holds always run there), and 2- and 3-frame ones against the 58 ms a
        // session starts with (4-frame holds are deeper than that queue and raise the
        // floor), and 3% held with one-frame holds. The 1% trim ran dry from about 1%;
        // the trim of twice the offset below the target, up to 3%, balances them all.
        let mut cases = vec![];
        for frames in [2, 3, 4] {
            for share in [0.005, 0.01, 0.02] {
                cases.push((NET_AUDIO_TARGET, share, frames));
                if frames < 4 {
                    cases.push((NET_FLOOR_BASE, share, frames));
                }
            }
        }
        cases.extend([(NET_AUDIO_TARGET, 0.03, 1), (NET_FLOOR_BASE, 0.03, 1)]);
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
            let (mut q, mut under, mut lo) = (NET_AUDIO_TARGET, 0, 0.0f64);
            for i in 0..60 * 60 {
                let ran = feed.feed(dt, due * 0.9, due, None);
                if exempt {
                    pace.set_net_slow(feed.steady());
                }
                let step = pace.update(dt, 1.0, ran, due, Some(q), NET_AUDIO_TARGET);
                q += ran / model2::pacing::FPS / step - dt;
                if q < 0.0 {
                    q = NET_AUDIO_TARGET;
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
        assert!(under > 10, "{under} underruns without the exemption");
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
}
