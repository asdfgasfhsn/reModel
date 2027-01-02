//! `m3-run-ahead`: Model 3 run-ahead (`model3::runahead`) measured and
//! checked on a set's own program, with no window: what the copy and the
//! frames ahead cost a frame, the memory the second machine takes, that
//! the frames shown are a plain run's that many frames on (`--check`),
//! and the game's own input lag (`--lag`), which run-ahead hides.

use model3::keys::{apply as set_controls, parse as keys, Keys};
use model3::runahead::RunAhead;
use model3::{rom, Machine};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const USAGE: &str = "usage: remodel m3-run-ahead SET [PARENT...] [--warmup FRAMES] [--frames N] [--ahead N]
       [--keys SCRIPT] [--dials HEX,...] [--kept FILE] [--load-state FILE] [--check] [--lag SWITCH]
       [--no-jit] [--cheats NAME,..]";

struct Args {
    set: String,
    parents: Vec<String>,
    warmup: u64,
    frames: u64,
    ahead: u32,
    keys: Keys,
    dials: Vec<u8>,
    /// The cabinet's kept file (`m3-boot --kept`): a linked racer set to
    /// stand alone, so the run reaches its race.
    kept: Option<PathBuf>,
    load: Option<PathBuf>,
    check: bool,
    lag: Option<String>,
    jit: bool,
    /// The set's cheats held on from the start (its poke table's names).
    cheats: Vec<String>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        set: String::new(),
        parents: Vec::new(),
        warmup: 600,
        frames: 1200,
        ahead: 1,
        keys: Keys::new(),
        dials: Vec::new(),
        kept: None,
        load: None,
        check: false,
        lag: None,
        jit: true,
        cheats: Vec::new(),
    };
    let mut names = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} wants a value"));
        let number = |v: &str, what: &str| v.parse::<u64>().map_err(|_| format!("{what} wants a number"));
        match arg.as_str() {
            "--warmup" => a.warmup = number(value()?, "--warmup")?,
            "--frames" => a.frames = number(value()?, "--frames")?,
            "--ahead" => {
                a.ahead = number(value()?, "--ahead")?
                    .try_into()
                    .ok()
                    .filter(|n| (1..=model3::runahead::MAX_FRAMES).contains(n))
                    .ok_or("--ahead wants 1 to 8")?
            }
            "--keys" => a.keys.extend(keys(value()?)?),
            "--dials" => {
                a.dials = value()?
                    .split(',')
                    .map(|d| u8::from_str_radix(d, 16))
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--dials wants hex bytes with commas between")?
            }
            "--kept" => a.kept = Some(value()?.into()),
            "--load-state" => a.load = Some(value()?.into()),
            "--check" => a.check = true,
            "--lag" => a.lag = Some(value()?.clone()),
            "--no-jit" => a.jit = false,
            "--cheats" => a.cheats = value()?.split(',').map(str::to_string).collect(),
            f if f.starts_with("--") => return Err(format!("m3-run-ahead: unknown option {f}\n{USAGE}")),
            name => names.push(name.to_string()),
        }
    }
    let mut names = names.into_iter();
    a.set = names.next().ok_or(USAGE)?;
    a.parents = names.collect();
    Ok(a)
}

/// The process's resident memory, bytes (Linux; 0 elsewhere).
fn resident() -> u64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0, |pages| pages * 4096)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Mean, 99th percentile and most of `v` (ms).
fn spread(v: &mut [f64]) -> String {
    if v.is_empty() {
        return "-".into();
    }
    v.sort_by(f64::total_cmp);
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let p99 = v[(v.len() * 99 / 100).min(v.len() - 1)];
    format!("{mean:.2} (p99 {p99:.2}, most {:.2})", v[v.len() - 1])
}

/// What the game shows for the frame just run, if it asked for a picture
/// in it: the scene it latched and the 2D device, as bytes to compare.
fn picture(m: &Machine, triggers: u64) -> Option<Vec<u8>> {
    if m.bus.pci13.triggers == triggers {
        return None;
    }
    let d = m.bus.pci13.as_triggered()?;
    let (tiles, registers) = m.bus.tiles.contents();
    let mut bytes: Vec<u8> = [0, 1, 3].iter().flat_map(|&k| d.memories[k].iter().copied()).collect();
    bytes.extend_from_slice(tiles);
    bytes.extend(registers.iter().flat_map(|r| r.to_le_bytes()));
    Some(bytes)
}

