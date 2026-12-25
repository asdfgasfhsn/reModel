//! What a game's page says of how far each title is, in a sentence a player
//! can use: from `docs/status.md` and `docs/games/`, one line or none. A
//! line is left out rather than guessed at.

/// The line for the title `id`, if there is one.
pub fn of(id: &str) -> Option<&'static str> {
    Some(match id {
        "bel" => "Playable with sound: two mounted guns, attract mode and the first mission.",
        "daytona" => {
            "Playable with sound: every course starts and runs. No full 8-lap race has been finished in testing."
        }
        "desert" => "Playable with sound: attract mode, mission select and driving.",
        "doa" => "Playable with sound: character select and fights through rounds.",
        "dynabb97" => "Playable with sound: team and pitcher select, batting, pitching and fielding.",
        "dynamcop" => "Playable with sound: player and mission select, and the first mission's fights.",
        "fvipers" => "Playable with sound: character select and fights through rounds.",
        "gunblade" => "Playable with sound: mission select and the first area with the mounted gun.",
        "hotd" => "Playable with sound: aim with the mouse, touch or a gamepad stick.",
        "indy500" => "Playable with sound: course and gearbox select, rolling start and races.",
        "lastbrnx" => "Playable with sound: character select and fights.",
        "manxtt" => "Playable with sound: both courses, to the end of the clock. No lap has been finished in testing.",
        "motoraid" => "Playable with sound: the first stage of a Championship and into the second.",
        "overrev" | "overrevb" => "Playable with sound: mode, car and gearbox select, and races.",
        "pltkids" => "Playable with sound: the first stage to its boss, and continue.",
        "rchase2" => "Playable with sound: mode select and the first stage.",
        "schamp" => "Playable with sound: character select and fights through rounds and replays.",
        "segawski" => "Playable with sound: player and course select.",
        "sgt24h" => "Playable with sound: course, car and gearbox select, and races.",
        "skisuprg" => "Playable with its own controls.",
        "skytargt" => "Playable with sound: fighter select, the carrier launch and the first mission to its boss.",
        "srallyc" => "Playable with sound: car and course select, and races from the Desert stage on.",
        "stcc" => "Playable with sound and music: car and gearbox select, name entry and races.",
        "topskatr" => "Playable with sound: attract mode, coin-up and play.",
        "vcop" => "Playable with sound: aim with the mouse, touch or a gamepad stick.",
        "vcop2" => "Playable with sound: all three stages, one or two guns.",
        "vf2" => "Playable: character select and fights round after round.",
        "von" => "Playable with sound: machine select and the first mission.",
        "vstriker" => "Playable with sound: team select and a match.",
        "waverunr" => "Playable with sound: course select and races to game over.",
        "zerogun" => "Playable with sound: fighter select and the first mission.",
        _ => return None,
    })
}
