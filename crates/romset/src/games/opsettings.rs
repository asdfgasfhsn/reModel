//! The operator settings of each game whose record has been measured, by
//! running its test menu and reading what it saved (`docs/play.md`, "Cabinet
//! settings"). A game is added here as data only.
//!
//! Left out on purpose: cabinet type (it changes how the game drives the
//! cabinet), link rows (linked play sets them), and a row whose bytes are not
//! all understood (`schamp`'s energy). A game whose free play linked play
//! already patches (`LinkPlay::free_play`) has no free play row: its "Free
//! play" is that one.

use crate::opsettings::{Check, Record, Setting, Sum, Table, Values, W};
use crate::SettingsStore::{BackupRam, Eeprom, IoBoard, Model3Backup, Model3Kept};

/// Every table.
pub static TABLES: &[&Table] = &[
    &DAYTONA, &DESERT, &SRALLYC, &VF2, &VCOP, &VCOP2, &HOTD, &TOPSKATR, &VON, &FVIPERS, &DOA, &MANXTT, &INDY500, &STCC,
    &MOTORAID, &LASTBRNX, &DYNAMCOP, &OVERREV, &SKYTARGT, &WAVERUNR, &SEGAWSKI, &SKISUPRG, &GUNBLADE, &ZEROGUN,
    &PLTKIDS, &DYNABB97, &RCHASE2, &BEL, &SGT24H, &SCHAMP, &VSTRIKER, // Model 3.
    &SCUD, &SCUDA, &SCUDJ, &SCUDPLUS, &SCUDPLUSA, &SRALLY2, &SRALLY2X, &DAYTONA2, &DAYTO2PE, &LEMANS24, &HARLEY,
    &HARLEYA, &HARLEYB, &VF3A, &VF3, &VF3C, &VF3D, &VF3TB, &VS2, &VS215, &VS215O, &VS29815, &VS298, &VS29915, &VS299,
    &VS299A, &VS299B, &VS2V991, &SPIKEOUT, &SPIKEOFE, &OCEANHUN, &LOSTWSGA, &LOSTWSGO, &BASS, &GETBASS, &BASSDX,
    &SWTRILGY, &SWTRILGYA, &SWTRILGYP, &ECA, &ECAU, &ECAJ, &ECAP, &OCEANHUNA, &SKICHAMP, &FVIPERS2, &FVIPERS2O,
];

// --- records -----------------------------------------------------------

/// The I/O board's "SEGA" record (`daytona`, `desert`): CRC-16 at 0x08 over the rest.
const IO_CHECK: &[Check] =
    &[Check { sum: Sum::Ccitt { init: 0, complement: false }, at: 8, from: 0x0a, to: 0x80, pad: 0 }];

const fn io(head: &'static [(usize, &'static [u8])]) -> Record {
    Record { store: IoBoard, head, checks: IO_CHECK, copy: None, shift: 0, mirror: None }
}

/// A CRC-16 at 0x00 over the record's own length (`srallyc`'s kind).
const fn headed<const TO: usize>() -> Check {
    Check { sum: Sum::Ccitt { init: 0xffff, complement: true }, at: 0, from: 2, to: TO, pad: 0 }
}

/// A checksum at 0x08 of an EEPROM record.
const fn at8(sum: Sum, from: usize, to: usize) -> Check {
    Check { sum, at: 8, from, to, pad: 0 }
}

/// A CRC-16, start 0xFFFF and complemented, at 0x08.
const fn crc8(from: usize, to: usize) -> Check {
    at8(Sum::Ccitt { init: 0xffff, complement: true }, from, to)
}

const fn eeprom(
    head: &'static [(usize, &'static [u8])],
    checks: &'static [Check],
    copy: Option<(usize, usize, usize)>,
) -> Record {
    Record { store: Eeprom, head, checks, copy, shift: 0, mirror: None }
}

const fn sram(
    head: &'static [(usize, &'static [u8])],
    checks: &'static [Check],
    copy: Option<(usize, usize, usize)>,
) -> Record {
    Record { store: BackupRam, head, checks, copy, shift: 0, mirror: None }
}

/// The "S32A" records' start values.
const SEED_EB: u32 = 0xdebd_eb00;
const SEED_EC: u32 = 0xdebd_ec00;

/// An "S32A" record of `R` bytes from 0x08 with `FED` summed, its copy right after.
macro_rules! s32a {
    ($format:expr, $r:expr, $fed:expr, $seed:expr) => {
        &[eeprom(&[(0, b"S32A"), (4, $format)], &[at8(Sum::S32a($seed), 0x0a, 0x0a + $fed)], Some((8, $r, 8 + $r)))]
    };
}

/// The block at SRAM 0x3300 (`vf2`, `fvipers`, `schamp`): a coin block and a
/// game block, a CRC-16 each; the game block ends before `$to`.
macro_rules! block3300 {
    ($to:expr) => {
        &[sram(
            &[],
            &[
                Check { sum: Sum::Ccitt { init: 0, complement: false }, at: 0x3300, from: 0x3320, to: 0x332f, pad: 0 },
                Check { sum: Sum::Ccitt { init: 0, complement: false }, at: 0x3302, from: 0x3340, to: $to, pad: 0 },
            ],
            None,
        )]
    };
}

// --- Model 3's records ---------------------------------------------------
//
// A Model 3 cabinet's settings EEPROM, out of its kept file: offsets are
// into its 128 bytes as the file has them, 16-bit words low byte first
// (`crate::opsettings`, the module's head). Every record starts "3MESAG",
// the words of "M3SEGA".

/// The `scud` library's CRC-16/XMODEM of its words at 0x06 over the
/// settings 0x0C-0x45.
const SCUD_CHECK: &[Check] =
    &[Check { sum: Sum::CcittWords { init: 0, complement: false }, at: 6, from: 0x0c, to: 0x46, pad: 0 }];

/// The `scud` library's record (`scud`, `daytona2`, `spikeout`, `harley`,
/// `vs2` ...; docs/model3-link.md, "Step 6: results"): "3MESAG", the check
/// at 0x06, the game's id at 0x08-0x0B, the settings 0x0C-0x45 and a copy
/// of them at 0x46; the whole image again in the backup memory from
/// 0x1E020, a word each 4 bytes, which the game takes when the EEPROM
/// fails its check.
pub const fn scud_library(head: &'static [(usize, &'static [u8])]) -> Record {
    Record {
        store: Model3Kept,
        head,
        checks: SCUD_CHECK,
        copy: Some((0x0c, 0x3a, 0x46)),
        shift: 0,
        mirror: Some((0x1e020, 4)),
    }
}

/// Any game's record of the `scud` library, whatever its id: where link
/// play sets a cabinet's role (`m3::linked`).
pub static SCUD_LIBRARY: &[Record] = &[scud_library(&[(0, b"3MESAG")])];

/// `srally2`'s record: "3MESAG", the game's id at 0x06-0x09 ("RS2C"), a
/// CRC-16/GENIBUS of its words at 0x0A over 0x10-0x7F, no copy.
pub const fn rally2(head: &'static [(usize, &'static [u8])]) -> Record {
    Record {
        store: Model3Kept,
        head,
        checks: &[Check {
            sum: Sum::CcittWords { init: 0xffff, complement: true },
            at: 0x0a,
            from: 0x10,
            to: 0x80,
            pad: 0,
        }],
        copy: None,
        shift: 0,
        mirror: None,
    }
}

/// `srally2`'s record whatever its id (its versions'): where link play sets
/// a cabinet's role.
pub static RALLY2_LIBRARY: &[Record] = &[rally2(&[(0, b"3MESAG")])];

/// The `lemans24` library's record whatever the game's id (`lemans24`'s
/// and the `dirtdvls` sets'; `LEMANS24`'s below, without the id): "3MESAG",
/// a CRC-16 of its words 0x0C-0x43 at 0x06 from 0x5A81 (every image both
/// games' test menus wrote fits it, *run*), no copy, no image in the backup
/// memory. Where link play sets a cabinet's role (docs/model3-link.md,
/// "Version C's roles").
pub static LEMANS_LIBRARY: &[Record] = &[Record {
    store: Model3Kept,
    head: &[(0, b"3MESAG")],
    checks: &[Check { sum: Sum::CcittWords { init: 0x5a81, complement: false }, at: 6, from: 0x0c, to: 0x44, pad: 0 }],
    copy: None,
    shift: 0,
    mirror: None,
}];

// --- settings ----------------------------------------------------------

const fn row(id: &'static str, name: &'static str, values: Values) -> Setting {
    Setting { id, name, help: "", values, ready: true }
}

