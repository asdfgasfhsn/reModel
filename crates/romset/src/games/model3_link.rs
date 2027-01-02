//! The Model 3 sets' link play (`LinkPlay`, docs/model3-link.md): the network
//! board's blocks as the `scud` library and version C's (the `lemans24`
//! library's) lay them out in its shared memory, and how a player who leaves
//! shows. Found by running two machines
//! (`remodel m3-link-run`) and reading the games' code; the offsets are the
//! block's, from the shared memory's `0x100`.
//!
//! The role (master or slave) and the car number are the game's own
//! settings, kept in the cabinet's kept file ([`SettingsStore::Model3Kept`]),
//! where [`set_role`] sets them: the entry's record is empty and its role
//! bytes unused. The order of the received blocks is the board's, not a
//! game's (`model3::netboard::layout_of`).

use crate::opsettings::{Loaded, Record, Setting};
use crate::{LinkPlay, LinkSettings, MasterLeaves, RecordCrc, SettingsStore};

/// The linked-play data of Model 3 set `id`, if it has been looked at. A
/// clone takes its parent's: `scuda`, `scudplus`, `scudplusa`, `dayto2pe`,
/// `harleya`, `harleyb`, `spikeofe` and the `dirtdvls` sets each link with their own
/// chips, over the network too, from cabinets set with their parents' bytes
/// ([`set_role`]; docs/model3-link.md, "Clones", "Version C's roles"). `srally2x` has none: its test menu has no
/// LINK TYPE, and two of it linked pass the board's check but each races
/// alone (docs/games/srally2.md, "Link play"). Nor has `scudj`: its GAME
/// ASSIGNMENTS has no LINK ID, CABINET TYPE or CAR NUMBER, and with `scud`'s
/// role bytes set it never starts the board, waiting on a page of its
/// settings.
pub fn link_play(id: &str) -> Option<&'static LinkPlay> {
    match id {
        "scud" | "scuda" | "scudplus" | "scudplusa" => Some(&SCUD),
        "daytona2" | "dayto2pe" => Some(&DAYTONA2),
        "srally2" => Some(&SRALLY2),
        "harley" | "harleya" | "harleyb" => Some(&HARLEY),
        "spikeout" | "spikeofe" => Some(&SPIKEOUT),
        "lemans24" => Some(&LEMANS24),
        "dirtdvls" | "dirtdvlsa" | "dirtdvlsg" | "dirtdvlsj" => Some(&DIRTDVLS),
        "skichamp" => Some(&SKICHAMP),
        _ => None,
    }
}

/// A Model 3 cabinet's settings: its kept file, as it is.
const KEPT: LinkSettings = LinkSettings {
    store: SettingsStore::Model3Kept,
    record: &[],
    fill: 0,
    size: 0,
    crc: RecordCrc::ccitt(0, 0, 0, 0, false),
    role_mask: 0,
};

/// An entry of the `scud` library's board: a block of `block` bytes at the
/// shared memory's `0x100`, the others' from the next block on, a leaver
/// mirrored but for `ghost_keep`. The ranges kept are all outside the bytes
/// a game checksums, so the copy's checksum (the survivor's) stays good.
const fn board(
    max_nodes: usize,
    block: usize,
    pos_off: Option<usize>,
    ghost_keep: &'static [(usize, usize)],
) -> LinkPlay {
    LinkPlay {
        max_nodes,
        settings: KEPT,
        role_off: 0,
        roles: &[],
        car_off: None,
        tx: 0x100,
        rx: 0x100 + block,
        block,
        id_base: 1,
        state_off: None,
        pos_off,
        ghost_keep,
        ghost_sum: None,
        free_play: None,
        node_bytes: None,
        master_leaves: MasterLeaves::Unknown,
    }
}

/// An entry of version C's board (the `lemans24` library's, docs/model3-link.md
/// section 2.7): a block of `block` bytes (the game's own size, its board word
/// `0x204`) at the shared memory's `0x100`, which is also the first received
/// block (the node's own: `tx` = `rx`, the board's layout 0), 4 nodes (the
/// games' menus and their status's count). A leaver keeps `ghost_keep`.
const fn version_c(block: usize, ghost_keep: &'static [(usize, usize)]) -> LinkPlay {
    LinkPlay { rx: 0x100, ..board(4, block, None, ghost_keep) }
}

