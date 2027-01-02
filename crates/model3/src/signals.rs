//! What the bezel surround reads of a Model 3 board
//! (`romset::signal_port`, docs/bezels-reference.md, "Surround layers"):
//! the work RAM as its PowerPC sees it, big-endian; the one lamps port
//! (`inputs::LAMPS`, 0x14 from the control latch) as the output register
//! of that number; and the player's controls as the board's switches and
//! dials hold them. The game's tables are `romset::games::m3_signals_text`.
//! Display only: nothing here writes, and nothing is a part of the
//! machine's state.

use crate::bus::{Bus, RAM_SIZE};
use crate::controls::{Control, Kind};
use crate::inputs::{self, Inputs};
use romset::signal_port::{ControlSignals, SignalPort};

/// Which of the set's controls the surround's control signals are
/// (`romset::signal_port::ControlSignals`), found once by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Controls {
    start: Option<Control>,
    start2: Option<Control>,
    view: [Option<Control>; 4],
    gas: Option<Control>,
    fire: [Option<Control>; 2],
    btn: [[Option<Control>; 3]; 2],
    /// Either coin slot's switch (`input.coin`, as Model 2's either slot).
    coin: [Option<Control>; 2],
}

impl Controls {
    /// The controls of set `set` (`controls::of`) the signals read.
    /// `input.pN.btnK` is as on a Model 2 board (`signal_port::ExtraControls`):
    /// of the buttons the set's roles list as buttons
    /// (`romset::games::model3_controls`), the one on bit K - 1 of player
    /// N's own byte of switches. `input.fireN` is player N's `trigger`
    /// (`lostwsga`'s gun, `lamachin`'s mounted ones); a Model 3 set has no
    /// `selleft` or `selright`.
    pub fn of(set: &str) -> Controls {
        let all = crate::controls::of(set);
        let find = |name: &str, player: u8| all.iter().find(|c| c.name == name && c.player == player).copied();
        let roles = romset::games::model3_controls::of(set).roles;
        let is_button = |name: &str| {
            roles.iter().any(|(n, r)| *n == name && matches!(r.kind, romset::controls::RoleKind::Button(_)))
        };
        let mut btn = [[None; 3]; 2];
        for c in all.iter().filter(|c| is_button(c.name) && (1..=2).contains(&c.player)) {
            if let Kind::Switch(byte, bits) = c.kind {
                let k = bits.trailing_zeros() as usize;
                if byte == 1 + c.player as usize && bits.count_ones() == 1 && k < 3 {
                    btn[c.player as usize - 1][k] = Some(*c);
                }
            }
        }
        Controls {
            start: find("start", 1),
            start2: find("start", 2),
            view: [find("view1", 1), find("view2", 1), find("view3", 1), find("view4", 1)],
            gas: find("accelerator", 1).filter(|c| matches!(c.kind, Kind::Pedal(..))),
            fire: [find("trigger", 1), find("trigger", 2)],
            btn,
            coin: [find("coin", 1), find("coin", 2)],
        }
    }
}

/// How far `control` is held in `inputs`, 0 let go to 1 held or pressed
/// down (`controls::set` the other way round); a wheel's or a gun's aim
/// from -1 to 1.
pub fn amount(inputs: &Inputs, control: &Control) -> f32 {
    match control.kind {
        Kind::Switch(byte, bits) => {
            let held = [inputs.cabinet, inputs.board, inputs.first, inputs.second, inputs.dips];
            held.get(byte).is_some_and(|b| b & bits == bits) as u8 as f32
        }
        Kind::Pedal(dial, let_go, down) => {
            let (a, b) = (f32::from(let_go), f32::from(down));
            let v = f32::from(inputs.dials[dial]);
            if a == b {
                0.0
            } else {
                ((v - a) / (b - a)).clamp(0.0, 1.0)
            }
        }
        Kind::Wheel(dial, sight) | Kind::Aim(dial, sight) => sight.amount(inputs.dials[dial]),
    }
}

/// The bezel surround reads a Model 3 board through its work RAM, its
/// lamps port and its controls.
impl SignalPort for Bus {
    /// The work RAM from 0, as the PowerPC sees it (the tables' addresses
    /// are where it keeps its variables; nothing else is offered).
    fn signal_ram(&self, addr: u32, len: usize) -> Option<&[u8]> {
        let a = addr as usize;
        let end = a.checked_add(len).filter(|e| *e <= RAM_SIZE)?;
        self.ram.get(a..end)
    }

    /// The lamps port (`inputs::LAMPS`, the tables' REG 0x14) as the game
    /// last wrote it; the board has no other output register.
    fn signal_output(&self, reg: usize) -> Option<u8> {
        (reg == inputs::LAMPS as usize).then_some(self.inputs.lamps)
    }

    fn signal_controls(&self) -> ControlSignals {
        let c = &self.signal_controls;
        let at = |c: &Option<Control>| c.as_ref().map(|c| amount(&self.inputs, c));
        ControlSignals {
            start: at(&c.start).unwrap_or(0.0),
            view: c.view.map(|v| at(&v).unwrap_or(0.0)),
            gas: at(&c.gas),
            start2: at(&c.start2),
            fire: c.fire.map(|f| at(&f)),
            btn: c.btn.map(|row| row.map(|b| at(&b))),
            sel: [None, None],
            coin: c.coin.iter().filter_map(at).reduce(f32::max),
        }
    }

