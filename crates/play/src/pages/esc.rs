//! The Esc menu on the kit's side panel, and its short pages, Save slots and
//! Help (and the rows of Game settings' Cheats chapter).

use super::{sound, Cx, Did, Keys, Out, Target, Wired};
use crate::kit::spec::{BackTo, Control, Entry, List, ListItem, Over, Row, Scope, SidePanel, Slot};
use crate::kit::Value;
use crate::menu::{self, Action, SLOTS};
use crate::saves::{self, SlotInfo};

/// The kit's picture handles for the slots' thumbnails start here.
pub(super) const SLOT_PICTURE: u64 = 10;
/// The rows the panel's focus is put on.
pub(super) const RESUME: &str = "resume";
/// The row to photo mode.
pub(crate) const PHOTO: &str = "photo";
/// The row to Help, and Help's row to the game's Controls.
pub(super) const HELP: &str = "help";
pub(super) const CONTROLS: &str = "help-controls";
/// The panel's last row, which asks "Quit reModel?".
pub(super) const QUIT: &str = "quit";
/// The row to Settings.
pub(super) const SYSTEM: &str = "remodel-settings";

/// "Quit reModel?", over the launcher or the panel. Focus starts on Stay, so B
/// twice never quits.
pub(super) fn quit_list() -> Over {
    let items = vec![ListItem::choice("Quit", "", false), ListItem::choice("Stay", "", false)];
    let list = List { title: "Quit reModel?".into(), items, start: Some(1), ..List::default() };
    Over::List(list)
}

/// Which of the side panel's pages shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Esc,
    Slots,
    Help,
}

/// What the panel says besides what the view does.
pub(super) struct Facts {
    /// Devices that wait to be set up.
    pub waiting: Option<u32>,
    /// The thumbnails that are loaded.
    pub pictures: [bool; SLOTS as usize],
    /// The wheel's force is held off until it is turned on again.
    pub stopped: bool,
    /// What the game's wheel force is doing otherwise.
    pub wheel: Option<String>,
    /// The keyboard was last used: the rows name their keys.
    pub keys: bool,
}

/// The row that turns a stopped wheel force on again; there only then.
pub(super) const WHEEL: &str = crate::kit::limits::SIDE_EXTRA;

/// What the cheats' page says about their lifetime.
pub(super) const CHEATS_LEAD: &str = "Cheats are off each time a game starts. Saves made with one on are \
     marked. A cheat never changes the game's own settings or EEPROM.";

fn slot_id(slot: u8) -> String {
    format!("slot{slot}")
}

/// The slot a card's id stands for.
pub(super) fn slot_of(id: &str) -> Option<u8> {
    id.strip_prefix("slot")?.parse().ok().filter(|n| *n < SLOTS)
}

fn slot_name(slot: u8) -> String {
    if slot == 0 {
        "Quick save".into()
    } else {
        format!("Slot {slot}")
    }
}

/// The list a slot's card opens, and what each of its lines does.
pub(super) fn slot_list(slot: u8, info: Option<&SlotInfo>) -> (Over, Vec<Action>) {
    let (mut items, mut lines) = (Vec::new(), Vec::new());
    // Left out where there is nothing this build can load.
    if info.is_some_and(|i| i.loads) {
        items.push(ListItem::choice("Load", "", false));
        lines.push(Action::Load(slot));
    }
    let save = if info.is_some() { "Save over this slot" } else { "Save here" };
    items.push(ListItem::choice(save, "", false));
    lines.push(Action::Save(slot));
    let list = List { title: slot_name(slot), items, ..List::default() };
    (Over::List(list), lines)
}

/// A row that asks `action` of the player.
fn act(out: &mut Out, row: Row, action: impl Fn() -> Action + 'static) -> Entry {
    let id = row.id.clone();
    out.wired.push(Wired {
        id,
        keys: &[],
        act: Box::new(move |t: &mut Target, did: &Did| {
            if matches!(did, Did::Activate) {
                t.actions.push(action());
            }
        }),
    });
    Entry::Row(row)
}

/// A row that goes to one of the panel's pages.
fn to(out: &mut Out, row: Row, panel: Panel) -> Entry {
    let id = row.id.clone();
    out.wired.push(Wired {
        id,
        keys: &[],
        act: Box::new(move |t: &mut Target, did: &Did| {
            if matches!(did, Did::Activate) {
                t.panel = Some(panel);
            }
        }),
    });
    Entry::Row(row)
}

