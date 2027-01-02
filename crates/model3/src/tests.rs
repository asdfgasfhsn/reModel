use crate::bus::{
    bank_of, Board, Bus, Kind, BANK_REGISTER, BANK_WINDOW, BUS_WAIT, CLOCK_SECOND, CONTROL, CONTROL_CLK, CONTROL_CS,
    CONTROL_DI, DATA_ROM, GEOMETRY_TICKS, INPUTS, INPUTS_DO, IRQ_ENABLE, IRQ_FRAME, IRQ_GEOMETRY, IRQ_SCSI, IRQ_SERIAL,
    IRQ_STATUS, PCI_ADDRESS, PCI_DATA, RAM2, RAM_SIZE, SCRIPT_STEP, VIDEO_IRQ_ACK, WINDOW,
};
use crate::rom::{self, Chip, Roms, Set, DATA_CHIP, DATA_GROUP};
use crate::scan::{self, State, Tap};
use crate::scsi::{self, Instruction};
use crate::{clock, dma, draw, pages, pci13, scene, tiles, Machine, FLIP_AT, FRAME_PERIOD};
use ppc::cpu::Bus as _;
use romset::zip::Zip;
use std::path::Path;
use std::sync::Arc;

// ------------------------------------------------------------ helpers

/// `swtrilgy`'s music chips have the program's and the samples' socket
/// numbers (18, 20, 22, 24), the second two their size too: they are told
/// by the music in them, whichever the zip lists first.
#[test]
fn music_chips_with_the_programs_sockets_are_told_by_the_music_in_them() {
    // Silent frames of 384 kbit/s at 44.1 kHz, the first a piece in, as
    // where the chip before ends in the middle of a frame.
    let mpeg = |n: u8| {
        let frame = [&[0xff, 0xfd, 0xe0, 0x00][..], &vec![n; 1249]].concat();
        [vec![n; 100], frame.repeat(17)].concat()
    };
    assert!(rom::holds_mpeg(&mpeg(1)) && !rom::holds_mpeg(&mpeg(1)[..15 * 1253]));
    assert!(!rom::holds_mpeg(&[0xff; 4096]) && !rom::holds_mpeg(&[]));
    let chip = |n: u8| vec![n; 64];
    let files = [
        ("epr-0.2", vec![0xf0; 128 << 10]),
        ("epr-1.17", chip(17)),
        ("mpr-1.18", mpeg(1)),
        ("epr-2.18", chip(18)),
        ("epr-3.19", chip(19)),
        ("epr-4.20", chip(20)),
        ("mpr-2.20", mpeg(2)),
        ("epr-5.21", chip(21)),
        ("mpr-5.22", chip(22)),
        ("mpr-3.22", mpeg(3)),
        ("mpr-4.24", mpeg(4)),
        ("mpr-6.24", chip(24)),
    ];
    let set = Set::from_zips("s", vec![("s".into(), zip(&files))]);
    let program = set.program_chips().unwrap();
    assert_eq!(program.each_ref().map(|c| c.data[0]), [17, 18, 19, 20]);
    assert_eq!(rom::sound(&set).unwrap().1, [chip(22), chip(24)].concat());
    assert_eq!(rom::music(&set).unwrap().unwrap().mpeg, [mpeg(1), mpeg(2), mpeg(3), mpeg(4)].concat());
    let short = Set::from_zips("s", vec![("s".into(), zip(&files[..10]))]);
    assert!(rom::music(&short).unwrap_err().contains("socket 24"));
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *t = c;
    }
    !data.iter().fold(!0u32, |c, &b| table[((c ^ u32::from(b)) & 0xff) as usize] ^ (c >> 8))
}

/// A zip of stored members.
fn zip(members: &[(&str, Vec<u8>)]) -> Zip {
    let (mut out, mut dir) = (Vec::new(), Vec::new());
    for (name, data) in members {
        let (at, crc, len) = (out.len() as u32, crc32(data), data.len() as u32);
        let mut common = Vec::new();
        common.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]); // version, flags, stored, time, date
        common.extend_from_slice(&crc.to_le_bytes());
        common.extend_from_slice(&len.to_le_bytes());
        common.extend_from_slice(&len.to_le_bytes());
        common.extend_from_slice(&(name.len() as u16).to_le_bytes());
        common.extend_from_slice(&[0, 0]); // extra
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&common);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        dir.extend_from_slice(b"PK\x01\x02");
        dir.extend_from_slice(&[20, 0]); // made by
        dir.extend_from_slice(&common);
        dir.extend_from_slice(&[0; 10]); // comment, disk, attributes
        dir.extend_from_slice(&at.to_le_bytes());
        dir.extend_from_slice(name.as_bytes());
    }
    let (at, len, n) = (out.len() as u32, dir.len() as u32, members.len() as u16);
    out.extend_from_slice(&dir);
    out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&at.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    Zip::parse(out).unwrap()
}

fn chip(fill: u8, size: usize) -> Vec<u8> {
    vec![fill; size]
}

/// A program image of `size` bytes with `code` at the reset vector.
fn program(size: usize, code: &[u32]) -> Vec<u8> {
    let mut p = vec![0; size];
    place(&mut p, 0x100, code);
    p
}

/// Put `code` at exception vector `vector` of a program image.
fn place(image: &mut [u8], vector: usize, code: &[u32]) {
    let at = image.len() - 0x10_0000 + vector;
    for (k, w) in code.iter().enumerate() {
        image[at + 4 * k..at + 4 * k + 4].copy_from_slice(&w.to_be_bytes());
    }
}

fn dform(op: u32, d: u32, a: u32, imm: i32) -> u32 {
    (op << 26) | (d << 21) | (a << 16) | (imm as u32 & 0xffff)
}

fn lis(d: u32, imm: i32) -> u32 {
    dform(15, d, 0, imm)
}

fn li(d: u32, imm: i32) -> u32 {
    dform(14, d, 0, imm)
}

const ADDI: u32 = 14;
const ORI: u32 = 24;
/// `mtmsr rS`, `mfmsr rD` and `rfi`.
fn mtmsr(r: u32) -> u32 {
    (31 << 26) | (r << 21) | (146 << 1)
}
fn mfmsr(r: u32) -> u32 {
    (31 << 26) | (r << 21) | (83 << 1)
}
const RFI: u32 = (19 << 26) | (50 << 1);
const STB: u32 = 38;
const LWZ: u32 = 32;
const STW: u32 = 36;
/// `b .`
const HANG: u32 = 0x4800_0000;

/// What selects `bank`, the banks counted through the sockets in order:
/// the number, inverted.
fn bank_value(bank: u8) -> u8 {
    !bank
}

/// What the games' routine writes for the bank number it is given: the
/// number's three bits rotated left by one, inverted.
fn game_bank_value(number: u8) -> u8 {
    !(((number << 1) | (number >> 2)) & 7)
}

// ------------------------------------------------------------ ROM loading

#[test]
fn a_chips_socket_is_its_extension() {
    assert_eq!(rom::socket("epr19227a.17"), Some(17));
    assert_eq!(rom::socket("epr-19610.17a"), Some(17));
    assert_eq!(rom::socket("mpr-19658.01"), Some(1));
    assert_eq!(rom::socket("mpr-19193.1"), Some(1));
    assert_eq!(rom::socket("some.thing.20"), Some(20));
    for other in ["readme.txt", "mpr-19658", "a.bin", "a.1ab", "a.", "a.b2"] {
        assert_eq!(rom::socket(other), None, "{other}");
    }
}

/// The last chip is the most significant 16 bits of a 64-bit word, and a
/// chip's 16-bit word is kept low byte first.
#[test]
fn four_chips_are_lanes_of_a_64_bit_word() {
    let lane = |n: u8| Chip { name: String::new(), data: vec![n, n | 0x80, n + 0x10, (n + 0x10) | 0x80] };
    let image = rom::interleave(&[lane(1), lane(2), lane(3), lane(4)]);
    assert_eq!(
        image,
        [0x84, 4, 0x83, 3, 0x82, 2, 0x81, 1, 0x94, 0x14, 0x93, 0x13, 0x92, 0x12, 0x91, 0x11],
        "big-endian 64-bit words, socket order 4 3 2 1"
    );
}

#[test]
fn a_set_takes_its_chips_by_socket_and_borrows_from_its_parent() {
    let parent = zip(&[
        ("p.17", chip(0x17, 8)),
        ("p.18", chip(0x18, 8)),
        ("p.19", chip(0x19, 8)),
        ("p.20", chip(0x20, 8)),
        ("d.1", chip(1, DATA_CHIP)),
        ("d.02", chip(2, DATA_CHIP)),
        ("d.3", chip(3, DATA_CHIP)),
        ("d.4", chip(4, DATA_CHIP)),
        // Another chip in socket 2, of another size: not the data ROM's.
        ("small.2", chip(9, 64)),
        ("notes.txt", chip(0, 4)),
    ]);
    let child = zip(&[("c.17a", chip(0xa7, 8)), ("c.18a", chip(0xa8, 8))]);
    let set = Set::from_zips("child", vec![("child".into(), child), ("parent".into(), parent)]);
    assert_eq!(set.chips().iter().map(|c| c.0).collect::<Vec<_>>(), [17, 18], "the set's own chips");
    let roms = Roms::load(&set).unwrap();
    assert_eq!(roms.program.len(), 32, "four 8-byte chips");
    assert_eq!(
        roms.program[..8],
        [0x20, 0x20, 0x19, 0x19, 0xa8, 0xa8, 0xa7, 0xa7],
        "the child's 17 and 18, the parent's 19 and 20"
    );
    assert_eq!(roms.names[&17], "c.17a");
    assert_eq!(roms.names[&2], "d.02");
    let d = roms.data[0].as_ref().unwrap();
    assert_eq!((d.len(), &d[..8]), (DATA_GROUP, &[4, 4, 3, 3, 2, 2, 1, 1][..]));
    assert!(roms.data[1..].iter().all(Option::is_none), "no chips, no group");
    // A zip with its parent's chips beside its own: the ones the parent
    // also has, by name, are the parent's. Without the parent named
    // there is no telling them apart.
    let merged = || zip(&[("c.17a", chip(0xa7, 8)), ("p.17", chip(0x17, 8)), ("p.18", chip(0x18, 8))]);
    let parent = || zip(&[("p.17", chip(0x17, 8)), ("p.18", chip(0x18, 8))]);
    let set = Set::from_zips("merged", vec![("merged".into(), merged()), ("parent".into(), parent())]);
    assert_eq!(set.chip(17, None).unwrap().name, "c.17a");
    assert_eq!(set.chip(18, None).unwrap().name, "p.18");
    let alone = Set::from_zips("merged", vec![("merged".into(), merged())]);
    assert!(alone.chip(17, None).unwrap_err().contains("socket 17 has 2 chips"));
}

/// Chips whose names do not end in their sockets are placed by a table of
/// the sets that have them, and a zip of two programs is read as the set
/// it is run as.
#[test]
fn odd_names_and_two_programs_go_by_the_set() {
    let placed = zip(&[("epr-21058a", chip(1, 8)), ("qq.ic17", chip(2, 8))]);
    let set = Set::from_zips("dirtdvlsa", vec![("dirtdvlsa".into(), placed)]);
    assert_eq!(set.chips().iter().map(|c| c.0).collect::<Vec<_>>(), [17]);
    assert_eq!(set.chip(17, None).unwrap().name, "epr-21058a");
    let ecap = Set::from_zips("ecap", vec![("ecap".into(), zip(&[("qq.ic17", chip(2, 8))]))]);
    assert_eq!(ecap.chip(17, None).unwrap().name, "qq.ic17");
    let eca = || {
        zip(&[
            ("epr-22895.17", chip(3, 8)),
            ("epr-22896.18", chip(3, 8)),
            ("epr-22903.17", chip(4, 8)),
            ("epr-22904.18", chip(4, 8)),
        ])
    };
    let world = Set::from_zips("eca", vec![("eca".into(), eca())]);
    assert_eq!(
        (world.chip(17, None).unwrap().name, world.chip(18, None).unwrap().name),
        ("epr-22903.17".into(), "epr-22904.18".into())
    );
    let usa =
        Set::from_zips("ecau", vec![("ecau".into(), zip(&[("epr-22895.17", chip(3, 8))])), ("eca".into(), eca())]);
    assert_eq!(
        (usa.chip(17, None).unwrap().name, usa.chip(18, None).unwrap().name),
        ("epr-22895.17".into(), "epr-22896.18".into())
    );
}

#[test]
fn sets_the_loader_cannot_place_are_refused() {
    let prog = |extra: Vec<(&'static str, Vec<u8>)>| {
        let mut m = vec![("p.17", chip(0, 8)), ("p.18", chip(0, 8)), ("p.19", chip(0, 8)), ("p.20", chip(0, 8))];
        m.extend(extra);
        Set::from_zips("s", vec![("s".into(), zip(&m))])
    };
    let load = |set: Set| Roms::load(&set).err().unwrap();
    assert!(load(prog(vec![("q.17", chip(0, 8))])).contains("socket 17 has 2 chips"));
    assert!(load(prog(vec![("d.5", chip(0, DATA_CHIP))])).contains("sockets 5-8 hold 1 of four"));
    let missing = Set::from_zips("s", vec![("s".into(), zip(&[("p.17", chip(0, 8))]))]);
    assert!(load(missing).contains("no chip for socket 18"));
    let m4 = || chip(0, 4 << 20);
    let big = zip(&[("p.17", m4()), ("p.18", m4()), ("p.19", m4()), ("p.20", m4())]);
    assert!(load(Set::from_zips("s", vec![("s".into(), big)])).contains("a 16 MB program is more than the 8 MB"));
    let uneven = zip(&[("p.17", chip(0, 8)), ("p.18", chip(0, 8)), ("p.19", chip(0, 16)), ("p.20", chip(0, 8))]);
    assert!(load(Set::from_zips("s", vec![("s".into(), uneven)])).contains("not one power-of-two size"));
}

/// `daytona2`'s first two groups are of chips twice the size: such a
/// set's groups are 32 MB apart, and its bank register has four bits.
#[test]
fn a_set_with_the_bigger_chips_has_its_groups_32_mb_apart() {
    let mut roms = Roms::program_only(program(2 << 20, &[HANG]));
    assert_eq!(roms.data_stride(), DATA_GROUP);
    let mut g0 = vec![0; 2 * DATA_GROUP];
    g0[3 * WINDOW] = 0xa3;
    let mut g2 = vec![0; DATA_GROUP];
    g2[WINDOW] = 0xa9;
    roms.data[0] = Some(g0.into());
    roms.data[2] = Some(g2.into());
    assert_eq!(roms.data_stride(), 2 * DATA_GROUP);
    let mut bus = Bus::new(roms);
    bus.write8(BANK_REGISTER, !3);
    assert_eq!(bus.read8(BANK_WINDOW), 0xa3, "the first group's fourth 8 MB");
    bus.write8(BANK_REGISTER, !9);
    assert_eq!(bus.read8(BANK_WINDOW), 0xa9, "the third group's second, 64 MB and 8 on");
    bus.write8(BANK_REGISTER, !11);
    assert_eq!((bus.read8(BANK_WINDOW), bus.unknown.total), (0xa9, 0), "a smaller group repeats through its place");
    // The chips themselves: four of 8 MB make a group of 32.
    let big = |n| chip(n, rom::DATA_CHIP_BIG);
    let mut files = vec![("d.1", big(1)), ("d.2", big(2)), ("d.3", big(3)), ("d.4", big(4))];
    files.extend([("p.17", chip(0x17, 8)), ("p.18", chip(0x18, 8)), ("p.19", chip(0x19, 8)), ("p.20", chip(0x20, 8))]);
    let roms = Roms::load(&Set::from_zips("big", vec![("big".into(), zip(&files))])).unwrap();
    assert_eq!(roms.data[0].as_ref().map(|d| d.len()), Some(2 * DATA_GROUP));
    // A set named as on that board, with chips of the usual size.
    let mut roms = roms_with_data();
    roms.wide = true;
    let mut bus = Bus::new(roms);
    bus.write8(BANK_REGISTER, !13);
    assert_eq!(bus.read32(BANK_WINDOW), 0xa701_0203, "the fourth group's second 8 MB");
    // `harley`'s last group is of chips half the size, and shows twice.
    let mut roms = roms_with_data();
    let mut g3 = vec![0; DATA_GROUP / 2];
    g3[0] = 0xb7;
    roms.data[3] = Some(g3.into());
    let mut bus = Bus::new(roms);
    for bank in [6, 7] {
        bus.write8(BANK_REGISTER, !bank);
        assert_eq!(bus.read8(BANK_WINDOW), 0xb7, "bank {bank}");
    }
}

/// The later board's backup memory reads back what was written to it
/// (`daytona2` halts with "BACKUP RAM : UNREADABLE" otherwise).
#[test]
fn the_later_boards_backup_memory_reads_back() {
    let mut bus = later_bus();
    bus.write32(0xfe0c_0010, 0x5555_aaaa);
    assert_eq!((bus.read32(0xfe0c_0010), bus.read32(RAM2 + 0x10), bus.unknown.total), (0x5555_aaaa, 0x5555_aaaa, 0));
}

// ------------------------------------------------------------ the bus

fn roms_with_data() -> Roms {
    let mut roms = Roms::program_only(program(2 << 20, &[HANG]));
    // Group 0 marked at its start and at its 8 MB mark, group 3 at both.
    let mut g0 = vec![0; DATA_GROUP];
    g0[..4].copy_from_slice(&[0xa0, 1, 2, 3]);
    g0[WINDOW..WINDOW + 4].copy_from_slice(&[0xa1, 1, 2, 3]);
    let mut g3 = vec![0; DATA_GROUP];
    g3[..4].copy_from_slice(&[0xa6, 1, 2, 3]);
    g3[WINDOW..WINDOW + 4].copy_from_slice(&[0xa7, 1, 2, 3]);
    roms.data[0] = Some(g0.into());
    roms.data[3] = Some(g3.into());
    roms
}

/// What the bus gives a translated block as plain memory is what it
/// reads there itself, in no time: the RAM, the program, and the data
/// ROM's bytes that show under the program (not its window, which
/// takes time and changes with the bank).
#[test]
fn the_memory_blocks_read_for_themselves_is_the_buses() {
    let mut roms = roms_with_data();
    let under = (0xffe0_0000 - DATA_ROM) as usize;
    let g0 = Arc::make_mut(roms.data[0].as_mut().unwrap());
    g0[0x1234] = 0x5a;
    g0[under - 1] = 0xa5;
    g0[under] = 0x77;
    let mut bus = Bus::new(roms);
    bus.write8(0x2345, 0x99);
    let plain = jit::ppc::Host::plain(&mut bus);
    let spans: Vec<(u32, u32)> = plain.iter().flatten().map(|p| (p.addr, p.len)).collect();
    assert_eq!(spans, [(0, RAM_SIZE as u32), (0xffe0_0000, 2 << 20), (DATA_ROM, under as u32)]);
    for p in plain.iter().flatten() {
        assert_eq!(p.writable, p.addr == 0);
        for at in (0..p.len).step_by(0x1000).flat_map(|page| [page, page + 0x234, page + 0x345, page + 0xfff]) {
            // SAFETY: inside the span the bus gave.
            let there = unsafe { *p.ptr.add(at as usize) };
            assert_eq!(there, bus.read8(p.addr + at), "at {:#x}", p.addr + at);
        }
    }
    assert_eq!(bus.waited, 0, "reading them took no time");
    assert_eq!((bus.read8(DATA_ROM + 0x1234), bus.read8(0xffdf_ffff)), (0x5a, 0xa5));
    // A set with no chips in the data ROM's first group has none of it.
    let mut bus = Bus::new(Roms::program_only(program(2 << 20, &[HANG])));
    assert!(jit::ppc::Host::plain(&mut bus)[2].is_none());
    // A program that fills the space leaves none of it showing.
    let mut roms = roms_with_data();
    roms.program = program(8 << 20, &[HANG]).into();
    assert!(jit::ppc::Host::plain(&mut Bus::new(roms))[2].is_none());
}

#[test]
fn ram_is_big_endian_and_the_program_is_at_the_top() {
    let mut bus = Bus::new(Roms::program_only(program(2 << 20, &[HANG, 0x1234_5678])));
    assert_eq!(bus.prog_base(), 0xffe0_0000);
    bus.write32(0x100, 0x1122_3344);
    assert_eq!((bus.read8(0x100), bus.read16(0x102), bus.read32(0x100)), (0x11, 0x3344, 0x1122_3344));
    bus.write16(RAM_SIZE as u32 - 2, 0xbeef);
    assert_eq!(bus.read16(RAM_SIZE as u32 - 2), 0xbeef);
    bus.write8(RAM2 + 5, 0x5a);
    assert_eq!(bus.read32(RAM2 + 4), 0x005a_0000);
    assert_eq!(bus.fetch(0xfff0_0100), Some(HANG));
    assert_eq!(bus.read32(0xfff0_0104), 0x1234_5678);
    assert_eq!(bus.fetch(0xffff_fffc), Some(0));
    assert_eq!(bus.fetch(0x8000_0000), None);
    assert_eq!(bus.unknown.total, 0);
    // An 8 MB program fills the whole window.
    assert_eq!(Bus::new(Roms::program_only(program(8 << 20, &[HANG]))).prog_base(), 0xff80_0000);
}

/// The model ROM: a pair of chips makes words, low half first, and the
/// eight pairs take the words in turn.
#[test]
fn the_model_roms_words_come_from_its_eight_pairs_in_turn() {
    let chips: Vec<Chip> = (0..16u8)
        .map(|c| Chip { name: format!("chip.{}", 26 + c), data: vec![c, 0x10 + c, 0x80 + c, 0x90 + c] })
        .collect();
    let words = rom::model_words(&chips.try_into().unwrap());
    assert_eq!(words.len(), 16);
    assert_eq!(words[..3], [0x1101_1000, 0x1303_1202, 0x1505_1404]);
    assert_eq!(words[7..10], [0x1f0f_1e0e, 0x9181_9080, 0x9383_9282]);
}

#[test]
fn the_bank_register_takes_the_games_encoding() {
    for bank in 0..8 {
        assert_eq!(bank_of(bank_value(bank)), bank);
        assert_eq!(bank_of(bank_value(bank) & 7), bank, "only the low three bits count");
    }
    // What the boot code was seen to write: 0xff, and 0xf8 for its bank 7.
    assert_eq!((bank_of(0xff), bank_of(0xf8)), (0, 7));
    // The games' own numbers are the banks' rotated right by one: vf3a's
    // tables say its pictures are in its banks 5 and 6, and the chips have
    // them in the fourth and sixth 8 MB (docs/hw/model3.md).
    assert_eq!((bank_of(game_bank_value(5)), bank_of(game_bank_value(6))), (3, 5));
    assert_eq!((bank_of(game_bank_value(0)), bank_of(game_bank_value(7))), (0, 7));
}

#[test]
fn the_data_rom_shows_through_a_fixed_window_and_a_banked_one() {
    let mut bus = Bus::new(roms_with_data());
    // The fixed window: the start of the data ROM's space, under the program.
    assert_eq!(bus.read32(DATA_ROM), 0xa001_0203);
    assert_eq!(bus.fetch(0xffe0_0000), Some(0), "the program hides the data ROM under it");
    // The banked one: bank 0 at first, then what the register says.
    assert_eq!(bus.read32(BANK_WINDOW), 0xa001_0203);
    for (bank, mark) in [(1, 0xa1), (6, 0xa6), (7, 0xa7), (0, 0xa0)] {
        bus.write8(BANK_REGISTER, bank_value(bank));
        assert_eq!(bus.bank, bank);
        assert_eq!(bus.read8(BANK_WINDOW), mark, "bank {bank}");
        assert_eq!(bus.read8(DATA_ROM), 0xa0, "the fixed window stays");
    }
    assert_eq!(bus.unknown.total, 0);
    // A bank no chips are fitted for is not there.
    bus.write8(BANK_REGISTER, bank_value(2));
    assert_eq!(bus.read32(BANK_WINDOW + 8), 0);
    assert_eq!(bus.unknown.total, 1);
}

#[test]
fn what_is_not_known_reads_zero_and_is_logged() {
    let mut bus = Bus::new(roms_with_data());
    bus.unknown.keep = 3;
    bus.pc = 0x1234;
    assert_eq!(bus.read16(0xf004_0004), 0);
    bus.pc = 0x1238;
    bus.write8(0xf004_0038, 0x4e);
    bus.write16(0xf004_0000, 0xdead);
    bus.write32(DATA_ROM, 1); // a ROM is not written
    bus.write32(0xfff0_0100, 1);
    assert_eq!(bus.read32(DATA_ROM), 0xa001_0203);
    assert_eq!(bus.unknown.total, 5);
    assert_eq!(bus.unknown.events.len(), 3, "the first few are kept in order");
    let e = bus.unknown.events[1];
    assert_eq!((e.pc, e.addr, e.kind, e.size, e.value), (0x1238, 0xf004_0038, Kind::Write, 1, 0x4e));
    let reads = bus.unknown.pages[&(0xf004, Kind::Read)];
    assert_eq!((reads.count, reads.first.pc, reads.first.size), (1, 0x1234, 2));
    let writes = bus.unknown.pages[&(0xf004, Kind::Write)];
    assert_eq!((writes.count, writes.lowest, writes.highest), (2, 0xf004_0000, 0xf004_0038));
    assert!(bus.unknown.pages.contains_key(&(0xff80, Kind::Write)));
}

#[test]
fn a_trace_records_known_memory_too_with_what_was_read() {
    let mut bus = Bus::new(roms_with_data());
    bus.trace_range = Some((BANK_WINDOW, BANK_WINDOW + 0xff));
    bus.pc = 0x40;
    bus.read32(BANK_WINDOW);
    bus.read32(BANK_WINDOW + 0x100); // outside the range
    bus.write8(BANK_WINDOW + 4, 7);
    assert_eq!(bus.trace.total, 2);
    let e = bus.trace.events[0];
    assert_eq!((e.pc, e.kind, e.value), (0x40, Kind::Read, 0xa001_0203));
    assert_eq!(bus.unknown.total, 1, "the write to the ROM is unknown as well");
}

/// Set or clear a bit of the control latch as the game does: read the
/// latch, change the bit, write it back.
fn line(bus: &mut Bus, bit: u8, on: bool) {
    let v = bus.read8(CONTROL);
    bus.write8(CONTROL, if on { v | bit } else { v & !bit });
}

/// Clock the top `n` bits of `bits` into the EEPROM, first bit first.
fn send(bus: &mut Bus, bits: u32, n: u32) {
    for k in 0..n {
        line(bus, CONTROL_DI, bits & (0x8000_0000 >> k) != 0);
        line(bus, CONTROL_CLK, true);
        line(bus, CONTROL_CLK, false);
    }
}

fn receive(bus: &mut Bus) -> u16 {
    (0..16).fold(0, |v, _| {
        line(bus, CONTROL_CLK, true);
        let bit = bus.read8(INPUTS) & INPUTS_DO != 0;
        line(bus, CONTROL_CLK, false);
        (v << 1) | u16::from(bit)
    })
}

