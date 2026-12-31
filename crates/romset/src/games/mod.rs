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

/// Whether the light-gun game `id` draws its guns' crosshairs itself (by
/// running them: `bel` and `gunblade` do; `vcop`, `vcop2` and `hotd` show
/// none).
pub fn draws_own_sight(id: &str) -> bool {
    matches!(id, "bel" | "gunblade")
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