const fn byte(id: &'static str, name: &'static str, at: &'static [usize], v: &'static [(u8, &'static str)]) -> Setting {
    row(id, name, Values::Byte(at, v))
}

const fn steps(
    id: &'static str,
    name: &'static str,
    at: &'static [usize],
    stored: (u8, u8),
    first: u16,
    step: u16,
) -> Setting {
    row(id, name, Values::Steps { at, stored, first, step })
}

const fn w(at: usize, v: u8) -> W {
    W { at, mask: 0xff, v }
}

/// Some bits of a byte.
const fn bits(at: usize, mask: u8, v: u8) -> W {
    W { at, mask, v }
}

const DIFFICULTY: &str = "Difficulty";
const SOUND: &str = "Sound in attract mode";
const COUNTRY: &str = "Country";

const fn difficulty(at: &'static [usize], v: &'static [(u8, &'static str)]) -> Setting {
    byte("cab-difficulty", DIFFICULTY, at, v)
}
const fn sound(at: &'static [usize], v: &'static [(u8, &'static str)]) -> Setting {
    byte("cab-sound", SOUND, at, v)
}
const fn country(at: &'static [usize], v: &'static [(u8, &'static str)]) -> Setting {
    byte("cab-country", COUNTRY, at, v)
}
const fn free_play(values: Values) -> Setting {
    Setting { id: "cab-free-play", name: "Free play", help: "", values, ready: true }
}

const ON_IS_1: &[(u8, &str)] = &[(0, "Off"), (1, "On")];
const ON_IS_0: &[(u8, &str)] = &[(1, "Off"), (0, "On")];
const JPN_USA_EXP: &[(u8, &str)] = &[(0, "Japan"), (1, "USA"), (2, "Export")];
const USA_JPN_EXP: &[(u8, &str)] = &[(0, "USA"), (1, "Japan"), (2, "Export")];
const EASY_4: &[(u8, &str)] = &[(0, "Easy"), (1, "Normal"), (2, "Hard"), (3, "Hardest")];
const EASY_V: &[(u8, &str)] = &[(0, "Easy"), (1, "Normal"), (2, "Hard"), (3, "Very hard")];
/// `srallyc`, `stcc`, `sgt24h`: stored Normal first, listed by difficulty.
const NORMAL_FIRST: &[(u8, &str)] = &[(1, "Easy"), (0, "Normal"), (2, "Hard"), (3, "Hardest")];
const FIVE_HARDEST: &[(u8, &str)] = &[(0, "Very easy"), (1, "Easy"), (2, "Normal"), (3, "Hard"), (4, "Hardest")];
const NINE: &[(u8, &str)] = &[
    (0, "Easiest"),
    (1, "Very easy"),
    (2, "Easy"),
    (3, "Medium easy"),
    (4, "Normal"),
    (5, "Medium hard"),
    (6, "Hard"),
    (7, "Very hard"),
    (8, "Hardest"),
];
const EIGHTHS: &[(u8, &str)] =
    &[(0, "1/8"), (1, "2/8"), (2, "3/8"), (3, "4/8"), (4, "5/8"), (5, "6/8"), (6, "7/8"), (7, "8/8")];
const NORMAL_LONG: &[(u8, &str)] = &[(0, "Normal"), (1, "Long")];

/// The I/O board and EEPROM games' free play pair: off is 0, 0.
macro_rules! free_pair {
    ($a:expr, $b:expr, $on:expr, $on_b:expr) => {
        free_play(Values::Writes(&[("Off", &[w($a, 0), w($b, 0)]), ("On", &[w($a, $on), w($b, $on_b)])]))
    };
}

// --- games -------------------------------------------------------------

static DAYTONA: Table = Table {
    id: "daytona",
    records: &[io(&[(0, b"SEGA\x40\x82")])],
    settings: &[
        difficulty(&[0x20], EASY_4),
        byte("cab-mode", "Race length", &[0x1c], &[(0, "Normal"), (1, "Grand Prix"), (2, "Endurance")]),
        byte("cab-arrow", "Arrow over your rival", &[0x1d], ON_IS_0),
        sound(&[0x19], ON_IS_0),
        country(&[0x1b], USA_JPN_EXP),
    ],
};

// (Shown easiest first: the stored 4, "Monkey", plays easier than Easy.)
const DESERT_LEVELS: &[(u8, &str)] = &[(4, "Monkey"), (0, "Easy"), (1, "Normal"), (2, "Hard"), (3, "Hardest")];

static DESERT: Table = Table {
    id: "desert",
    records: &[io(&[(0, b"SEGA\x3e\x82")])],
    settings: &[
        byte("cab-difficulty", "Difficulty, desert", &[0x21], DESERT_LEVELS),
        byte("cab-difficulty-2", "Difficulty, canyon", &[0x22], DESERT_LEVELS),
        sound(&[0x19], ON_IS_1),
        country(&[0x1b], JPN_USA_EXP),
        free_pair!(0x10, 0x14, 0x1a, 1),
    ],
};

static SRALLYC: Table = Table {
    id: "srallyc",
    records: &[eeprom(&[(2, &[0x24, 0])], &[headed::<0x24>()], None)],
    settings: &[
        difficulty(&[0x0c], NORMAL_FIRST),
        byte("cab-mode", "Race length", &[0x0d], &[(1, "Short"), (0, "Normal"), (2, "Long"), (3, "Longest")]),
        sound(&[0x08], ON_IS_1),
        country(&[0x09], JPN_USA_EXP),
    ],
};

/// `vf2`'s difficulty writes the stage width and both energies it shows beside it.
macro_rules! vf2_level {
    ($n:expr, $width:expr, $one:expr, $vs:expr) => {
        &[w(0x3342, $n), w(0x334f, $width), w(0x3352, $one), w(0x3354, $vs)]
    };
}

/// Sound and continue are bits of one byte in `vf2`.
const VF2_SOUND: Values = Values::Writes(&[("Off", &[bits(0x3351, 1, 1)]), ("On", &[bits(0x3351, 1, 0)])]);

/// `vf2` divides by zero on free play and its own handler carries on, which
/// the CPU does too (`docs/games/vf2.md`, "Free play, and a divide by zero").
const VF2_FREE_PLAY_READY: bool = true;

static VF2: Table = Table {
    id: "vf2",
    records: block3300!(0x335d),
    settings: &[
        row(
            "cab-difficulty",
            DIFFICULTY,
            Values::Writes(&[
                ("Easy", vf2_level!(0, 16, 176, 220)),
                ("Normal", vf2_level!(1, 15, 160, 200)),
                ("Hard", vf2_level!(2, 14, 144, 180)),
                ("Hardest", vf2_level!(3, 13, 128, 160)),
            ]),
        ),
        steps("cab-rounds", "Rounds to win, one player", &[0x3340], (2, 5), 2, 1),
        steps("cab-rounds-vs", "Rounds to win, versus", &[0x3341], (2, 5), 2, 1),
        row(
            "cab-continue",
            "Continue",
            Values::Writes(&[("Off", &[bits(0x3351, 2, 2)]), ("On", &[bits(0x3351, 2, 0)])]),
        ),
        row("cab-sound", SOUND, VF2_SOUND),
        row(
            "cab-country",
            COUNTRY,
            // For the USA the game also turns DRINK to NG itself (bit 3).
            Values::Writes(&[
                ("Japan", &[w(0x3350, 0), bits(0x3351, 8, 0)]),
                ("USA", &[w(0x3350, 1), bits(0x3351, 8, 8)]),
                ("Export", &[w(0x3350, 2), bits(0x3351, 8, 0)]),
            ]),
        ),
        Setting { ready: VF2_FREE_PLAY_READY, ..free_play(Values::Byte(&[0x3324], &[(0, "Off"), (25, "On")])) },
    ],
};

static VCOP: Table = Table {
    id: "vcop",
    records: &[sram(&[(0, b"SEGA\x55\x82")], &[], Some((0, 0x80, 0x80)))],
    settings: &[
        difficulty(&[0x20], NINE),
        steps("cab-lives", "Lives", &[0x21], (0, 8), 1, 1),
        sound(&[0x19], ON_IS_0),
        country(&[0x1b], USA_JPN_EXP),
        free_pair!(0x10, 0x14, 0x19, 1),
    ],
};

static VCOP2: Table = Table {
    id: "vcop2",
    records: &[sram(&[(0, b"SEGA\x28\x82")], IO_CHECK, Some((0, 0x80, 0x80)))],
    settings: &[
        difficulty(&[0x30], NINE),
        steps("cab-lives", "Lives", &[0x31], (0, 8), 1, 1),
        sound(&[0x19], ON_IS_0),
        country(&[0x1b], USA_JPN_EXP),
        free_pair!(0x10, 0x14, 0x1a, 1),
    ],
};

static HOTD: Table = Table {
    id: "hotd",
    records: s32a!(b"\x55\x66", 40, 39, SEED_EB),
    settings: &[
        difficulty(
            &[0x1a],
            &[(0, "Very easy"), (1, "Medium easy"), (2, "Normal"), (3, "Medium hard"), (4, "Very hard")],
        ),
        byte(
            "cab-lives",
            "Lives: at the start, at most",
            &[0x1c],
            &[
                (0, "1, up to 3"),
                (1, "2, up to 3"),
                (2, "3, up to 3"),
                (3, "1, up to 4"),
                (4, "2, up to 4"),
                (5, "3, up to 4"),
                (6, "4, up to 4"),
                (7, "1, up to 5"),
                (8, "2, up to 5"),
                (9, "3, up to 5"),
                (10, "4, up to 5"),
                (11, "5, up to 5"),
            ],
        ),
        byte("cab-blood", "Blood colour", &[0x1d], &[(0, "Red"), (1, "Green"), (2, "Blue"), (3, "Purple")]),
        sound(&[0x1b], ON_IS_1),
        country(&[0x19], JPN_USA_EXP),
        free_pair!(0x10, 0x11, 0x1a, 1),
    ],
};

static TOPSKATR: Table = Table {
    id: "topskatr",
    records: &[eeprom(&[(0, b"SEGATPSK")], &[crc8(0x10, 0x58)], None)],
    settings: &[
        difficulty(&[0x15], EIGHTHS),
        sound(&[0x14], ON_IS_1),
        free_play(Values::Writes(&[("Off", &[w(0x4e, 0), w(0x40, 0xf2)]), ("On", &[w(0x4e, 0x1a), w(0x40, 0xfa)])])),
    ],
};

/// `von` keeps its settings twice and believes the backup SRAM, where they are
/// six bytes on from the EEPROM's.
const VON_SRAM: Record = Record {
    store: BackupRam,
    head: &[(0, b"SEGA.AM#3.VRON.")],
    checks: &[Check { sum: Sum::Table(SEED_EB), at: 0x14, from: 0x16, to: 0x38, pad: 0 }],
    copy: Some((0, 0x20c, 0x20c)),
    shift: 6,
    mirror: None,
};

/// `von`'s play time: seconds / 5 - 1, or death match.
const VON_TIME: &[(u8, &str)] = &[
    (5, "30 s"),
    (6, "35 s"),
    (7, "40 s"),
    (8, "45 s"),
    (9, "50 s"),
    (10, "55 s"),
    (11, "60 s"),
    (12, "65 s"),
    (13, "70 s"),
    (14, "75 s"),
    (15, "80 s"),
    (16, "85 s"),
    (17, "90 s"),
    (18, "95 s"),
    (0xff, "Death match"),
];

static VON: Table = Table {
    id: "von",
    records: &[VON_SRAM, eeprom(&[(0, b"SEGAMSB4")], &[at8(Sum::Table(SEED_EB), 0x0c, 0x32)], Some((0, 0x3c, 0x3c)))],
    settings: &[
        difficulty(&[0x1b], &[(3, "Easy"), (0, "Normal"), (1, "Hard"), (2, "Very hard")]),
        byte("cab-time", "Time a round, one player", &[0x10], VON_TIME),
        byte("cab-time-vs", "Time a round, versus", &[0x14], VON_TIME),
        steps("cab-rounds", "Rounds to win, one player", &[0x15], (0, 4), 1, 1),
        steps("cab-rounds-vs", "Rounds to win, versus", &[0x19], (0, 4), 1, 1),
        byte("cab-sound", SOUND, &[0x1c], &[(0, "Off"), (1, "Soft"), (2, "Loud")]),
    ],
};

/// `fvipers`'s difficulty, with the energies beside it (Easy's are not measured).
macro_rules! fvipers_level {
    ($n:expr, $one:expr, $vs:expr) => {
        &[w(0x3342, $n), w(0x3352, $one), w(0x3354, $vs)]
    };
}

static FVIPERS: Table = Table {
    id: "fvipers",
    records: block3300!(0x335d),
    settings: &[
        row(
            "cab-difficulty",
            DIFFICULTY,
            Values::Writes(&[
                ("Normal", fvipers_level!(1, 160, 200)),
                ("Hard", fvipers_level!(2, 144, 180)),
                ("Hardest", fvipers_level!(3, 128, 160)),
            ]),
        ),
        steps("cab-rounds", "Rounds to win, one player", &[0x3340], (2, 5), 2, 1),
        steps("cab-rounds-vs", "Rounds to win, versus", &[0x3341], (2, 5), 2, 1),
        row("cab-sound", SOUND, VF2_SOUND),
        country(&[0x3350], JPN_USA_EXP),
        free_play(Values::Byte(&[0x3324], &[(0, "Off"), (26, "On")])),
    ],
};

const DOA_LEVELS: &[(u8, &str)] = &[(1, "Easy"), (0, "Normal"), (2, "Hard"), (3, "Very hard")];

static DOA: Table = Table {
    id: "doa",
    records: &[eeprom(&[(0, b"S32A"), (4, b"\x77\x07")], &[at8(Sum::Bytes, 0x0a, 0x2c)], Some((8, 36, 0x2c)))],
    settings: &[
        byte("cab-difficulty", "Difficulty, against the computer", &[0x17], DOA_LEVELS),
        byte("cab-energy", "Energy, against the computer", &[0x18], DOA_LEVELS),
        byte("cab-energy-vs", "Energy, versus", &[0x19], DOA_LEVELS),
        steps("cab-rounds", "Rounds to win, one player", &[0x1a], (2, 5), 2, 1),
        steps("cab-rounds-vs", "Rounds to win, versus", &[0x1b], (2, 5), 2, 1),
        sound(&[0x1c], ON_IS_1),
        country(&[0x1e], JPN_USA_EXP),
        free_play(Values::Byte(&[0x10], &[(0, "Off"), (0x1a, "On")])),
    ],
};

static MANXTT: Table = Table {
    id: "manxtt",
    records: &[eeprom(&[(2, &[0x38, 0])], &[headed::<0x38>()], None)],
    settings: &[
        difficulty(&[0x0e, 0x10], EASY_4),
        steps("cab-laps", "Laps", &[0x16, 0x18], (1, 4), 2, 1),
        byte("cab-difficulty-2", "Difficulty, time trial", &[0x0f, 0x11], EASY_4),
        steps("cab-laps-2", "Laps, time trial", &[0x17, 0x19], (1, 4), 2, 1),
        byte("cab-mode", "Race mode", &[0x0d], &[(0, "Race"), (1, "Time trial")]),
        sound(&[0x08], ON_IS_1),
        country(&[0x09], JPN_USA_EXP),
    ],
};

static INDY500: Table = Table {
    id: "indy500",
    records: s32a!(b"\x07\x09", 36, 34, SEED_EC),
    settings: &[
        difficulty(&[0x19], FIVE_HARDEST),
        byte("cab-mode", "Race length", &[0x18], NORMAL_LONG),
        byte("cab-handicap", "Handicap", &[0x1a], ON_IS_1),
        sound(&[0x1b], ON_IS_1),
        country(&[0x16], JPN_USA_EXP),
    ],
};

/// `stcc` keeps several settings in the bits of two bytes. No country row:
/// its test menu changes coin bytes with the country, and what the game does
/// with the country bits alone has not been checked.
static STCC: Table = Table {
    id: "stcc",
    records: &[eeprom(&[(0, b"SEGASTCb")], &[crc8(0x10, 0x80)], None)],
    settings: &[
        row(
            "cab-difficulty",
            DIFFICULTY,
            Values::Writes(&[
                ("Easy", &[bits(0x11, 6, 2)]),
                ("Normal", &[bits(0x11, 6, 0)]),
                ("Hard", &[bits(0x11, 6, 4)]),
                ("Hardest", &[bits(0x11, 6, 6)]),
            ]),
        ),
        row(
            "cab-mode",
            "Race length",
            Values::Writes(&[
                ("Short", &[bits(0x11, 0x18, 0x08)]),
                ("Normal", &[bits(0x11, 0x18, 0)]),
                ("Long", &[bits(0x11, 0x18, 0x10)]),
                ("Grand Prix", &[bits(0x11, 0x18, 0x18)]),
            ]),
        ),
        row("cab-sound", SOUND, Values::Writes(&[("Off", &[bits(0x10, 1, 0)]), ("On", &[bits(0x10, 1, 1)])])),
    ],
};

static MOTORAID: Table = Table {
    id: "motoraid",
    records: s32a!(b"\x92\xbc", 36, 34, SEED_EC),
    settings: &[
        difficulty(&[0x19], &[(0, "Very easy"), (1, "Easy"), (2, "Normal"), (3, "Hard"), (4, "Very hard")]),
        byte("cab-mode", "Race length", &[0x18], &[(0, "Standard"), (1, "Long")]),
        byte("cab-enemy", "Rival riders", &[0x1a], &[(0, "Normal"), (1, "Strong")]),
        sound(&[0x1b], ON_IS_1),
        country(&[0x16], JPN_USA_EXP),
    ],
};

/// `lastbrnx` has an "S32A" header and `von`'s checksum.
static LASTBRNX: Table = Table {
    id: "lastbrnx",
    records: &[eeprom(
        &[(0, b"S32A"), (4, b"\x69\x21")],
        &[at8(Sum::Table(SEED_EB), 0x0a, 0x44)],
        Some((8, 0x3c, 0x44)),
    )],
    settings: &[
        difficulty(&[0x1d], EASY_4),
        steps("cab-rounds", "Rounds to win, one player", &[0x20], (2, 5), 2, 1),
        steps("cab-rounds-vs", "Rounds to win, versus", &[0x21], (2, 5), 2, 1),
        byte("cab-vs-finish", "VS finish", &[0x1e], ON_IS_1),
        byte("cab-survival", "Survival mode", &[0x1f], ON_IS_1),
        sound(&[0x1b], ON_IS_1),
        free_play(Values::Byte(&[0x15], &[(1, "Off"), (27, "On")])),
    ],
};

static DYNAMCOP: Table = Table {
    id: "dynamcop",
    records: s32a!(b"\xf5\x0e", 40, 39, SEED_EB),
    settings: &[
        steps("cab-difficulty", DIFFICULTY, &[0x1a], (0, 7), 0, 1),
        steps("cab-energy", "Life", &[0x24], (0, 32), 64, 8),
        sound(&[0x1f], ON_IS_1),
        free_pair!(0x10, 0x11, 0x1a, 1),
    ],
};

static OVERREV: Table = Table {
    id: "overrev",
    records: s32a!(b"\x06\x49", 52, 50, SEED_EB),
    settings: &[
        difficulty(&[0x2a], EASY_V),
        steps("cab-time", "Time limit difficulty", &[0x28], (0, 4), 1, 1),
        sound(&[0x1a], ON_IS_0),
        country(&[0x26], &[(0, "Japan"), (1, "USA"), (2, "Europe")]),
    ],
};

static SKYTARGT: Table = Table {
    id: "skytargt",
    records: s32a!(b"\x08\x87", 40, 39, SEED_EB),
    settings: &[
        difficulty(&[0x1b], EASY_4),
        sound(&[0x1c], ON_IS_1),
        country(&[0x19], JPN_USA_EXP),
        free_pair!(0x10, 0x11, 0x1a, 1),
    ],
};

static WAVERUNR: Table = Table {
    id: "waverunr",
    records: s32a!(b"\x17\xa9", 36, 34, SEED_EC),
    settings: &[
        difficulty(&[0x19], FIVE_HARDEST),
        byte("cab-mode", "Race length", &[0x18], NORMAL_LONG),
        byte("cab-handicap", "Handicap", &[0x1a], ON_IS_1),
        sound(&[0x1b], ON_IS_1),
        country(&[0x16], JPN_USA_EXP),
    ],
};

static SEGAWSKI: Table = Table {
    id: "segawski",
    records: s32a!(b"\x23\x78", 32, 30, SEED_EC),
    settings: &[
        difficulty(&[0x19], FIVE_HARDEST),
        sound(&[0x1a], ON_IS_1),
        free_play(Values::Writes(&[
            ("Off", &[w(0x10, 0x0b), w(0x11, 2), w(0x17, 0)]),
            ("On", &[w(0x10, 0x1a), w(0x11, 1), w(0x17, 1)]),
        ])),
    ],
};

static SKISUPRG: Table = Table {
    id: "skisuprg",
    records: s32a!(b"\x41\x19", 40, 39, SEED_EB),
    settings: &[
        steps("cab-time", "Time at the start", &[0x1b], (0, 20), 0, 1),
        steps("cab-time-2", "Stage time, White Forest", &[0x1c], (0, 20), 0, 1),
        steps("cab-time-3", "Stage time, Night Valley", &[0x1d], (0, 20), 0, 1),
        steps("cab-time-4", "Stage time, Wild King", &[0x1e], (0, 20), 0, 1),
        sound(&[0x1f], ON_IS_1),
        country(&[0x19], JPN_USA_EXP),
    ],
};

static GUNBLADE: Table = Table {
    id: "gunblade",
    records: &[eeprom(
        &[(0, b"SEGAGBNY")],
        // The game sums 0x4A bytes from 0x10, the last two of them zero in its copy.
        &[Check { sum: Sum::Ccitt { init: 0xffff, complement: true }, at: 8, from: 0x10, to: 0x58, pad: 2 }],
        None,
    )],
    settings: &[
        difficulty(&[0x19], EIGHTHS),
        byte("cab-difficulty-2", "Difficulty of the shifting", &[0x17], EIGHTHS),
        steps("cab-lives", "Lives", &[0x1a], (1, 7), 1, 1),
        sound(&[0x14], ON_IS_1),
        country(&[0x15], JPN_USA_EXP),
        free_play(Values::Writes(&[("Off", &[w(0x4e, 0), w(0x40, 0xf2)]), ("On", &[w(0x4e, 0x1a), w(0x40, 0xfa)])])),
    ],
};

static ZEROGUN: Table = Table {
    id: "zerogun",
    records: s32a!(b"\x5f\x02", 20, 18, SEED_EB),
    settings: &[
        difficulty(&[0x15], EASY_V),
        steps("cab-lives", "Lives", &[0x16], (1, 4), 1, 1),
        sound(&[0x14], ON_IS_1),
        free_play(Values::Byte(&[0x11], &[(0, "Off"), (2, "On")])),
    ],
};

static PLTKIDS: Table = Table {
    id: "pltkids",
    records: s32a!(b"\xca\x02", 28, 26, SEED_EB),
    settings: &[
        difficulty(&[0x11], &[(0, "Easy"), (1, "Normal"), (2, "Difficult"), (3, "More difficult")]),
        steps("cab-lives", "Lives", &[0x10], (0, 4), 1, 1),
        sound(&[0x12], ON_IS_1),
        free_play(Values::Byte(&[0x14], &[(0, "Off"), (2, "On")])),
    ],
};

static DYNABB97: Table = Table {
    id: "dynabb97",
    records: s32a!(b"\x23\x22", 28, 26, SEED_EB),
    settings: &[
        difficulty(&[0x18], EASY_4),
        steps("cab-innings", "Innings a credit", &[0x1d], (0, 2), 1, 1),
        sound(&[0x19], ON_IS_1),
        free_play(Values::Byte(&[0x10], &[(0, "Off"), (0x1a, "On")])),
    ],
};

static RCHASE2: Table = Table {
    id: "rchase2",
    records: &[eeprom(&[(2, &[0x2c, 0])], &[headed::<0x2c>()], None)],
    settings: &[
        difficulty(&[0x0c], EIGHTHS),
        sound(&[0x08], ON_IS_1),
        country(&[0x09], JPN_USA_EXP),
        free_play(Values::Writes(&[("Off", &[w(0x22, 0), w(0x18, 0xf2)]), ("On", &[w(0x22, 0x19), w(0x18, 0xfa)])])),
    ],
};

static BEL: Table = Table {
    id: "bel",
    records: &[eeprom(
        &[(4, b"LMC!")],
        &[Check { sum: Sum::Words, at: 0, from: 2, to: 0x28, pad: 0 }],
        Some((0, 0x28, 0x40)),
    )],
    settings: &[
        steps("cab-difficulty", DIFFICULTY, &[0x22], (0, 9), 1, 1),
        sound(&[0x13], ON_IS_1),
        country(&[0x15], JPN_USA_EXP),
        free_pair!(0x0a, 0x0e, 0x1a, 1),
    ],
};

/// `sgt24h`'s settings are in the backup SRAM, unsummed.
static SGT24H: Table = Table {
    id: "sgt24h",
    records: &[sram(&[(0, b"\x85\xad")], &[], None)],
    settings: &[
        difficulty(&[0x14], NORMAL_FIRST),
        steps("cab-enemy", "Computer cars' level", &[0x16], (0, 3), 1, 1),
        byte("cab-mode", "Race length", &[0x1c], NORMAL_LONG),
        sound(&[0x20], ON_IS_0),
        country(&[0x1a], &[(0, "Japan"), (1, "USA"), (2, "Europe")]),
    ],
};

static SCHAMP: Table = Table {
    id: "schamp",
    records: block3300!(0x3360),
    settings: &[
        difficulty(&[0x3342], EASY_4),
        steps("cab-time", "Time a round", &[0x3351], (2, 8), 30, 10),
        steps("cab-rounds", "Rounds to win, one player", &[0x3340], (2, 5), 2, 1),
        steps("cab-rounds-vs", "Rounds to win, versus", &[0x3341], (2, 5), 2, 1),
        row(
            "cab-continue",
            "Continue",
            Values::Writes(&[("Off", &[bits(0x3353, 2, 2)]), ("On", &[bits(0x3353, 2, 0)])]),
        ),
        row("cab-sound", SOUND, Values::Writes(&[("Off", &[bits(0x3353, 1, 1)]), ("On", &[bits(0x3353, 1, 0)])])),
        country(&[0x3352], JPN_USA_EXP),
        free_play(Values::Byte(&[0x3324], &[(0, "Off"), (26, "On")])),
    ],
};

static VSTRIKER: Table = Table {
    id: "vstriker",
    records: &[sram(&[(0, b"SEGA\x12\x82")], IO_CHECK, Some((0, 0x80, 0x80)))],
    settings: &[
        difficulty(&[0x20], EASY_4),
        byte(
            "cab-time",
            "Match length",
            &[0x21],
            &[(0, "1:15"), (1, "1:30"), (2, "1:45"), (3, "2:00"), (4, "2:15"), (5, "2:30"), (6, "2:45"), (7, "3:00")],
        ),
        sound(&[0x19], ON_IS_0),
        country(&[0x1b], USA_JPN_EXP),
        free_pair!(0x10, 0x14, 25, 1),
    ],
};

// --- Model 3's coin pages ------------------------------------------------
//
// Every Model 3 game measured has the same COIN/CREDIT SETTING list, #1 to
// #26 and #27 FREE PLAY (each set's COIN ASSIGNMENTS page shot at every
// number, 2026-12-29; `oceanhun` offers 15 of them, for its one chute), so
// its labels are written once here and each game's layout of the bytes
// once below it. The row is the whole list, not Model 2's free play pair
// (Off and On): a Model 2 game's coin setting is the same kind of number
// (`desert`'s 0x10, `vf2`'s 0x3324), but no Model 2 game's list has been
// walked and named yet, so its row stays the pair until it is; then it is
// this row (`cab-coins`) with that game's layout.

/// One COIN/CREDIT SETTING: its number, its label (chute #1's coins and
/// credits, and chute #2's after a slash where they differ, as the test
/// menu shows them), chute #1's alone (a one-chute game's), and the four
/// counts the MANUAL SETTING page holds for it, which some games' menus
/// write beside the number: COIN TO CREDIT, the chute #2 and chute #1
/// multipliers and BONUS ADDER (`harley`'s 0x12, 0x14, 0x15, 0x17).
#[derive(Clone, Copy)]
struct Coin {
    n: u8,
    label: &'static str,
    one: &'static str,
    p: [u8; 4],
}

const fn coin(n: u8, label: &'static str, one: &'static str, p: [u8; 4]) -> Coin {
    Coin { n, label, one, p }
}

/// The list, in the test menu's order.
const COINS: [Coin; 27] = [
    coin(1, "#1: 1 coin 1 credit", "#1: 1 coin 1 credit", [1, 1, 1, 0]),
    coin(2, "#2: 1 coin 2 credits / 1 coin 1 credit", "#2: 1 coin 2 credits", [1, 1, 2, 0]),
    coin(3, "#3: 1 coin 3 credits / 1 coin 1 credit", "#3: 1 coin 3 credits", [1, 1, 3, 0]),
    coin(4, "#4: 1 coin 4 credits / 1 coin 1 credit", "#4: 1 coin 4 credits", [1, 1, 4, 0]),
    coin(5, "#5: 1 coin 5 credits / 1 coin 1 credit", "#5: 1 coin 5 credits", [1, 1, 5, 0]),
    coin(6, "#6: 1 coin 2 credits", "#6: 1 coin 2 credits", [1, 2, 2, 0]),
    coin(7, "#7: 1 coin 5 credits / 1 coin 2 credits", "#7: 1 coin 5 credits", [1, 2, 5, 0]),
    coin(8, "#8: 1 coin 3 credits", "#8: 1 coin 3 credits", [1, 3, 3, 0]),
    coin(9, "#9: 1 coin 4 credits", "#9: 1 coin 4 credits", [1, 4, 4, 0]),
    coin(10, "#10: 1 coin 5 credits", "#10: 1 coin 5 credits", [1, 5, 5, 0]),
    coin(11, "#11: 1 coin 6 credits", "#11: 1 coin 6 credits", [1, 6, 6, 0]),
    coin(12, "#12: 2 coins 1 credit", "#12: 2 coins 1 credit", [2, 1, 1, 0]),
    coin(13, "#13: 1 coin 1 credit / 2 coins 1 credit", "#13: 1 coin 1 credit", [2, 1, 2, 0]),
    coin(14, "#14: 1 coin 2 credits / 2 coins 1 credit", "#14: 1 coin 2 credits", [2, 1, 4, 0]),
    coin(15, "#15: 1 coin 1 credit, 2 coins 3 credits", "#15: 1 coin 1 credit, 2 coins 3 credits", [1, 1, 1, 2]),
    coin(16, "#16: 1 coin 3 credits / 1 coin 1 credit, 2 coins 3 credits", "#16: 1 coin 3 credits", [1, 1, 2, 2]),
    coin(17, "#17: 3 coins 1 credit", "#17: 3 coins 1 credit", [3, 1, 1, 0]),
    coin(18, "#18: 4 coins 1 credit", "#18: 4 coins 1 credit", [4, 1, 1, 0]),
    coin(19, "#19: 1 coin 1 credit, 2 coins 2 credits, 3 coins 3 credits, 4 coins 5 credits", "#19: 1 coin 1 credit, 2 coins 2 credits, 3 coins 3 credits, 4 coins 5 credits", [1, 1, 1, 4]),
    coin(20, "#20: 1 coin 5 credits / 1 coin 1 credit, 2 coins 2 credits, 3 coins 3 credits, 4 coins 5 credits", "#20: 1 coin 5 credits", [1, 1, 4, 4]),
    coin(21, "#21: 5 coins 1 credit", "#21: 5 coins 1 credit", [5, 1, 1, 0]),
    coin(22, "#22: 1 coin 2 credits / 3 coins 1 credit, 5 coins 2 credits", "#22: 1 coin 2 credits", [3, 1, 5, 5]),
    coin(23, "#23: 2 coins 1 credit, 4 coins 2 credits, 5 coins 3 credits", "#23: 2 coins 1 credit, 4 coins 2 credits, 5 coins 3 credits", [2, 1, 1, 5]),
    coin(24, "#24: 1 coin 3 credits / 2 coins 1 credit, 4 coins 2 credits, 5 coins 3 credits", "#24: 1 coin 3 credits", [2, 1, 5, 5]),
    coin(25, "#25: 1 coin 1 credit, 2 coins 2 credits, 3 coins 3 credits, 4 coins 4 credits, 5 coins 6 credits", "#25: 1 coin 1 credit, 2 coins 2 credits, 3 coins 3 credits, 4 coins 4 credits, 5 coins 6 credits", [1, 1, 1, 5]),
    coin(26, "#26: 1 coin 6 credits / 1 coin 1 credit, 2 coins 2 credits, 3 coins 3 credits, 4 coins 4 credits, 5 coins 6 credits", "#26: 1 coin 6 credits", [1, 1, 5, 5]),
    coin(27, "#27: Free play", "#27: Free play", [1, 1, 1, 0]),
];

/// Each setting's bytes in one game's layout: `|c| [W; L]` over the list.
macro_rules! coin_bytes {
    ($len:expr, |$c:ident| $body:expr) => {{
        let mut out = [[W { at: 0, mask: 0, v: 0 }; $len]; 27];
        let mut i = 0;
        while i < 27 {
            let $c = COINS[i];
            out[i] = $body;
            i += 1;
        }
        out
    }};
}

/// The choices of `numbers` (the whole list, or a game's part of it), each
/// with its bytes; labelled chute #1's alone where `one`.
const fn coin_choices<const L: usize, const N: usize>(
    bytes: &'static [[W; L]; 27],
    numbers: [u8; N],
    one: bool,
) -> [(&'static str, &'static [W]); N] {
    let mut out: [(&'static str, &'static [W]); N] = [("", &[]); N];
    let mut i = 0;
    while i < N {
        let at = numbers[i] as usize - 1;
        let c = COINS[at];
        out[i] = (if one { c.one } else { c.label }, &bytes[at]);
        i += 1;
    }
    out
}

const ALL_COINS: [u8; 27] = {
    let mut out = [0; 27];
    let mut i = 0;
    while i < 27 {
        out[i] = i as u8 + 1;
        i += 1;
    }
    out
};

const fn coins_row(values: Values) -> Setting {
    Setting { id: "cab-coins", name: "Coins", help: "", values, ready: true }
}

/// The number alone at 0x16 (`scud`, `daytona2`, `spikeout`, `vs2` ...):
/// their menus write nothing else.
static SCUD_COIN_BYTES: [[W; 1]; 27] = coin_bytes!(1, |c| [w(0x16, c.n)]);
static SCUD_COIN_LIST: [(&str, &[W]); 27] = coin_choices(&SCUD_COIN_BYTES, ALL_COINS, false);
const SCUD_COINS: Setting = coins_row(Values::Writes(&SCUD_COIN_LIST));

/// `harley`'s: the number at 0x16 and the MANUAL SETTING page's counts.
/// The game goes by the number alone (docs/games/harley.md, "Cabinet
/// settings": a new cabinet holds #6's counts under its #12 and plays #12),
/// so the row reads the number alone.
static HARLEY_COIN_BYTES: [[W; 5]; 27] =
    coin_bytes!(5, |c| [w(0x16, c.n), w(0x12, c.p[0]), w(0x14, c.p[1]), w(0x15, c.p[2]), w(0x17, c.p[3])]);
static HARLEY_COIN_LIST: [(&str, &[W]); 27] = coin_choices(&HARLEY_COIN_BYTES, ALL_COINS, false);

/// `lemans24`'s and `lostwsga`'s: `harley`'s, the number less one.
static LEMANS_COIN_BYTES: [[W; 5]; 27] =
    coin_bytes!(5, |c| [w(0x16, c.n - 1), w(0x12, c.p[0]), w(0x14, c.p[1]), w(0x15, c.p[2]), w(0x17, c.p[3])]);
static LEMANS_COIN_LIST: [(&str, &[W]); 27] = coin_choices(&LEMANS_COIN_BYTES, ALL_COINS, false);
pub(super) const LEMANS_COINS: Setting = coins_row(Values::Writes(&LEMANS_COIN_LIST));

/// `oceanhun`'s 15, for its one chute: `harley`'s bytes, read by the
/// number alone, as the game goes by it: a new cabinet holds 2 and 2 at
/// 0x14 and 0x15 under #1, not the 1 and 1 its menu writes for #1, and one
/// coin gives it one credit.
static OCEAN_COIN_LIST: [(&str, &[W]); 15] =
    coin_choices(&HARLEY_COIN_BYTES, [1, 2, 3, 4, 5, 11, 12, 15, 17, 18, 19, 21, 23, 25, 27], true);

/// `srally2`'s: the number less one in bits of 0x10 and 0x11 (0x10's 0x20
/// says FREE PLAY), and the counts packed (0x12's top three bits, and twice
/// the fourth count and one in its low five).
static RALLY2_COIN_BYTES: [[W; 5]; 27] = coin_bytes!(5, |c| [
    w(0x10, ((c.n - 1) & 3) << 6 | if c.n == 27 { 0x20 } else { 0 }),
    bits(0x11, 0x07, (c.n - 1) >> 2),
    w(0x12, c.p[0] << 5 | (2 * c.p[3] + 1)),
    w(0x14, c.p[2]),
    w(0x17, c.p[1]),
]);
static RALLY2_COIN_LIST: [(&str, &[W]); 27] = coin_choices(&RALLY2_COIN_BYTES, ALL_COINS, false);

/// `swtrilgy`'s: `srally2`'s, but 0x10's low bits are its CREDIT TO START
/// line's (`SWTRILGY_CREDITS`), so the number and FREE PLAY are written
/// as bits there.
static SWTRILGY_COIN_BYTES: [[W; 5]; 27] = coin_bytes!(5, |c| [
    bits(0x10, 0xe0, ((c.n - 1) & 3) << 6 | if c.n == 27 { 0x20 } else { 0 }),
    bits(0x11, 0x07, (c.n - 1) >> 2),
    w(0x12, c.p[0] << 5 | (2 * c.p[3] + 1)),
    w(0x14, c.p[2]),
    w(0x17, c.p[1]),
]);
static SWTRILGY_COIN_LIST: [(&str, &[W]); 27] = coin_choices(&SWTRILGY_COIN_BYTES, ALL_COINS, false);

/// `vf3a`'s, in its backup memory block: the number at 0x1E030 and the
/// counts beside it (0x1E038 is 1 for FREE PLAY).
static VF3_COIN_BYTES: [[W; 5]; 27] = coin_bytes!(5, |c| [
    w(0x1e030, c.n),
    w(0x1e034, c.p[2]),
    w(0x1e035, c.p[0]),
    w(0x1e038, if c.n == 27 { 1 } else { c.p[3] }),
    w(0x1e039, c.p[1]),
]);
static VF3_COIN_LIST: [(&str, &[W]); 27] = coin_choices(&VF3_COIN_BYTES, ALL_COINS, false);

/// CREDIT TO START and CONTINUE, one line of the test menu, as pairs.
macro_rules! credits {
    ($(($start:literal, $more:literal) => $w:expr),* $(,)?) => {
        &[$((concat!($start, " to start, ", $more, " to continue"), $w)),*]
    };
}

const fn credits_row(id: &'static str, name: &'static str, values: Values) -> Setting {
    Setting { id, name, help: "", values, ready: true }
}

/// The pairs `vs2`'s and `lemans24`'s menus offer.
macro_rules! credits_11 {
    ($f:ident) => {
        credits![
            (1, 1) => $f!(1, 1, 0), (2, 1) => $f!(2, 1, 1), (3, 1) => $f!(3, 1, 2), (3, 2) => $f!(3, 2, 3),
            (4, 1) => $f!(4, 1, 4), (4, 2) => $f!(4, 2, 5), (4, 3) => $f!(4, 3, 6), (5, 1) => $f!(5, 1, 7),
            (5, 2) => $f!(5, 2, 8), (5, 3) => $f!(5, 3, 9), (5, 4) => $f!(5, 4, 10),
        ]
    };
}
/// Every pair up to five, continue no more than start (`spikeout`, `vf3a`).
macro_rules! credits_15 {
    ($f:ident) => {
        credits![
            (1, 1) => $f!(1, 1), (2, 1) => $f!(2, 1), (2, 2) => $f!(2, 2), (3, 1) => $f!(3, 1),
            (3, 2) => $f!(3, 2), (3, 3) => $f!(3, 3), (4, 1) => $f!(4, 1), (4, 2) => $f!(4, 2),
            (4, 3) => $f!(4, 3), (4, 4) => $f!(4, 4), (5, 1) => $f!(5, 1), (5, 2) => $f!(5, 2),
            (5, 3) => $f!(5, 3), (5, 4) => $f!(5, 4), (5, 5) => $f!(5, 5),
        ]
    };
}

/// `vs2`'s: start at 0x0E and 0x10, continue at 0x11 and 0x13, the pair's
/// place in the list at 0x22.
macro_rules! vs2_credit {
    ($s:expr, $c:expr, $i:expr) => {
        &[w(0x0e, $s), w(0x10, $s), w(0x11, $c), w(0x13, $c), w(0x22, $i)]
    };
}
const VS2_CREDITS: Setting = credits_row("cab-credits", "Credits", Values::Writes(credits_11!(vs2_credit)));

/// `lemans24`'s: start at 0x0E, continue at 0x11, twice each at 0x10 and
/// 0x13; read by the first two, as a new cabinet holds 1 and 1 at 0x10 and
/// 0x13 under 1 and 1.
macro_rules! lemans_credit {
    ($s:expr, $c:expr, $i:expr) => {
        &[w(0x0e, $s), w(0x11, $c), w(0x10, 2 * $s), w(0x13, 2 * $c)]
    };
}
const LEMANS_CREDITS: Setting =
    credits_row("cab-credits", "Credits", Values::Keyed { read: 2, choices: credits_11!(lemans_credit) });

/// `swtrilgy`'s: the pair's place in the list in bits 1-4 of 0x10, and
/// start and continue doubled in the high and low nibbles of 0x13.
macro_rules! swtrilgy_credit {
    ($s:expr, $c:expr, $i:expr) => {
        &[bits(0x10, 0x1e, 2 * $i), w(0x13, (2 * $s) << 4 | 2 * $c)]
    };
}
const SWTRILGY_CREDITS: Setting = credits_row("cab-credits", "Credits", Values::Writes(credits_11!(swtrilgy_credit)));

/// `spikeout`'s: start at 0x0E, continue at 0x11.
macro_rules! spike_credit {
    ($s:expr, $c:expr) => {
        &[w(0x0e, $s), w(0x11, $c)]
    };
}
const SPIKEOUT_CREDITS: Setting = credits_row("cab-credits", "Credits", Values::Writes(credits_15!(spike_credit)));

/// `vf3a`'s, for one player and for versus.
macro_rules! vf3_credit {
    ($s:expr, $c:expr) => {
        &[w(0x1e029, $s), w(0x1e02d, $c)]
    };
}
macro_rules! vf3_credit_vs {
    ($s:expr, $c:expr) => {
        &[w(0x1e028, $s), w(0x1e02c, $c)]
    };
}
const VF3_CREDITS: Setting = credits_row("cab-credits", "Credits, one player", Values::Writes(credits_15!(vf3_credit)));
const VF3_CREDITS_VS: Setting =
    credits_row("cab-credits-vs", "Credits, versus", Values::Writes(credits_15!(vf3_credit_vs)));

/// COIN CHUTE TYPE: COMMON or INDIVIDUAL.
macro_rules! chutes {
    ($at:expr) => {
        byte("cab-chutes", "Coin chutes", &[$at], &[(0, "Common"), (1, "Individual")])
    };
}

const RALLY2_COINS: Setting = coins_row(Values::Writes(&RALLY2_COIN_LIST));
const SWTRILGY_COINS: Setting = coins_row(Values::Writes(&SWTRILGY_COIN_LIST));
const HARLEY_COINS: Setting = coins_row(Values::Keyed { read: 1, choices: &HARLEY_COIN_LIST });
const VF3_COINS: Setting = coins_row(Values::Writes(&VF3_COIN_LIST));

// --- Model 3 games -------------------------------------------------------
//
// Measured by changing each line of the test menu and diffing the kept
// file's EEPROM (docs/games/<set>.md, "Cabinet settings"). Left out as on
// Model 2: the link rows and cabinet type (LINK ID, CAR NUMBER, CABINET
// TYPE; `srally2`'s LINK TYPE, CABINET TYPE and COCKPIT REACTION, which
// the cabinet type hides), `scud`'s MULTI DISPLAY (its ON asks for a
// picture the board model does not draw) and the MANUAL SETTING pages
// (and `dayto2pe`'s ADDITIONAL SETTING): a record set there holds none of
// the coin row's choices, which hides the row. The games' save counters (`scud` 0x0C, `srally2` 0x0E) are left
// as they are: a file with the settings changed and the counter not is
// taken (both checked).

const SCUD_MODE: Setting =
    byte("cab-mode", "Race length", &[0x22], &[(0, "Normal (sprint)"), (1, "Grand Prix"), (2, "Endurance")]);
const SCUD_MOTOR: Setting = byte(
    "cab-motor",
    "Motor power",
    &[0x27],
    &[(0, "50%"), (1, "60%"), (2, "70%"), (3, "80%"), (4, "90%"), (5, "100%")],
);

static SCUD: Table = Table {
    id: "scud",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x18, 0xa2, 0x04, 0x01])])],
    settings: &[difficulty(&[0x20], EASY_4), SCUD_MODE, SCUD_MOTOR, sound(&[0x23], ON_IS_1), SCUD_COINS],
};

static SCUDA: Table = Table {
    id: "scuda",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x18, 0xa2, 0x03, 0x01])])],
    settings: &[
        difficulty(&[0x20], EASY_4),
        SCUD_MODE,
        SCUD_MOTOR,
        sound(&[0x23], ON_IS_1),
        country(&[0x19], JPN_USA_EXP),
        SCUD_COINS,
    ],
};