/// The EEPROM through the control latch, with the bit sequences `vf3a`'s
/// routines send: write enable, a write and its wait for ready, write
/// disable, a read.
#[test]
fn the_eeprom_is_on_the_control_latch() {
    let mut bus = Bus::new(roms_with_data());
    bus.write8(CONTROL, 0x11); // the bits the game sets that are not the EEPROM's
    let select = |bus: &mut Bus, on| line(bus, CONTROL_CS, on);
    select(&mut bus, true);
    send(&mut bus, 0x4c00_0000, 10); // start, 00, 11xxxx: write enable
    select(&mut bus, false);
    select(&mut bus, true);
    send(&mut bus, 0x5000_0000, 4); // start, 01: write
    send(&mut bus, 0x2a << 26, 6);
    send(&mut bus, 0xbeef_0000, 16);
    select(&mut bus, false);
    select(&mut bus, true);
    // The line is low, busy, for the first few looks after a write
    // (`lostwsga` waits for that before it waits for ready), as bytes
    // or as the top byte of a word.
    assert_eq!(bus.read8(INPUTS) & INPUTS_DO, 0, "busy");
    assert_eq!(bus.read32(INPUTS) >> 24 & u32::from(INPUTS_DO), 0, "busy");
    let looks = (0..8).take_while(|_| bus.read8(INPUTS) & INPUTS_DO == 0).count();
    assert!(looks < 4, "then ready");
    assert_ne!(bus.read8(INPUTS) & INPUTS_DO, 0, "and ready it stays");
    select(&mut bus, false);
    assert_eq!(bus.eeprom.data[0x2a], 0xbeef);
    assert!(bus.eeprom.dirty);
    select(&mut bus, true);
    send(&mut bus, 0x4000_0000, 10); // write disable
    select(&mut bus, false);
    for (addr, word) in [(0x2a, 0xbeef), (0x2b, 0xffff)] {
        select(&mut bus, true);
        send(&mut bus, 0x6000_0000, 4); // start, 10: read
        send(&mut bus, addr << 26, 6);
        assert_eq!(receive(&mut bus), word, "word {addr:#x}");
        select(&mut bus, false);
    }
    assert_eq!(bus.read8(CONTROL), 0x11 | CONTROL_DI, "the latch reads back: the other bits, and the last data bit");
    assert_eq!(bus.read8(INPUTS) | INPUTS_DO, 0xff, "the other inputs read as ones");
    assert_eq!(bus.unknown.total, 0);
}

/// The EEPROM reads busy after a write only: not after a state is loaded
/// or copied (run-ahead's shadow), whether the part had written more or
/// less than the state's board had. The part's own count of its writes
/// is not in a state.
#[test]
fn the_eeprom_is_not_busy_after_a_state_is_loaded_or_copied() {
    let select = |bus: &mut Bus, on| line(bus, CONTROL_CS, on);
    let busy = |m: &mut Machine| {
        select(&mut m.bus, true);
        let busy = m.bus.read8(INPUTS) & INPUTS_DO == 0;
        select(&mut m.bus, false);
        busy
    };
    let mut m = Machine::new(roms_with_data());
    m.bus.write8(CONTROL, 0x11); // the bits the game sets that are not the EEPROM's
    let before = m.save_state();
    select(&mut m.bus, true);
    send(&mut m.bus, 0x4c00_0000, 10); // write enable
    select(&mut m.bus, false);
    select(&mut m.bus, true);
    send(&mut m.bus, 0x5000_0000, 4); // write
    send(&mut m.bus, 0x2a << 26, 6);
    send(&mut m.bus, 0xbeef_0000, 16);
    select(&mut m.bus, false);
    assert!(busy(&mut m), "busy after the write");
    while busy(&mut m) {}
    let after = m.save_state();
    // A fresh board (its part has written nothing) loaded with, or
    // copied from, one that wrote; and the board that wrote loaded with
    // its state from before.
    let mut fresh = Machine::new(roms_with_data());
    fresh.load_state(&after).unwrap();
    assert!(!busy(&mut fresh), "busy after a load");
    let mut copy = Machine::new(m.bus.roms.clone());
    copy.copy_from(&mut m, &mut crate::bus::CopyMarks::default());
    assert!(!busy(&mut copy), "busy after a copy");
    m.load_state(&before).unwrap();
    assert!(!busy(&mut m), "busy after a load of a state from before the write");
}

#[test]
fn interrupt_sources_show_in_the_status_and_count_when_enabled() {
    let mut bus = Bus::new(roms_with_data());
    bus.irq_status = 0x42;
    assert_eq!((bus.read8(IRQ_STATUS), bus.read8(IRQ_ENABLE)), (0x42, 0));
    assert!(!bus.irq_line(), "nothing enabled");
    bus.write8(IRQ_ENABLE, 0x6e);
    assert_eq!(bus.read8(IRQ_ENABLE), 0x6e);
    assert!(bus.irq_line());
    // The handler writes the source's bit, byte-reversed, to the video device.
    bus.write32(VIDEO_IRQ_ACK, u32::from(IRQ_FRAME).swap_bytes());
    assert_eq!(bus.irq_status, 0x40, "the frame source is cleared, the other is not the video device's");
    bus.write32(VIDEO_IRQ_ACK, 0x40u32.swap_bytes());
    assert_eq!(bus.irq_status, 0x40);
    assert!(bus.irq_line());
    bus.write8(IRQ_ENABLE, 0x2e);
    assert!(!bus.irq_line());
    assert_eq!(bus.unknown.total, 0);
}

/// A trigger sets the 3D hardware to work on the frame's geometry: its
/// source (`0x08`) wants service `GEOMETRY_TICKS` of the time base later,
/// a trigger meanwhile is taken with the one in hand, and the handler's
/// write to the video device clears it.
#[test]
fn a_trigger_raises_the_geometry_source_a_while_later() {
    let mut bus = Bus::new(roms_with_data());
    let done = 1000 + GEOMETRY_TICKS * Board::First.timebase_period();
    bus.now = 1000;
    assert_eq!(bus.geometry_done_at, u64::MAX);
    bus.write32(0x8800_0000, 0xdead_deadu32.swap_bytes());
    assert_eq!((bus.geometry_done_at, bus.quiet_until(1000)), (done, done));
    bus.now = 2000;
    bus.write32(0x8800_0000, 0xdead_deadu32.swap_bytes());
    bus.write32(0x8e00_0010, 0x1122_3344);
    assert_eq!((bus.geometry_done_at, bus.irq_status), (done, 0), "one in hand; nothing raised yet");
    bus.finish_geometry();
    assert_eq!((bus.geometry_done_at, bus.irq_status), (u64::MAX, IRQ_GEOMETRY));
    bus.write8(IRQ_ENABLE, 0x6e);
    assert!(bus.irq_line());
    bus.write32(VIDEO_IRQ_ACK, u32::from(IRQ_GEOMETRY).swap_bytes());
    assert_eq!(bus.irq_status, 0);
    bus.finish_geometry();
    assert_eq!(bus.irq_status, 0, "nothing in hand: nothing raised");
}

// --------------------------------------------------------- the scan chain

/// One clock as the games give it: the lines with the clock low, a read
/// of the data out, then the clock high.
fn clock(t: &mut Tap, tms: bool, tdi: bool) -> bool {
    t.set_lines(false, tms, tdi);
    let out = t.tdo();
    t.set_lines(true, tms, tdi);
    out
}

/// Reset the chain and leave it idle, as the games do.
fn reset(t: &mut Tap) {
    for _ in 0..6 {
        clock(t, true, false);
    }
    clock(t, false, false);
    assert_eq!(t.state, State::Idle);
}

/// From idle, shift `input` through the data registers (or the
/// instruction registers) and return to idle; what came out.
fn shift(t: &mut Tap, instruction: bool, input: &[bool]) -> Vec<bool> {
    clock(t, true, false);
    if instruction {
        clock(t, true, false);
    }
    clock(t, false, false);
    clock(t, false, false);
    assert_eq!(t.state, if instruction { State::ShiftIr } else { State::ShiftDr });
    let out = input.iter().enumerate().map(|(k, &b)| clock(t, k + 1 == input.len(), b)).collect();
    clock(t, true, false);
    clock(t, false, false);
    assert_eq!(t.state, State::Idle);
    out
}

/// `bits` of `value`, the least significant first.
fn bits(value: u64, bits: usize) -> Vec<bool> {
    (0..bits).map(|k| value >> k & 1 != 0).collect()
}

fn number(bits: &[bool]) -> u64 {
    bits.iter().enumerate().fold(0, |v, (k, &b)| v | u64::from(b) << k)
}

#[test]
fn five_clocks_with_the_mode_line_high_reset_the_chain_from_any_state() {
    use State::*;
    let all = [
        Reset, Idle, SelectDr, CaptureDr, ShiftDr, Exit1Dr, PauseDr, Exit2Dr, UpdateDr, SelectIr, CaptureIr, ShiftIr,
        Exit1Ir, PauseIr, Exit2Ir, UpdateIr,
    ];
    for s in all {
        assert_eq!((0..5).fold(s, |s, _| s.next(true)), Reset, "{s:?}");
    }
    // The paths the games take: a data scan and an instruction scan.
    let walk = |tms: &[u8]| tms.iter().fold(Idle, |s, &t| s.next(t != 0));
    assert_eq!(walk(&[1, 0, 0]), ShiftDr);
    assert_eq!(walk(&[1, 0, 0, 0, 0, 1, 1, 0]), Idle);
    assert_eq!(walk(&[1, 1, 0, 0]), ShiftIr);
    assert_eq!(walk(&[1, 1, 0, 0, 1, 0, 1, 0]), ShiftIr, "through pause and back");
}

/// After a reset a data scan reads the IDs, with a zero for each chip
/// that has none: the 196 and 296 bits the games read and where they
/// look for each ID.
#[test]
fn a_reset_chain_reads_its_ids() {
    let mut t = Tap::new(scan::chain(1, &scan::VERSIONS));
    reset(&mut t);
    let out = shift(&mut t, false, &[false; 196]);
    let id = |at: usize| number(&out[at..at + 32]) as u32;
    assert_eq!(number(&out[..3]), 0);
    assert_eq!([id(3), id(35)], [0x116c_6057; 2]);
    assert!(!out[67]);
    assert_eq!([id(68), id(100), id(132), id(164)], [0x216c_5057, 0x116c_4057, 0x216c_3057, 0x116c_7057]);
    assert_eq!(t.loads, 0, "reading IDs loads nothing");

    let mut t = Tap::new(scan::chain(2, &[3, 2, 3, 2, 3]));
    reset(&mut t);
    let out = shift(&mut t, false, &[true; 300]);
    let id = |at: usize| number(&out[at..at + 32]) as u32;
    assert_eq!([id(3), id(35), id(68)], [0x216c_6057, 0x216c_6057, 0x316c_5057]);
    assert_eq!([id(103), id(135), id(168)], [0x216c_6057, 0x216c_6057, 0x316c_5057]);
    assert_eq!([id(200), id(232), id(264)], [0x216c_4057, 0x316c_3057, 0x316c_7057]);
    assert_eq!(out[296..], [true; 4], "then what was shifted in comes round");
}

/// The instruction registers: 46 bits on the six-chip board, each reading
/// 01 when a scan starts, and what the games load: bypass everywhere but
/// one of Jupiter's registers, or the ID instruction in every chip that
/// has one.
#[test]
fn instructions_choose_each_chips_data_register() {
    let mut t = Tap::new(scan::chain(1, &scan::VERSIONS));
    reset(&mut t);
    // The games' 0x11ff_ffff_ffff: instruction 8 in the last chip.
    let out = shift(&mut t, true, &bits(0x11ff_ffff_ffff, 46));
    let firsts = [0, 4, 8, 12, 17, 22, 26, 31, 36, 41].iter().fold(0, |v, k| v | 1u64 << k);
    assert_eq!(number(&out), firsts, "01 from each register: 4, 4, 4, 5, 5, 4, 5, 5, 5, 5 bits");
    assert_eq!(t.instructions, [15, 15, 15, 31, 31, 15, 31, 31, 31, 8]);
    // Nine bypass bits, then Jupiter's 33.
    let out = shift(&mut t, false, &bits(0x1_2345_6789 << 9, 42));
    assert_eq!(number(&out), 0, "registers other than the IDs read zero");
    assert_eq!(t.loads, 1);
    assert_eq!(t.log, [scan::Load { chip: 9, instruction: 8, bits: 33, value: 0x1_2345_6789 }]);
    assert_eq!(t.chain()[9].name(), Some("Jupiter"));
    // 15 and 16 select 25 and 10 bits.
    shift(&mut t, true, &bits(0x1fff_ffff_ffff, 46));
    shift(&mut t, false, &bits(0x00a0_a0a0 << 9, 34));
    shift(&mut t, true, &bits(0x21ff_ffff_ffff, 46));
    shift(&mut t, false, &bits(0x200 << 9, 19));
    assert_eq!(
        t.log[1..],
        [
            scan::Load { chip: 9, instruction: 15, bits: 25, value: 0x00a0_a0a0 },
            scan::Load { chip: 9, instruction: 16, bits: 10, value: 0x200 },
        ]
    );
    // The games' ID instruction for the whole chain, then the IDs again.
    shift(&mut t, true, &bits(0x0631_8fc6_3fff, 46));
    assert_eq!(t.instructions, [15, 15, 15, 3, 3, 15, 3, 3, 3, 3]);
    let out = shift(&mut t, false, &[false; 196]);
    assert_eq!(number(&out[164..196]), 0x116c_7057);
    // Every chip in bypass: one bit each.
    shift(&mut t, true, &[true; 46]);
    let out = shift(&mut t, false, &[true; 12]);
    assert_eq!(number(&out), 0xc00, "ten zeros, then what was shifted in");
    assert_eq!((t.resets, t.instruction_loads, t.loads), (0, 5, 3));
    reset(&mut t);
    assert_eq!((t.resets, &t.instructions[..4]), (1, &[15, 15, 15, 3][..]), "a reset selects the IDs");
}

#[test]
fn the_chip_versions_are_those_the_program_compares_with() {
    let lis = |r: u32, v: u32| (15 << 26) | (r << 21) | v;
    let ori = |r: u32, v: u32| (24 << 26) | (r << 21) | (r << 16) | v;
    let words = [
        lis(9, 0x316c),
        ori(9, 0x7057), // Jupiter, version 3
        lis(9, 0x016c),
        ori(9, 0x4057), // Venus with its version masked off: not a version
        lis(9, 0x516c),
        ori(10, 0x3057), // not one register: not an ID
        lis(4, 0x416c),
        ori(4, 0x6057), // Mars, version 4
        lis(4, 0x416c),
        ori(4, 0x9057), // no such chip
    ];
    let program: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
    assert_eq!(scan::versions_in(&program), [2, 1, 2, 4, 3]);
    assert_eq!(scan::versions_in(&[0; 64]), scan::VERSIONS);
    // Every ID with its version masked off, as `daytona2` has them.
    let apart: Vec<u8> = [lis(8, 0x016c), ori(8, 0x7057), lis(0, 0x016c), ori(0, 0x3057)]
        .iter()
        .flat_map(|w: &u32| w.to_be_bytes())
        .collect();
    assert_eq!(scan::versions_in(&apart), scan::VERSIONS_APART);
    // The later board's program that names none (`fvipers2` keeps its
    // check packed): the same. The first board's keeps `vf3a`'s.
    let later: Vec<u8> = [lis(3, 0xfec0), 0x4e80_0020].iter().flat_map(|w: &u32| w.to_be_bytes()).collect();
    assert_eq!(crate::bus::Board::of(&later), crate::bus::Board::Later);
    assert_eq!(scan::versions_in(&later), scan::VERSIONS_APART);
    let first: Vec<u8> = [lis(3, 0xf080), 0x4e80_0020].iter().flat_map(|w: &u32| w.to_be_bytes()).collect();
    assert_eq!(scan::versions_in(&first), scan::VERSIONS);
    let ids: Vec<u32> = scan::chain(1, &[2, 1, 2, 4, 3]).iter().filter_map(|c| c.id).collect();
    assert_eq!(ids, [0x416c_6057, 0x416c_6057, 0x216c_5057, 0x116c_4057, 0x216c_3057, 0x316c_7057]);
    assert_eq!(scan::chain(1, &scan::VERSIONS).iter().map(|c| c.ir_bits).sum::<usize>(), 46);
    assert_eq!(scan::chain(2, &scan::VERSIONS).iter().map(|c| c.ir_bits).sum::<usize>(), 77);
}

/// The games' port: clock in bit 6, mode in bit 2, data in in bit 5 of
/// 0xF010_000C, and data out in bit 5 of 0xF010_0010.
#[test]
fn the_scan_chain_is_on_two_bytes() {
    let mut bus = Bus::new(roms_with_data());
    let mut clock = |tms: bool, tdi: bool| {
        let lines = 0x80 | if tms { scan::PORT_TMS } else { 0 } | if tdi { scan::PORT_TDI } else { 0 };
        bus.write8(scan::PORT, lines);
        let out = bus.read8(scan::OUT);
        bus.write8(scan::PORT, lines | scan::PORT_TCK);
        assert!(out == 0 || out == scan::OUT_TDO);
        out != 0
    };
    for tms in [true, true, true, true, true, true, false, true, false, false] {
        clock(tms, false);
    }
    let out: Vec<bool> = (0..196).map(|_| clock(false, false)).collect();
    assert_eq!(number(&out[164..196]), 0x116c_7057, "the last ID of the chain");
    assert_eq!(bus.tap.state, State::ShiftDr);
    assert_eq!(bus.unknown.total, 0);
}

// ----------------------------------------------- PCI and the SCSI chip

/// Select a PCI configuration register as the games do: a little-endian
/// word with bit 31 set.
fn pci_select(bus: &mut Bus, device: u32, reg: u32) {
    bus.write32(PCI_ADDRESS, (0x8000_0000 | device << 11 | reg).swap_bytes());
}

/// What ran is kept a bit an instruction, with where the branches
/// through a register went; a walk of the code finds the rest.
#[test]
fn the_code_that_ran_and_a_walk_of_it() {
    use crate::code::{walk, Cover};
    // 0x100: bl 0x110; 0x104: mtctr-and-go (bctr); 0x108: b 0x108.
    // 0x110: beq 0x118; 0x114: nop; 0x118: blr. 0x120: reached by bctr.
    let (bl, bctr, blr, nop, rfi) = (0x4800_0011, 0x4e80_0420, 0x4e80_0020, 0x6000_0000, 0x4c00_0064);
    let code =
        [(0x100, bl), (0x104, bctr), (0x108, HANG), (0x110, 0x4182_0008), (0x114, nop), (0x118, blr), (0x120, HANG)];
    let read = |at: u32| code.iter().find(|c| c.0 == at).map(|c| c.1);
    let found = walk(read, [0x100]);
    assert_eq!(found.into_iter().collect::<Vec<_>>(), [0x100, 0x104, 0x110, 0x114, 0x118]);
    assert_eq!(walk(read, [0x100, 0x120]).len(), 6);
    let mut cover = Cover::new(0x1000, 0x100);
    let mut ran = |pc: u32, next: u32| cover.ran(pc, read(pc).unwrap(), next, read);
    ran(0x100, 0x110);
    ran(0x110, 0x118);
    ran(0x118, 0x104); // a return to after the call
    ran(0x104, 0x120); // through CTR
    assert_eq!(cover.ram().collect::<Vec<_>>(), [0x100, 0x104, 0x110, 0x118]);
    assert_eq!(cover.indirect.iter().map(|(s, t)| (*s, t.len())).collect::<Vec<_>>(), [(0x104, 1)]);
    // An `rfi` back to where the interrupt came from is a return; one
    // to anywhere else, and a `blr` to what no call is before, are jumps.
    cover.exception(0x120);
    cover.ran(0x600, rfi, 0x120, read);
    cover.ran(0x600, rfi, 0x110, read);
    cover.ran(0x118, blr, 0x120, read);
    assert_eq!(cover.indirect[&0x600].iter().copied().collect::<Vec<_>>(), [0x110]);
    assert_eq!(cover.indirect[&0x118].iter().copied().collect::<Vec<_>>(), [0x120]);
    // Where the instructions went: the two that ran twice are over
    // half of the seven; all of them are four stretches.
    assert_eq!((cover.times(0x118), cover.times(0x114)), (2, 0));
    assert_eq!(cover.busiest(0.5), (vec![(0x118, 0x118, 2), (0x600, 0x600, 2)], 2, 7));
    assert_eq!(cover.busiest(1.0).0, [(0x100, 0x104, 2), (0x118, 0x118, 2), (0x600, 0x600, 2), (0x110, 0x110, 1)]);
    // The program ROM's code, and where it goes into the RAM's.
    cover.ran(0xffff_ff10, blr, 0x100, read);
    assert_eq!(
        (cover.rom().collect::<Vec<_>>(), cover.entries.iter().copied().collect::<Vec<_>>()),
        (vec![0xffff_ff10], vec![0x100])
    );
    assert_eq!(cover.elsewhere, 0);
}

/// The switches read low while held, eight of the cabinet's or eight of
/// the board's by the latch's bit 0; the dials one after another.
#[test]
fn the_switches_and_dials_are_on_the_ports_after_the_latch() {
    use crate::inputs::{self, BOARD_TEST, COIN_1, START_2, TEST};
    let mut bus = Bus::new(roms_with_data());
    let port = |p: u32| CONTROL + p;
    let ports = [inputs::SWITCHES, inputs::FIRST, inputs::SECOND, inputs::DIPS].map(port);
    assert_eq!(ports.map(|p| bus.read8(p)), [0xff; 4], "nothing held");
    bus.inputs.cabinet = COIN_1 | TEST | START_2;
    bus.inputs.board = BOARD_TEST | inputs::EEPROM_OUT;
    (bus.inputs.first, bus.inputs.second, bus.inputs.dips) = (0x81, 0x10, 0x03);
    assert_eq!(ports.map(|p| bus.read8(p)), [0xda, 0x7e, 0xef, 0xfc]);
    // The board's eight, with the EEPROM's data out (high when idle)
    // where a switch would be.
    bus.write8(CONTROL, inputs::BANK);
    assert_eq!(bus.read8(INPUTS), 0x7f);
    bus.write8(CONTROL, 0);
    // A write to the dials' port starts them from the first.
    bus.inputs.dials = [0x80, 0x11, 0x22, 3, 4, 5, 6, 7];
    bus.write32(port(inputs::DIALS), 0);
    let read: Vec<u8> = (0..9).map(|_| bus.read8(port(inputs::DIALS))).collect();
    assert_eq!(read, [0x80, 0x11, 0x22, 3, 4, 5, 6, 7, 0x80]);
    bus.read8(port(inputs::DIALS));
    bus.write32(port(inputs::DIALS), 0);
    assert_eq!(bus.read8(port(inputs::DIALS)), 0x80);
    // The lamps and the byte for another board are kept.
    bus.write8(port(inputs::LAMPS), 0x05);
    bus.write8(port(inputs::SENT), 0xcb);
    assert_eq!((bus.inputs.lamps, bus.inputs.lamps_count, bus.inputs.sent, bus.inputs.sent_count), (5, 1, 0xcb, 1));
    assert_eq!(bus.unknown.total, 0);
}

/// The serial port asks for its interrupt while it may send and is
/// free, and a byte takes a while to go.
#[test]
fn the_serial_port_sends_a_byte_at_each_interrupt() {
    use crate::serial::{self, BYTE_TIME};
    let mut bus = Bus::new(roms_with_data());
    let control = serial::BASE + serial::CONTROL;
    // As the games set it up: a reset, the mode, a command.
    for byte in [0, 0, 0, 0x40, 0x4e, 0x36] {
        bus.write8(control, byte);
    }
    assert_eq!((bus.serial.mode, bus.serial.command), (0x4e, 0x36));
    assert_eq!(bus.irq_sources() & IRQ_SERIAL, 0, "not told to send");
    bus.write8(control, 0x27);
    assert_eq!(bus.irq_sources() & IRQ_SERIAL, IRQ_SERIAL);
    bus.serial.keep = 2;
    bus.now = 100;
    for byte in [0xa0, 0x14, 0x05] {
        bus.write8(serial::BASE, byte);
        assert_eq!(bus.irq_sources() & IRQ_SERIAL, 0, "a byte is on its way");
        bus.now += BYTE_TIME;
        assert_eq!(bus.irq_sources() & IRQ_SERIAL, IRQ_SERIAL);
    }
    assert_eq!((bus.serial.count, bus.serial.last.make_contiguous().to_vec()), (3, vec![0x14, 0x05]));
    // Its status says when it can take a byte (`srally2` asks).
    bus.write8(serial::BASE, 0x7f);
    assert_eq!(bus.read8(control), 0);
    bus.now += BYTE_TIME;
    assert_eq!(bus.read8(control), serial::STATUS_FREE);
    bus.write8(control, 0x06);
    assert_eq!((bus.irq_sources() & IRQ_SERIAL, bus.unknown.total), (0, 0));
}

/// `magtruck` asks the sound board a question and reads the answer at
/// the serial port's data byte, a byte at a time as its status says.
#[test]
fn the_serial_port_answers_magtrucks_question() {
    use crate::serial::{self, ANSWERS, ANSWER_TIME, ASKS, BYTE_TIME, STATUS_GOT};
    let mut bus = Bus::new(roms_with_data());
    let (data, control) = (serial::BASE + serial::DATA, serial::BASE + serial::CONTROL);
    for byte in [0xa0, 0x00, 0xa0].into_iter().chain(ASKS) {
        bus.write8(data, byte);
        bus.now += BYTE_TIME;
    }
    assert_eq!(bus.read8(control) & STATUS_GOT, 0, "not yet");
    assert_eq!(bus.quiet_until(bus.now), bus.now - BYTE_TIME + ANSWER_TIME);
    let mut got = Vec::new();
    for _ in 0..(ANSWER_TIME / BYTE_TIME + 4) * 4 {
        bus.now += BYTE_TIME / 4;
        if bus.read8(control) & STATUS_GOT != 0 {
            got.push(bus.read8(data));
        }
    }
    assert_eq!(got, ANSWERS);
    assert_eq!(bus.read8(control), serial::STATUS_FREE);
}

/// The bridge is device 0 and says what it is; a later board has it,
/// and the registers, somewhere else, and a newer CPU.
#[test]
fn the_bridge_has_an_id_and_a_later_board_has_it_elsewhere() {
    let mut bus = Bus::new(roms_with_data());
    assert_eq!(bus.board, Board::First);
    pci_select(&mut bus, 0, 0);
    assert_eq!(bus.read32(PCI_DATA).swap_bytes(), 0x0001_1057, "vendor 0x1057, device 1");
    // The data port's bytes one or two at a time, as `scudplus` reads them.
    assert_eq!((bus.read16(PCI_DATA), bus.read16(PCI_DATA + 2), bus.read8(PCI_DATA + 1)), (0x5710, 0x0100, 0x10));
    assert_eq!(bus.unknown.total, 0);
    bus.read32(0xfee0_0000);
    assert_eq!(bus.unknown.total, 1, "the first board has nothing there");
    // A program that looks for the bridge at 0xFEC0_0000 is a later
    // board's, unless it looks at 0xF080_0000 too.
    let lis = |reg: u32, upper: u32| 0x3c00_0000 | reg << 21 | upper;
    let later = Roms::program_only(program(2 << 20, &[lis(8, 0xfec0), HANG]));
    let both = Roms::program_only(program(2 << 20, &[lis(8, 0xfec0), lis(27, 0xf080), HANG]));
    assert_eq!((Board::of(&later.program), Board::of(&both.program)), (Board::Later, Board::First));
    let mut m = Machine::new(later);
    assert_eq!((m.bus.board, m.cpu.pvr), (Board::Later, 0x0007_0100));
    assert_eq!(Machine::new(both).cpu.pvr, ppc::cpu::PVR_603E);
    let bus = &mut m.bus;
    bus.write32(0xfec0_0000, 0x8000_0000u32.swap_bytes());
    assert_eq!(bus.read16(0xfee0_0002), 0x0200, "the later board's bridge is device 2");
    // Its registers are the first board's, 0x0E00_0000 further up.
    bus.write8(BANK_REGISTER + 0x0e00_0000, game_bank_value(5));
    assert_eq!((bus.bank, bus.unknown.total), (bank_of(game_bank_value(5)), 0));
}

/// A bus with the SCSI chip where `vf3a` puts it and its single-step
/// interrupt enabled.
fn bus_with_scsi() -> Bus {
    let mut bus = Bus::new(roms_with_data());
    pci_select(&mut bus, 14, 0x14);
    bus.write32(PCI_DATA, 0xc000_0000u32.swap_bytes());
    bus.write8(0xc000_0038, 0xc1);
    bus.write8(0xc000_0039, 0x08);
    bus
}

