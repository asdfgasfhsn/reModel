//! A stand-in for the device that turns one block of words into another.
//!
//! Some games give a device a block of 16-bit words that look scrambled
//! and a 16-bit number of their own, and read a block back (docs/hw/
//! model3.md, "A device that turns one block of words into another").
//! What the device does to the words is in the device and not in any
//! game's code, and the model does not have it: this is no model of the
//! device. It keeps what a game gives it, and it can hand back the
//! block the game wants where the game itself holds that block:
//! `vs298`, the `vs299` sets and `fvipers2` only compare the answer with
//! a text they keep just before the scrambled block (a length, the
//! text, a length, the scrambled block), and go wrong on purpose when it
//! differs. (`oceanhun` keeps its text without the lengths.) `Bus` looks for that in the board's memory, since it is the
//! one with the memory. A game that keeps no such text uses the answer:
//! `daytona2` and `dayto2pe` call it as a routine once a frame. What
//! that routine does is not known; they get one that only returns
//! (`RETURNS`), and with it they run on.
//! (Zeros there are no instruction, and the game stopped.)
//!
//! The registers, all words low byte first, at the first board's
//! addresses (the later board's are `0x0E00_0000` up).

use std::collections::BTreeMap;

/// Where the block is written, one 16-bit word to a word, and how far
/// it may go.
pub const BLOCK: u32 = 0xf018_0000;
pub const BLOCK_END: u32 = 0xf01a_0000;
/// Bit 0 set: the next word of the answer is not ready.
pub const STATUS: u32 = 0xf01a_0000;
/// Zero is written here after the block, and here before it.
pub const AFTER_BLOCK: u32 = 0xf01a_0010;
pub const BEFORE_BLOCK: u32 = 0xf01a_0014;
/// The game's number: writing it starts the answer.
pub const NUMBER: u32 = 0xf01a_0018;
/// The answer, a 16-bit word a read. The games throw the first away.
pub const ANSWER: u32 = 0xf01a_001c;

/// The answer to a block whose game keeps none: the instruction `blr`
/// and nothing after it, a routine that returns at once.
pub const RETURNS: [u8; 4] = [0x4e, 0x80, 0x00, 0x20];

/// One block given and what was read back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    /// Where the program was when it wrote the number.
    pub pc: u32,
    pub number: u16,
    /// The block's words as written.
    pub block: Vec<u16>,
    /// How many words of answer were read, the one thrown away too.
    pub reads: u32,
    /// Where in the board's memory the answer came from, if the game
    /// holds it; None when the answer is `RETURNS`.
    pub found: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Device {
    /// The block being written, and what else was written there: the
    /// memory reads back (`oceanhun` looks whether it does).
    block: Vec<u16>,
    memory: BTreeMap<u32, u16>,
    /// The answer to the last block, if the game holds one.
    answer: Vec<u16>,
    pub calls: Vec<Call>,
}

impl Device {
    /// Whether `addr` is one of the device's.
    pub fn has(addr: u32) -> bool {
        (BLOCK..=ANSWER).contains(&addr)
    }

    /// A word written (as the CPU has it: low byte first on the wire).
    /// True when it is the number: the block is whole, and `Bus` should
    /// look for the answer and `answer_with` it.
    pub fn write(&mut self, addr: u32, value: u32, pc: u32) -> bool {
        let word = value.swap_bytes();
        match addr {
            BEFORE_BLOCK => self.block.clear(),
            BLOCK..BLOCK_END => {
                let at = ((addr - BLOCK) / 4) as usize;
                if self.block.len() <= at {
                    self.block.resize(at + 1, 0);
                }
                self.block[at] = word as u16;
                self.memory.insert(addr, word as u16);
            }
            NUMBER => {
                let block = std::mem::take(&mut self.block);
                self.answer = RETURNS.chunks(2).map(|b| u16::from(b[0]) << 8 | u16::from(b[1])).collect();
                self.calls.push(Call { pc, number: word as u16, block, reads: 0, found: None });
                return true;
            }
            _ => {}
        }
        false
    }

    /// The last block's bytes, each word's high byte first: as they lie
    /// in a game's memory.
    pub fn block_bytes(&self) -> Vec<u8> {
        self.calls.last().map_or(Vec::new(), |c| c.block.iter().flat_map(|w| w.to_be_bytes()).collect())
    }

