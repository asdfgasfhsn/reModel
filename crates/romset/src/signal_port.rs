//! What the bezel surround reads of a machine while a game runs: a window on
//! the game's variables, the output lines it drives and the player's
//! controls as the game sees them. The surround works through this trait,
//! not a machine's bus, so a signal table (`games/signals.rs`) is written
//! once for whatever implements it. Display only: nothing here writes.

/// The player's controls as the game's inputs hold them, 0 to 1 each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ControlSignals {
    /// The start button.
    pub start: f32,
    /// View buttons 1 to 4 (a game with one `view` button has it as 1).
    pub view: [f32; 4],
    /// The accelerator; None where the game has none.
    pub gas: Option<f32>,
    /// The second player's start button; None where the game has none.
    pub start2: Option<f32>,
    /// Each player's trigger (`trigger1`, `shot`; `trigger2`, `shot2`);
    /// None where the game has none.
    pub fire: [Option<f32>; 2],
    /// Each player's three buttons of a fighting game (punch, kick, guard
    /// and `punch2`, `kick2`, `guard2`); None where the game has none.
    pub btn: [[Option<f32>; 3]; 2],
    /// The two select buttons (`selleft`, `selright`); None where the game has none.
    pub sel: [Option<f32>; 2],
}

/// The control names each trigger signal reads, the first the game has.
pub const FIRE_CONTROLS: [[&str; 2]; 2] = [["trigger1", "shot"], ["trigger2", "shot2"]];
/// The control names `sel1` and `sel2` read.
pub const SEL_CONTROLS: [&str; 2] = ["selleft", "selright"];
/// The control names each player's `btn1` to `btn3` read.
pub const BTN_CONTROLS: [[&str; 3]; 2] = [["punch", "kick", "guard"], ["punch2", "kick2", "guard2"]];

/// The extra control signals (`input.start2`, `input.fire1`, `input.p1.btn1`
/// and so on) that a game's controls have, by name.
pub fn control_signals_of(c: &crate::Controls) -> Vec<&'static str> {
    const FIRE: [&str; 2] = ["input.fire1", "input.fire2"];
    const BTN: [[&str; 3]; 2] =
        [["input.p1.btn1", "input.p1.btn2", "input.p1.btn3"], ["input.p2.btn1", "input.p2.btn2", "input.p2.btn3"]];
    let mut v = Vec::new();
    if c.button("start2").is_some() {
        v.push("input.start2");
    }
    for (i, names) in FIRE_CONTROLS.iter().enumerate() {
        if names.iter().any(|n| c.button(n).is_some()) {
            v.push(FIRE[i]);
        }
    }
    for (i, n) in SEL_CONTROLS.iter().enumerate() {
        if c.button(n).is_some() {
            v.push(["input.sel1", "input.sel2"][i]);
        }
    }
    for (p, names) in BTN_CONTROLS.iter().enumerate() {
        for (i, n) in names.iter().enumerate() {
            if c.button(n).is_some() {
                v.push(BTN[p][i]);
            }
        }
    }
    v
}

/// A machine as the surround reads it.
pub trait SignalPort {
    /// `len` bytes of the game's memory at `addr`, if that range lies in
    /// memory the game keeps its variables in.
    fn signal_ram(&self, addr: u32, len: usize) -> Option<&[u8]>;
    /// The output lines the game last wrote (the lamps and motors it
    /// drives), one byte each, in the board's own numbering.
    fn signal_outputs(&self) -> &[u8];
    /// The player's controls.
    fn signal_controls(&self) -> ControlSignals;
}
