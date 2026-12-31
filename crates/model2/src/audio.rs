//! Live audio: the sound board (68000 + SCSP, or on the original Model 2
//! the 68000 with MultiPCM and FM chips) and, on games that have one,
//! the DSB2 or DSB1 music board, run alongside the main board and fed the bytes the
//! game sends on the sound link as it sends them.
//!
//! Each byte reaches the boards at the output sample matching the CPU cycle
//! it was written at, so timing matches the offline replays (`remodel
//! sound-render`, `music-render`). The two outputs are mixed at adjustable
//! gains: on the cabinet they meet in the analog amplifier at levels the
//! ROMs don't tell us (docs/hw/sound.md 3.6), so the default balance is a
//! listening choice.

use crate::bus::{Model2Bus, CPU_HZ};
use romset::{Role, RomSet};

/// Output sample rate.
pub const RATE: u32 = 44_100;

/// Default mix, in dB: sound board (effects, announcer) and music board.
/// Summed at unity, the music averaged about 18 dB above the sound board
/// in a race and buried the announcer. +8 / -8 was judged right by ear on
/// the native build. Unconfirmed against a cabinet: a listening choice.
pub const DEFAULT_MIX: (f32, f32) = (8.0, -8.0);

/// The level of a cabinet's second sound board (the deluxe `manxtt`'s)
/// against its main sound board, in dB. **Unknown**: nothing in the ROMs
/// gives the two amplifiers' levels or says where the speakers are, so
/// they are summed at unity, which sounded right in play (2026-12-31);
/// a measured cabinet would settle it. It follows the sound board's gain ([`Live::set_mix`]).
pub const SECOND_BOARD_DB: f32 = 0.0;

/// A board the sound link feeds: the sound board (the SCSP one on Model
/// 2A/2B/2C, or the original Model 2's, MultiPCMs and an OPN2) or a music
/// board (the DSB2, 68000, `topskatr`; the DSB1, Z80, `stcc`). Each takes
/// the link's bytes and gives 44.1 kHz stereo.
trait Board: state::State + Send {
    fn midi_in(&mut self, byte: u8);
    fn run(&mut self, samples: usize, out: &mut Vec<i16>);
    /// Replace music tracks (a music board's; the sound board has none).
    fn set_soundtrack(&mut self, _: dsb::Soundtrack) {}
}

/// `Board` for a chip crate's board by its own methods, and `$extra`.
macro_rules! board {
    ($t:ty $(, $extra:item)*) => {
        impl Board for $t {
            fn midi_in(&mut self, byte: u8) {
                <$t>::midi_in(self, byte)
            }
            fn run(&mut self, samples: usize, out: &mut Vec<i16>) {
                <$t>::run(self, samples, out)
            }
            $($extra)*
        }
    };
}

board!(sound::SoundBoard);
board!(sound::PcmBoard);
board!(
    dsb::Dsb2,
    fn set_soundtrack(&mut self, st: dsb::Soundtrack) {
        dsb::Dsb2::set_soundtrack(self, st)
    }
);
board!(
    dsb::Dsb1,
    fn set_soundtrack(&mut self, st: dsb::Soundtrack) {
        dsb::Dsb1::set_soundtrack(self, st)
    }
);

pub struct Live {
    sound: Option<Box<dyn Board>>,
    music: Option<Box<dyn Board>>,
    second: Option<Second>,
    /// Output samples produced so far (per channel).
    samples: u64,
    a: Vec<i16>,
    b: Vec<i16>,
    c: Vec<i16>,
    /// Linear gains for the sound board and the music board.
    gains: (f32, f32),
    /// The game's level (`Game::volume_db`), added to both.
    volume_db: f32,
}

/// A second sound board (of the original Model 2's design) on the same
/// sound link as the first.
struct Second {
    board: sound::PcmBoard,
    /// Its saved state at power-on, for a save that holds none.
    power_on: Vec<u8>,
}

fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl Live {
    /// The boards `roms` has: none, the sound board, or the sound board and
    /// a music board (DSB2 or DSB1) or a second sound board (the deluxe
    /// `manxtt`, docs/games/manxtt.md).
    pub fn new(roms: &RomSet) -> Self {
        // The original Model 2's sound board is another design: a 68000
        // with MultiPCM and FM chips (docs/hw/model2.md §5).
        let prog = roms.sound_program();
        let sound = (!prog.is_empty()).then(|| -> Box<dyn Board> {
            if roms.game.board == romset::Board::Model2 {
                let (a, b) = (roms.multipcm(Role::MultiPcmA), roms.multipcm(Role::MultiPcmB));
                Box::new(sound::PcmBoard::new(prog, a, b))
            } else {
                Box::new(sound::SoundBoard::new(prog, roms.region16be(Role::Samples)))
            }
        });
        let chip = |role| roms.game.files.iter().position(|f| f.role == role).map(|i| &roms.chips[i]);
        let music: Option<Box<dyn Board>> = if let Some(prog) = chip(Role::MpegCpu) {
            let mut d = dsb::Dsb2::new(prog, roms.mpeg_data());
            d.set_diagnostics(false);
            Some(Box::new(d))
        } else if let Some(prog) = chip(Role::Dsb1Cpu) {
            let mut d = dsb::Dsb1::new(prog, roms.mpeg_data());
            d.set_diagnostics(false);
            Some(Box::new(d))
        } else {
            None
        };
        let second = roms.second_sound_board().map(|(prog, samples)| {
            // Its one sample chip is on the first MultiPCM.
            let board = sound::PcmBoard::new(prog, samples, Vec::new());
            let power_on = state::to_bytes(&board);
            Second { board, power_on }
        });
        let volume_db = roms.game.volume_db;
        let gains = (gain(DEFAULT_MIX.0 + volume_db), gain(DEFAULT_MIX.1 + volume_db));
        Live { sound, music, second, samples: 0, a: Vec::new(), b: Vec::new(), c: Vec::new(), gains, volume_db }
    }

    /// Set the mix: sound board and music board gains in dB (the game's
    /// own level is added to both).
    pub fn set_mix(&mut self, sound_db: f32, music_db: f32) {
        self.gains = (gain(sound_db + self.volume_db), gain(music_db + self.volume_db));
    }

    /// Replace music tracks with the files of a custom soundtrack.
    pub fn set_soundtrack(&mut self, st: dsb::Soundtrack) {
        if let Some(m) = &mut self.music {
            m.set_soundtrack(st);
        }
    }

    /// Notes the second sound board has started since power-on (`None`:
    /// the cabinet has no second board).
    pub fn second_key_ons(&self) -> Option<u64> {
        self.second.as_ref().map(|s| s.board.bus.pcm.iter().map(|c| c.stats.key_ons).sum())
    }

    /// Output samples rendered so far (at [`RATE`]), since boot.
    pub fn samples(&self) -> u64 {
        self.samples
    }

    /// Render up to the bus's current time, delivering the sound link bytes
    /// written since the last call (taken from `bus.uart_log`). Appends
    /// interleaved stereo i16 at [`RATE`] to `out`.
    pub fn run(&mut self, bus: &mut Model2Bus, out: &mut Vec<i16>) {
        let link = std::mem::take(&mut bus.uart_log);
        self.feed(&link, bus.now, out);
    }

    /// `run` for boards that live apart from the bus (a browser worker, a
    /// replay): `link` is the sound link log since the last call, as in
    /// `Model2Bus::uart_log` (cycle, control register, byte), and `until`
    /// the bus time to render up to.
    pub fn feed(&mut self, link: &[(u64, bool, u8)], until: u64, out: &mut Vec<i16>) {
        for &(t, control, byte) in link {
            if !control {
                self.render_to(t, out);
                if let Some(s) = &mut self.sound {
                    s.midi_in(byte);
                }
                if let Some(m) = &mut self.music {
                    m.midi_in(byte);
                }
                if let Some(s) = &mut self.second {
                    s.board.midi_in(byte);
                }
            }
        }
        self.render_to(until, out);
    }

    fn render_to(&mut self, cycle: u64, out: &mut Vec<i16>) {
        let target = (cycle as u128 * RATE as u128 / CPU_HZ as u128) as u64;
        let n = target.saturating_sub(self.samples) as usize;
        if n == 0 {
            return;
        }
        self.samples = target;
        self.a.clear();
        self.b.clear();
        match &mut self.sound {
            Some(s) => s.run(n, &mut self.a),
            None => self.a.resize(n * 2, 0),
        }
        match &mut self.music {
            Some(m) => m.run(n, &mut self.b),
            None => self.b.resize(n * 2, 0),
        }
        self.c.clear();
        match &mut self.second {
            Some(s) => s.board.run(n, &mut self.c),
            None => self.c.resize(n * 2, 0),
        }
        let (ga, gb) = self.gains;
        let gc = ga * gain(SECOND_BOARD_DB);
        out.extend(self.a.iter().zip(&self.b).zip(&self.c).map(|((&x, &y), &z)| {
            (x as f32 * ga + y as f32 * gb + z as f32 * gc).round().clamp(-32768.0, 32767.0) as i16
        }));
    }
}