static SCUDJ: Table = Table {
    id: "scudj",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x18, 0xa2, 0x01, 0x01])])],
    settings: &[
        difficulty(&[0x20], EASY_4),
        SCUD_MODE,
        SCUD_MOTOR,
        sound(&[0x23], ON_IS_1),
        country(&[0x19], JPN_USA_EXP),
        SCUD_COINS,
    ],
};

/// A course's laps in a sprint (`scudplus`: the lines its page has when
/// COUNTRY is not JAPAN and GAME MODE is NORMAL (SPRINT)).
const fn laps(id: &'static str, name: &'static str, at: &'static [usize], least: u8) -> Setting {
    steps(id, name, at, (least, 9), least as u16, 1)
}

/// `scudplus`'s rows, and `scudplusa`'s: the same id and the same bytes
/// (each line measured again on `scudplusa`).
const SCUDPLUS_ROWS: &[Setting] = &[
    difficulty(&[0x20], EASY_4),
    SCUD_MODE,
    laps("cab-laps", "Laps, Super Beginner", &[0x2d], 6),
    laps("cab-laps-2", "Laps, Beginner (day)", &[0x29], 4),
    laps("cab-laps-3", "Laps, Beginner (night)", &[0x2b], 4),
    laps("cab-laps-4", "Laps, Medium", &[0x28], 3),
    laps("cab-laps-5", "Laps, Expert", &[0x2a], 3),
    SCUD_MOTOR,
    sound(&[0x23], ON_IS_1),
    country(&[0x19], JPN_USA_EXP),
    SCUD_COINS,
];

