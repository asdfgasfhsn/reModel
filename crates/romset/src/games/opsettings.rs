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
use crate::SettingsStore::{BackupRam, Eeprom, IoBoard};

/// Every table.
pub static TABLES: &[&Table] = &[
    &DAYTONA, &DESERT, &SRALLYC, &VF2, &VCOP, &VCOP2, &HOTD, &TOPSKATR, &VON, &FVIPERS, &DOA, &MANXTT, &INDY500, &STCC,
    &MOTORAID, &LASTBRNX, &DYNAMCOP, &OVERREV, &SKYTARGT, &WAVERUNR, &SEGAWSKI, &SKISUPRG, &GUNBLADE, &ZEROGUN,
    &PLTKIDS, &DYNABB97, &RCHASE2, &BEL, &SGT24H, &SCHAMP, &VSTRIKER,
];

// --- records -----------------------------------------------------------

/// The I/O board's "SEGA" record (`daytona`, `desert`): CRC-16 at 0x08 over the rest.
const IO_CHECK: &[Check] =
    &[Check { sum: Sum::Ccitt { init: 0, complement: false }, at: 8, from: 0x0a, to: 0x80, pad: 0 }];

const fn io(head: &'static [(usize, &'static [u8])]) -> Record {
    Record { store: IoBoard, head, checks: IO_CHECK, copy: None, shift: 0 }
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
    Record { store: Eeprom, head, checks, copy, shift: 0 }
}

const fn sram(
    head: &'static [(usize, &'static [u8])],
    checks: &'static [Check],
    copy: Option<(usize, usize, usize)>,
) -> Record {
    Record { store: BackupRam, head, checks, copy, shift: 0 }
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
        ("cab-difficulty", "vf2" | "fvipers") => {
            "How hard the computer fights. The levels only differ once the cabinet has been played for a while."
        }
        ("cab-difficulty", "doa") => "How hard a fight against the computer is.",
        ("cab-difficulty", "daytona") => "Harder settings start the race with less time: 50, 50, 48 and 46 seconds.",
        ("cab-difficulty", "srallyc") => "Easy gives more time at a checkpoint; Hardest starts at 50 seconds, not 60.",
        ("cab-difficulty", "segawski") => {
            "Changes the time you start with, though not step by step: Hardest gives more than Normal."
        }
        ("cab-difficulty", "hotd") => "The test menu calls this GAME DIFFICULTY.",
        // (Seen to change too little, or not in one direction, to promise.)
        ("cab-difficulty", "gunblade" | "dynabb97" | "vstriker" | "schamp") => "The test menu's difficulty setting.",
        ("cab-difficulty", "bel") => "The test menu's difficulty, 1 to 10.",
        ("cab-difficulty", _) => "How hard the game is.",
        ("cab-sound", _) => "Whether the cabinet makes sound while nobody is playing.",
        ("cab-country", "vf2") => "The region the cabinet is set to. For USA the game also turns DRINK to NG.",
        ("cab-country", _) => "The region the cabinet is set to.",
        ("cab-rounds", _) => "Rounds to win a match against the computer.",
        ("cab-rounds-vs", _) => "Rounds to win a match between two players.",
        ("cab-laps", _) => "Laps in a race.",
        ("cab-laps-2", _) => "Laps in a time trial.",
        ("cab-mode", "manxtt") => "Whether the cabinet runs a race or a time trial.",
        ("cab-mode", "daytona") => "How long a race is: 8, 20 or 80 laps.",
        ("cab-mode", "srallyc") => "Practice laps, from 2 to 5. Only Longest changes the championship.",
        ("cab-mode", "stcc") => {
            "How long a race is, seen in the race after qualifying. The test menu calls this GAME MODE."
        }
        ("cab-mode", _) => "How long a race is. The test menu calls this RACE MODE.",
        ("cab-arrow", _) => "The arrow drawn over your rival.",
        ("cab-lives", "hotd") => "Lives you start with, and the most you can have.",
        ("cab-lives", "zerogun" | "pltkids") => "Fighters you start with.",
        ("cab-lives", _) => "Lives you start with.",
        ("cab-blood", _) => "The colour of the blood.",
        ("cab-continue", _) => "Whether a countdown offers to continue after a loss.",
        ("cab-energy", "doa") => "The test menu calls this VsCOM ENERGY.",
        ("cab-energy-vs", "doa") => "The test menu calls this VsMAN ENERGY.",
        ("cab-energy", "dynamcop") => "The test menu calls this LIFE AMOUNT.",
        ("cab-handicap", _) => "The test menu calls this HANDICAP.",
        ("cab-enemy", "motoraid") => "The test menu calls this ENEMY LEVEL.",
        ("cab-enemy", "sgt24h") => "The test menu calls this CPU CAR LEVEL.",
        ("cab-vs-finish", _) => "The test menu calls this VS FINISH.",
        ("cab-survival", _) => "The test menu calls this SURVIVAL MODE.",
        ("cab-innings", _) => "Innings that one credit plays.",
        ("cab-time", "von") => "The time limit of a round against the computer.",
        ("cab-time-vs", "von") => "The time limit of a round between two players.",
        ("cab-time", "skisuprg") => "The test menu calls this INITIAL TIME. It shows no unit.",
        ("cab-time-2" | "cab-time-3" | "cab-time-4", "skisuprg") => "The time for this stage. It shows no unit.",
        ("cab-time", "schamp") => "The test menu calls this TIME.",
        ("cab-time", "overrev") => "The test menu calls this TIME DIFFICULTY: 1 is easy, 5 is hard.",
        ("cab-time", "vstriker") => "How long a match lasts.",
        _ => "",
    }
}
