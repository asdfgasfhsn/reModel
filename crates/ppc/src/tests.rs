use super::*;
use std::collections::HashSet;

fn text(word: u32) -> String {
    decode(0x1000, word).to_string()
}

/// Encodings as assemblers produce them, against their listing.
#[test]
fn disassembles_known_words() {
    let cases: &[(u32, &str)] = &[
        (0x3860_0001, "li r3, 0x1"),
        (0x3880_ffff, "li r4, -0x1"),
        (0x3c80_1234, "lis r4, 0x1234"),
        (0x3821_fff0, "addi r1, r1, -0x10"),
        (0x3c63_0001, "addis r3, r3, 0x1"),
        (0x7c08_02a6, "mflr r0"),
        (0x7c08_03a6, "mtlr r0"),
        (0x7d29_03a6, "mtctr r9"),
        (0x4e80_0020, "blr"),
        (0x4e80_0021, "blrl"),
        (0x4e80_0420, "bctr"),
        (0x4e80_0421, "bctrl"),
        (0x4d82_0020, "beqlr"),
        (0x9421_ffe0, "stwu r1, -0x20(r1)"),
        (0x9001_0004, "stw r0, 0x4(r1)"),
        (0x8001_0024, "lwz r0, 0x24(r1)"),
        (0xbba1_fff4, "lmw r29, -0xc(r1)"),
        (0xbfa1_fff4, "stmw r29, -0xc(r1)"),
        (0x6000_0000, "nop"),
        (0x6083_1234, "ori r3, r4, 0x1234"),
        (0x7083_00ff, "andi. r3, r4, 0xff"),
        (0x7c7f_1b78, "mr r31, r3"),
        (0x4400_0002, "sc"),
        (0x4c00_0064, "rfi"),
        (0x4c00_012c, "isync"),
        (0x7c00_04ac, "sync"),
        (0x7c00_06ac, "eieio"),
        (0x2c03_0000, "cmpwi cr0, r3, 0x0"),
        (0x2803_0005, "cmplwi cr0, r3, 0x5"),
        (0x7f83_2000, "cmpw cr7, r3, r4"),
        (0x4182_0008, "beq 0x00001008"),
        (0x4082_fff8, "bne 0x00000ff8"),
        (0x4180_0010, "blt 0x00001010"),
        (0x4081_0010, "ble 0x00001010"),
        (0x409e_0010, "bne cr7, 0x00001010"),
        (0x4200_fffc, "bdnz 0x00000ffc"),
        (0x4240_0008, "bdz 0x00001008"),
        (0x4280_0008, "bc 20, 0, 0x00001008"),
        (0x4800_0100, "b 0x00001100"),
        (0x4bff_fffd, "bl 0x00000ffc"),
        (0x4800_2002, "ba 0x00002000"),
        (0x7c60_00a6, "mfmsr r3"),
        (0x7c60_0124, "mtmsr r3"),
        (0x7c70_faa6, "mfspr r3, hid0"),
        (0x7c70_fba6, "mtspr hid0, r3"),
        (0x7c7f_fba6, "mtspr 1023, r3"),
        (0x7c6c_42e6, "mftb r3"),
        (0x7c6d_42e6, "mftbu r3"),
        (0x7c64_2a14, "add r3, r4, r5"),
        (0x7c64_2a15, "add. r3, r4, r5"),
        (0x7c64_2e14, "addo r3, r4, r5"),
        (0x7c64_2850, "subf r3, r4, r5"),
        (0x7c64_29d6, "mullw r3, r4, r5"),
        (0x7c64_2bd6, "divw r3, r4, r5"),
        (0x7c64_2b96, "divwu r3, r4, r5"),
        (0x7c64_00d0, "neg r3, r4"),
        (0x5483_103a, "slwi r3, r4, 2"),
        (0x5483_c23e, "srwi r3, r4, 8"),
        (0x5483_063e, "clrlwi r3, r4, 24"),
        (0x5483_2036, "slwi r3, r4, 4"),
        (0x5483_2136, "rlwinm r3, r4, 4, 4, 27"),
        (0x5083_801e, "rlwimi r3, r4, 16, 0, 15"),
        (0x7c83_0774, "extsb r3, r4"),
        (0x7c83_1e70, "srawi r3, r4, 3"),
        (0x7c60_0026, "mfcr r3"),
        (0x7c6f_f120, "mtcrf 0xff, r3"),
        (0x4cc6_3182, "crxor 6, 6, 6"),
        (0x0fe0_0000, "twi 31, r0, 0x0"),
        (0x7c64_282e, "lwzx r3, r4, r5"),
        (0x7c64_2d2c, "stwbrx r3, r4, r5"),
        (0x7c00_1fec, "dcbz r0, r3"),
        (0x7c00_1fa4, "tlbld r3"),
        (0xc023_0008, "lfs f1, 0x8(r3)"),
        (0xc823_0000, "lfd f1, 0x0(r3)"),
        (0xdbe1_fff8, "stfd f31, -0x8(r1)"),
        (0xfc22_182a, "fadd f1, f2, f3"),
        (0xec22_182a, "fadds f1, f2, f3"),
        (0xfc22_00f2, "fmul f1, f2, f3"),
        (0xfc22_20fa, "fmadd f1, f2, f3, f4"),
        (0xfc00_081e, "fctiwz f0, f1"),
        (0xfc01_1000, "fcmpu cr0, f1, f2"),
        (0xfc20_1090, "fmr f1, f2"),
        (0xfc20_1091, "fmr. f1, f2"),
        (0x0000_0000, ".long 0x00000000"),
    ];
    for &(word, want) in cases {
        assert_eq!(text(word), want, "{word:08x}");
    }
}