/// Put a script's little-endian words in RAM.
fn script(bus: &mut Bus, at: u32, words: &[u32]) {
    for (k, w) in words.iter().enumerate() {
        bus.write32(at + 4 * k as u32, w.swap_bytes());
    }
}

#[test]
fn pci_device_14_is_the_scsi_chip_and_goes_where_it_is_told() {
    let mut bus = Bus::new(roms_with_data());
    pci_select(&mut bus, 14, 0);
    assert_eq!(bus.read32(PCI_DATA).swap_bytes(), 0x0001_1000, "vendor 0x1000, device 1");
    assert_eq!(bus.scsi.base(), None);
    bus.read8(0xc000_0014);
    assert_eq!(bus.unknown.total, 1, "not there until its address is set");
    pci_select(&mut bus, 14, 0x14);
    bus.write32(PCI_DATA, 0xf900_0000u32.swap_bytes());
    pci_select(&mut bus, 14, 4);
    bus.write16(PCI_DATA, 0x0600); // the command register: 6, little-endian
    assert_eq!(bus.read32(PCI_DATA).swap_bytes(), 6);
    assert_eq!(bus.scsi.base(), Some(0xf900_0000));
    bus.write8(0xf900_0038, 0xc1);
    assert_eq!(bus.read8(0xf900_0038), 0xc1);
    bus.write32(0xf900_002c, 0x8013_1000);
    assert_eq!((bus.scsi.word(scsi::DSP), bus.read32(0xf900_002c)), (0x0010_1380, 0x8013_1000), "little-endian");
    assert_eq!(bus.unknown.total, 1);
    // Another device's registers are logged, with which they were.
    pci_select(&mut bus, 11, 0x50);
    bus.write32(PCI_DATA, 0x8000_0000u32.swap_bytes());
    assert_eq!(bus.read32(PCI_DATA), 0);
    assert_eq!(bus.pci_unknown[&(11, 0x50, Kind::Write)], (1, 0x8000_0000));
    assert_eq!(bus.pci_unknown[&(11, 0x50, Kind::Read)].0, 1);
    assert_eq!(bus.unknown.total, 3);
}

/// PCI device 13 goes where the game puts it (and is where the games
/// put it before one does: `lostwsga` never says), and the first of its
/// nine status words, a quarter of the way up its space, has the bit
/// the games time; the other words are not known. Its first register
/// is its vendor's and its own numbers.
#[test]
fn pci_device_13_has_a_status_word_where_it_is_put() {
    let mut bus = Bus::new(roms_with_data());
    bus.pci13.status = pci13::STATUS_FLIP;
    assert_eq!((bus.read32(0xa400_0000), bus.unknown.total), (0, 1), "not there");
    assert_eq!(bus.read32(0x8400_0000).swap_bytes(), pci13::STATUS_FLIP, "where the games all put it");
    pci_select(&mut bus, 13, 0x10);
    bus.write32(PCI_DATA, 0xa000_0000u32.swap_bytes());
    assert_eq!(bus.read32(0xa400_0000).swap_bytes(), pci13::STATUS_FLIP);
    assert_eq!((bus.read32(0x8400_0000), bus.unknown.total), (0, 2), "not there now");
    bus.unknown.total = 1;
    pci_select(&mut bus, 13, 0);
    assert_eq!(bus.read32(PCI_DATA).swap_bytes(), 0x16c3_11db);
    pci_select(&mut bus, 13, 0x10);
    bus.write32(PCI_DATA, 0x8000_0000u32.swap_bytes());
    pci_select(&mut bus, 13, 4);
    bus.write32(PCI_DATA, 0xffff_0042u32.swap_bytes());
    assert_eq!(bus.read32(PCI_DATA).swap_bytes(), 0xffff_0042);
    assert_eq!(bus.pci13.base(), Some(0x8000_0000));
    assert_eq!(bus.read32(0x8400_0000).swap_bytes(), pci13::STATUS_FLIP, "little-endian");
    assert_eq!((bus.read32(0x8400_0004), bus.unknown.total), (0, 2));
    assert!(bus.pci_unknown.is_empty());
}

/// The device's memories keep what is written to them, a memory as long
/// as the furthest write into it; its trigger and its single word are
/// counted and kept.
#[test]
fn pci_device_13_keeps_what_is_written_to_its_memories() {
    let mut bus = Bus::new(roms_with_data());
    bus.write32(0xae00_0010, 1);
    assert_eq!(bus.unknown.total, 1, "not there");
    pci_select(&mut bus, 13, 0x10);
    bus.write32(PCI_DATA, 0x8000_0000u32.swap_bytes());
    bus.write32(0x8e00_0010, 0x1122_3344);
    bus.write8(0x8e00_0017, 0x55);
    bus.write32(0x9c00_0000, 0xfc7f_0000);
    assert_eq!(bus.pci13.memories[1].len(), 0x18);
    assert_eq!(bus.pci13.memories[1][0x10..], [0x11, 0x22, 0x33, 0x44, 0, 0, 0, 0x55], "the bytes as written");
    assert_eq!((bus.read32(0x8e00_0010), bus.read8(0x8e00_0017)), (0x1122_3344, 0x55));
    assert_eq!(bus.pci13.memories[4], [0xfc, 0x7f, 0, 0]);
    assert!(bus.pci13.memories[0].is_empty() && bus.pci13.memories[2].is_empty());
    bus.write32(0x8800_0000, 0xdead_deadu32.swap_bytes());
    bus.write32(0x8800_0000, 0xaddeadde);
    bus.write32(0x9000_0000, 0xf8aa_fe00);
    assert_eq!((bus.pci13.triggers, bus.pci13.last_trigger, bus.pci13.word), (2, 0xdead_dead, 0x00fe_aaf8));
    assert_eq!(bus.unknown.total, 1);
    // Asked to, the device keeps its scene as it is at each trigger:
    // what a picture is of, whatever is written after.
    assert!(bus.pci13.as_triggered().is_none(), "not asked");
    bus.pci13.latch = true;
    bus.write32(0x8800_0000, 0xaddeadde);
    bus.write32(0x8e00_0010, 0x9988_7766);
    let shown = bus.pci13.as_triggered().unwrap();
    assert_eq!((shown.read(0x8e00_0010, 4), bus.pci13.read(0x8e00_0010, 4)), (Some(0x1122_3344), Some(0x9988_7766)));
    assert_eq!((shown.triggers, shown.memories[4].len()), (3, 4));
    // Given up and not copied, once: what is drawn from, and no more.
    let taken = bus.pci13.take_triggered(false).unwrap();
    assert_eq!([0, 1, 3].map(|m| taken.memories[m] == shown.memories[m]), [true; 3]);
    assert!(taken.memories[4].is_empty() && taken.sheets().is_empty());
    assert!(bus.pci13.take_triggered(false).is_none(), "given up already");
    bus.pci13.latch = false;
    // What was never written, and what is past what the model keeps, is
    // not known.
    bus.read32(0x8e00_0018);
    bus.write32(0x8e00_0000 + pci13::KEEP as u32, 1);
    bus.write32(0x8a00_0000, 1);
    assert_eq!(bus.unknown.total, 4);
}

/// Device 13's words as the games write them: big-endian in the game's
/// memory order, little-endian to the device.
fn scene_words(bus: &mut Bus, addr: u32, words: &[u32]) {
    for (k, w) in words.iter().enumerate() {
        bus.write32(addr + 4 * k as u32, w.swap_bytes());
    }
}

/// The scene: views in a chain, each with nodes that lead down to nodes,
/// lists of nodes and models, the links being word addresses across the
/// device's first two memories.
#[test]
fn the_scene_in_device_13s_memories_is_walked_by_its_links() {
    let mut bus = Bus::new(roms_with_data());
    assert_eq!(
        scene::walk(&bus.pci13, None, scene::Layout::EIGHT),
        scene::Summary { views: 1, ..Default::default() },
        "nothing written"
    );
    pci_select(&mut bus, 13, 0x10);
    bus.write32(PCI_DATA, 0x8000_0000u32.swap_bytes());
    // The first view, at the start of the second memory: a next view 48
    // words on, and a node after that.
    scene_words(&mut bus, 0x8e00_0000, &[8, 0x0080_0030, 0x0080_0060]);
    // The second view: the last, with a list.
    scene_words(&mut bus, 0x8e00_00c0, &[8, 0x0100_0000, 0x0480_0100]);
    // The first view's node: a model in the memory the games write, and a
    // node beside it in the first memory with a model above that memory.
    scene_words(&mut bus, 0x8e00_0180, &[5, 0x2000_0002, 0, 0, 0, 0x0100_0800, 0x0004_0000, 0x7fff_7fff]);
    scene_words(&mut bus, 0x8c10_0000, &[0x12, 0, 0, 0, 0, 0x0180_0002, 0x0100_0000, 0]);
    // The list: the node in the first memory again, an entry with
    // nothing, and last a node that leads down to the first view's.
    scene_words(&mut bus, 0x8e00_0400, &[0x0004_0000, 0x0104_0000, 0x0280_0200]);
    scene_words(&mut bus, 0x8e00_0800, &[6, 0, 0, 0, 0, 0x0080_0060, 0x0100_0000, 0]);
    // The models. In the memory: a polygon of four corners (7 words and
    // 16), then one that shares two of them (7 and 8) and is the last.
    scene_words(&mut bus, 0x9800_2000, &[scene::POLYGON_FOUR]);
    scene_words(&mut bus, 0x9800_2000 + 4 * 23, &[scene::POLYGON_FOUR | 6, scene::POLYGON_LAST]);
    // In the model ROM, at its word 2: a single polygon of three corners.
    let rom = [0, 0, 0, scene::POLYGON_LAST];
    let models = scene::Models { written: &bus.pci13.memories[3], rom: Some(&rom) };
    assert_eq!((models.model(0x800), models.model(0x80_0002)), (Some((2, 38)), Some((1, 19))));
    assert_eq!(scene::polygon_words(7), 7, "all three corners shared");
    let s = scene::walk(&bus.pci13, Some(&rom), scene::Layout::EIGHT);
    assert_eq!((s.views, s.nodes, s.lists, s.gave_up), (2, 6, 1, false));
    assert_eq!(s.models.iter().copied().collect::<Vec<_>>(), [0x800, 0x80_0002]);
    assert_eq!((s.models_written(), s.polygons, s.endless), (1, 3, 0));
    // Without the ROM its model has no end.
    let s = scene::walk(&bus.pci13, None, scene::Layout::EIGHT);
    assert_eq!((s.polygons, s.endless), (2, 1));
    assert_eq!(scene::word(&bus.pci13, 0x0080_0061), 0x2000_0002);
    // A node's last word is how far its models reach, and one that
    // reaches nowhere is not gone into: the nodes beside it still are.
    assert_eq!(
        (scene::radius(0x7fff), scene::radius(0), scene::radius(0x3940)),
        (2047.0 * 2f32.powi(21), 1.0, 1.3125 * 16384.0)
    );
    assert!(scene::radius(0xa29d_a29d) < 1e-7);
    scene_words(&mut bus, 0x8c10_0000, &[0x12, 0, 0, 0, 0, 0x0180_0002, 0x0100_0000, 0xa29d_a29d]);
    let s = scene::walk(&bus.pci13, Some(&rom), scene::Layout::EIGHT);
    assert_eq!((s.nodes, s.models.iter().copied().collect::<Vec<_>>()), (6, vec![0x800]));
    scene_words(&mut bus, 0x8c10_0000, &[0x12, 0, 0, 0, 0, 0x0180_0002, 0x0100_0000, 0]);
    // A node with bit 3 in its first word links to four links, of the
    // kind its own link says: the first of them is followed.
    scene_words(&mut bus, 0x8c10_0000, &[0x1a, 0, 0, 0, 0, 0x0104_0010, 0x0100_0000, 0]);
    scene_words(&mut bus, 0x8c10_0040, &[0x0080_0002, 0x0000_0800, 0x0000_0800, 0x0100_0800]);
    let s = scene::walk(&bus.pci13, Some(&rom), scene::Layout::EIGHT);
    assert_eq!((s.nodes, s.models.iter().copied().collect::<Vec<_>>()), (6, vec![0x800, 0x80_0002]));
    scene_words(&mut bus, 0x8c10_0000, &[0x1a, 0, 0, 0, 0, 0x0004_0010, 0x0100_0000, 0]);
    scene_words(&mut bus, 0x8c10_0040, &[0x0104_0020, 0, 0, 0x0100_0000]);
    scene_words(&mut bus, 0x8c10_0080, &[0x12, 0, 0, 0, 0, 0x0100_0800, 0x0100_0000, 0]);
    let s = scene::walk(&bus.pci13, Some(&rom), scene::Layout::EIGHT);
    assert_eq!((s.nodes, s.models.iter().copied().collect::<Vec<_>>()), (9, vec![0x800]));
    scene_words(&mut bus, 0x8c10_0000, &[0x12, 0, 0, 0, 0, 0x0180_0002, 0x0100_0000, 0]);
    // A link of all ones is nothing, and no list to read.
    scene_words(&mut bus, 0x8e00_00c0, &[8, 0x0100_0000, 0x0fff_ffff]);
    let s = scene::walk(&bus.pci13, Some(&rom), scene::Layout::EIGHT);
    assert_eq!((s.views, s.lists, s.gave_up), (2, 0, false));
    scene_words(&mut bus, 0x8e00_00c0, &[8, 0x0100_0000, 0x0480_0100]);
    // A list's entry is one node: a link on from it is not followed
    // (`harley`'s lead back into their list; here to the entry itself).
    scene_words(&mut bus, 0x8e00_0800, &[6, 0, 0, 0, 0, 0x0100_0800, 0x0080_0200, 0]);
    let s = scene::walk(&bus.pci13, Some(&rom), scene::Layout::EIGHT);
    assert_eq!((s.views, s.lists, s.gave_up), (2, 1, false));
    // Data that is no scene: a view's node beside itself. The walk
    // gives up.
    scene_words(&mut bus, 0x8e00_0180 + 4 * 6, &[0x0080_0060]);
    assert!(scene::walk(&bus.pci13, None, scene::Layout::EIGHT).gave_up);
}

/// A model's corners go where its nodes put them: a node's matrix (of
/// the view's table) or its offset, the node nearest the model first.
#[test]
fn the_scenes_corners_are_placed_by_their_nodes() {
    let f = f32::to_bits;
    let mut bus = Bus::new(roms_with_data());
    pci_select(&mut bus, 13, 0x10);
    bus.write32(PCI_DATA, 0x8000_0000u32.swap_bytes());
    // One view: its node at word 0x40 of its memory, its matrices at 0x100.
    scene_words(&mut bus, 0x8e00_0000, &[8, 0x0100_0000, 0x0080_0040]);
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_MATRICES, &[0x0080_0100]);
    // The node: matrix 1, and under it one with an offset of 10 along z
    // and a model.
    scene_words(&mut bus, 0x8e00_0100, &[0x06, 0x2000_0001, 0, 0, 0, 0x0080_0050, 0x0100_0000, 0]);
    scene_words(&mut bus, 0x8e00_0140, &[0x12, 0, 0, 0, f(10.0), 0x0100_0800, 0x0100_0000, 0]);
    // Matrix 1: an offset of 100 along x, and a quarter turn about z.
    let turn = [100.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0].map(f);
    scene_words(&mut bus, 0x8e00_0400 + 4 * scene::MATRIX_WORDS, &turn);
    // The model: one polygon of three corners, 1 along x, 2 along y and 3
    // along z.
    let unit = scene::Layout::EIGHT.corner_unit() as u32;
    let mut model = vec![0, scene::POLYGON_LAST, 0, 0, 0, 0, 0];
    model.extend([unit, 0, 0, 0xaaaa, 0, 2 * unit, 0, 0xbbbb, 0, 0, 3 * unit, 0xcccc]);
    scene_words(&mut bus, 0x9800_2000, &model);
    let points = scene::points(&bus.pci13, None, scene::Layout::EIGHT, 100);
    let at: Vec<[f32; 3]> = points.iter().map(|p| p.at).collect();
    assert_eq!(at, [[100.0, -1.0, 10.0], [102.0, 0.0, 10.0], [100.0, 0.0, 13.0]]);
    assert!(points.iter().all(|p| p.view == 0 && p.model == 0x800));
    assert_eq!(scene::points(&bus.pci13, None, scene::Layout::EIGHT, 2).len(), 2, "no more than asked for");
    // A board with newer chips has nodes of ten words: the same node
    // laid out that way goes to the same places.
    scene_words(&mut bus, 0x8e00_0100, &[0x06, 0, 0x101, 0x2000_0001, 0, 0, 0, 0x0080_0050, 0x0100_0000, 0]);
    scene_words(&mut bus, 0x8e00_0140, &[0x12, 0, 0, 0, 0, 0, f(10.0), 0x0100_0800, 0x0100_0000, 0]);
    let ten = scene::Layout { corner_bits: 15, ..scene::Layout::TEN };
    assert_eq!(scene::points(&bus.pci13, None, ten, 100), points);
    // A node with an offset is placed by it alone, whatever matrix its
    // word numbers (`vf3a`'s flags `0x16`: the number is the next
    // node's, or nobody's).
    scene_words(&mut bus, 0x8e00_0100, &[0x16, 0, 0, 0x2000_0001, 0, 0, f(10.0), 0x0100_0800, 0x0100_0000, 0]);
    let by_offset: Vec<[f32; 3]> = scene::points(&bus.pci13, None, ten, 100).iter().map(|p| p.at).collect();
    assert_eq!(by_offset, [[1.0, 0.0, 10.0], [0.0, 2.0, 10.0], [0.0, 0.0, 13.0]]);
    scene_words(&mut bus, 0x8e00_0100, &[0x06, 0, 0x101, 0x2000_0001, 0, 0, 0, 0x0080_0050, 0x0100_0000, 0]);
    scene_words(&mut bus, 0x8e00_0140, &[0x12, 0, 0, 0, 0, 0, f(10.0), 0x0100_0800, 0x0100_0000, 0]);
    // Its corners count in units sixteen times finer.
    let finer: Vec<[f32; 3]> = scene::points(&bus.pci13, None, scene::Layout::TEN, 100).iter().map(|p| p.at).collect();
    assert_eq!(finer, [[100.0, -0.0625, 10.0], [100.125, 0.0, 10.0], [100.0, 0.0, 10.1875]]);
    assert_eq!(scene::Layout::of(&scan::VERSIONS), scene::Layout::EIGHT);
    assert_eq!(scene::Layout::of(&[3, 2, 3, 2, 3]), scene::Layout::TEN, "scud's chips");
    // Matrix 0 is the eye's axes: ahead, right and down. With `vf3a`'s
    // (-z, x, -y) the corners stay where they were; with `srally2`'s
    // (z, x, -y) what was behind the eye is ahead of it.
    scene_words(&mut bus, 0x8e00_0100, &[0x06, 0x2000_0001, 0, 0, 0, 0x0080_0050, 0x0100_0000, 0]);
    scene_words(&mut bus, 0x8e00_0140, &[0x12, 0, 0, 0, f(10.0), 0x0100_0800, 0x0100_0000, 0]);
    let places = |bus: &Bus| scene::points(&bus.pci13, None, scene::Layout::EIGHT, 1)[0].at;
    scene_words(&mut bus, 0x8e00_0400, &[0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0, 0.0, -1.0, 0.0].map(f));
    assert_eq!(places(&bus), [100.0, -1.0, 10.0]);
    scene_words(&mut bus, 0x8e00_0400, &[0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, -1.0, 0.0].map(f));
    assert_eq!(places(&bus), [100.0, -1.0, -10.0]);
    // A node without bit 4 in its first word has no offset, whatever
    // its three words hold.
    scene_words(&mut bus, 0x8e00_0100, &[5, 0x2000_0001, 0, 0, f(10.0), 0x0100_0800, 0x0100_0000, 0]);
    assert_eq!(places(&bus), [100.0, -1.0, 0.0]);
    // And one with bit 4 has no matrix, whatever number its word
    // holds.
    scene_words(&mut bus, 0x8e00_0100, &[0x11, 0x2000_0001, 0, 0, f(10.0), 0x0100_0800, 0x0100_0000, 0]);
    assert_eq!(places(&bus), [1.0, 0.0, -10.0]);
    // A placing of a placing: the inner one first.
    let outer = scene::matrix(&bus.pci13, 0x0080_0100, 1);
    let both = outer.of(&scene::Placing::offset([1.0, 2.0, 3.0]));
    assert_eq!(both.apply([0.0; 3]), [102.0, -1.0, 3.0]);
    assert_eq!(scene::Placing::NONE.of(&outer), outer);
}

