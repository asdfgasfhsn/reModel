//! "/": find a setting by its name, its help or a name it had before, and go
//! to its row. Only the rows the screen has now are found.

use super::Section;
use crate::kit::spec::{List, ListItem};

/// The names rows had, for those who know them.
const OLD_NAMES: [(&str, &str); 20] = [
    ("temporal", "temporal smoothing"),
    ("shading", "lighting"),
    ("bloom", "glow"),
    ("screen_glow", "screen glow"),
    ("smoothing", "shimmer reduction, temporal smoothing"),
    ("smooth", "smooth motion"),
    ("hud_edges", "wide screens"),
    ("steer_smooth", "smoothing"),
    ("net_delay", "input delay (hosting)"),
    ("link_pack", "pack in link play"),
    ("fine", "advanced"),
    ("frame", "bezel frame"),
    ("lighting", "bezel lighting frame"),
    ("bezel_wide", "bezel fit frame"),
    ("free_play", "coins free play"),
    ("reset", "reset game"),
    ("operator", "operator menu"),
    ("link_layout", "link play layout"),
    ("link_audio", "link play sound"),
    ("tune-over", "tune over the game"),
];

/// The most rows listed.
const MOST: usize = 30;

/// A row and where it is.
#[derive(Clone, Debug)]
pub(super) struct Found {
    pub id: String,
    pub name: String,
    pub help: String,
    pub section: Section,
    /// Picture's Fine tuning tab.
    pub fine: Option<usize>,
    /// Controls' tab and sub-page.
    pub controls: Option<(usize, Option<usize>)>,
    /// "Picture · Fine tuning".
    pub place: String,
    /// The live dock's cell, which choosing it opens.
    pub dock: bool,
    /// The cell is not there as things are: it needs a CRT filter on.
    pub off: bool,
}

pub(super) struct Find {
    pub query: String,
    pub rows: Vec<Found>,
}

impl Find {
    /// The rows that match: by name (or an old one) first, then by help.
    pub fn matches(&self) -> Vec<&Found> {
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let named = |f: &&Found| {
            f.name.to_lowercase().contains(&q) || OLD_NAMES.iter().any(|o| o.0 == f.id && o.1.contains(&q))
        };
        let by_name = self.rows.iter().filter(named);
        let by_help = self.rows.iter().filter(|f| !named(f) && f.help.to_lowercase().contains(&q));
        by_name.chain(by_help).collect()
    }

    pub fn list(&self) -> List {
        let mut found = self.matches();
        let more = found.len() > MOST;
        found.truncate(MOST);
        let note = match (self.query.trim().is_empty(), found.is_empty()) {
            (true, _) => "Type a setting's name.",
            (false, true) => "Nothing found.",
            _ if more => "The first 30 are shown: type more.",
            _ => "",
        };
        List {
            start: None,
            title: "Find a setting".into(),
            lead: String::new(),
            query: Some(self.query.clone()),
            items: found.iter().map(|f| ListItem::choice(&f.name, &f.place, false)).collect(),
            note: note.into(),
        }
    }
}
