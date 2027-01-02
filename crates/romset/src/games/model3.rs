//! The Model 3 sets the launcher lists (`docs/hw/model3.md`; what plays,
//! `docs/status.md`). The board model's loader goes
//! by socket numbers (`crates/model3/src/rom.rs`); what it reads of each
//! set is checked against the set's chips as [`files`] lists them (names,
//! sizes and CRC-32s only, `model3_files.rs`). What is here besides is what
//! a front end shows and how a set is started:
//! titles, genres and versions as `docs/games/<set>.md` and its table in
//! `docs/games/README.md` give them, and the sets a version borrows chips
//! from as `make m3-play`'s `PARENTS` (`docs/hw/model3.md`, "The sets added
//! later").
//!
//! A year is given only where the docs have seen it on the title screen's
//! copyright line (`lemans24`, `srally2`, `eca`); the rest have none yet.
//! A version is named by what the docs call it, else by its set's name.
//! The launcher's kind and the genre are a broad reading of what the docs
//! saw each game do.
//!
//! Each title is `READY` (listed by default) or `EXPERIMENTAL` (listed only with the launcher's "Show
//! experimental games" on); its versions take the title's, but for a
//! version the docs know to be broken, marked `experimental`. Promoting
//! a title is changing its word here.

use crate::catalogue::{Entry, System};
use crate::{Cabinet, Kind};

const BASE: Entry = Entry {
    id: "",
    title: "",
    year: None,
    genre: "",
    kind: Kind::Racing,
    cabinet: Cabinet::Special,
    parent: None,
    system: System::Model3,
    game: None,
    borrows: &[],
    label: "",
    note: "",
    ready: false,
    attract_frame: 0,
    volume_db: 0.0,
};

/// A title ready for release (and its versions, but those marked
/// `experimental`).
const READY: bool = true;
/// A title listed only with "Show experimental games" on.
const EXPERIMENTAL: bool = false;

const fn title(
    id: &'static str,
    title: &'static str,
    year: Option<u16>,
    genre: &'static str,
    kind: Kind,
    cabinet: Cabinet,
    ready: bool,
) -> Entry {
    Entry { id, title, year, genre, kind, cabinet, ready, ..BASE }
}

/// A version of a ready title that is known broken: experimental all the same.
const fn experimental(e: Entry) -> Entry {
    Entry { ready: false, ..e }
}

/// `e` with its attract frame (`Entry::attract_frame`: where the launcher's
/// live preview starts), its versions taking it.
const fn attract(e: Entry, frame: u64) -> Entry {
    Entry { attract_frame: frame, ..e }
}

/// `e` with its own output level (`Entry::volume_db`, dB), its versions
/// taking it.
const fn level(e: Entry, db: f32) -> Entry {
    Entry { volume_db: db, ..e }
}

/// A version of `of` (whose entry is given, for its title, genre and kind).
const fn version(
    of: Entry,
    id: &'static str,
    borrows: &'static [&'static str],
    label: &'static str,
    note: &'static str,
) -> Entry {
    Entry { id, parent: Some(of.id), borrows, label, note, year: None, ..of }
}

// Each title's attract frame was chosen 2026-12-29 from pictures every 120
// frames from power-on (`remodel m3-ram SET show --keys "" --shots ...`),
// no input, a new cabinet (the linked racers' set to stand alone, as the
// preview's is: `m3::preview` in the player): a moment of the attract mode
// that shows the game played, past the notices and logos.
const VF3A: Entry =
    attract(title("vf3a", "Virtua Fighter 3", None, "Fighting", Kind::Fighting, Cabinet::StickAndButtons, READY), 1440);
const SCUD: Entry = attract(title("scud", "Scud Race", None, "Racing", Kind::Racing, Cabinet::Driving, READY), 720);
const SRALLY2: Entry =
    attract(title("srally2", "Sega Rally 2", Some(1998), "Rally", Kind::Racing, Cabinet::Driving, READY), 1440);
const LOSTWSGA: Entry =
    attract(title("lostwsga", "The Lost World", None, "Light gun", Kind::Shooting, Cabinet::Gun, READY), 4080);
