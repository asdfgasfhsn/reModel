use super::*;
use crate::bus::Board;
use crate::rom::{Roms, Set};
use crate::{bus, FRAME_PERIOD};
use ppc::cpu::Bus as _;
use sound::m3_board;
use std::path::{Path, PathBuf};

fn dform(op: u32, d: u32, a: u32, imm: i32) -> u32 {
    (op << 26) | (d << 21) | (a << 16) | (imm as u32 & 0xffff)
}
fn mtspr(spr: u32, r: u32) -> u32 {
    (31 << 26) | (r << 21) | (((spr & 0x1f) << 5 | spr >> 5) << 11) | (467 << 1)
}
const RFI: u32 = (19 << 26) | (50 << 1);
const DEC: u32 = 22;
const LBZ: u32 = 34;
const STB: u32 = 38;
const STW: u32 = 36;
const ADDI: u32 = 14;
const ORI: u32 = 24;

/// A program that counts the frames' interrupts and the decrementer's
/// in RAM and waits between them in a loop, as the games do: a machine
/// on it, its code where the reset vector and the handlers are.
fn machine() -> Machine {
    let main = [
        dform(15, 3, 0, 0xf010u32 as i16 as i32),
        dform(ADDI, 4, 0, i32::from(bus::IRQ_FRAME)),
        dform(STB, 4, 3, 0x14),
        dform(15, 5, 0, 0xf118u32 as i16 as i32),
        dform(15, 6, 0, 0x0200),
        dform(ADDI, 9, 0, 0x1000),
        dform(15, 14, 0, 1),
        mtspr(DEC, 14),
        (31 << 26) | (7 << 21) | (83 << 1),
        dform(ORI, 7, 7, 0x8000u32 as i16 as i32),
        (31 << 26) | (7 << 21) | (146 << 1),
        dform(ADDI, 11, 11, 1),
        dform(STW, 11, 9, 0x80),
        dform(LBZ, 3, 9, 0x40),
        dform(LBZ, 4, 9, 0x40),
        (31 << 26) | (4 << 16) | (3 << 11),
        (16 << 26) | (12 << 21) | (2 << 16) | (-8i32 as u32 & 0xfffc),
        (18 << 26) | (-24i32 as u32 & 0x03ff_fffc),
    ];
    let frame = [dform(LBZ, 12, 9, 0x40), dform(ADDI, 12, 12, 1), dform(STB, 12, 9, 0x40), dform(STW, 6, 5, 0x10), RFI];
    let decrementer = [dform(ADDI, 13, 13, 1), mtspr(DEC, 14), RFI];
    let mut program = vec![0; 2 << 20];
    for (vector, code) in [(0x100, &main[..]), (0x500, &frame[..]), (0x900, &decrementer[..])] {
        let at = program.len() - 0x10_0000 + vector;
        for (k, w) in code.iter().enumerate() {
            program[at + 4 * k..at + 4 * k + 4].copy_from_slice(&w.to_be_bytes());
        }
    }
    Machine::new(Roms::program_only(program))
}

/// Put something in each device a state keeps, as a game would.
fn poke(m: &mut Machine) {
    let b = &mut m.bus;
    b.write32(0xf100_0000, 0x1234_5678); // the 2D device's memory
    b.write8(bus::BANK_REGISTER, 0x05);
    b.write8(bus::RAM2 + 7, 0x77);
    b.write32(bus::PCI_ADDRESS, 0x8000_6810u32.swap_bytes());
    b.write32(0x8c00_0010, 0xcafe_f00d); // the 3D hardware's first memory
    b.write8(bus::CLOCK, 3);
    b.inputs.dials[1] = 0x42;
}

#[test]
fn a_state_goes_on_as_the_machine_it_was_taken_from() {
    for jit in [false, true] {
        let mut a = machine();
        poke(&mut a);
        if jit {
            a.set_jit(true, false).unwrap();
        }
        a.run(3 * FRAME_PERIOD + 12_345).unwrap();
        let saved = a.save_state();
        a.run(5 * FRAME_PERIOD + 777).unwrap();
        // A new machine, and one that ran on another way first, its
        // JIT with blocks from the RAM it had.
        for warm in [false, true] {
            let mut b = machine();
            if jit {
                b.set_jit(true, false).unwrap();
            }
            if warm {
                b.run(7 * FRAME_PERIOD).unwrap();
                b.bus.write32(0x1000, 0xffff_ffff);
            }
            b.load_state(&saved).unwrap();
            b.run(5 * FRAME_PERIOD + 777).unwrap();
            assert!(b.cpu.icount == a.cpu.icount && b.cpu.same_but_icount(&a.cpu), "jit {jit}, warm {warm}");
            assert_eq!((b.frames, b.hash()), (a.frames, a.hash()), "jit {jit}, warm {warm}");
            assert_eq!(b.save_state(), a.save_state());
        }
        assert!(a.frames == 8 && a.cpu.gpr[11] > 5, "{} frames, {} counted", a.frames, a.cpu.gpr[11]);
    }
}