    /// The answer to the last block is `bytes` (each word's high byte
    /// first), found at `at`.
    pub fn answer_with(&mut self, bytes: &[u8], at: u32) {
        self.answer = bytes.chunks(2).map(|b| u16::from(b[0]) << 8 | u16::from(*b.get(1).unwrap_or(&0))).collect();
        if let Some(call) = self.calls.last_mut() {
            call.found = Some(at);
        }
    }

    /// A read: the answer's next word (after the one thrown away), 0
    /// past its end; the block's memory as written (16 bits a word); the
    /// status is always ready.
    pub fn read(&mut self, addr: u32) -> u32 {
        if (BLOCK..BLOCK_END).contains(&addr) {
            return u32::from(self.memory.get(&addr).copied().unwrap_or(0)).swap_bytes();
        }
        if addr != ANSWER {
            return 0;
        }
        let Some(call) = self.calls.last_mut() else {
            return 0;
        };
        call.reads += 1;
        let word = (call.reads as usize).checked_sub(2).and_then(|n| self.answer.get(n)).copied().unwrap_or(0);
        u32::from(word).swap_bytes()
    }
}

/// Where in `memory` the answer to the scrambled `block` is, and how
/// long: the game keeps a length (four bytes, high first), the answer,
/// padding to a word (and in `fvipers2` a word more; in `spikeout` no
/// padding), the block's length and the block. The answer is
/// no longer than the block and at most eight bytes shorter (the sets
/// seen: two, four and five).
pub fn kept_answer(memory: &[u8], block: &[u8]) -> Option<(usize, usize)> {
    let length = |at: usize| memory.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if block.len() < 16 {
        return None;
    }
    let finder = memchr::memmem::Finder::new(block);
    let mut from = 0;
    while let Some(found) = finder.find(&memory[from..]) {
        let at = from + found;
        from = at + 1;
        if at < 8 || length(at - 4) != Some(block.len()) {
            continue;
        }
        // Between the answer and the block's length: padding to a
        // word, that and a word (`fvipers2`'s), or nothing (`spikeout`'s,
        // whose 87 bytes leave the rest off a word's edge).
        for len in (0..=8).map_while(|shorter| block.len().checked_sub(shorter)) {
            let padded = len.next_multiple_of(4);
            for before in [padded, padded + 4, len] {
                let Some(start) = (at - 4).checked_sub(before) else { continue };
                if start >= 4 && length(start - 4) == Some(len) {
                    return Some((start, len));
                }
            }
        }
    }
    None
}

