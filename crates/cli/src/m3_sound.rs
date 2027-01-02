//! `m3-sound`: run a Model 3 set's sound board, and the music board of a
//! set that has one, and replay the bytes a `m3-boot` run sent
//! (`--sent-log`) into them. A research tool (docs/hw/model3.md,
//! "The sound board" and "The music board").

use model3::rom;
use std::path::{Path, PathBuf};

/// What each chip's sounding slots are set to (`--slots`): the words
/// that decide how loud each is.
fn print_slots(when: f64, board: &sound::m3_board::Board) {
    for (n, scsp) in board.bus.scsp.iter().enumerate() {
        let on: Vec<String> = scsp
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.active)
            .map(|(i, s)| {
                let r = &s.regs;
                format!(
                    "{i}:tl{:02x} di{} is{}/{} ef{} eg{:03x}{}",
                    r[6] & 0xff,
                    r[11] >> 13,
                    r[10] >> 3 & 0xf,
                    r[10] & 7,
                    r[11] >> 5 & 7,
                    s.eg,
                    if r[6] & 0x100 != 0 { " sdir" } else { "" }
                )
            })
            .collect();
        println!("  {when:7.2} s SCSP {n} vol {} [{}]", scsp.common_reg(0x400) & 0xf, on.join(", "));
    }
}