#[test]
fn every_device_comes_back_as_it_was() {
    let mut a = machine();
    poke(&mut a);
    a.run(FRAME_PERIOD).unwrap();
    let saved = a.save_state();
    let mut b = machine();
    b.load_state(&saved).unwrap();
    assert_eq!(b.save_state(), saved);
    assert_eq!(b.hash(), a.hash());
    assert_eq!((b.bus.bank, b.bus.ram2[7], b.bus.inputs.dials[1]), (a.bus.bank, 0x77, 0x42));
    assert_eq!(b.bus.pci13.read(0x8c00_0010, 4), Some(0xcafe_f00d));
    // Cut short, or with more after it, it is refused.
    assert!(machine().load_state(&saved[..saved.len() - 1]).is_err());
    assert!(machine().load_state(&[&saved[..], &[0]].concat()).is_err());
}

fn vf3a() -> Identity {
    Identity { set: "vf3a".into(), board: Board::First, program: 0x0123_4567_89ab_cdef, net: false }
}

#[test]
fn a_file_says_its_format_and_what_it_is_of() {
    set_made_by(TEST_VERSION);
    let id = vf3a();
    let file = encode(&id, &[1, 2, 3], Some(&[4, 5]), &[]);
    let lines = format!(
        "REMODEL-M3-STATE-2\nmade-by v9.9.9-test\nset vf3a\nboard first\nprogram 0123456789abcdef\nmachine {MACHINE}\n"
    );
    assert!(file.starts_with(lines.as_bytes()));
    let body = &file[lines.len()..];
    let f = decode(&file, &id).unwrap();
    assert_eq!((f.machine, f.sound, f.made_by.as_deref()), (vec![1, 2, 3], Some(vec![4, 5]), Some("v9.9.9-test")));
    assert_eq!(decode(&encode(&id, &[1], None, &[]), &id).unwrap().sound, None);
    // Of another set, board or program.
    let scud = Identity { set: "scud".into(), ..vf3a() };
    assert_eq!(decode(&file, &scud).unwrap_err(), romset::catalogue::another_version("vf3a", "scud"));
    let later = Identity { board: Board::Later, ..vf3a() };
    assert!(decode(&file, &later).unwrap_err().contains("on the first board"));
    let other = Identity { program: 1, ..vf3a() };
    assert!(decode(&file, &other).unwrap_err().contains("another program"));
    // A format 1 file (the set's line only) is of machine format 1: older
    // than this build's.
    let one = [&b"REMODEL-M3-STATE-1\nvf3a\n"[..], body].concat();
    assert!(decode(&one, &id).unwrap_err().contains("its format 1 is not loaded by this version"));
    // A newer file format, or a machine format other than this build's.
    let newer = [&b"REMODEL-M3-STATE-5\nmade-by v10.0.0\nwhatever\n"[..], body].concat();
    let e = decode(&newer, &id).unwrap_err();
    assert!(e.contains("made by reModel 10.0.0 with format 5") && e.contains("update reModel"), "{e}");
    let with = |machine: &str| [lines.replace(&format!("machine {MACHINE}"), machine).as_bytes(), body].concat();
    let e = decode(&with("machine 0"), &id).unwrap_err();
    assert!(
        e.contains("from an older reModel (reModel 9.9.9-test): its format 0 is not loaded by this version"),
        "{e}"
    );
    let next = format!("machine {}", MACHINE + 1);
    assert!(decode(&with(&next), &id).unwrap_err().contains(&format!("machine format {}", MACHINE + 1)));
    // Not a state, its lines cut short, its body damaged or cut short.
    assert!(decode(b"REMODEL-STATE-7\n", &id).unwrap_err().contains("not a reModel Model 3"));
    assert!(decode(b"", &id).unwrap_err().contains("not a reModel Model 3"));
    assert!(decode(&file[..40], &id).unwrap_err().contains("damaged"));
    assert!(decode(&file[..file.len() - 3], &id).unwrap_err().contains("damaged"));
    let mut bad = file.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert!(decode(&bad, &id).unwrap_err().contains("damaged"));
    // Every cut of a file is refused with a message, never a panic.
    for n in 0..file.len() {
        assert!(decode(&file[..n], &id).is_err(), "{n}");
    }
    // Its header alone says what a list of saves shows (`info`).
    let i = info(&file[..lines.len()]).unwrap();
    assert_eq!(
        (i.format, i.made_by.as_deref(), i.set.as_deref(), i.loads),
        (2, Some("v9.9.9-test"), Some("vf3a"), true)
    );
    assert!(!info(&with(&next)).unwrap().loads);
    assert!(info(&one).is_some_and(|i| !i.loads && i.made_by.is_none()));
    assert!(info(&newer).is_some_and(|i| !i.loads));
    assert!(info(b"REMODEL-STATE-7\n").is_none());
}