static SCUDPLUS: Table = Table {
    id: "scudplus",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x18, 0xa2, 0x05, 0x01])])],
    settings: SCUDPLUS_ROWS,
};
static SCUDPLUSA: Table = Table {
    id: "scudplusa",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x18, 0xa2, 0x05, 0x01])])],
    settings: SCUDPLUS_ROWS,
};

/// `srally2`'s rows, in bits of the bytes 0x18-0x1B.
const RALLY2_SOUND: Setting =
    row("cab-sound", SOUND, Values::Writes(&[("Off", &[bits(0x19, 0x80, 0)]), ("On", &[bits(0x19, 0x80, 0x80)])]));
const RALLY2_DIFFICULTY: Setting = row(
    "cab-difficulty",
    DIFFICULTY,
    Values::Writes(&[
        ("Very easy", &[bits(0x18, 0x38, 0x18)]),
        ("Easy", &[bits(0x18, 0x38, 0x20)]),
        ("Normal", &[bits(0x18, 0x38, 0)]),
        ("Hard", &[bits(0x18, 0x38, 0x08)]),
        ("Very hard", &[bits(0x18, 0x38, 0x10)]),
    ]),
);
const RALLY2_MODE: Setting = row(
    "cab-mode",
    "Game mode",
    Values::Writes(&[("Normal", &[bits(0x1a, 0x20, 0)]), ("Special", &[bits(0x1a, 0x20, 0x20)])]),
);
const RALLY2_VIEW: Setting = row(
    "cab-view",
    "Default view",
    Values::Writes(&[("Driver", &[bits(0x18, 0x04, 0)]), ("Behind", &[bits(0x18, 0x04, 0x04)])]),
);
const RALLY2_SPEED: Setting = row(
    "cab-speed",
    "Speed in",
    Values::Writes(&[("km/h", &[bits(0x1b, 0x20, 0x20)]), ("mph", &[bits(0x1b, 0x20, 0)])]),
);