const VS2: Entry =
    attract(title("vs2", "Virtua Striker 2", None, "Football", Kind::Sports, Cabinet::StickAndButtons, READY), 1920);
const HARLEY: Entry = attract(
    title("harley", "Harley-Davidson & L.A. Riders", None, "Motorbike racing", Kind::Racing, Cabinet::Handlebar, READY),
    4200,
);
const FVIPERS2: Entry = attract(
    title("fvipers2", "Fighting Vipers 2", None, "Fighting", Kind::Fighting, Cabinet::StickAndButtons, READY),
    1680,
);
const DAYTONA2: Entry =
    attract(title("daytona2", "Daytona USA 2", None, "Racing", Kind::Racing, Cabinet::Driving, READY), 1200);
const LEMANS24: Entry =
    attract(title("lemans24", "Le Mans 24", Some(1997), "Racing", Kind::Racing, Cabinet::Driving, READY), 2640);
const DIRTDVLS: Entry = attract(
    title("dirtdvls", "Dirt Devils", None, "Off-road racing", Kind::Racing, Cabinet::Driving, EXPERIMENTAL),
    2760,
);
const ECA: Entry = attract(
    title("eca", "Emergency Call Ambulance", Some(1999), "Driving", Kind::Racing, Cabinet::Driving, READY),
    1440,
);
const SWTRILGY: Entry =
    attract(title("swtrilgy", "Star Wars Trilogy", None, "Shooter", Kind::Shooting, Cabinet::FlightStick, READY), 1680);
// Each title's level (`level`, 2026-12-29): `oceanhun` and `skichamp` are
// quiet by their own data, 15 to 20 dB under the other titles over their
// play-throughs (docs/hw/model3.md, "Why `oceanhun` and `skichamp` are
// quiet"), so they are raised to sit with `vf3a`. Measured, not listened to
// on a cabinet.
const OCEANHUN: Entry = level(
    attract(title("oceanhun", "The Ocean Hunter", None, "Mounted gun", Kind::Shooting, Cabinet::Gun, READY), 2040),
    20.0,
);
const LAMACHIN: Entry = attract(
    title("lamachin", "L.A. Machineguns", None, "Mounted gun", Kind::Shooting, Cabinet::Gun, EXPERIMENTAL),
    2880,
);
const SPIKEOUT: Entry = attract(
    title("spikeout", "SpikeOut", None, "Brawler", Kind::Fighting, Cabinet::StickAndButtons, EXPERIMENTAL),
    2280,
);
const VON2: Entry = attract(
    title(
        "von2",
        "Cyber Troopers Virtual-On Oratorio Tangram",
        None,
        "Mech fighting",
        Kind::Fighting,
        Cabinet::TwinStick,
        EXPERIMENTAL,
    ),
    4320,
);
const MAGTRUCK: Entry = attract(
    title("magtruck", "Magical Truck Adventure", None, "Rail ride", Kind::Racing, Cabinet::Special, EXPERIMENTAL),
    2640,
);
const SKICHAMP: Entry =
    level(attract(title("skichamp", "Ski Champ", None, "Skiing", Kind::Sports, Cabinet::RideOn, READY), 2400), 15.0);
const BASS: Entry =
    attract(title("bass", "Sega Bass Fishing", None, "Fishing", Kind::Sports, Cabinet::Special, READY), 2880);

