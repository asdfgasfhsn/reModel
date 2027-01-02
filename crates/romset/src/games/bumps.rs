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
        // Model 3's.
        "srally2" => SRALLY2,
        "eca" | "ecau" | "ecaj" => ECA,
        "ecap" => ECAP,
        "dirtdvls" => DIRTDVLS,
        "harley" | "harleya" => HARLEY,
        "harleyb" => HARLEYB,
        "magtruck" => MAGTRUCK,
        // (Their bumps are in their drive board's bytes; this says when they
        // are driven.)
        "scud" | "scuda" | "scudplus" => SCUD,
        "scudj" => SCUDJ,
        "daytona2" | "dayto2pe" => DAYTONA2,
        "lemans24" => LEMANS24,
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

/// Model 3 from here on: big-endian words, as its PowerPC reads them.
///
/// `0x1353D4` counts the frames since the game last played a wall's sound: it
/// goes back to 0 when a wall pushes the car and it has passed 60, so once in
/// 61 frames along one. `0x1353D0` is the same for another car. `0x2242FC` and
/// `0x224310` are a wall's push to either side in this frame, `f32`s: 0.02 to
/// 0.06 along one, 0.08 and up a hit, 0.217 one at 200 km/h. `0x22CF80` is 1 in
/// a stage and 2 once time is up with the car still rolling; 0 in attract.
/// The speed is `0x22F3A8`.
const SRALLY2: Bumps = Bumps {
    list: &[
        Bump { name: "wall", at: 0x13_53d4, size: 4, when: When::Restarts(60), only_while: SPEED2, strength: LIGHT },
        Bump { name: "car", at: 0x13_53d0, size: 4, when: When::Restarts(60), only_while: SPEED2, strength: LIGHT },
        push(0x22_42fc, "hit", 0.07, 0.7),
        push(0x22_4310, "hit", 0.07, 0.7),
        push(0x22_42fc, "crash", 0.14, 1.0),
        push(0x22_4310, "crash", 0.14, 1.0),
    ],
    jolts: Jolts::Silent,
    and_while: &[((0x22_cf80, 4), 1, 2)],
};
const SPEED2: Option<u32> = Some(0x22_f3a8);

const fn push(at: u32, name: &'static str, size: f32, strength: f32) -> Bump {
    Bump { name, at, size: 4, when: When::Surges(size.to_bits()), only_while: None, strength }
}

/// `0x2AC150`, an `f32`, is the size of a blow to the ambulance, for the two
/// or three frames it lasts, and 0 otherwise: to 0.2 a scrape, 1 and up a hit
/// that takes 20 km/h or more off it. `0x2AC0C8` is 6 while a case is driven,
/// and not in attract.
const ECA: Bumps = Bumps {
    list: &[
        push(0x2a_c150, "scrape", 0.05, LIGHT),
        push(0x2a_c150, "hit", 0.4, 0.7),
        push(0x2a_c150, "crash", 1.2, 1.0),
    ],
    jolts: Jolts::Silent,
    and_while: &[((0x2a_c0c8, 4), 6, 6)],
};

/// `ECA`'s words in the prototype, `0x23160` on. The gate there was read by
/// running it; the blow is taken from the block's shift and is unconfirmed.
const ECAP: Bumps = Bumps {
    list: &[
        push(0x2c_f2b0, "scrape", 0.05, LIGHT),
        push(0x2c_f2b0, "hit", 0.4, 0.7),
        push(0x2c_f2b0, "crash", 1.2, 1.0),
    ],
    jolts: Jolts::Silent,
    and_while: &[((0x2c_f228, 4), 6, 6)],
};

/// The byte at `0x261E50` counts the frames since the player's buggy last
/// touched anything (1 in the frame it does, and for as long as it does),
/// up to 29 and back to 0: it blinks the cabinet's lamps. No size: another
/// car's blows come from the drive board's bytes as well, with theirs. Still
/// 0 in attract. The halfword at `0x21B048` is 1 from GO! to time up (the
/// frames the board is told `0xC7` and `0xC9`) and 3 elsewhere.
const DIRTDVLS: Bumps = Bumps {
    list: &[Bump {
        name: "wall",
        at: 0x26_1e50,
        size: 1,
        when: When::Becomes(1),
        only_while: None,
        strength: 4.0 / 7.0,
    }],
    jolts: Jolts::Silent,
    and_while: &[((0x21_b048, 2), 1, 1)],
};

/// The speed on the clock in km/h, a halfword: brakes take 1 to 3 off it in a
/// frame, a wall or a car from 7 to 66. The byte at `0x20C5C3` is 5 on a ride
/// and 0 elsewhere, attract included.
const HARLEY: Bumps = Bumps {
    list: &[loses(0x22_7b02, "hit", 7, 0.6), loses(0x22_7b02, "crash", 25, 1.0)],
    jolts: Jolts::Silent,
    and_while: &[((0x20_c5c3, 1), 5, 5)],
};