pub fn main(rom_dir: &Path, args: &[String]) -> Result<(), String> {
    let (mut names, mut seconds, mut log, mut wav) = (Vec::new(), None, None, None);
    let mut mix = model3::audio::DEFAULT_MIX;
    let (mut dis, mut banks, mut slots) = (Vec::new(), false, None);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} wants a value"));
        match arg.as_str() {
            "--seconds" => seconds = Some(value()?.parse::<f64>().map_err(|_| "--seconds wants a number")?),
            "--sent-log" => log = Some(PathBuf::from(value()?)),
            "--wav" => wav = Some(PathBuf::from(value()?)),
            "--dis" => {
                let v = value()?;
                let (a, n) = v.split_once(',').unwrap_or((v, "32"));
                let num = |s: &str| {
                    u32::from_str_radix(s.trim_start_matches("0x"), 16).map_err(|_| "--dis wants ADDR,COUNT in hex")
                };
                dis.push((num(a)?, num(n)?));
            }
            "--banks" => banks = true,
            "--slots" => slots = Some(value()?.parse::<f64>().map_err(|_| "--slots wants seconds")?),
            "--sound-db" => mix.0 = value()?.parse().map_err(|_| "--sound-db wants a number")?,
            "--music-db" => mix.1 = value()?.parse().map_err(|_| "--music-db wants a number")?,
            _ if arg.starts_with("--") => return Err(format!("m3-sound: unknown option {arg}")),
            _ => names.push(arg.clone()),
        }
    }
    let Some((set, parents)) = names.split_first() else {
        return Err("usage: m3-sound SET [PARENT...] [--seconds S] [--sent-log FILE] [--wav FILE] [--sound-db N] [--music-db N]".into());
    };
    let set = rom::Set::open(rom_dir, set, parents)?;
    let mut sound = model3::audio::Sound::new(&set)?;
    sound.set_mix(mix.0, mix.1);
    let (program, samples) = (sound.board.bus.rom.len() >> 10, sound.board.bus.samples.len() >> 20);
    println!("  sound board   a program of {program} KB, {samples} MB of samples");
    if let Some(m) = &sound.music {
        println!("  music board   {}", m.name());
    }
    let tx = match &log {
        Some(file) => {
            let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
            crate::sound_render::parse_tx(&text)
        }
        None => Vec::new(),
    };
    let wav = wav.unwrap_or_else(|| PathBuf::from("out/scratch/m3-sound.wav"));
    let rate = sound::board::SAMPLE_RATE as u64;
    let at = |frame: u64| frame * rate / 60;
    let total = match seconds {
        Some(s) => (s * rate as f64) as u64,
        None => tx.last().map_or(5 * rate, |&(f, _)| at(f) + 3 * rate),
    };
    let board = &mut sound.board;
    for &(mut pc, count) in &dis {
        let rom = &board.bus.rom;
        let fetch = |a: u32| {
            let o = a.wrapping_sub(sound::m3_board::ROM_BASE) as usize;
            rom.get(o..o + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
        };
        for _ in 0..count {
            let (text, len) = m68k::disasm(pc, fetch);
            let words: Vec<String> = (0..len / 2).map(|i| format!("{:04x}", fetch(pc + 2 * i))).collect();
            println!("{pc:06x}  {:<20}  {text}", words.join(" "));
            pc += len;
        }
    }
    if banks {
        board.bus.latch_log = Some(Vec::new());
        board.bus.sample_pages = Some(Default::default());
    }
    println!("  reset         SSP {:#x} PC {:#x}", board.cpu.a[7], board.cpu.pc);
    for scsp in &mut board.bus.scsp {
        scsp.key_log = Some(Vec::new());
    }
    let mut out = Vec::with_capacity(total as usize * 2);
    // Each board's loudest sample and the sum of its squares.
    let mut levels = [(0i32, 0.0f64); 2];
    let (mut t, mut next) = (0, 0);
    let started = std::time::Instant::now();
    let slots_every = slots.map(|s| ((s * rate as f64) as u64).max(1024));
    let mut slots_next = slots_every.unwrap_or(u64::MAX);
    while t < total {
        if t >= slots_next {
            slots_next += slots_every.unwrap_or(u64::MAX);
            print_slots(t as f64 / rate as f64, &sound.board);
        }
        while next < tx.len() && at(tx[next].0) <= t {
            sound.midi_in(tx[next].1);
            next += 1;
        }
        let n = 1024.min(total - t);
        sound.run(n as usize, &mut out);
        for (level, last) in levels.iter_mut().zip(&sound.last) {
            for &v in last {
                *level = (level.0.max(i32::from(v).abs()), level.1 + f64::from(v).powi(2));
            }
        }
        t += n;
    }
    let took = started.elapsed().as_secs_f64();
    println!(
        "  ran           {:.1} s of sound in {took:.2} s: {:.2} ms a frame",
        total as f64 / rate as f64,
        took * 1000.0 / (total as f64 / rate as f64 * 60.0)
    );
    let board = &sound.board;
    let b = &board.bus;
    println!(
        "  ran           {:.1} s: {} instructions, PC {:#08x}, SR {:#06x}; {} of {} bytes from the main board delivered",
        total as f64 / rate as f64,
        board.instructions,
        board.cpu.pc,
        board.cpu.sr(),
        tx.len() - board.link_pending(),
        tx.len()
    );
    for (n, scsp) in b.scsp.iter().enumerate() {
        let c = &scsp.stats;
        let log = scsp.key_log.as_deref().unwrap_or(&[]);
        println!(
            "  SCSP {n}        {} key-ons, {} MIDI bytes in ({} lost), {} out, {} DSP program writes, volume {}",
            c.key_ons,
            c.midi_in,
            c.midi_overflows,
            c.midi_out,
            c.dsp_program_writes,
            scsp.common_reg(0x400) & 0xf
        );
        if !scsp.midi_out.is_empty() {
            let first: Vec<String> = scsp.midi_out.iter().take(16).map(|b| format!("{b:02x}")).collect();
            println!("    its first bytes out: {}", first.join(" "));
        }
        for (when, slot, on, regs) in log.iter().filter(|e| e.2).take(4) {
            let regs: Vec<String> = regs.iter().map(|w| format!("{w:04x}")).collect();
            println!(
                "    {:8.3} s slot {slot:2} {} {}",
                *when as f64 / rate as f64,
                if *on { "on " } else { "off" },
                regs.join(" ")
            );
        }
    }
    println!(
        "  the latch     {:#04x}, written {} times; {} reads of the samples",
        b.latch, b.latch_writes, b.sample_reads
    );
    if let Some(log) = &b.latch_log {
        let mut seen = std::collections::BTreeMap::new();
        for &(pc, v, _) in log {
            *seen.entry((pc, v)).or_insert(0u64) += 1;
        }
        let mut starts = std::collections::BTreeSet::new();
        for &(_, v, first) in log {
            if first != 0 {
                starts.insert((v & 0xf0, first));
            }
        }
        for (v, first) in starts {
            println!("  read first    latch {v:#04x} at {first:#08x}");
        }
        for ((pc, v), n) in seen {
            println!("  latch write   at PC {pc:#08x}: {v:#04x} {n} times");
        }
    }
    if let Some(pages) = &b.sample_pages {
        for ((latch, page), n) in pages {
            println!("  sample reads  latch {latch:#04x} page {page:#08x}: {n}");
        }
    }
    for (&(page, write), &(count, addr, pc)) in &b.unknown {
        println!(
            "  unknown       {page:02x}xxxx {} {count} times, first {addr:#08x} at PC {pc:#08x}",
            if write { "written" } else { "read" }
        );
    }
    if let Some(m) = &sound.music {
        for (when, e) in m.events() {
            println!("    {:8.3} s {e:x?}", *when as f64 / rate as f64);
        }
        for (name, (peak, squares)) in ["sound", "music"].iter().zip(levels) {
            println!("  {name} alone   peak {peak}, RMS {:.0}", (squares / (2 * total).max(1) as f64).sqrt());
        }
    }
    let peak = out.iter().map(|&v| (v as i32).abs()).max().unwrap_or(0);
    let rms = (out.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / out.len().max(1) as f64).sqrt();
    println!("  level         peak {peak}, RMS {rms:.0}");
    if let Some(dir) = wav.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&wav, sound::wav::encode(rate as u32, 2, &out)).map_err(|e| format!("{}: {e}", wav.display()))?;
    println!("  wrote         {}", wav.display());
    Ok(())
}
