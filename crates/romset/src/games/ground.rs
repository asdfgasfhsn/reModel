//! Each game's ground under the wheels for the rumble (`crate::ground`;
//! docs/force-feedback.md, section 6). Found by reading the game's code and
//! running it; the evidence is in docs/games/<set>.md. By the set's own id:
//! another revision has other addresses.

use crate::ground::{Ground, Kinds, Speed, Surface};

/// The ground table of the game with this id.
pub fn ground(id: &str) -> Option<&'static Ground> {
    match id {
        "daytona" => Some(&DAYTONA),
        "indy500" => Some(&INDY500),
        "sgt24h" => Some(&SGT24H),
        "stcc" => Some(&STCC),
        "srallyc" | "srallycb" | "srallyp" => Some(&SRALLYC),
        "waverunr" => Some(&WAVERUNR),
        "srally2" => Some(&SRALLY2),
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
    kinds: Kinds::Bits,
    left: &[(0x50_533e, 2), (0x50_5342, 2)],
    right: &[(0x50_5340, 2), (0x50_5344, 2)],
    surfaces: &[
        // Bit 3 goes with bit 2 wherever the game looks; no course has it.
        Surface { name: "grass", bits: 0x000c, level: 1.0 },
        Surface { name: "kerb", bits: 0x0100, level: 0.8 },
    ],
    speed: Speed::Kmh((0x50_5198, 2)),
    moving: 5,
    fast: 250,
    only_while: ((0x50_10d0, 2), 1, 0xfffe),
    covers_uncenter: true,
};

/// A number each for a left and a right wheel. The game's table for its
/// drive board (`0xE8E0`) takes 2 to 5 as grass; 1 is the road. `0x5EE634`
/// is the race clock.
static INDY500: Ground = Ground {
    kinds: Kinds::Number,
    left: &[(0x53_c600, 4)],
    right: &[(0x53_c634, 4)],
    surfaces: &[Surface { name: "grass", bits: 0x003c, level: 1.0 }],
    speed: Speed::PerFrame(0x53_c5ac),
    moving: 5,
    fast: 250,
    only_while: ((0x5e_e634, 4), 1, 0xffff),
    covers_uncenter: false,
};

/// The word at +0x12 of the player's car record (`0x213B80`): four bits a
/// wheel, left, right, left, right. 0 tarmac, 2 sand, 3 dirt, 4 water and 6
/// grass; the first ones are what the stages are made of, and 6 is the one
/// the game tells its drive board of (`0x15`). `0x20B0B0` is the clock.
static SRALLYC: Ground = Ground {
    kinds: Kinds::Pair,
    left: &[(0x21_3b92, 1), (0x21_3b93, 1)],
    right: &[(0x21_3b92, 1), (0x21_3b93, 1)],
    surfaces: &[Surface { name: "grass", bits: 1 << 6, level: 1.0 }],
    speed: Speed::PerFrame(0x20_b0b4),
    moving: 5,
    fast: 200,
    only_while: ((0x20_b0b0, 4), 1, 0xffff),
    covers_uncenter: false,
};

/// `0x20AC70`: the ground whose noise the game plays, one for the whole car:
/// 0 the road, 1 grass and dirt; it has a 2 not seen in any run. `0x2022EC`
/// is the race clock.
static STCC: Ground = Ground {
    kinds: Kinds::Number,
    left: &[(0x20_ac70, 4)],
    right: &[(0x20_ac70, 4)],
    surfaces: &[Surface { name: "grass", bits: 1 << 1, level: 1.0 }],
    speed: Speed::Kmh((0x20_4634, 2)),
    moving: 5,
    fast: 220,
    only_while: ((0x20_22ec, 2), 1, 0xffff),
    covers_uncenter: false,
};

/// `0x51DFF8`: what the craft is over, one for the whole craft: -1 and 1 on
/// the water, 2 sand and banks, 3 the wooden ramp (the game tells its board
/// of these as `0x57` and `0x52`). `0x511FC0` is the race clock. The game's
/// km/h are 153.6 times the speed word, `Speed`'s 216 times: so its 5 and
/// 100 km/h are 7 and 140 here.
static WAVERUNR: Ground = Ground {
    kinds: Kinds::Number,
    left: &[(0x51_dff8, 4)],
    right: &[(0x51_dff8, 4)],
    surfaces: &[Surface { name: "sand", bits: 1 << 2, level: 1.0 }, Surface { name: "ramp", bits: 1 << 3, level: 0.8 }],
    speed: Speed::PerFrame(0x51_df64),
    moving: 7,
    fast: 140,
    only_while: ((0x51_1fc0, 2), 1, 0xffff),
    covers_uncenter: false,
};

/// `0x52C078`: what the game's steering force shakes for (`games/bumps.rs`),
/// one for the whole car: 2 is grass. `0x511232` is 3 while driving.
static SGT24H: Ground = Ground {
    kinds: Kinds::Number,
    left: &[(0x52_c078, 4)],
    right: &[(0x52_c078, 4)],
    surfaces: &[Surface { name: "grass", bits: 1 << 2, level: 1.0 }],
    speed: Speed::Kmh((0x51_119c, 2)),
    moving: 5,
    fast: 250,
    only_while: ((0x51_1232, 2), 3, 3),
    covers_uncenter: false,
};

/// Model 3, big-endian words. A number a wheel, the ones of `SRALLYC`: 0
/// tarmac, 1 cobbles, 2 sand and gravel, 3 dirt, 11 and 12 snow, which the
/// stages are made of, and 6 (and 7, its pair) grass. `0x22CF80` is 1 in a
/// stage.
static SRALLY2: Ground = Ground {
    kinds: Kinds::Number,
    left: &[(0x1b_0c70, 4), (0x1b_0c78, 4)],
    right: &[(0x1b_0c74, 4), (0x1b_0c7c, 4)],
    surfaces: &[Surface { name: "grass", bits: 1 << 6 | 1 << 7, level: 1.0 }],
    speed: Speed::PerSecond(0x22_f3a8),
    moving: 5,
    fast: 200,
    only_while: ((0x22_cf80, 4), 1, 1),
    covers_uncenter: false,
};