/// `lemans24` (docs/games/lemans24.md): blocks of `0xCC0`, its record
/// `0xB20` bytes: the car's position three floats at `0x4C`, the node's number
/// at `0x28`, its CABINET NUMBER at `0x860` (which picks the marker over its
/// car on the others' screens). A leaver is its last block, whole: its car
/// parked where it left (docs/model3-link.md, "Version C's roles").
static LEMANS24: LinkPlay = LinkPlay { pos_off: Some(0x4c), ..version_c(0xcc0, &[(0, 0xcc0)]) };

/// `dirtdvls` and its clones (docs/games/dirtdvls.md): blocks of `0xE00`, its
/// record `0xDA0` bytes with a frame count at `0x20` and a 16-bit sum at
/// `0xD9C`. A leaver is its last block, whole (docs/model3-link.md, "Version
/// C's roles").
static DIRTDVLS: LinkPlay = version_c(0xe00, &[(0, 0xe00)]);

/// `scud` (docs/games/scud.md, "Link play"): blocks of `0x400` (the board's
/// word `0x404`). The node's 60-byte record from `0x04` with its checksum at
/// `0x40` (the sum of the 15 words before it), the frame stamp at `0x38`; the
/// player's car from `0x44` to `0x108` (`0xC4` bytes, the game's car object:
/// its index at `0x48`, its position three floats at `0x60`, its speed a float
/// at `0x78`); then a pair of half-words per car from `0x124`. A leaver keeps
/// its car (parked where it left).
///
/// With the master gone the others race on, and select and race again
/// (docs/model3-link.md, step 5).
static SCUD: LinkPlay =
    LinkPlay { master_leaves: MasterLeaves::RaceOn, ..board(8, 0x400, Some(0x60), &[(0x44, 0x108)]) };

/// `daytona2` (docs/games/daytona2.md, "Link play"): blocks of `0x350`. The
/// node's record from `0x04` to `0x64` with its checksum at `0x3C` (the sum of
/// the record's other 23 words), the frame stamp at `0x38`; the player's car
/// from `0x64` (two floats of its position at `0x6C`, its speed a float at
/// `0x7C`), then an entry of `0x18` bytes per computer car from `0xD4`. A
/// leaver keeps its car (`0x64`-`0xD3`).
///
/// With the master gone a slave's race never ends: its lap count stops and
/// its clock runs on (docs/model3-link.md, step 5).
static DAYTONA2: LinkPlay =
    LinkPlay { master_leaves: MasterLeaves::RaceStalls, ..board(8, 0x350, None, &[(0x64, 0xd4)]) };

/// `srally2` (docs/games/srally2.md, "Link play"): blocks of `0x800`, of which a
/// race of two uses `0x1C0`: the node's index at `0x00` and `0x04`, a count
/// of its frames at `0x14`; its car from `0xC8` (its position three floats,
/// its distance along the stage a float at `0x11C`). A leaver keeps its
/// index and its car.
static SRALLY2: LinkPlay = board(4, 0x800, Some(0xc8), &[(0x00, 0x08), (0xc8, 0x1c0)]);

/// `harley` (docs/games/harley.md, "Link play"): blocks of `0x800`. The node's
/// number at `0x04`, the master's own fields at `0x10`-`0x1F`, the frame stamp
/// at `0x24`; the rider and the bike from about `0x180` to the end (in
/// doubles from `0x210`, not read further). A leaver keeps its number and
/// that.
static HARLEY: LinkPlay = board(4, 0x800, None, &[(0x04, 0x08), (0x180, 0x800)]);