/// Every Model 3 set the launcher knows: each title, then its versions in
/// the order its version list shows them.
pub static SETS: &[Entry] = &[
    VF3A,
    version(VF3A, "vf3", &[], "", "The same program as vf3c, in a full set."),
    version(VF3A, "vf3c", &["vf3a"], "", "The same program as vf3; the rest from vf3a."),
    version(VF3A, "vf3d", &["vf3a"], "", "Its own program, revision D; the rest from vf3a."),
    version(VF3A, "vf3tb", &[], "", "Fights of teams of three, in a hall of its own."),
    SCUD,
    version(SCUD, "scuda", &[], "", "The same game for another region."),
    version(SCUD, "scudj", &[], "Japan", "The Japanese set, with its own program."),
    version(SCUD, "scudplus", &["scud"], "", "The later version; the rest from scud."),
    version(SCUD, "scudplusa", &["scud"], "", "The later version; the rest from scud."),
    SRALLY2,
    version(SRALLY2, "srally2x", &[], "", "Its own program on the same board."),
    // The prototypes stop on a message of their own (docs/games/srally2.md).
    experimental(version(SRALLY2, "srally2p", &["srally2"], "", "An earlier program; stops on a message of its own.")),
    experimental(version(SRALLY2, "srally2pa", &["srally2"], "", "An earlier program; stops on a message of its own.")),
    LOSTWSGA,
    version(LOSTWSGA, "lostwsgo", &["lostwsga"], "", "Its own program chips; the rest from lostwsga."),
    VS2,
    version(VS2, "vs215", &[], "First board", "The same game for the first Model 3 board."),
    version(VS2, "vs215o", &["vs215"], "", "Its own program for the first board; the rest from vs215."),
    // Its program ROM file is thought a bad dump (`SUSPECT`).
    experimental(version(VS2, "vs298", &[], "", "Stops 1,567 frames in, for one byte of its program ROM file.")),
    version(VS2, "vs29815", &[], "", "The same program for the first board."),
    // The '99 program wants the '99 data (`vs299a`'s, `vs299b`'s and
    // `vs2v991`'s chips are the same): with `vs2`'s it stays black.
    version(VS2, "vs299", &["vs2v991"], "", "Programs only; the rest from vs2v991."),
    version(VS2, "vs299a", &[], "", "Virtua Striker 2 '99."),
    version(VS2, "vs299b", &[], "", "Virtua Striker 2 '99."),
    version(VS2, "vs29915", &["vs2v991"], "", "Programs only; the rest from vs2v991."),
    version(VS2, "vs2v991", &[], "", "Virtua Striker 2 '99."),
    HARLEY,
    version(HARLEY, "harleya", &["harley"], "", "The same chips as harley, under another name."),
    version(HARLEY, "harleyb", &["harley"], "", "Its own program chips, revision B; the rest from harley."),
    FVIPERS2,
    version(FVIPERS2, "fvipers2o", &["fvipers2"], "", "The older revision; the rest from fvipers2."),
    DAYTONA2,
    version(DAYTONA2, "dayto2pe", &[], "Power Edition", "Its own set, with 4 MB chips throughout."),
    LEMANS24,
    DIRTDVLS,
    version(DIRTDVLS, "dirtdvlsa", &[], "", "All its own chips."),
    version(DIRTDVLS, "dirtdvlsg", &["dirtdvls"], "", "Its own program chips; the rest from dirtdvls."),
    version(DIRTDVLS, "dirtdvlsj", &["dirtdvls"], "", "Its own program chips; the rest from dirtdvls."),
    ECA,
    version(ECA, "ecau", &["eca"], "", "Its own first and last program chips; the rest from eca."),
    version(ECA, "ecaj", &["eca"], "", "Its own first and last program chips; the rest from eca."),
    version(ECA, "ecap", &["eca"], "Prototype", "Plays its first case from a coin; the rest from eca."),
    SWTRILGY,
    version(SWTRILGY, "swtrilgya", &[], "", "Its program without the a revision."),
    version(SWTRILGY, "swtrilgyp", &[], "Prototype", "Chips of its own and no music board."),
    OCEANHUN,
    version(OCEANHUN, "oceanhuna", &["oceanhun"], "", "Its own program chips, revision A; the rest from oceanhun."),
    LAMACHIN,
    SPIKEOUT,
    version(SPIKEOUT, "spikeofe", &[], "Final Edition", "SpikeOut Final Edition, a full set of its own."),
    VON2,
    version(VON2, "von2a", &["von2"], "", "Its own program chips; the rest from von2."),
    version(VON2, "von2o", &["von2"], "", "Its own program chips; the rest from von2."),
    version(VON2, "von254g", &["von2"], "Ver. 5.4g", "Calls itself M.S.B. SYSTEM VER 5.4g."),
    MAGTRUCK,
    SKICHAMP,
    BASS,
    version(BASS, "getbass", &["bass"], "Get Bass", "The Japanese release."),
    version(BASS, "bassdx", &["bass"], "Deluxe", "Sega Bass Fishing Deluxe."),
];

