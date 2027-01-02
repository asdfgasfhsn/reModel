//! A script of switches and dials by frame (`m3-boot --keys`, the
//! player's `--keys`): which are held when.

/// Something done to the cabinet's controls for some frames of a run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// Switches held: which byte of them (0 the cabinet's, 1 the
    /// board's, 2 and 3 the two further ports', 4 the DIP switches) and
    /// which bits.
    Held(usize, u8),
    /// A dial turned to a value, where it stays.
    Dial(usize, u8),
}

/// `Key`s with the frames they are for: from the first up to the second.
pub type Keys = Vec<(u64, u64, Key)>;

/// How long a switch is held when the script does not say, in frames.
pub const HELD_FRAMES: u64 = 3;

/// A switch's byte and bit by its name: the names the games' input
/// tests share, or a byte's letter (`a` to `d`, or `dip`) and a bit.
pub fn switch(name: &str) -> Option<Key> {
    use crate::inputs as i;
    let named = [
        ("coin1", 0, i::COIN_1),
        ("coin2", 0, i::COIN_2),
        ("test", 0, i::TEST),
        ("service", 0, i::SERVICE),
        ("start1", 0, i::START_1),
        ("start2", 0, i::START_2),
        ("bservice", 1, i::BOARD_SERVICE),
        ("btest", 1, i::BOARD_TEST),
    ];
    if let Some(&(_, byte, bits)) = named.iter().find(|n| n.0 == name) {
        return Some(Key::Held(byte, bits));
    }
    // `dip` before `d`, which it starts with.
    let bytes = [("dip", 4), ("a", 0), ("b", 1), ("c", 2), ("d", 3)];
    let (byte, bit) = bytes.iter().find_map(|(p, k)| Some((*k, name.strip_prefix(p)?)))?;
    let bit: u32 = bit.parse().ok().filter(|&b| b < 8)?;
    Some(Key::Held(byte, 1 << bit))
}

/// `--keys`' script: `FRAME:NAME[+NAME...][*FRAMES]` or
/// `FRAME:dialN=HH`, with commas between.
pub fn parse(script: &str) -> Result<Keys, String> {
    let mut keys = Keys::new();
    for item in script.split(',').map(str::trim).filter(|i| !i.is_empty()) {
        let bad = || format!("--keys: {item:?} is not FRAME:NAME[+NAME][*FRAMES] or FRAME:dialN=HH");
        let (frame, what) = item.split_once(':').ok_or_else(bad)?;
        let frame: u64 = frame.parse().map_err(|_| bad())?;
        if let Some((dial, value)) = what.strip_prefix("dial").and_then(|d| d.split_once('=')) {
            let dial = dial.parse().ok().filter(|&d| d < crate::inputs::DIAL_COUNT).ok_or_else(bad)?;
            keys.push((frame, u64::MAX, Key::Dial(dial, u8::from_str_radix(value, 16).map_err(|_| bad())?)));
            continue;
        }
        let (names, frames) = match what.split_once('*') {
            Some((names, frames)) => (names, frames.parse().map_err(|_| bad())?),
            None => (what, HELD_FRAMES),
        };
        for name in names.split('+') {
            keys.push((frame, frame.saturating_add(frames), switch(name).ok_or_else(bad)?));
        }
    }
    Ok(keys)
}

/// Put the controls as `keys` has them at the machine's frame, over what
/// `idle` has held.
pub fn apply(m: &mut crate::Machine, idle: &crate::inputs::Inputs, keys: &Keys) {
    let held = switches_at(idle, keys, m.frames);
    for &(from, _, key) in keys {
        if let Key::Dial(dial, value) = key {
            if m.frames >= from {
                m.bus.inputs.dials[dial] = value;
            }
        }
    }
    let i = &mut m.bus.inputs;
    [i.cabinet, i.board, i.first, i.second, i.dips] = held;
}

/// The bytes of switches `keys` holds at `frame`, over what `idle` holds.
pub fn switches_at(idle: &crate::inputs::Inputs, keys: &Keys, frame: u64) -> [u8; 5] {
    let mut held = [idle.cabinet, idle.board, idle.first, idle.second, idle.dips];
    for &(from, to, key) in keys {
        if let Key::Held(byte, bits) = key {
            if (from..to).contains(&frame) {
                held[byte] |= bits;
            }
        }
    }
    held
}

/// Whether `keys` leaves the controls as they are at frame `from` through
/// frame `to`: the same switches held, no dial turned (what run-ahead
/// guesses of the frames ahead).
pub fn same_over(idle: &crate::inputs::Inputs, keys: &Keys, from: u64, to: u64) -> bool {
    let at = switches_at(idle, keys, from);
    (from..=to).all(|f| switches_at(idle, keys, f) == at)
        && keys.iter().all(|&(f, _, key)| !matches!(key, Key::Dial(..)) || f <= from || f > to)
}
