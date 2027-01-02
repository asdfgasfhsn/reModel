//! Per-game manifests. Adding a game means adding a module here and listing
//! it in `ALL`.

mod bel;
pub mod bumps;
pub mod chip_crcs;
mod daytona;
mod desert;
mod doa;
mod dynabb97;
mod dynamcop;
pub mod first_picture;
mod fvipers;
pub mod ground;
mod gunblade;
mod hotd;
mod indy500;
mod lastbrnx;
mod link;
mod link_variants;
mod manxtt;
pub mod model3;
pub mod model3_controls;
mod model3_files;
pub mod model3_link;
mod motoraid;
pub mod opsettings;
mod overrev;
mod pltkids;
mod rchase2;
mod schamp;
mod segawski;
mod sgt24h;
pub mod signals;
mod skisuprg;
mod skytargt;
mod srallyc;
mod stcc;
mod topskatr;
pub mod trigger_flash;
mod variants;
mod vcop;
mod vcop2;
mod vf2;
mod von;
mod vstriker;
mod waverunr;
mod zerogun;

use crate::{Error, Game, Role, RomFile};

/// One chip of a set, for a game's `files` list.
const fn rom(name: &'static str, size: usize, sha1: &'static str, role: Role) -> RomFile {
    RomFile { name, size, sha1, role }
}

pub use bel::BEL;
pub use daytona::DAYTONA;
pub use desert::DESERT;
pub use doa::DOA;
pub use dynabb97::DYNABB97;
pub use dynamcop::DYNAMCOP;
pub use fvipers::FVIPERS;
pub use gunblade::GUNBLADE;
pub use hotd::HOTD;
pub use indy500::INDY500;
pub use lastbrnx::LASTBRNX;
pub use link::link_play;
pub use manxtt::MANXTT;
pub use motoraid::MOTORAID;
pub use overrev::OVERREV;
pub use pltkids::PLTKIDS;
pub use rchase2::RCHASE2;
pub use schamp::SCHAMP;
pub use segawski::SEGAWSKI;
pub use sgt24h::SGT24H;
pub use skisuprg::SKISUPRG;
pub use skytargt::SKYTARGT;
pub use srallyc::SRALLYC;
pub use stcc::STCC;
pub use topskatr::TOPSKATR;
pub use variants::{PARENT_LABELS, VARIANTS};
pub use vcop::VCOP;
pub use vcop2::VCOP2;
pub use vf2::VF2;
pub use von::VON;
pub use vstriker::VSTRIKER;
pub use waverunr::WAVERUNR;
pub use zerogun::ZEROGUN;

/// The set's tours (`remodel tour`, docs/uplift-studio.md, "Tours"): lines
/// of `LABEL|LENGTH|INPUT`, input scripts and frame numbers only. Tours are
/// frame counts from power-on, so a variant (another program, other timing)
/// has none until some are made: it does not use its parent's. Empty where
/// there are none.
pub fn tours(game: &Game) -> &'static str {
    match game.id {
        "topskatr" => include_str!("tours/topskatr.txt"),
        "vf2" => include_str!("tours/vf2.txt"),
        "daytona" => include_str!("tours/daytona.txt"),
        "srallyc" => include_str!("tours/srallyc.txt"),
        "hotd" => include_str!("tours/hotd.txt"),
        "vcop" => include_str!("tours/vcop.txt"),
        "pltkids" => include_str!("tours/pltkids.txt"),
        "zerogun" => include_str!("tours/zerogun.txt"),
        "skytargt" => include_str!("tours/skytargt.txt"),
        "rchase2" => include_str!("tours/rchase2.txt"),
        "gunblade" => include_str!("tours/gunblade.txt"),
        "vcop2" => include_str!("tours/vcop2.txt"),
        _ => "",
    }
}

/// The set's pokes (`remodel poke`, docs/uplift/content-coverage.md): lines
/// of `NAME|ADDR:VALUE[:b|:w|:l]|what it does, how it was found`, RAM writes
/// a tour can hold (`poke=NAME@from-to`) to reach content without skill.
/// Found by running the game; never applied unless a tour asks. Empty where
/// there are none.
pub fn pokes(game: &Game) -> &'static str {
    match game.id {
        "topskatr" => include_str!("pokes/topskatr.txt"),
        "topskatrj" | "topskatru" => include_str!("pokes/topskatr-variants.txt"),
        "srallyc" | "srallycb" | "srallyp" => include_str!("pokes/srallyc.txt"),
        "vf2" | "vf2o" | "vf2a" | "vf2b" => include_str!("pokes/vf2.txt"),
        "hotd" => include_str!("pokes/hotd.txt"),
        "daytona" | "daytonat" | "daytonata" | "daytonas" | "daytonase" | "dayton93" => {
            include_str!("pokes/daytona.txt")
        }
        "vcop" | "vcopa" => include_str!("pokes/vcop.txt"),
        _ => "",
    }
}