/// The title set `set` is a version of (its own id for a title), or None
/// for a set the launcher does not list. A game's controls are its title's
/// (`model3_controls`, and the board model's `model3::controls`).
pub fn title_of(set: &str) -> Option<&'static str> {
    SETS.iter().find(|e| e.id == set).map(|e| e.parent.unwrap_or(e.id))
}

/// A Model 3 title's HUD at the edges of a wide picture (the player's
/// "HUD position", docs/play.md "With the HUD at the edges"): its 2D
/// elements are what the 2D layers in front of the 3D picture hold, found
/// and placed by the code both boards share (`hud`); this says what of it
/// is the game's own. Model 2's games say it as a list of window numbers
/// (`Game::hud_element_windows`); a Model 3 game's 3D HUD is in views of
/// its own, which the board puts over the scene by their layer, so it is
/// said by that layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WideHud {
    /// The views of this layer and above (`scene::View::layer`) hold the
    /// HUD's 3D parts (a needle, a map, a position's digits): each goes
    /// with the 2D element it lies on, else by its own third. [`NO_3D`]
    /// for a HUD all in 2D.
    pub layer: u32,
    /// Cells join an element only one apart up or down (`HUD_FINE_ROWS`).
    pub fine_rows: bool,
    /// A column no element crosses, in the rows above a height, in points
    /// ([`crate::hud_split`]'s (x, y)); (0, 0) none.
    pub split: (usize, usize),
    /// What a picture of the race has, by which its HUD goes to the
    /// edges: for each (layer, n), at least n models drawn in views of
    /// that layer. The games draw their menus, select screens, results
    /// and name entries over 3D as well, laid out for the 4:3 screen as a
    /// whole: those stay as the game drew them.
    pub race: &'static [(u32, usize)],
}

/// [`WideHud::layer`] for a HUD with no 3D parts: no view is the HUD's.
pub const NO_3D: u32 = u32::MAX;

/// The titles whose HUD goes to the edges, by title (`title_of`): the
/// others' stays in the middle, whatever the setting (docs/hw/model3.md,
/// "Wider pictures", says why for each).
const WIDE_HUDS: &[(&str, WideHud)] = &[
    ("daytona2", WideHud { layer: 3, fine_rows: false, split: (0, 0), race: &[(0, 1), (3, 1)] }),
    ("scud", WideHud { layer: 3, fine_rows: false, split: (0, 0), race: &[(0, 1), (3, 1)] }),
    ("srally2", WideHud { layer: 3, fine_rows: false, split: (0, 0), race: &[(1, 1), (3, 2)] }),
    ("lemans24", WideHud { layer: 3, fine_rows: false, split: (0, 0), race: &[(3, 3)] }),
    // A fight has its fighters in layer 2, some 250 models; the round's
    // card, the replays, the select screen and the attract mode's demos
    // (two or so in layer 2 at times) none or few.
    ("fvipers2", WideHud { layer: NO_3D, fine_rows: false, split: (0, 0), race: &[(2, 50)] }),
    // Not `harley` (docs/games/harley.md, "Wide views: the HUD"): its
    // stage's `1st STAGE` banner holds the distance, time and points above
    // it in the middle (Model 2's rule for the labels over a wide line),
    // and they jump to the edges as it goes. As data it would be
    // `WideHud { layer: 2, fine_rows: false, split: (0, 0), race: &[(2, 1),
    // (3, 1)] }`.
];

/// `set`'s HUD at the edges ([`WideHud`]): its title's; None for a set
/// whose HUD stays in the middle.
pub fn wide_hud(set: &str) -> Option<WideHud> {
    let title = title_of(set)?;
    WIDE_HUDS.iter().find(|(t, _)| *t == title).map(|(_, h)| *h)
}

