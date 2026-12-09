//! How a game's operator (test) menu is moved around, which the player's
//! operator mode needs to know (`docs/play.md`, "Operator (test) menu").
//!
//! On a cabinet the test menu is moved with the service button (next) and
//! the test button (choose), which most games read. A few move with their
//! own controls instead. Kept as data here, by title, so the player's
//! screens and tests never name a game.

/// How a game's test menu is navigated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorNav {
    /// The service button steps to the next item and the test button
    /// chooses: the player's operator mode puts them on the pad's d-pad down
    /// and A.
    ServiceTest,
    /// The game's own controls: the stick and fire. The player's operator
    /// mode leaves the pad alone.
    Controls,
}

/// A game's operator menu: how it is moved, and what else the hint says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operator {
    pub nav: OperatorNav,
    /// Said after the hint, if the game needs it.
    pub note: Option<&'static str>,
}

/// Titles (the parent set's name) that move through the test menu with
/// their own controls: the Psikyo program, which reads the stick and fire
/// (from the operator-menu survey in issue #4, not re-checked one game at a
/// time here; `docs/play.md`).
const OWN_CONTROLS: &[&str] = &["zerogun", "pltkids"];

/// Titles whose test mode is only taken on some attract screens.
const TITLE_SCREEN: &[(&str, &str)] = &[("bel", "If nothing happens, try again from the title screen")];

/// The operator menu of `id` (a set or one of its versions).
pub fn of(id: &str) -> Operator {
    let title = crate::variants::title_of(id);
    Operator {
        nav: if OWN_CONTROLS.contains(&title) { OperatorNav::Controls } else { OperatorNav::ServiceTest },
        note: TITLE_SCREEN.iter().find(|(t, _)| *t == title).map(|(_, note)| *note),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_psikyo_games_use_their_own_controls() {
        for id in ["zerogun", "zeroguna", "pltkids"] {
            assert_eq!(of(id).nav, OperatorNav::Controls, "{id}");
        }
        for id in ["topskatr", "daytona", "vcop", "desert", "bel", "hotd"] {
            assert_eq!(of(id).nav, OperatorNav::ServiceTest, "{id}");
        }
    }

    #[test]
    fn only_bel_has_a_note() {
        for g in crate::games::ALL {
            assert_eq!(of(g.id).note.is_some(), g.id == "bel", "{}", g.id);
        }
    }

    #[test]
    fn every_title_named_is_a_game() {
        for t in OWN_CONTROLS.iter().chain(TITLE_SCREEN.iter().map(|(t, _)| t)) {
            assert!(crate::games::find(t).is_ok(), "{t}");
        }
    }
}
