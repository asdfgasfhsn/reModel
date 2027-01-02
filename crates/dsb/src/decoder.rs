//! The DSB2's MPEG decoder chip (Sega 315-6028A) as the firmware drives it.
//!
//! A command byte stream on `0xE00003`, as worked out from topskatr's DSB2
//! firmware (see `docs/hw/sound.md` §3.4):
//!
//! | bytes | meaning |
//! |---|---|
//! | `14`/`15` + 3 | start address (24-bit byte address in the MPEG ROM, MSB first) |
//! | `24`/`25` + 3 | end address |
//! | `64`/`65` | loop: at the end, restart from the start address current then |
//! | `74`/`75` | play from start to end |
//! | `80`-`87` | stop (also clears loop) |
//! | `A0`-`A7`, `B0`-`B7` + 1 | output gain registers; `A0` L←L, `A1` L←R, `A4` R←L, `A5` R←R |
//!
//! The chip has two players, and the low opcode bit says whose a command
//! is. `topskatr`'s firmware only ever speaks to the first, and its chip
//! is one [`MpegChip`] that ignores the bit; the later firmware
//! (`srally2`, `daytona2`: docs/hw/model3.md, "The music board") plays on
//! either, and its chip is two, each hearing every byte and keeping what
//! is for its own player ([`Wiring::Player`]). Other bytes, such as the
//! boot upload, are ignored.
//!
//! With a [`Soundtrack`] attached, a play whose ROM range is replaced streams
//! the replacement file instead (at the output rate, see
//! [`MpegChip::replacement_next`]), under the same loop, stop and gain
//! commands.

use crate::audio::{Step, Voice};
use crate::soundtrack::Soundtrack;
use mpeg::{Decoder, FRAME_SAMPLES};
use std::sync::Arc;

/// Something the decoder did, for diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Play {
        start: u32,
        end: u32,
        looped: bool,
    },
    Stop,
    /// A start address written while playing (the next loop point).
    LoopStart(u32),
    /// End of a segment: restarted at `start`, or stopped.
    SegmentEnd {
        restart: Option<u32>,
    },
    Gain {
        reg: u8,
        value: u8,
    },
    /// No frame header at this address: playback stops.
    BadFrame(u32),
    /// A command byte with no known meaning.
    Unknown(u8),
    /// DSB1: the output attenuation (port `E8`) changed.
    Attenuation(u8),
    /// The play just issued streams this soundtrack track instead of the ROM.
    Replaced {
        track: u8,
    },
    /// The play's replacement file failed to load; the ROM plays instead.
    ReplaceFailed {
        track: u8,
    },
    /// A replacement reached its loop end (and looped) or its end (and stopped).
    ReplacementEnd {
        track: u8,
        looped: bool,
    },
}

/// How a chip's players and outputs are taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wiring {
    /// One player, and the two outputs `topskatr` uses (its gains are
    /// `A0` to `A7` alone): `A0` and `A1` the left, `A4` and `A5` the
    /// right.
    One,
    /// This one (0 or 1) of two players, and four outputs: the later
    /// firmware's tables give a gain register's bit 0 as the channel it
    /// takes, bit 1 as the player, bit 2 as the pair of outputs and
    /// `A` or `B` as which of the pair (`B` the left).
    Player(u8),
}

pub(crate) struct MpegChip {
    rom: Arc<Vec<u8>>,
    wiring: Wiring,
    cmd: u8,
    args: Vec<u8>,
    need: usize,
    start: u32,
    end: u32,
    looped: bool,
    playing: bool,
    cur: u32,
    seg_end: u32,
    /// Gain registers `A0`-`A7` then `B0`-`B7`.
    pub gain: [u8; 16],
    dec: Decoder,
    pcm: Box<[[f32; FRAME_SAMPLES]; 2]>,
    at: usize,
    pub events: Vec<Event>,
    pub frames: u64,
    pub soundtrack: Option<Soundtrack>,
    voice: Option<Voice>,
}

impl MpegChip {
    pub fn new(rom: Vec<u8>) -> Self {
        MpegChip::wired(Arc::new(rom), Wiring::One)
    }

    pub fn wired(rom: Arc<Vec<u8>>, wiring: Wiring) -> Self {
        MpegChip {
            rom,
            wiring,
            cmd: 0,
            args: Vec::new(),
            need: 0,
            start: 0,
            end: 0,
            looped: false,
            playing: false,
            cur: 0,
            seg_end: 0,
            gain: [0; 16],
            dec: Decoder::new(),
            pcm: Box::new([[0.0; FRAME_SAMPLES]; 2]),
            at: FRAME_SAMPLES,
            events: Vec::new(),
            frames: 0,
            soundtrack: None,
            voice: None,
        }
    }

