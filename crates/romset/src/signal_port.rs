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