/// `skichamp` (docs/games/skichamp.md, "Link play"): blocks of `0x400` (the
/// board's word `0x404`, as `scud`'s), up to 4 cabinets (its CABINET ID
/// NUMBER, 1-4). The node's number at `0x04` (1, 2), the master's own
/// fields at `0x18`-`0x58`, the skier from about `0xE8`. A leaver keeps its
/// number and that (*unconfirmed* where the skier's part starts).
static SKICHAMP: LinkPlay = board(4, 0x400, None, &[(0x04, 0x08), (0xe8, 0x400)]);

/// `spikeout` (docs/games/spikeout.md, "Link play"): blocks of `0xC00`, four
/// frames' entries of `0x200` from `0x100` (each with its frame stamp at
/// `+0xDC`), nearly the same on both nodes; each node's own words at `+0x08`
/// and `+0x0C` of each entry and at `0x900`. A leaver keeps those.
static SPIKEOUT: LinkPlay =
    board(4, 0xc00, None, &[(0x108, 0x110), (0x308, 0x310), (0x508, 0x510), (0x708, 0x710), (0x900, 0x904)]);

/// How a set keeps its cabinet's link role in its settings EEPROM, found
/// by diffing the kept files its test menu makes and reading its settings
/// code (docs/model3-link.md, "Step 6: results"); the player sets a link
/// session's cabinets with it, `m3-link-run --roles` a run's. The record itself (its
/// checks, its copy, the backup memory's copy) is the cabinet settings'
/// (`super::opsettings::SCUD_LIBRARY`, `RALLY2_LIBRARY`), read and
/// written by their one reader and writer (`crate::opsettings`), offsets
/// into the EEPROM as the kept file has it (16-bit words, the low byte
/// first).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Roles {
    /// The `scud` library's: `link` the LINK ID byte (`master`, `slave`),
    /// `car` the car or cabinet number's (less one), `on`, if any, a byte
    /// set to 1 for linking (harley's COMMUNICATION).
    Scud { link: usize, master: u8, slave: u8, car: Option<usize>, on: Option<usize> },
    /// `srally2`'s: LINK TYPE in bits 6-8 of the word at `0x18` (the node
    /// plus 1: MASTER (CAR 1), SLAVE (CAR 2) ..).
    Rally,
    /// The `lemans24` library's: COMMUNICATION MODE at `0x18` (0 MASTER, 1
    /// SLAVE, 2 SATELLITE, 3 NO LINK) and the cabinet's number less one at
    /// `number` (`lemans24`'s CABINET NUMBER, `dirtdvls`' MACHINE ID).
    Lemans { number: usize },
}

impl Roles {
    /// The record the role is in, whatever the game's id.
    fn records(self) -> &'static [crate::opsettings::Record] {
        match self {
            Roles::Scud { .. } => super::opsettings::SCUD_LIBRARY,
            Roles::Rally => super::opsettings::RALLY2_LIBRARY,
            Roles::Lemans { .. } => super::opsettings::LEMANS_LIBRARY,
        }
    }

    /// The bytes that make a cabinet node `node` (0 the master).
    fn writes(self, node: usize) -> Vec<crate::opsettings::W> {
        let w = |at, mask, v| crate::opsettings::W { at, mask, v };
        match self {
            Roles::Scud { link, master, slave, car, on } => {
                let mut out = vec![w(link, 0xff, if node == 0 { master } else { slave })];
                out.extend(car.map(|at| w(at, 0xff, node as u8)));
                out.extend(on.map(|at| w(at, 0xff, 1)));
                out
            }
            Roles::Rally => {
                let v = node + 1;
                vec![w(0x18, 0xc0, ((v & 3) << 6) as u8), w(0x19, 0x01, (v >> 2) as u8)]
            }
            Roles::Lemans { number } => vec![w(0x18, 0xff, u8::from(node != 0)), w(number, 0xff, node as u8)],
        }
    }
}

