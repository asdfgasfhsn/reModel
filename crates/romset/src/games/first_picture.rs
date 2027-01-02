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
    let of = |id: &str| FRAMES.iter().chain(&MODEL3).find(|(game, _)| *game == id).map(|&(_, frame)| frame);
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

/// The Model 3 titles', measured 2026-12-28 the same way on the board model
/// (`make m3-ram-show` pictures every 15 frames, a new cabinet, no input). The
/// linked racers (`scud`, `daytona2`, `lemans24`) from a new cabinet set to
/// stand alone, as the player sets one (`kept::alone`, its kept file passed
/// with `KEPT=`): run plain they stand as linked masters or slaves and wait on
/// the network (`lemans24` at its network check past frame 1500).
const MODEL3: [(&str, u64); 22] = [
    // The warning notice (2026-12-30; the stray shapes from 195 are not one).
    ("bass", 345),
    // The warning notice, after their own I/O board's checks and `MACHINE
    // INITIALIZE` (text on black from 255). Past the cover's 20 seconds: it
    // stays up to here all the same (`play::starting::limit`, 2026-12-31).
    ("bassdx", 1350),
    ("getbass", 1350),
    // The Japanese warning notice (Power Edition's two frames after the first's).
    ("dayto2pe", 255),
    ("daytona2", 240),
    // The title (`ecaj`'s warning notice at the same frame; the board
    // check's text before it is not one, nor the stray polygons at 120).
    ("eca", 555),
    // The title, sooner than the other versions' (2026-12-30).
    ("ecap", 375),
    // The warning notice, after "ONE PROCESSOR DETECTED" from frame 165 (`fvipers2o` the same).
    ("fvipers2", 255),
    // Its attract (the boot's board message and stray polygons before it are not one).
    ("harley", 375),
    // The warning notice, after "Initializing Lemans System now" from frame 225.
    ("lemans24", 855),
    // The warning notice (2026-12-30).
    ("lostwsga", 135),
    // The warning notice, after its own gun board's check text from 75 (2026-12-30).
    ("oceanhun", 180),
    // The licence notice (BPR), a notice as a warning is; stray polygons from 240
    // are not one. Its attract follows at 615.
    ("scud", 390),
    // The Japanese versions' warning notice, sooner than the export set's notice.
    ("scuda", 225),
    ("scudj", 225),
    ("scudplus", 225),
    ("scudplusa", 225),
    // The warning notice, after its network board's stand-alone text from
    // 150 (2026-12-30).
    ("skichamp", 300),
    // The SEGA logo.
    ("srally2", 420),
    // The SEGA logo, after the force feedback lever's set-up text from 135
    // (2026-12-30).
    ("swtrilgy", 285),
    // The warning notice.
    ("vf3a", 270),
    // The SEGA logo (the stray polygons at 120 are not one).
    ("vs2", 420),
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
        // A Model 3 version takes its title's too.
        assert_eq!(first_picture("vf3", Some("vf3a")), Some(270));
        // Unless it was found to differ.
        assert_eq!(first_picture("scuda", Some("scud")), Some(225));
    }
}
