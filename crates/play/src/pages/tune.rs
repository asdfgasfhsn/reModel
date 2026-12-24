//! Tuning over the game: the kit's live dock with the rows that are judged on
//! the picture, a tab each for Style, Light, Rendering, Shape and Frame, and
//! Compare. The cells are the settings screen's own rows (same ids), so
//! changing, marking and "Save for…" work as they do there.

use super::{picture, screen, Cx, Out};
use crate::kit::spec::{self, Control, Entry, Row};
use crate::kit::Press;

/// Each tab: its name, the section it is part of, and its rows.
const TABS: [(&str, &str, &[&str]); 6] = [
    ("Style", "Picture", &["preset"]),
    ("Filter", "Picture", &["shader", "scanlines", "mask", "curve", "screen_glow"]),
    ("Light", "Picture", &["brightness", "gamma", "black_level"]),
    ("Rendering", "Picture", &["render", "temporal", "aa", "shading", "bloom"]),
    ("Shape", "Screen", &["wide", "hud_edges"]),
    ("Frame", "Screen", &["frame", "lighting", "edge_glow", "bezel_wide", "bezel_fill"]),
];

const FILTER_TAB: &str = "Filter";

/// The Picture page's row that opens the dock with Compare on.
pub(super) const COMPARE: &str = "compare";

/// The dock while it is up.
pub(super) struct Tune {
    pub tab: usize,
    pub hidden: bool,
    pub compare: bool,
    /// The row it was opened from, and the last cell that had the focus
    /// ("Save for…" is about it).
    pub from: String,
    pub last: String,
}

impl Tune {
    pub fn new(tab: usize, from: &str, compare: bool) -> Tune {
        let last = if from == COMPARE { "preset" } else { from };
        Tune { tab, hidden: false, compare, from: from.into(), last: last.into() }
    }
}

/// The tab that has the row `id`.
pub(super) fn tab_of(id: &str) -> Option<usize> {
    TABS.iter().position(|t| t.2.contains(&id))
}

/// The dock bar's actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Compare,
    SaveFor,
}

/// Compare is one machine's: a linked game has none.
pub(super) fn actions(linked: bool) -> &'static [Action] {
    if linked {
        &[Action::SaveFor]
    } else {
        &[Action::Compare, Action::SaveFor]
    }
}

/// The dock's cell for a settings row.
fn cell(mut row: Row) -> Row {
    if let Control::Presets { cards, at } = &row.control {
        let choices = cards.iter().map(|c| c.title.clone()).collect();
        row.control = Control::Stepper { choices, at: *at };
    }
    row
}

/// The rows of `tab`, from the settings screen's own pages.
fn cells(cx: &Cx, tab: usize, out: &mut Out) -> Vec<Row> {
    let (name, section, ids) = TABS[tab];
    if name == FILTER_TAB {
        picture::filter_cells(cx, out);
    } else if section == "Picture" {
        let cx = Cx { fine: (ids.contains(&"render")).then_some(0), ..*cx };
        picture::build(&cx, out);
    } else {
        screen::build(cx, out);
    }
    let page = std::mem::take(&mut out.page);
    let rows: Vec<Row> = page
        .groups
        .into_iter()
        .flat_map(|g| g.entries)
        .filter_map(|e| match e {
            Entry::Row(r) => Some(r),
            _ => None,
        })
        .collect();
    ids.iter().filter_map(|id| rows.iter().find(|r| r.id == *id).cloned()).map(cell).collect()
}

/// The dock. `on_compare`: the focus is on Compare, so left and right are
/// the divider's.
pub(super) fn dock(cx: &Cx, tune: &Tune, on_compare: bool, out: &mut Out) -> spec::Dock {
    let (name, section, _) = TABS[tune.tab];
    let cells = cells(cx, tune.tab, out);
    let actions = actions(cx.view.link.is_some())
        .iter()
        .map(|a| match a {
            Action::Compare => (if tune.compare { "Compare: on" } else { "Compare" }.to_string(), None),
            Action::SaveFor => ("Save for…".to_string(), Some(Press::SaveFor)),
        })
        .collect();
    spec::Dock {
        section: format!("{section} · {name}"),
        game: cx.view.playing.unwrap_or_default().to_string(),
        tabs: TABS.iter().map(|t| t.0.to_string()).collect(),
        tab: tune.tab,
        cells,
        one_row: false,
        hint: (tune.compare && on_compare)
            .then(|| "Left and right move the divider. Up goes back to the settings.".to_string()),
        pattern: (name == "Light").then(|| "Turn down until the two darkest steps just merge.".to_string()),
        actions,
        hidden: tune.hidden,
    }
}