/// `HARLEY`'s words, 8 bytes on.
const HARLEYB: Bumps = Bumps {
    list: &[loses(0x22_7b0a, "hit", 7, 0.6), loses(0x22_7b0a, "crash", 25, 1.0)],
    jolts: Jolts::Silent,
    and_while: &[((0x20_c5cb, 1), 5, 5)],
};

const fn loses(at: u32, name: &'static str, much: u32, strength: f32) -> Bump {
    Bump { name, at, size: 2, when: When::Loses(much), only_while: None, strength }
}

/// The race clock, a word that counts down from the start to -1: as a race
/// starts and ends the drive board is told `0xC7` and `0xC8` or `0xC9`, within
/// 6 frames of it in every run. 0 in attract.
const SCUD: Bumps = Bumps { and_while: &[((0x10_4010, 4), 1, 0xffff_fffe)], ..Bumps::NONE };
const SCUDJ: Bumps = Bumps { and_while: &[((0x10_2010, 4), 1, 0xffff_fffe)], ..Bumps::NONE };
const DAYTONA2: Bumps = Bumps { and_while: &[((0x10_5010, 4), 1, 0xffff_fffe)], ..Bumps::NONE };

/// The seconds left of the race, an `f32` over 0 from its start to time up.
const LEMANS24: Bumps = Bumps { and_while: &[((0x17_fd70, 4), 1, f32::INFINITY.to_bits() - 1)], ..Bumps::NONE };

/// `0x7F8` is the byte the game sends its motors' board: 1 for the 5 to 8
/// frames of a crash (and through the scene before `GO!`, one tap here); 3
/// as it starts and at the end. Never 1 in attract.
const MAGTRUCK: Bumps = Bumps {
    list: &[Bump { name: "crash", at: 0x7f8, size: 1, when: When::Becomes(1), only_while: None, strength: 5.0 / 7.0 }],
    jolts: Jolts::Silent,
    and_while: &[],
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
        let m3 = ["srally2", "eca", "ecau", "ecaj", "ecap", "dirtdvls", "harley", "harleya", "harleyb", "magtruck"];
        for id in m3 {
            assert!(crate::games::m3_force_feedback(id).is_some() && !bumps(id).list.is_empty(), "{id}");
        }
        for id in all().map(|g| g.id).chain(m3) {
            for b in bumps(id).list {
                assert!([1, 2, 4].contains(&b.size) && b.at % b.size as u32 == 0, "{} {}", id, b.name);
                assert!(b.strength > 0.0 && b.strength <= 1.0, "{} {}", id, b.name);
                // A race being set up clears the game's memory. To a count of
                // frames that is a hit, so it needs a gate; for the others
                // going to 0 must not be one, and then none is needed.
                match b.when {
                    When::Restarts(_) => assert!(b.only_while.is_some(), "{} {}", id, b.name),
                    When::Becomes(v) | When::Reaches(v) | When::Falls(v) | When::Sets(v) | When::Loses(v) => {
                        assert!(v > 0, "{} {}", id, b.name)
                    }
                    When::Surges(v) => assert!(f32::from_bits(v) > 0.0, "{} {}", id, b.name),
                    When::Starts => {}
                }
            }
        }
        for id in ["indy500d", "indy500to", "stcca", "stccb"] {
            assert_eq!(bumps(id), Bumps::NONE, "{id}: another build, other addresses");
        }
    }

    /// A Model 3 game that sends its steering force on every frame sends the
    /// road's shake in it: its jolts are no hits.
    #[test]
    fn a_force_that_shakes_by_itself_is_not_a_hit() {
        for e in crate::games::model3::SETS {
            if crate::games::m3_force_feedback(e.id) == Some(crate::FfProtocol::Rally2) {
                assert!(bumps(e.id).jolts == Jolts::Silent && !bumps(e.id).list.is_empty(), "{}", e.id);
            }
        }
    }

    /// `srally2` along a wall, as a run of it had them (frame, count, push),
    /// then into one at 200 km/h: a tap a second, and the hit whole.
    #[test]
    fn srally2_s_wall() {
        let mut r = crate::bumps::BumpReader::new(bumps("srally2"));
        let mut frame = |stage: u32, count: u32, push: f32| {
            let ram =
                [(0x22_cf80, stage), (0x22_f3a8, 20f32.to_bits()), (0x13_53d4, count), (0x22_4310, push.to_bits())];
            r.frame(|at, _| Some(ram.iter().find(|w| w.0 == at).map_or(0, |w| w.1))).map(|b| (b.name, b.strength))
        };
        assert_eq!(frame(1, 900, 0.0), None);
        assert_eq!(frame(1, 0, 0.03), Some(("wall", LIGHT)));
        for k in 1..=60 {
            assert_eq!(frame(1, k, -0.04), None, "the same wall");
        }
        assert_eq!(frame(1, 0, -0.04), Some(("wall", LIGHT)));
        assert_eq!(frame(1, 1, -0.09), Some(("hit", 0.7)));
        frame(1, 2, 0.0);
        assert_eq!(frame(1, 3, 0.217), Some(("crash", 1.0)));
        frame(0, 4, 0.0);
        assert_eq!(frame(0, 5, 0.217), None, "attract");
    }
}