/// A Model 3 set's pokes (`games/pokes/model3/SET.txt`, a folder of their
/// own so a Model 3 set's table never meets a Model 2 game's): the same
/// lines as [`pokes`], over the board's RAM, found by running the game
/// (`remodel m3-ram`, docs/cheats-model3.md). The addresses are the
/// program's: a version of a title gets its table only where its program
/// is the same (listed here by hand once that is checked), never by being
/// its parent's clone. Empty where there are none.
pub fn m3_pokes(set: &str) -> &'static str {
    match set {
        "harley" => include_str!("pokes/model3/harley.txt"),
        "harleyb" => include_str!("pokes/model3/harleyb.txt"),
        "lemans24" => include_str!("pokes/model3/lemans24.txt"),
        "srally2" => include_str!("pokes/model3/srally2.txt"),
        "scud" | "scuda" => include_str!("pokes/model3/scud.txt"),
        "scudj" => include_str!("pokes/model3/scudj.txt"),
        "scudplus" | "scudplusa" => include_str!("pokes/model3/scudplus.txt"),
        // ecau and ecaj: their own first and last program chips, the same RAM (checked).
        "eca" | "ecau" | "ecaj" => include_str!("pokes/model3/eca.txt"),
        "ecap" => include_str!("pokes/model3/ecap.txt"),
        "daytona2" | "dayto2pe" => include_str!("pokes/model3/daytona2.txt"),
        // vf3 and vf3c: the rev C program, checked to keep the addresses; vf3d: rev D, the same.
        "vf3a" | "vf3" | "vf3c" | "vf3d" => include_str!("pokes/model3/vf3a.txt"),
        "vs2" => include_str!("pokes/model3/vs2.txt"),
        "vs299a" => include_str!("pokes/model3/vs299a.txt"),
        // fvipers2o: the older program, checked to keep the addresses.
        "fvipers2" | "fvipers2o" => include_str!("pokes/model3/fvipers2.txt"),
        "bass" => include_str!("pokes/model3/bass.txt"),
        "getbass" => include_str!("pokes/model3/getbass.txt"),
        "bassdx" => include_str!("pokes/model3/bassdx.txt"),
        "lostwsga" => include_str!("pokes/model3/lostwsga.txt"),
        "lostwsgo" => include_str!("pokes/model3/lostwsgo.txt"),
        "swtrilgy" | "swtrilgya" => include_str!("pokes/model3/swtrilgy.txt"),
        "swtrilgyp" => include_str!("pokes/model3/swtrilgyp.txt"),
        // oceanhuna: its own program, checked to keep the addresses.
        "oceanhun" | "oceanhuna" => include_str!("pokes/model3/oceanhun.txt"),
        "skichamp" => include_str!("pokes/model3/skichamp.txt"),
        _ => "",
    }
}

/// A word of a Model 3 game's program that leaves out what is beside the
/// 4:3 screen: where it is in the RAM, as the game has it, and as it is
/// while the picture is wider (`model3::Machine::widen`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WideWord {
    pub addr: u32,
    pub game: u32,
    pub wide: u32,
}

/// Set `set`'s [`WideWord`]s: none for most, whose games send the board
/// what is beside the screen too. By the program, as [`m3_pokes`].
pub fn m3_wide(set: &str) -> &'static [WideWord] {
    const NOP: u32 = 0x6000_0000;
    match set {
        // Its stands, in 20 parts round the pitch: the test of a part's
        // spheres against the view goes on to "not seen" at the left and at
        // the right edge (docs/games/vs2.md, "Wide views: the stands").
        "vs2" => &[
            WideWord { addr: 0x52140, game: 0x4085_0068, wide: NOP },
            WideWord { addr: 0x52154, game: 0x4084_0054, wide: NOP },
        ],
        // The same test in the first board's programs.
        "vs215" => &[
            WideWord { addr: 0x51574, game: 0x4085_0068, wide: NOP },
            WideWord { addr: 0x51588, game: 0x4084_0054, wide: NOP },
        ],
        "vs215o" => &[
            WideWord { addr: 0x511d8, game: 0x4085_0068, wide: NOP },
            WideWord { addr: 0x511ec, game: 0x4084_0054, wide: NOP },
        ],
        _ => &[],
    }
}