/// A state made with cheats on is format 3 and says their names, which
/// `info` and `decode` read back; one made with none is format 2 as before,
/// and says none.
#[test]
fn a_state_made_with_cheats_on_is_marked_and_one_without_is_as_before() {
    set_made_by(TEST_VERSION);
    let id = vf3a();
    let plain = encode(&id, &[1, 2, 3], None, &[]);
    assert!(plain.starts_with(b"REMODEL-M3-STATE-2\n"));
    assert!(!plain.windows(7).any(|w| w == b"cheats "));
    let f = decode(&plain, &id).unwrap();
    assert!(f.cheats.is_empty());
    assert!(info(&plain[..plain.len().min(200)]).unwrap().cheats.is_empty());
    let marked = encode(&id, &[1, 2, 3], None, &["hold-clock", "free"]);
    let lines = format!(
        "REMODEL-M3-STATE-3\nmade-by v9.9.9-test\nset vf3a\nboard first\nprogram 0123456789abcdef\nmachine {MACHINE}\n\
         cheats hold-clock,free\n"
    );
    assert!(marked.starts_with(lines.as_bytes()));
    let f = decode(&marked, &id).unwrap();
    assert_eq!((f.machine, f.cheats), (vec![1, 2, 3], vec!["hold-clock".to_string(), "free".to_string()]));
    let i = info(&marked[..lines.len()]).unwrap();
    assert_eq!((i.format, i.loads, i.cheats), (3, true, vec!["hold-clock".to_string(), "free".to_string()]));
    // The same machine state either way.
    assert_eq!(&marked[lines.len()..], &plain[lines.len() - "cheats hold-clock,free\n".len()..]);
    // A format 3 file without its cheats line is damaged.
    let cut = [&marked[..lines.len() - "cheats hold-clock,free\n".len()], &marked[lines.len()..]].concat();
    assert!(decode(&cut, &id).unwrap_err().contains("cheats"));
}

/// A machine with the network board saves it after the rest, in a file
/// of format 4 that says so; it loads only into a machine with one. One
/// without saves as before.
#[test]
fn a_state_with_the_network_board_keeps_it_and_says_so() {
    set_made_by(TEST_VERSION);
    let mut a = machine();
    poke(&mut a);
    let without = {
        let mut m = machine();
        poke(&mut m);
        m.run(2 * FRAME_PERIOD).unwrap();
        m.save_state()
    };
    a.set_net_board(true);
    let net = a.bus.net.as_mut().unwrap();
    net.set_register(crate::netboard::RESET, 1);
    net.set_register(crate::netboard::COMMAND, 0xf000);
    // `scud`'s block size, as its library sets it.
    net.write(crate::netboard::PROGRAM + 0x808, 4, 0x0004_0000);
    net.write(crate::netboard::SHARED + 0x104, 4, 0x0bad_cafe);
    a.run(2 * FRAME_PERIOD).unwrap();
    let saved = a.save_state();
    assert_eq!(&saved[..without.len()], &without[..], "the rest as without it");
    assert!(saved.len() > without.len());
    let mut b = machine();
    b.set_net_board(true);
    b.load_state(&saved).unwrap();
    assert_eq!(b.save_state(), saved);
    assert_eq!(b.hash(), a.hash());
    assert_eq!(b.bus.read32(crate::netboard::SHARED + 0x504), 0x0bad_cafe);
    let mut c = machine();
    c.load_state(&saved).unwrap_err();
    // The hash takes it in: a machine without, else the same, differs.
    c.load_state(&without).unwrap();
    assert_ne!(c.hash(), a.hash());

    let id = Identity { net: true, ..vf3a() };
    let file = encode(&id, &[1, 2], None, &["free"]);
    let lines = format!(
        "REMODEL-M3-STATE-4\nmade-by v9.9.9-test\nset vf3a\nboard first\nprogram 0123456789abcdef\nmachine {MACHINE}\n\
         cheats free\nnet-board on\n"
    );
    assert!(file.starts_with(lines.as_bytes()));
    let f = decode(&file, &id).unwrap();
    assert_eq!((f.machine, f.cheats), (vec![1, 2], vec!["free".to_string()]));
    let bare = format!(
        "REMODEL-M3-STATE-4\nmade-by v9.9.9-test\nset vf3a\nboard first\nprogram 0123456789abcdef\nmachine {MACHINE}\nnet-board on\n"
    );
    assert!(encode(&id, &[1], None, &[]).starts_with(bare.as_bytes()));
    assert!(decode(&file, &vf3a()).unwrap_err().contains("with the network board"));
    assert!(decode(&encode(&vf3a(), &[1], None, &[]), &id).unwrap_err().contains("without the network board"));
    assert!(info(&file[..lines.len()]).is_some_and(|i| i.loads && i.format == 4));
}

