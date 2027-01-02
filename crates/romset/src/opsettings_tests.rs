use super::*;
use crate::games::opsettings::TABLES;
use crate::m3kept;

/// A made-up record of `t`'s first kind: blank but for its head, sealed.
fn blank(r: &Record) -> Vec<u8> {
    let mut image = vec![0; file_size(r.store)];
    for &(at, bytes) in r.head {
        image[at..at + bytes.len()].copy_from_slice(bytes);
    }
    r.seal(&mut image);
    image
}

/// The file record `r` of set `set` is kept in, holding `image`: the
/// image, or a Model 3 kept file with it and a blank backup memory.
fn stored(r: &Record, set: &str, image: &[u8]) -> Vec<u8> {
    let (eeprom, backup) = match r.store {
        SettingsStore::Model3Kept => (image.to_vec(), vec![0u8; m3kept::BACKUP_BYTES]),
        SettingsStore::Model3Backup => (vec![0xffu8; 128], image.to_vec()),
        _ => return image.to_vec(),
    };
    let clock = [0u8; 16];
    let sections: [(&str, &[u8]); 3] = [("eeprom", &eeprom), ("clock", &clock), ("backup", &backup)];
    m3kept::write("v9.9.9-test", set, &sections)
}

fn loaded(t: &'static Table) -> Loaded {
    let read =
        |name: &str| t.records.iter().find(|r| file_of(r.store, t.id) == name).map(|r| stored(r, t.id, &blank(r)));
    t.load(read).expect("a record just made")
}

#[test]
fn every_table_is_a_games_and_fits_its_record() {
    for t in TABLES {
        // Either board's set.
        let entry = crate::catalogue::find(t.id).expect(t.id);
        assert_eq!(entry.id, t.id);
        let model3 = entry.system == crate::catalogue::System::Model3;
        assert!(t.records.iter().all(|r| r.store.model3() == model3), "{}", t.id);
        let mut ids: Vec<&str> = t.settings.iter().map(|s| s.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), t.settings.len(), "{}: a row id twice", t.id);
        for s in t.settings {
            assert!(s.id.starts_with("cab-"), "{}: {}", t.id, s.id);
            let choices = s.choices();
            assert!(choices.len() > 1, "{}: {}", t.id, s.id);
            for r in t.records {
                for w in choices.iter().flat_map(|c| &c.1) {
                    assert!(w.at + r.shift < file_size(r.store), "{}: {}", t.id, s.id);
                    assert_eq!(w.v & !w.mask, 0, "{}: {}", t.id, s.id);
                }
            }
        }
    }
}

/// One "Free play" a game: where linked play patches it, that is the row.
#[test]
fn no_free_play_row_where_linked_play_patches_it() {
    for t in TABLES {
        let patched = crate::games::link_play(t.id).is_some_and(|p| p.free_play.is_some());
        let row = t.settings.iter().any(|s| s.id == "cab-free-play" || s.id == "cab-coins");
        assert!(!(patched && row), "{}", t.id);
    }
}

#[test]
fn a_change_writes_its_bytes_the_checksums_and_the_copy_and_nothing_else() {
    for t in TABLES {
        for s in t.settings {
            let mut records = loaded(t);
            for n in 0..s.choices().len() {
                records.set(s, n);
                assert_eq!(records.get(s), Some(n), "{}: {} choice {n}", t.id, s.id);
                for (i, (_, image)) in records.files().enumerate() {
                    assert_eq!(t.records[i].accepts(image), Ok(()), "{}: {}", t.id, s.id);
                }
            }
            // What a set may touch: the setting's bytes, the checksums, and those again in the copy.
            let before = loaded(t);
            let mut after = before.clone();
            after.set(s, s.choices().len() - 1);
            for (i, ((_, a), (_, b))) in before.files().zip(after.files()).enumerate() {
                let r = &t.records[i];
                let mut may: Vec<usize> = s.choices().iter().flat_map(|c| &c.1).map(|w| w.at + r.shift).collect();
                may.extend(r.checks.iter().flat_map(|c| [c.at, c.at + 1]));
                if let Some((from, len, to)) = r.copy {
                    let copied: Vec<usize> =
                        may.iter().filter(|&&o| o >= from && o < from + len).map(|&o| o - from + to).collect();
                    may.extend(copied);
                }
                let stray: Vec<usize> = (0..a.len()).filter(|&o| a[o] != b[o] && !may.contains(&o)).collect();
                assert!(stray.is_empty(), "{}: {} also changed {stray:x?}", t.id, s.id);
            }
        }
    }
}

