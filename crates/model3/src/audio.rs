//! What a set makes sound with: the sound board (`sound::m3_board`), and
//! for a set with the chips for it an MPEG music board beside it, as two
//! of Model 2's games have (`dsb`): `scud`'s is the DSB1 (a Z80) and
//! `srally2`'s and `daytona2`'s the DSB2 (a 68000), by their programs'
//! own words. Both hear every byte the main board sends and each keeps
//! what is its own (docs/hw/model3.md, "The music board").

use crate::rom::{self, Set};
use sound::m3_board;

/// The sound board's and the music board's levels in dB, for a set with
/// both: they come out about as loud as each other in a race, where the
/// boards make the music 8 to 14 dB the louder. Chosen after Model 2's
/// (`model2::audio::DEFAULT_MIX`), not found: the boards meet in the
/// cabinet's amplifier, and nothing in a program says at what level.
pub const DEFAULT_MIX: (f32, f32) = (5.0, -5.0);

/// The music board, by its program.
pub enum Music {
    Dsb1(Box<dsb::Dsb1>),
    Dsb2(Box<dsb::Dsb2>),
}

impl Music {
    /// The board `program` (a chip as dumped) is for. A 68000's starts
    /// with its stack pointer, which the DSB2's has in its RAM at
    /// `0xF0_0000`; a Z80's starts with code.
    pub fn new(program: &[u8], mpeg: Vec<u8>) -> Music {
        if program.get(..2) == Some(&[0xf0, 0x00]) {
            Music::Dsb2(Box::new(dsb::Dsb2::new_two_players(program, mpeg)))
        } else {
            Music::Dsb1(Box::new(dsb::Dsb1::new(program, mpeg)))
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Music::Dsb1(_) => "DSB1",
            Music::Dsb2(_) => "DSB2",
        }
    }

    pub fn midi_in(&mut self, byte: u8) {
        match self {
            Music::Dsb1(b) => b.midi_in(byte),
            Music::Dsb2(b) => b.midi_in(byte),
        }
    }

    pub fn run(&mut self, samples: usize, out: &mut Vec<i16>) {
        match self {
            Music::Dsb1(b) => b.run(samples, out),
            Music::Dsb2(b) => b.run(samples, out),
        }
    }

    fn set_diagnostics(&mut self, on: bool) {
        match self {
            Music::Dsb1(b) => b.set_diagnostics(on),
            Music::Dsb2(b) => b.set_diagnostics(on),
        }
    }

    /// What the decoder did, with when in samples (44.1 kHz).
    pub fn events(&self) -> &[(u64, dsb::Event)] {
        match self {
            Music::Dsb1(b) => b.events(),
            Music::Dsb2(b) => b.events(),
        }
    }
}

/// A set's boards, played together.
pub struct Sound {
    pub board: m3_board::Board,
    pub music: Option<Music>,
    gains: (f32, f32),
    /// The game's own level (`romset::catalogue::Entry::volume_db`), added
    /// to both boards' levels as Model 2's mix adds its game's.
    volume_db: f32,
    /// Each board's samples of the last `run`.
    pub last: [Vec<i16>; 2],
}

impl Sound {
    pub fn new(set: &Set) -> Result<Sound, String> {
        let (program, samples) = rom::sound(set)?;
        let music = rom::music(set)?.map(|m| Music::new(&m.program, m.mpeg));
        Ok(Sound::of(m3_board::Board::new(program, samples), music, romset::catalogue::volume_db(&set.name)))
    }

    /// The boards given, at the default mix, with the game's own level
    /// `volume_db` (dB).
    pub fn of(board: m3_board::Board, music: Option<Music>, volume_db: f32) -> Sound {
        let mut sound = Sound { board, music, gains: (1.0, 1.0), volume_db, last: [Vec::new(), Vec::new()] };
        sound.set_mix(DEFAULT_MIX.0, DEFAULT_MIX.1);
        sound
    }

    /// The sound board's and the music board's levels, in dB, with the
    /// game's own level added to both (`sound::mix_gains`, as Model 2's).
    /// Unlike Model 2's mix, a set with no music board takes only the
    /// game's level here: its one level (the player's Volume,
    /// `--sound-db`) has scaled the player's output after resampling since
    /// that page came (`Boards::level` in the player), and is left there
    /// so its saved settings and every set at 0 dB play as before.
    pub fn set_mix(&mut self, sound_db: f32, music_db: f32) {
        self.gains = match self.music {
            Some(_) => sound::mix_gains(sound_db, music_db, self.volume_db),
            None => sound::mix_gains(0.0, 0.0, self.volume_db),
        };
    }

    /// Keep what `m3-sound` prints of the music board's run (on until
    /// told otherwise); off for live play.
    pub fn set_diagnostics(&mut self, on: bool) {
        self.music.iter_mut().for_each(|m| m.set_diagnostics(on));
    }

    /// A byte from the main board.
    pub fn midi_in(&mut self, byte: u8) {
        self.board.midi_in(byte);
        if let Some(m) = &mut self.music {
            m.midi_in(byte);
        }
    }

    /// Make `samples` stereo samples at 44.1 kHz, appended to `out` left
    /// and right in turn.
    pub fn run(&mut self, samples: usize, out: &mut Vec<i16>) {
        let [a, b] = &mut self.last;
        a.clear();
        b.clear();
        self.board.run(samples, a);
        match &mut self.music {
            Some(m) => m.run(samples, b),
            None => b.resize(a.len(), 0),
        }
        let (ga, gb) = self.gains;
        // `as` keeps to the type's bounds.
        out.extend(a.iter().zip(b.iter()).map(|(&a, &b)| (f32::from(a) * ga + f32::from(b) * gb).round() as i16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_music_board_is_told_by_its_program() {
        // The DSB2's 68000: its stack pointer, each word low byte first.
        let mut program = vec![0xff; 0x2_0000];
        program[..8].copy_from_slice(&[0xf0, 0x00, 0xfe, 0xff, 0x00, 0x00, 0x00, 0x05]);
        assert_eq!(Music::new(&program, vec![]).name(), "DSB2");
        // The DSB1's Z80: code (`di`, `ld sp,0xfffe`).
        program[..4].copy_from_slice(&[0xf3, 0x31, 0xfe, 0xff]);
        assert_eq!(Music::new(&program, vec![]).name(), "DSB1");
    }
}
