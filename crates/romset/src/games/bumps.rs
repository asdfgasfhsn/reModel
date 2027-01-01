//! Each game's bumps for the rumble (`crate::bumps`; docs/force-feedback.md,
//! section 6). Only what the game itself knows of a contact, found by
//! reading its code and running it; the evidence is in docs/games/<set>.md.
//! By the set's own id: another revision may have other addresses, and has
//! no list until that is checked (docs/force-feedback.md says which are).

use crate::bumps::{Bump, Bumps, Jolts, When, LIGHT};

/// The bumps of the game with this id.
pub fn bumps(id: &str) -> Bumps {
    match id {
        "indy500" => INDY500,
        "srallyc" | "srallycb" | "srallyp" => SRALLYC,
        "stcc" => STCC,
        "overrev" | "overrevb" => OVERREV,
        "sgt24h" => SGT24H,
        "rchase2" => RCHASE2,
        "motoraid" => MOTORAID,
        "desert" => DESERT,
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
    jolts: Jolts::Silent,
    and_while: &[],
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
    jolts: Jolts::Silent,
    and_while: &[],
};
const SPEED: Option<u32> = Some(0x20_b0b4);

/// Two timers set to 10 as the game plays the sound of a blow and counted
/// down: `0x20ACC8` for a wall, `0x20ACCC` for another car. A lighter touch
/// or a new one within the 10 frames sets nothing. No size is kept, so a
/// hard wall is told from a light one by the jolt in the force, which stays.
/// Both stay 0 in the attract loop. The race clock is no gate: it is 0 while
/// the car still rolls after time runs out.
const STCC: Bumps = Bumps {
    list: &[
        Bump { name: "wall", at: 0x20_acc8, size: 4, when: When::Starts, only_while: None, strength: LIGHT },
        Bump { name: "car", at: 0x20_accc, size: 4, when: When::Starts, only_while: None, strength: LIGHT },
    ],
    jolts: Jolts::Grade,
    and_while: &[],
};

/// `0x595A45` is 2 for the frame of any blow, a wall's or a car's.
/// `0x595A96` is how many frames a wall shakes the car (6 to 24 seen; from
/// the angle of the hit and the speed), counted down. Both happen in the attract
/// loop too, from its fourth minute, so one of two must say that the player
/// drives; both are 0 in the demos. `0x595CA5` is 1 in a race, until the car
/// stops rolling after time runs out, but stays 0 in Time Attack. The race
/// clock `0x595CE0` runs in both, but is 0 while the car still rolls, and
/// hits walls.
const OVERREV: Bumps = Bumps {
    list: &[
        Bump { name: "hit", at: 0x59_5a45, size: 1, when: When::Becomes(2), only_while: None, strength: LIGHT },
        Bump { name: "wall", at: 0x59_5a96, size: 1, when: When::Reaches(8), only_while: None, strength: 0.7 },
        Bump { name: "crash", at: 0x59_5a96, size: 1, when: When::Reaches(10), only_while: None, strength: 1.0 },
    ],
    jolts: Jolts::Silent,
    and_while: &[((0x59_5ca5, 1), 1, 1), ((0x59_5ce0, 1), 1, 255)],
};

/// For the player's car, the 14th of 14: `0x52C078` is what the game's own
/// steering force shakes for: 3 a wall on the left, 4 on the right, one
/// frame per touch; 5 another car, for 6 frames; 2 is grass. `0x52BB74` is
/// the sound the car starts: `0xA01208` is a wall at over 200 km/h, the
/// other wall sound (slower) is no more than the touch. All 0 in the
/// attract loop.
const SGT24H: Bumps = Bumps {
    list: &[
        Bump { name: "wall", at: 0x52_c078, size: 4, when: When::Becomes(3), only_while: None, strength: LIGHT },
        Bump { name: "wall", at: 0x52_c078, size: 4, when: When::Becomes(4), only_while: None, strength: LIGHT },
        Bump { name: "car", at: 0x52_c078, size: 4, when: When::Becomes(5), only_while: None, strength: LIGHT },
        Bump { name: "crash", at: 0x52_bb74, size: 4, when: When::Becomes(0xa0_1208), only_while: None, strength: 1.0 },
    ],
    jolts: Jolts::Silent,
    and_while: &[],
};

/// `0x501E70` is player 1's health, a byte, 208 when full; half of its falls
/// move nothing on the ride. `0x501EC8` runs the ride's motion scripts: script
/// n is 2n - 1 as it is asked for (again and again while a blast lasts) and
/// 2n while it plays. 1 throws the cart
/// about (a blast, some of the damage) and 3 shakes it; the others are the
/// track's bends and drops. `0x501F38` counts player 1's rides, one more
/// with each continue and 0 when they are not playing: the pad is theirs, so
/// player 2's damage is not felt.
const RCHASE2: Bumps = Bumps {
    list: &[
        Bump {
            name: "damage",
            at: 0x50_1e70,
            size: 1,
            when: When::Falls(208),
            only_while: RIDING,
            strength: 5.0 / 7.0,
        },
        Bump { name: "jolt", at: 0x50_1ec8, size: 4, when: When::Becomes(1), only_while: RIDING, strength: LIGHT },
        Bump { name: "shake", at: 0x50_1ec8, size: 4, when: When::Becomes(5), only_while: RIDING, strength: LIGHT },
    ],
    jolts: Jolts::Silent,
    and_while: &[],
};
const RIDING: Option<u32> = Some(0x50_1f38);

/// `0x57BB6C`, a byte in the player's bike's record (`0x57B89C` on): bit 0 is
/// set in a frame that hits a wall, bits 1 to 4 hold the number of a bike it
/// touches. The word `0x517A80` is 1 in a game and 4 in the attract race,
/// whose own bikes use this memory with the clock standing at 1200;
/// `0x517BC0` is that clock, 0 as the bike is chosen. The game sends its
/// board nothing.
const MOTORAID: Bumps = Bumps {
    list: &[
        Bump {
            name: "wall",
            at: 0x57_bb6c,
            size: 1,
            when: When::Sets(1),
            only_while: Some(0x51_7bc0),
            strength: 4.0 / 7.0,
        },
        Bump {
            name: "bike",
            at: 0x57_bb6c,
            size: 1,
            when: When::Sets(0x1e),
            only_while: Some(0x51_7bc0),
            strength: LIGHT,
        },
    ],
    jolts: Jolts::Silent,
    and_while: &[((0x51_7a80, 2), 1, 1)],
};

/// `0x500494` is the tank's armour, 400 when full: a shot takes 5 to 8, a
/// heavy one 50. The byte at `0x521288` is 1 on a mission, but 0 in
/// one until the player first moves, and 3 in attract, whose demo has armour
/// that goes down too. The game sends no board anything.
const DESERT: Bumps = Bumps {
    list: &[
        Bump { name: "hit", at: 0x50_0494, size: 2, when: When::Falls(400), only_while: None, strength: LIGHT },
        Bump {
            name: "heavy hit",
            at: 0x50_0494,
            size: 2,
            when: When::Loses(30),
            only_while: None,
            strength: 5.0 / 7.0,
        },
    ],
    jolts: Jolts::Silent,
    and_while: &[((0x52_1288, 1), 0, 1)],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The demos crash and are shot at too, in the same memory: what each
    /// game holds in a race and in its demo, read by running it.
    #[test]
    fn a_demo_is_not_felt() {
        for (id, hit, race, demo) in [
            ("overrev", (0x59_5a45, 0, 2), [(0x59_5ca5, 1); 2], [(0x59_5ca5, 0); 2]),
            ("overrev", (0x59_5a45, 0, 2), [(0x59_5ce0, 47); 2], [(0x59_5ce0, 0); 2]),
            ("motoraid", (0x57_bb6c, 0, 1), [(0x51_7a80, 1), (0x51_7bc0, 900)], [(0x51_7a80, 4), (0x51_7bc0, 1200)]),
            ("desert", (0x50_0494, 400, 350), [(0x52_1288, 0); 2], [(0x52_1288, 3); 2]),
        ] {
            for (state, felt) in [(race, true), (demo, false)] {
                let mut r = crate::bumps::BumpReader::new(bumps(id));
                let mut frame = |v: u32| {
                    r.frame(|at, _| {
                        Some(if at == hit.0 { v } else { state.iter().find(|s| s.0 == at).map_or(0, |s| s.1) })
                    })
                };
                assert_eq!(frame(hit.1), None);
                assert_eq!(frame(hit.2).is_some(), felt, "{id} {state:?}");
            }
        }
    }

    /// Lists are for sets that exist and rumble, and hold sane entries.
    #[test]
    fn lists_belong_to_games_that_rumble() {
        let all = || crate::games::ALL.iter().chain(crate::games::IN_PROGRESS);
        for id in [
            "srallyc", "srallycb", "srallyp", "indy500", "stcc", "overrev", "overrevb", "sgt24h", "rchase2",
            "motoraid", "desert",
        ] {
            assert!(crate::games::find(id).is_ok_and(|g| g.force_feedback.is_some()), "{id}");
            assert!(!bumps(id).list.is_empty(), "{id}");
        }
        for g in all() {
            for b in bumps(g.id).list {
                assert!([1, 2, 4].contains(&b.size) && b.at % b.size as u32 == 0, "{} {}", g.id, b.name);
                assert!(b.strength > 0.0 && b.strength <= 1.0, "{} {}", g.id, b.name);
                // A race being set up clears the game's memory. To a count of
                // frames that is a hit, so it needs a gate; for the others
                // going to 0 must not be one, and then none is needed.
                match b.when {
                    When::Restarts(_) => assert!(b.only_while.is_some(), "{} {}", g.id, b.name),
                    When::Becomes(v) | When::Reaches(v) | When::Falls(v) | When::Sets(v) | When::Loses(v) => {
                        assert!(v > 0, "{} {}", g.id, b.name)
                    }
                    When::Starts => {}
                }
            }
        }
        for id in ["indy500d", "indy500to", "stcca", "stccb"] {
            assert_eq!(bumps(id), Bumps::NONE, "{id}: another build, other addresses");
        }
    }
}