#[test]
fn a_record_that_is_not_the_games_is_not_read() {
    let t = table("daytona").unwrap();
    let good = blank(&t.records[0]);
    assert!(t.load(|_| Some(good.clone())).is_some());
    assert!(t.load(|_| None).is_none());
    for at in [0, 8, 0x20] {
        let mut bad = good.clone();
        bad[at] ^= 1;
        assert!(t.load(|_| Some(bad.clone())).is_none(), "byte {at:#x}");
    }
}

#[test]
fn a_version_with_no_measured_layout_has_no_table() {
    assert!(table("daytonas").is_none());
    assert!(table("indy500d").is_none());
}

#[test]
fn every_row_offered_says_what_it_does() {
    for t in crate::games::opsettings::TABLES {
        for s in t.offered().filter(|s| s.id != "cab-free-play") {
            assert!(!crate::games::opsettings::says(t.id, s.id).is_empty(), "{} {}", t.id, s.id);
        }
    }
}

/// Desert's levels are shown easiest first: "Monkey", stored above Hardest,
/// plays easier than Easy. What each writes is what it always wrote.
#[test]
fn deserts_easiest_level_is_shown_first_and_writes_the_same() {
    let t = TABLES.iter().find(|t| t.id == "desert").unwrap();
    for s in t.offered().filter(|s| s.id.starts_with("cab-difficulty")) {
        let choices = s.choices();
        let shown: Vec<&str> = choices.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(shown, ["Monkey", "Easy", "Normal", "Hard", "Hardest"]);
        let stored: Vec<u8> = choices.iter().map(|c| c.1[0].v).collect();
        assert_eq!(stored, [4, 0, 1, 2, 3]);
    }
}

/// Difficulty does work in both, once the cabinet has been played
/// (docs/games/vf2.md): the row is offered and says so.
#[test]
fn vf2_and_fvipers_offer_difficulty_and_say_when_it_shows() {
    for id in ["vf2", "fvipers"] {
        let t = TABLES.iter().find(|t| t.id == id).unwrap();
        assert!(t.offered().any(|s| s.id == "cab-difficulty"), "{id}");
        assert!(crate::games::opsettings::says(id, "cab-difficulty").contains("played for a while"), "{id}");
    }
}

/// A Model 3 game's CRC of its EEPROM's words is the bytes' CRC taken in
/// swapped pairs: `scud`'s CRC-16/XMODEM and `srally2`'s CRC-16/GENIBUS,
/// whose check values over "123456789" the plain kind gives.
#[test]
fn the_model3_checks_are_the_ccitt_of_the_words() {
    let check =
        |sum, data: &[u8]| Check { sum, at: 0, from: 2, to: 2 + data.len(), pad: 0 }.compute(&[&[0, 0], data].concat());
    assert_eq!(check(Sum::Ccitt { init: 0, complement: false }, b"123456789"), 0x31c3, "XMODEM");
    assert_eq!(check(Sum::Ccitt { init: 0xffff, complement: true }, b"123456789"), 0xd64e, "GENIBUS");
    let swapped = b"21436587";
    assert_eq!(
        check(Sum::CcittWords { init: 0, complement: false }, swapped),
        check(Sum::Ccitt { init: 0, complement: false }, b"12345678")
    );
    assert_eq!(
        check(Sum::CcittWords { init: 0xffff, complement: true }, swapped),
        check(Sum::Ccitt { init: 0xffff, complement: true }, b"12345678")
    );
}