    /// Chip reset (latch bit 5 low): stop and forget everything.
    pub fn reset(&mut self) {
        let events = std::mem::take(&mut self.events);
        let soundtrack = self.soundtrack.take();
        *self = MpegChip { events, soundtrack, frames: self.frames, ..MpegChip::wired(self.rom.clone(), self.wiring) };
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    /// A byte written to the command port.
    pub fn write(&mut self, v: u8) {
        if self.need > 0 {
            self.args.push(v);
            self.need -= 1;
            if self.need == 0 {
                self.execute();
            }
            return;
        }
        self.cmd = v;
        self.args.clear();
        self.need = match v {
            0x14 | 0x15 | 0x24 | 0x25 => 3,
            0xa0..=0xa7 | 0xb0..=0xb7 => 1,
            _ => 0,
        };
        if self.need == 0 {
            self.execute();
        }
    }

    /// Whether the command is for another player than this one.
    fn anothers(&self) -> bool {
        let Wiring::Player(me) = self.wiring else { return false };
        match self.cmd {
            0x14 | 0x15 | 0x24 | 0x25 | 0x64 | 0x65 | 0x74 | 0x75 | 0x80..=0x87 => self.cmd & 1 != me,
            0xa0..=0xa7 | 0xb0..=0xb7 => self.cmd >> 1 & 1 != me,
            // A command nobody knows is told of once.
            _ => me != 0,
        }
    }

    fn execute(&mut self) {
        if self.anothers() {
            return;
        }
        let addr = || self.args.iter().fold(0u32, |a, &b| a << 8 | b as u32);
        match self.cmd {
            0x14 | 0x15 => self.set_start(addr()),
            0x24 | 0x25 => self.end = addr(),
            0x64 | 0x65 => self.looped = true,
            0x74 | 0x75 => self.play(),
            0x80..=0x87 => self.stop(),
            c @ (0xa0..=0xa7 | 0xb0..=0xb7) => self.set_gain(c, self.args[0]),
            c => self.events.push(Event::Unknown(c)),
        }
    }

    /// Set the start address: where the next play begins, and where a
    /// looping play continues when it reaches its end.
    pub fn set_start(&mut self, start: u32) {
        self.start = start;
        if self.playing {
            self.events.push(Event::LoopStart(start));
        }
    }

    /// Set the end address (exclusive): where the next play ends, and the
    /// end of the segment a looping play continues into.
    pub fn set_end(&mut self, end: u32) {
        self.end = end;
    }

    /// At the end of the segment, continue at the start and end addresses
    /// current then (true), or stop (false).
    pub fn set_looped(&mut self, on: bool) {
        self.looped = on;
    }

    /// The address of the next frame the decoder reads.
    pub fn position(&self) -> u32 {
        self.cur
    }

    /// Play from the start address to the end address.
    pub fn play(&mut self) {
        self.playing = true;
        self.cur = self.start;
        self.seg_end = self.end;
        self.at = FRAME_SAMPLES;
        self.dec.reset();
        self.events.push(Event::Play { start: self.start, end: self.end, looped: self.looped });
        self.voice = None;
        if let Some(st) = &mut self.soundtrack {
            match st.voice(self.start, self.end, crate::OUT_HZ as u32) {
                Some(Ok(v)) => {
                    self.events.push(Event::Replaced { track: v.track });
                    self.voice = Some(v);
                }
                Some(Err(_)) => {
                    let track = st.replacements.iter().find(|r| r.start == self.start).map_or(0, |r| r.spec.track);
                    self.events.push(Event::ReplaceFailed { track });
                }
                None => {}
            }
        }
    }

    /// Stop now (also clears loop).
    pub fn stop(&mut self) {
        if self.playing {
            self.events.push(Event::Stop);
        }
        self.playing = false;
        self.looped = false;
        self.voice = None;
    }

    /// Gain register `A0`-`A7` or `B0`-`B7`.
    pub fn set_gain(&mut self, c: u8, value: u8) {
        let reg = (c & 7) | (c & 0x10) >> 1;
        if self.gain[reg as usize] != value {
            self.events.push(Event::Gain { reg: c, value });
        }
        self.gain[reg as usize] = value;
    }

    /// The next 32 kHz stereo sample after the gain matrix.
    pub fn next(&mut self) -> (f32, f32) {
        if self.at >= FRAME_SAMPLES && !self.refill() {
            return (0.0, 0.0);
        }
        let (l, r) = (self.pcm[0][self.at], self.pcm[1][self.at]);
        self.at += 1;
        self.matrix(l, r)
    }

    /// The gain matrix of `docs/hw/sound.md` §3.4, or the two pairs of
    /// outputs of [`Wiring::Player`] as one: each channel at the louder
    /// of its gains in the two. They are two pairs of loudspeakers in a
    /// cabinet with the same music, so adding them would make a track on
    /// both (`daytona2`'s advertising) twice as loud here as one on the
    /// second alone (its races). A choice, not the board's.
    fn matrix(&self, l: f32, r: f32) -> (f32, f32) {
        let g = |i: usize| self.gain[i] as f32 / 255.0;
        match self.wiring {
            Wiring::One => (g(0) * l + g(1) * r, g(4) * l + g(5) * r),
            Wiring::Player(me) => {
                let of = |side: usize, channel: usize| {
                    let i = side + 2 * me as usize + channel;
                    g(i).max(g(i + 4))
                };
                let (a, b) = (0, 8);
                (of(b, 0) * l + of(b, 1) * r, of(a, 0) * l + of(a, 1) * r)
            }
        }
    }

    /// Whether a replacement track is playing.
    pub fn replacing(&self) -> Option<u8> {
        self.voice.as_ref().map(|v| v.track)
    }

    /// The next output-rate (44.1 kHz) sample of the replacement track, after
    /// its gain and the gain matrix; silence when none is playing.
    pub fn replacement_next(&mut self) -> (f32, f32) {
        let Some(v) = &mut self.voice else { return (0.0, 0.0) };
        let gain = v.gain;
        let s = match v.next(self.looped) {
            Step::Sample(s) => s,
            Step::Looped(s) => {
                self.events.push(Event::ReplacementEnd { track: v.track, looped: true });
                s
            }
            Step::Ended => {
                self.events.push(Event::ReplacementEnd { track: v.track, looped: false });
                self.voice = None;
                self.playing = false;
                return (0.0, 0.0);
            }
        };
        self.matrix(s[0] * gain, s[1] * gain)
    }

    /// Decode the next frame; false when not playing.
    fn refill(&mut self) -> bool {
        if !self.playing || self.voice.is_some() {
            return false;
        }
        let rom_end = self.rom.len() as u32;
        // A frame that starts before the end is played: five of
        // `daytona2`'s tracks that loop end 21 to 409 bytes into their
        // last, with the next track a whole frame further on, and would
        // lose it each time round.
        let frame_fits = |cur: u32, end: u32, rom: &[u8]| {
            cur < end
                && mpeg::Header::parse(rom.get(cur as usize..).unwrap_or(&[]))
                    .is_some_and(|h| cur + h.frame_len() as u32 <= rom_end)
        };
        if !frame_fits(self.cur, self.seg_end, &self.rom) {
            if self.looped {
                self.cur = self.start;
                self.seg_end = self.end;
                self.events.push(Event::SegmentEnd { restart: Some(self.start) });
            } else {
                self.events.push(Event::SegmentEnd { restart: None });
                self.playing = false;
                return false;
            }
        }
        match self.dec.decode_frame(&self.rom[self.cur as usize..], &mut self.pcm) {
            Ok(h) => {
                self.cur += h.frame_len() as u32;
                self.at = 0;
                self.frames += 1;
                true
            }
            Err(_) => {
                self.events.push(Event::BadFrame(self.cur));
                self.playing = false;
                false
            }
        }
    }
}

// Save states. A replacement soundtrack track that is playing (`voice`)
// isn't kept: it stops on load. The ROM and events stay as they are.
state::fields!(MpegChip { cmd, args, need, start, end, looped, playing, cur, seg_end, gain, dec, pcm, at, frames });

#[cfg(test)]
mod tests {
    use super::*;
    use crate::soundtrack::Manifest;

