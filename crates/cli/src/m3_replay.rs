//! `remodel replay FILE` for a recording of a Model 3 set (docs/replay.md,
//! "Model 3 sets"): from its start state, no window or sound, the recorded
//! switches and dials put in before each frame, the states it loaded loaded
//! and the cheats it turned on held, every state hash in it checked.

use model2::recording::{model3_inputs_in, PlayerEvent, Recording};
use model3::{rom, save, Machine};
use std::path::Path;
use std::process::ExitCode;

/// Frames run, hashes checked, and where it went wrong if it did.
struct Ran {
    frames: u64,
    hash: u64,
    checked: u64,
    diverged: Option<String>,
}

fn replay(rec: &Recording, path: &Path, rom_dir: &Path, jit: bool) -> Result<Ran, String> {
    let entry = romset::catalogue::model3(&rec.game).ok_or_else(|| format!("no Model 3 set {}", rec.game))?;
    let borrows: Vec<String> = entry.borrows.iter().map(|b| b.to_string()).collect();
    let mut m = Machine::new(rom::Roms::load(&rom::Set::open(rom_dir, entry.id, &borrows)?)?);
    m.set_jit(jit, std::env::var_os("REMODEL_PPC_JIT_BG").is_some())?;
    m.bus.pci13.latch = true;
    let defs = romset::pokes::m3_cheats(entry.id);
    let dir = path.parent().unwrap_or(Path::new(""));
    let wrong = |frame: u64, want: u64, got: u64, good: u64| {
        format!(
            "frame {frame}: expected {want:016x}, got {got:016x}; last good frame {good}, so it went wrong in frames {good}..{frame}"
        )
    };
    let (mut ran, mut checked) = (0, 0);
    for seg in rec.segments() {
        let (file, frame, hash) = match seg.load {
            Some(l) => (rec.loads[l].file.clone(), rec.loads[l].frame, rec.loads[l].hash),
            None => rec.start_state().map(|s| (s.file, s.frame, s.hash)).ok_or("it has no start state")?,
        };
        let file = dir.join(file);
        let bytes = std::fs::read(&file)
            .map_err(|e| format!("{}: {e} (a recording's states stay beside it)", file.display()))?;
        let saved =
            save::decode(&bytes, &save::Identity::of(entry.id, &m)).map_err(|e| format!("{}: {e}", file.display()))?;
        m.load_state(&saved.machine).map_err(|e| format!("{}: {e}", file.display()))?;
        if (m.frames, m.hash()) != (frame, hash) {
            return Err(format!(
                "{}: loaded at frame {} with hash {:016x}; the recording has frame {frame}, {hash:016x}",
                file.display(),
                m.frames,
                m.hash()
            ));
        }
        checked += 1;
        let (inputs, hashes, events) =
            (&rec.inputs[seg.inputs.clone()], &rec.hashes[seg.hashes.clone()], &rec.events[seg.events.clone()]);
        let (mut cursor, mut next_hash, mut next_event, mut good) = (0, 0, 0, frame);
        let mut on: Vec<String> = Vec::new();
        m.bus.holds = romset::pokes::holds(&defs, &on);
        loop {
            while let Some(&(f, want)) = hashes.get(next_hash).filter(|h| h.0 <= m.frames) {
                next_hash += 1;
                let got = m.hash();
                if f == m.frames && got != want {
                    return Ok(Ran { frames: ran, hash: got, checked, diverged: Some(wrong(f, want, got, good)) });
                }
                good = f;
                checked += 1;
            }
            if m.frames >= seg.until {
                break;
            }
            while let Some(e) = events.get(next_event).filter(|e| e.frame <= m.frames) {
                next_event += 1;
                if let Ok(PlayerEvent::Cheat { name, on: yes }) = e.parsed() {
                    on.retain(|n| *n != name);
                    on.extend(yes.then_some(name));
                    m.bus.holds = romset::pokes::holds(&defs, &on);
                }
            }
            if let Some(at) = model3_inputs_in(inputs, &mut cursor, m.frames) {
                let i = &mut m.bus.inputs;
                [i.cabinet, i.board, i.first, i.second] = at.inputs;
                (i.dips, i.dials) = (at.dips, at.analog);
            }
            m.run_frame().map_err(|stop| format!("the machine stopped at frame {}: {stop:?}", m.frames))?;
            ran += 1;
        }
    }
    let hash = m.hash();
    let mut diverged = None;
    if let Some(want) = rec.end.as_ref().and_then(|e| e.hash) {
        if want == hash {
            checked += 1;
        } else {
            diverged = Some(format!("end, {}", wrong(m.frames, want, hash, m.frames)));
        }
    }
    Ok(Ran { frames: ran, hash, checked, diverged })
}

pub fn run(rec: &Recording, path: &Path, rom_dir: &Path, jit: bool) -> ExitCode {
    println!(
        "replay        {} from {}: {} frames, {} states loaded",
        rec.game,
        path.display(),
        rec.frames_run(),
        rec.loads.len()
    );
    let started = std::time::Instant::now();
    let r = match replay(rec, path, rom_dir, jit) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let secs = started.elapsed().as_secs_f64();
    println!("frames        {}", r.frames);
    println!("state hash    {:016x}", r.hash);
    println!("host time     {secs:.2}s ({:.2}x real time)", r.frames as f64 / rec.fps() / secs.max(1e-9));
    println!("hashes        {} checked", r.checked);
    match r.diverged {
        Some(d) => {
            println!("result        diverged: {d}");
            ExitCode::FAILURE
        }
        None => {
            println!("result        ok");
            ExitCode::SUCCESS
        }
    }
}