/// A Model 3 record is read out of its kept file and written back into it:
/// the EEPROM section and the backup memory's copy change, every other
/// byte of the file is as it was, and a file that is not a kept file of
/// this format, or holds no record the game takes, is not read.
#[test]
fn a_model3_record_lives_in_its_kept_file() {
    static RECORDS: &[Record] = &[crate::games::opsettings::scud_library(&[(0, b"3MESAG")])];
    let r = &RECORDS[0];
    let mut image = vec![0u8; 128];
    image[..6].copy_from_slice(b"3MESAG");
    image[0x20] = 3;
    r.seal(&mut image);
    let file = stored(r, "scud", &image);
    let mut l = Loaded::read(RECORDS, "scud", |name| (name == "scud.kept").then(|| file.clone())).unwrap();
    assert!(l.changed().is_empty());
    l.write(&[W { at: 0x20, mask: 0xff, v: 5 }]);
    let changed = l.changed();
    assert_eq!(changed.len(), 1);
    let (name, out) = &changed[0];
    assert_eq!(name, "scud.kept");
    let p = m3kept::parts(out, Some("scud")).unwrap();
    let e = p.get("eeprom").unwrap();
    assert_eq!((e[0x20], e[0x5a]), (5, 5), "the setting and its copy");
    r.accepts(e).unwrap();
    let backup = p.get("backup").unwrap();
    assert_eq!(&backup[0x1e020 + 4 * 0x10..0x1e020 + 4 * 0x10 + 4], &[5, e[0x21], 0, 0]);
    assert_eq!(backup.iter().filter(|&&b| b != 0).count(), e.iter().filter(|&&b| b != 0).count(), "the copy alone");
    assert_eq!(p.get("clock"), Some(&[0u8; 16][..]));
    // Damaged, another kind of file, or a record the game would not take.
    let mut bad = file.clone();
    bad[40] ^= 1;
    assert!(Loaded::read(RECORDS, "scud", |_| Some(bad.clone())).is_none());
    assert!(Loaded::read(RECORDS, "scud", |_| Some(image.clone())).is_none());
    let mut wrong = image.clone();
    wrong[0x20] = 4;
    assert!(Loaded::read(RECORDS, "scud", |_| Some(stored(r, "scud", &wrong))).is_none());
}

#[test]
fn a_model3_backup_record_is_its_kept_files_backup_memory_and_a_word_is_low_byte_first() {
    let t = crate::opsettings::table("vf3a").unwrap();
    let r = &t.records[0];
    assert_eq!(r.store, SettingsStore::Model3Backup);
    let file = stored(r, "vf3a", &blank(r));
    let mut l = Loaded::read(t.records, "vf3a", |name| (name == "vf3a.kept").then(|| file.clone())).unwrap();
    let energy = t.settings.iter().find(|s| s.id == "cab-energy").unwrap();
    let (label, writes) = energy.choices().into_iter().find(|c| c.0 == "300").unwrap();
    assert_eq!(label, "300");
    l.write(&writes);
    let (name, out) = l.changed().pop().unwrap();
    assert_eq!(name, "vf3a.kept");
    let p = m3kept::parts(&out, Some("vf3a")).unwrap();
    let backup = p.get("backup").unwrap();
    assert_eq!(&backup[0x1e008..0x1e00a], &300u16.to_le_bytes());
    assert_eq!(p.get("eeprom"), Some(&[0xffu8; 128][..]), "the EEPROM as it was");
    // A backup memory the game has not set up is not a record.
    let blank_file = stored(r, "vf3a", &vec![0; m3kept::BACKUP_BYTES]);
    assert!(Loaded::read(t.records, "vf3a", |_| Some(blank_file.clone())).is_none());
}
