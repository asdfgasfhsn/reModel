//! A set checked against its list of chips as it opens (`Set::open_with`):
//! zips written to a folder under `out/scratch/`, laid out as a split, a
//! merged and a non-merged set are, and with a chip missing, of another
//! CRC or size, or the parent's zip missing. Then every set of the
//! launcher's table that has its zips in `rom/` against its own list.

use super::{find, ListedChip, Set};
use std::path::{Path, PathBuf};

/// A zip of stored members, as bytes.
fn zip_bytes(members: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut dir) = (Vec::new(), Vec::new());
    for (name, data) in members {
        let (at, crc, len) = (out.len() as u32, png::crc32(data), data.len() as u32);
        let mut common = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0]; // version, flags, stored, time, date
        common.extend(crc.to_le_bytes());
        common.extend(len.to_le_bytes());
        common.extend(len.to_le_bytes());
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0, 0]); // extra
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(*data);
        dir.extend(b"PK\x01\x02");
        dir.extend([20, 0]); // made by
        dir.extend(&common);
        dir.extend([0; 10]); // comment, disk, attributes
        dir.extend(at.to_le_bytes());
        dir.extend(name.as_bytes());
    }
    let (at, len, n) = (out.len() as u32, dir.len() as u32, members.len() as u16);
    out.extend(&dir);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend(len.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

/// A zip's members: names and contents.
type Members<'a> = &'a [(&'a str, &'a [u8])];

/// An empty folder `out/scratch/m3-rom-check/<case>/` with these zips in
/// it (`model3/` for the parent's, as a ROM folder can have it).
fn folder(case: &str, zips: &[(&str, Members)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/m3-rom-check").join(case);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("model3")).unwrap();
    for (set, members) in zips {
        let at = if *set == "dad" { dir.join("model3") } else { dir.clone() };
        std::fs::write(at.join(format!("{set}.zip")), zip_bytes(members)).unwrap();
    }
    dir
}

const KID17: &[u8] = &[0xa7; 8];
const DAD17: &[u8] = &[0x17; 8];
const DAD18: &[u8] = &[0x18; 8];

/// `kid`'s list: its own program chip, and its parent `dad`'s next one.
fn kid_files() -> Vec<ListedChip> {
    vec![
        ListedChip { name: "k.17", size: 8, crc: png::crc32(KID17), from: "kid" },
        ListedChip { name: "p.18", size: 8, crc: png::crc32(DAD18), from: "dad" },
    ]
}

fn open(dir: &Path) -> Result<Set, String> {
    let files: &'static [ListedChip] = Box::leak(kid_files().into_boxed_slice());
    Set::open_with(dir, "kid", &["dad".into()], Some(files))
}

/// The chips the loader then finds in sockets 17 and 18.
fn program(set: &Set) -> [(String, Vec<u8>); 2] {
    [17, 18].map(|s| set.chip(s, None).map(|c| (c.name, c.data)).unwrap())
}

#[test]
fn a_split_a_merged_and_a_non_merged_set_open_with_their_own_chips() {
    let want = [("k.17".to_string(), KID17.to_vec()), ("p.18".to_string(), DAD18.to_vec())];
    // Split: the kid's own chip in its zip, the rest in the parent's.
    let split = folder("split", &[("kid", &[("k.17", KID17)]), ("dad", &[("p.17", DAD17), ("p.18", DAD18)])]);
    let set = open(&split).unwrap();
    assert_eq!((program(&set), set.warnings.len()), (want.clone(), 0));
    // Merged: no zip of its own, its chip in the parent's beside the
    // parent's own for the same socket (under a folder of its name).
    let merged = folder("merged", &[("dad", &[("p.17", DAD17), ("p.18", DAD18), ("kid/k.17", KID17)])]);
    let set = open(&merged).unwrap();
    assert_eq!((program(&set), set.warnings.len()), (want.clone(), 0));
    assert!(set.chips().is_empty(), "no zip of its own");
    // Non-merged: every chip in its own zip, whatever it is called there,
    // and no parent's zip.
    let whole = folder("whole", &[("kid", &[("k.17", KID17), ("dad18.bin", DAD18)])]);
    let set = open(&whole).unwrap();
    assert_eq!((program(&set), set.warnings.len()), (want, 0));
    for d in [split, merged, whole] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

/// Other dumps of the sets keep a version's chips under another of its title's
/// names (`family`): `vf3d`'s program in a `vf3.zip`, with no `vf3d.zip`
/// or `vf3a.zip`, is found there; with its program in no zip of the
/// title, the error names `vf3d.zip` to add (and no longer `vf3a.zip`,
/// whose chip was found in `vf3.zip`).
#[test]
fn a_versions_chips_under_another_name_of_its_title_are_found() {
    let files: &'static [ListedChip] = Box::leak(
        vec![
            ListedChip { name: "d.17", size: 8, crc: png::crc32(KID17), from: "vf3d" },
            ListedChip { name: "p.18", size: 8, crc: png::crc32(DAD18), from: "vf3a" },
        ]
        .into_boxed_slice(),
    );
    let dir = folder("family", &[("vf3", &[("d.17", KID17), ("p.18", DAD18)])]);
    let set = Set::open_with(&dir, "vf3d", &["vf3a".into()], Some(files)).unwrap();
    let want = [("d.17".to_string(), KID17.to_vec()), ("p.18".to_string(), DAD18.to_vec())];
    assert_eq!((program(&set), set.warnings.len()), (want, 0));
    let none = folder("family-none", &[("vf3", &[("p.18", DAD18)])]);
    let (d, sub) = (none.display(), none.join("model3"));
    assert_eq!(
        Set::open_with(&none, "vf3d", &["vf3a".into()], Some(files)).err().unwrap(),
        format!("vf3d: no vf3d.zip or vf3d.7z in {d} or {} (1 of its chips is in no other zip)", sub.display())
    );
    for d in [dir, none] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

/// A 7z of `members` (one solid block), as bytes.
fn sevenz_bytes(members: Members) -> Vec<u8> {
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
    use std::io::Cursor;
    let mut w = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    let entries = members.iter().map(|(n, _)| ArchiveEntry::new_file(n)).collect();
    let readers = members.iter().map(|(_, b)| SourceReader::new(Cursor::new(b.to_vec()))).collect();
    w.push_archive_entries(entries, readers).unwrap();
    w.finish().unwrap().into_inner()
}

/// A set and its parent as 7z archives are found and opened as their zips are, by the
/// search a Model 2 set's goes through (`romset::archive::find`): the set's own in the
/// ROM folder, its parent's in `model3/`; a zip beside a 7z of the same set is the one
/// read, as for a Model 2 set.
#[test]
fn a_set_and_its_parent_in_7z_archives_open_as_zips_do() {
    let dir = folder("sevenz", &[]);
    std::fs::write(dir.join("kid.7z"), sevenz_bytes(&[("k.17", KID17)])).unwrap();
    std::fs::write(dir.join("model3/dad.7z"), sevenz_bytes(&[("p.17", DAD17), ("p.18", DAD18)])).unwrap();
    assert_eq!(find(&dir, "kid"), Some(dir.join("kid.7z")));
    assert_eq!(find(&dir, "dad"), Some(dir.join("model3/dad.7z")));
    let set = open(&dir).unwrap();
    let want = [("k.17".to_string(), KID17.to_vec()), ("p.18".to_string(), DAD18.to_vec())];
    assert_eq!((program(&set), set.warnings.len()), (want, 0));
    assert!(set.sources_text("Kid", &["dad".into()]).contains("from kid.7z, dad.7z"));
    // A zip beside it is preferred.
    std::fs::write(dir.join("kid.zip"), zip_bytes(&[("k.17", KID17)])).unwrap();
    assert_eq!(find(&dir, "kid"), Some(dir.join("kid.zip")));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_missing_parent_zip_is_named_to_add() {
    let dir = folder("no-parent", &[("kid", &[("k.17", KID17)])]);
    let (d, sub) = (dir.display(), dir.join("model3"));
    assert_eq!(
        open(&dir).err().unwrap(),
        format!(
            "kid: 1 of its chips is dad's, and there is no dad.zip or dad.7z in {d} or {}: add dad.zip",
            sub.display()
        )
    );
    // Neither zip: its own is named first.
    let empty = folder("neither", &[]);
    let (e, sub) = (empty.display(), empty.join("model3"));
    let sub = sub.display();
    assert_eq!(
        open(&empty).err().unwrap(),
        format!(
            "kid: no kid.zip or kid.7z in {e} or {sub} (1 of its chips is in no other zip); \
             1 of its chips is dad's, and there is no dad.zip or dad.7z in {e} or {sub}: add dad.zip"
        )
    );
    for d in [dir, empty] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn a_missing_chip_is_named_with_its_size_and_crc() {
    let dir = folder("no-chip", &[("kid", &[("k.17", KID17)]), ("dad", &[("p.17", DAD17)])]);
    assert_eq!(
        open(&dir).err().unwrap(),
        format!("kid: 1 chip in none of kid.zip, dad.zip: p.18 (0x8 bytes, crc32 {:08x})", png::crc32(DAD18))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// A chip of the right size and another CRC is used with a warning, as a
/// Model 2 chip of another SHA-1 is; one of another size is an error.
#[test]
fn another_crc_is_a_warning_and_another_size_an_error() {
    let other = [0x55; 8];
    let dir = folder("bad-crc", &[("kid", &[("k.17", &other)]), ("dad", &[("p.18", DAD18)])]);
    let set = open(&dir).unwrap();
    assert_eq!(
        set.warnings,
        [format!(
            "kid: kid.zip's k.17 has crc32 {:08x}, not the listed {:08x}, and no zip of the set has that; using it anyway",
            png::crc32(&other),
            png::crc32(KID17)
        )]
    );
    assert_eq!(set.chip(17, None).unwrap().data, other);
    let long = [0xa7; 16];
    let big = folder("bad-size", &[("kid", &[("K.17", &long)]), ("dad", &[("p.18", DAD18)])]);
    assert_eq!(
        open(&big).err().unwrap(),
        format!("kid: kid.zip's K.17 is 0x10 bytes, where chip k.17 is 0x8 (crc32 {:08x})", png::crc32(KID17))
    );
    for d in [dir, big] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

/// Every set of the launcher's table whose zips are in `rom/` has every
/// chip of its list there, each with the listed CRC (by the zips' lists:
/// nothing is inflated). Skipped without `rom/`.
#[test]
fn every_listed_set_in_rom_passes_its_list() {
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let (mut checked, mut others, mut unlisted) = (0, 0, Vec::new());
    for e in romset::games::model3::SETS {
        if std::iter::once(e.id).chain(e.borrows.iter().copied()).any(|s| find(&rom, s).is_none()) {
            continue;
        }
        let Some(files) = romset::games::model3::files(e.id) else {
            unlisted.push(e.id);
            continue;
        };
        let borrows: Vec<String> = e.borrows.iter().map(|b| b.to_string()).collect();
        let set = match Set::open_with(&rom, e.id, &borrows, Some(files)) {
            Ok(set) => set,
            // A collection may name another version's zip as this set (a `scud.zip` that
            // holds `scuda`): then that version has all of its chips there.
            Err(err) => {
                let held = romset::games::model3::SETS.iter().find(|v| {
                    let others: Vec<String> = v.borrows.iter().map(|b| b.to_string()).collect();
                    let list = romset::games::model3::files(v.id);
                    v.id != e.id
                        && v.parent.unwrap_or(v.id) == e.parent.unwrap_or(e.id)
                        && list.is_some_and(|l| Set::open_with(&rom, v.id, &others, Some(l)).is_ok())
                });
                let held = held.unwrap_or_else(|| panic!("{err}"));
                eprintln!("{}.zip holds {}", e.id, held.id);
                others += 1;
                continue;
            }
        };
        // Only a chip thought a bad dump, or a known other dump of one, is
        // warned of (`SUSPECT`, `OTHER_DUMPS`: `magtruck.zip` with the older
        // dumps of its two program chips).
        let suspect = romset::games::model3::SUSPECT.iter().filter(|s| s.0 == e.id).count();
        let other = romset::games::model3::OTHER_DUMPS.iter().filter(|d| d.0 == e.id).count();
        assert!(set.warnings.len() <= suspect + other, "{:?}", set.warnings);
        assert!(
            set.warnings.iter().all(|w| w.contains("thought a bad one") || w.contains("a known other dump")),
            "{:?}",
            set.warnings
        );
        checked += 1;
    }
    assert!(unlisted.is_empty(), "sets with zips and no list (`make m3-manifest`): {unlisted:?}");
    if checked + others == 0 {
        eprintln!("skipped: no Model 3 sets in {}", rom.display());
    }
}