/// Resampler for the live mix: interleaved stereo i16 at [`RATE`] in, f32
/// out, `step` input samples per output sample. A step above 1 plays faster
/// (fewer samples out) and raises the pitch: front ends use it to match the
/// game's speed to the display, and to correct clock drift.
///
/// Windowed-sinc interpolation (`TAPS` taps, a Kaiser window, the cutoff at
/// 0.95 of the lower of the two rates' Nyquist), not linear: linear
/// interpolation from 44.1 to 48 kHz mirrors every tone above a few kHz
/// into an inharmonic partial only 10 dB (16 kHz) to 26 dB (8 kHz) below it
/// (issue #24), which reads as distortion and as notes off key.
pub struct Resampler {
    /// Input frames not yet used up: the position's neighbourhood.
    buf: Vec<[f32; 2]>,
    /// Where the next output sample falls in `buf` (frames).
    pos: f64,
    /// The kernel's table: `PHASES + 1` rows of `TAPS`, and its cutoff.
    table: Vec<f32>,
    cutoff: f32,
}

impl Default for Resampler {
    fn default() -> Self {
        let half = Self::TAPS / 2;
        Resampler { buf: vec![[0.0; 2]; half], pos: (half - 1) as f64, table: Vec::new(), cutoff: 0.0 }
    }
}

impl Resampler {
    const TAPS: usize = 32;
    const PHASES: usize = 256;

    fn bessel0(x: f64) -> f64 {
        let (mut sum, mut term) = (1.0, 1.0);
        for k in 1..40 {
            term *= (x / (2.0 * k as f64)).powi(2);
            sum += term;
        }
        sum
    }

    /// The kernel for a lowpass at `cutoff` (of the input's Nyquist, at most 1).
    fn build(&mut self, cutoff: f32) {
        self.cutoff = cutoff;
        let half = Self::TAPS as f64 / 2.0;
        let (beta, c) = (9.0, cutoff as f64);
        let norm = Self::bessel0(beta);
        self.table.clear();
        for p in 0..=Self::PHASES {
            let frac = p as f64 / Self::PHASES as f64;
            for t in 0..Self::TAPS {
                // Distance from the output point to input frame `t - half + 1`.
                let x = t as f64 - half + 1.0 - frac;
                let w = (1.0 - (x / half).powi(2)).max(0.0);
                let win = Self::bessel0(beta * w.sqrt()) / norm;
                let arg = std::f64::consts::PI * x * c;
                let sinc = if arg.abs() < 1e-9 { 1.0 } else { arg.sin() / arg };
                self.table.push((c * sinc * win) as f32);
            }
        }
    }

    pub fn run(&mut self, input: &[i16], step: f64, out: &mut Vec<f32>) {
        // Above a step of 1 the output rate is the lower: the cutoff follows it.
        let cutoff = ((0.95 / step.max(1.0)) * 100.0).round() as f32 / 100.0;
        if cutoff != self.cutoff {
            self.build(cutoff);
        }
        self.buf.extend(input.as_chunks::<2>().0.iter().map(|f| [f[0] as f32 / 32768.0, f[1] as f32 / 32768.0]));
        let taps = Self::TAPS;
        // The kernel needs `taps / 2` frames after the position's frame.
        while self.pos.floor() + (taps / 2 + 1) as f64 <= self.buf.len() as f64 {
            let base = self.pos.floor();
            let phase = ((self.pos - base) * Self::PHASES as f64).round() as usize;
            let start = base as usize + 1 - taps / 2;
            let row = &self.table[phase * taps..(phase + 1) * taps];
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for (f, w) in self.buf[start..start + taps].iter().zip(row) {
                l += f[0] * w;
                r += f[1] * w;
            }
            out.extend([l, r]);
            self.pos += step;
        }
        // Drop what no later output needs.
        let keep_from = (self.pos.floor() as usize + 1).saturating_sub(taps / 2).min(self.buf.len());
        self.buf.drain(..keep_from);
        self.pos -= keep_from as f64;
    }
}