/// A scene for smooth motion's tests: one view that sees 496 by 384
/// points, looking along -z, and a node for each place in `at`, one
/// beside the other, each placed there by a matrix of its own (the
/// first node by matrix 1) and each placing the same model, a triangle
/// for both sides.
fn smooth_scene(bus: &mut Bus, at: &[[f32; 3]]) {
    let f = f32::to_bits;
    pci_select(bus, 13, 0x10);
    bus.write32(PCI_DATA, 0x8000_0000u32.swap_bytes());
    let mut view = vec![0u32; scene::VIEW_WORDS as usize];
    view[1] = 0x0100_0000;
    view[2] = 0x0080_0040;
    view[scene::VIEW_ACROSS as usize] = f(1.0);
    view[scene::VIEW_DOWN as usize] = f(1.0);
    view[scene::VIEW_CENTRE_DOWN as usize] = f(0.5);
    view[scene::VIEW_CENTRE_ACROSS as usize] = f(0.5);
    view[scene::VIEW_SIZE as usize] = (496 * 4 - 1) | (384 * 4) << 16;
    view[scene::VIEW_MATRICES as usize] = 0x0080_0100;
    scene_words(bus, 0x8e00_0000, &view);
    // Matrix 0, the eye: `vf3a`'s axes, so what the nodes place stays
    // where it is; the nodes' turned not at all.
    let mut table = vec![0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0, 0.0, -1.0, 0.0];
    for (k, t) in at.iter().enumerate() {
        let k = k as u32;
        let next = if k as usize + 1 < at.len() { 0x0080_0050 + 0x10 * k } else { 0x0100_0000 };
        scene_words(bus, 0x8e00_0100 + 0x40 * k, &[0x06, 0x2000_0001 + k, 0, 0, 0, 0x0100_0800, next, 0]);
        table.extend([t[0], t[1], t[2], 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    }
    scene_words(bus, 0x8e00_0400, &table.iter().map(|x| f(*x)).collect::<Vec<_>>());
    let unit = scene::Layout::EIGHT.corner_unit() as u32;
    let mut model = vec![0, scene::POLYGON_LAST | 0x10, 0, 0, 0, 0, 0x0080_0000];
    model.extend([0, 0, 0, 0, unit, 0, 0, 0, 0, unit, 0, 0]);
    scene_words(bus, 0x9800_2000, &model);
}

/// The middles across of the list's polygons, left to right.
fn middles(list: &draw::List) -> Vec<f32> {
    let mut x: Vec<f32> = list
        .items
        .iter()
        .map(|i| list.spots(i).iter().map(|s| s[0]).sum::<f32>() / list.spots(i).len() as f32)
        .collect();
    x.sort_by(f32::total_cmp);
    x
}

/// Smooth motion: a node that moved is drawn part way between its two
/// frames' places; one that appeared is drawn where frame N has it; the
/// list taken for in-betweens is the list itself; and nothing is
/// blended across a load (a new epoch) or a gap in the pictures.
#[test]
fn smooth_motion_blends_what_moved_and_draws_what_appeared_at_frame_n() {
    use crate::smooth::{Recorder, MOST_GAP};
    let mut bus = Bus::new(roms_with_data());
    let (mut kept, layout) = (draw::Kept::default(), scene::Layout::EIGHT);
    let mut recorder = Recorder::default();
    // Frame N-1: node A, and node C standing still to its right.
    let c = [6.0, 0.0, -20.0];
    smooth_scene(&mut bus, &[[0.0, 0.0, -20.0], c]);
    let (list, taken) = draw::list_taken(&mut kept, &bus.pci13, None, layout, None, 0);
    assert_eq!(middles(&list), middles(&draw::list(&bus.pci13, None, layout, None)));
    assert_eq!(taken.models().len(), 2);
    assert_eq!(taken.models()[0].reached.node, 0x0080_0040);
    let first = recorder.next(Arc::new(taken), 10, 0);
    assert!(first.still() && first.list(0.5).is_none(), "nothing before it");
    // Frame N: A moved 2 along x; B, beside them, is new (the same model,
    // at the left).
    smooth_scene(&mut bus, &[[2.0, 0.0, -20.0], c, [-5.0, 0.0, -20.0]]);
    let (list, taken) = draw::list_taken(&mut kept, &bus.pci13, None, layout, None, 0);
    let ends = middles(&list);
    assert_eq!(ends.len(), 3);
    assert_eq!(middles(&taken.list(None)), ends, "taken as listed");
    let between = recorder.next(Arc::new(taken), 11, 0);
    assert_eq!((between.gap, between.plan().matched, between.still()), (1, 2, false));
    let p = between.placings(0.5);
    assert_eq!((p[0].t, p[1].t, p[2].t), ([1.0, 0.0, -20.0], c, [-5.0, 0.0, -20.0]));
    // B, the left one, where frame N has it; A half way from where it was
    // (frame N-1's, t = 0) to frame N's; C where it stood.
    let mid = middles(&between.list(0.5).unwrap());
    let start = middles(&between.list(0.0).unwrap());
    assert_eq!((mid[0], start[0], mid[2]), (ends[0], ends[0], ends[2]));
    assert!(start[1] < mid[1] && mid[1] < ends[1], "{start:?} {mid:?} {ends:?}");
    assert!((mid[1] - (start[1] + ends[1]) / 2.0).abs() < 0.01);
    assert!(between.list(1.0).is_none(), "frame N's own");
    // A load: the next frame is of another run, and matched with nothing.
    smooth_scene(&mut bus, &[[3.0, 0.0, -20.0], c, [-5.0, 0.0, -20.0]]);
    let (_, taken) = draw::list_taken(&mut kept, &bus.pci13, None, layout, None, 0);
    let loaded = recorder.next(Arc::new(taken), 12, 1);
    assert!(loaded.still() && loaded.list(0.5).is_none());
    // Nor across a gap longer than a slow game's frames.
    let (_, taken) = draw::list_taken(&mut kept, &bus.pci13, None, layout, None, 0);
    assert!(recorder.next(Arc::new(taken), 12 + MOST_GAP + 1, 1).still());
    // A game drawing every other frame: blended over both.
    let (_, taken) = draw::list_taken(&mut kept, &bus.pci13, None, layout, None, 0);
    let slow = recorder.next(Arc::new(taken), 12 + MOST_GAP + 3, 1);
    assert_eq!(slow.gap, 2);
}

/// A polygon's corners in order: those it shares with the one before
/// it, as that one had them, then its own.
#[test]
fn a_polygons_corners_are_the_shared_ones_then_its_own() {
    // Each coordinate with a part of the corner's normal in its low byte.
    let corner = |n: u32| [n << 8 | 0x7f, (10 * n) << 8 | 0x81, (100 * n) << 8, 0x1000 + n];
    // Four corners; then four with the first's corners 1 and 2 and two
    // new; then three with that one's corners 0 and 3 and one new.
    let mut words = vec![scene::POLYGON_FOUR, 3, 0, 0, 0xff80_4000, 0, 0];
    words.extend([1, 2, 3, 4].map(corner).concat());
    words.extend([scene::POLYGON_FOUR | 0b0110, 0, 0, 0, 0, 0, 0]);
    words.extend([5, 6].map(corner).concat());
    words.extend([0b1001, scene::POLYGON_LAST | 0x4000_0000, 0, 0xc000_0000, 0, 0, 0]);
    words.extend(corner(7));
    let models = scene::Models { written: &[], rom: Some(&words) };
    let polygons = models.polygons(scene::MODEL_ROM);
    let numbers = |p: &scene::Polygon| p.corners.iter().map(|c| c.at[0] >> 8).collect::<Vec<_>>();
    assert_eq!(polygons.iter().map(numbers).collect::<Vec<_>>(), [vec![1, 2, 3, 4], vec![2, 3, 5, 6], vec![2, 6, 7]]);
    assert_eq!(
        polygons[1].corners[0],
        scene::Corner { at: [2 << 8, 20 << 8, 200 << 8], normal: [127, -127, 0], texture: 0x1002 }
    );
    assert_eq!(polygons[0].colour(), [0xff, 0x80, 0x40]);
    assert_eq!(polygons[2].normal(), [1.0, 0.0, -1.0], "the top 24 bits, signed, a unit at 0x400000");
    assert_eq!(polygons[1].corners[2].place(256.0), [5.0, 50.0, 500.0], "the low bytes are not part of where it is");
}

/// The 2D device: tiles, maps and colours in one memory that reads
/// back, a word a line for which layers show, and its registers.
#[test]
fn the_2d_devices_layers_are_tiles_from_its_one_memory() {
    let mut bus = Bus::new(roms_with_data());
    let word = |bus: &mut Bus, at: usize, w: u32| bus.write32(tiles::BASE + at as u32, w.swap_bytes());
    let register = |bus: &mut Bus, at: u32, w: u32| bus.write32(tiles::REGISTERS + at, w.swap_bytes());
    // Layer 2 in front of the 3D picture, layer 0 with points of four bits.
    register(&mut bus, tiles::SETTINGS, 0x1400);
    assert!(bus.tiles.in_front(2) && !bus.tiles.in_front(3) && bus.tiles.four_bits(0) && !bus.tiles.four_bits(2));
    // Colours: 0 see-through, 0x105 red, 0x106 see-through, 0x100 blue, 0x12 green.
    for (colour, value) in [(0, 0x8000), (0x105, 0x001f), (0x106, 0x8000), (0x100, 0x7c00), (0x12, 0x03e0)] {
        word(&mut bus, tiles::COLOURS + 4 * colour, value);
    }
    // Layer 2's first entry: tile 0x104 of 8-bit points, whose colours
    // are 0x100 and up; its first points 5, 6, 0, 0.
    word(&mut bus, tiles::MAPS + 2 * tiles::MAP_BYTES, 0x0104_0000);
    word(&mut bus, 0x104 * 64, 0x0506_0000);
    let t = &bus.tiles;
    assert_eq!([t.map_point(2, 0, 0), t.map_point(2, 1, 0), t.map_point(2, 2, 0)], [0x001f, 0x8000, 0x7c00]);
    assert_eq!(t.map_point(2, 8, 0), 0x8000, "the next entry is tile 0, all colour 0");
    // Layer 0's second entry: the second half of tile 0x13's 64 bytes,
    // points of four bits, colours 0x10 and up; its first point 2.
    word(&mut bus, tiles::MAPS, 0x0000_8013);
    word(&mut bus, 0x13 * 64 + 32, 0x2000_0000);
    word(&mut bus, tiles::COLOURS + 4 * 0x10, 0x8000);
    assert_eq!([bus.tiles.map_point(0, 8, 0), bus.tiles.map_point(0, 9, 0)], [0x03e0, 0x8000]);
    // Which layers show: a bit a column of 32 points, a word a line.
    word(&mut bus, tiles::LINES, 0xffff_ffff);
    word(&mut bus, tiles::LINES + 4, 0x7fff_7fff);
    let t = &bus.tiles;
    assert_eq!([t.showing(0, 0), t.showing(0, 1), t.showing(32, 1)], [[0, 2], [1, 3], [0, 2]]);
    assert_eq!(t.colour(0, 0, true), Some([255, 0, 0]), "layer 2, in front");
    assert_eq!((t.colour(1, 0, true), t.colour(0, 0, false)), (None, None));
    assert_eq!(t.colour(8, 0, false), Some([0, 255, 0]), "layer 0, behind");
    // With no scene the screen is the layers.
    let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, Some(&bus.tiles));
    assert_eq!((p.width, p.height), (tiles::WIDTH, tiles::HEIGHT));
    assert_eq!((&p.rgb[..6], &p.rgb[24..27]), (&[255, 0, 0, 0, 0, 0][..], &[0, 255, 0][..]));
    // The fades: the first register is layers 0 and 1's, the second
    // layers 2 and 3's; three signed bytes, -128 black and 124 white.
    register(&mut bus, tiles::FADE, 0x0080_8080);
    register(&mut bus, tiles::FADE + 4, 0x007c_7c7c);
    let t = &bus.tiles;
    assert_eq!((t.colour(8, 0, false), t.colour(0, 0, true)), (Some([0, 0, 0]), Some([255, 255, 255])));
    register(&mut bus, tiles::FADE, 0x00f0_f0f0);
    register(&mut bus, tiles::FADE + 4, 0x0020_2020);
    let t = &bus.tiles;
    assert_eq!((t.colour(8, 0, false), t.colour(0, 0, true)), (Some([0, 223, 0]), Some([255, 65, 65])));
    // lostwsga's sky behind its T. rex, the three bytes apart: a grey
    // blue cloud keeps its red and green, half of each, and a little
    // more of its blue (the top byte).
    assert_eq!([84, 118, 170].map(|c| tiles::faded(c, -64)), [42, 59, 85]);
    assert_eq!(tiles::faded(170, -56), 95);
    assert_eq!([tiles::faded(200, 0), tiles::faded(200, 127), tiles::faded(0, 62)], [200, 255, 127]);
    word(&mut bus, tiles::COLOURS + 4 * 0x12, 0x7fff);
    register(&mut bus, tiles::FADE, 0x00c8_c0c0);
    assert_eq!(bus.tiles.colour(8, 0, false), Some([127, 127, 143]));
    word(&mut bus, tiles::COLOURS + 4 * 0x12, 0x03e0);
    register(&mut bus, tiles::FADE, 0);
    register(&mut bus, tiles::FADE + 4, 0);
    // A layer's scroll: the shown point is the map's that much further on.
    register(&mut bus, tiles::SCROLL + 8, 0x8000_0000 | 8 << 16 | 2);
    assert_eq!([bus.tiles.point(2, 0, 0), bus.tiles.point(2, 0, 504)], [0x8000, 0x7c00]);
    // A scroll for each line, as `daytona2` moves its banner: bit 15 of
    // the register, and the layer's table of 16 bits a line, the even
    // line's in the high half, bit 15 set in each. The tile's second
    // row is 0, 5, 6, 0.
    word(&mut bus, 0x104 * 64 + 8, 0x0005_0600);
    register(&mut bus, tiles::SCROLL + 8, 0x8000_0000);
    assert_eq!([bus.tiles.point(2, 0, 0), bus.tiles.point(2, 0, 1)], [0x001f, 0x7c00]);
    register(&mut bus, tiles::SCROLL + 8, 0x8000_0000 | tiles::SCROLL_BY_LINE);
    word(&mut bus, tiles::LINE_SCROLLS + 2 * tiles::LINE_SCROLL_BYTES, 0x8002_8001);
    assert_eq!([bus.tiles.point(2, 0, 0), bus.tiles.point(2, 0, 1)], [0x7c00, 0x001f]);
    // The memory reads back; the registers are not known to.
    assert_eq!(bus.read32(tiles::BASE + 0x104 * 64), 0x0506_0000u32.swap_bytes());
    assert_eq!(bus.read32(tiles::REGISTERS + tiles::SETTINGS), 0);
    assert_eq!(bus.tiles.register(tiles::SETTINGS), 0x1400);
}

/// The whole screen's layers, made a tile at a time, are what each
/// point's colour says: over memories of anything, the registers too.
#[test]
fn the_2d_layers_of_a_screen_are_its_points_colours() {
    let mut seed = 0x2545_f491u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for round in 0..4 {
        let mut t = tiles::Device::default();
        for at in (0..tiles::COLOURS + 4 * 0x8000).step_by(4) {
            t.write(tiles::BASE + at as u32, 4, next());
        }
        for r in (0..0x80).step_by(4) {
            t.write(tiles::REGISTERS + r, 4, if round == 0 { 0 } else { next() });
        }
        for (front, layers) in [false, true].into_iter().zip(t.layers()) {
            for (at, here) in layers.as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (at % tiles::WIDTH, at / tiles::WIDTH);
                let colour = t.colour(x, y, front).map_or([0; 4], |[r, g, b]| [r, g, b, 255]);
                assert_eq!(*here, colour, "round {round}, {x}, {y}, in front: {front}");
            }
        }
    }
}

/// Pictures go on one of two sheets, where the word sent with them
/// says, their points in tiles; the device takes some from the model
/// ROM itself.
#[test]
fn pictures_sent_to_device_13_are_laid_out_on_its_sheets() {
    let mut bus = Bus::new(roms_with_data());
    pci_select(&mut bus, 13, 0x10);
    bus.write32(PCI_DATA, 0x8000_0000u32.swap_bytes());
    // 32 by 32 at 64, 96 of sheet 1, its point n holding n.
    let word = pci13::PICTURE_POINTS | 1 << 20 | 3 << 7 | 2 | 0x3040;
    assert_eq!(pci13::picture_place(word), (1, 64, 96, 32, 32));
    assert_eq!(pci13::picture_place(0x00e6_f448), (0, 256, 256, 256, 256), "one of vf3a's");
    let points: Vec<u32> = (0..512).map(|k| (2 * k) << 16 | (2 * k + 1)).collect();
    let mut sent = vec![(4 + 32 * 32) * 4 - 4, word];
    sent.extend(&points);
    scene_words(&mut bus, 0x9400_0000, &sent[..sent.len() - 1]);
    assert_eq!(bus.pci13.pictures, 0, "not all of it yet");
    scene_words(&mut bus, 0x9400_0000 + 4 * (sent.len() as u32 - 1), &sent[sent.len() - 1..]);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (1, 0));
    let at = |x: usize, y: usize| bus.pci13.point(1, 64 + x, 96 + y);
    assert_eq!([at(0, 0), at(1, 0), at(0, 1), at(1, 1), at(2, 0), at(0, 2)], [0, 1, 2, 3, 4, 16], "fours of 2 by 2");
    assert_eq!([at(8, 0), at(0, 8), at(31, 31)], [64, 256, 1023], "tiles of 8 by 8, four to a row");
    assert_eq!((bus.pci13.point(0, 65, 96), bus.pci13.point(1, 63, 96)), (0, 0));
    assert_eq!(pci13::point_place(64 * 33 + 63, 256, 256), (15, 15), "32 tiles to a row of 256");
    assert_eq!(bus.pci13.point_of(1, 1, 32, 48), 0, "no smaller size was sent");
    // The same with its smaller sizes after it, 16 by 16 down to 2 by
    // 2, each one's point n holding n more than the size before's
    // last: they go on the smaller sheets, at half the place each time.
    let with_smaller: Vec<u32> = (0..682).map(|k| (2 * k) << 16 | (2 * k + 1)).collect();
    let mut all = vec![(4 + 1364) * 4 - 4, word];
    all.extend(&with_smaller);
    scene_words(&mut bus, 0x9400_0000, &all);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (2, 0));
    let of = |level: usize, x: usize, y: usize| bus.pci13.point_of(1, level, (64 >> level) + x, (96 >> level) + y);
    assert_eq!([of(0, 31, 31), of(1, 0, 0), of(1, 1, 1), of(1, 8, 0), of(1, 15, 15)], [1023, 1024, 1027, 1088, 1279]);
    assert_eq!(
        [of(2, 0, 0), of(2, 7, 7), of(3, 0, 0), of(3, 2, 0), of(3, 0, 2), of(3, 3, 3)],
        [1280, 1343, 1344, 1348, 1352, 1359]
    );
    assert_eq!([of(4, 0, 0), of(4, 1, 1), of(5, 0, 0)], [1360, 1363, 0], "down to 2 by 2");
    assert_eq!(pci13::point_place(5, 4, 2), (3, 0), "a tile no taller than the picture");
    assert_eq!(bus.pci13.sheets().len(), pci13::level_from(pci13::LEVELS));
    // A table is not a picture.
    scene_words(&mut bus, 0x9400_0000, &[20, pci13::PICTURE_TABLE, 0]);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (2, 1));
    // `harley` sends a picture's smaller sizes alone, and its full
    // size alone: each leaves what the other sent.
    let smaller: Vec<u32> = (0..170).map(|k| (5000 + 2 * k) << 16 | (5001 + 2 * k)).collect();
    let mut only = vec![(4 + 340) * 4 - 4, word | pci13::PICTURE_SMALLER_ONLY];
    only.extend(&smaller);
    scene_words(&mut bus, 0x9400_0000, &only);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (3, 1));
    let of = |level: usize, x: usize, y: usize| bus.pci13.point_of(1, level, (64 >> level) + x, (96 >> level) + y);
    assert_eq!([of(0, 31, 31), of(1, 0, 0), of(1, 1, 1), of(2, 0, 0)], [1023, 5000, 5003, 5256]);
    let full: Vec<u32> = (0..512).map(|k| (7000 + 2 * k) << 16 | (7001 + 2 * k)).collect();
    let mut only = vec![(4 + 1024) * 4 - 4, word | pci13::PICTURE_FULL_ONLY];
    only.extend(&full);
    scene_words(&mut bus, 0x9400_0000, &only);
    let of = |level: usize, x: usize, y: usize| bus.pci13.point_of(1, level, (64 >> level) + x, (96 >> level) + y);
    assert_eq!([of(0, 0, 0), of(0, 31, 31), of(1, 0, 0)], [7000, 8023, 5000]);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (4, 1));
    // One in the model ROM, 0x100 words in, for the corner of sheet 0.
    let mut rom = vec![0; 0x100];
    rom.extend([sent[0], pci13::PICTURE_POINTS | 0x3040]);
    rom.extend(&points);
    bus.roms.models = Some(rom.into());
    scene_words(&mut bus, 0x9000_0000, &[scene::MODEL_ROM + 0x100]);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures, bus.pci13.word), (5, 1, 0x0080_0100));
    assert_eq!((bus.pci13.point(0, 1, 1), bus.pci13.point(0, 31, 31)), (3, 1023));
    scene_words(&mut bus, 0x9000_0000, &[scene::MODEL_ROM + 0x10_0000]);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (5, 2), "nothing there");
    // Named in three words, as `lostwsga` does: where the points are
    // (the ROM's two words in front of them not counted), the word
    // that says where they go, and the length.
    let to = pci13::PICTURE_POINTS | 5 << 7 | 0x3040;
    let points_at = scene::rom_from(bus.roms.models()).1 + 0x102;
    scene_words(&mut bus, 0x9000_0000, &[points_at, to, sent[0]]);
    assert_eq!(bus.pci13.pictures, 6);
    assert_eq!((bus.pci13.point(0, 1, 160 + 1), bus.pci13.point(0, 31, 160 + 31)), (3, 1023));
    // Pictures of 8-bit points, four to a word: the two kinds are the
    // two bytes of the sheet's points, and each leaves the other.
    let bytes = |from: u32| -> Vec<u32> {
        (0..256).map(|k| u32::from_be_bytes([0, 1, 2, 3].map(|b| (from + 4 * k + b) as u8))).collect()
    };
    for (kind, from) in [(pci13::PICTURE_BYTES_A, 0), (pci13::PICTURE_BYTES_B, 100)] {
        let mut sent = vec![(4 + 512) * 4 - 4, kind | pci13::PICTURE_FULL_ONLY | 1 << 20 | 3 << 7 | 2 | 0x3040];
        sent.extend(bytes(from));
        scene_words(&mut bus, 0x9400_0000, &sent);
    }
    // (The first of the three words, taken alone, named nothing.)
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (8, 3));
    let at = |x: usize, y: usize| bus.pci13.point(1, 64 + x, 96 + y);
    assert_eq!([at(0, 0), at(1, 0), at(0, 1), at(2, 0)], [100 << 8, 101 << 8 | 1, 102 << 8 | 2, 104 << 8 | 4]);
}

/// Word 4's top three bytes are a polygon's colour only with bit 1 of
/// word 1: without it they are a number of something else (`vf3a`'s
/// Shun), and the polygon is white, its texture as it is.
#[test]
fn a_polygons_colour_counts_with_its_bit() {
    let polygon = |header: [u32; 7]| scene::Polygon { header, corners: Vec::new() };
    assert_eq!(polygon([0, 0x0b, 0, 0, 0x0010_0164, 0, 0x0480_8400]).colour(), [0x00, 0x10, 0x01]);
    assert_eq!(polygon([0, 0x09, 0, 0, 0x0010_0164, 0, 0x0480_8400]).colour(), [255; 3]);
    // With no texture either (`fvipers2`'s shadows): black.
    assert_eq!(polygon([0, 0x19, 0, 0, 0x0110_1000, 0, 0x0081_8000]).colour(), [0; 3]);
    assert_eq!(polygon([0, 0x1b, 0, 0, 0x0110_1000, 0, 0x0081_8000]).colour(), [0x01, 0x10, 0x10]);
}

/// A node's word 2 (the later layout) moves its polygons' textures on
/// the sheets: `spikeout`'s fighters, `vs2`'s flags, `srally2`'s banner,
/// `daytona2`'s cars to choose from.
#[test]
fn a_node_moves_its_textures() {
    assert_eq!(scene::texture_moved(0x0000_0808), None, "bit 15 clear: no move");
    assert_eq!(scene::texture_moved(0x0000_8000), Some([0, 0]));
    assert_eq!(scene::texture_moved(0x0000_8008), Some([0, 256]));
    assert_eq!(scene::texture_moved(0x0000_8808), Some([512, 256]));
    assert_eq!(scene::texture_moved(0x0000_9008), Some([1024, 256]));
    assert_eq!(scene::texture_moved(0x0000_8820), Some([512, 0]), "bit 5 is not read");
    assert_eq!(scene::texture_moved(0x0000_ae78), Some([896, 768 + 1024]), "bit 6: the other sheet");
    let polygon = scene::Polygon { header: [0, 0, 0, 0x10, 0xffff_ff20, 0x60, 0x0480_8400], corners: Vec::new() };
    let texture = polygon.texture().unwrap();
    assert_eq!((texture.sheet, texture.x, texture.y), (0, 0, 0));
    let moved = texture.moved([896, 768 + 1024]);
    assert_eq!((moved.sheet, moved.x, moved.y, moved.width, moved.height), (1, 896, 768, 128, 32));
    // Off the end of the second sheet and the right edge: round to the start.
    let moved = moved.moved([1024 + 128, 512]);
    assert_eq!((moved.sheet, moved.x, moved.y), (0, 0, 256));
    // Bit 14 takes them to the other sheet as bit 6 does (`daytona2`'s
    // cars to choose from: 1,536 across from the second sheet's 832 to
    // the first's 320); both, none (unconfirmed).
    assert_eq!(scene::texture_moved(0x0000_f808), Some([1536, 256 + 1024]), "bit 14: the other sheet");
    assert_eq!(scene::texture_moved(0x0000_ad7f), Some([832, 992 + 1024]), "bit 13 is not read");
    assert_eq!(scene::texture_moved(0x0000_c040), Some([0, 0]), "bits 6 and 14: the same sheet");
    let car = scene::Polygon { header: [0, 0, 0, 0xca, 0xffff_ff6d, 0x6c, 0x0480_8420], corners: Vec::new() };
    let car = car.texture().unwrap();
    assert_eq!((car.sheet, car.x, car.y, car.width, car.height), (1, 832, 384, 64, 128));
    let moved = car.moved(scene::texture_moved(0x0000_f808).unwrap());
    assert_eq!((moved.sheet, moved.x, moved.y), (0, 320, 640));
}

/// A polygon's texture is a part of a sheet, named in its words.
#[test]
fn a_polygon_names_its_textures_place_on_a_sheet() {
    let polygon = |header: [u32; 7]| scene::Polygon { header, corners: Vec::new() };
    // 256 by 128 at 800, 512 of sheet 1, its corners counting points.
    let plain = polygon([0, 0x40, 0, 0xc0 | 3 << 3 | 2, 0xffff_ff00 | 0x60 | 12, 0x60 | 0x80 | 16, 0x0480_8400]);
    let texture = scene::Texture {
        sheet: 1,
        x: 800,
        y: 512,
        width: 256,
        height: 128,
        unit: 1,
        points: scene::Points::Fives,
        mirror: [false; 2],
        cut_out: false,
    };
    assert_eq!(plain.texture(), Some(texture));
    // Corners counting eighths, points of four bits, the see-through bit asked for.
    let other = polygon([0, 0, 2, 0xc0, 0xffff_ff20, 0x60, 0x8480_8781]);
    let texture = scene::Texture {
        sheet: 0,
        x: 0,
        y: 0,
        width: 32,
        height: 32,
        unit: 8,
        points: scene::Points::Fours,
        mirror: [true, false],
        cut_out: true,
    };
    assert_eq!(other.texture(), Some(texture));
    assert_eq!(polygon([0, 0, 0, 0, 0xffd7_ba00, 0, 0x0080_8000]).texture(), None);
    // A texture takes both bits, 26 and 10: `srally2`'s lamps have the
    // first alone, with no place, no size and nothing in their corners.
    assert_eq!(polygon([0, 0x0a, 0, 0, 0xffff_ff00, 0xffff_f600, 0x0481_1840]).texture(), None);
    assert_eq!(
        polygon([0, 0x4b, 0, 0xc9, 0x0606_06a2, 0x74, 0x0080_8400]).texture(),
        None,
        "nor `harley`'s with 10 alone"
    );
    // How solid: wholly, or a level out of 32.
    let solid = |word6: u32| polygon([0, 0, 0, 0, 0, 0, word6]).solid();
    assert_eq!(
        [
            solid(0x0480_8400),
            solid(0x0041_8000),
            solid(0x0430_8400),
            solid(0x8000),
            solid(0x007c_8000),
            solid(0x0083_8000)
        ],
        [scene::SOLID, 16, 12, 0, 31, scene::SOLID]
    );
    let points =
        |word2: u32, word6: u32| polygon([0, 0, word2, 0, 0, 0, word6]).texture().map(|t| (t.points, t.mirror));
    assert_eq!(points(1, 0x0480_8480), Some((scene::Points::Grey(0), [false, true])), "four bits of grey, the lowest");
    assert_eq!(points(0, 0x0481_8482), Some((scene::Points::GreySolid(0, 4), [false; 2])), "`daytona2`'s smoke");
    assert_eq!(points(0, 0x0481_8584), Some((scene::Points::GreySolid(8, 12), [false; 2])), "and its fire's glow");
    assert_eq!(points(0, 0x0481_8663), Some((scene::Points::GreySolid(12, 8), [false; 2])), "`lostwsga`'s shadows");
    assert_eq!(points(0, 0x0480_8580), Some((scene::Points::Grey(8), [false; 2])));
    // Four bits each: how solid is the low four where bits 0 to 2 say
    // so, or bit 17 does; else they are no part of the picture.
    assert_eq!(points(0, 0x0480_8781), Some((scene::Points::Fours, [false; 2])));
    assert_eq!(points(0, 0x0480_8780), Some((scene::Points::Threes, [false; 2])), "`harley`'s brick walls");
    assert_eq!(points(0, 0x045b_87c0), Some((scene::Points::Fours, [false; 2])), "`srally2`'s car windows");
    assert_eq!(points(0, 0x0480_8680), Some((scene::Points::Grey8(0), [false; 2])), "eight bits, the low byte");
    assert_eq!(points(0, 0x0480_8700), Some((scene::Points::Grey8(8), [false; 2])), "and the high");
    assert!(polygon([0, 0x08, 0, 0, 0, 0, 0]).smooth() && !polygon([0, 0x40, 0, 0, 0, 0, 0]).smooth());
    assert!(polygon([0, 0x20, 0, 0, 0, 0, 0]).unlit() && !polygon([0, 0x48, 0, 0, 0, 0, 0x2_0000]).unlit());
    assert!(polygon([0, 0, 0, 0, 0, 0, 0x1_0000]).unlit());
    assert!(polygon([0x306, 0, 0, 0, 0, 0, 0]).hidden() && !polygon([0x106, 0, 0, 0, 0, 0, 0]).hidden());
    let corner = scene::Corner { at: [0; 3], normal: [0; 3], texture: 0x8010_7ff0 };
    assert_eq!(corner.texture_at(), [32784.0, 32752.0]);
    assert_eq!((draw::fives(0x7c1f), draw::fives(0x83e0)), ([255, 0, 255, 255], [0, 255, 0, 0]));
    assert_eq!(draw::fours(0xf80c), [255, 136, 0, 204]);
}