/// Where a title's HUD has 3D parts (a map, a speedometer and its needle),
/// for photo mode to leave out or hold still: the views of `layer` and
/// above, over a picture that `race` tells ([`WideHud`]'s two).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hud3d {
    pub layer: u32,
    pub race: &'static [(u32, usize)],
}

/// Those whose HUD stays in the middle of a wide picture ([`WIDE_HUDS`]
/// has the others').
const HUDS_3D: &[(&str, Hud3d)] = &[
    // Its map in layer 2, its speedometer in layer 3 (docs/games/harley.md).
    ("harley", Hud3d { layer: 2, race: &[(2, 1), (3, 1)] }),
];

/// `set`'s 3D HUD ([`Hud3d`]): its title's; None where it is all 2D, or
/// shares its views with the scene (`lostwsga`, `skichamp`).
pub fn hud_3d(set: &str) -> Option<Hud3d> {
    let wide = wide_hud(set).filter(|h| h.layer != NO_3D).map(|h| Hud3d { layer: h.layer, race: h.race });
    let title = title_of(set)?;
    wide.or_else(|| HUDS_3D.iter().find(|(t, _)| *t == title).map(|(_, h)| *h))
}

/// A game whose lever puts a sight where it points (`swtrilgy`), for the
/// player to aim as it aims a gun: how the sight moves with the lever, and
/// where the game says what the lever is for now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeverSight {
    /// The lever's values and where the sight is at each, in the board's
    /// points across (of 496) and down (of 384), low to high. Two values at
    /// one place are a part of the travel the game takes as the middle.
    pub across: &'static [(u8, f32)],
    pub down: &'static [(u8, f32)],
    /// The byte of the work RAM that says it, what it holds while the sight
    /// aims, and while it aims but is to be thrown from side to side (a
    /// duel). Anything else: a menu, a scene.
    pub state: u32,
    /// The bits of it that say so: `0x88` are set only in a game that started
    /// without its kept memory.
    pub bits: u8,
    pub aims: u8,
    pub duel: u8,
}

/// Measured in its first stage's pictures (docs/games/swtrilgy.md, "The
/// sight").
const SWTRILGY_SIGHT: LeverSight = LeverSight {
    across: &[
        (0, 34.5),
        (10, 42.0),
        (20, 56.0),
        (30, 73.5),
        (50, 113.5),
        (70, 155.0),
        (90, 194.5),
        (110, 229.5),
        (123, 247.5),
        (133, 247.5),
        (146, 266.5),
        (166, 302.5),
        (186, 342.0),
        (206, 383.5),
        (226, 422.5),
        (241, 448.0),
        (255, 462.5),
    ],
    down: &[
        (0, 30.0),
        (10, 35.5),
        (20, 45.5),
        (40, 74.0),
        (60, 104.5),
        (80, 136.0),
        (100, 166.0),
        (110, 178.0),
        (123, 191.5),
        (133, 191.5),
        (146, 206.0),
        (156, 219.0),
        (176, 248.5),
        (196, 279.5),
        (216, 310.0),
        (236, 337.5),
        (246, 347.5),
        (255, 353.0),
    ],
    state: 0x23b7e2,
    bits: 0x70,
    aims: 0x60,
    duel: 0x40,
};

/// `set`'s lever's sight; None for a game without one. (`swtrilgyp`, the
/// prototype, keeps its words elsewhere.)
pub fn lever_sight(set: &str) -> Option<&'static LeverSight> {
    ["swtrilgy", "swtrilgya"].contains(&set).then_some(&SWTRILGY_SIGHT)
}

/// One chip of a Model 3 set as its zip lists it: the file's name, its
/// size and the CRC-32 its zip records, and the set whose zip it is in
/// (the set's own, or one it borrows from) in a split set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip {
    pub name: &'static str,
    pub size: u32,
    pub crc: u32,
    pub from: &'static str,
}