/// How a Model 3 set's bytes to its drive board (`model3::bus::FF_PORTS`,
/// read with `remodel m3-boot --ff-log FILE`) decode to force feedback
/// (`FfProtocol`, docs/force-feedback.md), or `None`: not decoded, no
/// rumble, and no Rumble tab in the set's menu. A set gets a protocol here
/// once its bytes have been read from runs of the game, as the Model 2
/// games' were: each version listed was logged through a race and sends
/// the same classes of byte as the one the protocol was read from
/// (docs/force-feedback.md, "Stage 2"). `srally2x` sends `srally2`'s bytes,
/// which a pad cannot use, and its hits have not been looked for: none.
pub fn m3_force_feedback(set: &str) -> Option<crate::FfProtocol> {
    use crate::FfProtocol::{self, Nibble};
    match set {
        "srally2" | "eca" | "ecau" | "ecaj" | "ecap" => Some(FfProtocol::Rally2),
        "scud" | "scuda" | "scudj" | "scudplus" | "scudplusa" => Some(Nibble { side_full: 7, sided: true, from: 1 }),
        "lemans24" => Some(Nibble { side_full: 7, sided: false, from: 4 }),
        "daytona2" | "dayto2pe" => Some(Nibble { side_full: 14, sided: true, from: 1 }),
        "dirtdvls" => Some(FfProtocol::Kicks),
        // Nothing sent, or nothing that says a hit: from the game's RAM.
        "harley" | "harleya" | "harleyb" | "magtruck" => Some(FfProtocol::Ram),
        "bass" => Some(FfProtocol::RodClutch),
        "getbass" | "bassdx" => Some(FfProtocol::RodBoard),
        "swtrilgy" | "swtrilgya" => Some(FfProtocol::Lever),
        // Player 1's mount's reaction, the lamps byte's bit 6 (both
        // programs: docs/games/oceanhun.md, "Rumble").
        "oceanhun" | "oceanhuna" => Some(FfProtocol::LampPulse { bit: 0x40 }),
        _ => None,
    }
}

/// The words of its RAM the rumble of Model 3 set `id` is read from
/// (`bumps`, `ground`), in order of address: the player's board model hands
/// them on with each frame, and `remodel m3-ram SET trace` writes them.
pub fn m3_feedback_words(id: &str) -> Vec<crate::ground::Word> {
    let ground = ground::ground(id).into_iter().flat_map(|g| g.words());
    let mut all: Vec<_> = bumps::bumps(id).words().chain(ground).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The set's named game values (`remodel ram values`,
/// docs/uplift-studio.md, "Named values"): lines of
/// `NAME|ADDR:WIDTH[:signed|:float]|what it is, how it was found`, work-RAM
/// words found by running the game with `remodel ram search`. Empty where
/// there are none.
pub fn values(game: &Game) -> &'static str {
    match game.id {
        "topskatr" => include_str!("values/topskatr.txt"),
        "daytona" => include_str!("values/daytona.txt"),
        _ => "",
    }
}

