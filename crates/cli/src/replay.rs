//! `remodel replay FILE`: run a recording (docs/replay.md) from power-on or its
//! start state, headless, with the recorded input bytes as each frame starts,
//! loading the states it loaded mid-session, applying the player events that
//! change the machine (cheats; the rest are carried and ignored, see
//! `model2::recording::PlayerEvent`), checking every state hash on the way and
//! the one at the end.

use crate::recording_cmd::read;
use std::path::Path;
use std::process::ExitCode;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::FAILURE
}

/// Where a replay stands against the hashes it holds.
struct Checks<'a> {
    rec: &'a model2::recording::Recording,
    next: usize,
    /// One past the last hash of the part being run.
    end: usize,
    checked: u64,
    /// The last frame whose hash matched (0 before any).
    good: u64,
}

impl Checks<'_> {
    /// Compare the hash recorded for the frame the machine is at (as it
    /// starts, before its inputs are applied); Some(what went wrong).
    fn at(&mut self, m: &mut model2::Machine) -> Option<String> {
        while let Some(&(f, want)) = self.rec.hashes[..self.end].get(self.next).filter(|h| h.0 <= m.frames) {
            self.next += 1;
            if f < m.frames {
                continue;
            }
            let got = m.bus.state_hash();
            if got != want {
                return Some(format!(
                    "frame {f}: expected {want:016x}, got {got:016x}; last good frame {}, so it went wrong in frames {}..{f}",
                    self.good, self.good
                ));
            }
            self.good = f;
            self.checked += 1;
        }
        None
    }
}

/// The cheats a replay holds: the events' `cheat NAME=on|off` lines applied
/// in order as the machine reaches their frame (after the frame's hash, before
/// its first instruction: where the player's `apply_holds` runs).
struct Cheats<'a> {
    defs: Vec<romset::pokes::Poke>,
    on: Vec<String>,
    events: &'a [model2::recording::Event],
    next: usize,
    /// Events applied that change the machine, and ones carried and ignored.
    applied: u64,
    ignored: u64,
}

impl<'a> Cheats<'a> {
    /// A part begins: the machine has no cheats until its events say.
    fn part(&mut self, m: &mut model2::Machine, events: &'a [model2::recording::Event]) {
        self.on.clear();
        m.bus.holds = model2::recording::cheat_holds(&self.defs, &[]);
        self.events = events;
        self.next = 0;
    }

    /// Apply the events due at the machine's frame, then the holds.
    fn at(&mut self, m: &mut model2::Machine) {
        use model2::recording::PlayerEvent;
        let mut changed = false;
        while let Some(e) = self.events.get(self.next).filter(|e| e.frame <= m.frames) {
            self.next += 1;
            match e.parsed() {
                Ok(PlayerEvent::Cheat { name, on }) => {
                    self.applied += 1;
                    changed = true;
                    self.on.retain(|n| *n != name);
                    if on {
                        self.on.push(name);
                    }
                }
                _ => self.ignored += 1,
            }
        }
        if changed {
            m.bus.holds = model2::recording::cheat_holds(&self.defs, &self.on);
        }
        m.bus.apply_holds();
    }
}