/// `set`'s roles, if known: the clones' are their parents' (each run linked,
/// docs/model3-link.md, "Clones").
fn roles_of(set: &str) -> Option<Roles> {
    Some(match set {
        "scud" | "scuda" | "scudplus" | "scudplusa" | "daytona2" | "dayto2pe" => {
            Roles::Scud { link: 0x1f, master: 1, slave: 2, car: Some(0x1e), on: None }
        }
        "spikeout" | "spikeofe" => Roles::Scud { link: 0x1f, master: 1, slave: 2, car: None, on: None },
        "harley" | "harleya" | "harleyb" => {
            Roles::Scud { link: 0x23, master: 0, slave: 1, car: Some(0x22), on: Some(0x20) }
        }
        // `harley`'s NETWORK ASSIGNMENTS, four bytes on: COMMUNICATION
        // 0x24, PRIVILEGE MODE 0x27, CABINET ID NUMBER less one 0x26 (each
        // changed in its test menu and the kept file read, 2026-12-30).
        "skichamp" => Roles::Scud { link: 0x27, master: 0, slave: 1, car: Some(0x26), on: Some(0x24) },
        // Not `srally2x`: its test menu has no LINK TYPE, and the role's
        // bits make one alone wait on the network for ever
        // (docs/games/srally2.md, "Link play").
        "srally2" => Roles::Rally,
        // CABINET NUMBER (RAM 0x1241, its test menu's row though no page
        // was seen showing it: 1-4, 4 SATELITE) goes into the record each
        // frame and picks the others' marker (`1P`..`4P`).
        "lemans24" => Roles::Lemans { number: 0x32 },
        "dirtdvls" | "dirtdvlsa" | "dirtdvlsg" | "dirtdvlsj" => Roles::Lemans { number: 0x2f },
        _ => return None,
    })
}

/// The kept file `kept` of a cabinet of `set` made node `node` of a link
/// session (0 the master), its other sections as they were: None if its
/// settings are not the set's (never written, another layout, or failing
/// the game's own check).
pub fn set_role(set: &str, kept: &[u8], node: usize) -> Option<Vec<u8>> {
    let roles = roles_of(set)?;
    let mut record = crate::opsettings::Loaded::read(roles.records(), set, |_| Some(kept.to_vec()))?;
    record.write(&roles.writes(node));
    Some(record.changed().pop().map_or_else(|| kept.to_vec(), |f| f.1))
}

/// Whether `set`'s cabinets' roles are known how to set ([`set_role`]).
pub fn has_roles(set: &str) -> bool {
    roles_of(set).is_some()
}

/// The Coins row of a set that links (`cab-coins`, the COIN/CREDIT SETTING
/// list) and which of its choices is #27, FREE PLAY.
fn free_play_row(set: &str) -> Option<(&'static [Record], &'static Setting, usize)> {
    link_play(set).filter(|_| has_roles(set))?;
    let (records, row) = match crate::opsettings::table(set) {
        Some(t) => (t.records, t.offered().find(|s| s.id == "cab-coins")?),
        // `dirtdvls`' sets have no table yet; their coin setting is
        // `lemans24`'s bytes (docs/games/dirtdvls.md).
        None => (roles_of(set)?.records(), &super::opsettings::LEMANS_COINS),
    };
    let free = row.choices().iter().position(|(label, _)| label.ends_with("Free play"))?;
    Some((records, row, free))
}

/// Whether linked cabinets of `set` can be put on free play ([`set_free_play`]).
pub fn has_free_play(set: &str) -> bool {
    free_play_row(set).is_some()
}