/// What a view sees, and a picture of a scene of one triangle.
#[test]
fn a_view_puts_what_is_ahead_of_it_on_its_rectangle() {
    let f = f32::to_bits;
    let mut bus = Bus::new(roms_with_data());
    pci_select(&mut bus, 13, 0x10);
    bus.write32(PCI_DATA, 0x8000_0000u32.swap_bytes());
    // A view as vf3a's are: 496 by 384 at the screen's corner, 45
    // degrees across, straight ahead in its middle, the light behind
    // the eye.
    let mut view = [0; 48];
    view[1] = 0x0100_0000;
    view[2] = 0x0080_0040;
    view[scene::VIEW_LIGHT as usize] = f(-1.0);
    view[scene::VIEW_SUN as usize] = f(0.8);
    view[scene::VIEW_AMBIENT as usize] = 0x3300;
    view[scene::VIEW_ACROSS as usize] = f(1.207_106_8);
    view[scene::VIEW_DOWN as usize] = f(1.559_180_5);
    view[scene::VIEW_CENTRE_DOWN as usize] = f(0.5);
    view[scene::VIEW_CENTRE_ACROSS as usize] = f(0.5);
    view[scene::VIEW_SIZE as usize] = 0x0600_07bf;
    scene_words(&mut bus, 0x8e00_0000, &view);
    let seen = scene::views(&bus.pci13);
    assert_eq!(seen.len(), 1);
    let v = seen[0];
    assert_eq!((v.x0, v.y0, v.width, v.height, v.light), (0.0, 0.0, 496.0, 384.0, [0.0, -0.0, 1.0]));
    assert_eq!((v.ambient, v.sun), (0.2, 0.8));
    assert!(v.sees());
    assert_eq!(v.project([0.0, 0.0, -100.0]), Some([248.0, 192.0, 0.01]), "straight ahead is along -z");
    let right_and_up = v.project([10.0, 10.0, -100.0]).unwrap();
    assert!((right_and_up[0] - 307.87).abs() < 0.01 && (right_and_up[1] - 132.13).abs() < 0.01, "{right_and_up:?}");
    assert_eq!(v.project([0.0, 0.0, 1.0]), None, "behind the eye");
    // Its rectangle elsewhere: 248 by 224 at 0, 40.
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_SIZE, &[896 << 16 | 991]);
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_CORNER, &[640 << 16]);
    let moved = scene::views(&bus.pci13)[0];
    assert_eq!((moved.x0, moved.y0, moved.width, moved.height), (0.0, 40.0, 248.0, 224.0));
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_SIZE, &[0x0600_07bf]);
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_CORNER, &[0]);
    // Its layer: bits 3 to 5 of word 0.
    assert_eq!(v.layer, 0);
    scene_words(&mut bus, 0x8e00_0000, &[0x1f28]);
    assert_eq!(scene::views(&bus.pci13)[0].layer, 5);
    scene_words(&mut bus, 0x8e00_0000, &[0]);
    // A view whose angle is nothing sees nothing.
    assert!(!scene::View { across: f32::INFINITY, ..v }.sees());

    // One node with a model of one red triangle 100 ahead, facing the eye.
    scene_words(&mut bus, 0x8e00_0100, &[5, 0, 0, 0, 0, 0x0100_0800, 0x0100_0000, 0]);
    let unit = scene::Layout::EIGHT.corner_unit() as i32;
    let at = |x: i32, y: i32| [x * unit, y * unit, -100 * unit, 0].map(|v| v as u32);
    let mut model = vec![0, scene::POLYGON_LAST | 3, 0, 0x4000_0000, 0xff00_0000, 0, 0x0080_8000];
    model.extend([at(-50, -50), at(50, -50), at(0, 60)].concat());
    scene_words(&mut bus, 0x9800_2000, &model);
    let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
    assert_eq!((p.width, p.height, p.polygons), (496, 384, 1));
    let point = |x: usize, y: usize| &p.rgb[3 * (y * p.width + x)..][..3];
    assert_eq!(point(248, 192), [255, 0, 0], "lit full on");
    assert_eq!((point(348, 100), point(448, 100)), (&[255u8, 0, 0][..], &[0u8, 0, 0][..]), "in it, and beside it");
    assert_eq!(point(10, 10), [0, 0, 0]);
    // Its bottom edge, 50 below the eye, is off the rectangle's bottom.
    assert_eq!(point(248, 383), [255, 0, 0]);
    // The view's haze, white and half of it (`lostwsga`'s as it asks to
    // CONTINUE), is over the polygon and not over what is beside it.
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_HAZE_COLOUR, &[0x00ff_ffff]);
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_HAZE_SHARE, &[0x00fe_0080]);
    let hazy = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
    assert_eq!(
        (&hazy.rgb[3 * (192 * 496 + 248)..][..3], &hazy.rgb[3 * (10 * 496 + 10)..][..3]),
        (&[255u8, 128, 128][..], &[0u8, 0, 0][..])
    );
    // The view's backdrop, a half of that white, is where no polygon is;
    // a view that goes on with the one before it (`bass`'s) has none.
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_BACKDROP, &[0x80]);
    let word = scene::word(&bus.pci13, 0x80_0000);
    for (goes_on, beside) in [(0, [128u8; 3]), (scene::VIEW_GOES_ON, [0; 3])] {
        scene_words(&mut bus, 0x8e00_0000, &[word | goes_on]);
        let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
        assert_eq!(p.rgb[3 * (10 * 496 + 10)..][..3], beside, "{goes_on:x}");
        assert_eq!(p.rgb[3 * (192 * 496 + 248)..][..3], [255, 128, 128], "{goes_on:x}");
    }
    scene_words(&mut bus, 0x8e00_0000, &[word]);
    // `daytona2`'s for its drums of numbers: blue, none of it nearer
    // than 0.354 away, all it can be (four fifths) 0.031 further off.
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_HAZE_COLOUR, &[0x0000_0096, 25.714_285_f32.to_bits()]);
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_HAZE_SHARE, &[0x00cc_f6f0]);
    let haze = scene::View::read(&bus.pci13, 0x80_0000).haze;
    assert_eq!((haze.colour, haze.most), ([0.0, 0.0, 150.0], 0.8));
    assert_eq!([haze.share(0.349), haze.share(0.5)], [0.0, 0.8]);
    assert!((haze.share(0.369) - 0.39).abs() < 0.01, "{}", haze.share(0.369));
    assert!(!haze.none() && scene::Haze::default().none());
    // A haze that grows with depth (white, 0.004 a unit: two fifths of
    // it 100 away) is over a polygon the light does not count on as
    // over one it does: `srally2`'s snow has both in one tree.
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_HAZE_COLOUR, &[0x00ff_ffff, 0.004_f32.to_bits()]);
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_HAZE_SHARE, &[0x00ff_0000]);
    let middle = |bus: &Bus| {
        let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
        [0, 1, 2].map(|k| p.rgb[3 * (192 * 496 + 248) + k])
    };
    assert_eq!(middle(&bus), [255, 102, 102]);
    scene_words(&mut bus, 0x9800_2000 + 4 * 6, &[0x0081_8000]);
    assert_eq!(middle(&bus), [255, 102, 102], "not lit, and hazed all the same");
    // Bits 11 to 15 of the polygon's word 6 are how much of that it
    // takes, of 16: 3 (`srally2`'s desert sky and headlamps) is three
    // sixteenths of the two fifths, 11 (its mountain's sky) eleven.
    scene_words(&mut bus, 0x9800_2000 + 4 * 6, &[0x0081_1800]);
    assert_eq!(middle(&bus), [255, 19, 19]);
    scene_words(&mut bus, 0x9800_2000 + 4 * 6, &[0x0081_5800]);
    assert_eq!(middle(&bus), [255, 70, 70]);
    // What there is at no depth it takes whole (the game fades a scene
    // to black with it): a half there and three sixteenths of the two
    // fifths over it.
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_HAZE_SHARE, &[0x00ff_0080]);
    scene_words(&mut bus, 0x9800_2000 + 4 * 6, &[0x0081_1800]);
    assert_eq!(middle(&bus), [255, 147, 147]);
    let haze = scene::View::read(&bus.pci13, 0x80_0000).haze;
    assert_eq!(haze.taking(1.0), haze);
    let little = haze.taking(3.0 / 16.0);
    assert!((little.share(0.0) - haze.share(0.0)).abs() < 1e-6, "{little:?}");
    assert!((little.share(100.0) - (haze.share(0.0) + 0.4 * 3.0 / 16.0)).abs() < 1e-6, "{little:?}");
    // However far off, no more than its share of what depth can add.
    assert!((little.share(1.0e6) - (haze.share(0.0) + (1.0 - haze.share(0.0)) * 3.0 / 16.0)).abs() < 1e-6);
    // A haze that starts some way off (`daytona2`'s drums) is the
    // polygon's share of itself, and starts where it did.
    let drums = scene::Haze { colour: [0.0, 0.0, 150.0], from: -9.1, by: 25.714, most: 0.8 };
    let half = drums.taking(0.5);
    assert_eq!([half.share(0.349), half.share(0.5)], [0.0, 0.4]);
    assert!((half.share(0.369) - drums.share(0.369) / 2.0).abs() < 1e-6);
    assert_eq!(scene::Haze::default().taking(0.5), scene::Haze::default());
    scene_words(&mut bus, 0x9800_2000 + 4 * 6, &[0x0080_8000]);
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_HAZE_COLOUR, &[0, 0]);
    scene_words(&mut bus, 0x8e00_0000 + 4 * scene::VIEW_HAZE_SHARE, &[0]);

    // The same with a texture: 32 by 32 at the corner of sheet 0, all
    // blue, which the polygon's colour (white now) leaves as it is.
    let picture = |point: u32| {
        let mut sent = vec![(4 + 32 * 32) * 4 - 4, pci13::PICTURE_POINTS | 0x3040];
        sent.extend([point << 16 | point; 512]);
        sent
    };
    scene_words(&mut bus, 0x9400_0000, &picture(0x801f));
    let header = |word6: u32| [0, scene::POLYGON_LAST | 0x40 | 3, 0, 0x4000_00c0, 0xffff_ff20, 0x60, word6];
    scene_words(&mut bus, 0x9800_2000, &header(0x0480_8400));
    let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
    assert_eq!(p.rgb[3 * (192 * p.width + 248)..][..3], [0, 0, 255], "the see-through bit not asked for");
    // Asked for, the polygon is not there.
    scene_words(&mut bus, 0x9800_2000, &header(0x8480_8400));
    let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
    assert_eq!((p.rgb[3 * (192 * p.width + 248)..][..3].to_vec(), p.polygons), (vec![0, 0, 0], 1));
    // Points of four bits each: red, a little over half solid, over black.
    scene_words(&mut bus, 0x9400_0000, &picture(0xf008));
    scene_words(&mut bus, 0x9800_2000, &header(0x0480_8781));
    let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
    assert_eq!(p.rgb[3 * (192 * p.width + 248)..][..3], [136, 0, 0]);
    // With no bits named for how solid it is all there.
    scene_words(&mut bus, 0x9800_2000, &header(0x0480_8780));
    let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
    assert_eq!(p.rgb[3 * (192 * p.width + 248)..][..3], [255, 0, 0]);
    // A plain white polygon half solid by its own word, over black; and
    // not at all solid, which is as good as not there.
    scene_words(&mut bus, 0x9800_2000, &header(0x0040_8000));
    let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
    assert_eq!(p.rgb[3 * (192 * p.width + 248)..][..3], [127, 127, 127]);
    scene_words(&mut bus, 0x9800_2000, &header(0x8000));
    let p = draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None);
    assert_eq!(p.rgb[3 * (192 * p.width + 248)..][..3], [0, 0, 0]);
    // Only the view asked for is drawn.
    scene_words(&mut bus, 0x9800_2000, &header(0x0080_8000));
    let white = |only| draw::picture(&bus.pci13, None, scene::Layout::EIGHT, only, None).rgb[3 * (192 * 496 + 248)];
    assert_eq!([white(None), white(Some(0)), white(Some(1))], [255, 255, 0]);
    // A probe names the polygons over a point: here the one there is,
    // and nothing over a point it does not cover.
    let over = |at| {
        let mut probe = draw::Probe { at: Some(at), ..Default::default() };
        draw::picture_probed(&bus.pci13, None, scene::Layout::EIGHT, None, None, Some(&mut probe));
        probe.hits.iter().map(|h| (h.view, h.model, h.polygon, h.paint.map(|p| p[3]), h.faces)).collect::<Vec<_>>()
    };
    assert_eq!(over((2, 2)), vec![]);
    let hit = over((248, 192));
    assert_eq!(hit.iter().map(|h| (h.0, h.1, h.2, h.3)).collect::<Vec<_>>(), [(0, 0x800, 0, Some(255))]);
    // And the polygons that show in the finished picture, with how
    // many points each has: the one, which has all that are not black.
    let mut probe = draw::Probe::default();
    let p = draw::picture_probed(&bus.pci13, None, scene::Layout::EIGHT, None, None, Some(&mut probe));
    let lit = p.rgb.as_chunks::<3>().0.iter().filter(|c| **c != [0, 0, 0]).count();
    assert!(probe.hits.is_empty() && lit > 0);
    assert_eq!(
        probe.shown.iter().map(|s| (s.view, s.model, s.polygon, s.points)).collect::<Vec<_>>(),
        [(0, 0x800, 0, lit)]
    );
    assert_eq!(probe.shown[0].faces, hit[0].4);
    // A white polygon whose normal is side-on to the light shows what
    // the view has all round, a fifth of its colour; with bit 5 of word 1, or bit 16 of word 6, the light
    // does not count.
    let side_on = |word1: u32, word6: u32| {
        [0, 0x4000_0000 | scene::POLYGON_LAST | 3 | word1, 0, 0, 0xffff_ff00, 0, 0x0080_8000 | word6]
    };
    let middle =
        |bus: &Bus| draw::picture(&bus.pci13, None, scene::Layout::EIGHT, None, None).rgb[3 * (192 * 496 + 248)];
    scene_words(&mut bus, 0x9800_2000, &side_on(0, 0));
    assert_eq!(middle(&bus), 51);
    scene_words(&mut bus, 0x9800_2000, &side_on(0x20, 0));
    assert_eq!(middle(&bus), 255);
    scene_words(&mut bus, 0x9800_2000, &side_on(0, 0x1_0000));
    assert_eq!(middle(&bus), 255);
    // With bits 8 and 9 of word 0 it is not drawn.
    scene_words(&mut bus, 0x9800_2000, &[0x300]);
    assert_eq!(middle(&bus), 0);
    // Nor with its normal away from the eye, unless bit 4 of word 1
    // says both its sides are drawn; a normal of nothing is not away.
    let normal = |word1: u32, z: u32| [0, scene::POLYGON_LAST | 3 | word1, 0, z, 0xffff_ff00, 0, 0x0080_8000];
    let drawn = |bus: &mut Bus, words: [u32; 7]| {
        scene_words(bus, 0x9800_2000, &words);
        middle(bus)
    };
    assert_eq!(drawn(&mut bus, normal(0, 0x4000_0000)), 255);
    assert_eq!(drawn(&mut bus, normal(0, 0xc000_0000)), 0);
    // (lit from behind as from in front: its normal is turned round)
    assert_eq!(drawn(&mut bus, normal(0x10, 0xc000_0000)), 255);
    assert_eq!(drawn(&mut bus, normal(0, 0)), 51);
    let away = normal(0, 0xc000_0000);
    assert!(!scene::Polygon { header: away, corners: vec![] }.both_sides());
}

/// The status bit changes once a frame, `FLIP_AT` after the frame
/// interrupt is raised.
#[test]
fn pci_device_13s_status_bit_changes_once_a_frame() {
    let mut roms = roms_with_data();
    roms.program = program(2 << 20, &[HANG]).into();
    let mut m = Machine::new(roms);
    let flipped = |m: &Machine| m.bus.pci13.status & pci13::STATUS_FLIP != 0;
    m.run(FLIP_AT).unwrap();
    assert!(!flipped(&m));
    m.run(1).unwrap();
    assert!(flipped(&m));
    m.run(FRAME_PERIOD - 1).unwrap();
    assert!(flipped(&m) && m.frames == 1);
    m.run(1).unwrap();
    assert!(!flipped(&m));
}

#[test]
fn script_instructions_are_told_by_their_first_word() {
    assert_eq!(Instruction::of(0xc000_0040), Instruction::Move { bytes: 0x40 });
    assert_eq!(Instruction::of(0xc0ff_fffc), Instruction::Move { bytes: 0x00ff_fffc });
    assert_eq!(Instruction::of(0x9808_0000), Instruction::Interrupt);
    assert_eq!(Instruction::of(0), Instruction::Unknown);
    assert_eq!(Instruction::of(0x8008_0000), Instruction::Unknown);
}

/// What the games do: a memory move and an interrupt instruction in RAM,
/// the script pointer, then single-step and start; an interrupt, and the
/// pointer on the next instruction.
#[test]
fn the_scsi_chip_steps_a_memory_move_and_interrupts() {
    let mut bus = bus_with_scsi();
    script(&mut bus, 0x1000, &[0xc000_0010, 0x2000, 0x3004, 0x9808_0000, 1]);
    for k in 0..16 {
        bus.write8(0x2000 + k, 0xa0 + k as u8);
    }
    bus.write32(0xc000_002c, 0x1000u32.swap_bytes());
    assert_eq!(bus.read8(0x3004), 0, "writing the pointer starts nothing (manual start)");
    let control = bus.read8(0xc000_003b);
    bus.write8(0xc000_003b, control | 0x14);
    assert_eq!((bus.read8(0x3004), bus.read8(0x3013), bus.read8(0x3014)), (0xa0, 0xaf, 0));
    assert_eq!(bus.read32(0xc000_002c).swap_bytes(), 0x100c, "on the next instruction");
    assert_eq!(bus.read8(0xc000_003b), 0x10, "the start bit does not stay");
    // The chip says so a step's time and a byte's time for each byte later.
    assert_eq!((bus.read8(0xc000_0014), bus.irq_sources()), (0, 0));
    assert_eq!(bus.script_done_at, bus.now + SCRIPT_STEP + 16);
    bus.finish_script();
    assert_eq!(bus.script_done_at, u64::MAX);
    assert_eq!(bus.read8(0xc000_0014) & scsi::ISTAT_DIP, scsi::ISTAT_DIP);
    assert!(!bus.irq_line(), "not enabled on the board");
    bus.write8(IRQ_ENABLE, 0x6e);
    assert!(bus.irq_line() && 0x6e & IRQ_SCSI != 0);
    // It interrupts without a bit in the status byte: the games' handler
    // looks at the chip first, whatever that byte says.
    assert_eq!((bus.irq_sources(), bus.read8(IRQ_STATUS)), (0, 0));
    assert_eq!(bus.read8(0xc000_000c), scsi::DSTAT_SSI, "a step finished");
    assert_eq!((bus.read8(0xc000_000c), bus.read8(0xc000_0014), bus.irq_line()), (0, 0, false), "reading it clears it");
    assert_eq!((bus.scsi.moves, bus.scsi.bytes, bus.scsi.first_moves[0]), (1, 16, (0x2000, 0x3004, 16)));
    // The games stop there. Stepping on runs the interrupt instruction.
    bus.write8(0xc000_003b, 0x14);
    bus.finish_script();
    assert_eq!(bus.read8(0xc000_000c), scsi::DSTAT_SIR);
    assert_eq!((bus.scsi.word(scsi::DSPS), bus.scsi.word(scsi::DSP)), (1, 0x1014));
    assert_eq!(bus.unknown.total, 0);
}

/// A translated block goes on past an access that takes time or reaches
/// a device (`Host::resume`) when the machine would only go back into
/// a block at the next instruction: the time counted, no script to
/// stop and no interrupt line to change by then, and room for the rest
/// of the block before anything here changes.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_block_goes_on_past_a_device_when_the_machine_would_have_nothing_to_do() {
    use crate::serial::{self, BYTE_TIME};
    use jit::ppc::Host as _;
    let mut bus = bus_with_scsi();
    let mut cpu = ppc::cpu::Cpu::new();
    (cpu.icount, bus.now, bus.waited) = (1000, 999, 0);
    bus.read8(BANK_WINDOW);
    assert_eq!(bus.waited, BUS_WAIT, "the banked ROM takes time");
    assert_eq!(bus.resume(&mut cpu, 5000, 64), Some(5000));
    assert_eq!((cpu.icount, bus.waited), (1000 + BUS_WAIT, 0), "counted");
    // Not with less room after it than the block may need: nothing is
    // counted then (the machine does that).
    bus.read8(BANK_WINDOW);
    let at = cpu.icount;
    assert_eq!(bus.resume(&mut cpu, at + BUS_WAIT + 63, 64), None);
    assert_eq!((cpu.icount, bus.waited), (at, BUS_WAIT));
    assert_eq!(bus.resume(&mut cpu, at + BUS_WAIT + 64, 64), Some(at + BUS_WAIT + 64));
    // Nor while what is stored is logged to be undone (a block that is
    // to be run again and compared).
    bus.read8(BANK_WINDOW);
    bus.undo = Some(Vec::new());
    assert_eq!(bus.resume(&mut cpu, u64::MAX, 64), None);
    bus.undo = None;
    assert!(bus.resume(&mut cpu, u64::MAX, 64).is_some());
    // Nor when code translated code was made from has been written
    // (not data beside it, on its page).
    bus.watch(3, true);
    bus.code_at(0x3000, 1);
    bus.write8(0x3004, 1);
    assert!(bus.written().is_empty() && bus.resume(&mut cpu, u64::MAX, 64).is_some());
    bus.write8(0x3003, 1);
    bus.read8(BANK_WINDOW);
    assert_eq!(bus.resume(&mut cpu, u64::MAX, 64), None);
    assert_eq!(bus.written(), [3]);
    assert!(bus.resume(&mut cpu, u64::MAX, 64).is_some());
    // The access started a script: blocks run until it stops, and none
    // if that is before the block's end.
    script(&mut bus, 0x1000, &[0xc000_0200, 0x2000, 0x3004, 0x9808_0000, 1]);
    bus.write32(0xc000_002c, 0x1000u32.swap_bytes());
    bus.waited = 0;
    bus.now = cpu.icount;
    bus.write8(0xc000_003b, 0x14);
    let (stops, at) = (bus.script_done_at, cpu.icount);
    assert!(stops > at + BUS_WAIT + 64 && stops < at + 5000 && bus.waited == BUS_WAIT);
    assert_eq!(bus.resume(&mut cpu, u64::MAX, stops - at - BUS_WAIT + 1), None);
    assert_eq!(bus.resume(&mut cpu, u64::MAX, 64), Some(stops));
    assert_eq!(bus.resume(&mut cpu, at + 100, 64), Some(at + 100), "no further than it was let before");
    // The script has stopped and the chip interrupts: the machine is to
    // look. Once the processor has the line as it is, blocks go on.
    cpu.icount = stops;
    assert_eq!(bus.resume(&mut cpu, u64::MAX, 64), None, "the script is to be stopped first");
    bus.finish_script();
    bus.write8(IRQ_ENABLE, IRQ_SCSI);
    bus.waited = BUS_WAIT;
    assert!(bus.irq_line() && !cpu.irq());
    assert_eq!(bus.resume(&mut cpu, u64::MAX, 64), None);
    cpu.set_irq(true);
    assert_eq!(bus.resume(&mut cpu, u64::MAX, 64), Some(u64::MAX));
    // The serial port's line follows the time: a byte on its way, the
    // line down until it has gone. Blocks go on until then, and do not
    // if the access's own time reaches it.
    let mut bus = Bus::new(roms_with_data());
    for byte in [0, 0, 0, 0x40, 0x4e, 0x36, 0x27] {
        bus.write8(serial::BASE + serial::CONTROL, byte);
    }
    bus.write8(IRQ_ENABLE, IRQ_SERIAL);
    bus.now = 100;
    bus.write8(serial::BASE, 0xa0);
    let free = 100 + BYTE_TIME;
    assert!(!bus.irq_line() && BYTE_TIME > BUS_WAIT + 80);
    cpu.set_irq(false);
    (cpu.icount, bus.waited) = (101, BUS_WAIT);
    assert_eq!(bus.resume(&mut cpu, u64::MAX, 64), Some(free));
    (cpu.icount, bus.now, bus.waited) = (free - 4, free - 5, BUS_WAIT);
    assert_eq!(bus.resume(&mut cpu, u64::MAX, 64), None, "the line is up by the next instruction");
    assert_eq!((cpu.icount, bus.waited), (free - 4, BUS_WAIT));
    // Nor if the processor has the line up while it is still down (the
    // machine gives the processor the line as it is, first).
    cpu.set_irq(true);
    assert_eq!(bus.resume(&mut cpu, u64::MAX, 64), None);
}

/// A move of words from the RAM to the 3D hardware is made in one go
/// where it can be (`Bus::copy_at_once`): what the hardware then has is
/// what it has when the processor writes the words one by one.
#[test]
fn a_memory_move_to_the_3d_hardware_is_as_the_words_written_one_by_one() {
    let keep = pci13::KEEP as u32;
    // To a memory that keeps; to the pictures' (a picture is placed as
    // its last word comes); over a memory's end; from the RAM's end; not
    // in words; of nothing; to no memory of the device's.
    let moves = [
        (0x2000, 0x8e00_0040, 0x400),
        (0x2000, 0x8c00_0000, 0x10),
        (0x2000, 0x9400_0000, 0x20c),
        (0x2000, 0x8e00_0000 + keep - 8, 0x10),
        (RAM_SIZE as u32 - 8, 0x9800_0000, 0x10),
        (0x2001, 0x8e00_1000, 0x10),
        (0x2000, 0x8e00_2000, 0x13),
        (0x2000, 0x9c00_3000, 0),
        (0x2000, 0x8200_0000, 0x10),
    ];
    for traced in [false, true] {
        let mut buses = [bus_with_scsi(), bus_with_scsi()];
        for bus in &mut buses {
            pci_select(bus, 13, 0x10);
            bus.write32(PCI_DATA, 0x8000_0000u32.swap_bytes());
            assert_eq!(bus.pci13.base(), Some(0x8000_0000));
            // A picture of 32 by 32 points first, then anything.
            bus.write32(0x2000, 0x0000_0414u32.swap_bytes());
            bus.write32(0x2004, 0x0080_0000u32.swap_bytes() | 0x0090_0000);
            for k in (8..0x400).step_by(4) {
                bus.write32(0x2000 + k, k.wrapping_mul(0x9e37_79b9));
            }
            bus.write32(RAM_SIZE as u32 - 8, 0x0102_0304);
            bus.write32(RAM_SIZE as u32 - 4, 0x0506_0708);
            if traced {
                bus.trace_range = Some((0x8e00_0000, 0x8e00_ffff));
            }
        }
        let [moved, written] = &mut buses;
        for (source, dest, bytes) in moves {
            script(moved, 0x1000, &[0xc000_0000 | bytes, source, dest, 0x9808_0000, 1]);
            moved.write32(0xc000_002c, 0x1000u32.swap_bytes());
            moved.write8(0xc000_003b, 0x04);
            moved.finish_script();
            assert_eq!(moved.read8(0xc000_000c), scsi::DSTAT_SIR, "{source:x} to {dest:x}");
            let step = if (source | dest | bytes) & 3 == 0 { 4 } else { 1 };
            for k in (0..bytes).step_by(step) {
                match step {
                    4 => {
                        let word = written.read32(source + k);
                        written.write32(dest + k, word)
                    }
                    _ => {
                        let byte = written.read8(source + k);
                        written.write8(dest + k, byte)
                    }
                }
            }
            let same = moved.pci13.memories == written.pci13.memories && moved.pci13.sheets() == written.pci13.sheets();
            assert!(same, "{source:x} to {dest:x}, {bytes:#x} bytes (traced: {traced})");
            let counts = |b: &Bus| (b.pci13.pictures, b.pci13.not_pictures, b.unknown.total);
            assert_eq!(counts(moved), counts(written), "{source:x} to {dest:x}");
        }
        assert_eq!(moved.trace.total, written.trace.total, "what is traced is traced either way");
        assert!(moved.pci13.memories[1].len() > 0x2000 && moved.pci13.pictures + moved.pci13.not_pictures > 0);
    }
}

#[test]
fn a_script_runs_to_its_interrupt_when_not_stepped_and_moves_bytes_or_words() {
    let mut bus = bus_with_scsi();
    script(&mut bus, 0x1000, &[0xc000_0003, 0x2001, 0x3002, 0xc000_0008, 0x2000, 0xf200_0000, 0x9808_0000, 7]);
    bus.write32(0x2000, 0x1122_3344);
    bus.write32(0xc000_002c, 0x1000u32.swap_bytes());
    bus.write8(0xc000_003b, 0x04);
    assert_eq!(bus.read32(0x3000), 0x0000_2233, "three bytes, a byte at a time");
    assert_eq!((bus.scsi.moves, bus.scsi.word(scsi::DSPS)), (2, 7));
    assert_eq!(bus.script_done_at, 3 * SCRIPT_STEP + 11, "three instructions and eleven bytes");
    bus.finish_script();
    assert_eq!(bus.read8(0xc000_000c), scsi::DSTAT_SIR);
    // A move to a device nothing is known of is logged like the CPU's.
    let page = bus.unknown.pages[&(0xf200, Kind::Write)];
    assert_eq!((page.count, page.first.value, page.first.size), (2, 0x1122_3344, 4));
    // The last moves are kept when asked for, each with its first words
    // as the device it goes to reads them.
    bus.scsi.keep = 1;
    bus.now = 5;
    bus.write32(0xc000_002c, 0x1000u32.swap_bytes());
    bus.write8(0xc000_003b, 0x04);
    let kept = scsi::Move { at: 5, source: 0x2000, dest: 0xf200_0000, bytes: 8, head: [0x4433_2211, 0] };
    assert_eq!(bus.scsi.last_moves, [kept], "the last one only");
    bus.finish_script();
    assert_eq!(bus.read8(0xc000_000c), scsi::DSTAT_SIR);
    // An instruction the model does not know stops the script and is kept.
    script(&mut bus, 0x1100, &[0x8008_0000, 0]);
    bus.write32(0xc000_002c, 0x1100u32.swap_bytes());
    bus.write8(0xc000_003b, 0x14);
    bus.finish_script();
    assert_eq!(bus.read8(0xc000_000c), scsi::DSTAT_IID);
    assert_eq!(bus.scsi.unknown, Some((0x1100, 0x8008_0000)));
}

// ------------------------------------------------------------ the machine

/// A program from reset: select bank 7, read the banked window, write
/// what it read to an address nobody knows.
#[test]
fn a_program_runs_from_the_reset_vector() {
    let code = [
        lis(3, 0xf010u32 as i16 as i32),
        li(4, i32::from(bank_value(7) as i8)),
        dform(STB, 4, 3, 8),
        lis(5, 0xff00u32 as i16 as i32),
        dform(LWZ, 6, 5, 0),
        lis(7, 0xc000u32 as i16 as i32),
        dform(STW, 6, 7, 0x10),
        HANG,
    ];
    let mut roms = roms_with_data();
    roms.program = program(2 << 20, &code).into();
    let mut m = Machine::new(roms);
    assert_eq!(m.cpu.pc, 0xfff0_0100);
    m.run(100).unwrap();
    assert_eq!(m.cpu.pc, 0xfff0_011c, "at the hang");
    assert_eq!((m.bus.bank, m.cpu.gpr[6]), (7, 0xa701_0203));
    assert_eq!(m.bus.unknown.total, 1);
    let e = m.bus.unknown.events[0];
    assert_eq!((e.pc, e.addr, e.kind, e.value), (0xfff0_0118, 0xc000_0010, Kind::Write, 0xa701_0203));
}

