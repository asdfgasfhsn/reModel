//! The limits a page's data is held to (docs/ui-kit.md): how much a screen,
//! a group or a label may hold, help on every row, and one home per setting.
//! [`problems`] reads any pages' data, so each is checked as it is written.

use super::spec::{Control, Entry, Group, Layout, Row, Screen, StepBlock};
use std::collections::{HashMap, HashSet};

/// Rows and groups on a settings page, rows in a group.
pub const PAGE_ROWS: usize = 12;
pub const PAGE_GROUPS: usize = 4;
pub const GROUP_ROWS: usize = 6;
/// The side panel.
pub const SIDE_ROWS: usize = 13;
pub const SIDE_BLOCKS: usize = 3;
/// The one row the side panel may have over that.
pub const SIDE_EXTRA: &str = "wheel-force";
/// The dock.
pub const DOCK_CELLS: usize = 6;
/// The game page's buttons.
const GAME_ACTIONS: usize = 5;
const DOCK_TABS: usize = 6;
/// Step by step.
pub const STEPS: usize = 5;
pub const STEP_BUTTONS: usize = 3;
pub const PROMPT: usize = 52;
/// Characters.
pub const NAME: usize = 32;
pub const CHOICE: usize = 20;
pub const SWITCH_NAMES: usize = 24;
pub const HEADING: usize = 20;
pub const SUB_TAB: usize = 18;
pub const CARD_TITLE: usize = 16;
pub const CARD_NOTE: usize = 18;

fn long(out: &mut Vec<String>, at: &str, what: &str, text: &str, most: usize) {
    let n = text.chars().count();
    if n > most {
        out.push(format!("{at}: the {what} \"{text}\" is {n} characters (most {most})"));
    }
}

fn many(out: &mut Vec<String>, at: &str, what: &str, n: usize, most: usize) {
    if n > most {
        out.push(format!("{at}: {n} {what} (most {most})"));
    }
}

fn row(out: &mut Vec<String>, at: &str, r: &Row) {
    let at = format!("{at}, row {}", r.id);
    long(out, &at, "name", &r.name, NAME);
    match &r.control {
        Control::Stepper { choices, .. } => {
            if !(3..=6).contains(&choices.len()) {
                out.push(format!("{at}: a Stepper of {} choices (3 to 6)", choices.len()));
            }
            for c in choices {
                long(out, &at, "choice", c, CHOICE);
            }
        }
        Control::Switch { names, .. } => {
            long(out, &at, "Switch's names together", &names.concat(), SWITCH_NAMES);
        }
        Control::Slider(s) => {
            let steps = if s.step > 0.0 { ((s.max - s.min) / s.step).round() } else { 0.0 };
            if s.min >= s.max || steps < 6.0 {
                out.push(format!("{at}: a Slider needs 7 or more steps"));
            }
        }
        Control::Presets { cards, .. } => {
            if !(2..=6).contains(&cards.len()) {
                out.push(format!("{at}: {} preset cards (2 to 6)", cards.len()));
            }
            for c in cards {
                long(out, &at, "card title", &c.title, CARD_TITLE);
                long(out, &at, "card note", &c.note, CARD_NOTE);
            }
        }
        _ => {}
    }
}

/// Whether the row holds a setting (something with one home).
fn setting(r: &Row) -> bool {
    !matches!(r.control, Control::Link { .. } | Control::Info { .. } | Control::Nothing)
}

fn group(out: &mut Vec<String>, at: &str, g: &Group) {
    if let Some(t) = &g.title {
        long(out, at, "group heading", t, HEADING);
    }
    let rows = g.entries.iter().filter(|e| matches!(e, Entry::Row(r) if !matches!(r.control, Control::Presets { .. })));
    many(out, at, "rows in a group", rows.count(), GROUP_ROWS);
}