/// The kept file `kept` of a linked cabinet of `set` put on the game's own
/// FREE PLAY coin setting (`on`), as its test menu sets it; or, not `on`,
/// taken off it: a file an earlier session left on free play gets the coin
/// setting of `own` (the player's own cabinet) back, any other is left as it
/// is, so a session's choice never outlives it (as
/// [`LinkPlay::free_play_set`] for a Model 2 game). None if the settings are
/// not the set's, or `own`'s were wanted and are not.
pub fn set_free_play(set: &str, kept: &[u8], on: bool, own: Option<&[u8]>) -> Option<Vec<u8>> {
    let (records, row, free) = free_play_row(set)?;
    let mut record = Loaded::read(records, set, |_| Some(kept.to_vec()))?;
    if on {
        record.set(row, free);
    } else if record.get(row) == Some(free) {
        let own = Loaded::read(records, set, |_| own.map(<[u8]>::to_vec))?;
        record.write(&own.held(&row.choices()[free].1));
    }
    Some(record.changed().pop().map_or_else(|| kept.to_vec(), |f| f.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A kept file of `set` whose EEPROM is `e` (sealed as `records`'
    /// first says) and whose backup memory is blank.
    fn kept_with(set: &str, records: &'static [crate::opsettings::Record], mut e: Vec<u8>) -> Vec<u8> {
        records[0].seal(&mut e);
        let backup = vec![0u8; 0x20000];
        let sections: [(&str, &[u8]); 2] = [("eeprom", &e), ("backup", &backup)];
        crate::m3kept::write("v9.9.9-test", set, &sections)
    }

    /// The role goes into the record through the cabinet settings' writer
    /// (docs/model3-link.md, "Step 6: results"): both copies, the check
    /// the game makes, and the backup memory's copy.
    #[test]
    fn the_role_is_set_in_the_games_own_record() {
        let mut e = vec![0u8; 128];
        e[..6].copy_from_slice(b"3MESAG");
        let file = kept_with("scud", super::super::opsettings::SCUD_LIBRARY, e);
        let out = set_role("scud", &file, 1).unwrap();
        let p = crate::m3kept::parts(&out, Some("scud")).unwrap();
        let e = p.get("eeprom").unwrap();
        assert_eq!((e[0x1e], e[0x1f], e[0x58], e[0x59]), (1, 2, 1, 2), "SLAVE, CAR NUMBER 2, both copies");
        super::super::opsettings::SCUD_LIBRARY[0].accepts(e).unwrap();
        let backup = p.get("backup").unwrap();
        assert_eq!(&backup[0x1e020 + 4 * 15..0x1e020 + 4 * 16], &[e[0x1e], e[0x1f], 0, 0]);
        // Master again: the same file as the master's made straight.
        let back = set_role("scud", &out, 0).unwrap();
        assert_eq!(crate::m3kept::parts(&back, None).unwrap().get("eeprom").unwrap()[0x1f], 1);
        let mut e = vec![0u8; 128];
        e[..6].copy_from_slice(b"3MESAG");
        let file = kept_with("srally2", super::super::opsettings::RALLY2_LIBRARY, e);
        let out = set_role("srally2", &file, 2).unwrap();
        let e = crate::m3kept::parts(&out, None).unwrap().get("eeprom").unwrap().to_vec();
        assert_eq!(u16::from_le_bytes([e[0x18], e[0x19]]) >> 6 & 7, 3, "SLAVE (CAR 3)");
        let out = set_role("srally2", &out, 3).unwrap();
        let e = crate::m3kept::parts(&out, None).unwrap().get("eeprom").unwrap().to_vec();
        assert_eq!(u16::from_le_bytes([e[0x18], e[0x19]]) >> 6 & 7, 4, "SLAVE (CAR 4), bit 8");
        super::super::opsettings::RALLY2_LIBRARY[0].accepts(&e).unwrap();
        // Never written, or failing its check: not the game's settings.
        let blank = crate::m3kept::write("v9.9.9-test", "scud", &[("eeprom", &[0xff; 128])]);
        assert!(set_role("scud", &blank, 0).is_none());
        assert!(set_role("vf3a", &file, 0).is_none(), "no roles known");
    }

    /// Version C's role and cabinet number (docs/model3-link.md, "Version C's
    /// roles"): COMMUNICATION MODE and the number, sealed with the record's
    /// CRC, the other bytes as they were.
    #[test]
    fn version_c_roles_are_the_mode_and_the_number() {
        for (set, number) in [("lemans24", 0x32), ("dirtdvls", 0x2f), ("dirtdvlsj", 0x2f)] {
            let mut e = vec![0u8; 128];
            e[..6].copy_from_slice(b"3MESAG");
            e[0x18] = 3;
            e[0x50] = 0x77;
            let file = kept_with(set, super::super::opsettings::LEMANS_LIBRARY, e);
            for node in 0..4 {
                let out = set_role(set, &file, node).unwrap();
                let e = crate::m3kept::parts(&out, Some(set)).unwrap().get("eeprom").unwrap().to_vec();
                assert_eq!((e[0x18], e[number], e[0x50]), (u8::from(node != 0), node as u8, 0x77), "{set} {node}");
                super::super::opsettings::LEMANS_LIBRARY[0].accepts(&e).unwrap();
            }
            assert!(has_roles(set) && link_play(set).is_some(), "{set}");
        }
        assert!(!has_roles("von2") && link_play("von2").is_none(), "von2 not looked at");
    }

    /// Every set whose cabinets the player links can be put on free play, and
    /// taken off it again: the player's own coin setting comes back, a
    /// setting that is not free play is left alone, and the role stays.
    #[test]
    fn linked_cabinets_go_on_free_play_and_come_off_it() {
        let linked: Vec<&str> =
            super::super::model3::SETS.iter().map(|e| e.id).filter(|id| link_play(id).is_some()).collect();
        assert!(linked.len() >= 16, "{linked:?}");
        for set in linked {
            assert!(has_free_play(set), "{set}: no Coins row");
            let (records, row, free) = free_play_row(set).unwrap();
            let mut e = vec![0u8; 128];
            for (at, id) in records[0].head {
                e[*at..at + id.len()].copy_from_slice(id);
            }
            let blank = kept_with(set, records, e);
            let load = |file: &[u8]| Loaded::read(records, set, |_| Some(file.to_vec())).expect(set);
            let at = |file: &[u8]| load(file).get(row);
            let with = |n: usize| {
                let mut r = load(&blank);
                r.set(row, n);
                r.changed().pop().map_or_else(|| blank.clone(), |f| f.1)
            };
            let own = with(5);
            assert_eq!(at(&own), Some(5), "{set}");
            let node = set_role(set, &own, 1).unwrap();
            let on = set_free_play(set, &node, true, None).unwrap();
            assert_eq!(at(&on), Some(free), "{set}");
            assert_eq!(set_role(set, &on, 1).unwrap(), on, "{set}: the role is as it was");
            assert_eq!(set_free_play(set, &on, false, Some(&own)).unwrap(), node, "{set}: as before");
            assert!(set_free_play(set, &on, false, None).is_none(), "{set}: nothing to put back");
            let other = with(2);
            assert_eq!(set_free_play(set, &other, false, None).unwrap(), other, "{set}: not on it");
        }
        for set in ["vf3a", "srally2x", "scudj"] {
            assert!(!has_free_play(set), "{set}: does not link");
        }
    }

    /// Every entry's blocks fit the board's shared memory for its most nodes
    /// (the node's own and one per node received), and what a leaver keeps
    /// is in its block.
    #[test]
    fn the_blocks_fit_the_shared_memory() {
        for id in ["scud", "daytona2", "srally2", "harley", "spikeout", "lemans24", "dirtdvls", "skichamp"] {
            let p = link_play(id).unwrap();
            let version_c = matches!(id, "lemans24" | "dirtdvls");
            assert_eq!((p.tx, p.rx), (0x100, if version_c { 0x100 } else { 0x100 + p.block }), "{id}");
            assert!(p.rx + p.block * p.max_nodes <= 0x1_0000, "{id}");
            assert!(p.ghost_keep.iter().all(|&(a, b)| a < b && b <= p.block), "{id}");
            assert_eq!(p.settings.store, SettingsStore::Model3Kept, "{id}");
        }
        assert!(link_play("von2").is_none() && link_play("vf3a").is_none());
    }

    /// `srally2x` does not link: its program has no race of two (and the
    /// role `srally2`'s cabinets take leaves one alone waiting on the
    /// network for ever).
    #[test]
    fn srally2x_does_not_link() {
        assert!(link_play("srally2").is_some());
        assert!(link_play("srally2x").is_none());
    }

    /// Nor does `scudj`: no link setting in its menu.
    #[test]
    fn scudj_does_not_link() {
        assert!(link_play("scuda").is_some() && has_roles("scuda"));
        assert!(link_play("scudj").is_none() && !has_roles("scudj"));
    }
}