    fn send(c: &mut MpegChip, bytes: &[u8]) {
        for &b in bytes {
            c.write(b);
        }
    }

    /// A chip whose range `0x100-0x200` is replaced by 100 frames of DC 0.5
    /// at 44.1 kHz (so no resampling is involved).
    fn chip(manifest: &str) -> (MpegChip, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("remodel-chip-{}-{}", std::process::id(), manifest.len()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("dc.wav"), crate::audio::encode_wav(44100, 1, 3, 32, &[0.5; 100])).unwrap();
        let st = Soundtrack::resolve(Manifest::parse(manifest).unwrap(), &dir, &[(0x100, 0x200)]).unwrap();
        let mut c = MpegChip::new(vec![0; 0x1000]);
        c.soundtrack = Some(st);
        (c, dir)
    }

    #[test]
    fn each_of_two_players_keeps_its_own_commands_and_gains() {
        let rom = Arc::new(vec![0; 0x1000]);
        let mut both = [0, 1].map(|n| MpegChip::wired(rom.clone(), Wiring::Player(n)));
        // The first plays its left channel left and its right right on
        // the first pair; the second, its left on both sides, louder on
        // the second pair.
        let bytes = [0x14, 0, 1, 0, 0x15, 0, 2, 0, 0xb0, 255, 0xa1, 51, 0xb2, 51, 0xb6, 102, 0xa6, 255, 0x64, 0x75];
        for c in &mut both {
            send(c, &bytes);
        }
        let [a, b] = &both;
        assert_eq!((a.start, b.start), (0x100, 0x200));
        assert_eq!((a.playing, a.looped, b.playing, b.looped), (false, true, true, false));
        assert_eq!(a.matrix(1.0, 0.5), (1.0, 0.1));
        assert_eq!(b.matrix(1.0, 0.5), (0.4, 1.0));
        send(&mut both[0], &[0x85]);
        assert!(both[0].looped, "the other's stop");
        // One player takes either's, as before.
        let mut one = MpegChip::new(vec![0; 0x1000]);
        send(&mut one, &[0x15, 0, 2, 0, 0xa0, 255, 0xa5, 51, 0x75]);
        assert_eq!((one.start, one.playing, one.matrix(1.0, 0.5)), (0x200, true, (1.0, 0.1)));
    }