/// A frame interrupt every `FRAME_PERIOD` instructions: a program that
/// enables the source and the CPU's interrupts, and a handler that counts
/// in r10 and acknowledges as the game's does.
#[test]
fn the_frame_interrupt_reaches_a_handler() {
    let main = [
        lis(3, 0xf010u32 as i16 as i32),
        li(4, i32::from(IRQ_FRAME)),
        dform(STB, 4, 3, 0x14),
        lis(5, 0xf118u32 as i16 as i32),
        lis(6, 0x0200), // the frame source's bit as a little-endian word
        mfmsr(7),
        dform(ORI, 7, 7, 0x8000u32 as i16 as i32),
        mtmsr(7),
        HANG,
    ];
    let handler = [dform(ADDI, 10, 10, 1), dform(STW, 6, 5, 0x10), RFI];
    let mut roms = roms_with_data();
    roms.program = program(2 << 20, &main).into();
    place(Arc::make_mut(&mut roms.program).as_mut_slice(), 0x500, &handler);
    let mut m = Machine::new(roms);
    m.run(FRAME_PERIOD - 1).unwrap();
    assert_eq!((m.frames, m.cpu.gpr[10]), (0, 0));
    m.run(3 * FRAME_PERIOD).unwrap();
    assert_eq!((m.frames, m.cpu.gpr[10]), (3, 3), "one interrupt a frame");
    assert_eq!(m.bus.irq_status, 0, "acknowledged");
    assert_eq!(m.cpu.pc, 0xfff0_0120, "back at the hang");
    assert_eq!(m.bus.unknown.total, 0);
}

const LBZ: u32 = 34;
/// `cmpw cr0, rA, rB`; `beq` and `blt` on CR0 and `b`, each by `by` bytes.
fn cmpw(a: u32, b: u32) -> u32 {
    (31 << 26) | (a << 16) | (b << 11)
}
fn beq(by: i32) -> u32 {
    (16 << 26) | (12 << 21) | (2 << 16) | (by as u32 & 0xfffc)
}
fn blt(by: i32) -> u32 {
    (16 << 26) | (12 << 21) | (by as u32 & 0xfffc)
}
fn b(by: i32) -> u32 {
    (18 << 26) | (by as u32 & 0x03ff_fffc)
}
/// `mtspr spr, rS` and `mfspr rD, spr`.
fn mtspr(spr: u32, r: u32) -> u32 {
    (31 << 26) | (r << 21) | (((spr & 0x1f) << 5 | spr >> 5) << 11) | (467 << 1)
}
fn mfspr(r: u32, spr: u32) -> u32 {
    (31 << 26) | (r << 21) | (((spr & 0x1f) << 5 | spr >> 5) << 11) | (339 << 1)
}
const DEC: u32 = 22;

/// Two machines on the program `main` with `handlers` at their vectors,
/// one skipping its wait loops and one running every pass.
fn skipping_and_not(main: &[u32], handlers: &[(usize, &[u32])]) -> (Machine, Machine) {
    let machine = |skip: bool| {
        let mut roms = roms_with_data();
        roms.program = program(2 << 20, main).into();
        handlers
            .iter()
            .for_each(|(vector, code)| place(Arc::make_mut(&mut roms.program).as_mut_slice(), *vector, code));
        let mut m = Machine::new(roms);
        m.idle.on = skip;
        m
    };
    (machine(true), machine(false))
}

/// Run both for the same lengths of time, one after another, and say
/// that after each they are the same: the processor to the bit, its
/// time, the frames and the RAM the programs here use.
fn run_alike(a: &mut Machine, b: &mut Machine, lengths: impl IntoIterator<Item = u64>) {
    for (k, n) in lengths.into_iter().enumerate() {
        a.run(n).unwrap();
        b.run(n).unwrap();
        let same = a.cpu.icount == b.cpu.icount
            && a.cpu.same_but_icount(&b.cpu)
            && a.frames == b.frames
            && a.bus.irq_status == b.bus.irq_status
            && a.bus.pci13.status == b.bus.pci13.status
            && a.bus.ram[..0x2000] == b.bus.ram[..0x2000];
        assert!(
            same,
            "after run {k}, of {n}: at {} and {}, pc {:08x} and {:08x}",
            a.cpu.icount, b.cpu.icount, a.cpu.pc, b.cpu.pc
        );
    }
    assert_eq!(a.hash(), b.hash());
}

/// Lengths of time that cut a frame everywhere: short ones, ones that
/// are no multiple of a pass, and whole frames.
fn lengths() -> impl Iterator<Item = u64> {
    let mut seed = 0x2545_f491u64;
    (0..400).map(move |k| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        match k % 5 {
            0 => 1 + (seed >> 40) % 7,
            1 => 1 + (seed >> 40) % 997,
            2 => 30_011,
            3 => FRAME_PERIOD / 3 + (seed >> 40) % 1000,
            _ => FRAME_PERIOD,
        }
    })
}

/// The games' wait for the next frame, as `vf3a` has it: read a byte
/// of RAM until it is no longer what it was, which the frame
/// interrupt's routine sees to. With the decrementer's interrupt going
/// off in between, as it does in the games. Skipped, the machine is at
/// every moment what it is with every pass run.
/// A program that counts each frame's interrupt and waits for the
/// next in a loop of RAM, with the decrementer's interrupt 4.2 times a
/// frame: `main` and its handlers.
fn frame_wait() -> (Vec<u32>, [(usize, Vec<u32>); 2]) {
    let main = vec![
        lis(3, 0xf010u32 as i16 as i32),
        li(4, i32::from(IRQ_FRAME)),
        dform(STB, 4, 3, 0x14),
        lis(5, 0xf118u32 as i16 as i32),
        lis(6, 0x0200),
        li(9, 0x1000),
        lis(14, 1), // the decrementer's count: 65,536 ticks, 4.2 to a frame
        mtspr(DEC, 14),
        mfmsr(7),
        dform(ORI, 7, 7, 0x8000u32 as i16 as i32),
        mtmsr(7),
        // The frame's work: count it, then wait.
        dform(ADDI, 11, 11, 1),
        dform(LBZ, 3, 9, 0x40),
        dform(LBZ, 4, 9, 0x40),
        cmpw(4, 3),
        beq(-8),
        b(-20),
    ];
    let frame =
        vec![dform(LBZ, 12, 9, 0x40), dform(ADDI, 12, 12, 1), dform(STB, 12, 9, 0x40), dform(STW, 6, 5, 0x10), RFI];
    let decrementer = vec![dform(ADDI, 13, 13, 1), mtspr(DEC, 14), RFI];
    (main, [(0x500, frame), (0x900, decrementer)])
}

#[test]
fn a_wait_for_the_next_frame_is_skipped_to_the_bit() {
    let (main, handlers) = frame_wait();
    let handlers: Vec<(usize, &[u32])> = handlers.iter().map(|(at, code)| (*at, &code[..])).collect();
    let (mut a, mut b) = skipping_and_not(&main, &handlers);
    run_alike(&mut a, &mut b, lengths());
    assert!(a.frames > 100 && u64::from(a.cpu.gpr[11]) == a.frames + 1, "{} frames, {} waits", a.frames, a.cpu.gpr[11]);
    assert!(a.cpu.gpr[13] > 4 * a.cpu.gpr[11] && a.cpu.gpr[13] < 5 * a.cpu.gpr[11], "the decrementer's interrupts");
    let (skipped, loops) = (a.idle.stats.skipped, &a.idle.loops);
    assert!(skipped > a.cpu.icount / 10 * 9, "{skipped} of {} skipped", a.cpu.icount);
    assert_eq!(loops.iter().map(|(at, l)| (*at, l.1)).collect::<Vec<_>>(), [(0xfff0_0134, 3)], "the loop and its pass");
    assert_eq!(b.idle.stats, crate::idle::Stats::default());
}

/// `scudj`'s other wait: read the decrementer until it is not negative,
/// which the frame interrupt's routine sees to by loading it. Here with
/// the opposite wait after it, until it has counted down past zero.
/// Both are skipped while the decrementer keeps its sign, and the
/// machine is at every moment what it is with every pass run.
#[test]
fn a_wait_on_the_decrementers_sign_is_skipped_to_the_bit() {
    let bge = |by: i32| (16 << 26) | (4 << 21) | (by as u32 & 0xfffc);
    let main = [
        lis(3, 0xf010u32 as i16 as i32),
        li(4, i32::from(IRQ_FRAME)),
        dform(STB, 4, 3, 0x14),
        lis(5, 0xf118u32 as i16 as i32),
        lis(6, 0x0200),
        lis(14, 2), // what the routine loads: 131,072 ticks, under half a frame
        mfmsr(7),
        dform(ORI, 7, 7, 0x8000u32 as i16 as i32),
        mtmsr(7),
        dform(ADDI, 11, 11, 1),
        mfspr(4, DEC),
        dform(11, 0, 4, 0),
        blt(-8),
        mfspr(4, DEC),
        dform(11, 0, 4, 0),
        bge(-8),
        b(-28),
    ];
    let frame: &[u32] = &[mtspr(DEC, 14), dform(STW, 6, 5, 0x10), RFI];
    let decrementer: &[u32] = &[dform(ADDI, 13, 13, 1), RFI];
    let (mut a, mut b) = skipping_and_not(&main, &[(0x500, frame), (0x900, decrementer)]);
    run_alike(&mut a, &mut b, lengths());
    assert!(a.frames > 100 && u64::from(a.cpu.gpr[11]) == a.frames, "{} frames, {} waits", a.frames, a.cpu.gpr[11]);
    let late = a.frames - u64::from(a.cpu.gpr[13]);
    assert!(late <= 1, "the decrementer's interrupts: one a frame, the last perhaps to come");
    let (skipped, loops) = (a.idle.stats.skipped, &a.idle.loops);
    assert!(skipped > a.cpu.icount / 10 * 9, "{skipped} of {} skipped", a.cpu.icount);
    assert_eq!(loops.keys().copied().collect::<Vec<_>>(), [0xfff0_0128, 0xfff0_0134]);
    assert_eq!(b.idle.stats, crate::idle::Stats::default());
    // The loop's shape, and near misses of it.
    let wait = crate::idle::decrementer_wait;
    assert_eq!(wait([mfspr(4, DEC), dform(11, 0, 4, 0), blt(-8)]), Some((4, 0xf000_0000)));
    assert_eq!(wait([mfspr(9, DEC), dform(11, 1 << 2, 9, 0), bge(-8) | (4 << 16)]), Some((9, 0x0f00_0000)));
    for near in [
        [mfspr(4, 9), dform(11, 0, 4, 0), blt(-8)], // the count register, not the decrementer
        [mfspr(4, DEC), dform(11, 0, 5, 0), blt(-8)], // another register compared
        [mfspr(4, DEC), dform(11, 0, 4, 1), blt(-8)], // not with zero
        [mfspr(4, DEC), dform(10, 0, 4, 0), blt(-8)], // unsigned
        [mfspr(4, DEC), dform(11, 0, 4, 0), blt(-12)], // to somewhere else
        [mfspr(4, DEC), dform(11, 0, 4, 0), blt(-8) | 1], // with a link
        [mfspr(4, DEC), dform(11, 0, 4, 0), blt(-8) | (4 << 16)], // on another field's bit
        [mfspr(4, DEC), dform(11, 0, 4, 0), (16 << 26) | (8 << 21) | 0xfff8], // counting CTR
    ] {
        assert_eq!(wait(near), None, "{near:08x?}");
    }
}

/// `mftb rD` (the lower word), `cmplw crN, rA, rB` and `bc` on a bit of
/// a CR field (0 less, 1 greater), the count register left alone.
fn mftb(d: u32) -> u32 {
    (31 << 26) | (d << 21) | (392 << 11) | (371 << 1)
}
fn cmplw(n: u32, a: u32, b: u32) -> u32 {
    (31 << 26) | (n << 23) | (a << 16) | (b << 11) | (32 << 1)
}
fn bc_on(n: u32, bit: u32, by: i32) -> u32 {
    (16 << 26) | (12 << 21) | ((4 * n + bit) << 16) | (by as u32 & 0xfffc)
}

/// `vs2`'s delay: read the time base's lower word until it is past a
/// word made from it, in four instructions with a branch on another
/// field between (never taken here), and the same in three with the
/// compare the other way round; with the frame interrupt going off in
/// between. Skipped while the word read stays on the same side, and the
/// machine is at every moment what it is with every pass run.
#[test]
fn a_wait_on_the_time_base_is_skipped_to_the_bit() {
    let main = [
        lis(3, 0xf010u32 as i16 as i32),
        li(4, i32::from(IRQ_FRAME)),
        dform(STB, 4, 3, 0x14),
        lis(5, 0xf118u32 as i16 as i32),
        lis(6, 0x0200),
        mfmsr(7),
        dform(ORI, 7, 7, 0x8000u32 as i16 as i32),
        mtmsr(7),
        li(0, 0),
        li(4, 0),
        cmplw(0, 4, 0), // CR0 equal: the branch on it below is not taken
        // The round: count it, wait a little under half a frame, then a
        // little over a tenth of one.
        dform(ADDI, 11, 11, 1),
        mftb(15),
        dform(15, 15, 15, 1), // 65,536 ticks on
        mftb(16),
        cmplw(1, 15, 16),
        bc_on(0, 1, 0x40), // never: CR0 is equal
        bc_on(1, 1, -12),
        dform(ADDI, 15, 16, 0x4000),
        mftb(16),
        cmplw(2, 16, 15),
        bc_on(2, 0, -8),
        b(-44),
    ];
    let frame: &[u32] = &[dform(STW, 6, 5, 0x10), RFI];
    let (mut a, mut b) = skipping_and_not(&main, &[(0x500, frame)]);
    run_alike(&mut a, &mut b, lengths());
    assert!(a.frames > 100 && a.cpu.gpr[11] > 100, "{} frames, {} rounds", a.frames, a.cpu.gpr[11]);
    assert_eq!(a.cpu.diag.clock_reads, b.cpu.diag.clock_reads);
    let (skipped, loops) = (a.idle.stats.skipped, &a.idle.loops);
    assert!(skipped > a.cpu.icount / 10 * 9, "{skipped} of {} skipped", a.cpu.icount);
    assert_eq!(loops.iter().map(|(at, l)| (*at, l.1)).collect::<Vec<_>>(), [(0xfff0_0138, 4), (0xfff0_014c, 3)]);
    // The loop's shapes, and near misses of them.
    let wait = crate::idle::timebase_wait;
    let four = [mftb(6), cmplw(1, 5, 6), bc_on(0, 1, 0x40), bc_on(1, 1, -12)];
    assert_eq!(wait(&four), Some((6, 5, 0x0f00_0000)));
    assert_eq!(wait(&[mftb(6), cmplw(2, 6, 5), bc_on(2, 0, -8)]), Some((6, 5, 0x00f0_0000)));
    for near in [
        vec![mftb(6) ^ (392 << 11) | (424 << 11), cmplw(1, 5, 6), bc_on(1, 1, -8)], // the upper word
        vec![mftb(6), cmplw(1, 5, 7), bc_on(1, 1, -8)],                             // another register compared
        vec![mftb(6), cmplw(1, 6, 6), bc_on(1, 1, -8)],                             // with itself
        vec![mftb(6), cmpw(5, 6), bc_on(0, 1, -8)],                                 // signed
        vec![mftb(6), cmplw(1, 5, 6), bc_on(1, 1, -12)],                            // to somewhere else
        vec![mftb(6), cmplw(1, 5, 6), bc_on(1, 1, -8) | 1],                         // with a link
        vec![mftb(6), cmplw(1, 5, 6), bc_on(0, 1, -8)],                             // on another field's bit
        vec![mftb(6), cmplw(1, 5, 6), bc_on(1, 0, 8), bc_on(1, 1, -12)],            // the middle on the same field
        vec![mftb(6), cmplw(1, 5, 6), (16 << 26) | (8 << 21) | (5 << 16) | 0xfff8], // counting CTR
    ] {
        assert_eq!(wait(&near), None, "{near:08x?}");
    }
}

/// Loops that are no wait, or wait on what changes with time, have
/// every pass run: one that compares the decrementer with something
/// other than zero, one that reads a device's register, and one that
/// stores.
#[test]
fn loops_that_could_change_are_run() {
    let on_the_decrementer = [mfspr(4, DEC), dform(11, 0, 4, 1), blt(-8), HANG];
    let on_a_device = [lis(3, 0xf010u32 as i16 as i32), dform(LBZ, 4, 3, 0x18), dform(11, 0, 4, 0x7f), blt(-8), HANG];
    let storing = [li(9, 0x1000), dform(STB, 4, 9, 0x40), b(-4)];
    for main in [&on_the_decrementer[..], &on_a_device[..], &storing[..]] {
        let (mut a, mut b) = skipping_and_not(main, &[]);
        run_alike(&mut a, &mut b, [1, 5, 30_011, FRAME_PERIOD, 3 * FRAME_PERIOD]);
        assert_eq!(a.idle.stats.skipped, 0);
        assert!(a.idle.stats.probes > 0 && a.idle.stats.refused == a.idle.stats.probes, "{:?}", a.idle.stats);
    }
    // A branch to itself is the simplest wait there is, and is skipped.
    let (mut a, mut b) = skipping_and_not(&[HANG], &[]);
    run_alike(&mut a, &mut b, [1, 5, 30_011, FRAME_PERIOD, 3 * FRAME_PERIOD]);
    assert!(a.idle.stats.skipped > 4 * FRAME_PERIOD - 2000, "{:?}", a.idle.stats);
}

#[test]
fn the_page_map_is_read_through_the_segment_registers() {
    let mut roms = roms_with_data();
    {
        // Two tables in the data ROM: segment 0's at 0x100, the others' at 0x1100.
        let g0 = Arc::make_mut(roms.data[0].as_mut().unwrap());
        g0[0x100..0x10a].fill(0x1f); // 0x0000_0000-0x0009_ffff, read only
        g0[0x10a..0x120].fill(0x9e); // then read and write
        g0[0x120] = 0x9a; // not valid
        g0[0x1100 + 0xff0..0x1100 + 0x1000].fill(0x3f);
    }
    let mut m = Machine::new(roms);
    assert_eq!(pages::map(&m.cpu, &m.bus), None, "nothing before the game sets the registers");
    let table = |offset: u32| 0x2000_0000 | ((DATA_ROM + offset) >> 8);
    m.cpu.sr = [table(0x1100); 16];
    m.cpu.sr[0] = table(0x100);
    let runs = pages::map(&m.cpu, &m.bus).unwrap();
    let got: Vec<(u32, u32, u8)> = runs.iter().map(|r| (r.first, r.last, r.attr)).collect();
    let mut want = vec![(0, 0x0009_ffff, 0x1f), (0x000a_0000, 0x001f_ffff, 0x9e)];
    want.extend((1..16u32).map(|s| ((s << 28) | 0x0ff0_0000, (s << 28) | 0x0fff_ffff, 0x3f)));
    assert_eq!(got, want);
    // A table the bus cannot read is no map.
    m.cpu.sr[3] = 0x0040_0000;
    assert_eq!(pages::map(&m.cpu, &m.bus), None);
}

// ----------------------------------------------------- the later board

/// A bus for the later board: the program looks for the bridge at
/// 0xFEC0_0000.
fn later_bus() -> Bus {
    let bus = Bus::new(Roms::program_only(program(2 << 20, &[lis(9, 0xfec0u32 as i16 as i32), HANG])));
    assert_eq!(bus.board, Board::Later);
    bus
}

/// Write a PCI configuration register through the later board's ports.
fn later_config(bus: &mut Bus, device: u32, reg: u32, value: u32) {
    bus.write32(0xfec0_0000, (0x8000_0000 | device << 11 | reg).swap_bytes());
    bus.write32(0xfee0_0000, value.swap_bytes());
}

/// Name a word of the 3D hardware's to the later board's device 13.
fn select(bus: &mut Bus, word: u32) {
    bus.write32(0xc200_0000 + dma::SELECT as u32, word.swap_bytes());
}

/// A later board set up as `srally2` sets it up: device 13 at
/// 0xC200_0000, and through it the 3D hardware at 0x8000_0000.
fn bus_with_dma() -> Bus {
    let mut bus = later_bus();
    later_config(&mut bus, 13, 0x10, 0xc200_0000);
    select(&mut bus, dma::SELECT_CONFIG | 0x10);
    bus.write32(0xc200_0000 + dma::DATA as u32, 0x8000_0000u32.swap_bytes());
    bus.write8(0xc200_0000 + dma::ENABLE as u32, 0x80);
    bus
}

/// The device turns a word's bytes round only when it is set to
/// (`srally2`'s `0x80`); set as `vs2` sets it, it copies the bytes as
/// they are, says so in its status when a copy is done, and interrupts
/// until the bit is written back.
#[test]
fn the_later_boards_device_13_copies_bytes_as_they_are_and_says_when_it_is_done() {
    let mut bus = bus_with_dma();
    bus.write8(0xc200_0000 + dma::ENABLE as u32, 0x01);
    bus.write8(IRQ_ENABLE, IRQ_SCSI);
    bus.write32(0x1000, 0x0403_0201);
    assert_eq!((bus.read8(0xc200_000c) & dma::STATUS_DONE, bus.irq_line()), (0, false));
    dma_copy(&mut bus, 0x1000, 0x8e00_0000, 1);
    assert_eq!(bus.pci13.memories[1][..4], [4, 3, 2, 1], "as the first board's games send them");
    assert_eq!((bus.read8(0xc200_000c) & dma::STATUS_DONE, bus.irq_line()), (1, true));
    bus.write8(0xc200_0000 + dma::ACK as u32, 1);
    assert_eq!((bus.read8(0xc200_000c) & dma::STATUS_DONE, bus.irq_line()), (0, false));
    // Set as `srally2` sets it, a copy is done without an interrupt.
    bus.write8(0xc200_0000 + dma::ENABLE as u32, 0x80);
    dma_copy(&mut bus, 0x1000, 0x8e00_0000, 1);
    assert_eq!((bus.pci13.memories[1][..4].to_vec(), bus.irq_line()), (vec![1, 2, 3, 4], false));
}

/// Have the later board's device 13 copy `words` words.
fn dma_copy(bus: &mut Bus, source: u32, dest: u32, words: u32) {
    bus.write32(0xc200_0000 + dma::SOURCE as u32, source.swap_bytes());
    bus.write32(0xc200_0000 + dma::DEST as u32, dest.swap_bytes());
    bus.write32(0xc200_0000 + dma::WORDS as u32, words.swap_bytes());
}

/// The later board's copy of words from the RAM to the 3D hardware is
/// made in one go where it can be (`Bus::run_copy_at_once`): the
/// hardware then has what it has when the copy is made a word at a
/// time (as it is while anything is traced), and the copy is noted the
/// same.
#[test]
fn the_later_boards_copy_in_one_go_is_the_copy_word_by_word() {
    let keep = pci13::KEEP as u32;
    // To memories that keep; a picture in two copies to its port; over
    // a memory's end; from the RAM's end; from an odd address; of
    // nothing; to the one word; to no memory of the device's.
    let copies = [
        (0x2000, 0x8e00_0040, 0x100),
        (0x2000, 0x8c00_0000, 1),
        (0x2000, 0x9800_0010, 2),
        (0x2000, 0x9400_0000, 2),
        (0x2008, 0x9400_0000, 0x81),
        (0x2000, 0x8e00_0000 + keep - 8, 4),
        (RAM_SIZE as u32 - 8, 0x9c00_0000, 4),
        (0x2001, 0x8e00_1000, 4),
        (0x2000, 0x9c00_3000, 0),
        (0x2000, 0x9000_0000, 3),
        (0x2000, 0x8200_0000, 4),
    ];
    let mut buses = [bus_with_dma(), bus_with_dma()];
    for bus in &mut buses {
        bus.write32(0x2000, 0x0000_0414u32);
        bus.write32(0x2004, 0x0090_0080);
        for k in (8..0x400).step_by(4) {
            bus.write32(0x2000 + k, k.wrapping_mul(0x9e37_79b9));
        }
        bus.write32(RAM_SIZE as u32 - 8, 0x0102_0304);
        bus.write32(RAM_SIZE as u32 - 4, 0x0506_0708);
        bus.dma.keep = 4;
    }
    let [at_once, by_word] = &mut buses;
    // Something traced: every copy is by the word, and what it reads
    // there is noted.
    by_word.trace_range = Some((0x2000, 0x2003));
    for (source, dest, words) in copies {
        dma_copy(at_once, source, dest, words);
        dma_copy(by_word, source, dest, words);
        let same = at_once.pci13.memories == by_word.pci13.memories && at_once.pci13.sheets() == by_word.pci13.sheets();
        assert!(same, "{source:x} to {dest:x}, {words} words");
        let counts = |b: &Bus| (b.pci13.pictures, b.pci13.not_pictures, b.unknown.total, b.dma.copies);
        assert_eq!(counts(at_once), counts(by_word), "{source:x} to {dest:x}");
        assert_eq!(at_once.dma.last_copies, by_word.dma.last_copies, "{source:x} to {dest:x}");
    }
    assert!(at_once.pci13.memories[1].len() > 0x1000 && at_once.pci13.pictures + at_once.pci13.not_pictures > 0);
    assert_eq!(at_once.pci13.memories[1][0x40..0x44], [0x14, 0x04, 0, 0], "a word's low byte first");
    assert!(by_word.trace.total >= 8 && at_once.trace.total == 0);
}

/// On the later board PCI device 13 says it is 0x1786_11DB and goes
/// where it is told; the 3D hardware's configuration registers and its
/// status words are reached through a pair of its registers.
#[test]
fn the_later_boards_device_13_is_the_way_to_the_3d_hardware() {
    let mut bus = later_bus();
    bus.write32(0xfec0_0000, (0x8000_0000u32 | 13 << 11).swap_bytes());
    assert_eq!(bus.read32(0xfee0_0000).swap_bytes(), dma::PCI_ID);
    bus.read8(0xc200_000c);
    assert_eq!((bus.dma.base(), bus.unknown.total), (None, 1), "not there until its address is set");
    later_config(&mut bus, 13, 0x10, 0xc200_0000);
    later_config(&mut bus, 13, 0x04, 0xffff_014e);
    assert_eq!(bus.read32(0xfee0_0000).swap_bytes(), 0xffff_014e);
    assert_eq!(
        (bus.dma.base(), bus.pci13.base()),
        (Some(0xc200_0000), Some(0x8000_0000)),
        "device 13 is not the 3D hardware here: that is where it always is"
    );
    // The bytes the game writes at set-up, and the bit it waits on.
    bus.write8(0xc200_000e, 0x80);
    bus.write8(0xc200_000d, 0xff);
    assert_eq!((bus.read8(0xc200_000d), bus.read8(0xc200_000c) & dma::STATUS_BUSY), (0xff, 0));
    // The 3D hardware's configuration registers, as the game sets them.
    select(&mut bus, dma::SELECT_CONFIG | 0x04);
    bus.write32(0xc200_0014, 0xffff_0042u32.swap_bytes());
    select(&mut bus, dma::SELECT_CONFIG | 0x10);
    bus.write32(0xc200_0014, 0x8000_0000u32.swap_bytes());
    assert_eq!(bus.pci13.base(), Some(0x8000_0000));
    select(&mut bus, dma::SELECT_CONFIG | 0x04);
    assert_eq!(bus.read32(0xc200_0014).swap_bytes(), 0xffff_0042);
    // Its status words: the first has the bit the games time.
    bus.pci13.status = pci13::STATUS_FLIP;
    select(&mut bus, dma::SELECT_STATUS);
    assert_eq!(bus.read32(0xc200_0014).swap_bytes(), pci13::STATUS_FLIP);
    select(&mut bus, dma::SELECT_STATUS | 4);
    assert_eq!(bus.read32(0xc200_0014), 0, "the other status words are not known");
    assert_eq!(bus.dma.asked[&(dma::SELECT_CONFIG | 0x10, true)], (1, 0x8000_0000));
    assert_eq!(bus.dma.asked[&(dma::SELECT_STATUS, false)], (1, pci13::STATUS_FLIP));
    assert_eq!((bus.dma.copies, bus.unknown.total), (0, 1));
    // The first board's device 13 is the 3D hardware itself.
    let mut first = Bus::new(roms_with_data());
    pci_select(&mut first, 13, 0);
    assert_eq!(first.read32(PCI_DATA).swap_bytes(), pci13::ID);
    pci_select(&mut first, 13, 0x10);
    first.write32(PCI_DATA, 0xc200_0000u32.swap_bytes());
    assert_eq!((first.dma.base(), first.pci13.base()), (None, Some(0xc000_0000)));
}