    /// The PowerPC keeps its words most significant byte first.
    fn big_endian(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::Roms;

    fn bus(set: &str) -> Bus {
        let mut roms = Roms::program_only(vec![0; 8]);
        roms.set = set.to_string();
        Bus::new(roms)
    }

    /// The RAM from 0 to its end, nothing past it, nothing that wraps.
    #[test]
    fn the_ram_reads_as_the_powerpc_sees_it_and_nothing_else() {
        let mut b = bus("scud");
        b.ram[0x18111a..0x18111c].copy_from_slice(&[0x01, 0x09]);
        assert_eq!(b.signal_ram(0x18111a, 2), Some(&[0x01, 0x09][..]));
        assert!(b.big_endian());
        assert!(b.signal_ram(RAM_SIZE as u32 - 4, 4).is_some());
        assert!(b.signal_ram(RAM_SIZE as u32 - 3, 4).is_none(), "off the end of the RAM");
        assert!(b.signal_ram(crate::bus::RAM2, 4).is_none(), "the RAM at 0xF00C0000 is not offered");
        assert!(b.signal_ram(u32::MAX, 4).is_none());
    }

    /// The lamps port is register 0x14, the byte the game last wrote there.
    #[test]
    fn the_lamps_port_is_register_0x14() {
        let mut b = bus("scud");
        assert_eq!(b.signal_output(0x14), Some(0));
        b.inputs.write(inputs::LAMPS, 0xa8);
        assert_eq!(b.signal_output(0x14), Some(0xa8));
        assert_eq!(b.signal_output(0x10), None);
        assert_eq!(b.signal_output(5), None);
    }

    /// The controls as the switches and dials hold them.
    #[test]
    fn the_controls_read_as_the_board_holds_them() {
        let mut b = bus("scud");
        let all = crate::controls::of("scud");
        crate::controls::at_rest(&mut b.inputs, &all);
        let idle = b.signal_controls();
        assert_eq!((idle.start, idle.view, idle.gas, idle.start2), (0.0, [0.0; 4], Some(0.0), Some(0.0)));
        assert_eq!((idle.fire, idle.btn, idle.sel), ([None; 2], [[None; 3]; 2], [None; 2]));
        let by = |n: &str| all.iter().find(|c| c.name == n && c.player == 1).unwrap();
        crate::controls::set(&mut b.inputs, by("accelerator"), 0.5);
        crate::controls::set(&mut b.inputs, by("view3"), 1.0);
        crate::controls::set(&mut b.inputs, by("start"), 1.0);
        let held = b.signal_controls();
        assert!((held.gas.unwrap() - 0.5).abs() < 0.01, "{:?}", held.gas);
        assert_eq!((held.start, held.view), (1.0, [0.0, 0.0, 1.0, 0.0]));
        // A gear lever's place is not a view button (gear 1 closes 0x50 of the same byte).
        crate::controls::set(&mut b.inputs, by("view3"), 0.0);
        crate::controls::set(&mut b.inputs, by("gear1"), 1.0);
        assert_eq!(b.signal_controls().view, [0.0; 4]);
    }

    /// A fighter's buttons by their bits, both players', as a Model 2
    /// fighter's: punch, kick, guard; the fourth (escape) has no signal.
    #[test]
    fn a_fighters_buttons_are_their_bits() {
        let mut b = bus("vf3a");
        let all = crate::controls::of("vf3a");
        let by = |n: &str, p: u8| all.iter().find(|c| c.name == n && c.player == p).unwrap();
        assert_eq!(b.signal_controls().btn, [[Some(0.0); 3]; 2]);
        assert_eq!(b.signal_controls().gas, None);
        crate::controls::set(&mut b.inputs, by("kick", 2), 1.0);
        crate::controls::set(&mut b.inputs, by("escape", 1), 1.0);
        assert_eq!(b.signal_controls().btn, [[Some(0.0); 3], [Some(0.0), Some(1.0), Some(0.0)]]);
        crate::controls::set(&mut b.inputs, by("punch", 1), 1.0);
        assert_eq!(b.signal_controls().btn[0], [Some(1.0), Some(0.0), Some(0.0)]);
        // Each set's names, as the Model 2 fighters' (`signal_port`'s test).
        let names = |set: &str| Controls::of(set).btn[0].map(|b| b.map_or("", |c| c.name));
        assert_eq!(names("vf3a"), ["punch", "kick", "guard"]);
        assert_eq!(names("fvipers2"), ["punch", "kick", "guard"]);
        assert_eq!(names("vs2"), ["longpass", "shoot", "shortpass"]);
        assert_eq!(names("spikeout"), ["beat", "charge", "shift"]);
        // A gun's trigger is its fire.
        let gun = Controls::of("lostwsga");
        assert_eq!(gun.fire.map(|f| f.map(|c| (c.name, c.player))), [Some(("trigger", 1)), Some(("trigger", 2))]);
    }
}
