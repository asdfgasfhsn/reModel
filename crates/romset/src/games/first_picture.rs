//! How many frames from power-on until a game shows its first picture: the
//! board's black and blue screens, its checks and its settings text come
//! before. The player covers them when it starts a game
//! (docs/play.md, "Starting a game").
//!
//! Measured 2026-12-26 from `run` snapshots every 15 frames (`remodel run
//! STEPS 15`), from a blank EEPROM and, for the games that had a set-up one,
//! from that too, with the same result. A warning notice, a maker's logo or a
//! safety screen counts as a picture; black, a solid colour, "initializing",
//! network checks and settings listings do not.

/// The frame of `id`'s first picture, taking `parent`'s for a version with no
/// figure of its own (they were looked at and agree).
pub fn first_picture(id: &str, parent: Option<&str>) -> Option<u64> {
    let of = |id: &str| FRAMES.iter().find(|(game, _)| *game == id).map(|&(_, frame)| frame);
    of(id).or_else(|| parent.and_then(of))
}

const FRAMES: [(&str, u64); 33] = [
    ("bel", 135),
    ("daytona", 195),
    ("desert", 735),
    ("doa", 105),
    ("dynabb97", 105),
    ("dynamcop", 240),
    ("fvipers", 75),
    ("gunblade", 135),
    ("hotd", 165),
    ("indy500", 690),
    ("lastbrnx", 150),
    ("manxtt", 60),
    ("motoraid", 75),
    ("overrev", 495),
    ("pltkids", 225),
    ("rchase2", 720),
    ("schamp", 135),
    ("segawski", 450),
    ("sgt24h", 495),
    ("skisuprg", 165),
    ("skytargt", 150),
    ("srallyc", 330),
    ("stcc", 30),
    ("topskatr", 405),
    ("topskatrj", 135),
    ("vcop", 165),
    ("vcop2", 105),
    ("vf2", 60),
    ("von", 525),
    ("vonj", 495),
    ("vstriker", 300),
    ("waverunr", 525),
    ("zerogun", 240),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_title_has_a_figure_and_versions_take_their_parents() {
        for game in crate::games::ALL {
            let frame = first_picture(game.id, game.parent);
            assert!(frame.is_some(), "{}", game.id);
            // (The player's cover gives up at 20 s.)
            assert!(frame.unwrap() < 20 * 57, "{}", game.id);
        }
        assert_eq!(first_picture("vf2o", Some("vf2")), Some(60));
        assert_eq!(first_picture("topskatrj", Some("topskatr")), Some(135));
        assert_eq!(first_picture("nothing", None), None);
    }
}