/// The set's surround signals (`games/signals/`, parsed by [`signals::parse`]):
/// the work-RAM word that is the speed and the output register bits that
/// drive the lamps, found by running the game. Empty where there are none. A
/// version shares its parent's table only where running both showed that the
/// addresses hold the same values (docs/bezels-reference.md, "Versions of a game").
pub fn signals_text(game: &crate::scopes::GameKey) -> &'static str {
    if game.board_family == crate::BoardFamily::Model3.slug() {
        return m3_signals_text(game.id);
    }
    match game.id {
        "daytona" | "daytonas" | "daytonase" | "daytonat" | "daytonata" => include_str!("signals/daytona.txt"),
        "dayton93" => include_str!("signals/dayton93.txt"),
        "srallyp" => include_str!("signals/srallyp.txt"),
        "srallyc" | "srallycb" => include_str!("signals/srallyc.txt"),
        "indy500" => include_str!("signals/indy500.txt"),
        "indy500d" => include_str!("signals/indy500d.txt"),
        "indy500to" => include_str!("signals/indy500to.txt"),
        "stcc" => include_str!("signals/stcc.txt"),
        "stcca" | "stccb" => include_str!("signals/stcca.txt"),
        "sgt24h" => include_str!("signals/sgt24h.txt"),
        "overrev" | "overrevb" => include_str!("signals/overrev.txt"),
        "segawski" => include_str!("signals/segawski.txt"),
        "manxtt" | "manxttc" => include_str!("signals/manxtt.txt"),
        "motoraid" => include_str!("signals/motoraid.txt"),
        "waverunr" => include_str!("signals/waverunr.txt"),
        "skisuprg" => include_str!("signals/skisuprg.txt"),
        "desert" => include_str!("signals/desert.txt"),
        "vcop" | "vcopa" => include_str!("signals/vcop.txt"),
        "hotd" => include_str!("signals/hotd.txt"),
        "pltkids" | "pltkidsa" => include_str!("signals/pltkids.txt"),
        "zerogun" | "zerogunj" | "zeroguna" | "zerogunaj" => include_str!("signals/zerogun.txt"),
        "skytargt" => include_str!("signals/skytargt.txt"),
        "rchase2" => include_str!("signals/rchase2.txt"),
        "gunblade" => include_str!("signals/gunblade.txt"),
        "vcop2" => include_str!("signals/vcop2.txt"),
        "vf2" | "vf2o" | "vf2a" | "vf2b" => include_str!("signals/vf2.txt"),
        "doa" | "doaa" => include_str!("signals/doa.txt"),
        "lastbrnx" | "lastbrnxj" | "lastbrnxu" => include_str!("signals/lastbrnx.txt"),
        "fvipers" => include_str!("signals/fvipers.txt"),
        "schamp" | "sfight" => include_str!("signals/schamp.txt"),
        "von" | "vonj" => include_str!("signals/von.txt"),
        "dynabb97" => include_str!("signals/dynabb97.txt"),
        "vstriker" => include_str!("signals/vstriker.txt"),
        "vstrikro" => include_str!("signals/vstrikro.txt"),
        "dynamcop" | "dyndeka2" => include_str!("signals/dynamcop.txt"),
        "topskatr" | "topskatrj" | "topskatru" => include_str!("signals/topskatr.txt"),
        _ => "",
    }
}

/// A Model 3 set's surround signals (`games/signals/model3/SET.txt`, in the
/// format of [`signals::parse`], over the board's RAM as its PowerPC sees it,
/// big-endian, the lamps on the lamps port: [`signals_text`] gives them for a
/// Model 3 set's key). Like a poke table, only for the program it was found
/// in: a version shares its title's where the table says it was checked
/// there (`scuda`, `dayto2pe`, `harleya`; `vf3`, `vf3c` and `vf3d`, whose cheats
/// share `vf3a`'s addresses), a version whose words moved has its own
/// (`scudj`, `harleyb`, `scudplus` with `scudplusa`, `srally2x`, `lostwsgo`,
/// `spikeofe`), and the others (`srally2p`, which stops before its test
/// menu, ...) have none until they are checked. A table of lamps only (no
/// RAM words) is shared by every version whose OUTPUT TEST lights the same
/// bits (`dirtdvls`'s, `eca`'s). Empty where there are none.
pub fn m3_signals_text(set: &str) -> &'static str {
    match set {
        "scud" | "scuda" => include_str!("signals/model3/scud.txt"),
        "scudj" => include_str!("signals/model3/scudj.txt"),
        "scudplus" | "scudplusa" => include_str!("signals/model3/scudplus.txt"),
        "daytona2" | "dayto2pe" => include_str!("signals/model3/daytona2.txt"),
        "srally2" => include_str!("signals/model3/srally2.txt"),
        "srally2x" => include_str!("signals/model3/srally2x.txt"),
        "vf3a" | "vf3" | "vf3c" | "vf3d" => include_str!("signals/model3/vf3a.txt"),
        "lemans24" => include_str!("signals/model3/lemans24.txt"),
        "harley" | "harleya" => include_str!("signals/model3/harley.txt"),
        "harleyb" => include_str!("signals/model3/harleyb.txt"),
        "lostwsga" => include_str!("signals/model3/lostwsga.txt"),
        "lostwsgo" => include_str!("signals/model3/lostwsgo.txt"),
        "spikeout" => include_str!("signals/model3/spikeout.txt"),
        "spikeofe" => include_str!("signals/model3/spikeofe.txt"),
        "fvipers2" | "fvipers2o" => include_str!("signals/model3/fvipers2.txt"),
        // Lamps (and gun outputs) only so far; the versions' OUTPUT TESTs light the same bits.
        "dirtdvls" | "dirtdvlsa" | "dirtdvlsg" | "dirtdvlsj" => include_str!("signals/model3/dirtdvls.txt"),
        "eca" | "ecau" | "ecaj" => include_str!("signals/model3/eca.txt"),
        "ecap" => include_str!("signals/model3/ecap.txt"),
        "oceanhun" | "oceanhuna" => include_str!("signals/model3/oceanhun.txt"),
        "skichamp" => include_str!("signals/model3/skichamp.txt"),
        "lamachin" => include_str!("signals/model3/lamachin.txt"),
        "magtruck" => include_str!("signals/model3/magtruck.txt"),
        "bass" => include_str!("signals/model3/bass.txt"),
        "getbass" => include_str!("signals/model3/getbass.txt"),
        "bassdx" => include_str!("signals/model3/bassdx.txt"),
        "swtrilgy" | "swtrilgya" => include_str!("signals/model3/swtrilgy.txt"),
        "swtrilgyp" => include_str!("signals/model3/swtrilgyp.txt"),
        "vs2" => include_str!("signals/model3/vs2.txt"),
        "vs299a" => include_str!("signals/model3/vs299a.txt"),
        _ => "",
    }
}