/// As `kept_answer`, for a game that keeps no lengths by them: a text
/// right before the block, after a zero byte (`oceanhun`), or right
/// after it (`swtrilgy`, whose two lengths follow the text). The same
/// sizes go together.
pub fn kept_text(memory: &[u8], block: &[u8]) -> Option<(usize, usize)> {
    if block.len() < 16 {
        return None;
    }
    let finder = memchr::memmem::Finder::new(block);
    let mut from = 0;
    while let Some(found) = finder.find(&memory[from..]) {
        let at = from + found;
        from = at + 1;
        let is_text = |b: &&u8| matches!(b, b' '..=b'~' | b'\n');
        let fits = |len: usize| (block.len() - 8..=block.len()).contains(&len);
        let len = memory[..at].iter().rev().take_while(is_text).count();
        if fits(len) && at.checked_sub(len + 1).is_some_and(|before| memory[before] == 0) {
            return Some((at - len, len));
        }
        let after = at + block.len();
        let len = memory[after..].iter().take_while(is_text).count();
        if fits(len) {
            return Some((after, len));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `oceanhun`'s way: the text right before the block, no lengths.
    #[test]
    fn a_text_right_before_the_block_is_the_answer() {
        let block: Vec<u8> = (0..20u8).map(|n| n.wrapping_mul(37) ^ 0x5a).collect();
        let memory = |before: &[u8]| [before, b"SIXTEEN BYTES\nOK", &block].concat();
        assert_eq!(kept_text(&memory(b"%s\0"), &block), Some((3, 16)));
        assert_eq!(kept_answer(&memory(b"%s\0"), &block), None);
        // More text than the block has room for, and a start that is none.
        assert_eq!(kept_text(&memory(b"\0LONGER THAN IT IS "), &block), None);
        assert_eq!(kept_text(&memory(b"\xff"), &block), None);
        // After the block.
        let after = [&b"\x05\x06"[..], &block, b"SIXTEEN BYTES\nOK", &[0, 0, 0, 20]].concat();
        assert_eq!(kept_text(&after, &block), Some((22, 16)));
        // Its look at the memory: the word's top half is kept.
        let mut d = Device::default();
        d.write(BLOCK, 0x1234_ffff, 0);
        assert_eq!((d.read(BLOCK) >> 16, d.read(BLOCK + 4)), (0x1234, 0));
    }

    /// A game that keeps the answer before its scrambled block gets it
    /// back, after the word it throws away; one that does not gets a
    /// routine that returns.
    #[test]
    fn the_answer_a_game_keeps_is_handed_back() {
        let block: Vec<u8> = (0..20u8).map(|n| n.wrapping_mul(37) ^ 0x5a).collect();
        let text = b"SIXTEEN BYTES OK";
        let mut memory = vec![0xeeu8; 64];
        memory.extend(16u32.to_be_bytes());
        memory.extend(text);
        memory.extend(20u32.to_be_bytes());
        memory.extend(&block);
        // A copy of the block with no lengths round it is not it.
        let mut with_copy = block.clone();
        with_copy.extend(&memory);
        assert_eq!(kept_answer(&with_copy, &block), Some((20 + 68, 16)));
        assert_eq!(kept_answer(&memory[..80], &block), None);
        // With a word between the answer and the block's length.
        let mut gapped = memory[..84].to_vec();
        gapped.extend([0; 4]);
        gapped.extend(&memory[84..]);
        assert_eq!(kept_answer(&gapped, &block), Some((68, 16)));
        // An odd length and no padding.
        let mut odd = [&[0xee; 5][..], &15u32.to_be_bytes(), &text[..15], &20u32.to_be_bytes(), &block].concat();
        assert_eq!(kept_answer(&odd, &block), Some((9, 15)));
        odd[8] = 14;
        assert_eq!(kept_answer(&odd, &block), None);

        let mut d = Device::default();
        let le = |v: u32| v.swap_bytes();
        assert!(!d.write(BEFORE_BLOCK, 0, 0x100));
        for (k, pair) in block.chunks(2).enumerate() {
            let word = u32::from(pair[0]) << 8 | u32::from(pair[1]);
            assert!(!d.write(BLOCK + 4 * k as u32, le(word), 0x100));
        }
        assert!(!d.write(AFTER_BLOCK, 0, 0x100));
        assert!(d.write(NUMBER, le(0x8012), 0x104));
        assert_eq!(d.block_bytes(), block);
        // Not found: `blr`, then zeros.
        assert_eq!((d.read(STATUS), d.read(ANSWER)), (0, 0));
        assert_eq!([le(d.read(ANSWER)), le(d.read(ANSWER)), le(d.read(ANSWER))], [0x4e80, 0x0020, 0]);
        // Found: the words, after the first read.
        assert!(d.write(NUMBER, le(0x8012), 0x104));
        d.answer_with(text, 0x44);
        let words: Vec<u32> = (0..10).map(|_| le(d.read(ANSWER))).collect();
        assert_eq!(words[..4], [0, 0x5349, 0x5854, 0x4545]);
        assert_eq!(words[8..], [0x4f4b, 0]);
        assert_eq!((d.calls.len(), d.calls[1].number, d.calls[1].reads, d.calls[1].found), (2, 0x8012, 10, Some(0x44)));
    }
}

// Save states: the block being written, what was written to its memory, the answer, and the last call,
// whose count of reads says which word of the answer is next (loaded,
// it is the only call on record).
state::fields!(Call { pc, number, block, reads, found });
impl state::State for Device {
    fn save(&self, w: &mut state::Writer) {
        self.block.save(w);
        self.memory.iter().map(|(&a, &v)| (a, v)).collect::<Vec<_>>().save(w);
        self.answer.save(w);
        self.calls.last().cloned().save(w);
    }
    fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        self.block.load(r)?;
        let mut memory: Vec<(u32, u16)> = Vec::new();
        memory.load(r)?;
        self.memory = memory.into_iter().collect();
        self.answer.load(r)?;
        let mut last: Option<Call> = None;
        last.load(r)?;
        self.calls = last.into_iter().collect();
        Ok(())
    }
}