/// The row `id` of the settings' own section that `build` makes, as the panel
/// shows it: the same choices doing the same, with no mark.
fn borrowed(cx: &Cx, out: &mut Out, build: fn(&Cx, &mut Out), ids: &[&str]) -> Vec<Entry> {
    let mut from = Out::default();
    build(cx, &mut from);
    let found = from.page.groups.into_iter().flat_map(|g| g.entries).find_map(|e| match e {
        Entry::Row(r) if ids.contains(&r.id.as_str()) => Some(r),
        _ => None,
    });
    let Some(mut row) = found else { return Vec::new() };
    (row.scope, row.changed) = (Scope::None, None);
    let id = row.id.clone();
    if let Some(w) = from.wired.into_iter().find(|w| w.id == id) {
        out.wired.push(Wired { keys: Keys::default(), ..w });
    }
    vec![Entry::Row(row)]
}

fn main_blocks(cx: &Cx, facts: &Facts, out: &mut Out) -> Vec<Vec<Entry>> {
    let view = cx.view;
    let used = view.saves.iter().flatten().count();
    let key = |name: &'static str| if facts.keys { name } else { "" };
    let mut top = vec![act(out, Row::action(RESUME, "Resume", key("Esc"), false), || Action::Resume)];
    // (Always there, and second: who plays is not to be looked for.)
    top.push(Entry::Row(Row::link(super::PLAYERS, "Players", view.players)));
    if view.running {
        // (A network game keeps none.)
        top.push(Entry::Row(Row::action("qsave", "Save states", "", false).unavailable("Not in a network game")));
    } else {
        top.push(act(out, Row::action("qsave", "Quick save", key("F5"), false), || Action::Save(0)));
        top.push(match view.saves.first().is_some_and(Option::is_some) {
            true => act(out, Row::action("qload", "Quick load", key("F9"), false), || Action::Load(0)),
            false => Entry::Row(Row::action("qload", "Quick load", key("F9"), false).unavailable("None yet")),
        });
        top.push(to(out, Row::link("slots", "Save slots", &format!("{used} used")), Panel::Slots));
    }
    let mut middle = Vec::new();
    // Not in link play (one machine's picture) or a network game (the others
    // would wait).
    if view.link.is_none() && !view.running {
        middle.push(act(out, Row::action(PHOTO, "Photo mode", key("F8"), false), || Action::Photo));
    }
    if facts.stopped {
        middle.push(Entry::Row(Row::switch(WHEEL, "Wheel force", ["Stopped", "On"], 0)));
    } else if let Some(state) = &facts.wheel {
        middle.push(Entry::Row(Row::info(WHEEL, "Wheel force", state)));
    }
    // (A game with a music board has the effects' level here.)
    middle.extend(borrowed(cx, out, sound::build, &["sfx_db"]));
    let game = Row::link("settings", "Game settings", "");
    out.wired.push(Wired {
        id: "settings".into(),
        keys: &[],
        act: Box::new(|t: &mut Target, did: &Did| t.settings |= matches!(did, Did::Activate)),
    });
    middle.push(Entry::Row(game));
    let mut settings = Row::link(SYSTEM, "Settings", "");
    if let Some(n) = facts.waiting.filter(|n| *n > 0) {
        settings.control =
            Control::Link { value: "to set up".into(), chevron: true, confirm: false, attention: Some(n) };
    }
    out.wired.push(Wired {
        id: SYSTEM.into(),
        keys: &[],
        act: Box::new(|t: &mut Target, did: &Did| t.system |= matches!(did, Did::Activate)),
    });
    let games = act(out, Row::action("games", "Back to games", "", false), || Action::Games);
    let help = to(out, Row::link(HELP, "Help", ""), Panel::Help);
    out.wired.push(Wired {
        id: QUIT.into(),
        keys: &[],
        act: Box::new(|t: &mut Target, did: &Did| t.quit |= matches!(did, Did::Activate)),
    });
    let quit = Entry::Row(Row::action(QUIT, "Quit", "", false));
    vec![top, middle, vec![Entry::Row(settings), help, games, quit]]
}