/// Every opcode the decoder can give, over all the bits it looks at.
fn reachable() -> HashSet<Op> {
    let mut seen = HashSet::new();
    for primary in 0..64u32 {
        for low in 0..0x800u32 {
            seen.insert(decode_op(primary << 26 | low));
        }
    }
    seen
}

#[test]
fn every_instruction_decodes_from_some_word() {
    let seen = reachable();
    for &op in Op::ALL {
        assert!(seen.contains(&op), "{op:?} is unreachable");
    }
    assert!(seen.contains(&Op::Invalid));
    assert_eq!(seen.len(), Op::ALL.len() + 1);
}

#[test]
fn mnemonics_are_distinct() {
    let names: HashSet<_> = Op::ALL.iter().map(|op| op.name()).collect();
    assert_eq!(names.len(), Op::ALL.len());
}

/// What other PowerPCs have and the 603e has not.
#[test]
fn instructions_the_603e_lacks_are_invalid() {
    let x = |primary: u32, xo: u32| primary << 26 | xo << 1;
    let words = [
        x(63, 22),       // fsqrt
        x(59, 22),       // fsqrts
        x(31, 370),      // tlbia
        x(31, 9),        // mulhdu
        x(31, 21),       // ldx
        x(31, 11 + 512), // mulhwu with an OE bit, which it has not
        2 << 26,         // tdi
        4 << 26,         // AltiVec
        30 << 26,        // rldicl
        58 << 26,        // ld
        62 << 26,        // std
        0,
    ];
    for w in words {
        assert_eq!(decode_op(w), Op::Invalid, "{w:08x}");
    }
}

#[test]
fn flow_of_each_kind_of_branch() {
    let flow = |word| decode(0x1000, word).flow();
    assert_eq!(flow(0x4800_0100), Flow::Jump(0x1100));
    assert_eq!(flow(0x4bff_fffd), Flow::Call(0xffc));
    assert_eq!(flow(0x4800_2002), Flow::Jump(0x2000));
    assert_eq!(flow(0x4182_0008), Flow::Branch(0x1008));
    assert_eq!(flow(0x4280_0008), Flow::Jump(0x1008));
    // `bcl 20, 31, $+4`: how position-independent code reads its address.
    assert_eq!(flow(0x429f_0005), Flow::Call(0x1004));
    assert_eq!(flow(0x4e80_0020), Flow::Return);
    assert_eq!(flow(0x4d82_0020), Flow::CondReturn);
    assert_eq!(flow(0x4e80_0021), Flow::IndirectCall);
    assert_eq!(flow(0x4e80_0420), Flow::IndirectJump);
    assert_eq!(flow(0x4d82_0420), Flow::CondIndirectJump);
    assert_eq!(flow(0x4e80_0421), Flow::IndirectCall);
    assert_eq!(flow(0x4400_0002), Flow::SysCall);
    assert_eq!(flow(0x4c00_0064), Flow::ExceptionReturn);
    assert_eq!(flow(0x7c64_2a14), Flow::Next);
    assert_eq!(flow(0), Flow::Invalid);
    assert_eq!(decode(0x1000, 0x7c64_2a14).next(), 0x1004);
    assert_eq!(decode(0x1000, 0x7c64_2a14).target(), None);
}

#[test]
fn fields_and_masks() {
    assert_eq!(field::mask(0, 31), 0xffff_ffff);
    assert_eq!(field::mask(24, 31), 0x0000_00ff);
    assert_eq!(field::mask(0, 0), 0x8000_0000);
    assert_eq!(field::mask(31, 31), 1);
    assert_eq!(field::mask(8, 15), 0x00ff_0000);
    // Wrapping round: bits 28-31 and 0-3.
    assert_eq!(field::mask(28, 3), 0xf000_000f);
    assert_eq!(field::spr(0x7c70_faa6), 1008);
    assert_eq!(field::spr(0x7c08_02a6), 8);
    assert_eq!(field::li(0x4bff_fffd), -4i32 as u32);
    assert_eq!(field::bd(0x4082_fff8), -8i32 as u32);
    assert_eq!(field::simm(0x3821_fff0), -16i32 as u32);
    assert_eq!(field::uimm(0x3821_fff0), 0xfff0);
}
