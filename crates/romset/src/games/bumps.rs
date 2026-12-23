//! Each game's bumps for the rumble (`crate::bumps`; docs/force-feedback.md,
//! section 6). Only what the game itself knows of a contact, found by
//! reading its code and running it; the evidence is in docs/games/<set>.md.
//! By the set's own id: another revision may have other addresses, and has
//! no list until that is checked (docs/force-feedback.md says which are).

use crate::bumps::{Bump, Bumps, When, LIGHT};

/// The bumps of the game with this id.
pub fn bumps(id: &str) -> Bumps {
    match id {
        "indy500" => INDY500,
        "srallyc" | "srallycb" | "srallyp" => SRALLYC,
        _ => Bumps::NONE,
    }
}

/// `0x5440B0` is 1 while the player's car touches another (`0xAC230`), and
/// the game sends nothing for it. Walls are in its commands. `0x5EE634` is
/// the race clock, 0 outside a race.
const INDY500: Bumps = Bumps {
    list: &[Bump {
        name: "car",
        at: 0x54_40b0,
        size: 4,
        when: When::Starts,
        only_while: Some(0x5e_e634),
        strength: LIGHT,
    }],
    no_jolts: true,
};

/// Every new touch of a wall or bank sets `0x2142C8` to 1, however light; a
/// hard one goes on to a crash command, which is felt on top. `0x21396C` is
/// set when it touches again within half a second (rubbing). `0x20AFA4`
/// counts the frames since the player's car last bumped another; the game
/// sends nothing for it. `0x20B0B4` is the speed, 0 as a stage is set up.
const SRALLYC: Bumps = Bumps {
    list: &[
        Bump { name: "wall", at: 0x21_42c8, size: 4, when: When::Becomes(1), only_while: SPEED, strength: LIGHT },
        Bump { name: "rub", at: 0x21_396c, size: 4, when: When::Starts, only_while: SPEED, strength: LIGHT },
        Bump { name: "car", at: 0x20_afa4, size: 4, when: When::Restarts(30), only_while: SPEED, strength: LIGHT },
    ],
    no_jolts: true,
};
const SPEED: Option<u32> = Some(0x20_b0b4);

#[cfg(test)]
mod tests {
    use super::*;

    /// Lists are for sets that exist and rumble, and hold sane entries.
    #[test]
    fn lists_belong_to_games_that_rumble() {
        let all = || crate::games::ALL.iter().chain(crate::games::IN_PROGRESS);
        for id in ["srallyc", "srallycb", "srallyp", "indy500"] {
            assert!(crate::games::find(id).is_ok_and(|g| g.force_feedback.is_some()), "{id}");
            assert!(!bumps(id).list.is_empty(), "{id}");
        }
        for g in all() {
            for b in bumps(g.id).list {
                assert!([1, 2, 4].contains(&b.size) && b.at % b.size as u32 == 0, "{} {}", g.id, b.name);
                assert!(b.strength > 0.0 && b.strength <= 1.0 && b.only_while.is_some(), "{} {}", g.id, b.name);
            }
        }
        assert_eq!(bumps("indy500d"), Bumps::NONE, "another build, other addresses");
    }
}