static SRALLY2: Table = Table {
    id: "srally2",
    records: &[rally2(&[(0, b"3MESAG"), (6, b"RS2C")])],
    settings: &[
        RALLY2_DIFFICULTY,
        RALLY2_MODE,
        RALLY2_VIEW,
        RALLY2_SPEED,
        RALLY2_SOUND,
        row(
            "cab-url",
            "Display URL",
            Values::Writes(&[("Off", &[bits(0x1b, 0x01, 0)]), ("On", &[bits(0x1b, 0x01, 0x01)])]),
        ),
        RALLY2_COINS,
    ],
};

/// `srally2x`: the same bytes, fewer lines (no DISPLAY URL; its COUNTRY is
/// shown, not chosen).
static SRALLY2X: Table = Table {
    id: "srally2x",
    records: &[rally2(&[(0, b"3MESAG"), (6, b"RS2C")])],
    settings: &[RALLY2_DIFFICULTY, RALLY2_MODE, RALLY2_VIEW, RALLY2_SPEED, RALLY2_SOUND, RALLY2_COINS],
};

/// `swtrilgy`'s record: `srally2`'s kind, its id "WSAT". GAME ASSIGNMENTS'
/// DIFFICULTY in `srally2`'s bits of 0x18 with other levels, ADVERTISE
/// SOUND in its bit of 0x19, FEEDBACK LEVER at 0x1A (its lever's pushes,
/// and the player's rumble with them). (COUNTRY is shown, not chosen;
/// CABINET TYPE is left out.)
const SWTRILGY_DIFFICULTY: Setting = row(
    "cab-difficulty",
    DIFFICULTY,
    Values::Writes(&[
        ("Very easy", &[bits(0x18, 0x38, 0)]),
        ("Easy", &[bits(0x18, 0x38, 0x08)]),
        ("Normal", &[bits(0x18, 0x38, 0x10)]),
        ("Hard", &[bits(0x18, 0x38, 0x18)]),
        ("Very hard", &[bits(0x18, 0x38, 0x20)]),
    ]),
);
const SWTRILGY_ROWS: &[Setting] = &[
    SWTRILGY_DIFFICULTY,
    RALLY2_SOUND,
    byte("cab-lever", "Feedback lever", &[0x1a], &[(1, "Enable"), (0, "Disable")]),
    SWTRILGY_CREDITS,
    SWTRILGY_COINS,
];

static SWTRILGY: Table =
    Table { id: "swtrilgy", records: &[rally2(&[(0, b"3MESAG"), (6, b"WSAT")])], settings: SWTRILGY_ROWS };
/// `swtrilgya`: `swtrilgy`'s record and page, byte for byte.
static SWTRILGYA: Table =
    Table { id: "swtrilgya", records: &[rally2(&[(0, b"3MESAG"), (6, b"WSAT")])], settings: SWTRILGY_ROWS };
/// `swtrilgyp`, the prototype: the same record and bytes, no FEEDBACK
/// LEVER line, and its COUNTRY is chosen (0x19, with 0x15 changed beside
/// it: left out).
static SWTRILGYP: Table = Table {
    id: "swtrilgyp",
    records: &[rally2(&[(0, b"3MESAG"), (6, b"WSAT")])],
    settings: &[SWTRILGY_DIFFICULTY, RALLY2_SOUND, SWTRILGY_CREDITS, SWTRILGY_COINS],
};

/// `daytona2`'s GAME MODE (a change starts the rankings again, as in the
/// test menu: the game does it itself at its next start).
const DAYTONA2_MODE: Setting = byte(
    "cab-mode",
    "Race length",
    &[0x22],
    &[
        (0, "Normal (sprint)"),
        (1, "Grand Prix"),
        (2, "100 miles"),
        (3, "200 miles"),
        (4, "300 miles"),
        (5, "400 miles"),
        (6, "500 miles"),
    ],
);
const DAYTONA2_VOCAL: Setting = byte("cab-vocal", "Vocal", &[0x26], &[(0, "Dennis"), (1, "Mitsuyoshi")]);
/// RANKING MODE: the test menu writes this byte alone (`dayto2pe`'s menu
/// also sets 0x11, which its coin page sets too and NORMAL leaves: not
/// this row's). CAMPAIGN's location name, schedule and points stay the
/// test menu's; `dayto2pe` starts its campaign table in the backup memory
/// itself at its next start, as the menu does.
const DAYTONA2_RANKING: Setting = byte("cab-ranking", "Ranking mode", &[0x29], &[(0, "Normal"), (1, "Campaign")]);

static DAYTONA2: Table = Table {
    id: "daytona2",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x10, 0xa2, 0x43, 0x01])])],
    settings: &[
        difficulty(&[0x20], EASY_4),
        DAYTONA2_MODE,
        SCUD_MOTOR,
        DAYTONA2_VOCAL,
        DAYTONA2_RANKING,
        sound(&[0x23], ON_IS_1),
        SCUD_COINS,
    ],
};

static DAYTO2PE: Table = Table {
    id: "dayto2pe",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x10, 0xa2, 0x44, 0x01])])],
    settings: &[
        difficulty(&[0x20], EASY_4),
        DAYTONA2_MODE,
        laps("cab-laps", "Laps, Beginner", &[0x2a], 8),
        steps("cab-laps-2", "Laps, Advanced", &[0x2d], (4, 12), 4, 1),
        steps("cab-laps-3", "Laps, Expert", &[0x2c], (2, 8), 2, 1),
        SCUD_MOTOR,
        DAYTONA2_VOCAL,
        DAYTONA2_RANKING,
        sound(&[0x23], ON_IS_1),
        SCUD_COINS,
    ],
};

/// A bar of 16 in the test menu, the level in the high nibble.
const BAR_16: &[(u8, &str)] = &[
    (0x00, "1"),
    (0x10, "2"),
    (0x20, "3"),
    (0x30, "4"),
    (0x40, "5"),
    (0x50, "6"),
    (0x60, "7"),
    (0x70, "8"),
    (0x80, "9"),
    (0x90, "10"),
    (0xa0, "11"),
    (0xb0, "12"),
    (0xc0, "13"),
    (0xd0, "14"),
    (0xe0, "15"),
    (0xf0, "16"),
];

/// `lemans24`'s record: "3MESAG", its id at 0x08, a CRC-16 of its words
/// 0x0C-0x43 at 0x06 from 0x5A81 (the start every image the game wrote
/// fits; *unconfirmed* from its code), no copy, no image in the backup
/// memory. 0x44-0x7F is not the record's.
static LEMANS24: Table = Table {
    id: "lemans24",
    records: &[Record {
        store: Model3Kept,
        head: &[(0, b"3MESAG"), (8, &[0x19, 0xa3, 0x5f, 0x01])],
        checks: &[Check {
            sum: Sum::CcittWords { init: 0x5a81, complement: false },
            at: 6,
            from: 0x0c,
            to: 0x44,
            pad: 0,
        }],
        copy: None,
        shift: 0,
        mirror: None,
    }],
    settings: &[
        difficulty(&[0x1e], BAR_16),
        byte("cab-time", "Default time", &[0x2e], EASY_4),
        byte("cab-time-2", "Continue time", &[0x34], EASY_4),
        byte("cab-time-3", "Goal time", &[0x30], &[(0, "Short"), (1, "Normal"), (2, "Long"), (3, "Longest")]),
        // The game's own names, as its test menu spells them (the owner's
        // call, 2026-12-28).
        byte(
            "cab-car",
            "Special car",
            &[0x2c],
            &[(0, "McLaren"), (1, "Skyline"), (2, "Ferrari"), (3, "Porsche"), (4, "Mazda"), (5, "Zauber"), (6, "None")],
        ),
        byte(
            "cab-motor",
            "Motor power",
            &[0x26],
            &[(0, "50%"), (1, "60%"), (2, "70%"), (3, "80%"), (4, "90%"), (5, "100%")],
        ),
        sound(&[0x21], ON_IS_1),
        LEMANS_CREDITS,
        LEMANS_COINS,
    ],
};

/// `harley`'s rows (`harleya`'s and `harleyb`'s the same bytes).
const HARLEY_ROWS: &[Setting] = &[
    // Seconds more or less on the clock, stored signed.
    difficulty(
        &[0x1f],
        &[
            (0xf6, "-10 s"),
            (0xfb, "-5 s"),
            (0x00, "Normal"),
            (0x05, "+5 s"),
            (0x0a, "+10 s"),
            (0x0f, "+15 s"),
            (0x14, "+20 s"),
        ],
    ),
    steps("cab-stages", "Number of stages", &[0x27], (3, 5), 3, 1),
    steps("cab-music", "Music volume", &[0x25], (1, 8), 1, 1),
    steps("cab-engine", "Engine volume", &[0x24], (1, 8), 1, 1),
    // TOURNAMENT MODE: the test menu writes this byte alone, and the game
    // starts its rankings again at its next start as the menu does. ON's
    // START, END and DURATION lines stay the test menu's.
    byte("cab-tournament", "Tournament mode", &[0x26], ON_IS_1),
    sound(&[0x1e], ON_IS_1),
    // A new cabinet holds #12, 2 coins 1 credit.
    HARLEY_COINS,
];

