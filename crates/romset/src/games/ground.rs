//! Each game's ground under the wheels for the rumble (`crate::ground`;
//! docs/force-feedback.md, section 6). Found by reading the game's code and
//! running it; the evidence is in docs/games/<set>.md. By the set's own id:
//! another revision has other addresses.

use crate::ground::{Ground, Surface};

/// The ground table of the game with this id.
pub fn ground(id: &str) -> Option<&'static Ground> {
    match id {
        "daytona" => Some(&DAYTONA),
        _ => None,
    }
}

/// The player's car record is at `0x505180`. It keeps a ground word a wheel
/// (+0x1BE front left, +0x1C0 front right, +0x1C2 rear left, +0x1C4 rear
/// right), one bit set for the ground's type: 1 road and paved run-off
/// (bits 1, 10), bit 2 grass, bit 8 the kerb, bit 5 the verge under a wall
/// (the wall's own hits say that). +0x18 is the speed in km/h, `0x5010D0`
/// the race clock.
static DAYTONA: Ground = Ground {
    left: &[(0x50_533e, 2), (0x50_5342, 2)],
    right: &[(0x50_5340, 2), (0x50_5344, 2)],
    surfaces: &[
        // Bit 3 goes with bit 2 wherever the game looks; no course has it.
        Surface { name: "grass", bits: 0x000c, level: 1.0 },
        Surface { name: "kerb", bits: 0x0100, level: 0.8 },
    ],
    speed: (0x50_5198, 2),
    moving: 5,
    fast: 250,
    only_while: ((0x50_10d0, 2), 1, 0xfffe),
    covers_uncenter: true,
};