// Save states: the boards and the sample count; the mix is configuration.
impl state::State for Live {
    fn save(&self, w: &mut state::Writer) {
        self.samples.save(w);
        self.sound.is_some().save(w);
        if let Some(s) = &self.sound {
            s.save(w);
        }
        self.music.is_some().save(w);
        if let Some(m) = &self.music {
            m.save(w);
        }
        // Last, and only when there is one, so that every other cabinet's
        // state is as it was.
        if let Some(s) = &self.second {
            s.board.save(w);
        }
    }
    fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        self.samples.load(r)?;
        let mismatch = || state::Error("save state is for a different set of sound boards".into());
        let mut saved = false;
        saved.load(r)?;
        match (&mut self.sound, saved) {
            (Some(s), true) => s.load(r)?,
            (None, false) => {}
            _ => return Err(mismatch()),
        }
        saved.load(r)?;
        match (&mut self.music, saved) {
            (Some(m), true) => m.load(r)?,
            (None, false) => {}
            _ => return Err(mismatch()),
        }
        if let Some(s) = &mut self.second {
            // A state from before the board was emulated ends here.
            if r.done() {
                state::State::load(&mut s.board, &mut state::Reader::new(&s.power_on))?;
            } else {
                s.board.load(r)?;
            }
        }
        Ok(())
    }
}

/// Load sound board state saved with `state::to_bytes(&live)`.
pub fn load_state(live: &mut Live, bytes: &[u8]) -> Result<(), String> {
    let mut r = state::Reader::new(bytes);
    state::State::load(live, &mut r).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_rates() {
        let input: Vec<i16> = (0..2000).flat_map(|i| [i as i16, -(i as i16)]).collect();
        for (step, expect) in [(1.0, 2000), (0.5, 4000), (1.25, 1600)] {
            let mut out = Vec::new();
            Resampler::default().run(&input, step, &mut out);
            assert!((out.len() as i64 / 2 - expect).abs() <= 32, "step {step}: {} frames", out.len() / 2);
        }
    }

    /// Amplitude of `freq` Hz in the left channel of `out` at `rate`.
    fn level(out: &[f32], freq: f64, rate: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, c) in out.chunks(2).enumerate() {
            let a = std::f64::consts::TAU * freq * i as f64 / rate;
            re += c[0] as f64 * a.cos();
            im += c[0] as f64 * a.sin();
        }
        2.0 * (re * re + im * im).sqrt() / (out.len() / 2) as f64
    }

    /// One second of `tone` Hz at 44.1 kHz to 48 kHz, in chunks of about a
    /// frame, as the player feeds it.
    fn upsample(tone: f64) -> Vec<f32> {
        let input: Vec<i16> = (0..44100)
            .flat_map(|i| {
                let v = ((i as f64 / 44100.0 * tone * std::f64::consts::TAU).sin() * 10000.0) as i16;
                [v, v]
            })
            .collect();
        let (mut r, mut out) = (Resampler::default(), Vec::new());
        for chunk in input.chunks(767 * 2) {
            r.run(chunk, 44100.0 / 48000.0, &mut out);
        }
        out.drain(..2 * 400);
        out.truncate(2 * 40000);
        out
    }

    /// Issue #24: a tone keeps its level and grows no mirrored partial
    /// (linear interpolation left them 10 to 26 dB down).
    #[test]
    fn resampling_adds_no_audible_images() {
        for tone in [3000.0, 8000.0, 12000.0, 16000.0] {
            let out = upsample(tone);
            let main = level(&out, tone, 48000.0);
            let image = level(&out, 48000.0 - (44100.0 - tone), 48000.0);
            assert!((main - 10000.0 / 32768.0).abs() < 0.01, "{tone} Hz: level {main}");
            assert!(20.0 * (image / main).log10() < -60.0, "{tone} Hz: image {} dB", 20.0 * (image / main).log10());
        }
    }
}