    #[test]
    fn replacement_follows_gain_loop_and_stop() {
        let (mut c, dir) = chip("track 1 = dc.wav\n");
        // Mode 2 gains as the firmware sets them, loop armed, play.
        send(&mut c, &[0x14, 0, 1, 0, 0x24, 0, 2, 0, 0xa0, 0xff, 0xa1, 0, 0xa4, 0, 0xa5, 0x80, 0x64, 0x74]);
        assert_eq!(c.replacing(), Some(1));
        assert!(c.events.contains(&Event::Replaced { track: 1 }));
        assert_eq!(c.next(), (0.0, 0.0), "the ROM path is silent");
        let (l, r) = c.replacement_next();
        assert_eq!((l, r), (0.5, 0.5 * 128.0 / 255.0));
        // A fade step: the firmware rewrites the gains.
        send(&mut c, &[0xa0, 0x40, 0xa5, 0x20]);
        let (l, r) = c.replacement_next();
        assert_eq!((l, r), (0.5 * 64.0 / 255.0, 0.5 * 32.0 / 255.0));
        // Looping: well past the 100-frame file it is still playing.
        for _ in 0..248 {
            assert_ne!(c.replacement_next(), (0.0, 0.0));
        }
        let loops = c.events.iter().filter(|e| matches!(e, Event::ReplacementEnd { looped: true, .. })).count();
        assert_eq!(loops, 2);
        // Stop.
        send(&mut c, &[0x84]);
        assert_eq!((c.replacement_next(), c.playing(), c.replacing()), ((0.0, 0.0), false, None));
        // One-shot: plays the file once, then the decoder is idle.
        send(&mut c, &[0x74]);
        let n = std::iter::from_fn(|| (c.replacement_next() != (0.0, 0.0)).then_some(())).count();
        assert_eq!(n, 100);
        assert!(!c.playing());
        assert_eq!(c.events.last(), Some(&Event::ReplacementEnd { track: 1, looped: false }));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn manifest_loop_mode_and_gain_override_the_game() {
        let (mut c, dir) = chip("[track 1]\nfile = dc.wav\nloop = on\ngain = 0.5\n");
        send(&mut c, &[0x14, 0, 1, 0, 0x24, 0, 2, 0, 0xa0, 0xff, 0xa5, 0xff, 0x74]); // not armed
        for _ in 0..300 {
            assert_eq!(c.replacement_next(), (0.25, 0.25));
        }
        // Another range is not replaced: the ROM path takes it.
        send(&mut c, &[0x84, 0x14, 0, 3, 0, 0x24, 0, 4, 0, 0x74]);
        assert_eq!(c.replacing(), None);
        assert!(c.playing());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