/// The golden files' folder.
fn golden(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("golden").join(name)
}

/// Sound boards with zeroed chips (the music board's program says which
/// board it is for), sent a few bytes and run a little.
fn boards(dsb2: bool) -> audio::Sound {
    let mut program = vec![0u8; 0x2_0000];
    if dsb2 {
        program[..2].copy_from_slice(&[0xf0, 0x00]);
    }
    let music = audio::Music::new(&program, vec![0; 0x1_0000]);
    let mut s = audio::Sound::of(m3_board::Board::new(vec![0; 0x8_0000], vec![0; 0x10_0000]), Some(music), 0.0);
    s.set_diagnostics(false);
    let mut out = Vec::new();
    for byte in [0xa0, 0x01, 0x02, 0x7f] {
        s.midi_in(byte);
        s.run(200, &mut out);
    }
    s
}

/// The golden state's machine: the small program, its devices poked, a
/// few frames in. Nothing of a game's is in it.
fn golden_machine() -> Machine {
    let mut m = machine();
    poke(&mut m);
    m.run(3 * FRAME_PERIOD + 12_345).unwrap();
    m
}

/// The committed state file of this build's [`MACHINE`] format
/// (`golden/state-N.save`, with the DSB2's sound boards; `dsb1-N.state`
/// the DSB1's, zlib-compressed) loads, and is what a machine and boards
/// made now save: a change to what a state holds fails here until
/// [`MACHINE`] is bumped and the new format's files made
/// (`REMODEL_BLESS=1 make m3-test`), and the old files are then refused
/// with a message. A change that only makes the small program run
/// otherwise fails the second check too: it wants the files made again,
/// at the same format, once it is sure no field changed.
#[test]
fn the_golden_states_load_and_are_what_a_machine_saves_now() {
    set_made_by(TEST_VERSION);
    let m = golden_machine();
    let id = Identity::of("golden", &m);
    let (dsb2, dsb1) = (state::to_bytes(&boards(true)), state::to_bytes(&boards(false)));
    let (path, path1) = (golden(&format!("state-{MACHINE}.save")), golden(&format!("dsb1-{MACHINE}.state")));
    if std::env::var_os("REMODEL_BLESS").is_some() {
        std::fs::write(&path, encode(&id, &m.save_state(), Some(&dsb2), &[])).unwrap();
        std::fs::write(&path1, png::zlib::compress(&dsb1)).unwrap();
    }
    let bump =
        "a change to what a state holds wants MACHINE bumped and new golden files (docs/hw/model3.md, \"Save states\")";
    let read = |p: &Path| std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}: {bump}", p.display()));
    let file = decode(&read(&path), &id).unwrap_or_else(|e| panic!("{e}: {bump}"));
    let mut b = machine();
    b.load_state(&file.machine).unwrap_or_else(|e| panic!("the golden state does not load ({e}): {bump}"));
    assert_eq!(b.save_state(), file.machine, "{bump}");
    assert_eq!((b.frames, b.bus.ram2[7], b.bus.inputs.dials[1], b.bus.bank), (3, 0x77, 0x42, 0x02), "{bump}");
    assert_eq!(b.bus.pci13.read(0x8c00_0010, 4), Some(0xcafe_f00d), "{bump}");
    let sounds = [
        (file.sound.expect("the sound boards"), true, &dsb2),
        (png::zlib::decompress(&read(&path1)).unwrap(), false, &dsb1),
    ];
    for (saved, is_dsb2, now) in sounds {
        let mut s = boards(is_dsb2);
        let mut r = state::Reader::new(&saved);
        s.load(&mut r).unwrap_or_else(|e| panic!("the golden sound boards' state does not load ({e}): {bump}"));
        assert!(r.done(), "{bump}");
        assert_eq!(state::to_bytes(&s), saved, "{bump}");
        assert!(saved == *now, "the golden sound boards run otherwise now: {bump}, or the files made again");
    }
    assert_eq!(file.machine, m.save_state(), "the golden machine runs otherwise now: {bump}, or the files made again");
    // Files of the formats before are refused with a message.
    for old in (1..=MACHINE).filter(|&n| n < MACHINE) {
        let e = decode(&read(&golden(&format!("state-{old}.save"))), &id).unwrap_err();
        assert!(e.contains("from an older reModel"), "{e}");
    }
}