static HARLEY: Table = Table {
    id: "harley",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0x0a, 0x53, 0x00])])],
    settings: HARLEY_ROWS,
};
/// Revision B: another id, the same record.
static HARLEYB: Table = Table {
    id: "harleyb",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0x0a, 0x54, 0x00])])],
    settings: HARLEY_ROWS,
};
static HARLEYA: Table = Table {
    id: "harleya",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0x0a, 0x53, 0x00])])],
    settings: HARLEY_ROWS,
};

/// `vf3a`'s record: its block in the backup memory, `0x1E000`-`0x1E05F`
/// (two bytes of each four used), with no check: the game takes it while
/// "ESAGAGES" is at `0x1E050` and writes its defaults if not. Its EEPROM
/// does not hold these settings.
const VF3_RECORD: &[Record] =
    &[Record { store: Model3Backup, head: &[(0x1e050, b"ESAGAGES")], checks: &[], copy: None, shift: 0, mirror: None }];

// The game keeps a value out of its lists as written (no range check), so
// only these are offered.
const VF3_SETTINGS: &[Setting] = &[
    steps("cab-rounds", "Rounds to win, one player", &[0x1e001], (1, 5), 1, 1),
    steps("cab-rounds-vs", "Rounds to win, versus", &[0x1e000], (1, 5), 1, 1),
    difficulty(&[0x1e005], EASY_4),
    row("cab-energy", "Energy, one player", Values::Word { at: 0x1e008, from: 100, to: 360, step: 10 }),
    row("cab-energy-vs", "Energy, versus", Values::Word { at: 0x1e00c, from: 100, to: 400, step: 10 }),
    sound(&[0x1e004], ON_IS_0),
    byte("cab-ranking", "Ranking", &[0x1e011], ON_IS_0),
    byte("cab-replay-cancel", "Replay cancel", &[0x1e010], ON_IS_0),
    byte("cab-commands", "Command display", &[0x1e015], ON_IS_0),
    byte("cab-stage-select", "Stage select", &[0x1e014], &[(1, "Off"), (0, "Challenger")]),
    // Shown as the test menu shows them (the owner's call, 2026-12-28).
    byte("cab-drink", "Drink", &[0x1e019], &[(0, "OK"), (1, "NG")]),
    byte("cab-naked", "Naked", &[0x1e018], &[(0, "OK"), (1, "NG")]),
    country(&[0x1e01d], JPN_USA_EXP),
    steps("cab-vs-finish", "VS finish", &[0x1e01c], (0, 10), 0, 1),
    chutes!(0x1e024),
    VF3_CREDITS,
    VF3_CREDITS_VS,
    VF3_COINS,
];

static VF3A: Table = Table { id: "vf3a", records: VF3_RECORD, settings: VF3_SETTINGS };
static VF3: Table = Table { id: "vf3", records: VF3_RECORD, settings: VF3_SETTINGS };
static VF3C: Table = Table { id: "vf3c", records: VF3_RECORD, settings: VF3_SETTINGS };
static VF3D: Table = Table { id: "vf3d", records: VF3_RECORD, settings: VF3_SETTINGS };

/// `vf3tb`'s page: `vf3a`'s block and bytes, its own lines (SOUND BALANCE,
/// DEFAULT MODE and ENERGY RECOVERY; no REPLAY CANCEL or COMMAND DISP;
/// RANKING MODE and STAGE SELECT on bytes of their own) and ranges (rounds
/// 2 to 5, energy from 160 and 180).
static VF3TB: Table = Table {
    id: "vf3tb",
    records: VF3_RECORD,
    settings: &[
        steps("cab-rounds", "Rounds to win, one player", &[0x1e001], (2, 5), 2, 1),
        steps("cab-rounds-vs", "Rounds to win, versus", &[0x1e000], (2, 5), 2, 1),
        difficulty(&[0x1e005], EASY_4),
        row("cab-energy", "Energy, one player", Values::Word { at: 0x1e008, from: 160, to: 360, step: 10 }),
        row("cab-energy-vs", "Energy, versus", Values::Word { at: 0x1e00c, from: 180, to: 400, step: 10 }),
        sound(&[0x1e004], ON_IS_0),
        byte("cab-balance", "Sound balance", &[0x1e011], &[(0, "B.G.M."), (1, "S.E.")]),
        byte("cab-ranking", "Ranking", &[0x1e015], ON_IS_0),
        byte("cab-stage-select", "Stage select", &[0x1e014], &[(1, "Off"), (0, "Challenger")]),
        byte("cab-drink", "Drink", &[0x1e019], &[(0, "OK"), (1, "NG")]),
        byte("cab-naked", "Naked", &[0x1e018], &[(0, "OK"), (1, "NG")]),
        country(&[0x1e01d], &[(0, "Japan"), (1, "USA"), (2, "Export"), (3, "Asia")]),
        steps("cab-vs-finish", "VS finish", &[0x1e01c], (0, 10), 0, 1),
        byte("cab-default-mode", "Default mode", &[0x1e020], &[(0, "Team"), (1, "Normal")]),
        byte("cab-recovery", "Energy recovery", &[0x1e021], &[(0, "Variable"), (1, "Full")]),
        chutes!(0x1e024),
        VF3_CREDITS,
        VF3_CREDITS_VS,
        VF3_COINS,
    ],
};

/// `fvipers2`'s record: its block at the start of the backup memory, two
/// bytes of each four used, with no check: the game takes it while "ES",
/// "AG" and `21 82`, `12 03` are at `0x1000` (a second block's head, which
/// it writes with the first), and writes its defaults over both if not
/// (2026-12-31; "ESAG" at `0x0000` is not looked at). Its EEPROM is not
/// used. `fvipers2o` the same.
const FVIPERS2_RECORD: &[Record] = &[Record {
    store: Model3Backup,
    head: &[(0x1000, b"ES\0\0AG\0\0"), (0x1008, &[0x21, 0x82, 0, 0, 0x12, 0x03])],
    checks: &[],
    copy: None,
    shift: 0,
    mirror: None,
}];

/// ROUND TIME(1P) and (VS): 20 to 60 seconds in fives.
const FVIPERS2_TIME: &[(u8, &str)] =
    &[(20, "20"), (25, "25"), (30, "30"), (35, "35"), (40, "40"), (45, "45"), (50, "50"), (55, "55"), (60, "60")];

/// MATCH COUNT(VS): the menu sets SUPER K.O. off at 2, which it then
/// shows as `--` (and leaves off going back to 3).
const FVIPERS2_ROUNDS_VS: &[(&str, &[W])] =
    &[("2", &[w(0x58, 2), w(0x69, 0)]), ("3", &[w(0x58, 3)]), ("4", &[w(0x58, 4)]), ("5", &[w(0x58, 5)])];

/// CREDIT TO START, the pair's place in the list at 0x10, start at 0x08
/// and continue at 0x0C (CREDIT TO CONTINUE follows it: the cursor does
/// not stop there).
macro_rules! fvipers2_credit {
    ($s:expr, $c:expr, $i:expr) => {
        &[w(0x08, $s), w(0x0c, $c), w(0x10, $i)]
    };
}

/// COIN/CREDIT SETTING, the number alone at 0x14. Its #25 reads "1 COIN 2
/// CREDITS" on its first line where the other games' read 1 credit (#26's
/// chute #2 does read 1 credit): labelled as the game shows it.
static FVIPERS2_COIN_BYTES: [[W; 1]; 27] = coin_bytes!(1, |c| [w(0x14, c.n)]);
static FVIPERS2_COIN_LIST: [(&str, &[W]); 27] = {
    let mut list = coin_choices(&FVIPERS2_COIN_BYTES, ALL_COINS, false);
    list[24].0 = "#25: 1 coin 2 credits, 2 coins 2 credits, 3 coins 3 credits, 4 coins 4 credits, 5 coins 6 credits";
    list
};

// No COUNTRY row: the line does not change (JAPAN in both sets).
const FVIPERS2_SETTINGS: &[Setting] = &[
    steps("cab-rounds", "Rounds to win, one player", &[0x59], (2, 5), 2, 1),
    row("cab-rounds-vs", "Rounds to win, versus", Values::Keyed { read: 1, choices: FVIPERS2_ROUNDS_VS }),
    byte("cab-time", "Time a round, one player", &[0x68], FVIPERS2_TIME),
    byte("cab-time-vs", "Time a round, versus", &[0x6d], FVIPERS2_TIME),
    difficulty(&[0x5d], &[(0, "Very easy"), (1, "Easy"), (2, "Normal"), (3, "Hard"), (4, "Very hard")]),
    row("cab-energy", "Energy, one player", Values::Word { at: 0x40, from: 160, to: 360, step: 10 }),
    row("cab-energy-vs", "Energy, versus", Values::Word { at: 0x44, from: 180, to: 400, step: 10 }),
    sound(&[0x5c], ON_IS_1),
    byte("cab-survival", "Survival mode", &[0x61], ON_IS_1),
    byte("cab-vs-finish", "VS finish", &[0x71], ON_IS_1),
    byte("cab-super-ko", "Super K.O.", &[0x69], ON_IS_1),
    byte("cab-bike-logo", "Bike logo", &[0x75], ON_IS_1),
    chutes!(0x09),
    credits_row("cab-credits", "Credits", Values::Writes(credits_11!(fvipers2_credit))),
    coins_row(Values::Writes(&FVIPERS2_COIN_LIST)),
];

static FVIPERS2: Table = Table { id: "fvipers2", records: FVIPERS2_RECORD, settings: FVIPERS2_SETTINGS };
static FVIPERS2O: Table = Table { id: "fvipers2o", records: FVIPERS2_RECORD, settings: FVIPERS2_SETTINGS };

const VS2_TIME: &[(u8, &str)] =
    &[(0, "1:15"), (1, "1:30"), (2, "1:45"), (3, "2:00"), (4, "2:15"), (5, "2:30"), (6, "2:45"), (7, "3:00")];
const VS2_GOAL: &[(u8, &str)] =
    &[(0, "Off"), (1, "0:15"), (2, "0:20"), (3, "0:30"), (4, "0:45"), (5, "1:00"), (6, "Free")];
const VS2_PK: &[(u8, &str)] = &[(0, "Off"), (1, "3 members"), (2, "4 members"), (3, "5 members"), (4, "Real PK")];

/// The `vs2` versions' rows (the same bytes in each), with a version's
/// country row if it has one: '98's EXPORT 0, U.S.A. 1; '99's U.S.A. 1,
/// EXPORT 2. A version whose JAPAN never changes has none.
macro_rules! vs2_rows {
    ($($country:expr)?) => {
        &[
            difficulty(&[0x1e], EASY_4),
            byte("cab-time", "Match length, one player", &[0x27], VS2_TIME),
            byte("cab-time-vs", "Match length, versus", &[0x26], VS2_TIME),
            byte("cab-goal", "V goal, one player", &[0x29], VS2_GOAL),
            byte("cab-goal-vs", "V goal, versus", &[0x28], VS2_GOAL),
            byte("cab-pk", "Penalty kicks, one player", &[0x2b], VS2_PK),
            byte("cab-pk-vs", "Penalty kicks, versus", &[0x2a], VS2_PK),
            byte("cab-one-match", "One match mode", &[0x23], ON_IS_1),
            byte("cab-clock", "Virtual time", &[0x21], &[(2, "Real"), (0, "2 hours"), (1, "4 hours")]),
            byte("cab-billboard", "Billboard", &[0x20], ON_IS_1),
            sound(&[0x1f], ON_IS_1),
            $(country(&[0x19], $country),)?
            chutes!(0x0f),
            VS2_CREDITS,
            SCUD_COINS,
        ]
    };
}

const VS2_98: &[(u8, &str)] = &[(1, "USA"), (0, "Export")];
const VS2_99: &[(u8, &str)] = &[(1, "USA"), (2, "Export")];

static VS2: Table = Table {
    id: "vs2",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x19, 0xa2, 0x83, 0x01])])],
    settings: vs2_rows!(VS2_98),
};
static VS215: Table = Table {
    id: "vs215",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x19, 0xa2, 0x80, 0x01])])],
    settings: vs2_rows!(VS2_98),
};
static VS215O: Table = Table {
    id: "vs215o",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x19, 0xa2, 0x80, 0x01])])],
    settings: vs2_rows!(),
};
static VS29815: Table = Table {
    id: "vs29815",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x19, 0xa2, 0x86, 0x01])])],
    settings: vs2_rows!(),
};
static VS298: Table = Table {
    id: "vs298",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x19, 0xa2, 0x87, 0x01])])],
    settings: vs2_rows!(),
};
static VS29915: Table = Table {
    id: "vs29915",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0xaa, 0x62, 0x03])])],
    settings: vs2_rows!(VS2_99),
};
static VS299: Table = Table {
    id: "vs299",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0xaa, 0x63, 0x03])])],
    settings: vs2_rows!(VS2_99),
};
static VS299A: Table = Table {
    id: "vs299a",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0xaa, 0x63, 0x03])])],
    settings: vs2_rows!(VS2_99),
};
static VS299B: Table = Table {
    id: "vs299b",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0xaa, 0x65, 0x03])])],
    settings: vs2_rows!(),
};
static VS2V991: Table = Table {
    id: "vs2v991",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0xaa, 0x67, 0x03])])],
    settings: vs2_rows!(VS2_99),
};

