//! System: folders and help; the rows for testing where there is no
//! Game.

use super::{Cx, Did, Out};
use crate::folders::shown;
use crate::horizon;
use crate::kit::motion::Choice;
use crate::kit::spec::{Entry, Row};
use crate::kit::Value;
use crate::library::Style;
use crate::look::Look;
use crate::menu::{Action, Folder, Page};
use crate::starting;
use std::path::Path;

/// What a folder's row shows when none is chosen.
const DEFAULT: &str = "The default";

/// A folder's row: it opens the chooser.
fn folder(
    cx: &Cx,
    out: &mut Out,
    folder: Folder,
    (id, name): (&str, &str),
    path: Option<&str>,
    note: &str,
    help: &str,
) -> Entry {
    let path = path.map_or_else(|| DEFAULT.to_string(), |p| shown(Path::new(p), 28));
    let mut row = Row::link(id, name, &path).every_game().help(help);
    row.scope_line = Some(note.to_string());
    out.row(cx, row, &[], move |t, did| {
        if let Did::Activate = did {
            t.actions.push(Action::ChooseFolder(folder));
        }
    })
}

pub(super) fn build(cx: &Cx, out: &mut Out) {
    let view = cx.view;
    if let Some(v) = view.system {
        let count = |n: usize, what: &str| format!("{n} {}{what}", if n == 1 { "game" } else { "games" });
        let rows = vec![
            folder(
                cx,
                out,
                Folder::Roms,
                ("roms", "ROM folder"),
                Some(&v.rom),
                &count(v.games, " found"),
                "MAME sets, zips or folders.",
            ),
            folder(
                cx,
                out,
                Folder::Packs,
                ("packs", "Texture packs"),
                v.packs.as_deref(),
                &format!("{} with a pack here. The default: {}", count(v.packs_found, ""), v.packs_default),
                "Each game's pack is in its own folder here.",
            ),
            folder(
                cx,
                out,
                Folder::Photos,
                ("photos", "Photos"),
                v.photos.as_deref(),
                &format!("The default: {}", v.photos_default),
                "Each game's photos go in its own folder here.",
            ),
        ];
        out.group("Folders", rows);
        let styles = Style::ALL.map(Style::label);
        let at = Style::ALL.iter().position(|s| *s == v.launcher).unwrap_or(0);
        let row = Row::switch("launcher", "Launcher", styles, at)
            .every_game()
            .help("Channels: the game's preview over the window, and a wall of covers. Classic: carousel and grid.");
        let row = out.row(cx, row, &[], |t, did| {
            if let Did::Set(Value::Index(i)) = did {
                t.actions.extend(Style::ALL.get(*i).map(|s| Action::Launcher(*s)));
            }
        });
        let at = Look::ALL.iter().position(|l| *l == v.look).unwrap_or(0);
        let look = Row::switch("launcher-look", "Launcher look", Look::ALL.map(Look::label), at)
            .every_game()
            .help("Three inks: cream, red and navy, printed flat, with its own posters.");
        let look = out.row(cx, look, &[], |t, did| {
            if let Did::Set(Value::Index(i)) = did {
                t.actions.extend(Look::ALL.get(*i).map(|l| Action::Look(*l)));
            }
        });
        let choices = horizon::Setting::ALL.map(horizon::Setting::label);
        let at = horizon::Setting::ALL.iter().position(|s| *s == v.horizon).unwrap_or(0);
        let floor = Row::stepper("horizon", "Horizon", &choices, at)
            .every_game()
            .help("The lit floor behind Channels and the Wall. It comes to rest when left alone.");
        let floor = out.row(cx, floor, &[], |t, did| {
            if let Did::Set(Value::Index(i)) = did {
                t.actions.extend(horizon::Setting::ALL.get(*i).map(|s| Action::Horizon(*s)));
            }
        });
        let at = Choice::ALL.iter().position(|c| *c == v.motion).unwrap_or(0);
        let motion = Row::stepper("motion", "Menu motion", &Choice::ALL.map(Choice::label), at)
            .every_game()
            .help("Reduced: nothing slides or grows, changes fade quickly.");
        let motion = out.row(cx, motion, &[], |t, did| {
            if let Did::Set(Value::Index(i)) = did {
                t.actions.extend(Choice::ALL.get(*i).map(|c| Action::Motion(*c)));
            }
        });
        let choices = starting::Setting::ALL.map(starting::Setting::label);
        let at = starting::Setting::ALL.iter().position(|s| *s == v.startup).unwrap_or(0);
        let startup = Row::switch("startup", "Start-up screens", choices, at)
            .every_game()
            .help("Covered: the game's picture stays until the board has started. Shown: the board's own screens.");
        let startup = out.row(cx, startup, &[], |t, did| {
            if let Did::Set(Value::Index(i)) = did {
                t.actions.extend(starting::Setting::ALL.get(*i).map(|s| Action::Startup(*s)));
            }
        });
        out.group("Games", vec![row, look, floor, motion, startup]);
    }
    let row = Row::link("report", "Report a problem", "").help("Writes a report you can send with a bug.");
    let mut rows = vec![out.goto(cx, row, Page::Report)];
    let version = Row::info("version", "Version", remodel_version::VERSION).help("The version of reModel running.");
    rows.push(out.row(cx, version, &[], |_, _| {}));
    out.group("Help", rows);
    if !super::game::has_own_rows(view) {
        let from = out.page.groups.len();
        super::game::testing(cx, out);
        if let Some(v) = view.system {
            let note = v.keepers_note(4);
            for entry in out.page.groups[from..].iter_mut().flat_map(|g| &mut g.entries) {
                if let Entry::Row(row) = entry {
                    row.scope_line = Some(note.clone());
                }
            }
        }
    }
}