/// It copies words: from RAM or ROM, as the CPU has them, to the 3D
/// hardware, whose memories keep a word's low byte first (what the
/// first board's games send the SCSI chip's way, already reversed).
#[test]
fn the_later_boards_device_13_copies_words_to_the_3d_hardware() {
    let mut bus = bus_with_dma();
    for (k, w) in [0x3f80_0000u32, 0x0102_0304, 0x8000_0001].into_iter().enumerate() {
        bus.write32(0x1000 + 4 * k as u32, w);
    }
    bus.write32(0xc200_0000, 0x1000u32.swap_bytes());
    bus.write32(0xc200_0004, 0x8e00_0010u32.swap_bytes());
    assert_eq!(bus.dma.copies, 0, "writing the count starts it");
    bus.write32(0xc200_0008, 3u32.swap_bytes());
    assert_eq!(bus.pci13.memories[1][0x10..], [0, 0, 0x80, 0x3f, 4, 3, 2, 1, 1, 0, 0, 0x80]);
    assert_eq!(scene::word(&bus.pci13, 0x80_0004), 0x3f80_0000, "the scene's words are the game's");
    assert_eq!(bus.read8(0xc200_000c) & dma::STATUS_BUSY, 0, "done at once");
    // The trigger is a copy of one word, a zero.
    dma_copy(&mut bus, 0x2000, 0x8800_0000, 1);
    assert_eq!((bus.pci13.triggers, bus.pci13.last_trigger), (1, 0));
    // From the ROM: the program's first two instructions.
    dma_copy(&mut bus, 0xfff0_0100, 0x9800_0000, 2);
    assert_eq!(bus.pci13.memories[3], [0xc0, 0xfe, 0x20, 0x3d, 0, 0, 0, 0x48]);
    assert_eq!((bus.dma.copies, bus.dma.words), (3, 6));
    let first = dma::Copy { at: 0, source: 0x1000, dest: 0x8e00_0010, words: 3, head: [0x3f80_0000, 0x0102_0304] };
    assert_eq!(bus.dma.first_copies[0], first);
    // Anywhere else a word stays as it is, and what is not there is
    // logged as it is for the CPU.
    dma_copy(&mut bus, 0x1000, 0x3000, 1);
    assert_eq!((bus.read32(0x3000), bus.unknown.total), (0x3f80_0000, 0));
    dma_copy(&mut bus, 0x1000, 0x8a00_0000, 1);
    assert_eq!(bus.unknown.total, 1);
}

/// The later board's pictures. One sent is two copies to one address,
/// its two words and then its points (a word short when `srally2`
/// sends them from its data ROM); one in the model ROM is named in
/// three words; and a model ROM of 64 MB has its addresses from 0.
#[test]
fn the_later_boards_pictures_come_in_two_copies_or_are_named_in_three_words() {
    let mut bus = bus_with_dma();
    // 32 by 32 at 64, 96 of sheet 1, its point n holding n.
    let word = pci13::PICTURE_POINTS | 1 << 20 | 3 << 7 | 2 | 0x3040;
    let length = (4 + 32 * 32) * 4 - 4;
    let points: Vec<u32> = (0..512).map(|k| (2 * k) << 16 | (2 * k + 1)).collect();
    let ram = |bus: &mut Bus, at: u32, words: &[u32]| {
        for (k, w) in words.iter().enumerate() {
            bus.write32(at + 4 * k as u32, *w);
        }
    };
    ram(&mut bus, 0x1000, &[length, word]);
    ram(&mut bus, 0x2000, &points);
    dma_copy(&mut bus, 0x1000, 0x9400_0000, 2);
    assert_eq!(bus.pci13.pictures, 0, "its points are to come");
    dma_copy(&mut bus, 0x2000, 0x9400_0000, 512);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (1, 0));
    let at = |bus: &Bus, x: usize, y: usize| bus.pci13.point(1, 64 + x, 96 + y);
    assert_eq!([at(&bus, 1, 0), at(&bus, 0, 1), at(&bus, 8, 0), at(&bus, 31, 31)], [1, 2, 64, 1023]);
    // A word short: the picture is placed all the same, less its last
    // two points.
    dma_copy(&mut bus, 0x1000, 0x9400_0000, 2);
    dma_copy(&mut bus, 0x2000, 0x9400_0000, 511);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (2, 0));
    assert_eq!([at(&bus, 31, 30), at(&bus, 30, 31), at(&bus, 31, 31)], [1021, 0, 0]);
    // Shorter than that it is no picture yet.
    dma_copy(&mut bus, 0x1000, 0x9400_0000, 2);
    dma_copy(&mut bus, 0x2000, 0x9400_0000, 510);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (2, 0));
    // One in a model ROM of more than 32 MB: its points 0x102 words in,
    // for the corner of sheet 0, with its two words in front of them.
    let mut rom = vec![0; scene::MODEL_ROM as usize + 0x1000];
    rom[0x100..0x102].copy_from_slice(&[length, pci13::PICTURE_POINTS | 0x3040]);
    rom[0x102..0x302].copy_from_slice(&points);
    rom[scene::MODEL_MEMORY as usize + 1] = scene::POLYGON_LAST;
    rom[scene::MODEL_ROM as usize + 1] = scene::POLYGON_LAST | 1;
    bus.roms.models = Some(rom.into());
    ram(&mut bus, 0x3000, &[0x102, pci13::PICTURE_POINTS | 0x3040, length]);
    dma_copy(&mut bus, 0x3000, 0x9000_0000, 3);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures, bus.pci13.word), (3, 0, 0x102));
    assert_eq!((bus.pci13.point(0, 1, 1), bus.pci13.point(0, 31, 31)), (3, 1023));
    ram(&mut bus, 0x3000, &[0x00ff_ff00, pci13::PICTURE_POINTS | 0x3040, length]);
    dma_copy(&mut bus, 0x3000, 0x9000_0000, 3);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (3, 1), "nothing there");
    // Two named in one copy, three words each (`fvipers2` names four so):
    // the same points for 0, 32 and for 64, 32 of sheet 0.
    let places = [1 << 7, 1 << 7 | 2].map(|place| pci13::PICTURE_POINTS | 0x3040 | place);
    ram(&mut bus, 0x3000, &[0x102, places[0], length, 0x102, places[1], length]);
    dma_copy(&mut bus, 0x3000, 0x9000_0000, 6);
    assert_eq!((bus.pci13.pictures, bus.pci13.not_pictures), (5, 1));
    assert_eq!([bus.pci13.point(0, 1, 33), bus.pci13.point(0, 65, 33), bus.pci13.point(0, 95, 63)], [3, 3, 1023]);
    // Its models: the ROM's from `MODEL_MEMORY` up, by their plain
    // address, and below that the memory the game writes.
    let rom = bus.roms.models();
    assert_eq!(scene::rom_from(rom), (scene::MODEL_MEMORY, 0));
    let models = scene::Models { written: &[1, 0, 0, 0, 2, 0, 0, 0], rom };
    assert_eq!([models.word(1), models.word(scene::MODEL_MEMORY + 1)], [2, scene::POLYGON_LAST]);
    assert_eq!(models.word(scene::MODEL_ROM + 1), scene::POLYGON_LAST | 1);
    // A ROM of 32 MB, the first board's games': its addresses from `MODEL_ROM`.
    let small = [7, 8];
    assert_eq!(scene::rom_from(Some(&small)), (scene::MODEL_ROM, scene::MODEL_ROM));
    let models = scene::Models { written: &[], rom: Some(&small) };
    assert_eq!([models.word(scene::MODEL_MEMORY + 1), models.word(scene::MODEL_ROM + 1)], [0, 8]);
}

/// A data scan that puts back in what comes out, as `srally2` reads a
/// register: what came out.
fn scan_round(t: &mut Tap, bits: usize) -> Vec<bool> {
    for tms in [true, false, false] {
        clock(t, tms, false);
    }
    let mut out = Vec::new();
    for k in 0..bits {
        t.set_lines(false, k + 1 == bits, false);
        out.push(t.tdo());
        t.set_lines(true, k + 1 == bits, out[k]);
    }
    clock(t, true, false);
    clock(t, false, false);
    assert_eq!(t.state, State::Idle);
    out
}

/// The later board's chips, by what `srally2` shifts: under instruction
/// 8 each chip with an ID has 32 bits that come back as loaded (the
/// game loads them and reads them until they do), and Jupiter's other
/// two registers are 24 and 9 bits.
#[test]
fn the_later_boards_chips_give_back_what_instruction_8_loaded() {
    let mut t = Tap::new(scan::chain(1, &scan::VERSIONS));
    t.later = true;
    reset(&mut t);
    shift(&mut t, true, &bits(0x11ff_ffff_ffff, 46));
    // Nine bypass bits, then Jupiter's 32.
    shift(&mut t, false, &bits(0x0010_0000 << 9, 41));
    assert_eq!(t.log, [scan::Load { chip: 9, instruction: 8, bits: 32, value: 0x0010_0000 }]);
    assert_eq!(number(&scan_round(&mut t, 41)) >> 9, 0x0010_0000);
    assert_eq!(number(&scan_round(&mut t, 41)) >> 9, 0x0010_0000, "reading it leaves it");
    // Mercury, the chip before Jupiter: eight bypass bits, its 32, and
    // Jupiter's bypass bit.
    shift(&mut t, true, &bits(0x1f << 41 | 8 << 36 | 0xf_ffff_ffff, 46));
    assert_eq!((t.chain()[8].name(), &t.instructions[8..]), (Some("Mercury"), &[8, 31][..]));
    shift(&mut t, false, &bits(0xc << 8, 41));
    assert_eq!(number(&scan_round(&mut t, 41)), 0xc << 8);
    shift(&mut t, true, &bits(0x11ff_ffff_ffff, 46));
    assert_eq!(number(&scan_round(&mut t, 41)) >> 9, 0x0010_0000, "a chip each");
    // Jupiter's other two, as the game loads them.
    shift(&mut t, true, &bits(0x1fff_ffff_ffff, 46));
    shift(&mut t, false, &bits(0x00a0_a0a0 << 9, 33));
    shift(&mut t, true, &bits(0x21ff_ffff_ffff, 46));
    shift(&mut t, false, &bits(0x100 << 9, 18));
    let loaded: Vec<(u32, usize, u64)> = t.log.iter().map(|l| (l.instruction, l.bits, l.value)).collect();
    assert_eq!(loaded[loaded.len() - 2..], [(15, 24, 0x00a0_a0a0), (16, 9, 0x100)]);
    // The first board's chain is as its games shift it: nothing comes back.
    let mut first = Tap::new(scan::chain(1, &scan::VERSIONS));
    reset(&mut first);
    shift(&mut first, true, &bits(0x11ff_ffff_ffff, 46));
    shift(&mut first, false, &bits(0x0010_0000 << 10, 42));
    assert_eq!(number(&scan_round(&mut first, 42)), 0);
    // The board's chain is the later one by the program.
    assert!(later_bus().tap.later && !Bus::new(roms_with_data()).tap.later);
}

/// The clock: thirteen digits, four bytes apart, that the game sets and
/// reads between setting and clearing a hold bit. Its seconds, minutes
/// and hours run on the model's time.
#[test]
fn the_clock_runs() {
    let mut bus = later_bus();
    // The later board's second: of more instructions than the first's.
    let second = bus.second;
    assert_eq!((second, CLOCK_SECOND), (600 * FRAME_PERIOD / 6, 60 * FRAME_PERIOD));
    let digits = |bus: &mut Bus| -> Vec<u8> { (0..13).map(|reg| bus.read8(0xfe14_0000 + 4 * reg)).collect() };
    assert_eq!(digits(&mut bus), [0; 13]);
    // 23:59:58 on the 29th of March 1990, day 6 of its week: the date
    // the game sets, late in the day.
    let set = [8, 5, 9, 5, 3, 2, 9, 2, 3, 0, 0, 9, 6];
    for (reg, digit) in set.into_iter().enumerate() {
        bus.write8(0xfe14_0000 + 4 * reg as u32, digit);
    }
    bus.write8(0xfe14_003c, 4);
    assert_eq!(digits(&mut bus), set);
    bus.now = second - 1;
    assert_eq!(digits(&mut bus), set);
    bus.now = second;
    assert_eq!(digits(&mut bus)[..6], [9, 5, 9, 5, 3, 2]);
    // Held, the time stands still; let go, it has lost nothing.
    bus.write8(0xfe14_0034, clock::HOLD_BIT);
    bus.now = 2 * second;
    assert_eq!(digits(&mut bus)[..6], [9, 5, 9, 5, 3, 2]);
    bus.write8(0xfe14_0034, 0);
    assert_eq!(digits(&mut bus), [0, 0, 0, 0, 0, 0, 9, 2, 3, 0, 0, 9, 6], "midnight; the date does not go on");
    bus.now = 3_725 * second;
    assert_eq!(digits(&mut bus)[..6], [3, 0, 2, 0, 1, 0], "01:02:03");
    assert_eq!((bus.clock.reads, bus.clock.writes, bus.unknown.total), (13 * 7, 13, 0));
    // The byte after a register's has the battery's two lines, and the
    // battery is good.
    assert_eq!((bus.read8(0xfe14_0001), bus.unknown.total), (3, 0));
    // Not a byte or a word, not a register: nothing known.
    bus.read16(0xfe14_0000);
    bus.read8(0xfe14_0002);
    assert_eq!(bus.unknown.total, 2);
    // The first board has it where the later board's is placed, and
    // `vf3a` reads and writes a register as a word, in its top byte.
    let mut first = Bus::new(roms_with_data());
    first.write32(0xf014_0008, 0x0700_0000);
    // The word's second byte says the battery is good.
    assert_eq!((first.read32(0xf014_0008), first.read8(0xf014_0008)), (0x0703_0000, 7));
    assert_eq!(first.unknown.total, 0);
}

/// The bank register reads back what was written: `srally2` writes it
/// until it does.
#[test]
fn the_bank_register_reads_back() {
    let mut bus = later_bus();
    bus.write8(0xfe10_0008, 0xfa);
    assert_eq!((bus.read8(0xfe10_0008), bus.bank, bus.unknown.total), (0xfa, 5, 0));
    let mut first = Bus::new(roms_with_data());
    first.write8(BANK_REGISTER, game_bank_value(6));
    assert_eq!((first.read8(BANK_REGISTER), first.unknown.total), (game_bank_value(6), 0));
}

/// An access the cache does not meet (a device's, the backup memory's,
/// the data ROM's banked window) takes the CPU `BUS_WAIT` instructions'
/// time, which the frames and the time base go by; the RAM's and the
/// fixed ROM window's take none.
#[test]
fn an_access_outside_the_ram_takes_time() {
    let main = [
        lis(3, 0xf00cu32 as i16 as i32),
        dform(34, 4, 3, 0),
        dform(STB, 4, 0, 0x2000),
        dform(STB, 4, 3, 1),
        lis(5, 0xff80u32 as i16 as i32),
        dform(34, 6, 5, 0),
        lis(5, 0xff00u32 as i16 as i32),
        dform(34, 6, 5, 0),
        HANG,
    ];
    let mut roms = roms_with_data();
    roms.program = program(2 << 20, &main).into();
    let mut m = Machine::new(roms);
    let times: Vec<u64> = (0..8).map(|_| m.run(1).map(|()| m.cpu.icount).unwrap()).collect();
    let w = BUS_WAIT;
    assert_eq!(times, [1, 2 + w, 3 + w, 4 + 2 * w, 5 + 2 * w, 6 + 2 * w, 7 + 2 * w, 8 + 3 * w]);
    // A run is of time, not of instructions.
    m.run(crate::FRAME_PERIOD).unwrap();
    assert_eq!((m.frames, m.cpu.icount), (1, 8 + 3 * BUS_WAIT + crate::FRAME_PERIOD));
}

// ------------------------------------------------------------ with the ROM

/// A script started by a program stops a step's time later, and the
/// chip's interrupt reaches the CPU then.
#[test]
fn a_script_step_takes_time_and_then_interrupts() {
    let main = [
        lis(3, 0xc000u32 as i16 as i32),
        li(4, 0x14),
        dform(STB, 4, 3, 0x3b),
        mfmsr(7),
        dform(ORI, 7, 7, 0x8000u32 as i16 as i32),
        mtmsr(7),
        HANG,
    ];
    // The handler reads DSTAT into r11, which clears the interrupt.
    let handler = [dform(ADDI, 10, 10, 1), dform(34, 11, 3, 0x0c), RFI];
    let mut roms = roms_with_data();
    roms.program = program(2 << 20, &main).into();
    place(Arc::make_mut(&mut roms.program).as_mut_slice(), 0x500, &handler);
    let mut m = Machine::new(roms);
    // The chip's time alone: the program's own accesses take none here.
    m.bus.wait = 0;
    pci_select(&mut m.bus, 14, 0x14);
    m.bus.write32(PCI_DATA, 0xc000_0000u32.swap_bytes());
    m.bus.write8(0xc000_0039, 0x08);
    // Started by hand, as the games set it: the pointer does not start it.
    m.bus.write8(0xc000_0038, 0xc1);
    m.bus.write8(IRQ_ENABLE, IRQ_SCSI);
    script(&mut m.bus, 0x1000, &[0xc000_0004, 0x2000, 0x3000, 0x9808_0000, 1]);
    m.bus.write32(0x2000, 0x0bad_cafe);
    m.bus.write32(0xc000_002c, 0x1000u32.swap_bytes());
    m.run(3).unwrap();
    assert_eq!((m.bus.read32(0x3000), m.bus.script_done_at), (0x0bad_cafe, 2 + SCRIPT_STEP + 4));
    m.run(SCRIPT_STEP).unwrap();
    assert_eq!((m.cpu.gpr[10], m.bus.irq_line()), (0, false), "not yet");
    m.run(20).unwrap();
    assert_eq!((m.cpu.gpr[10], m.cpu.gpr[11]), (1, u32::from(scsi::DSTAT_SSI)));
    assert_eq!((m.bus.irq_line(), m.bus.unknown.total), (false, 0));
}

/// `vf3a` from reset (skipped without its zip): it turns translation on,
/// runs from RAM, reads its tables through the data ROM windows, writes
/// its settings to the blank EEPROM, enables interrupts and serves the
/// frame interrupt, finds the chips it checks for on the scan chain and
/// loads Jupiter's registers, fills PCI device 13's memories through
/// the SCSI chip, times that device's status bit and goes on to send it
/// data every frame, touching only the unknown devices docs/hw/model3.md
/// lists.
#[test]
fn vf3a_boots_and_runs_frames() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let Ok(set) = Set::open(&dir, "vf3a", &[]) else { return };
    let mut m = Machine::new(Roms::load(&set).unwrap());
    m.run(500_000_000).unwrap();
    assert_eq!(m.cpu.msr & 0xffff, 0xb032, "translation and interrupts on");
    assert!(m.cpu.pc < 0x000a_0000, "running the copy in RAM: {:08x}", m.cpu.pc);
    assert_eq!(m.bus.peek32(0x1100), Some(0x7c70_f2a6), "its data TLB miss handler (mfspr r3, dmiss)");
    assert_eq!(m.cpu.diag.unknown_spr.len(), 0);
    let runs = pages::map(&m.cpu, &m.bus).unwrap();
    assert_eq!((runs[0].first, runs[0].last, runs[0].attr), (0, 0x0009_ffff, 0x1f));
    assert_eq!((runs[1].first, runs[1].last, runs[1].attr), (0x000a_0000, 0x001f_ffff, 0x9e));
    assert_eq!(runs.last().map(|r| (r.first, r.last)), Some((0xff80_0000, 0xffff_ffff)));
    assert!(m.bus.eeprom.dirty && m.bus.eeprom.data != [0xffff; 64], "the game wrote its settings");
    assert_eq!(m.bus.irq_enable, 0x6e, "the sources the game enables");
    assert!(m.frames > 250 && m.bus.irq_status & IRQ_FRAME == 0, "the frame interrupt is served");
    // The chips: the program's own versions, one probe after a reset, and
    // a 256-entry table among what it loads into Jupiter.
    let ids: Vec<u32> = m.bus.tap.chain().iter().filter_map(|c| c.id).collect();
    assert_eq!(ids, [0x116c_6057, 0x116c_6057, 0x216c_5057, 0x116c_4057, 0x216c_3057, 0x116c_7057]);
    assert_eq!((m.bus.tap.resets, m.bus.tap.loads), (3, 275));
    let table: Vec<u64> = m.bus.tap.log.iter().filter(|l| l.instruction == 15).map(|l| l.value).take(3).collect();
    assert_eq!(table, [0, 0x0002_0202, 0x0004_0404]);
    // Past the check: it has set up the SCSI chip and copied with it,
    // not halted with an error code on 0xF010_001C.
    assert_eq!(m.bus.scsi.base(), Some(0xc000_0000));
    // (How many by now goes with the time accesses take: 946 of 2.46 MB
    // with `BUS_WAIT` at 16.)
    assert!(m.bus.scsi.moves > 900 && m.bus.scsi.bytes > 2_400_000 && m.bus.scsi.unknown.is_none());
    assert_eq!(m.bus.scsi.first_moves[..2], [(0x001e_fbd8, 0x9c00_0000, 12), (0x000a_0000, 0x8c10_0000, 0x4_0000)]);
    // Past the wait for PCI device 13's status bit to change: it has sent
    // that device's trigger many times, and waits for frames.
    assert_eq!(m.bus.pci13.base(), Some(0x8000_0000));
    assert!(m.bus.pci_unknown.is_empty());
    assert!(m.bus.pci13.triggers > 20 && m.bus.pci13.last_trigger == 0xdead_dead);
    // Its memories: 910,304 bytes a megabyte into the first, and the
    // three words written first of all.
    assert_eq!(m.bus.pci13.memories[0].len(), 0x1d_e3e0);
    assert!(m.bus.pci13.memories[0][..0x10_0000].iter().all(|&b| b == 0));
    assert_eq!(m.bus.pci13.memories[4], [0xfc, 0x7f, 0, 0, 4, 0, 0, 0, 0, 0, 2, 0]);
    // What it shows at this point (its first pictures, 300 frames in), by
    // the links: seven views of a node or three each, ending in seven
    // models, none of them in the memory the game writes models to.
    let s = scene::walk(&m.bus.pci13, m.bus.roms.models(), scene::Layout::EIGHT);
    assert_eq!((s.views, s.nodes, s.lists, s.models.len(), s.models_written(), s.gave_up), (7, 20, 7, 7, 0, false));
    // The seven models are in the model ROM: 24 polygons, each model
    // with its end.
    assert_eq!((s.polygons, s.endless), (24, 0));
    let known = [0xf004, 0xf008, 0xf010, 0xf014, 0xf100, 0xf10f, 0xf110, 0xf111, 0xf118, 0xf8ff];
    for p in m.bus.unknown.pages.keys().map(|k| k.0) {
        // 0x8400: the other eight of PCI device 13's status words.
        assert!(known.contains(&p) || p == 0x8400, "page {p:04x}xxxx");
    }
}

/// `srally2` from reset (skipped without its zip), on the later board:
/// it finds its PCI device 13 and sets the 3D hardware up through it,
/// loads the chips' registers and reads them back, times the CPU by the
/// clock's seconds, and goes on to its frames, sending the 3D hardware
/// its scene by device 13's copies and not once by the SCSI chip, which
/// it has set up all the same.
#[test]
fn srally2_boots_and_runs_frames() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let Ok(set) = Set::open(&dir, "srally2", &[]) else { return };
    let mut m = Machine::new(Roms::load(&set).unwrap());
    assert_eq!((m.bus.board, m.bus.prog_base()), (Board::Later, 0xff80_0000));
    // 300 frames, each of 10 instructions a tick of the time base.
    assert_eq!(m.frame_period, 10 * crate::TICKS_A_FRAME);
    m.run(300 * m.frame_period).unwrap();
    assert!(m.cpu.pc < 0x0010_0000, "running the copy in RAM: {:08x}", m.cpu.pc);
    // The serial port's source is enabled only while there is a byte to
    // send (the routine at 0x776B0 turns it off when there is none).
    assert_eq!(m.bus.irq_enable | IRQ_SERIAL, 0x6f, "the sources the game enables");
    assert!(m.frames > 250 && m.bus.irq_status & IRQ_FRAME == 0, "the frame interrupt is served");
    // Device 13 where the game puts it, and the 3D hardware behind it.
    assert_eq!((m.bus.dma.base(), m.bus.pci13.base()), (Some(0xc200_0000), Some(0x8000_0000)));
    assert_eq!(m.bus.dma.asked[&(dma::SELECT_CONFIG | 0x04, true)], (3, 0xffff_0042));
    assert!(m.bus.dma.asked[&(dma::SELECT_STATUS, false)].0 > 1000, "it times the status bit");
    let first = m.bus.dma.first_copies[1];
    assert_eq!((first.dest, first.words, first.head), (0x9c00_0000, 3, [0x9000, 0]));
    assert_eq!(m.bus.pci13.memories[4], [0, 0x90, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0]);
    assert!(m.bus.dma.copies > 1000 && m.bus.pci13.triggers > 100 && m.bus.pci13.last_trigger == 0);
    assert_eq!((m.bus.scsi.base(), m.bus.scsi.moves), (Some(0xc100_0000), 0));
    // The chips: Jupiter keeps what was loaded under instruction 8,
    // which the game read back; its table of 256 is as the game has it.
    assert_eq!((m.bus.tap.kept[9], m.bus.tap.resets), (0x2400_0000, 1));
    let table: Vec<u64> = m.bus.tap.log.iter().filter(|l| l.instruction == 15).map(|l| l.value).take(3).collect();
    assert_eq!(table, [0, 0x0001_0101, 0x0002_0202]);
    assert!(m.bus.clock.reads > 100, "it waited on the clock's seconds");
    // Its scene: a view's record is 48 words and what follows is 10.
    let s = scene::walk(&m.bus.pci13, m.bus.roms.models(), scene::Layout::TEN);
    assert!(s.views == 32 && !s.gave_up, "{} views", s.views);
    // Its pictures, by copies and by name, are on the sheets.
    assert!(m.bus.pci13.pictures > 100 && m.bus.pci13.not_pictures <= 1, "{}", m.bus.pci13.pictures);
}

