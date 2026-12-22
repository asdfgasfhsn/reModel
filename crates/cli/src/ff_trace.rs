//! `remodel ff-trace`: what a game sends its cabinet's drive board, frame by
//! frame, beside what is happening in the game (docs/force-feedback.md,
//! section 7). No window, and nothing but a `hold` is written to the machine.
//!
//! `ff-trace FRAMES [from=F] [csv=FILE] [shots=F,F..] [writes=ADDR]
//! [hold=ADDR:TYPE:VALUE].. [NAME=ADDR:TYPE]..` runs `--input` from power-on and writes a CSV line a
//! frame: the command bytes written during it (I/O register 4, or 17 on the
//! original board), the lamp latch beside it as the frame ended, the drive
//! board's reply, the analog inputs it ran with, and each named RAM value
//! as the frame ended (types `u8 i8 u16 i16 u32 i32 f32`). `writes=ADDR`
//! lists the instructions that wrote the word at `ADDR`, with counts and
//! values: the way back from a command byte to the code that makes it.
//! `hold` keeps work RAM at a value from frame `from` on (another operator
//! setting: type `u8`, `u16` or `u32`). `source=1` lists the RAM bytes that held each command as the frame before
//! it was sent ended: where the game keeps it.

use romset::RomSet;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Type {
    U(usize),
    I(usize),
    F,
}

/// A RAM value to log.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Named {
    name: String,
    addr: u32,
    ty: Type,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Opts {
    frames: u64,
    from: u64,
    csv: Option<PathBuf>,
    shots: Vec<u64>,
    writes: Option<u32>,
    source: bool,
    values: Vec<Named>,
    /// Work RAM kept at a value from frame `from` on (address, value, bytes).
    holds: Vec<(u32, u32, usize)>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let num = |s: &str| crate::parse_num(s).ok_or(format!("{s:?} is not a number"));
    let mut o = Opts { frames: num(args.first().ok_or("ff-trace needs FRAMES")?)? as u64, ..Opts::default() };
    for a in &args[1..] {
        let (k, v) = a.split_once('=').ok_or(format!("{a:?}: want NAME=VALUE"))?;
        match k {
            "from" => o.from = num(v)? as u64,
            "csv" => o.csv = Some(PathBuf::from(v)),
            "shots" => o.shots = v.split(',').map(|s| num(s).map(u64::from)).collect::<Result<_, _>>()?,
            "source" => o.source = num(v)? != 0,
            "writes" => o.writes = Some(num(v)?),
            "hold" => {
                let mut p = v.split(':');
                let (Some(addr), Some(ty), Some(value), None) = (p.next(), p.next(), p.next(), p.next()) else {
                    return Err(format!("{a:?}: want hold=ADDR:TYPE:VALUE"));
                };
                let width = match ty {
                    "u8" => 1,
                    "u16" => 2,
                    "u32" => 4,
                    _ => return Err(format!("{a:?}: a hold's type is u8, u16 or u32")),
                };
                o.holds.push((num(addr)?, num(value)?, width));
            }
            _ => {
                let (addr, ty) = v.split_once(':').ok_or(format!("{a:?}: want NAME=ADDR:TYPE"))?;
                let ty = match ty {
                    "u8" => Type::U(1),
                    "u16" => Type::U(2),
                    "u32" => Type::U(4),
                    "i8" => Type::I(1),
                    "i16" => Type::I(2),
                    "i32" => Type::I(4),
                    "f32" => Type::F,
                    _ => return Err(format!("{a:?}: type is u8, i8, u16, i16, u32, i32 or f32")),
                };
                o.values.push(Named { name: k.into(), addr: num(addr)?, ty });
            }
        }
    }
    Ok(o)
}

/// The value in work RAM as text, `-` where there is no RAM.
fn read(ram: &[(u32, &[u8])], n: &Named) -> String {
    let w = match n.ty {
        Type::U(w) | Type::I(w) => w,
        Type::F => 4,
    };
    let raw = ram.iter().find_map(|(base, b)| {
        let o = n.addr.checked_sub(*base)? as usize;
        Some(b.get(o..o.checked_add(w)?)?.iter().rev().fold(0u32, |v, &x| v << 8 | x as u32))
    });
    match (raw, n.ty) {
        (None, _) => "-".into(),
        (Some(v), Type::U(_)) => v.to_string(),
        (Some(v), Type::I(w)) => {
            let s = 32 - 8 * w as u32;
            (((v << s) as i32) >> s).to_string()
        }
        (Some(v), Type::F) => format!("{:.5}", f32::from_bits(v)),
    }
}

