//! `m3-ram`: find a Model 3 game's RAM variables by running it, as `ram
//! search` does for a Model 2 game, read them at frames, and hold a poke
//! over frames to see what it does (docs/cheats-model3.md, the recipe).
//!
//! ```text
//! remodel m3-ram SET search --at F1,F2,.. --rule R1,.. [--first C] [--width b|w|l] [--region LO-HI] [--top N]
//! remodel m3-ram SET show   --at F1,F2,.. ADDR[:b|:w|:l]...
//! remodel m3-ram SET values [--at F1,F2,.. [NAME...]]
//! remodel m3-ram SET pokes
//! remodel m3-ram SET trace  --at F,T [--region LO-HI] --file FILE
//! ```
//!
//! `trace` writes the region's bytes (several, LO-HI,LO-HI: one behind the
//! other) as they are after each frame from F to T to FILE, and the bytes sent to the drive
//! board to FILE.ff (a line a byte: frame, byte): what a contact or a surface
//! does to a car's record is found by comparing the two (docs/force-feedback.md,
//! "Finding what a Model 3 game knows"). With no region, the words the set's
//! rumble is read from (`romset::games::m3_feedback_words`), for
//! `make m3-rumble-trace`.
//!
//! A run starts at reset (or `--load-state`), with the cabinet's `--kept`
//! file if given, the controls of a `--keys` script (`m3-boot`'s, as
//! `tools/m3-playthrough.sh` prints them) and the JIT on, a frame at a time
//! (`Machine::run_frame`, the player's frame). The RAM (and the second RAM)
//! is copied as each `--at` frame starts, before its holds. Rules between
//! consecutive copies are `ram search`'s: `same`, `diff`, `inc[=N]`,
//! `dec[=N]` and `eq/ne/lt/gt=V`, joined with `/`; values are big-endian, as
//! the PowerPC reads them. `--poke NAME@F-T` (a line of the set's poke
//! table) or `--poke ADDR:VALUE[:b|:w|:l]@F-T` holds a value as a cheat does
//! over frames F to T (`F-` to the end; repeatable), and `--shots F,..
//! --shot-dir DIR` writes the picture as frame F starts (the stand-in
//! drawing of `m3-boot --frames`), so a cheat is seen as well as read.
//! `0xf0040014:b` reads the byte last written to the lamps' port (the
//! cabinet's lamps and coin meters) as the frame starts.
//! Nothing is written to the machine but the pokes asked for: with none,
//! the run is a plain run's frame for frame.

