use super::*;
use crate::games::opsettings::TABLES;

/// A made-up record of `t`'s first kind: blank but for its head, sealed.
fn blank(r: &Record) -> Vec<u8> {
    let mut image = vec![0; file_size(r.store)];
    for &(at, bytes) in r.head {
        image[at..at + bytes.len()].copy_from_slice(bytes);
    }
    r.seal(&mut image);
    image
}

fn loaded(t: &'static Table) -> Loaded {
    t.load(|name| t.records.iter().find(|r| file(r.store) == name).map(blank)).expect("a record just made")
}

#[test]
fn every_table_is_a_games_and_fits_its_record() {
    for t in TABLES {
        let game = crate::games::find(t.id).expect(t.id);
        assert_eq!(game.id, t.id);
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
        let row = t.settings.iter().any(|s| s.id == "cab-free-play");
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