#[test]
fn a_frame_at_a_time_is_a_frame_each_time() {
    // A program that waits in place, from odd times within a frame.
    let (mut a, mut b) = skipping_and_not(&[b(0)], &[]);
    for m in [&mut a, &mut b] {
        for (frame, before) in [0, 7, FRAME_PERIOD / 2, FRAME_PERIOD - 1, 0, 0].into_iter().enumerate() {
            m.run(before.max(1)).unwrap();
            let had = m.frames;
            m.run_frame().unwrap();
            assert_eq!(m.frames, had + 1, "call {frame}");
            // No further than the instruction at the frame's time.
            assert!(m.cpu.icount - m.frames * FRAME_PERIOD <= 2, "call {frame}: at {}", m.cpu.icount);
        }
    }
    assert_eq!(a.cpu.icount, b.cpu.icount);
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn translated_code_runs_as_interpreted() {
    let (main, handlers) = frame_wait();
    let handlers: Vec<(usize, &[u32])> = handlers.iter().map(|(at, code)| (*at, &code[..])).collect();
    // With the waits skipped and with every pass run.
    for skip in [true, false] {
        let (mut a, mut b) = skipping_and_not(&main, &handlers);
        (a.idle.on, b.idle.on) = (skip, skip);
        a.set_jit(true, false).unwrap();
        run_alike(&mut a, &mut b, lengths());
        let jit = a.jit.as_ref().unwrap().stats;
        assert!(a.frames > 100 && jit.blocks >= 4, "{} frames, {jit:?}", a.frames);
        if !skip {
            assert!(jit.ran > a.cpu.icount / 10 * 9, "{} of {} in blocks", jit.ran, a.cpu.icount);
        }
        // And each block again on the interpreter.
        let (mut c, mut d) = skipping_and_not(&main, &handlers);
        (c.idle.on, d.idle.on) = (skip, skip);
        c.set_jit(true, false).unwrap();
        c.jit_check = true;
        run_alike(&mut c, &mut d, lengths().take(60));
    }
}

/// On the workers, in two tiers (`jit::ppc::PpcJit::new`): blocks
/// first without the optimiser, then with it, put in as they come.
#[test]
fn translated_in_two_tiers_runs_as_interpreted() {
    let (main, handlers) = frame_wait();
    let handlers: Vec<(usize, &[u32])> = handlers.iter().map(|(at, code)| (*at, &code[..])).collect();
    let (mut a, mut b) = skipping_and_not(&main, &handlers);
    (a.idle.on, b.idle.on) = (false, false);
    a.set_jit(true, true).unwrap();
    run_alike(&mut a, &mut b, lengths());
    let jit = a.jit.as_ref().unwrap().stats;
    assert!(jit.blocks >= 4, "{jit:?}");
}

#[test]
fn vf3a_boots_translated_as_interpreted() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let Ok(set) = Set::open(&dir, "vf3a", &[]) else { return };
    let mut a = Machine::new(Roms::load(&set).unwrap());
    let mut b = Machine::new(Roms::load(&set).unwrap());
    a.set_jit(true, false).unwrap();
    // Its start-up tests, the copy of its program into RAM and the
    // first of its frames.
    for _ in 0..8 {
        a.run(15_000_000).unwrap();
        b.run(15_000_000).unwrap();
        assert!(a.cpu.icount == b.cpu.icount && a.cpu.same_but_icount(&b.cpu), "at {}", b.cpu.icount);
    }
    assert_eq!(a.hash(), b.hash());
    let jit = a.jit.as_ref().unwrap().stats;
    assert!(jit.ran > 10_000_000, "{jit:?}");
}

/// Models whose polygons are not solid by their textures alone are
/// drawn the one that reaches furthest off first; the others (shadows,
/// glass) keep their places among them. `fvipers2`'s river, in a view
/// after its foam's, covered the foam.
#[test]
fn veils_are_drawn_the_furthest_first() {
    // Five models' polygons, one over the depth of each one's furthest
    // corner, and whether it is a veil. The foam (near), a shadow, the
    // river (far, its second polygon nearer), nothing, a mist between.
    let polygons = [(0.5, true), (0.9, false), (0.1, true), (0.7, true), (0.3, true)];
    let starts = [0, 1, 2, 4, 4, 5];
    let order = draw::furthest_first(&starts, |k| polygons[k]);
    assert_eq!(order, [(2, 4), (1, 2), (4, 5), (0, 1)]);
    // A model with one polygon that is not a veil stays where it is.
    let polygons = [(0.5, true), (0.1, true), (0.9, false), (0.2, true)];
    assert_eq!(draw::furthest_first(&[0, 1, 3, 4], |k| polygons[k]), [(3, 4), (1, 3), (0, 1)]);
    // As they came where two reach as far.
    assert_eq!(draw::furthest_first(&[0, 1, 2], |_| (0.5, true)), [(0, 1), (1, 2)]);
}

#[test]
fn a_sets_music_board_is_found_by_either_boards_names() {
    let mpeg = |n: u8, size: usize| vec![n; size];
    let program = vec![0xf3; 128 << 10];
    let music = |files: &[(&str, Vec<u8>)]| rom::music(&Set::from_zips("s", vec![("s".into(), zip(files))]));
    // Socket 2 is a data chip's too, and tells by its size.
    let data = ("mpr-1.2", mpeg(9, 4 << 20));
    assert_eq!(music(std::slice::from_ref(&data)).unwrap(), None);
    let by_socket = [
        data.clone(),
        ("epr-2.2", program.clone()),
        ("mpr-6.60", mpeg(4, 8)),
        ("mpr-3.57", mpeg(1, 8)),
        ("mpr-4.58", mpeg(2, 8)),
        ("mpr-5.59", mpeg(3, 8)),
    ];
    let m = music(&by_socket).unwrap().unwrap();
    assert_eq!((m.program.len(), m.mpeg), (128 << 10, [[1; 8], [2; 8], [3; 8], [4; 8]].concat()));
    assert!(music(&by_socket[..5]).unwrap_err().contains("socket 59"));
    let chip = 4 << 20;
    let by_ic = [
        data,
        ("epr-2.18", mpeg(8, 2 << 20)),
        ("epr-3.ic2", program),
        ("mpr-4.ic18", mpeg(1, chip)),
        ("mpr-5.ic20", mpeg(2, chip)),
        ("mpr-6.ic22", mpeg(3, chip)),
        ("mpr-7.ic24", mpeg(4, chip)),
    ];
    let m = music(&by_ic).unwrap().unwrap().mpeg;
    assert_eq!((m.len(), m[0], m[chip], m[2 * chip], m[3 * chip]), (4 * chip, 1, 2, 3, 4));
}

/// A report's chips (`Set::sources_text`): each chip read, with its SHA-1
/// and CRC-32 and where it was found; a set with no list is unchecked.
/// Names and hashes only, never the chips' bytes.
#[test]
fn a_reports_chips_name_each_one_read_with_its_hashes() {
    let set =
        Set::from_zips("child", vec![("child".into(), zip(&[("c.17a", chip(0xa7, 8)), ("c.18a", chip(0xa8, 8))]))]);
    let a = set.find_chip(17, None).unwrap().unwrap();
    assert_eq!(a.name, "c.17a");
    let text = set.sources_text("A Game", &["parent".into()]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "child (A Game), borrowing from parent");
    assert_eq!(lines[1], "  1 chips, 0 the listed dumps, 1 unchecked (the set has no list); from child.zip");
    let sha1 = romset::sha1_hex(&chip(0xa7, 8));
    assert_eq!(
        lines[2],
        format!("  c.17a  sha1 {sha1} crc32 {:08x}  no list to check  child.zip:c.17a", crc32(&chip(0xa7, 8)))
    );
    assert!(!text.contains('\u{a7}'));
}

// ------------------------------------------------------------ run-ahead

/// Run `real` and a plain machine `ahead` frames in front of it side by
/// side, each frame with the inputs `held` gives for it, `real` with
/// run-ahead of `ahead` frames, for `frames` frames: the real machine is
/// where the plain one was `ahead` frames before (run-ahead never runs it
/// further), and the shadow, whose picture is shown, is where the plain
/// one is, whenever the inputs held over the frames ahead are the ones
/// the real machine had (with a change among them the shadow guessed
/// wrong, as it is meant to). Each copy is checked against a save state
/// (`bus::verify_copies`, on in tests). The frames compared.
fn run_ahead_alike(
    real: &mut Machine,
    plain: &mut Machine,
    ahead: u32,
    frames: u64,
    held: impl Fn(u64) -> [u8; 5],
) -> (u64, usize) {
    let i = &real.bus.inputs;
    let idle = [i.cabinet, i.board, i.first, i.second, i.dips];
    let at = |f: u64| {
        let h = held(f);
        [0, 1, 2, 3, 4].map(|k| idle[k] | h[k])
    };
    let put = |m: &mut Machine| {
        let i = &mut m.bus.inputs;
        [i.cabinet, i.board, i.first, i.second, i.dips] = at(m.frames);
    };
    let mut ra = crate::runahead::RunAhead::new(real, ahead).unwrap();
    // The plain run's state hash by frame.
    let mut hashes = std::collections::HashMap::new();
    let step = |plain: &mut Machine, hashes: &mut std::collections::HashMap<u64, u64>| {
        put(plain);
        plain.run_frame().unwrap();
        hashes.insert(plain.frames, plain.hash());
    };
    (0..ahead).for_each(|_| step(plain, &mut hashes));
    let (mut compared, mut most) = (0, 0);
    for _ in 0..frames {
        put(real);
        let inputs = at(real.frames);
        real.run_frame().unwrap();
        step(plain, &mut hashes);
        ra.run(real).unwrap();
        assert_eq!(Some(&real.hash()), hashes.get(&real.frames), "the real machine at frame {}", real.frames);
        let shadow = ra.shadow();
        assert_eq!(shadow.frames, plain.frames);
        if (real.frames..plain.frames).all(|f| at(f) == inputs) {
            assert_eq!(shadow.hash(), plain.hash(), "the shadow at frame {}", shadow.frames);
            compared += 1;
        }
        // The first copy takes everything.
        if ra.stats.forks > 1 {
            most = most.max(ra.stats.copied);
        }
    }
    (compared, most)
}

/// The copy takes what the processor stored, by the interpreter and by
/// translated code (whose stores to the RAM set its dirty flags
/// themselves), and the frames ahead come out as a plain run's.
#[test]
fn run_ahead_shows_the_frames_a_plain_run_comes_to() {
    let (main, handlers) = frame_wait();
    let handlers: Vec<(usize, &[u32])> = handlers.iter().map(|(at, code)| (*at, &code[..])).collect();
    for (jit, ahead) in [(false, 1), (true, 2)] {
        let (mut real, _) = skipping_and_not(&main, &handlers);
        let mut plain = Machine::new(real.bus.roms.clone());
        if jit {
            real.set_jit(true, false).unwrap();
            plain.set_jit(true, false).unwrap();
        }
        let (n, most) = run_ahead_alike(&mut real, &mut plain, ahead, 120, |_| [0; 5]);
        // Of the RAM, the page the program writes and the one its
        // stack is on, at most; and the second RAM and the 2D device.
        assert_eq!(n, 120);
        assert!(most <= 2 * 4096 + (128 << 10) + tiles::MEMORY, "{most} bytes copied");
        if jit {
            assert!(real.jit.as_ref().unwrap().stats.ran > 0);
        }
    }
}

/// A program that writes the code it runs by its inputs: each frame, an
/// `addi r22, r22, N` at 0x2000 (and a `blr` after it), called eight times,
/// where N is the first player's switches as the port reads them and
/// whether they read the same the frame before (1 if not, 2 if so). With
/// a switch held for one frame, the real machine writes N = (that, 1) and
/// the next frame (another, 1); the shadow, guessing the switch still
/// held, writes (that, 2), which the real machine never does.
fn code_by_input() -> (Vec<u32>, [(usize, Vec<u32>); 2]) {
    let (_, handlers) = frame_wait();
    let rlwinm =
        |a: u32, s: u32, sh: u32, mb: u32, me: u32| 21 << 26 | s << 21 | a << 16 | sh << 11 | mb << 6 | me << 1;
    let or = |a: u32, s: u32, b: u32| 31 << 26 | s << 21 | a << 16 | b << 11 | 444 << 1;
    let bne = |by: i32| (16 << 26) | (4 << 21) | (2 << 16) | (by as u32 & 0xfffc);
    const LR: u32 = 8;
    let main = vec![
        lis(3, 0xf010u32 as i16 as i32),
        li(4, i32::from(IRQ_FRAME)),
        dform(STB, 4, 3, 0x14),
        lis(5, 0xf118u32 as i16 as i32),
        lis(6, 0x0200),
        li(9, 0x1000),
        lis(14, 1),
        mtspr(DEC, 14),
        lis(20, 0xf004u32 as i16 as i32),
        // blr at 0x2004; r28: addi r22, r22, 0.
        lis(27, 0x4e80),
        dform(ORI, 27, 27, 0x20),
        dform(STW, 27, 0, 0x2004),
        lis(28, 0x3ad6),
        mfmsr(7),
        dform(ORI, 7, 7, 0x8000u32 as i16 as i32),
        mtmsr(7),
        // Each frame: the switches, and whether they are as before.
        dform(LBZ, 21, 20, 8),
        li(24, 1),
        cmpw(21, 23),
        bne(8),
        li(24, 2),
        or(23, 21, 21),
        rlwinm(29, 21, 8, 16, 23),
        or(29, 29, 24),
        or(29, 29, 28),
        dform(STW, 29, 0, 0x2000),
        // Called eight times.
        li(25, 8),
        li(26, 0x2000),
        mtspr(LR, 26),
        0x4e80_0021, // blrl
        dform(ADDI, 25, 25, -1),
        cmpw(25, 31),
        bne(-16),
        // And the wait for the next frame.
        dform(ADDI, 11, 11, 1),
        dform(LBZ, 3, 9, 0x40),
        dform(LBZ, 4, 9, 0x40),
        cmpw(4, 3),
        beq(-8),
        b(-88),
    ];
    (main, handlers)
}

/// Run-ahead where the shadow writes code the real machine never does
/// (`code_by_input`): the real machine is the interpreter's run every
/// frame, and the shadow, at every frame, the interpreter's run from the
/// real machine with the inputs it guessed, though the two JITs share
/// their translations (`jit::ppc::PpcJit::beside`) and there are
/// translations at the same place of other instructions, made by either:
/// each takes only those of the instructions it has.
#[test]
fn run_ahead_never_runs_one_machines_translation_of_the_others_code() {
    let (main, handlers) = code_by_input();
    let handlers: Vec<(usize, &[u32])> = handlers.iter().map(|(at, code)| (*at, &code[..])).collect();
    // A switch held for one frame at 30 and at 60, and another for three
    // from 90.
    let held = |f: u64| match f {
        30 | 60 => 1u8,
        90..93 => 2,
        _ => 0,
    };
    for ahead in [1, 2] {
        let (mut real, mut plain) = skipping_and_not(&main, &handlers);
        real.set_jit(true, false).unwrap();
        let mut mirror = Machine::new(real.bus.roms.clone());
        let mut ra = crate::runahead::RunAhead::new(&real, ahead).unwrap();
        let mut real_wrote = std::collections::HashSet::new();
        for _ in 0..120 {
            for m in [&mut real, &mut plain] {
                m.bus.inputs.first = held(m.frames);
                m.run_frame().unwrap();
            }
            assert_eq!(real.hash(), plain.hash(), "the real machine at frame {}", real.frames);
            real_wrote.insert(real.bus.peek32(0x2000).unwrap());
            ra.run(&mut real).unwrap();
            // The interpreter from the real machine, with its inputs.
            mirror.load_state(&real.save_state()).unwrap();
            (0..ahead).for_each(|_| mirror.run_frame().unwrap());
            let shadow = ra.shadow();
            assert_eq!(shadow.hash(), mirror.hash(), "{ahead} ahead: the shadow at frame {}", shadow.frames);
        }
        let jit = real.jit.as_ref().unwrap();
        let addi = |n: u32| 0x3ad6_0000 | n;
        let made: Vec<u32> = jit.translations_at(0x2000).iter().map(|w| w[0]).collect();
        // The shadow's, of what the real machine never wrote: the switch
        // read held a second frame.
        let shadows = addi(0xfe02);
        assert!(
            made.contains(&shadows) && !real_wrote.contains(&shadows),
            "{made:x?}, the real machine's {real_wrote:x?}"
        );
        // The real machine's, of what the shadow then had another of.
        assert!(made.contains(&addi(0xfe01)) && made.contains(&addi(0xff01)), "{made:x?}");
        let (r, s) = (jit.stats, ra.shadow().jit.as_ref().unwrap().stats);
        assert!(r.ran > 0 && s.ran > 0 && s.shared > 0 && r.rewritten > 0 && s.rewritten > 0, "{r:?} {s:?}");
    }
}

/// `vf3a` (skipped without its zip), translated: from reset through its
/// start-up and attract to a coin and a start, two frames ahead. Every
/// frame shown is the plain run's two frames on but those whose frames
/// ahead had a coin or a start the real machine had not yet seen (two
/// frames at each change of the inputs).
#[test]
fn vf3a_run_ahead_shows_the_frames_a_plain_run_comes_to() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let Ok(set) = Set::open(&dir, "vf3a", &[]) else { return };
    let mut real = Machine::new(Roms::load(&set).unwrap());
    let mut plain = Machine::new(real.bus.roms.clone());
    real.set_jit(true, false).unwrap();
    plain.set_jit(true, false).unwrap();
    let held = |f: u64| {
        let mut b = [0u8; 5];
        if (400..404).contains(&f) {
            b[0] |= crate::inputs::COIN_1;
        }
        if (460..464).contains(&f) {
            b[0] |= crate::inputs::START_1;
        }
        b
    };
    let (n, most) = run_ahead_alike(&mut real, &mut plain, 2, 520, held);
    assert_eq!(n, 520 - 8);
    // Not the 8 MB of RAM and the megabytes of the 3D hardware's memories
    // and sheets a frame: what was written.
    assert!(most < 4 << 20, "{most} bytes copied");
    assert!(real.bus.pci13.triggers > 200 && real.bus.pci13.pictures > 0);
}

// ------------------------------------------------------------ cheats

/// `frame_wait`'s program that also calls the code at 0x2000 in the RAM
/// once a frame: an `addi r22, r22, 1` and a `blr`, put there before it
/// runs. A held poke over that `addi` is code written, as a store would
/// write it.
fn calls_ram_code() -> (Vec<u32>, [(usize, Vec<u32>); 2]) {
    let (_, handlers) = frame_wait();
    const LR: u32 = 8;
    let main = vec![
        lis(3, 0xf010u32 as i16 as i32),
        li(4, i32::from(IRQ_FRAME)),
        dform(STB, 4, 3, 0x14),
        lis(5, 0xf118u32 as i16 as i32),
        lis(6, 0x0200),
        li(9, 0x1000),
        lis(14, 1),
        mtspr(DEC, 14),
        mfmsr(7),
        dform(ORI, 7, 7, 0x8000u32 as i16 as i32),
        mtmsr(7),
        // The frame's work: call 0x2000, count the frame, then wait.
        li(26, 0x2000),
        mtspr(LR, 26),
        0x4e80_0021, // blrl
        dform(ADDI, 11, 11, 1),
        dform(LBZ, 3, 9, 0x40),
        dform(LBZ, 4, 9, 0x40),
        cmpw(4, 3),
        beq(-8),
        b(-32),
    ];
    (main, handlers)
}

/// `addi r22, r22, n`.
fn add22(n: i32) -> u32 {
    dform(ADDI, 22, 22, n)
}

fn put_ram_code(m: &mut Machine) {
    m.bus.ram[0x2000..0x2004].copy_from_slice(&add22(1).to_be_bytes());
    m.bus.ram[0x2004..0x2008].copy_from_slice(&0x4e80_0020u32.to_be_bytes());
}

fn hold(name: &str, addr: u32, value: u32, width: usize) -> romset::pokes::Hold {
    romset::pokes::Hold { name: name.into(), addr, value, width }
}

/// A cheat's held value is written before every frame (`run_frame`), big-
/// endian as the processor stores it; nothing is written with none on, and
/// a poke anywhere but the RAMs is refused.
#[test]
fn a_held_value_is_written_before_every_frame() {
    let (main, handlers) = calls_ram_code();
    let handlers: Vec<(usize, &[u32])> = handlers.iter().map(|(at, code)| (*at, &code[..])).collect();
    let (mut m, _) = skipping_and_not(&main, &handlers);
    put_ram_code(&mut m);
    m.run_frame().unwrap();
    assert_eq!(m.bus.peek32(0x3000), Some(0), "nothing written with no cheat on");
    // Nor in the board's start-up, with one on.
    m.bus.holds = vec![hold("w", 0x3000, 0x0e10, 2)].into();
    while m.frames < crate::HOLD_FROM {
        m.run_frame().unwrap();
        assert_eq!(m.bus.peek32(0x3000), Some(0), "nothing held in the start-up");
    }
    m.bus.holds = vec![hold("w", 0x3000, 0x0e10, 2), hold("b", 0x3003, 0x7f, 1)].into();
    m.run_frame().unwrap();
    assert_eq!(m.bus.peek32(0x3000), Some(0x0e10_007f));
    // Written over between frames, it is back at the next.
    assert!(m.bus.poke(0x3000, 0x1234_0078, 4));
    m.run_frame().unwrap();
    assert_eq!(m.bus.peek32(0x3000), Some(0x0e10_007f));
    // The second RAM is the bus's too; the ROMs and nothing are not.
    assert!(m.bus.poke(crate::bus::RAM2 + 8, 0xabcd, 2));
    assert_eq!(m.bus.peek32(crate::bus::RAM2 + 8), Some(0xabcd_0000));
    let rom = m.bus.prog_base();
    assert!(!m.bus.poke(rom, 1, 1) && !m.bus.poke(0xc000_0000, 1, 1) && !m.bus.poke(0x3000, 1, 3));
    // Not the machine's state: not in the hash or a save state.
    let mut other = Machine::new(m.bus.roms.clone());
    other.load_state(&m.save_state()).unwrap();
    assert!(other.bus.holds.is_empty());
    assert_eq!(other.hash(), m.hash());
}

/// A cheat held over code the JIT translated: the translation is dropped
/// and the poked instruction runs, as on the interpreter, frame for frame.
#[test]
fn a_held_poke_over_translated_code_runs_the_new_code() {
    let (main, handlers) = calls_ram_code();
    let handlers: Vec<(usize, &[u32])> = handlers.iter().map(|(at, code)| (*at, &code[..])).collect();
    let (mut a, _) = skipping_and_not(&main, &handlers);
    let mut b = Machine::new(a.bus.roms.clone());
    (a.idle.on, b.idle.on) = (false, false);
    a.set_jit(true, false).unwrap();
    for m in [&mut a, &mut b] {
        put_ram_code(m);
        (0..30).for_each(|_| m.run_frame().unwrap());
    }
    assert_eq!(a.hash(), b.hash());
    let before = a.cpu.gpr[22];
    assert!(before >= 28, "{before}: the addi ran once a frame");
    let rewritten = a.jit.as_ref().unwrap().stats.rewritten;
    for m in [&mut a, &mut b] {
        m.bus.holds = vec![hold("five", 0x2000, add22(5), 4)].into();
        (0..30).for_each(|_| m.run_frame().unwrap());
    }
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.cpu.gpr[22] - before, 5 * 30, "the poked instruction ran each frame");
    assert!(a.jit.as_ref().unwrap().stats.rewritten > rewritten, "the old translation was dropped");
}

/// Run-ahead with a cheat on: the shadow holds it as the real machine
/// does (the poke's page is copied, the code it is over translated
/// again), so the frames shown are a plain run's with it on.
#[test]
fn run_ahead_holds_the_cheats_as_the_real_machine_does() {
    let (main, handlers) = calls_ram_code();
    let handlers: Vec<(usize, &[u32])> = handlers.iter().map(|(at, code)| (*at, &code[..])).collect();
    for (jit, ahead) in [(false, 1), (true, 2)] {
        let (mut real, _) = skipping_and_not(&main, &handlers);
        let mut plain = Machine::new(real.bus.roms.clone());
        for m in [&mut real, &mut plain] {
            if jit {
                m.set_jit(true, false).unwrap();
            }
            put_ram_code(m);
            m.bus.holds = vec![hold("five", 0x2000, add22(5), 4), hold("data", 0x3000, 7, 1)].into();
        }
        let (n, _) = run_ahead_alike(&mut real, &mut plain, ahead, 60, |_| [0; 5]);
        assert_eq!(n, 60, "0 frames differ");
        assert_eq!(real.bus.peek8(0x3000), Some(7));
    }
}

// ------------------------------------------------------------ force feedback's tap

/// The tap takes each byte written to the drive board's port, with its
/// port and when it was written, and nothing else; with or without it
/// the machine is the same (its state, its hash), and a copy (run-ahead's
/// shadow) does not take it on.
#[test]
fn the_ff_tap_sees_the_drive_boards_bytes_and_changes_nothing() {
    use crate::bus::FF_PORTS;
    let port = FF_PORTS[0];
    assert_eq!(port, 0xf004_0010);
    let mut tapped = Machine::new(roms_with_data());
    let mut plain = Machine::new(tapped.bus.roms.clone());
    tapped.bus.ff_tap = Some(Vec::new());
    for m in [&mut tapped, &mut plain] {
        m.bus.now = 1000;
        m.bus.write8(port, 0x42);
        // A word written to the byte register: its top byte.
        m.bus.write32(port, 0x4300_0000);
        // The lamps, the RAM: not the drive board's.
        m.bus.write8(CONTROL + 0x14, 0x99);
        m.bus.write8(0x100, 0x77);
        m.bus.now = 2000;
        m.bus.write8(port, 0x00);
    }
    assert_eq!(tapped.bus.ff_tap.as_deref(), Some(&[(1000, port, 0x42), (1000, port, 0x43), (2000, port, 0)][..]));
    assert_eq!(plain.bus.ff_tap, None);
    assert_eq!(tapped.bus.inputs.sent, 0, "the port still takes the byte");
    assert_eq!(tapped.hash(), plain.hash());
    assert_eq!(tapped.save_state(), plain.save_state());
    let mut copy = Machine::new(tapped.bus.roms.clone());
    copy.copy_from(&mut tapped, &mut crate::bus::CopyMarks::default());
    assert_eq!(copy.bus.ff_tap, None);
    assert_eq!(tapped.bus.ff_tap.as_ref().map(Vec::len), Some(3));
}

/// The later board's drive-board port (`daytona2`: 0xFE04_0010) is the
/// first board's moved up (`Board::place`): the tap has its bytes, under
/// the later board's own address.
#[test]
fn the_ff_tap_takes_the_later_boards_port_too() {
    let lis = |reg: u32, upper: u32| 0x3c00_0000 | reg << 21 | upper;
    let mut m = Machine::new(Roms::program_only(program(2 << 20, &[lis(8, 0xfec0), HANG])));
    assert_eq!(m.bus.board, Board::Later);
    m.bus.ff_tap = Some(Vec::new());
    m.bus.write8(0xfe04_0010, 0x31);
    assert_eq!(m.bus.ff_tap.as_deref(), Some(&[(0, 0xfe04_0010, 0x31)][..]));
    assert_eq!(m.bus.inputs.sent, 0x31);
}

/// What a wider picture changes in the game's program (`Machine::widen`)
/// is put in and taken out whole, and only over the program it is for.
#[test]
fn a_wider_picture_changes_the_program_it_knows_and_puts_it_back() {
    let (main, handlers) = calls_ram_code();
    let handlers: Vec<(usize, &[u32])> = handlers.iter().map(|(at, code)| (*at, &code[..])).collect();
    let (mut m, _) = skipping_and_not(&main, &handlers);
    put_ram_code(&mut m);
    let word = |addr, game, wide| romset::games::WideWord { addr, game, wide };
    let words = [word(0x2000, add22(1), add22(5)), word(0x2004, 0x4e80_0020, 0x4e80_0020)];
    m.widen(&words, true);
    assert_eq!(m.bus.peek32(0x2000), Some(add22(1)), "not in the board's start-up");
    while m.frames < crate::HOLD_FROM {
        m.run_frame().unwrap();
    }
    let hash = m.hash();
    m.widen(&[words[0], word(0x2004, 1, 2)], true);
    assert_eq!(m.hash(), hash, "another program is left alone");
    m.widen(&words, true);
    assert_eq!(m.bus.peek32(0x2000), Some(add22(5)));
    m.widen(&words, false);
    assert_eq!(m.hash(), hash, "the board's again");
}