fn slots(cx: &Cx, facts: &Facts) -> Vec<Vec<Entry>> {
    let cards = (0..SLOTS).map(|n| {
        let info = cx.view.saves.get(n as usize).and_then(|i| i.as_ref());
        Entry::Slot(Slot {
            id: slot_id(n),
            name: slot_name(n),
            saved: info.map(|i| [saves::when_line(i), saves::meta(i)]),
            picture: facts.pictures[n as usize].then_some(SLOT_PICTURE + u64::from(n)),
            accept: None,
        })
    });
    vec![cards.collect()]
}

/// What a player who is stuck is after: the report, the keys, and the version
/// to name. (Settings, System has the same for the launcher.)
fn help(cx: &Cx, out: &mut Out) -> Vec<Vec<Entry>> {
    let report = out.goto(cx, Row::link("report", "Report a problem", ""), menu::Page::Report);
    let controls = Row::link(CONTROLS, "Controls", "");
    out.wired.push(Wired {
        id: CONTROLS.into(),
        keys: &[],
        act: Box::new(|t: &mut Target, did: &Did| t.controls |= matches!(did, Did::Activate)),
    });
    // (The release, as at the panel's foot: a build's whole string is too long
    // for the row, and the report has it.)
    let version = Entry::Row(Row::info("version", "Version", release(remodel_version::VERSION)));
    vec![vec![report, Entry::Row(controls)], vec![version]]
}

fn cheats(cx: &Cx, out: &mut Out) -> Vec<Vec<Entry>> {
    let rows = cx.view.cheats.iter().enumerate().map(|(i, c)| {
        let id = format!("cheat{i}");
        let was = c.on;
        out.wired.push(Wired {
            id: id.clone(),
            keys: &[],
            act: Box::new(move |t: &mut Target, did: &Did| {
                if matches!(did, Did::Set(Value::Index(n)) if (*n == 1) != was) {
                    t.actions.push(Action::Cheat(i));
                }
            }),
        });
        Entry::Row(Row::switch(&id, &c.label, ["Off", "On"], usize::from(c.on)))
    });
    vec![rows.collect()]
}

/// Game settings' Cheats chapter: the panel's rows as a page.
pub(super) fn cheat_page(cx: &Cx, out: &mut Out) {
    let mut rows: Vec<Entry> = cheats(cx, out).into_iter().flatten().collect();
    for entry in &mut rows {
        if let Entry::Row(r) = entry {
            r.help = "On until the game is started again.".into();
        }
    }
    out.group("", rows);
    out.note(CHEATS_LEAD);
}

/// The panel's page `panel`, its rows wired into `out`.
pub(super) fn build(cx: &Cx, panel: Panel, facts: &Facts, out: &mut Out) -> SidePanel {
    let view = cx.view;
    let (heading, blocks, lead) = match panel {
        // (A network game runs on underneath.)
        Panel::Esc => (if view.running { "Menu" } else { "Paused" }, main_blocks(cx, facts, out), ""),
        Panel::Slots => ("Save slots", slots(cx, facts), ""),
        Panel::Help => ("Help", help(cx, out), ""),
    };
    SidePanel {
        game: super::title(view).unwrap_or("reModel").into(),
        heading: heading.into(),
        lead: lead.into(),
        blocks,
        version: format!("reModel {}", release(remodel_version::VERSION)),
        back: if panel == Panel::Esc { BackTo::Resume } else { BackTo::Back },
    }
}

/// The release a build's version string is of (`v0.25.0-rc1-26-gabc-dirty`:
/// `0.25.0-rc1`), for the foot of the panel; a problem report has it all.
fn release(version: &str) -> &str {
    let v = version.strip_prefix('v').unwrap_or(version);
    let mut ends = v.match_indices('-').map(|(i, _)| i);
    let first = ends.next();
    match first {
        Some(i) if v[i + 1..].starts_with("rc") => &v[..ends.next().unwrap_or(v.len())],
        Some(i) => &v[..i],
        None => v,
    }
}

#[cfg(test)]
mod release_tests {
    use super::release;

    #[test]
    fn the_foot_names_the_release_and_not_the_build() {
        assert_eq!(release("v0.25.0"), "0.25.0");
        assert_eq!(release("v0.25.0-rc1"), "0.25.0-rc1");
        assert_eq!(release("v0.25.0-rc1-26-g26bef2b4-dirty"), "0.25.0-rc1");
        assert_eq!(release("v0.24.0-3-gabc1234"), "0.24.0");
        assert_eq!(release("0.25.0"), "0.25.0");
    }
}
