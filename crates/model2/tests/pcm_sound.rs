//! The original Model 2 sound board with the games' own programs: what the
//! tune tables point at, and that the music plays (issue #60). Each test
//! skips a game whose ROMs are not in `rom/`.

use romset::RomSet;
use std::path::Path;

fn load(id: &str) -> Option<RomSet> {
    std::env::set_var("REMODEL_ROM_CACHE", "off");
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let game = romset::games::find(id).expect("the manifest");
    let set = RomSet::load(game, &rom, false).ok();
    if set.is_none() {
        eprintln!("skipped: no {id} in rom/");
    }
    set
}

/// Each program's table of sequence tables, one a command's first data byte
/// (`Ax cc nn` plays entry `nn` of table `cc`), and how many it has (read
/// from the programs' code: docs/hw/model2.md §5).
const TABLES: [(&str, u32, u32); 3] = [("vcop", 0x1cc2, 36), ("daytona", 0x2bc6, 35), ("desert", 0x1d36, 5)];

#[test]
fn every_sequence_starts_on_a_status_byte() {
    let mut failed = Vec::new();
    for (id, table, commands) in TABLES {
        let Some(roms) = load(id) else { continue };
        let program = roms.sound_program();
        // The board's view: the image repeats through the first megabyte.
        let byte = |a: u32| program[a as usize % program.len()] as u32;
        let long = |a: u32| byte(a) << 24 | byte(a + 1) << 16 | byte(a + 2) << 8 | byte(a + 3);
        let mut tables: Vec<(u32, u32)> = Vec::new();
        for c in 0..commands {
            let t = long(table + 4 * c);
            if tables.iter().all(|&(seen, _)| seen != t) {
                tables.push((t, c));
            }
        }
        let (mut checked, mut bad) = (0, Vec::new());
        for (t, command) in tables {
            let last = byte(t) << 8 | byte(t + 1);
            for n in 0..=last {
                let entry = long(t + 2 + 4 * n);
                if entry >= 0x10_0000 {
                    continue; // unused
                }
                // Bit 7 of the flags: the sequence follows them. Else a
                // pointer to it, 4 bytes in.
                let start = if byte(entry) & 0x80 != 0 { entry + 1 } else { long(entry + 4) };
                if start >= 0x10_0000 {
                    continue; // unused
                }
                checked += 1;
                if !(0x80..0xf0).contains(&byte(start)) {
                    bad.push(format!("{command:02x}/{n:02x} at {start:#07x}"));
                }
            }
        }
        assert!(checked > 100, "{id}: only {checked} entries read");
        if !bad.is_empty() {
            failed.push(format!("{id}: {} of {checked} do not start on a status byte: {}", bad.len(), bad.join(", ")));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// A booted board, as the host leaves it before it asks for a tune.
fn booted(roms: &RomSet) -> sound::PcmBoard {
    use romset::Role;
    let mut b =
        sound::PcmBoard::new(roms.sound_program(), roms.multipcm(Role::MultiPcmA), roms.multipcm(Role::MultiPcmB));
    let mut out = Vec::new();
    b.run(44_100, &mut out);
    send(&mut b, &[0xf8, 0xf8, 0xff]);
    b.run(2 * 44_100, &mut out);
    send(&mut b, &[0xae, 0x1f, 0x00]);
    b.run(44_100, &mut out);
    b
}

fn send(b: &mut sound::PcmBoard, bytes: &[u8]) {
    bytes.iter().for_each(|&x| b.midi_in(x));
}

/// Virtua Cop's stage 2 music (`ae 1f 0c`) with the host's next command
/// (`be 21 02`) arriving at different times after it: the program stays in
/// its ROM and RAM.
#[test]
fn vcop_stage_2_music_does_not_derail_the_sound_cpu() {
    let Some(roms) = load("vcop") else { return };
    let mut failed = Vec::new();
    for delay in [0, 1, 2, 5, 10, 20, 50, 100, 147, 200, 300, 500, 767, 1000, 2000, 5000] {
        let mut b = booted(&roms);
        let mut out = Vec::new();
        send(&mut b, &[0xae, 0x1f, 0x0c]);
        b.run(delay, &mut out);
        send(&mut b, &[0xbe, 0x21, 0x02]);
        b.run(3 * 44_100, &mut out);
        if b.bus.stats.unmapped_reads + b.bus.stats.unmapped_writes != 0 {
            failed.push(delay);
        }
    }
    assert!(failed.is_empty(), "derailed with the next command {failed:?} samples later");
}

/// The mix's RMS (of 32767) each second of frames `from..to` of a scripted run.
fn levels(roms: &RomSet, input: &str, from: u64, to: u64) -> Vec<f64> {
    let mut m = model2::Machine::new(roms);
    m.enable_jit(model2::jit::Config::default()).expect("the JIT");
    let script = model2::input::InputScript::parse(input, &roms.game.controls).expect("the script");
    let mut live = model2::audio::Live::new(roms);
    let (mut pcm, mut start, mut last) = (Vec::new(), None, 0);
    while m.frames < to {
        m.run_slice(u64::MAX).expect("the game runs");
        live.run(&mut m.bus, &mut pcm);
        if m.frames != last {
            last = m.frames;
            script.apply(m.frames, &mut m.bus);
            if m.frames >= from && start.is_none() {
                start = Some(pcm.len());
            }
        }
    }
    pcm[start.expect("the run reaches the window")..]
        .chunks(2 * model2::audio::RATE as usize)
        .filter(|c| c.len() == 2 * model2::audio::RATE as usize)
        .map(|c| (c.iter().map(|&v| (v as f64).powi(2)).sum::<f64>() / c.len() as f64).sqrt())
        .collect()
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

#[test]
fn vcop_stage_2_has_sound_like_stage_1() {
    let Some(roms) = load("vcop") else { return };
    // Coin, start, then STAGE SELECT shot at stage 1's or stage 2's panel.
    let play = |x: u32| {
        let input = format!(
            "coin1@1100-1104,start@1300-1304,gun1={x}:190@1350-1420,trigger1@1400-1404,\
             gun1=248:170@1450-2400,trigger1@1600-2400/20"
        );
        levels(&roms, &input, 1700, 2350)
    };
    let (one, two) = (play(95), play(250));
    let show = |v: &[f64]| v.iter().map(|x| format!("{x:.0}")).collect::<Vec<_>>().join(" ");
    assert!(
        two.iter().all(|&x| x > 200.0) && mean(&two) > mean(&one) / 2.0,
        "RMS a second: stage 1 [{}], stage 2 [{}]",
        show(&one),
        show(&two)
    );
}

/// Desert Tank has one program chip: its race sounds as it did.
#[test]
fn desert_race_has_sound() {
    let Some(roms) = load("desert") else { return };
    let got = levels(&roms, "coin-start", 1500, 3600);
    assert!(mean(&got) > 500.0, "RMS a second: {got:.0?}");
}