use crate::ram::{self, Rule, Snapshot};
use model3::bus::{RAM2, RAM_SIZE};
use model3::keys::{apply as set_controls, parse as keys, Keys};
use model3::{rom, Machine};
use romset::pokes::Hold;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: remodel m3-ram SET VERB [options]
  VERB  search --at F1,F2,.. --rule R1,.. [--first COND] [--width b|w|l] [--region LO-HI] [--top N]
        show --at F1,F2,.. ADDR[:b|:w|:l]...
        values [--at F1,F2,.. [NAME...]]   (no --at: the set's table)
        pokes                              (the set's poke table)
        trace --at F,T [--region LO-HI[,LO-HI..]] --file FILE   (the regions, or the set's rumble words, after every frame, and FILE.ff)
  run   [--keys SCRIPT] [--dials HEX,..] [--kept FILE] [--load-state FILE] [--parent SET]... [--no-jit]
        [--poke NAME@F-T | --poke ADDR:VALUE[:b|:w|:l]@F-T]... [--shots F1,F2,.. --shot-dir DIR]
        [--save-state FILE --save-at F] [--json]";

/// A poke held over frames `from` to `to` (both run with it).
#[derive(Clone, Debug, PartialEq)]
struct Held {
    from: u64,
    to: u64,
    hold: Hold,
}

#[derive(Debug, Default)]
struct Args {
    set: String,
    verb: String,
    rest: Vec<String>,
    parents: Vec<String>,
    keys: Keys,
    dials: Vec<u8>,
    kept: Option<PathBuf>,
    load: Option<PathBuf>,
    jit: bool,
    pokes: Vec<String>,
    at: Vec<u64>,
    rules: Option<String>,
    first: Option<String>,
    width: Option<String>,
    region: Option<String>,
    top: usize,
    shots: Vec<u64>,
    shot_dir: Option<PathBuf>,
    out: Option<PathBuf>,
    save: Option<(PathBuf, u64)>,
    json: bool,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args { jit: true, top: 40, ..Args::default() };
    let mut names = Vec::new();
    let (mut save_state, mut save_at) = (None, None);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{arg} wants a value"));
        match arg.as_str() {
            "--keys" => a.keys.extend(keys(&value()?)?),
            "--dials" => {
                a.dials = value()?
                    .split(',')
                    .map(|d| u8::from_str_radix(d, 16))
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--dials wants hex bytes with commas between")?
            }
            "--kept" => a.kept = Some(value()?.into()),
            "--load-state" => a.load = Some(value()?.into()),
            "--parent" => a.parents.push(value()?),
            "--no-jit" => a.jit = false,
            "--poke" => a.pokes.push(value()?),
            "--at" => a.at = ram::frames_list(&value()?)?,
            "--rule" => a.rules = Some(value()?),
            "--first" => a.first = Some(value()?),
            "--width" => a.width = Some(value()?),
            "--region" => a.region = Some(value()?),
            "--top" => a.top = value()?.parse().map_err(|_| "--top wants a number")?,
            "--shots" => a.shots = ram::frames_list(&value()?).map_err(|e| e.replace("--at", "--shots"))?,
            "--shot-dir" => a.shot_dir = Some(value()?.into()),
            "--file" => a.out = Some(value()?.into()),
            "--save-state" => save_state = Some(PathBuf::from(value()?)),
            "--save-at" => save_at = Some(value()?.parse::<u64>().map_err(|_| "--save-at wants a frame's number")?),
            "--json" => a.json = true,
            f if f.starts_with("--") => return Err(format!("m3-ram: unknown option {f}\n{USAGE}")),
            name => names.push(name.to_string()),
        }
    }
    let mut names = names.into_iter();
    a.set = names.next().ok_or(USAGE)?;
    a.verb = names.next().ok_or(USAGE)?;
    a.rest = names.collect();
    a.save = match (save_state, save_at) {
        (Some(f), Some(at)) => Some((f, at)),
        (None, None) => None,
        _ => return Err("--save-state FILE and --save-at F go together".into()),
    };
    if !a.shots.is_empty() && a.shot_dir.is_none() {
        return Err("--shots wants --shot-dir DIR for the pictures".into());
    }
    Ok(a)
}

/// `NAME@F-T` from `table`, or `ADDR:VALUE[:b|:w|:l]@F-T`; `F` alone is one
/// frame, `F-` every frame from F.
fn held(spec: &str, table: &[romset::pokes::Poke]) -> Result<Held, String> {
    let (what, frames) = spec.split_once('@').ok_or_else(|| format!("--poke {spec}: want NAME@F-T"))?;
    let number = |s: &str| s.parse::<u64>().map_err(|_| format!("--poke {spec}: bad frame range"));
    let (from, to) = match frames.split_once('-') {
        Some((f, "")) => (number(f)?, u64::MAX),
        Some((f, t)) => (number(f)?, number(t)?),
        None => (number(frames)?, number(frames)?),
    };
    let hold = match table.iter().find(|p| p.name == what) {
        Some(p) => Hold { name: p.name.clone(), addr: p.addr, value: p.value, width: p.width },
        None if what.contains(':') => {
            let p = romset::pokes::parse(&format!("poke|{what}|"))
                .map_err(|e| format!("--poke {spec}: {}", e.trim_start_matches("pokes:1: poke: ")))?;
            let p = &p[0];
            Hold { name: what.to_string(), addr: p.addr, value: p.value, width: p.width }
        }
        None => {
            let names: Vec<&str> = table.iter().map(|p| p.name.as_str()).collect();
            return Err(format!("--poke {spec}: no poke named {what}{}", crate::tour::near(what, &names)));
        }
    };
    Ok(Held { from, to, hold })
}

/// The holds on for `frame`.
fn on_at(pokes: &[Held], frame: u64) -> Vec<Hold> {
    pokes.iter().filter(|p| (p.from..=p.to).contains(&frame)).map(|p| p.hold.clone()).collect()
}

/// The lamps' port (`0xF004_0014`), the byte last written to it, read as
/// one more byte of the copy: `show 0xf0040014:b` follows the lamps.
const LAMPS_PORT: u32 = model3::bus::CONTROL + model3::inputs::LAMPS;

fn snapshot(m: &Machine) -> Snapshot {
    vec![(0, m.bus.ram[..RAM_SIZE].to_vec()), (RAM2, m.bus.ram2.clone()), (LAMPS_PORT, vec![m.bus.inputs.lamps])]
}

/// The run: the machine from reset (or the state), every frame to the last
/// asked for, the RAM copied as each `--at` frame starts.
fn run(rom_dir: &Path, a: &Args, pokes: &[Held]) -> Result<Vec<Snapshot>, String> {
    model3::save::set_made_by(remodel_version::VERSION);
    let set = rom::Set::open(rom_dir, &a.set, &a.parents)?;
    let roms = rom::Roms::load(&set)?;
    let mut m = Machine::new(roms);
    m.set_jit(a.jit, false)?;
    m.idle.on = model2::idle::default_on();
    for (dial, value) in m.bus.inputs.dials.iter_mut().zip(&a.dials) {
        *dial = *value;
    }
    if let Some(file) = &a.kept {
        match std::fs::read(file) {
            Ok(bytes) => m.bus.remember(&bytes, &a.set).map_err(|e| format!("{}: {e}", file.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", file.display())),
        }
    }
    let idle = m.bus.inputs.clone();
    if let Some(file) = &a.load {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let state = model3::save::decode(&bytes, &model3::save::Identity::of(&a.set, &m))?;
        m.load_state(&state.machine)?;
    }
    m.bus.pci13.latch = true;
    let layout = model3::scene::Layout::of(&model3::scan::versions_in(&m.bus.roms.program));
    if let Some(dir) = &a.shot_dir {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let last = a.at.iter().chain(&a.shots).chain(a.save.as_ref().map(|s| &s.1)).copied().max().unwrap_or(0);
    if a.at.first().is_some_and(|&f| f < m.frames) {
        return Err(format!("--at {}: the run starts at frame {}", a.at[0], m.frames));
    }
    let mut trace = match &a.out {
        Some(file) if a.verb == "trace" => Some(Trace::new(file, a.region.as_deref(), &a.set, a.at[0], last)?),
        _ => None,
    };
    m.bus.ff_tap = trace.is_some().then(Vec::new);
    let mut snaps = Vec::new();
    let mut next = 0;
    loop {
        let frame = m.frames;
        while trace.is_none() && a.at.get(next) == Some(&frame) {
            snaps.push(snapshot(&m));
            next += 1;
        }
        if a.shots.contains(&frame) {
            let d = m.bus.pci13.as_triggered().unwrap_or_else(|| m.bus.pci13.clone());
            let p = model3::draw::picture(&d, m.bus.roms.models(), layout, None, Some(&m.bus.tiles));
            let file = a.shot_dir.as_ref().expect("checked").join(format!("{frame:06}.png"));
            std::fs::write(&file, png::encode_rgb(p.width, p.height, &p.rgb))
                .map_err(|e| format!("{}: {e}", file.display()))?;
            eprintln!("picture       frame {frame}: {}", file.display());
        }
        if let Some((file, _)) = a.save.as_ref().filter(|s| s.1 == frame) {
            let id = model3::save::Identity::of(&a.set, &m);
            std::fs::write(file, model3::save::encode(&id, &m.save_state(), None, &m.bus.cheat_names()))
                .map_err(|e| format!("{}: {e}", file.display()))?;
            eprintln!("save state    frame {frame}: {}", file.display());
        }
        if frame >= last {
            break;
        }
        let on = on_at(pokes, frame);
        if *m.bus.holds != on[..] {
            m.bus.holds = on.into();
        }
        set_controls(&mut m, &idle, &a.keys);
        m.run_frame().map_err(|s| format!("the machine stopped at frame {}: {s:?}", m.frames))?;
        if let Some(t) = &mut trace {
            t.frame(&mut m)?;
        }
    }
    Ok(snaps)
}

/// `trace`'s files.
struct Trace {
    ram: std::io::BufWriter<std::fs::File>,
    ff: std::io::BufWriter<std::fs::File>,
    regions: Vec<std::ops::Range<usize>>,
    frames: std::ops::RangeInclusive<u64>,
}

impl Trace {
    fn new(file: &Path, regions: Option<&str>, set: &str, from: u64, to: u64) -> Result<Trace, String> {
        let create = |f: &Path| {
            std::fs::File::create(f).map(std::io::BufWriter::new).map_err(|e| format!("{}: {e}", f.display()))
        };
        let range = |r: &str| match region(Some(r))? {
            (lo, hi) if lo < hi && hi as usize <= RAM_SIZE => Ok(lo as usize..hi as usize),
            _ => Err("trace wants --region LO-HI in the RAM".to_string()),
        };
        let regions = match regions {
            Some(r) => r.split(',').map(range).collect::<Result<_, _>>()?,
            None => {
                let words = romset::games::m3_feedback_words(set);
                words.iter().map(|w| w.0 as usize..w.0 as usize + w.1 as usize).collect()
            }
        };
        let ff = PathBuf::from(format!("{}.ff", file.display()));
        Ok(Trace { ram: create(file)?, ff: create(&ff)?, regions, frames: from..=to })
    }

    fn frame(&mut self, m: &mut Machine) -> Result<(), String> {
        use std::io::Write;
        let sent = m.bus.ff_tap.as_mut().map(std::mem::take).unwrap_or_default();
        if !self.frames.contains(&m.frames) {
            return Ok(());
        }
        let wrote = |r: std::io::Result<()>| r.map_err(|e| format!("trace: {e}"));
        for (_, _, byte) in sent {
            wrote(writeln!(self.ff, "{} {byte:02x}", m.frames))?;
        }
        self.regions.iter().try_for_each(|r| wrote(self.ram.write_all(&m.bus.ram[r.clone()])))
    }
}

fn region(r: Option<&str>) -> Result<(u32, u32), String> {
    let Some(r) = r else { return Ok((0, u32::MAX)) };
    let (a, b) = r.split_once('-').ok_or("--region LO-HI")?;
    Ok((ram::number(a).ok_or("--region: LO is a number")?, ram::number(b).ok_or("--region: HI is a number")?))
}

fn print(json: bool, v: &Value, text: impl FnOnce(&Value) -> String) {
    if json {
        println!("{v}");
    } else {
        print!("{}", text(v));
    }
}

pub fn main(rom_dir: &Path, args: &[String]) -> Result<(), String> {
    let a = parse(args)?;
    let table = romset::pokes::parse(romset::games::m3_pokes(&a.set)).map_err(|e| format!("{} {e}", a.set))?;
    let values = crate::tour::value_table(romset::games::m3_values(&a.set)).map_err(|e| format!("{} {e}", a.set))?;
    let pokes: Vec<Held> = a.pokes.iter().map(|p| held(p, &table)).collect::<Result<_, _>>()?;
    let hex = |v: u32| format!("{v:#x}");
    match a.verb.as_str() {
        "pokes" => {
            let rows: Vec<Value> = table
                .iter()
                .map(|p| json!({"name": p.name, "poke": p.spec, "note": p.note, "cheat": p.cheat}))
                .collect();
            print(a.json, &json!({"set": a.set, "pokes": rows}), |d| {
                let mut s = String::new();
                if table.is_empty() {
                    s.push_str(&format!("{} has no pokes yet: `remodel m3-ram {} search` finds them\n", a.set, a.set));
                }
                for p in d["pokes"].as_array().into_iter().flatten() {
                    let cheat = p["cheat"].as_str().map_or(String::new(), |c| format!(" [cheat: {c}]"));
                    s.push_str(&format!(
                        "{:<18} {:<22} {}{cheat}\n",
                        p["name"].as_str().unwrap_or(""),
                        p["poke"].as_str().unwrap_or(""),
                        p["note"].as_str().unwrap_or("")
                    ));
                }
                s
            });
            Ok(())
        }
        "values" if a.at.is_empty() => {
            let rows: Vec<Value> = values
                .iter()
                .map(|v| json!({"name": v.name, "addr": hex(v.addr), "width": v.width, "note": v.note}))
                .collect();
            print(a.json, &json!({"set": a.set, "table": rows}), |d| {
                let mut s = String::new();
                if values.is_empty() {
                    s.push_str(&format!("{} has no named values yet\n", a.set));
                }
                for v in d["table"].as_array().into_iter().flatten() {
                    s.push_str(&format!(
                        "{:<18} {:<10} {}\n",
                        v["name"].as_str().unwrap_or(""),
                        v["addr"].as_str().unwrap_or(""),
                        v["note"].as_str().unwrap_or("")
                    ));
                }
                s
            });
            Ok(())
        }
        "values" => {
            let defs = ram::pick(&values, &a.rest)?;
            let snaps = run(rom_dir, &a, &pokes)?;
            let rows = ram::read_values_in(&defs, &snaps, true)?;
            print(a.json, &json!({"set": a.set, "frames": a.at, "values": rows}), |d| {
                let mut s = format!("{} at frames {}\n", a.set, d["frames"]);
                for v in d["values"].as_array().into_iter().flatten() {
                    let vals: Vec<String> =
                        v["values"].as_array().into_iter().flatten().map(|x| x.to_string()).collect();
                    s.push_str(&format!(
                        "{:<18} {:<10} {}\n",
                        v["name"].as_str().unwrap_or(""),
                        v["addr"].as_str().unwrap_or(""),
                        vals.join(" ")
                    ));
                }
                s
            });
            Ok(())
        }
        "show" => {
            if a.at.is_empty() || a.rest.is_empty() {
                return Err(format!("show wants --at F1,F2,.. and the addresses\n{USAGE}"));
            }
            let specs: Vec<(String, u32, usize)> = a
                .rest
                .iter()
                .map(|spec| {
                    let (addr, w) = match spec.split_once(':') {
                        Some((addr, w)) => (addr, ram::width(w)?),
                        None => (spec.as_str(), 1),
                    };
                    let addr = ram::number(addr).ok_or_else(|| format!("{spec}: want ADDR[:b|:w|:l]"))?;
                    Ok((spec.clone(), addr, w))
                })
                .collect::<Result<_, String>>()?;
            let snaps = run(rom_dir, &a, &pokes)?;
            let mut rows = Vec::new();
            for (spec, addr, w) in specs {
                let vals = snaps
                    .iter()
                    .map(|s| ram::read_raw_in(s, addr, w, true).ok_or_else(|| format!("{spec}: not in the RAM")))
                    .collect::<Result<Vec<_>, _>>()?;
                rows.push(json!({"addr": hex(addr), "width": w, "values": vals}));
            }
            print(a.json, &json!({"set": a.set, "frames": a.at, "rows": rows}), |d| {
                let mut s = format!("{} at frames {}\n", a.set, d["frames"]);
                for r in d["rows"].as_array().into_iter().flatten() {
                    let vals: Vec<String> = r["values"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|v| format!("{:#x}", v.as_u64().unwrap_or(0)))
                        .collect();
                    s.push_str(&format!("{}:{}  {}\n", r["addr"].as_str().unwrap_or(""), r["width"], vals.join(" ")));
                }
                s
            });
            Ok(())
        }
        "search" => {
            if a.at.len() < 2 {
                return Err(format!("search wants --at with two frames or more\n{USAGE}"));
            }
            let rules: Vec<Rule> = a
                .rules
                .as_deref()
                .ok_or("--rule R1,R2,..: one rule between each pair of frames")?
                .split(',')
                .map(Rule::parse)
                .collect::<Result<_, _>>()?;
            if rules.len() + 1 != a.at.len() {
                return Err(format!("{} frame(s) need {} rule(s), one between each pair", a.at.len(), a.at.len() - 1));
            }
            let first = Rule::parse(a.first.as_deref().unwrap_or("any"))?;
            let width = a.width.as_deref().map(ram::width).transpose()?.unwrap_or(1);
            let region = region(a.region.as_deref())?;
            let snaps = run(rom_dir, &a, &pokes)?;
            let found = ram::search_in(&snaps, width, &first, &rules, region, true);
            let rows: Vec<Value> =
                found.iter().take(a.top).map(|(addr, vals)| json!({"addr": hex(*addr), "values": vals})).collect();
            let d = json!({"set": a.set, "frames": a.at, "width": width, "count": found.len(), "candidates": rows});
            print(a.json, &d, |d| {
                let mut s = format!(
                    "{} candidate(s) at frames {}, {} byte(s) wide; first {}:\n",
                    d["count"],
                    d["frames"],
                    width,
                    rows.len()
                );
                for c in d["candidates"].as_array().into_iter().flatten() {
                    let vals: Vec<String> = c["values"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|v| format!("{:#x}", v.as_u64().unwrap_or(0)))
                        .collect();
                    s.push_str(&format!("{}  {}\n", c["addr"].as_str().unwrap_or(""), vals.join(" -> ")));
                }
                s
            });
            Ok(())
        }
        "trace" => {
            if a.at.len() != 2 || a.out.is_none() {
                return Err(format!("trace wants --at F,T --file FILE\n{USAGE}"));
            }
            run(rom_dir, &a, &pokes)?;
            Ok(())
        }
        // A run for its pictures and save state alone.
        "run" => {
            run(rom_dir, &a, &pokes)?;
            Ok(())
        }
        v => Err(format!("m3-ram: no verb {v}\n{USAGE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_poke_is_named_from_the_table_or_spelled_out_over_frames() {
        let table = romset::pokes::parse("clock|0x1000:0x0e10:w|n|cheat: C\n").unwrap();
        let h = held("clock@10-20", &table).unwrap();
        assert_eq!((h.from, h.to, h.hold.addr, h.hold.value, h.hold.width), (10, 20, 0x1000, 0x0e10, 2));
        let h = held("0x2000:0x7f@5-", &table).unwrap();
        assert_eq!((h.from, h.to, h.hold.addr, h.hold.width), (5, u64::MAX, 0x2000, 1));
        let h = held("0x2000:0x12345678:l@7", &table).unwrap();
        assert_eq!((h.from, h.to, h.hold.width), (7, 7, 4));
        assert!(held("clok@1-2", &table).unwrap_err().contains("clock"));
        assert!(held("clock", &table).is_err() && held("clock@x", &table).is_err());
        assert!(held("0x10:0x100@1", &table).unwrap_err().contains("does not fit"));
        let on = on_at(&[h.clone(), held("clock@10-20", &table).unwrap()], 10);
        assert_eq!(on.len(), 1);
        assert_eq!(on[0].name, "clock");
    }

    /// Every Model 3 set's named values parse (`romset::games::m3_values`).
    #[test]
    fn every_model3_value_table_parses() {
        for e in romset::games::model3::SETS {
            crate::tour::value_table(romset::games::m3_values(e.id)).unwrap_or_else(|err| panic!("{} {err}", e.id));
        }
        assert!(!crate::tour::value_table(romset::games::m3_values("srally2")).unwrap().is_empty());
    }

    #[test]
    fn options_go_together_or_not_at_all() {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(parse(&s(&["srally2", "show", "--shots", "5"])).unwrap_err().contains("--shot-dir"));
        assert!(parse(&s(&["srally2", "run", "--save-at", "5"])).unwrap_err().contains("together"));
        let a = parse(&s(&["srally2", "show", "--at", "1,2", "0x10:w", "--parent", "x"])).unwrap();
        assert_eq!(
            (a.verb.as_str(), a.rest.as_slice(), a.parents.as_slice()),
            ("show", &s(&["0x10:w"])[..], &s(&["x"])[..])
        );
        assert!(parse(&s(&["srally2"])).is_err());
    }
}
