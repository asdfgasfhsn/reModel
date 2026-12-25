//! Tuning over the game: the kit's live dock with the settings that are judged
//! on the picture. A cell is the settings screen's own row (same id), so
//! changing, marking and "Save for…" work as they do there; Edge smoothing is
//! one cell for the two keys only one of which can be on.

use super::{picture, screen, Cx, Did, Keys, Out};
use crate::kit::spec::{self, Control, Entry, Row};
use crate::kit::Value;
use crate::settings::GameSettings;

/// Each tab and its cells.
const TABS: [(&str, &[&str]); 5] = [
    ("Look", &["preset", "shader", "scanlines", "mask", "curve", "screen_glow"]),
    ("Light", &["brightness", "gamma", "black_level"]),
    ("Shape", &["wide", "hud_edges"]),
    ("Frame", &["frame", "lighting", "edge_glow", "bezel_wide", "bezel_fill"]),
    ("Rendering", &["render", SMOOTHING, "shading", "bloom", "depth"]),
];

/// The cell that carries `aa` and `temporal`.
pub(super) const SMOOTHING: &str = "smoothing";
const SMOOTHING_KEYS: Keys = &["aa", "temporal"];

/// The Picture page's rows that open the dock: the first of the page over a
/// game, the one with Compare on, and the Esc panel's.
pub(super) const OVER: &str = "tune-over";
/// The Rendering tab's place.
pub(super) const RENDERING: usize = 4;
pub(super) const COMPARE: &str = "compare";
pub(super) const PANEL: &str = "picture";

/// A change the dock made, for View to take back.
pub(super) struct Undo {
    pub id: String,
    pub name: String,
    /// The keys it changed, with what they were.
    pub was: Vec<(&'static str, String)>,
    /// The focus has not left the cell: a further change to it is part of
    /// this one.
    pub open: bool,
}

/// A setting changed since the dock was opened.
pub(super) struct Changed {
    pub id: String,
    pub name: String,
    pub keys: Vec<&'static str>,
}

/// The dock while it is up.
pub(super) struct Tune {
    pub tab: usize,
    pub hidden: bool,
    pub compare: bool,
    /// The row Back returns to, and whether it is on the settings screen (else
    /// on the Esc panel).
    pub from: String,
    pub from_page: bool,
    /// The cells changed since the dock opened. Which of them still differ
    /// is for [`Tune::differing`].
    pub visit: Vec<Changed>,
    pub undo: Option<Undo>,
    /// The settings as the dock opened, but for what was saved since.
    pub start: Option<Box<GameSettings>>,
    /// `start` as it was before the last save, for its Undo.
    pub before_save: Option<Box<GameSettings>>,
}

impl Tune {
    pub fn new(tab: usize, from: &str, from_page: bool) -> Tune {
        Tune {
            tab,
            hidden: false,
            compare: false,
            from: from.into(),
            from_page,
            visit: Vec::new(),
            undo: None,
            start: None,
            before_save: None,
        }
    }

    /// The keys and names of the visit's cells that are not as they were: a
    /// change taken back is none.
    pub fn differing(&self, now: &GameSettings) -> (Vec<&'static str>, Vec<String>) {
        let (mut keys, mut names) = (Vec::new(), Vec::new());
        let Some(start) = &self.start else { return (keys, names) };
        for c in &self.visit {
            if c.keys.iter().any(|k| now.get(k) != start.get(k)) {
                keys.extend(c.keys.iter().copied());
                names.push(c.name.clone());
            }
        }
        (keys, names)
    }
}

/// The dock's cell for the setting `id`, if it has one.
pub(super) fn cell_of(id: &str) -> Option<&'static str> {
    let id = if SMOOTHING_KEYS.contains(&id) { SMOOTHING } else { id };
    TABS.iter().flat_map(|t| t.1).copied().find(|c| *c == id)
}

/// The tab that has the setting `id`.
pub(super) fn tab_of(id: &str) -> Option<usize> {
    let cell = cell_of(id)?;
    TABS.iter().position(|t| t.1.contains(&cell))
}

pub(super) fn tab_name(tab: usize) -> &'static str {
    TABS[tab].0
}

pub(super) const TAB_COUNT: usize = TABS.len();

/// The rows of a page's groups.
fn take_rows(out: &mut Out) -> Vec<Row> {
    let page = std::mem::take(&mut out.page);
    let entries = page.groups.into_iter().flat_map(|g| g.entries);
    entries
        .filter_map(|e| match e {
            Entry::Row(r) => Some(r),
            _ => None,
        })
        .collect()
}