/// A Model 3 set's named game values (`games/values/model3/SET.txt`, the
/// lines of [`values`] over the board's RAM, read big-endian as its
/// PowerPC reads them; `remodel m3-ram SET values`). Empty where there
/// are none; like a poke table, only for the program it was found in.
pub fn m3_values(set: &str) -> &'static str {
    match set {
        "harley" => include_str!("values/model3/harley.txt"),
        "harleyb" => include_str!("values/model3/harleyb.txt"),
        "lemans24" => include_str!("values/model3/lemans24.txt"),
        "srally2" => include_str!("values/model3/srally2.txt"),
        "eca" | "ecau" | "ecaj" => include_str!("values/model3/eca.txt"),
        "vf3a" | "vf3" | "vf3c" | "vf3d" => include_str!("values/model3/vf3a.txt"),
        "vs2" => include_str!("values/model3/vs2.txt"),
        "fvipers2" | "fvipers2o" => include_str!("values/model3/fvipers2.txt"),
        _ => "",
    }
}

/// The set's move table (`remodel moves learn`, docs/uplift-studio.md,
/// "Moves"): lines of `NAME|INPUTS over N frames|conditions|effects|samples`,
/// short input spans learned from a person's recordings and the effect each
/// had on the named values. Derived from play, not from the ROM. Empty where
/// there is none.
pub fn moves(game: &Game) -> &'static str {
    match game.id {
        "topskatr" => include_str!("moves/topskatr.txt"),
        _ => "",
    }
}

pub static ALL: &[&Game] = &[
    &TOPSKATR, &SKISUPRG, &STCC, &SEGAWSKI, &WAVERUNR, &OVERREV, &HOTD, &BEL, &SGT24H, &DYNABB97, &DOA, &INDY500,
    &FVIPERS, &SCHAMP, &VSTRIKER, &LASTBRNX, &SRALLYC, &VF2, &DAYTONA, &VCOP, &DESERT, &VCOP2, &SKYTARGT, &MANXTT,
    &MOTORAID, &GUNBLADE, &DYNAMCOP, &ZEROGUN, &PLTKIDS, &RCHASE2, &VON,
];

/// Games whose board model runs but which don't show a game yet. The CLI
/// can run them (`find`), but every list built from [`ALL`] (the player's
/// and the browser's game lists, `remodel games`, the posters and
/// bezels) leaves them out. A game moves to `ALL` when it plays.
pub static IN_PROGRESS: &[&Game] = &[];

/// The title (a supported game, not a variant of one) `id`.
pub fn title(id: &str) -> Option<&'static Game> {
    ALL.iter().chain(IN_PROGRESS).copied().find(|g| g.id == id)
}

