//! The launcher's and menus' sounds: six short ones, made here from a few
//! sines and triangles and a little noise (nothing sampled, no files), and
//! played on a stream of their own on the same output the games use. With no
//! output, or `--no-sound`, or the setting off, they are simply not heard.

use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The stream is closed after this long without a sound.
#[cfg(not(test))]
const IDLE: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// The choice moved.
    Move,
    /// Another place or tab.
    Section,
    /// Something was chosen.
    Select,
    Back,
    /// A press with nowhere to go.
    End,
    /// A game starts.
    Start,
}

impl Cue {
    #[cfg(test)]
    pub const ALL: [Cue; 6] = [Cue::Move, Cue::Section, Cue::Select, Cue::Back, Cue::End, Cue::Start];
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Triangle,
    Square,
}

/// A tone from `from` to `to` Hz over `secs`, at `gain`, `at` seconds in:
/// up in 6 ms, then dying away.
struct Tone {
    wave: Wave,
    from: f32,
    to: f32,
    secs: f32,
    gain: f32,
    at: f32,
}

fn tone(wave: Wave, from: f32, to: f32, secs: f32, gain: f32, at: f32) -> Tone {
    Tone { wave, from, to, secs, gain, at }
}

fn tones(cue: Cue) -> Vec<Tone> {
    use Wave::{Sine, Square, Triangle};
    match cue {
        Cue::Move => vec![tone(Triangle, 1250.0, 900.0, 0.035, 0.045, 0.0)],
        Cue::Section => vec![tone(Sine, 196.0, 294.0, 0.2, 0.05, 0.0)],
        Cue::Select => {
            vec![tone(Triangle, 660.0, 660.0, 0.06, 0.06, 0.0), tone(Triangle, 990.0, 990.0, 0.1, 0.06, 0.06)]
        }
        Cue::Back => vec![tone(Triangle, 560.0, 380.0, 0.09, 0.06, 0.0)],
        Cue::End => vec![tone(Square, 150.0, 120.0, 0.07, 0.03, 0.0)],
        Cue::Start => [330.0, 440.0, 660.0, 880.0]
            .into_iter()
            .enumerate()
            .map(|(i, f)| tone(Triangle, f, f, 0.09, 0.055, i as f32 * 0.075))
            .collect(),
    }
}

/// A rush of noise under a sound: (seconds, gain, the band it sweeps).
fn hiss(cue: Cue) -> Option<(f32, f32, f32, f32)> {
    match cue {
        Cue::Section => Some((0.2, 0.04, 500.0, 2600.0)),
        Cue::Start => Some((0.6, 0.045, 400.0, 5000.0)),
        _ => None,
    }
}

