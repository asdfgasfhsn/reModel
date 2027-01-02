//! Model 2 sound: the SCSP (YMF292) sound chip, its effect DSP, the sound
//! board around them (68EC000 + SCSP), the original Model 2's sound board
//! (68000, two MultiPCMs and an OPN2 FM chip) and a WAV writer.
//!
//! Model 2-generic: nothing here knows about a particular game; the board
//! runs whatever sound program it is given. See `docs/hw/sound.md`.

pub mod board;
pub mod dsp;
pub mod m3_board;
pub mod multipcm;
pub mod opn2;
pub mod pcm_board;
pub mod scsp;
pub mod wav;

pub use board::SoundBoard;
pub use pcm_board::PcmBoard;
pub use scsp::Scsp;

/// A level in dB as a linear gain (0 dB: 1).
pub fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// The linear gains of a sound board and a music board mixed at the
/// player's levels (`sound_db`, `music_db`) with the game's own level
/// (`game_db`: `romset::Game::volume_db`, `romset::catalogue::Entry::
/// volume_db`) added to both: one step for both boards' mixes, Model 2's
/// (`model2::audio::Live`) and Model 3's (`model3::audio::Sound`).
pub fn mix_gains(sound_db: f32, music_db: f32, game_db: f32) -> (f32, f32) {
    (gain(sound_db + game_db), gain(music_db + game_db))
}

#[cfg(test)]
mod level_tests {
    #[test]
    fn the_games_level_is_added_to_both_halves() {
        assert_eq!(super::gain(0.0), 1.0);
        let (a, b) = super::mix_gains(5.0, -5.0, 20.0);
        assert!((a - super::gain(25.0)).abs() < 1e-3 && (b - 10.0f32.powf(0.75)).abs() < 1e-4);
        assert!((super::gain(20.0) - 10.0).abs() < 1e-4);
    }
}