// (COMM ID, 0x1F, is the link's: left out. EXPORT is fixed.)
const SPIKEOUT_ROWS: &[Setting] = &[
    difficulty(&[0x20], &[(0, "Easiest"), (1, "Easy"), (2, "Normal"), (3, "Hard"), (4, "Hardest")]),
    sound(&[0x23], ON_IS_1),
    SPIKEOUT_CREDITS,
    SCUD_COINS,
];

static SPIKEOUT: Table = Table {
    id: "spikeout",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x10, 0xa2, 0x00, 0x04])])],
    settings: SPIKEOUT_ROWS,
};
static SPIKEOFE: Table = Table {
    id: "spikeofe",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x10, 0xa2, 0x01, 0x04])])],
    settings: SPIKEOUT_ROWS,
};

// (CABINET TYPE, 0x0C with 0x14 and 0x15, is left out. JAPAN is fixed.)
/// `skichamp`'s: the `scud` library's record, id `10 A1 82 01`; each row
/// found by changing it once in GAME or COIN ASSIGNMENTS and reading the
/// kept file (docs/games/skichamp.md, "Cabinet settings"). Every time is
/// shown in seconds, 5 apart.
static SKICHAMP: Table = Table {
    id: "skichamp",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x10, 0xa1, 0x82, 0x01])])],
    settings: &[
        // A run starts with INITIAL TIME and AREA1's together (55 s new).
        steps("cab-time", "Initial time", &[0x1f], (0, 6), 30, 5),
        steps("cab-time-2", "Area 1 time (Mountaintop)", &[0x21], (0, 4), 15, 5),
        steps("cab-time-3", "Area 2 time (Large Forest / Snowy Wasteland)", &[0x20], (0, 4), 15, 5),
        steps("cab-time-4", "Area 3 time (Gigantic Glacier / Snowy Canyon)", &[0x23], (0, 4), 15, 5),
        steps("cab-extend", "Extend time", &[0x1e], (0, 5), 10, 5),
        steps("cab-motor", "Drive board power", &[0x29], (0, 3), 1, 1),
        sound(&[0x25], ON_IS_1),
        // A new cabinet holds #12, 2 coins 1 credit.
        HARLEY_COINS,
    ],
};

/// `oceanhun`'s rows, and `oceanhuna`'s: the same record, id and bytes
/// (its new cabinet saved the same record, 2026-12-30).
const OCEAN_RECORD: &[Record] = &[scud_library(&[(0, b"3MESAG"), (8, &[0x10, 0xa1, 0x60, 0x03])])];
const OCEAN_ROWS: &[Setting] = &[
    difficulty(&[0x1f], EASY_4),
    byte("cab-reaction", "Controller reaction", &[0x25], &[(2, "Off"), (1, "Normal"), (0, "Strong")]),
    sound(&[0x1e], ON_IS_1),
    // "2 CREDITS TO START 1 CREDIT TO CONTINUE", one line of its page.
    credits_row(
        "cab-credits",
        "Credits",
        Values::Writes(credits![
            (1, 1) => &[w(0x0e, 1), w(0x11, 1)],
            (2, 1) => &[w(0x0e, 2), w(0x11, 1)],
            (3, 1) => &[w(0x0e, 3), w(0x11, 1)],
            (3, 2) => &[w(0x0e, 3), w(0x11, 2)],
        ]),
    ),
    coins_row(Values::Keyed { read: 1, choices: &OCEAN_COIN_LIST }),
];
static OCEANHUN: Table = Table { id: "oceanhun", records: OCEAN_RECORD, settings: OCEAN_ROWS };
static OCEANHUNA: Table = Table { id: "oceanhuna", records: OCEAN_RECORD, settings: OCEAN_ROWS };

/// `lostwsga`'s record: `lemans24`'s kind (its own id).
static LOSTWSGA: Table = Table {
    id: "lostwsga",
    records: &[Record {
        store: Model3Kept,
        head: &[(0, b"3MESAG"), (8, &[0x19, 0xa3, 0x11, 0x01])],
        checks: &[Check {
            sum: Sum::CcittWords { init: 0x5a81, complement: false },
            at: 6,
            from: 0x0c,
            to: 0x44,
            pad: 0,
        }],
        copy: None,
        shift: 0,
        mirror: None,
    }],
    // (JAPAN is on the cursor but never changes: no row.)
    settings: &[
        difficulty(&[0x1e], BAR_16),
        steps("cab-lives", "Lives", &[0x1d], (0, 8), 1, 1),
        byte("cab-boss", "Boss action", &[0x23], &[(0, "Mild"), (1, "Normal")]),
        sound(&[0x21], ON_IS_1),
        LEMANS_CREDITS,
        LEMANS_COINS,
    ],
};

/// `lostwsgo`'s record: `lostwsga`'s kind, its own id. Its page has no
/// BOSS ACTION, and its COUNTRY changes.
static LOSTWSGO: Table = Table {
    id: "lostwsgo",
    records: &[Record {
        store: Model3Kept,
        head: &[(0, b"3MESAG"), (8, &[0x19, 0xa3, 0x16, 0x01])],
        checks: &[Check {
            sum: Sum::CcittWords { init: 0x5a81, complement: false },
            at: 6,
            from: 0x0c,
            to: 0x44,
            pad: 0,
        }],
        copy: None,
        shift: 0,
        mirror: None,
    }],
    settings: &[
        difficulty(&[0x1e], BAR_16),
        steps("cab-lives", "Lives", &[0x1d], (0, 8), 1, 1),
        sound(&[0x21], ON_IS_1),
        // As the test menu names them (KOALA its own word).
        country(&[0x19], &[(0, "Japan"), (1, "USA"), (2, "Export"), (3, "Koala")]),
        LEMANS_CREDITS,
        LEMANS_COINS,
    ],
};

// --- Sega Bass Fishing (`bass`, `getbass`, `bassdx`) ---------------------
//
// The `scud` library's record (docs/games/bass.md, "Cabinet settings"). Its
// bytes 0x26-0x37 are the rod's, reel's and stick's VOLUME SETTING (the
// dials' calibration): no row touches them.

/// GAME TIME and CONTINUE TIME: 1M 0S to 3M 50S in steps of 10 seconds.
const BASS_TIMES: &[(u8, &str)] = &[
    (0, "1:00"),
    (1, "1:10"),
    (2, "1:20"),
    (3, "1:30"),
    (4, "1:40"),
    (5, "1:50"),
    (6, "2:00"),
    (7, "2:10"),
    (8, "2:20"),
    (9, "2:30"),
    (10, "2:40"),
    (11, "2:50"),
    (12, "3:00"),
    (13, "3:10"),
    (14, "3:20"),
    (15, "3:30"),
    (16, "3:40"),
    (17, "3:50"),
];

const BASS_LEVELS: &[(u8, &str)] =
    &[(0, "Very easy"), (1, "Medium easy"), (2, "Normal"), (3, "Medium hard"), (4, "Very hard")];

/// COUNTRY: the page shows it, and a new cabinet is JAPAN (the game's text
/// in Japanese); USA gives its English text.
const BASS_COUNTRY: Setting = country(&[0x19], &[(0, "Japan"), (1, "USA"), (2, "Export"), (3, "Australia")]);

/// CREDIT TO START and CONTINUE: `vs2`'s eleven pairs, start at 0x0E and
/// continue at 0x11 only.
macro_rules! bass_credit {
    ($s:expr, $c:expr, $i:expr) => {
        &[w(0x0e, $s), w(0x11, $c)]
    };
}
const BASS_CREDITS: Setting = credits_row("cab-credits", "Credits", Values::Writes(credits_11!(bass_credit)));

/// COIN/CREDIT SETTING: one chute, `oceanhun`'s fifteen with its bytes,
/// read by the number.
const BASS_COINS: Setting = coins_row(Values::Keyed { read: 1, choices: &OCEAN_COIN_LIST });

/// `bass`'s and `bassdx`'s page (GAME MODE's EVENT, a page of its own, left
/// to the test menu).
const BASS_ROWS: &[Setting] = &[
    difficulty(&[0x1f], BASS_LEVELS),
    byte("cab-time", "Game time", &[0x23], BASS_TIMES),
    byte("cab-time-2", "Continue time", &[0x22], BASS_TIMES),
    sound(&[0x21], ON_IS_1),
    byte("cab-tournament", "Tournament mode", &[0x25], ON_IS_1),
    BASS_COUNTRY,
    BASS_CREDITS,
    BASS_COINS,
];

static BASS: Table = Table {
    id: "bass",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x19, 0xa4, 0x64, 0x03])])],
    settings: BASS_ROWS,
};

static BASSDX: Table = Table {
    id: "bassdx",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x19, 0xa4, 0x68, 0x03])])],
    settings: BASS_ROWS,
};

/// `getbass`'s page has GAME DIFFICULTY, GAME MODE and ADVERTISE SOUND.
static GETBASS: Table = Table {
    id: "getbass",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x19, 0xa4, 0x61, 0x03])])],
    settings: &[difficulty(&[0x1f], BASS_LEVELS), sound(&[0x21], ON_IS_1), BASS_COUNTRY, BASS_CREDITS, BASS_COINS],
};

// `eca`'s rows: the `scud` library's record (docs/games/eca.md, "Cabinet
// settings"). Left out: the wheel and pedals' calibration (`0x38`-`0x3F`),
// which no page writes, and `ecap`'s STAGE TIME RATE lines, whose range is
// not known. GEAR LEVER's 4-SPEED is played with the controls' Gear 1 to 4
// and Neutral (an H shifter's, 2026-12-31).
const ECA_COLOURS: &[(u8, &str)] =
    &[(0, "Black"), (1, "Blue"), (2, "Green"), (3, "Cyan"), (4, "Red"), (5, "Purple"), (6, "Yellow"), (7, "White")];
const ECA_UNIT: Setting = byte("cab-speed", "Mile/meter", &[0x27], &[(0, "Meter"), (1, "Mile")]);
const ECA_COLOUR: Setting = byte("cab-gameover-colour", "Game over color", &[0x22], ECA_COLOURS);
const ECA_LINE: Setting = byte("cab-gameover-line", "Game over line", &[0x25], ON_IS_1);
const ECA_SOUND: Setting = byte("cab-gameover-sound", "Game over sound", &[0x24], ON_IS_1);
const ECA_LEVER: Setting = byte("cab-gear-lever", "Gear lever", &[0x23], &[(0, "Up/down"), (1, "4-speed")]);

/// `eca`, `ecau` and `ecaj`: one page, one id; the version's region is the
/// program's own (`0x19`, not on the page).
const ECA_ROWS: &[Setting] = &[
    difficulty(&[0x28], &[(0, "Very easy"), (1, "Easy"), (2, "Normal"), (3, "Hard"), (4, "Very hard")]),
    sound(&[0x20], ON_IS_1),
    ECA_UNIT,
    ECA_COLOUR,
    ECA_LINE,
    ECA_SOUND,
    // The page shows the stored 1 as MIN and 2 to 8 as 1 to 7.
    byte(
        "cab-siren",
        "Siren volume",
        &[0x26],
        &[(1, "Min"), (2, "1"), (3, "2"), (4, "3"), (5, "4"), (6, "5"), (7, "6"), (8, "7")],
    ),
    byte(
        "cab-steering",
        "Steering reaction",
        &[0x29],
        &[(0, "Off"), (1, "1"), (2, "2"), (3, "3"), (4, "4"), (5, "5"), (6, "6"), (7, "7")],
    ),
    ECA_LEVER,
    // ON's START, END and DURATION lines stay the test menu's.
    byte("cab-tournament", "Tournament mode", &[0x2f], ON_IS_1),
    // A new cabinet holds #1 with the counts the menu writes for it.
    coins_row(Values::Writes(&HARLEY_COIN_LIST)),
];

static ECA: Table = Table {
    id: "eca",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0xa1, 0x30, 0x06])])],
    settings: ECA_ROWS,
};
static ECAU: Table = Table {
    id: "ecau",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0xa1, 0x30, 0x06])])],
    settings: ECA_ROWS,
};
static ECAJ: Table = Table {
    id: "ecaj",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0xa1, 0x30, 0x06])])],
    settings: ECA_ROWS,
};

/// `ecap`, the prototype: its own id and page (no DIFFICULTY or STEERING
/// REACTION; SIREN VOLUME shown as stored; four STAGE TIME RATE lines).
static ECAP: Table = Table {
    id: "ecap",
    records: &[scud_library(&[(0, b"3MESAG"), (8, &[0x11, 0xa1, 0x4e, 0x06])])],
    settings: &[
        sound(&[0x20], ON_IS_1),
        ECA_LEVER,
        ECA_COLOUR,
        ECA_LINE,
        ECA_SOUND,
        ECA_UNIT,
        steps("cab-siren", "Siren volume", &[0x26], (1, 8), 1, 1),
        byte("cab-tournament", "Tournament mode", &[0x2d], ON_IS_1),
        // A new cabinet holds #12 with #6's counts, as `harley`'s.
        HARLEY_COINS,
    ],
};

// --- what the menu says of a row ---------------------------------------