/// A state whose memories are not the board's size, or whose next dial is
/// none there is, is refused, and the machine still loads its own.
#[test]
fn a_state_that_does_not_fit_the_board_is_refused() {
    let mut m = machine();
    let own = m.save_state();
    let refused = |m: &mut Machine, spoil: &dyn Fn(&mut Machine)| {
        let mut other = machine();
        spoil(&mut other);
        assert!(m.load_state(&other.save_state()).unwrap_err().contains("does not fit"));
        m.load_state(&own).unwrap();
        assert_eq!(m.save_state(), own);
    };
    refused(&mut m, &|o| o.bus.ram.truncate(16));
    refused(&mut m, &|o| o.bus.ram2.push(0));
    refused(&mut m, &|o| o.bus.memories()[2].truncate(4));
    refused(&mut m, &|o| o.bus.inputs.spoil_dial());
}

/// A set's own sound board, and its music board, with what the game
/// sends them a frame at a time: saved, and loaded into boards just
/// made, they go on to the same samples and state. (Skipped without the
/// ROMs. The games' sounds start later, 830 frames in and more: that the
/// boards go on alike with sound playing was checked in the window, with
/// `--quick-save-at` and `--quick-load-at`, docs/hw/model3.md.)
#[test]
fn sound_boards_go_on_from_a_state_to_the_same_samples() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    for (name, parents, frames) in [("scudj", vec!["scud".to_string()], 200), ("srally2", vec![], 200)] {
        let Ok(set) = Set::open(&dir, name, &parents) else { continue };
        let mut m = Machine::new(Roms::load(&set).unwrap());
        m.set_jit(true, false).unwrap();
        m.bus.serial.log = Some(Vec::new());
        let boards = || {
            let mut s = audio::Sound::new(&set).unwrap();
            s.set_diagnostics(false);
            s
        };
        let (mut a, mut b) = (boards(), None);
        let (mut x, mut y) = (Vec::new(), Vec::new());
        for frame in 0..frames + 40 {
            m.run_frame().unwrap();
            let sent: Vec<u8> = m.bus.serial.log.as_mut().map(std::mem::take).unwrap().iter().map(|s| s.1).collect();
            if frame == frames {
                let mut loaded = boards();
                loaded.load(&mut state::Reader::new(&state::to_bytes(&a))).unwrap();
                b = Some(loaded);
            }
            sent.iter().for_each(|&byte| a.midi_in(byte));
            a.run(735, &mut x);
            if let Some(b) = &mut b {
                sent.iter().for_each(|&byte| b.midi_in(byte));
                b.run(735, &mut y);
            }
        }
        let after = &x[x.len() - y.len()..];
        assert!(after == y, "{name}: the samples after the state differ");
        assert_eq!(state::to_bytes(b.as_ref().unwrap()), state::to_bytes(&a), "{name}");
    }
}

/// `vf3a` from its start-up tests into its first frames, on the JIT:
/// a state taken on the way goes on in a new machine as the one it was
/// taken from does. (Skipped without the ROMs.)
#[test]
fn vf3a_goes_on_from_a_state() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let Ok(set) = Set::open(&dir, "vf3a", &[]) else { return };
    let mut a = Machine::new(Roms::load(&set).unwrap());
    a.set_jit(true, false).unwrap();
    a.run(60_000_000).unwrap();
    let saved = a.save_state();
    a.run(40_000_000).unwrap();
    let mut b = Machine::new(Roms::load(&set).unwrap());
    b.set_jit(true, false).unwrap();
    b.load_state(&saved).unwrap();
    b.run(40_000_000).unwrap();
    assert_eq!((b.cpu.icount, b.frames, b.hash()), (a.cpu.icount, a.frames, a.hash()));
}