/// The game `id`, if it is one a front end lists: a title ([`ALL`]) or a
/// variant of one, resolved.
pub fn playable(id: &str) -> Option<&'static Game> {
    ALL.iter().copied().find(|g| g.id == id).or_else(|| crate::variants::get(id).and_then(crate::variants::resolve))
}

/// Whether a run has shown that the set `id`'s arithmetic fault handler
/// returns or restarts the game when it divides by zero, so that it may be
/// entered (docs/hw/model2a.md, section 10). Every other set stops with
/// the fault: a handler that waits for ever would
/// look like a hang.
pub fn fault_handler_shown(id: &str) -> bool {
    matches!(id, "vf2" | "vf2o" | "vf2a" | "vf2b" | "fvipers" | "schamp" | "sfight" | "stcc" | "stcca" | "stccb")
}

/// The game `id`: a title, or a variant resolved into a full [`Game`] (its
/// parent's manifest with its swaps and overrides: [`crate::variants`]).
pub fn find(id: &str) -> Result<&'static Game, Error> {
    title(id)
        .or_else(|| crate::variants::get(id).and_then(crate::variants::resolve))
        .ok_or_else(|| Error::UnknownGame(id.to_string()))
}

#[cfg(test)]
mod ff_tests {
    use super::*;

    /// The Model 3 sets decoded are the racers whose drive boards were
    /// read, each version checked, and the fishing rod's three sets; the
    /// rest have none.
    #[test]
    fn model_3_force_feedback_is_for_the_racers_read() {
        use crate::FfProtocol::{self, Nibble};
        let mut got: Vec<_> = model3::SETS.iter().filter(|e| m3_force_feedback(e.id).is_some()).map(|e| e.id).collect();
        let mut want = [
            "srally2",
            "eca",
            "ecau",
            "ecaj",
            "ecap",
            "scud",
            "scuda",
            "scudj",
            "scudplus",
            "scudplusa",
            "daytona2",
            "dayto2pe",
            "lemans24",
            "dirtdvls",
            "harley",
            "harleya",
            "harleyb",
            "magtruck",
            "bass",
            "getbass",
            "bassdx",
            "swtrilgy",
            "swtrilgya",
            // Not a racer: its mounts' reaction, on the lamps port.
            "oceanhun",
            "oceanhuna",
        ];
        want.sort_unstable();
        got.sort_unstable();
        assert_eq!(got, want);
        for set in ["srally2", "eca", "ecau", "ecaj", "ecap"] {
            assert_eq!(m3_force_feedback(set), Some(FfProtocol::Rally2), "{set}");
        }
        assert_eq!(m3_force_feedback("daytona2"), Some(Nibble { side_full: 14, sided: true, from: 1 }));
        assert_eq!(m3_force_feedback("scudplus"), Some(Nibble { side_full: 7, sided: true, from: 1 }));
        assert_eq!(m3_force_feedback("lemans24"), Some(Nibble { side_full: 7, sided: false, from: 4 }));
        assert_eq!(m3_force_feedback("dirtdvls"), Some(FfProtocol::Kicks));
        for set in ["harley", "harleya", "harleyb", "magtruck"] {
            assert!(m3_force_feedback(set) == Some(FfProtocol::Ram) && !bumps::bumps(set).list.is_empty(), "{set}");
        }
        assert_eq!(m3_force_feedback("bass"), Some(FfProtocol::RodClutch));
        assert_eq!(m3_force_feedback("getbass"), Some(FfProtocol::RodBoard));
        assert_eq!(m3_force_feedback("bassdx"), Some(FfProtocol::RodBoard));
        assert_eq!(m3_force_feedback("oceanhun"), Some(FfProtocol::LampPulse { bit: 0x40 }));
        for set in ["swtrilgy", "swtrilgya"] {
            assert_eq!(m3_force_feedback(set), Some(FfProtocol::Lever), "{set}");
        }
        // (The prototype sends its lever's board nothing but 0x00.)
        for set in ["vf3a", "vs2", "dirtdvlsa", "srally2x", "srally2p", "srally2pa", "swtrilgyp", "nonesuch"] {
            assert_eq!(m3_force_feedback(set), None, "{set}");
        }
    }
}

/// The CRC-32 of the chip with SHA-1 `sha1`, if the table ([`chip_crcs`]) has it.
pub fn crc32_of(sha1: &str) -> Option<u32> {
    #[cfg(test)]
    if let Some(&(_, c)) = test_crcs().iter().find(|(s, _)| s == sha1) {
        return Some(c);
    }
    let t = chip_crcs::CHIP_CRCS;
    t.binary_search_by(|(s, _)| (*s).cmp(sha1)).ok().map(|i| t[i].1)
}

