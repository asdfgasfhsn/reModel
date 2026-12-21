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
    /// Each player's gun trigger; None where the game has no gun.
    pub fire: [Option<f32>; 2],
    /// Each player's panel buttons 1 to 3 (see [`ExtraControls`]); None where
    /// the game has none.
    pub btn: [[Option<f32>; 3]; 2],
    /// The two select buttons (`selleft`, `selright`); None where the game has none.
    pub sel: [Option<f32>; 2],
}

/// The control names `sel1` and `sel2` read.
pub const SEL_CONTROLS: [&str; 2] = ["selleft", "selright"];

/// Which of a game's buttons the extra control signals read, by button name.
/// The mapping is the game's own declaration, not a name list here:
/// - `start2`: the button named `start2`.
/// - `fireN`: the trigger of player N's gun (`Gun::trigger`), so only a game
///   with light guns has it. A shoot-'em-up's shot button is not a trigger
///   and has no `fire`; it is `pN.btnK` (below).
/// - `pN.btnK` (K 1 to 3): the button the game's roles list as player N's
///   `RoleKind::Button(K)`, the panel buttons in their physical order
///   (punch, kick, guard in most fighters; hold, punch, kick in one). Games
///   with such roles (fighters, shoot-'em-ups, sports) all have them.
/// - `selN`: the `selleft` / `selright` buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExtraControls {
    pub start2: Option<&'static str>,
    pub fire: [Option<&'static str>; 2],
    pub btn: [[Option<&'static str>; 3]; 2],
    pub sel: [Option<&'static str>; 2],
}

/// The buttons behind the extra control signals of a game's controls.
pub fn extra_controls(c: &crate::Controls) -> ExtraControls {
    use crate::controls::RoleKind;
    let mut e = ExtraControls { start2: c.button("start2").map(|b| b.name), ..Default::default() };
    for (i, g) in c.guns.iter().take(2).enumerate() {
        e.fire[i] = c.button(g.trigger).map(|b| b.name);
    }
    for (i, n) in SEL_CONTROLS.iter().enumerate() {
        e.sel[i] = c.button(n).map(|b| b.name);
    }
    for (name, r) in c.roles {
        if let RoleKind::Button(k @ 1..=3) = r.kind {
            if (1..=2).contains(&r.player) {
                if let Some(b) = c.button(name) {
                    e.btn[r.player as usize - 1][k as usize - 1] = Some(b.name);
                }
            }
        }
    }
    e
}

/// The extra control signals (`input.start2`, `input.fire1`,
/// `input.p1.btn1` and so on) that a game's controls have, by name.
pub fn control_signals_of(c: &crate::Controls) -> Vec<&'static str> {
    let e = extra_controls(c);
    let mut v = Vec::new();
    if e.start2.is_some() {
        v.push("input.start2");
    }
    for (i, n) in ["input.fire1", "input.fire2"].into_iter().enumerate() {
        if e.fire[i].is_some() {
            v.push(n);
        }
    }
    for (i, n) in ["input.sel1", "input.sel2"].into_iter().enumerate() {
        if e.sel[i].is_some() {
            v.push(n);
        }
    }
    const BTN: [[&str; 3]; 2] =
        [["input.p1.btn1", "input.p1.btn2", "input.p1.btn3"], ["input.p2.btn1", "input.p2.btn2", "input.p2.btn3"]];
    for (row, names) in e.btn.iter().zip(BTN) {
        for (b, n) in row.iter().zip(names) {
            if b.is_some() {
                v.push(n);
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