pub fn run(o: &crate::Opts) -> ExitCode {
    let [_, file] = o.args.as_slice() else {
        eprintln!("usage: remodel replay FILE [--rom DIR] [--jit]");
        return ExitCode::FAILURE;
    };
    let path = Path::new(file);
    let rec = match read(path) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    if rec.is_model3() {
        return crate::m3_replay::run(&rec, path, &o.rom_dir, crate::JIT.get().is_some());
    }
    let game = match romset::games::find(&rec.game) {
        Ok(g) => g,
        Err(e) => return fail(format!("{file}: {e}")),
    };
    if game.controls.guns.iter().any(|g| !matches!(g.source, romset::GunSource::Analog { .. })) {
        return fail(format!(
            "{}: its gun aim is not in the input bytes, so its recordings are not supported yet",
            game.id
        ));
    }
    if let Err(e) = rec.check_timing() {
        return fail(format!("{file}: {e}"));
    }
    let roms = match romset::RomSet::load(game, &o.rom_dir, false) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let mut m = crate::machine(&roms);
    if crate::GEO_MODE.get().is_none() {
        // The native geometrizer: the same hashes, much faster.
        m.bus.geo.set_mode(model2::geo::GeoMode::Native);
    }
    match rec.eeprom_file() {
        Some(name) => {
            let p = path.parent().unwrap_or(Path::new("")).join(name);
            match std::fs::read(&p) {
                Ok(b) => m.bus.eeprom.load(&b),
                Err(e) => return fail(format!("{}: {e}", p.display())),
            }
            println!("eeprom        {} (kept with the recording)", p.display());
        }
        None => println!("eeprom        factory"),
    }
    let end = rec.end.clone().unwrap_or_default();
    let steps = end.steps;
    let dir = path.parent().unwrap_or(Path::new(""));
    // A state the recording keeps, loaded into the machine; its frame and hash
    // must be the ones the recorder saw (else the file or this build's loading
    // is not the recorder's).
    let load_state = |m: &mut model2::Machine, file: &str, frame: u64, want: u64| -> Result<(), String> {
        let p = dir.join(file);
        let data =
            std::fs::read(&p).map_err(|e| format!("{}: {e} (a recording's states stay beside it)", p.display()))?;
        model2::load_session_parts(m, &data).map_err(|e| format!("{}: {e}", p.display()))?;
        let got = m.bus.state_hash();
        if m.frames != frame || got != want {
            return Err(format!(
                "{}: loaded at frame {} with hash {got:016x}; the recording has frame {frame}, {want:016x}",
                p.display(),
                m.frames
            ));
        }
        Ok(())
    };
    let segments = rec.segments();
    let from = match (rec.start_state().is_some(), rec.loads.len()) {
        (false, 0) => String::new(),
        (st, n) => format!(
            " ({}{})",
            if st { "from a saved state" } else { "from power-on" },
            if n > 0 { format!(", {n} states loaded") } else { String::new() }
        ),
    };
    println!(
        "replay        {} from {file}: {}{from}",
        game.id,
        match steps {
            Some(n) => format!("{n} instructions"),
            None => format!("{} frames", rec.frames_run()),
        }
    );
    let started = std::time::Instant::now();
    let mut checks = Checks { rec: &rec, next: 0, end: 0, checked: 0, good: 0 };
    let mut cheats =
        Cheats { defs: romset::pokes::cheats(game), on: Vec::new(), events: &[], next: 0, applied: 0, ignored: 0 };
    let mut diverged = None;
    'parts: for (k, seg) in segments.iter().enumerate() {
        // Where this part begins: power-on, the start state, or a load.
        let state = match seg.load {
            Some(l) => Some((rec.loads[l].file.clone(), rec.loads[l].frame, rec.loads[l].hash)),
            None => rec.start_state().map(|s| (s.file, s.frame, s.hash)),
        };
        if let Some((f, frame, hash)) = state {
            if let Err(e) = load_state(&mut m, &f, frame, hash) {
                return fail(e);
            }
            checks.checked += 1;
        }
        (checks.next, checks.end, checks.good) = (seg.hashes.start, seg.hashes.end, seg.frame);
        let inputs = &rec.inputs[seg.inputs.clone()];
        cheats.part(&mut m, &rec.events[seg.events.clone()]);
        let (mut cursor, mut last_frame) = (0, m.frames);
        let apply = |m: &mut model2::Machine, cursor: &mut usize| {
            let (i, a) = model2::recording::inputs_in(inputs, cursor, m.frames, &game.controls);
            m.bus.inputs = i;
            m.bus.analog = a;
        };
        let last = k + 1 == segments.len();
        diverged = checks.at(&mut m);
        apply(&mut m, &mut cursor);
        cheats.at(&mut m);
        while diverged.is_none() {
            let done = match steps {
                Some(n) if last => m.cpu.icount >= n,
                _ => m.frames >= seg.until,
            };
            if done {
                continue 'parts;
            }
            let budget = steps.filter(|_| last).map_or(u64::MAX / 2, |n| n - m.cpu.icount);
            if let Err(stop) = m.run_slice(budget) {
                return fail(format!("the machine stopped at frame {}: {stop:?}", m.frames));
            }
            if m.frames != last_frame {
                last_frame = m.frames;
                diverged = checks.at(&mut m);
                apply(&mut m, &mut cursor);
                cheats.at(&mut m);
            }
        }
        break;
    }
    let secs = started.elapsed().as_secs_f64();
    let final_hash = m.bus.state_hash();
    if diverged.is_none() {
        if let Some(want) = end.hash {
            if want == final_hash {
                checks.checked += 1;
            } else {
                diverged = Some(format!(
                    "end, frame {}: expected {want:016x}, got {final_hash:016x}; last good frame {}, so it went wrong in frames {}..{}",
                    m.frames, checks.good, checks.good, m.frames
                ));
            }
        }
    }
    println!("frames        {}", m.frames);
    println!("state hash    {final_hash:016x}");
    println!("host time     {secs:.2}s ({:.2}x real time)", m.frames as f64 / 57.5 / secs.max(1e-9));
    println!("hashes        {} checked", checks.checked);
    if cheats.applied + cheats.ignored > 0 {
        println!(
            "events        {} applied (cheats), {} carried and ignored (menu, settings, window, saves)",
            cheats.applied, cheats.ignored
        );
    }
    match diverged {
        Some(d) => {
            println!("result        diverged: {d}");
            ExitCode::FAILURE
        }
        None if checks.checked == 0 => {
            println!("result        ok (the recording holds no hash to check)");
            ExitCode::SUCCESS
        }
        None => {
            println!("result        ok");
            ExitCode::SUCCESS
        }
    }
}
