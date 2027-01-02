use super::*;

/// A Model 2 set's entry.
fn m2(id: &str) -> Entry {
    Entry::model2(romset::games::find(id).unwrap())
}

/// A made-up `daytona` data folder: the record at its defaults, a resume
/// state, a save slot.
fn folder(name: &str) -> PathBuf {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch").join(name);
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(data.join("daytona/saves")).unwrap();
    let table = opsettings::table("daytona").unwrap();
    let mut image = vec![0; 128];
    image[..6].copy_from_slice(b"SEGA\x40\x82");
    table.records[0].seal(&mut image);
    std::fs::write(data.join("daytona/io-settings.bin"), image).unwrap();
    for f in ["resume.save", "slot1.save"] {
        std::fs::write(data.join("daytona/saves").join(f), b"x").unwrap();
    }
    data
}

fn choice(c: &Cabinet, id: &str) -> usize {
    c.rows().unwrap().iter().find(|r| r.0.id == id).unwrap().1
}

#[test]
fn a_change_waits_for_the_restart_then_drops_the_place_to_continue_from() {
    let data = folder("cabset-wait");
    let mut c = Cabinet::default();
    c.open(&data, &m2("daytona"));
    assert!(c.place && !c.waits());
    let before = std::fs::read(data.join("daytona/io-settings.bin")).unwrap();
    c.keep("cab-difficulty", 3);
    assert_eq!((choice(&c, "cab-difficulty"), c.waits()), (3, true));
    assert_eq!(std::fs::read(data.join("daytona/io-settings.bin")).unwrap(), before);
    c.write().unwrap();
    assert!(!c.waits() && !c.place);
    assert_eq!(std::fs::read(data.join("daytona/io-settings.bin")).unwrap()[0x20], 3);
    assert!(!data.join("daytona/saves/resume.save").exists());
    assert!(data.join("daytona/saves/slot1.save").exists());
    std::fs::remove_dir_all(data).unwrap();
}

#[test]
fn choosing_what_the_record_has_keeps_nothing_and_no_record_shows_no_row() {
    let data = folder("cabset-same");
    let mut c = Cabinet::default();
    c.open(&data, &m2("daytona"));
    c.keep("cab-difficulty", 3);
    // (The made-up record is at choice 0.)
    c.keep("cab-difficulty", 0);
    assert!(!c.waits());
    // (`vf2` has a table and, here, no file: it writes its own at first run.)
    c.open(&data, &m2("vf2"));
    assert_eq!(c.rows().map(|r| r.len()), Some(0));
    c.open(&data, &m2("daytonas"));
    assert!(c.rows().is_none());
    std::fs::remove_dir_all(data).unwrap();
}

#[test]
fn the_file_from_before_the_first_change_is_kept_and_never_written_again() {
    let data = folder("cabset-before");
    let file = data.join("daytona/io-settings.bin");
    let copy = data.join("daytona/io-settings.bin.before-cabinet");
    let original = std::fs::read(&file).unwrap();
    let mut c = Cabinet::default();
    c.open(&data, &m2("daytona"));
    for choice in [3, 2] {
        c.set_now("cab-difficulty", choice).unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), original);
    }
    assert_eq!(std::fs::read(&file).unwrap()[0x20], 2);
    assert!(!data.join("daytona/io-settings.bin.new").exists());
    std::fs::remove_dir_all(data).unwrap();
}

#[test]
fn a_game_that_saves_only_from_its_test_menu_shows_the_record_it_starts_from() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/cabset-seed");
    let _ = std::fs::remove_dir_all(&data);
    let mut c = Cabinet::default();
    // (`desert` writes its own at boot: nothing to show before that.)
    c.open(&data, &m2("desert"));
    assert_eq!(c.rows().map(|r| r.len()), Some(0));
    c.open(&data, &m2("daytona"));
    let rows = c.rows().unwrap();
    assert!(!rows.is_empty(), "no rows without a file");
    // (Nothing is written by looking.)
    assert!(!data.exists());
    let (setting, at) = rows[0];
    let other = usize::from(at == 0);
    c.set_now(setting.id, other).unwrap();
    let file = data.join("daytona/io-settings.bin");
    let copy = data.join("daytona/io-settings.bin.before-cabinet");
    assert_eq!(std::fs::read(&copy).unwrap(), seed("daytona", "io-settings.bin").unwrap());
    opsettings::table("daytona").unwrap().records[0].accepts(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(choice(&c, setting.id), other);
    std::fs::remove_dir_all(data).unwrap();
}

/// Restart the game now: what waits is handed to the restart, which writes
/// it into the files and into the records the board holds as it starts
/// again (both boards' power cycle), and nothing waits after.
#[test]
fn a_restart_takes_what_waits_into_the_files_and_the_boards_records() {
    let data = folder("cabset-restart");
    let mut c = Cabinet::default();
    c.open(&data, &m2("daytona"));
    c.keep("cab-difficulty", 2);
    let held = std::fs::read(data.join("daytona/io-settings.bin")).unwrap();
    let p = c.take().unwrap();
    assert!(!c.waits() && c.take().is_none());
    assert!(p.write().unwrap());
    assert_eq!(std::fs::read(data.join("daytona/io-settings.bin")).unwrap()[0x20], 2);
    assert!(!data.join("daytona/saves/resume.save").exists());
    let changed = p.apply_to(|name| (name == "io-settings.bin").then(|| held.clone()));
    assert_eq!(changed.len(), 1);
    assert_eq!((changed[0].0.as_str(), changed[0].1[0x20]), ("io-settings.bin", 2));
    std::fs::remove_dir_all(data).unwrap();
}