/// The chips set `id` is loaded from, every one of them (None: a set with
/// no list, loaded unchecked). Made by `make m3-manifest` from the zips the
/// loader read them from (`model3_files.rs`).
pub fn files(id: &str) -> Option<&'static [Chip]> {
    super::model3_files::FILES.iter().find(|(set, _)| *set == id).map(|(_, chips)| *chips)
}

/// Chips whose only dump here is thought bad: the list has the CRC of the
/// file on disk, which is not a known-good dump. A set opened with one
/// says so in a warning. (Set, chip, why.)
pub const SUSPECT: &[(&str, &str, &str)] = &[(
    "vs298",
    "epr-20917.17",
    "one byte, at 0xABF07, is 0x00 where the code wants 0x73, and the game stops 1,567 frames in (docs/games/vs2.md)",
)];

/// Why chip `chip` of set `set` is thought a bad dump ([`SUSPECT`]).
pub fn suspect(set: &str, chip: &str) -> Option<&'static str> {
    SUSPECT.iter().find(|s| (s.0, s.1) == (set, chip)).map(|s| s.2)
}

/// Other dumps of a listed chip, known by their CRC-32: a set whose zip
/// has one in place of the listed dump opens with a warning that says
/// why, and uses it; `make m3-manifest` lists the listed dump for it, so
/// a list made from such a zip stays as it is. (Set, chip, the other
/// dump's CRC, the listed dump's CRC, why.)
pub const OTHER_DUMPS: &[(&str, &str, u32, u32, &str)] = &[
    (
        "magtruck",
        "epr-21433.18",
        0x60aa_9d76,
        0xb3b1_24fa,
        "a bad dump: 58 bytes off by bit 0, at offsets ending 0x8A or 0x8C, two of them in code that the listed dump has right (docs/games/magtruck.md, \"The two dumps of its program\")",
    ),
    (
        "magtruck",
        "epr-21434.20",
        0xe028_d7ca,
        0x18f8_626a,
        "one bit from the listed dump, in data; which is right is unconfirmed (docs/games/magtruck.md, \"The two dumps of its program\")",
    ),
];

/// The listed dump's CRC and why, where `crc` is a known other dump of
/// chip `chip` of set `set` ([`OTHER_DUMPS`]).
pub fn other_dump(set: &str, chip: &str, crc: u32) -> Option<(u32, &'static str)> {
    OTHER_DUMPS.iter().find(|d| (d.0, d.1, d.2) == (set, chip, crc)).map(|d| (d.3, d.4))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every title has an attract frame past its first picture
    /// (`first_picture`), and its versions take it.
    #[test]
    fn every_title_has_an_attract_frame_and_its_versions_take_it() {
        for e in SETS {
            let title = SETS.iter().find(|t| Some(t.id) == e.parent).unwrap_or(e);
            assert_eq!(e.attract_frame, title.attract_frame, "{}", e.id);
            let first = crate::games::first_picture::first_picture(title.id, None).unwrap_or(0);
            assert!(e.attract_frame > first, "{}: {} is before its first picture", e.id, e.attract_frame);
        }
    }
    /// `oceanhun` and `skichamp` are raised to sit with the other titles,
    /// every other set plays at its boards' own level, and a version takes
    /// its title's; the catalogue's lookup gives the same, and a Model 2
    /// set's is its game's.
    #[test]
    fn the_quiet_titles_have_their_level_and_the_rest_none() {
        for e in SETS {
            let title = SETS.iter().find(|t| Some(t.id) == e.parent).unwrap_or(e);
            assert_eq!(e.volume_db, title.volume_db, "{}", e.id);
            let want = match title.id {
                "oceanhun" => 20.0,
                "skichamp" => 15.0,
                _ => 0.0,
            };
            assert_eq!(crate::catalogue::volume_db(e.id), want, "{}", e.id);
        }
        assert_eq!(crate::catalogue::volume_db("scud"), 0.0);
        assert_eq!(crate::catalogue::volume_db("srallyc"), 10.0);
        assert_eq!(crate::catalogue::volume_db("no-such-set"), 0.0);
    }
}