pub fn main(rom_dir: &Path, args: &[String]) -> Result<(), String> {
    let a = parse(args)?;
    let set = rom::Set::open(rom_dir, &a.set, &a.parents)?;
    let roms = rom::Roms::load(&set)?;
    let mut m = Machine::new(roms);
    // The cheats asked for, held as the player holds them (`run_frame`
    // writes them, and a copy takes them).
    let defs = romset::pokes::m3_cheats(&a.set);
    if let Some(n) = a.cheats.iter().find(|n| !defs.iter().any(|p| &p.name == *n)) {
        return Err(format!("{}: no cheat named {n}", a.set));
    }
    m.bus.holds = romset::pokes::holds(&defs, &a.cheats);
    if !m.bus.holds.is_empty() {
        println!("cheats        {}", a.cheats.join(", "));
    }
    // As the player runs it: translated on other threads.
    m.set_jit(a.jit, true)?;
    for (dial, value) in m.bus.inputs.dials.iter_mut().zip(&a.dials) {
        *dial = *value;
    }
    if let Some(file) = &a.kept {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        m.bus.remember(&bytes, &a.set).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    let idle = m.bus.inputs.clone();
    if let Some(file) = &a.load {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let state = model3::save::decode(&bytes, &model3::save::Identity::of(&a.set, &m))?;
        m.load_state(&state.machine)?;
    }
    m.bus.pci13.latch = true;
    let step = |m: &mut Machine| -> Result<(), String> {
        set_controls(m, &idle, &a.keys);
        m.run_frame().map_err(|s| format!("stopped at frame {}: {s:?}", m.frames))
    };
    let t = Instant::now();
    while m.frames < a.warmup {
        step(&mut m)?;
    }
    println!("{}: frame {} after {:.1} s", a.set, m.frames, t.elapsed().as_secs_f64());

    // The game's own input lag: from this frame, the switch held for six
    // frames on one machine and not on another, the first picture of the
    // one that differs from the other's.
    if let Some(name) = &a.lag {
        let model3::keys::Key::Held(byte, bits) = model3::keys::switch(name).ok_or("--lag wants a switch's name")?
        else {
            return Err("--lag wants a switch".into());
        };
        let (mut with, mut without) = (Machine::new(m.bus.roms.clone()), Machine::new(m.bus.roms.clone()));
        for x in [&mut with, &mut without] {
            x.set_jit(a.jit, false)?;
            x.copy_from(&mut m, &mut Default::default());
            x.bus.pci13.latch = true;
        }
        let from = m.frames;
        let mut seen = None;
        for k in 0..60 {
            let triggers = [with.bus.pci13.triggers, without.bus.pci13.triggers];
            for (x, press) in [(&mut with, k < 6), (&mut without, false)] {
                set_controls(x, &idle, &a.keys);
                if press {
                    let i = &mut x.bus.inputs;
                    let held = [&mut i.cabinet, &mut i.board, &mut i.first, &mut i.second, &mut i.dips];
                    *held.into_iter().nth(byte).expect("a byte") |= bits;
                }
                x.run_frame().map_err(|s| format!("{s:?}"))?;
            }
            if let (Some(p), Some(q)) = (picture(&with, triggers[0]), picture(&without, triggers[1])) {
                if p != q {
                    seen = Some(k);
                    break;
                }
            }
        }
        match seen {
            Some(k) => println!(
                "input lag     {name} held from frame {from}: the picture of frame +{k} is the first to show it \
                 ({k} frames after the frame that first has it held; run-ahead N shows it N of them sooner)"
            ),
            None => println!("input lag     {name} held from frame {from}: no picture differs in 60 frames"),
        }
    }

    let before = resident();
    let mut ra = RunAhead::new(&m, a.ahead)?;
    let mut plain = a.check.then(|| Machine::new(m.bus.roms.clone()));
    if let Some(p) = &mut plain {
        p.set_jit(a.jit, true)?;
        p.copy_from(&mut m, &mut Default::default());
        for _ in 0..a.ahead {
            step(p)?;
        }
    }
    let (mut own, mut copy, mut ahead, mut copied) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut compared, mut differ) = (0u64, 0u64);
    let end = m.frames + a.frames;
    while m.frames < end {
        set_controls(&mut m, &idle, &a.keys);
        let t = Instant::now();
        m.run_frame().map_err(|s| format!("{s:?}"))?;
        own.push(ms(t.elapsed()));
        let stats = ra.stats;
        ra.run(&mut m).map_err(|s| format!("run-ahead stopped: {s:?}"))?;
        copy.push(ms(ra.stats.copying - stats.copying));
        ahead.push(ms(ra.stats.running - stats.running));
        copied.push(ra.stats.copied as f64 / 1e6);
        if let Some(p) = &mut plain {
            step(p)?;
            // The shadow guessed the inputs held over its frames: compared
            // where it guessed right.
            if model3::keys::same_over(&idle, &a.keys, m.frames - 1, p.frames - 1) {
                compared += 1;
                if ra.shadow().hash() != p.hash() {
                    differ += 1;
                    println!("differs       frame {}: the shadow's state is not the plain run's", p.frames);
                }
            }
        }
    }
    let grown = resident().saturating_sub(before);
    // The first frames ahead: where the shadow's JIT meets the program.
    let first = ahead.iter().take(10).copied().fold(0.0, f64::max);
    println!(
        "run-ahead {}   {} frames from frame {}: the game's own frame {} ms; the copy {} ms, {} MB; \
         the frames ahead {} ms",
        a.ahead,
        a.frames,
        end - a.frames,
        spread(&mut own),
        spread(&mut copy),
        spread(&mut copied),
        spread(&mut ahead)
    );
    println!(
        "memory        {:.0} MB more resident with the second machine (its RAM, the 3D and 2D devices' memories, its JIT{})",
        grown as f64 / 1e6,
        if a.check { "; and the check's plain run's machine" } else { "" }
    );
    let jit = ra.shadow().jit.as_ref().map(|j| j.stats).unwrap_or_default();
    println!(
        "shadow's JIT  the first 10 frames ahead {first:.2} ms at most; {} of its {} blocks and promotions taken \
         ready-made (shared with the real machine's JIT), {} KB of code made by it",
        jit.shared,
        jit.blocks + jit.promoted,
        jit.code_bytes / 1024
    );
    if a.check {
        println!("check         {compared} frames compared with a plain run {} frames on, {differ} differ", a.ahead);
        if differ > 0 || compared == 0 {
            return Err("run-ahead's frames are not the plain run's".into());
        }
    }
    Ok(())
}