/// What is wrong with these pages. `repeats`: the ids of the settings that
/// are allowed on two of them.
pub fn problems(screens: &[Screen], repeats: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    // Where each setting was first seen.
    let mut homes: HashMap<&str, String> = HashMap::new();
    for screen in screens {
        let mut here: HashSet<&str> = HashSet::new();
        let mut rows: Vec<&Row> = Vec::new();
        let at = match &screen.layout {
            Layout::Under => "under".to_string(),
            Layout::Seats(p) => {
                rows.extend(p.seats.iter().flat_map(|s| &s.rows));
                many(&mut out, "players page", "seats", p.seats.len(), 4);
                "seats".to_string()
            }
            Layout::Start(p) => {
                rows.extend(p.rows.iter().filter_map(super::row_of));
                many(&mut out, "start page", "rows", rows.len(), PAGE_ROWS);
                format!("start page {}", p.heading)
            }
            Layout::Page(p) => {
                let at = format!("page {} tab {} {}", p.section, p.sub_tab, p.sub_page.as_deref().unwrap_or(""));
                for t in &p.sub_tabs {
                    long(&mut out, &at, "sub-tab", &t.label, SUB_TAB);
                }
                for g in &p.groups {
                    group(&mut out, &at, g);
                }
                rows.extend(p.groups.iter().flat_map(|g| &g.entries).filter_map(super::row_of));
                // Game inputs are one row each, however many: the limits are
                // for the rows and groups beside them.
                let binding = |r: &&Row| matches!(r.control, Control::Binding { .. });
                let other = |r: &&Row| !binding(r) && !matches!(r.control, Control::Presets { .. });
                many(&mut out, &at, "rows", rows.iter().filter(|r| other(r)).count(), PAGE_ROWS);
                let groups = p.groups.iter().filter(|g| {
                    let mut rows = g.entries.iter().filter_map(super::row_of).peekable();
                    rows.peek().is_none() || !rows.all(|r| binding(&r))
                });
                many(&mut out, &at, "groups", groups.count(), PAGE_GROUPS);
                for r in &rows {
                    if r.help.is_empty() {
                        out.push(format!("{at}, row {}: no help", r.id));
                    }
                }
                at
            }
            Layout::Side(p) => {
                let at = format!("side panel {}", p.heading);
                rows.extend(p.blocks.iter().flatten().filter_map(super::row_of));
                // ("Wheel force" is there only while the force is stopped.)
                let counted = rows.iter().filter(|r| r.id != SIDE_EXTRA).count();
                many(&mut out, &at, "rows", counted, SIDE_ROWS);
                many(&mut out, &at, "blocks", p.blocks.len(), SIDE_BLOCKS);
                at
            }
            Layout::Game(g) => {
                let at = format!("game {} tab {}", g.title, g.tab);
                // (The version's stepper has as many choices as the title has
                // releases; the note under it counts them.)
                rows.extend(g.shelf.entries.iter().filter_map(super::row_of));
                many(&mut out, &at, "buttons", g.actions.len(), GAME_ACTIONS);
                many(&mut out, &at, "tabs", g.tabs.len(), DOCK_TABS);
                at
            }
            Layout::Dock(d) => {
                let at = format!("dock tab {}", d.tab);
                rows.extend(d.cells.iter());
                many(&mut out, &at, "cells", d.cells.len(), DOCK_CELLS);
                many(&mut out, &at, "tabs", d.tabs.len(), DOCK_TABS);
                at
            }
            Layout::Steps(s) => {
                let at = format!("step {} of {}", s.at + 1, s.heading);
                many(&mut out, &at, "steps", s.steps.len(), STEPS);
                many(&mut out, &at, "buttons", s.buttons.len(), STEP_BUTTONS);
                long(&mut out, &at, "prompt", &s.prompt, PROMPT);
                for block in s.columns.iter().flatten() {
                    if let StepBlock::Rows(g) = block {
                        group(&mut out, &at, g);
                        rows.extend(g.entries.iter().filter_map(super::row_of));
                    }
                }
                at
            }
        };
        for r in rows {
            row(&mut out, &at, r);
            // The dock and the side panel repeat a page's rows by design.
            if matches!(screen.layout, Layout::Page(_)) && setting(r) && !repeats.contains(&r.id.as_str()) {
                let twice = !here.insert(&r.id);
                match homes.get(r.id.as_str()) {
                    Some(first) if *first != at || twice => {
                        out.push(format!("{at}, row {}: that setting is already on {first}", r.id))
                    }
                    _ => {
                        homes.insert(&r.id, at.clone());
                    }
                }
            }
        }
    }
    out
}