/// Edge smoothing and Shimmer reduction as one value.
fn smoothing(cx: &Cx, out: &mut Out) -> Row {
    let s = cx.s;
    let can = cx.view.temporal_supported && !s.geo_chip;
    let mut list: Vec<(u32, String)> = [(0, "Off"), (4, "4×"), (8, "8×")].map(|(v, n)| (v, n.to_string())).into();
    if !list.iter().any(|o| o.0 == s.aa) {
        list.push((s.aa, format!("{}×", s.aa)));
    }
    let mut choices: Vec<String> = list.iter().map(|o| o.1.clone()).collect();
    let mut at = list.iter().position(|o| o.0 == s.aa).unwrap_or(0);
    let help = if can {
        choices.push("Shimmer reduction".into());
        if s.temporal_on() {
            at = choices.len() - 1;
        }
        "4× and 8× smooth each frame's edges. Shimmer reduction blends frames instead and is a little soft."
    } else if cx.view.temporal_supported {
        "4× and 8× smooth each frame's edges. Shimmer reduction needs the Native geometrizer."
    } else {
        "4× and 8× smooth each frame's edges. Costs GPU memory."
    };
    let height = cx.view.picture.map_or(picture::HEIGHT, |p| p[3].round().max(1.0) as u32);
    let row = Row::new(SMOOTHING, "Edge smoothing", Control::Stepper { choices, at }).help(help);
    let entry = out.row(cx, row, SMOOTHING_KEYS, move |t, did| {
        let Did::Set(Value::Index(i)) = did else { return };
        match list.get(*i) {
            Some(o) => (t.s.aa, t.s.temporal) = (o.0, false),
            None => {
                t.s.temporal = true;
                // Shimmer reduction draws no smaller than half.
                if t.s.render.size(height * 16 / 9, height).1 * 2 < height {
                    t.s.render = gpu::RenderRes::Percent(50);
                }
            }
        }
    });
    match entry {
        Entry::Row(r) => r,
        _ => unreachable!("a row was made"),
    }
}

/// A row as a cell: a value that names what Auto came to says so in the help
/// instead, where there is room.
fn cell(mut row: Row) -> Row {
    if let Control::Presets { cards, at } = &row.control {
        let choices = cards.iter().map(|c| c.title.clone()).collect();
        row.control = Control::Stepper { choices, at: *at };
    }
    let whose = match row.id.as_str() {
        "frame" => "this game",
        "lighting" => "this frame",
        "bezel_fill" => "here",
        _ => return row,
    };
    let (Control::Stepper { choices, .. } | Control::List { choices, .. }) = &mut row.control else { return row };
    for c in choices.iter_mut() {
        if let Some(auto) = c.strip_prefix("Auto: ") {
            let auto = auto.to_string();
            row.help = match whose {
                _ if auto == "strips" => format!("{} Auto is the built-in side art for this game.", row.help),
                "here" => format!("{} Auto is {auto} here.", row.help),
                _ => format!("{} Auto is {auto} for {whose}.", row.help),
            };
            *c = "Auto".into();
        } else if let Some(name) = c.strip_suffix(" (built-in)") {
            *c = name.to_string();
        }
    }
    if row.id == "frame" {
        row.help = row.help.replace(" Auto takes the first found for the game; yours go in the bezels folder.", "");
    }
    row
}

/// The cells of `tab`, from the settings screen's own pages.
pub(super) fn cells(cx: &Cx, tab: usize, out: &mut Out) -> Vec<Row> {
    let (name, ids) = TABS[tab];
    let rows = match name {
        "Look" => {
            // (The page's own rows, also with the dock opened from Fine
            // tuning.)
            let cx = &Cx { fine: None, ..*cx };
            picture::build(cx, out);
            let mut rows = take_rows(out);
            // (The page's filter row opens a list; the dock steps through.)
            out.wired.retain(|w| w.id != picture::FILTER);
            rows.retain(|r| r.id != picture::FILTER);
            picture::filter_cells(cx, out);
            rows.extend(take_rows(out));
            rows
        }
        "Light" => {
            picture::build(&Cx { fine: None, ..*cx }, out);
            take_rows(out)
        }
        "Rendering" => {
            picture::build(&Cx { fine: Some(0), ..*cx }, out);
            let mut rows = take_rows(out);
            rows.push(smoothing(cx, out));
            rows
        }
        _ => {
            screen::build(cx, out);
            take_rows(out)
        }
    };
    ids.iter()
        // Nothing to fill unless the display is wider than the frame.
        .filter(|id| **id != "bezel_fill" || cx.view.shape.sides)
        .filter_map(|id| rows.iter().find(|r| r.id == *id).cloned())
        .map(cell)
        .collect()
}

/// The dock.
pub(super) fn dock(cx: &Cx, tune: &Tune, out: &mut Out) -> spec::Dock {
    let cells = cells(cx, tune.tab, out);
    let game = cx.view.playing.unwrap_or_default().to_string();
    let back = match (tune.hidden, tune.from_page) {
        (false, _) => "Back",
        (true, true) => "Back to Settings",
        (true, false) => "Back to the menu",
    };
    // Compare is one machine's: a linked game has none.
    let compare = if tune.compare { "Compare: on" } else { "Compare" };
    spec::Dock {
        scope: format!("{game} · kept for this game"),
        scope_narrow: "Kept for this game".into(),
        undo: tune.undo.as_ref().map(|u| u.name.clone()),
        tabs: TABS.iter().map(|t| t.0.to_string()).collect(),
        tab: tune.tab,
        cells,
        pattern: (TABS[tune.tab].0 == "Light")
            .then(|| "Turn Black level down until the two darkest steps just merge.".to_string()),
        accept: None,
        triggers: cx.view.link.is_none().then(|| compare.to_string()),
        sweeps: true,
        back: back.into(),
        note: game,
        keys: &[],
        hidden: tune.hidden,
    }
}