/// One plain line on what a row does in set `id`: from the game's own test
/// menu and what was seen there, and where that says no more than the
/// setting's name, the name the test menu gives it. Nothing guessed.
pub fn says(id: &str, row: &str) -> &'static str {
    match (row, id) {
        ("cab-difficulty", "desert") => "How hard the Desert course plays.",
        ("cab-difficulty-2", "desert") => "How hard the Canyon course plays.",
        ("cab-difficulty-2", "manxtt") => "How hard the time trial plays.",
        ("cab-difficulty-2", "gunblade") => "The test menu calls this SHIFTING DIFFICULTY.",
        ("cab-difficulty", "harley" | "harleya" | "harleyb") => {
            "Seconds more or less on the clock. The test menu calls this DIFFICULTY."
        }
        ("cab-difficulty", "lostwsga" | "lostwsgo") => "The test menu calls this GAME DIFFICULTY: a bar of 16.",
        ("cab-difficulty", "lemans24") => "The test menu calls this GAME DIFFICULTY: a bar of 16.",
        ("cab-difficulty", "vf2" | "fvipers") => {
            "How hard the computer fights. The levels only differ once the cabinet has been played for a while."
        }
        ("cab-difficulty", "doa") => "How hard a fight against the computer is.",
        ("cab-difficulty", "daytona") => "Harder settings start the race with less time: 50, 50, 48 and 46 seconds.",
        ("cab-difficulty", "srallyc") => "Easy gives more time at a checkpoint; Hardest starts at 50 seconds, not 60.",
        ("cab-difficulty", "segawski") => {
            "Changes the time you start with, though not step by step: Hardest gives more than Normal."
        }
        ("cab-difficulty", "bass" | "getbass" | "bassdx") => "The test menu calls this GAME DIFFICULTY.",
        ("cab-difficulty", "hotd") => "The test menu calls this GAME DIFFICULTY.",
        // (Seen to change too little, or not in one direction, to promise.)
        ("cab-difficulty", "gunblade" | "dynabb97" | "vstriker" | "schamp") => "The test menu's difficulty setting.",
        ("cab-difficulty", "bel") => "The test menu's difficulty, 1 to 10.",
        ("cab-difficulty", _) => "How hard the game is.",
        ("cab-sound", _) => "Whether the cabinet makes sound while nobody is playing.",
        ("cab-country", "vf2") => "The region the cabinet is set to. For USA the game also turns DRINK to NG.",
        ("cab-country", "bass" | "getbass" | "bassdx") => {
            "The region the cabinet is set to. Japan shows the game's text in Japanese, USA in English. The test menu shows it but does not change it."
        }
        ("cab-country", _) => "The region the cabinet is set to.",
        ("cab-rounds", "fvipers2" | "fvipers2o") => {
            "Rounds to win a match against the computer. The test menu calls this MATCH COUNT(1P)."
        }
        ("cab-rounds-vs", "fvipers2" | "fvipers2o") => {
            "Rounds to win a match between two players. The test menu calls this MATCH COUNT(VS); at 2 it turns SUPER K.O. off."
        }
        ("cab-rounds", _) => "Rounds to win a match against the computer.",
        ("cab-rounds-vs", _) => "Rounds to win a match between two players.",
        ("cab-laps" | "cab-laps-2" | "cab-laps-3", "dayto2pe") => {
            "Laps of this course in a sprint race. The test menu shows it under GAME MODE."
        }
        ("cab-laps" | "cab-laps-2" | "cab-laps-3" | "cab-laps-4" | "cab-laps-5", "scudplus" | "scudplusa") => {
            "Laps of this course in a sprint race. The test menu shows it when the country is not Japan."
        }
        ("cab-laps", _) => "Laps in a race.",
        ("cab-laps-2", _) => "Laps in a time trial.",
        ("cab-mode", "manxtt") => "Whether the cabinet runs a race or a time trial.",
        ("cab-mode", "daytona") => "How long a race is: 8, 20 or 80 laps.",
        ("cab-mode", "srallyc") => "Practice laps, from 2 to 5. Only Longest changes the championship.",
        ("cab-mode", "stcc") => {
            "How long a race is, seen in the race after qualifying. The test menu calls this GAME MODE."
        }
        ("cab-mode", "scud" | "scuda" | "scudj" | "scudplus" | "scudplusa") => {
            "A sprint, a Grand Prix or an endurance race. The test menu calls this GAME MODE."
        }
        ("cab-mode", "srally2" | "srally2x") => "The test menu calls this GAME MODE.",
        ("cab-mode", "daytona2" | "dayto2pe") => {
            "A sprint, a Grand Prix or a race of 100 to 500 miles. A change starts the rankings again."
        }
        ("cab-vocal", _) => "Whose voice calls the race. The test menu calls this VOCAL.",
        ("cab-stages", _) => "Stages a game has. The test menu calls this NUMBER OF STAGES.",
        ("cab-music", _) => "The test menu calls this BGM VOLUME.",
        ("cab-engine", _) => "The test menu calls this ENGINE VOLUME.",
        ("cab-time", "lemans24") => "The test menu calls this DEFAULT TIME.",
        ("cab-time-2", "lemans24") => "The test menu calls this CONTINUE TIME.",
        ("cab-time-3", "lemans24") => "The test menu calls this GOAL TIME.",
        ("cab-time", "bass" | "bassdx") => "How long the fishing lasts. The test menu calls this GAME TIME.",
        ("cab-time-2", "bass" | "bassdx") => "The test menu calls this CONTINUE TIME.",
        ("cab-mode", _) => "How long a race is. The test menu calls this RACE MODE.",
        ("cab-motor", "skichamp") => "How hard the skis' motors move. The test menu calls this DRIVE BOARD POWER.",
        ("cab-motor", _) => "How hard the steering wheel's motor pushes. The test menu calls this MOTOR POWER.",
        ("cab-view", _) => "The view a race starts in. The test menu calls this DEFAULT VIEW.",
        ("cab-speed", "eca" | "ecau" | "ecaj" | "ecap") => {
            "Miles or metres for the distances the game shows. The test menu calls this MILE/METER."
        }
        ("cab-speed", _) => "The unit the speedometer shows. The test menu calls this SPEED.",
        ("cab-gameover-colour", _) => "The test menu calls this GAME OVER COLOR.",
        ("cab-gameover-line", _) => "The test menu calls this GAME OVER LINE.",
        ("cab-gameover-sound", _) => "The test menu calls this GAME OVER SOUND.",
        ("cab-siren", _) => "How loud the ambulance's siren is. The test menu calls this SIREN VOLUME.",
        ("cab-steering", _) => {
            "How hard the steering wheel's motor pushes. The test menu calls this STEERING REACTION."
        }
        ("cab-gear-lever", _) => {
            "Up/down shifts with the shift buttons; 4-speed with an H shifter (Gear 1 to 4 and Neutral in Controls), \
             when the manual gearbox is chosen. The test menu calls this GEAR LEVER."
        }
        ("cab-tournament", "eca" | "ecau" | "ecaj" | "ecap") => {
            "Turning it on starts the rankings again. Its dates are set in the test menu."
        }
        ("cab-url", _) => "Whether the game shows its web address. The test menu calls this DISPLAY URL.",
        ("cab-arrow", _) => "The arrow drawn over your rival.",
        ("cab-lives", "hotd") => "Lives you start with, and the most you can have.",
        ("cab-lives", "zerogun" | "pltkids") => "Fighters you start with.",
        ("cab-lives", _) => "Lives you start with.",
        ("cab-blood", _) => "The colour of the blood.",
        ("cab-continue", _) => "Whether a countdown offers to continue after a loss.",
        ("cab-energy", "doa") => "The test menu calls this VsCOM ENERGY.",
        ("cab-energy-vs", "doa") => "The test menu calls this VsMAN ENERGY.",
        ("cab-energy", "dynamcop") => "The test menu calls this LIFE AMOUNT.",
        ("cab-energy", "vf3a" | "vf3" | "vf3c" | "vf3d" | "vf3tb" | "fvipers2" | "fvipers2o") => {
            "The test menu calls this ENERGY MAX(1P)."
        }
        ("cab-energy-vs", "vf3a" | "vf3" | "vf3c" | "vf3d" | "vf3tb" | "fvipers2" | "fvipers2o") => {
            "The test menu calls this ENERGY MAX(VS)."
        }
        ("cab-time", "fvipers2" | "fvipers2o") => "Seconds a round. The test menu calls this ROUND TIME(1P).",
        ("cab-time-vs", "fvipers2" | "fvipers2o") => "Seconds a round. The test menu calls this ROUND TIME(VS).",
        ("cab-super-ko", _) => {
            "The test menu calls this SUPER K.O. It shows it as -- while MATCH COUNT(VS) is 2."
        }
        ("cab-bike-logo", _) => "The test menu calls this BIKE LOGO.",
        ("cab-handicap", _) => "The test menu calls this HANDICAP.",
        ("cab-enemy", "motoraid") => "The test menu calls this ENEMY LEVEL.",
        ("cab-enemy", "sgt24h") => "The test menu calls this CPU CAR LEVEL.",
        ("cab-vs-finish", _) => "The test menu calls this VS FINISH.",
        ("cab-survival", _) => "The test menu calls this SURVIVAL MODE.",
        ("cab-innings", _) => "Innings that one credit plays.",
        ("cab-time", "von") => "The time limit of a round against the computer.",
        ("cab-time-vs", "von") => "The time limit of a round between two players.",
        ("cab-time", "skisuprg") => "The test menu calls this INITIAL TIME. It shows no unit.",
        ("cab-time", "skichamp") => {
            "Seconds on the clock at the start, with area 1's. The test menu calls this INITIAL TIME."
        }
        ("cab-time-2" | "cab-time-3" | "cab-time-4", "skichamp") => {
            "Seconds added as the area starts. The test menu calls these AREA1 to AREA3."
        }
        ("cab-extend", "skichamp") => "Seconds a checkpoint adds. The test menu calls this EXTEND TIME.",
        ("cab-time-2" | "cab-time-3" | "cab-time-4", "skisuprg") => "The time for this stage. It shows no unit.",
        ("cab-time", "schamp") => "The test menu calls this TIME.",
        ("cab-time", "overrev") => "The test menu calls this TIME DIFFICULTY: 1 is easy, 5 is hard.",
        ("cab-time", "vstriker") => "How long a match lasts.",
        (
            "cab-time" | "cab-time-vs",
            "vs2" | "vs215" | "vs215o" | "vs29815" | "vs298" | "vs29915" | "vs299" | "vs299a" | "vs299b" | "vs2v991",
        ) => "How long a match lasts. The test menu calls this TIME SET.",
        ("cab-goal" | "cab-goal-vs", _) => {
            "A golden goal in extra time, and how long it lasts. The test menu calls this V GOAL SYSTEM."
        }
        ("cab-pk" | "cab-pk-vs", _) => "A shoot-out after a draw. The test menu calls this PK SYSTEM.",
        ("cab-one-match", _) => "The test menu calls this ONE MATCH MODE.",
        ("cab-clock", _) => "The time of day the matches are played in. The test menu calls this VIRTUAL TIME.",
        ("cab-billboard", _) => "The test menu calls this BILLBOARD.",
        ("cab-ranking", "daytona2" | "dayto2pe") => {
            "The test menu calls this RANKING MODE. Campaign's location name, schedule and points are set there."
        }
        ("cab-ranking", _) => "The test menu calls this RANKING MODE.",
        ("cab-tournament", "bass" | "bassdx") => "The test menu calls this TOURNAMENT MODE.",
        ("cab-tournament", _) => {
            "On, the attract mode says a tournament is taking place; turning it on starts the rankings again. Its dates are set in the test menu."
        }
        ("cab-balance", _) => "The test menu calls this SOUND BALANCE: music or effects.",
        ("cab-default-mode", _) => "The mode a game starts in. The test menu calls this DEFAULT MODE.",
        ("cab-recovery", _) => "The test menu calls this ENERGY RECOVERY.",
        ("cab-replay-cancel", _) => "Whether a replay can be skipped. The test menu calls this REPLAY CANCEL.",
        ("cab-commands", _) => "The test menu calls this COMMAND DISP.",
        ("cab-stage-select", _) => "The test menu calls this STAGE SELECT.",
        ("cab-drink", _) => "The test menu calls this DRINK.",
        ("cab-naked", _) => "The test menu calls this NAKED.",
        ("cab-reaction", _) => "The test menu calls this CONTROLLER REACTION.",
        ("cab-boss", _) => "The test menu calls this BOSS ACTION.",
        ("cab-lever", _) => {
            "Whether the flight yoke pushes back (and the pad rumbles at a hit). The test menu calls this FEEDBACK LEVER."
        }
        ("cab-car", _) => "The test menu calls this SPECIAL CAR.",
        ("cab-coins", "oceanhun" | "oceanhuna" | "bass" | "getbass" | "bassdx") => {
            "The test menu calls this COIN/CREDIT SETTING: coins and credits for its one chute. A MANUAL SETTING hides this row."
        }
        ("cab-coins", _) => {
            "The test menu calls this COIN/CREDIT SETTING: coins and credits for chute #1, then chute #2's where they differ. A MANUAL SETTING hides this row."
        }
        ("cab-credits", _) => "Credits a game takes to start and to continue. The test menu calls this CREDIT TO START.",
        ("cab-credits-vs", _) => "Credits a versus game takes to start and to continue. The test menu calls this CREDIT TO VS START.",
        ("cab-chutes", _) => "Whether both coin chutes give one pool of credits. The test menu calls this COIN CHUTE TYPE.",
        _ => "",
    }
}
