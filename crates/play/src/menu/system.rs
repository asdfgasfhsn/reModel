//! What the settings screen and the menu know about the system and the
//! controllers: the folders, what a page of defaults says about the games
//! that keep their own values, and the state of rumble.

use crate::settings::PICTURE_KEYS;

/// The folders System settings sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    /// Where the games' ROM sets are (`--rom`).
    Roms,
    /// Where texture packs are: `<folder>/<set>/texpack/`.
    Packs,
    /// Where photo mode's photos go: `<folder>/<set>/`.
    Photos,
}

/// The pages that list which games keep their own values.
pub const KEEP_PAGES: usize = 6;

/// The settings a page of System settings is, by `KEEP_PAGES` index
/// (Picture, Display, Motion, Sound, More, Steering and rumble): a game has its own
/// values for the page when its layer has any of them.
pub fn page_keys(page: usize) -> Vec<&'static str> {
    match page {
        0 => ["preset"].into_iter().chain(PICTURE_KEYS).chain(["shader"]).chain(crate::settings::SCREEN_KEYS).collect(),
        1 => ["wide", "hud_edges", "link_layout"].into_iter().chain(crate::settings::BEZEL_KEYS).collect(),
        2 => vec!["exact", "smooth", "run_ahead"],
        3 => vec!["sfx_db", "music_db", "link_audio"],
        4 => vec!["geo", "catalogue", "free_play", "net_delay"],
        _ => vec![
            "stick_dead",
            "stick_sens",
            "stick_curve",
            "pedal_dead",
            "pedal_sens",
            "pedal_curve",
            "steer_dead",
            "steer_sens",
            "steer_curve",
            "steer_smooth",
            "steer_feel",
            "steer_turn",
            "steer_back",
            "force_feedback",
            "ff_gain",
        ],
    }
}

/// What the Steering and rumble page's rumble rows say besides the settings: who
/// gets the rumble, and what the game sends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RumbleView {
    /// The pad the game's rumble goes to, when it can rumble; None: no
    /// connected controller can.
    pub pad: Option<RumblePad>,
    /// The game (its title, and whether it sends force feedback the player
    /// decodes); None: no game to speak of.
    pub game: Option<(String, bool)>,
    /// Test rumble is running.
    pub testing: bool,
}

/// The pad that gets the rumble.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RumblePad {
    pub name: String,
    /// The seat's number (from 1) when the pad has one; None: it is the
    /// last one used.
    pub player: Option<usize>,
}

/// What System settings' pages say besides the settings.
#[derive(Clone, Debug, Default)]
pub struct SystemView {
    /// The ROM folder, and how many games are in it.
    pub rom: String,
    pub games: usize,
    pub look: crate::look::Look,
    pub horizon: crate::horizon::Setting,
    pub startup: crate::starting::Setting,
    /// How much the menus move.
    pub motion: crate::kit::motion::Choice,
    /// The texture packs and photos folders chosen, and where they are
    /// without (the default); how many games have a pack folder.
    pub packs: Option<String>,
    pub packs_default: String,
    pub packs_found: usize,
    pub photos: Option<String>,
    pub photos_default: String,
    /// The titles of the games with their own values for each page
    /// (`page_keys` order).
    pub keepers: [Vec<String>; KEEP_PAGES],
    /// "Show experimental games" is on: the launcher lists the games not
    /// ready for release too.
    pub experimental: bool,
}

/// A Model 3 set as the rumble line names it: its launcher name, and
/// whether its force feedback is decoded (`romset::games::m3_force_feedback`).
pub fn m3_rumble_game(set: &str) -> (String, bool) {
    (romset::catalogue::display_name(set), romset::games::m3_force_feedback(set).is_some())
}

/// The help under System settings' "Show experimental games" row.
pub const EXPERIMENTAL_HELP: &str = "Lists the Model 3 games that are not ready for release yet too, marked \
                                     Experimental. They may stop or draw wrongly.";

impl SystemView {
    /// A page's footer: which games keep their own values for it.
    /// `page`: by [`page_keys`].
    pub fn keepers_note(&self, page: usize) -> String {
        keepers_text(&self.keepers[page])
    }

    /// The Picture page's: the same, for the picture.
    pub fn picture_note(&self) -> String {
        keepers_text(&self.keepers[0])
    }
}

/// "Top Skater keeps its own values for this page." and the like; with none
/// to name, "Used by every game without its own setting."
pub fn keepers_text(titles: &[String]) -> String {
    match titles {
        [] => "Used by every game without its own setting.".to_string(),
        [one] => format!("{one} keeps its own values for this page."),
        [a, b] => format!("{a} and {b} keep their own values for this page."),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more keep their own values for this page.", rest.len()),
    }
}

/// A typed path: without the quotes a pasted one may have, and `~` as the
/// home folder.
pub(crate) fn expand(text: &str) -> String {
    let text = text.trim();
    let text = ['"', '\''].iter().find_map(|&q| text.strip_prefix(q)?.strip_suffix(q)).unwrap_or(text);
    match (text.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest).display().to_string(),
        (None, Some(home)) if text == "~" => home.display().to_string(),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::settings::GameSettings;

    #[test]
    fn a_typed_path_may_be_quoted_or_start_at_home() {
        assert_eq!(super::expand(" \"/a b\" "), "/a b");
        assert_eq!(super::expand("'/a'"), "/a");
        assert_eq!(super::expand("\"/a"), "\"/a");
        if let Some(home) = dirs::home_dir() {
            assert_eq!(super::expand("~"), home.display().to_string());
            assert_eq!(super::expand("'~/x'"), home.join("x").display().to_string());
        }
    }

    #[test]
    fn rumble_settings_round_trip_through_the_file() {
        let mut g = GameSettings { force_feedback: crate::ff::Mode::Rumble, ff_gain: Some(60), ..Default::default() };
        let mut back = GameSettings::default();
        for k in ["force_feedback", "ff_gain"] {
            assert!(back.set(k, &g.get(k)), "{k}");
        }
        assert_eq!((back.force_feedback, back.ff_gain), (crate::ff::Mode::Rumble, Some(60)));
        g.ff_gain = None;
        assert_eq!(g.get("ff_gain"), "auto");
        assert!(back.set("ff_gain", &g.get("ff_gain")) && back.ff_gain.is_none());
    }
}
