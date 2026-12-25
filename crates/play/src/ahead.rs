//! Run-ahead's second machine while run-ahead is off or not ready yet: kept
//! once built, so turning it on again costs nothing to see, and built the
//! first time on a thread (loading the ROM set and making the machine take
//! longer than many redraws).

use model2::runahead::{RunAhead, Spare};
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Default)]
pub struct Ahead {
    /// Run-ahead as it was when turned off.
    parked: Option<RunAhead>,
    /// A second machine being built (None from it: it could not be).
    building: Option<Receiver<Option<Spare>>>,
    /// Frames ahead and smooth motion, while run-ahead waits for the build.
    wanted: Option<(u32, bool)>,
}

impl Ahead {
    /// Run-ahead turned off: keep `ra`'s machine for next time.
    pub fn park(&mut self, ra: Option<RunAhead>) {
        self.parked = ra.or(self.parked.take());
        self.wanted = None;
    }

    /// Run-ahead of `frames` for `real`: now if its machine is kept, else
    /// None, and it is built; [`Ahead::ready`] has it later.
    pub fn resume(
        &mut self,
        real: &mut model2::Machine,
        frames: u32,
        smooth: bool,
        game: &'static romset::Game,
        rom: &Path,
    ) -> Option<RunAhead> {
        if let Some(mut ra) = self.parked.take() {
            self.wanted = None;
            ra.resume(real, frames);
            return Some(ra);
        }
        self.wanted = Some((frames, smooth));
        if self.building.is_none() {
            self.building = build(game, rom);
        }
        None
    }

    /// The run-ahead that was waited for, once its machine is built, and
    /// whether it has smooth motion. One built for a setting since turned
    /// off is kept.
    pub fn ready(&mut self, real: &mut model2::Machine) -> Option<(RunAhead, bool)> {
        let spare = match self.building.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Ok(spare) => spare,
            Err(TryRecvError::Disconnected) => None,
        };
        self.building = None;
        let wanted = self.wanted.take();
        let ra = RunAhead::from_spare(spare?, real, wanted.map_or(1, |w| w.0));
        match wanted {
            Some((_, smooth)) => Some((ra, smooth)),
            None => {
                self.parked = Some(ra);
                None
            }
        }
    }
}

fn spare(game: &'static romset::Game, rom: &Path) -> Option<Spare> {
    match romset::RomSet::load(game, rom, false) {
        Ok(roms) => Some(Spare::new(&roms)),
        Err(e) => {
            eprintln!("run-ahead: {e}");
            None
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn build(game: &'static romset::Game, rom: &Path) -> Option<Receiver<Option<Spare>>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let rom = rom.to_path_buf();
    let thread = std::thread::Builder::new().name("run-ahead".into());
    match thread.spawn(move || drop(tx.send(spare(game, &rom)))) {
        Ok(_) => Some(rx),
        Err(e) => {
            eprintln!("run-ahead: {e}");
            None
        }
    }
}

/// No threads: built here and now.
#[cfg(target_arch = "wasm32")]
fn build(game: &'static romset::Game, rom: &Path) -> Option<Receiver<Option<Spare>>> {
    let (tx, rx) = std::sync::mpsc::channel();
    drop(tx.send(spare(game, rom)));
    Some(rx)
}
