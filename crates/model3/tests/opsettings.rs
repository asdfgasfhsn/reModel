//! The Model 3 cabinet settings tables against the records the games save
//! themselves (`make m3-operator-settings-test`; needs the ROMs; a few
//! minutes): each set is booted as a new cabinet (a linked racer set to
//! stand alone in its test menu first, as the player does) until it has
//! written its settings; the table must read every row from the kept file
//! and write records the game's own check takes. Then the game is booted
//! from changed kept files: the first row at another choice, and every
//! choice of each coin page row (coins, credits, coin chutes). It must take
//! each record (it would put its defaults back over one it refused), and the
//! row still read the choice. Nothing is written to disk: the kept files are
//! made and read in memory. The sets run on a few threads at once.

use std::path::Path;
use std::sync::Mutex;

use model3::rom::{Roms, Set};
use model3::Machine;
use romset::opsettings::{Setting, Table};

/// Frames a new cabinet runs before its settings are read: past its own
/// first save (and the stand-alone script, for the linked racers).
const FRAMES: u64 = 1200;

/// Sets booted at once.
const THREADS: usize = 6;

/// The coin page's rows: every choice of each is booted.
const COIN_ROWS: &[&str] = &["cab-coins", "cab-credits", "cab-credits-vs", "cab-chutes"];

/// The set's chips from the ROM folder; None without its zips.
fn roms(rom: &Path, id: &str) -> Option<Roms> {
    let entry = romset::catalogue::model3(id).expect("a Model 3 set");
    let borrows: Vec<String> = entry.borrows.iter().map(|b| b.to_string()).collect();
    let set = Set::open(rom, id, &borrows).ok()?;
    Some(Roms::load(&set).expect("its chips"))
}

/// A machine of `id` with its JIT and its controls at rest.
fn machine(roms: &Roms, id: &str) -> Machine {
    let mut m = Machine::new(roms.clone());
    m.set_jit(true, false).expect("the JIT");
    model3::controls::at_rest(&mut m.bus.inputs, &model3::controls::of(id));
    m
}

/// One table's checks: what failed, or None without the set's zips.
fn check(rom: &Path, t: &'static Table) -> Option<Vec<String>> {
    let roms = roms(rom, t.id)?;
    let mut failed = vec![];
    let mut m = machine(&roms, t.id);
    let (script, until) = model3::kept::alone(t.id).unwrap_or_default();
    m.work(&script, until.max(FRAMES)).expect("the game runs");
    let kept = m.bus.kept(t.id);
    drop(m);
    let Some(records) = t.load(|_| Some(kept.clone())) else {
        let p = romset::m3kept::parts(&kept, None).unwrap();
        let section = match t.records[0].store {
            romset::SettingsStore::Model3Backup => romset::m3kept::BACKUP,
            _ => romset::m3kept::EEPROM,
        };
        let why = t.records[0].accepts(p.get(section).unwrap_or_default());
        return Some(vec![format!("{}: its record is not read ({why:?})", t.id)]);
    };
    for s in t.offered() {
        if records.get(s).is_none() {
            failed.push(format!("{}: {} holds none of its choices", t.id, s.id));
        }
        for n in 0..s.choices().len() {
            let mut changed = records.clone();
            changed.set(s, n);
            if changed.get(s) != Some(n) || changed.files().any(|(_, image)| t.records[0].accepts(image).is_err()) {
                failed.push(format!("{}: {} choice {n} does not write a record the game takes", t.id, s.id));
            }
        }
    }
    // The first row at another choice, and every choice of the coin rows.
    let first = t.offered().next().expect("a row");
    let mut boots: Vec<(&Setting, usize)> =
        vec![(first, (records.get(first).unwrap_or(0) + 1) % first.choices().len())];
    for s in t.offered().filter(|s| COIN_ROWS.contains(&s.id)) {
        boots.extend((0..s.choices().len()).filter(|&n| records.get(s) != Some(n)).map(|n| (s, n)));
    }
    let started = boots.len();
    for (s, want) in boots {
        let mut changed = records.clone();
        changed.set(s, want);
        let (_, file) = changed.changed().pop().expect("a change");
        let mut again = machine(&roms, t.id);
        again.bus.remember(&file, t.id).expect("the kept file");
        again.work(&Vec::new(), FRAMES).expect("the game runs");
        let after = again.bus.kept(t.id);
        match t.load(|_| Some(after.clone())) {
            Some(r) if r.get(s) == Some(want) => {}
            Some(r) => failed.push(format!("{}: {} is {:?} after a start, not {want}", t.id, s.id, r.get(s))),
            None => failed.push(format!("{}: {} {want}: the game left no record it takes", t.id, s.id)),
        }
    }
    println!("{}: {} rows read, started from {started} changed records", t.id, t.offered().count());
    Some(failed)
}

#[test]
#[ignore = "boots every Model 3 table's set: make m3-operator-settings-test"]
fn every_model3_table_reads_its_games_record_and_the_game_takes_a_change() {
    model3::save::set_made_by("v9.9.9-test");
    std::env::set_var("REMODEL_ROM_CACHE", "off");
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let only = std::env::var("SETS").ok().filter(|s| !s.is_empty());
    let tables: Vec<&'static Table> = romset::games::opsettings::TABLES
        .iter()
        .copied()
        .filter(|t| romset::catalogue::model3(t.id).is_some())
        // (`SETS="harleyb vf3d"`: those alone.)
        .filter(|t| only.as_ref().is_none_or(|o| o.split_whitespace().any(|s| s == t.id)))
        .collect();
    let next = Mutex::new(tables.into_iter());
    let failed = Mutex::new(Vec::new());
    let ran = Mutex::new(0);
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| loop {
                let Some(t) = next.lock().unwrap().next() else { return };
                match check(&rom, t) {
                    Some(f) => {
                        *ran.lock().unwrap() += 1;
                        failed.lock().unwrap().extend(f);
                    }
                    None => eprintln!("skipped: no {} in rom/", t.id),
                }
            });
        }
    });
    assert!(*ran.lock().unwrap() > 0, "no Model 3 table's set in rom/");
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
