//! The deluxe `manxtt` cabinet's second sound board: it hears the sound
//! link, plays in a race, and is part of the machine's saved state. The
//! twin cabinet (`manxttc`) has none. Each test skips a set whose ROMs are
//! not in `rom/`.

use model2::audio::Live;
use romset::RomSet;
use std::path::Path;

fn load(id: &str) -> Option<RomSet> {
    std::env::set_var("REMODEL_ROM_CACHE", "off");
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let set = RomSet::load(romset::games::find(id).expect("the manifest"), &rom, false).ok();
    if set.is_none() {
        eprintln!("skipped: no {id} in rom/");
    }
    set
}

/// A coin, START, then the throttle held.
const RACE: &str = "coin1@1100-1104,start@1300-1304,throttle=0xe0@1800-99999";

struct Run {
    machine: model2::Machine,
    script: model2::input::InputScript,
    seen: u64,
}

impl Run {
    fn new(roms: &RomSet) -> Self {
        let mut machine = model2::Machine::new(roms);
        machine.enable_jit(model2::jit::Config::default()).expect("the JIT");
        let script = model2::input::InputScript::parse(RACE, &roms.game.controls).expect("the script");
        Run { machine, script, seen: 0 }
    }

    /// Run to frame `to`, `live` hearing the link; returns the sound made.
    fn to(&mut self, to: u64, live: &mut Live) -> Vec<i16> {
        let mut pcm = Vec::new();
        while self.machine.frames < to {
            self.machine.run_slice(u64::MAX).expect("the game runs");
            live.run(&mut self.machine.bus, &mut pcm);
            if self.machine.frames != self.seen {
                self.seen = self.machine.frames;
                self.script.apply(self.seen, &mut self.machine.bus);
            }
        }
        pcm
    }
}

#[test]
fn the_deluxe_cabinet_has_a_second_board_and_the_twin_has_none() {
    let Some(deluxe) = load("manxtt") else { return };
    assert_eq!(Live::new(&deluxe).second_key_ons(), Some(0));
    let Some(twin) = load("manxttc") else { return };
    assert_eq!(Live::new(&twin).second_key_ons(), None);
}

/// Racing, the second board plays; a state saved then resumes to the same
/// sound; and a state saved without the board (an older version's) loads,
/// the board starting from power-on.
#[test]
fn it_plays_in_a_race_and_is_saved_with_the_machine() {
    let Some(roms) = load("manxtt") else { return };
    let mut run = Run::new(&roms);
    let mut live = Live::new(&roms);
    run.to(2600, &mut live);
    let before = live.second_key_ons().expect("a second board");
    assert!(before > 10, "{before} notes by frame 2600");

    let saved = model2::save_session(&mut run.machine, Some(&live));
    let heard = run.to(2900, &mut live);
    let mut again = Run::new(&roms);
    let mut resumed = Live::new(&roms);
    model2::load_session(&mut again.machine, Some(&mut resumed), &saved).expect("its own state loads");
    again.seen = again.machine.frames;
    assert!(again.to(2900, &mut resumed) == heard, "the resumed run sounds different");

    let mut single = load("manxtt").expect("loaded above");
    let i = single.game.files.iter().position(|f| f.name == "epr-18742.7").expect("the chip");
    single.chips[i].clear();
    let mut old = Live::new(&single);
    assert_eq!(old.second_key_ons(), None);
    let mut run = Run::new(&single);
    run.to(2600, &mut old);
    let saved = model2::save_session(&mut run.machine, Some(&old));
    model2::load_session(&mut again.machine, Some(&mut resumed), &saved).expect("an old state loads");
    again.seen = again.machine.frames;
    assert_eq!(resumed.samples(), old.samples());
    // What it now holds: the old state, then a board as at power-on.
    let power_on = state::to_bytes(&Live::new(&roms)).split_off(state::to_bytes(&Live::new(&single)).len());
    assert!(state::to_bytes(&resumed) == [state::to_bytes(&old), power_on].concat(), "not from power-on");
    let before = resumed.second_key_ons().expect("still a second board");
    again.to(2900, &mut resumed);
    assert!(resumed.second_key_ons().unwrap() > before, "silent after an old state");
}
