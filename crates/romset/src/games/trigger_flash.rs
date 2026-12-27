//! The white flash a light-gun game shows for one frame when a trigger is
//! pulled, so that a real gun's light sensor sees the screen wherever it is
//! aimed. The player can leave it out (docs/play.md, "Trigger flash").
//!
//! The three games draw it the same way: plane A's window mask
//! (`0x0100C000`-`0x0100CBFF`) goes from all 0 to all 1 for one frame, which
//! shows its second map, one solid white tile everywhere, over the scene and
//! the plane's first map (the score, the bullets, the lives), both of which
//! are drawn as ever underneath. In the same step the game sets a counter of its own
//! to 4; it counts down in the frames after, with the mask back at 0
//! (docs/games/vcop.md, vcop2.md, hotd.md). The counter tells the flash from
//! any other use of the mask: `hotd` opens its story card with the same white
//! map, and leaves the counter alone.
//!
//! `bel`, `gunblade` and `rchase2` aim with potentiometers and have no flash.

/// Where a game keeps its flash's counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TriggerFlash {
    /// The counter in work RAM, and its size in bytes.
    pub counter: u32,
    pub bytes: usize,
}

impl TriggerFlash {
    /// The counter's value in the frame that is white.
    pub const SHOWING: u32 = 4;
}

const FLASHES: [(&str, TriggerFlash); 4] = [
    ("hotd", TriggerFlash { counter: 0x51_ef6c, bytes: 1 }),
    ("vcop", TriggerFlash { counter: 0x5b_1e50, bytes: 4 }),
    ("vcopa", TriggerFlash { counter: 0x5b_1e50, bytes: 4 }),
    ("vcop2", TriggerFlash { counter: 0x50_7200, bytes: 4 }),
];

/// `id`'s trigger flash; None for a game without one. A version of a game
/// needs an entry of its own (its variables may be elsewhere).
pub fn trigger_flash(id: &str) -> Option<TriggerFlash> {
    FLASHES.iter().find(|(game, _)| *game == id).map(|f| f.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_games_with_light_sensor_guns_have_one() {
        for game in crate::games::ALL {
            let flash = trigger_flash(game.id);
            let gun = game.controls.guns.iter().any(|g| matches!(g.source, crate::GunSource::Counters { .. }));
            assert_eq!(flash.is_some(), gun, "{}", game.id);
            if let Some(f) = flash {
                assert!((0x50_0000..0x60_0000).contains(&f.counter), "{}: work RAM", game.id);
            }
        }
        // Virtua Cop's Rev A has its variables where Rev B has.
        assert!(crate::games::find("vcopa").is_ok() && trigger_flash("vcopa") == trigger_flash("vcop"));
    }
}