/// CRC-32s tests give for their made-up chips (the table has the shipped chips only).
#[cfg(test)]
pub(crate) fn test_crcs() -> std::sync::MutexGuard<'static, Vec<(String, u32)>> {
    static T: std::sync::Mutex<Vec<(String, u32)>> = std::sync::Mutex::new(Vec::new());
    T.lock().unwrap_or_else(|p| p.into_inner())
}

#[cfg(test)]
mod crc_tests {
    #[test]
    fn the_crc_table_is_sorted_and_has_no_repeats() {
        let t = super::chip_crcs::CHIP_CRCS;
        assert!(t.len() > 500);
        assert!(t.windows(2).all(|w| w[0].0 < w[1].0), "regenerate it with tools/gen-chip-crcs.py");
        assert!(t.iter().all(|(s, _)| s.len() == 40));
    }
}

#[cfg(test)]
mod view_tests {
    use super::*;
    use crate::controls::{InputRole, RoleKind};

    /// "Next view" is virtual, its views are buttons of the game with their
    /// numbers as roles, and its lamps are the signal table's.
    #[test]
    fn a_view_cycle_is_of_the_games_own_view_buttons() {
        let mut with = Vec::new();
        for g in ALL {
            let c = &g.controls;
            let Some(v) = &c.view_cycle else { continue };
            with.push(g.id);
            let role = |n: &str| c.role_of(n);
            let is = |kind| Some(InputRole { player: 1, kind });
            assert_eq!(c.button(v.button).map(|b| b.bit), Some(0), "{}", g.id);
            assert_eq!(role(v.button), is(RoleKind::NextView), "{}", g.id);
            assert!(v.views.len() > 1 && v.start < v.views.len(), "{}", g.id);
            for (i, name) in v.views.iter().enumerate() {
                assert!(c.button(name).is_some_and(|b| b.bit != 0), "{}: {name}", g.id);
                assert_eq!(role(name), is(RoleKind::View(i as u8 + 1)), "{}: {name}", g.id);
            }
            assert_eq!(v.lamps.len(), v.views.len(), "{}", g.id);
            let table = signals::parse(signals_text(&crate::scopes::GameKey::of(g))).unwrap();
            for l in table.lamps.iter().filter(|l| signals::OUTPUTS[l.which].starts_with("lamp.view")) {
                let n: usize = signals::OUTPUTS[l.which]["lamp.view".len()..].parse().unwrap();
                assert_eq!((l.reg, l.mask), (15, v.lamps[n - 1]), "{}", g.id);
            }
        }
        assert!(with.contains(&"daytona") && with.contains(&"desert"), "{with:?}");
    }
}

#[cfg(test)]
mod unknown_chip_tests {
    use super::*;

    /// A chip that is loaded for nothing (the unknown role) has its reason in
    /// a comment beside it: on its line, or above it (one comment may head
    /// several such chips in a row). Find out what the chip is, or write down
    /// what is known and why it has no role.
    #[test]
    fn every_unknown_chip_has_a_written_reason() {
        let unknown = "Role::Unknown";
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/games");
        let (mut explained_lines, mut bare) = (Vec::new(), Vec::new());
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            // mod.rs declares no chips, and holds this test.
            if path.extension().is_none_or(|e| e != "rs") || path.ends_with("mod.rs") {
                continue;
            }
            let mut reason = false;
            for (n, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                let line = line.trim();
                if line.starts_with("//") {
                    reason = true;
                } else if !line.contains(unknown) {
                    reason = false;
                } else if reason || line.contains("//") {
                    explained_lines.push(line.to_string());
                } else {
                    bare.push(format!("{}:{}: {line}", path.display(), n + 1));
                }
            }
        }
        assert!(bare.is_empty(), "say why beside each chip with no role:\n{}", bare.join("\n"));
        // A chip the lines above missed (declared some other way) fails too.
        for g in ALL {
            for f in g.files.iter().filter(|f| f.role == Role::Unknown) {
                let name = format!("\"{}\"", f.name);
                assert!(
                    explained_lines.iter().any(|l| l.contains(&name)),
                    "{}: {} has no written reason",
                    g.id,
                    f.name
                );
            }
        }
    }
}
