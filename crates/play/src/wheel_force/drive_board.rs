//! The drive board of `scud`, `daytona2` and `dirtdvls`, in the words of the
//! steering board whose model plays the force (`model2::wheel_board`).
//!
//! What each command does is from the board's own program (EPR-19338 and
//! EPR-20985, docs/force-feedback.md, section 11.2): which way 5 and 6 push,
//! that the centring, the friction and the vibration rise with the level, and
//! that each holds until the next. How strong its motor made them on the rim
//! is not in it, so the strengths here are ours: the centring at most what
//! `indy500` has on the road, a push at most what `daytona` has.

use model2::wheel_board::Commands;

/// The game wrote `c`; its strongest push is `most`.
pub fn tell(board: &mut Commands, c: u8, most: u8) {
    let n = c & 0x0f;
    match c >> 4 {
        // The pull to the middle, in 8 levels (the game's by the speed).
        1 => say(board, &[0x73, 0x30 | (((n & 7) * ROAD + 3) / 7)]),
        // The wheel's weight alone, in 16.
        2 => say(board, &[0x73, 0x20 | (n / 2)]),
        // A vibration over whatever there is, until level 0.
        3 if n == 0 => say(board, &[0xa0, 0xb0]),
        3 => say(board, &[0xa0 | SIDE, 0xb0 | (n / 2)]),
        // (A swing one way and back the other. How fast is not known: the
        // wheel is let go.)
        4 => say(board, &[0x10]),
        // A push right, a push left: `0x6N` and `0x5N` of the other board.
        5 | 6 => say(board, &[0x73, if c >> 4 == 5 { 0x60 } else { 0x50 } | push(n, most)]),
        // The test menu's motor rows, and a new state of the game.
        8 | 0xc => say(board, &[0x01, 0x10]),
        // (The road under the car, a gear change's and a landing's jolt:
        // shapes of a few per cent of the motor, left out.)
        _ => {}
    }
}

/// The centring's highest level: `indy500`'s on the road, 26 of 63.
const ROAD: u8 = 5;
/// A vibration's side, 32 ms.
const SIDE: u8 = 1;

/// A push's level on the other board. Level 0 is a push too, the lightest.
fn push(n: u8, most: u8) -> u8 {
    (u16::from(n.min(most)) * 7 / u16::from(most)) as u8
}

fn say(board: &mut Commands, commands: &[u8]) {
    commands.iter().for_each(|&c| board.command(c));
}

#[cfg(test)]
mod tests {
    use super::*;
    use model2::wheel_board::{Effect, Motion, FULL};

    fn told(bytes: &[u8], most: u8) -> Commands {
        let mut b = Commands::default();
        bytes.iter().for_each(|&c| tell(&mut b, c, most));
        b
    }

    fn force(bytes: &[u8], most: u8, at: f32) -> f32 {
        Motion::default().step(&told(bytes, most), at).force / FULL
    }

    #[test]
    fn a_push_has_its_side_and_rises_with_its_level() {
        for most in [7, 14] {
            assert!(force(&[0x50], most, 0.0) > 0.0 && force(&[0x60], most, 0.0) < 0.0);
            let f: Vec<f32> = (0..=most).map(|n| force(&[0x50 | n], most, 0.0)).collect();
            assert!(f.windows(2).all(|w| w[0] <= w[1]) && f[0] < 0.1 && (0.5..0.6).contains(&f[most as usize]));
            for n in 0..=0x0f {
                assert_eq!(force(&[0x50 | n], most, 0.0), -force(&[0x60 | n], most, 30.0), "{n}");
            }
        }
    }

    #[test]
    fn the_centring_pulls_back_and_no_harder_than_indys() {
        let f: Vec<f32> = (0..8).map(|n| force(&[0x10 | n], 7, 60.0)).collect();
        assert!(f.windows(2).all(|w| w[0] >= w[1]) && f[0] < 0.0 && f[7] >= -26.0 / FULL, "{f:?}");
        assert_eq!(force(&[0x17], 7, -60.0), -f[7]);
        assert!(force(&[0x17], 7, 0.0).abs() < 0.01);
        assert!(told(&[0x17], 7).only_centres());
    }

    #[test]
    fn a_vibration_lies_over_the_rest_and_a_new_state_ends_all() {
        let b = told(&[0x15, 0x39], 7);
        assert!(b.vibrates() && matches!(b.effect(), Effect::Centre(_)));
        assert!(!told(&[0x15, 0x39, 0x30], 7).vibrates());
        for end in [0x80, 0xc1, 0xc8, 0xc9] {
            let b = told(&[0x67, 0x39, end], 7);
            assert!(!b.vibrates() && b.effect() == Effect::None, "{end:#x}");
        }
        assert_eq!(told(&[0x2f], 7).effect(), Effect::Brake(7));
        assert_eq!(told(&[0x15, 0x47], 7).effect(), Effect::None);
        // What is no force leaves the one there is.
        for c in [0x03, 0x0a, 0x70, 0x90, 0x9f, 0xaf, 0xb0, 0xd5, 0xe1, 0xff] {
            assert_eq!(told(&[0x15, c], 7), told(&[0x15], 7), "{c:#x}");
        }
    }
}
