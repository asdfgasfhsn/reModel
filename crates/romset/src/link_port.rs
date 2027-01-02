//! The link hub's view of one machine's link board (`model2::link::LinkHub`):
//! what it reads of the board at each frame boundary and what it writes
//! back. A trait here, in a crate every board's crate already uses, so one
//! hub serves any board that implements it, with no board's crate
//! depending on another's.

/// A machine's link board as the hub sees it.
pub trait LinkPort {
    /// What the game has done to the board: started it, as the master or
    /// not, and the frame it started at.
    fn link_flags(&self) -> (bool, bool, u64);
    /// The same, set back (a save state's).
    fn set_link_flags(&mut self, started: bool, master: bool, start_frame: u64);
    /// The board's memory the hub reads the node's own block from (at the
    /// hub's `tx`), if the board has a block the hub knows.
    fn link_ram(&self) -> Option<&[u8]>;
    /// The link is up (or not), this node with the hub's `id`, of `total`.
    fn link_set_ready(&mut self, ready: bool, id: u8, total: u8);
    /// Received block `k` at `rx + block * k` of the board's memory.
    fn link_rx_write_at(&mut self, rx: usize, block: usize, k: usize, data: &[u8]);
}