pub fn run(o: &crate::Opts, roms: &RomSet) -> ExitCode {
    match trace(o, roms) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn trace(cli: &crate::Opts, roms: &RomSet) -> Result<(), String> {
    let o = parse(&cli.args[1..])?;
    let controls = &roms.game.controls;
    let script = model2::input::InputScript::parse(cli.input.as_deref().unwrap_or(""), controls)
        .map_err(|e| format!("--input: {e}"))?;
    let out = crate::OUT_DIR.get().cloned().unwrap_or_else(|| crate::default_run_dir(roms.game.id));
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut m = crate::machine(roms);
    if crate::GEO_MODE.get().is_none() {
        m.bus.geo.set_mode(model2::geo::GeoMode::Native);
    }
    m.bus.ff_tap = Some(Vec::new());
    let mut csv = String::from("frame,cmd,lamps,reply");
    controls.analogs.iter().for_each(|a| write!(csv, ",{}", a.name).unwrap());
    o.values.iter().for_each(|v| write!(csv, ",{}", v.name).unwrap());
    csv.push('\n');
    // Per command byte: writes, first and last frame.
    let mut seen: BTreeMap<u8, (u64, u64, u64)> = BTreeMap::new();
    let mut writers: BTreeMap<u32, BTreeMap<u32, u64>> = BTreeMap::new();
    // Candidate places (which RAM, offset), and the RAMs a frame ago.
    let mut source: Option<Vec<(usize, usize)>> = None;
    let mut before: Vec<Vec<u8>> = Vec::new();
    let mut last = m.frames;
    script.apply(last, &mut m.bus);
    while m.frames < o.frames {
        if last >= o.from && m.bus.watch.is_none() {
            if let Some(a) = o.writes {
                m.bus.watch = Some(Box::new(model2::bus::Watch::word(a)));
            }
        }
        if last >= o.from {
            for &(addr, value, width) in &o.holds {
                if !m.bus.poke(addr, value, width) {
                    return Err(format!("hold: {addr:#x} is not work RAM"));
                }
            }
        }
        m.run_slice(u64::MAX / 2).map_err(|e| format!("the machine stopped at frame {}: {e:?}", m.frames))?;
        if m.frames == last {
            continue;
        }
        let cmds = m.bus.ff_tap.as_mut().map(std::mem::take).unwrap_or_default();
        if let Some(w) = &mut m.bus.watch {
            for (_, ip, _, v, _, _) in w.hits.drain(..) {
                *writers.entry(ip).or_default().entry(v).or_default() += 1;
            }
        }
        if last >= o.from {
            for &c in &cmds {
                let e = seen.entry(c).or_insert((0, last, last));
                *e = (e.0 + 1, e.1, last);
            }
            // The byte goes out at the start of a frame, the next is worked
            // out after: compare with RAM as the frame before left it.
            if let (true, Some(&c), false) = (o.source, cmds.first(), before.is_empty()) {
                let holds = |ram: usize, off: usize| before[ram].get(off) == Some(&c);
                source = Some(match source.take() {
                    Some(l) => l.into_iter().filter(|&(r, a)| holds(r, a)).collect(),
                    None => (0..before.len())
                        .flat_map(|r| (0..before[r].len()).map(move |a| (r, a)))
                        .filter(|&(r, a)| holds(r, a))
                        .collect(),
                });
            }
            let hex: Vec<String> = cmds.iter().map(|c| format!("{c:02x}")).collect();
            let reply = m.bus.drive.as_ref().map_or("-".into(), |d| format!("{:02x}", d.reply()));
            write!(csv, "{last},{},{:02x},{reply}", hex.join(" "), m.bus.lamp_latch()).unwrap();
            controls.analogs.iter().for_each(|a| write!(csv, ",{}", m.bus.analog[a.channel as usize]).unwrap());
            let ram = m.bus.work_ram();
            o.values.iter().for_each(|v| write!(csv, ",{}", read(&ram, v)).unwrap());
            csv.push('\n');
        }
        if o.source && m.frames >= o.from {
            before = m.bus.work_ram().iter().map(|(_, d)| d.to_vec()).collect();
        }
        if o.shots.contains(&last) {
            m.bus.geo.sync();
            crate::draw_png(&m, None, &out.join(format!("ff-{last:05}.png")));
        }
        last = m.frames;
        script.apply(last, &mut m.bus);
    }
    let path = o.csv.unwrap_or_else(|| out.join("ff-trace.csv"));
    std::fs::write(&path, csv).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("frames        {}-{} -> {}", o.from, last, path.display());
    for (c, (n, a, b)) in &seen {
        println!("command {c:02x}    {n:>7} writes, frames {a}-{b}");
    }
    if let Some(l) = source {
        let base: Vec<u32> = m.bus.work_ram().iter().map(|(b, _)| *b).collect();
        let list: Vec<String> = l.iter().take(16).map(|&(r, a)| format!("{:#x}", base[r] + a as u32)).collect();
        println!("source        {} RAM bytes held it before every write: {}", l.len(), list.join(" "));
    }
    for (ip, vals) in &writers {
        let n: u64 = vals.values().sum();
        let list: Vec<String> = vals.iter().take(12).map(|(v, n)| format!("{v:#x} x{n}")).collect();
        println!("writer {ip:#08x} {n:>7} writes, {} values: {}", vals.len(), list.join(", "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_and_values() {
        let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let o = parse(&args("4000 from=0x10 shots=3,5 writes=0x501000 speed=0x500002:i16")).unwrap();
        assert_eq!((o.frames, o.from, &o.shots[..], o.writes), (4000, 16, &[3, 5][..], Some(0x50_1000)));
        let bytes = [1, 0, 0xfe, 0xff, 0, 0, 0x80, 0x3f];
        let ram = [(0x50_0000, &bytes[..])];
        assert_eq!(read(&ram, &o.values[0]), "-2");
        let v = |addr, ty| Named { name: "v".into(), addr, ty };
        assert_eq!(read(&ram, &v(0x50_0002, Type::U(1))), "254");
        assert_eq!(read(&ram, &v(0x50_0004, Type::F)), "1.00000");
        assert_eq!(read(&ram, &v(0x50_0006, Type::U(4))), "-");
        let o = parse(&args("9 hold=0x20201f:u8:8 hold=0x510e4c:u32:1")).unwrap();
        assert_eq!(o.holds, [(0x20_201f, 8, 1), (0x51_0e4c, 1, 4)]);
        for bad in [
            "",
            "10 hold=0x500000:8",
            "10 hold=0x500000:f32:1",
            "10 speed",
            "10 speed=0x500000",
            "10 speed=0x500000:u64",
        ] {
            assert!(parse(&args(bad)).is_err(), "{bad:?}");
        }
    }
}