/// `cue` as mono samples at `rate`.
pub fn synth(cue: Cue, rate: u32) -> Vec<f32> {
    let r = rate as f32;
    let tones = tones(cue);
    let hiss = hiss(cue);
    let secs = tones.iter().map(|t| t.at + t.secs).chain(hiss.map(|h| h.0)).fold(0.0f32, f32::max);
    let mut out = vec![0.0; (secs * r).ceil() as usize + 1];
    for t in tones {
        let mut phase = 0.0f32;
        let first = (t.at * r) as usize;
        for i in 0..(t.secs * r) as usize {
            let at = i as f32 / r;
            let part = at / t.secs;
            phase = (phase + t.from * (t.to / t.from).powf(part) / r).fract();
            let wave = match t.wave {
                Wave::Sine => (phase * TAU).sin(),
                Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                Wave::Square => {
                    if phase < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
            };
            let rise = (at / 0.006).min(1.0);
            // (To a thousandth of its height by its end, then eased to nothing.)
            let fall = 0.002f32.powf(part) * ((1.0 - part) * 8.0).min(1.0);
            if let Some(s) = out.get_mut(first + i) {
                *s += wave * t.gain * rise * fall;
            }
        }
    }
    if let Some((secs, gain, from, to)) = hiss {
        // Noise through a band-pass that sweeps (a state-variable filter).
        let (mut low, mut band, mut seed) = (0.0f32, 0.0f32, 0x2545_f491u32);
        let n = (secs * r) as usize;
        for (i, s) in out.iter_mut().take(n).enumerate() {
            let part = i as f32 / n as f32;
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let f = 2.0 * (std::f32::consts::PI * (from * (to / from).powf(part)).min(r / 6.0) / r).sin();
            low += f * band;
            let high = noise - low - band / 1.4;
            band += f * high;
            let env = if part < 0.3 { part / 0.3 } else { (1.0 - part) / 0.7 };
            *s += band / 1.4 * gain * env;
        }
    }
    out
}

/// The sounds now sounding, shared with the output's callback.
type Voices = Arc<Mutex<Vec<(Arc<[f32]>, usize)>>>;

/// The sound a menu over a game makes at a redraw, on any board: opening,
/// closing, or moving about in it. A running game makes none.
#[derive(Default)]
pub struct OverGame {
    /// Whether the menu was open at its last redraw.
    was_open: bool,
}

impl OverGame {
    /// The menu is `open` at this redraw, and `typed` is the sound of what was
    /// pressed since the last one.
    pub fn redrawn(&mut self, open: bool, typed: Option<Cue>) -> Option<Cue> {
        match (std::mem::replace(&mut self.was_open, open), open) {
            (false, true) => Some(Cue::Select),
            (true, false) => Some(Cue::Back),
            _ => typed.filter(|_| open),
        }
    }
}

/// A device that would not open is tried again after this.
const RETRY: Duration = Duration::from_secs(20);

/// The player's end: what it asks for goes to a thread that owns the output,
/// so opening a device and making a sound never hold up a picture.
#[derive(Default)]
pub struct Player {
    #[cfg(not(test))]
    thread: Option<std::sync::mpsc::Sender<Cue>>,
    /// What was asked for, for tests (which open no device).
    #[cfg(test)]
    pub heard: Vec<Cue>,
}

impl Player {
    #[cfg(test)]
    pub fn play(&mut self, cue: Cue) {
        self.heard.push(cue);
    }

    #[cfg(not(test))]
    pub fn play(&mut self, cue: Cue) {
        if self.thread.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            let spawned = std::thread::Builder::new().name("menu sounds".into()).spawn(move || {
                let (mut out, voices) = (Out::default(), Voices::default());
                loop {
                    match rx.recv_timeout(IDLE) {
                        Ok(cue) => out.cue(cue, Instant::now(), &voices, open),
                        // Quiet a while: the device is let go.
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => out.stream = None,
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            });
            match spawned {
                Ok(_) => self.thread = Some(tx),
                Err(e) => eprintln!("menu sounds: {e}"),
            }
        }
        if let Some(tx) = &self.thread {
            let _ = tx.send(cue);
        }
    }
}

/// The thread's end: the open output and its rate.
struct Out<S> {
    stream: Option<(S, u32)>,
    failed: Option<Instant>,
}

impl<S> Default for Out<S> {
    fn default() -> Self {
        Out { stream: None, failed: None }
    }
}

impl<S> Out<S> {
    fn cue(&mut self, cue: Cue, now: Instant, voices: &Voices, open: impl FnOnce(Voices) -> Result<(S, u32), String>) {
        if self.stream.is_none() {
            if self.failed.is_some_and(|at| now.saturating_duration_since(at) < RETRY) {
                return;
            }
            match open(voices.clone()) {
                Ok(stream) => {
                    voices.lock().unwrap_or_else(|e| e.into_inner()).clear();
                    (self.stream, self.failed) = (Some(stream), None);
                }
                Err(e) => {
                    if self.failed.is_none() {
                        eprintln!("menu sounds: {e}; without them for now");
                    }
                    self.failed = Some(now);
                    return;
                }
            }
        }
        let Some((_, rate)) = &self.stream else { return };
        // Made before the lock: the output's callback waits on it.
        let samples: Arc<[f32]> = synth(cue, *rate).into();
        let mut voices = voices.lock().unwrap_or_else(|e| e.into_inner());
        // (A held direction: the newest few only.)
        if voices.len() >= 4 {
            voices.remove(0);
        }
        voices.push((samples, 0));
    }
}

#[cfg(not(test))]
fn open(voices: Voices) -> Result<(cpal::Stream, u32), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let device = cpal::default_host().default_output_device().ok_or("no audio output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let (rate, channels) = (supported.sample_rate(), supported.channels() as usize);
    let config = supported.config();
    let failed = |e| eprintln!("menu sounds: {e}");
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| mix(&voices, out, channels, |v| v),
            failed,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            config,
            move |out: &mut [i16], _: &cpal::OutputCallbackInfo| {
                mix(&voices, out, channels, |v| (v * 32767.0).clamp(-32768.0, 32767.0) as i16)
            },
            failed,
            None,
        ),
        f => return Err(format!("unsupported sample format {f:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, rate))
}

fn mix<T: Copy>(voices: &Voices, out: &mut [T], channels: usize, convert: impl Fn(f32) -> T) {
    let mut voices = voices.lock().unwrap_or_else(|e| e.into_inner());
    for frame in out.chunks_mut(channels.max(1)) {
        let mut sum = 0.0;
        for (samples, at) in voices.iter_mut() {
            sum += samples.get(*at).copied().unwrap_or(0.0);
            *at += 1;
        }
        frame.fill(convert(sum.clamp(-1.0, 1.0)));
    }
    voices.retain(|(samples, at)| *at < samples.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_over_a_game_sounds_only_while_it_shows() {
        let mut o = OverGame::default();
        assert_eq!(o.redrawn(false, Some(Cue::Move)), None, "the game's own press");
        assert_eq!(o.redrawn(true, Some(Cue::Move)), Some(Cue::Select), "opened");
        assert_eq!(o.redrawn(true, Some(Cue::Move)), Some(Cue::Move));
        assert_eq!(o.redrawn(true, None), None);
        assert_eq!(o.redrawn(false, Some(Cue::Back)), Some(Cue::Back), "closed");
        assert_eq!(o.redrawn(false, None), None);
    }

    #[test]
    fn each_sound_is_short_quiet_and_ends_in_silence() {
        for cue in Cue::ALL {
            for rate in [44_100, 48_000, 96_000] {
                let s = synth(cue, rate);
                let peak = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                assert!(peak > 0.005 && peak < 0.15, "{cue:?}: peak {peak}");
                assert!(s.len() < rate as usize * 7 / 10, "{cue:?}: {} samples", s.len());
                assert!(s.first().unwrap().abs() < 0.001 && s.last().unwrap().abs() < 0.001, "{cue:?} clicks");
                assert!(s.iter().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn voices_are_mixed_on_every_channel_and_then_dropped() {
        let voices: Voices = Default::default();
        voices.lock().unwrap().push((vec![0.25, 0.5].into(), 0));
        voices.lock().unwrap().push((vec![0.25].into(), 0));
        let mut out = [0.0f32; 6];
        mix(&voices, &mut out, 2, |v| v);
        assert_eq!(out, [0.5, 0.5, 0.5, 0.5, 0.0, 0.0]);
        assert!(voices.lock().unwrap().is_empty());
    }

    #[test]
    fn an_output_that_would_not_open_is_tried_again_after_a_while() {
        let (mut out, voices) = (Out::<()>::default(), Voices::default());
        let t = Instant::now();
        out.cue(Cue::Move, t, &voices, |_| Err("busy".into()));
        // Too soon: not even tried.
        out.cue(Cue::Move, t + RETRY / 2, &voices, |_| panic!("tried again at once"));
        assert!(voices.lock().unwrap().is_empty());
        out.cue(Cue::Move, t + RETRY, &voices, |_| Ok(((), 48_000)));
        assert_eq!(voices.lock().unwrap().len(), 1);
    }
}
