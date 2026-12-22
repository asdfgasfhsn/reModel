//! System: folders, help and leaving; the rows for testing where there is no
//! Game.

use super::{Cx, Did, Out};
use crate::kit::spec::{Entry, Group, Row};
use crate::kit::Value;
use crate::menu::{expand, Action, Folder, Page};

/// The row Esc on the launcher lands on.
pub(super) const QUIT: &str = "quit";

/// What a folder's row shows when none is chosen.
const DEFAULT: &str = "The default";

/// A folder's path, typed. Empty goes back to the default (the ROM folder has
/// none to go back to).
fn folder(
    cx: &Cx,
    out: &mut Out,
    folder: Folder,
    (id, name): (&str, &str),
    path: Option<&str>,
    note: &str,
    help: &str,
) -> Entry {
    let mut row = Row::text(id, name, path.unwrap_or(DEFAULT)).every_game().help(help);
    row.scope_line = Some(note.to_string());
    out.row(cx, row, &[], move |t, did| {
        if let Did::Set(Value::Text(text)) = did {
            // The field starts with what the row shows.
            let text = text.trim();
            let text = expand(text.strip_prefix(DEFAULT).unwrap_or(text).trim());
            match (folder, text.is_empty()) {
                (Folder::Roms, true) => {}
                (_, true) => t.actions.push(Action::SetFolder(folder, None)),
                (_, false) => t.actions.push(Action::SetFolder(folder, Some(text))),
            }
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
                "MAME sets, zips or folders. Type the folder's path, then Enter.",
            ),
            folder(
                cx,
                out,
                Folder::Packs,
                ("packs", "Texture packs"),
                v.packs.as_deref(),
                &format!("{} with a pack here. The default: {}", count(v.packs_found, ""), v.packs_default),
                "Each game's pack is in its own folder here. Empty goes back to the default.",
            ),
            folder(
                cx,
                out,
                Folder::Photos,
                ("photos", "Photos"),
                v.photos.as_deref(),
                &format!("The default: {}", v.photos_default),
                "Each game's photos go in its own folder here. Empty goes back to the default.",
            ),
        ];
        out.group("Folders", rows);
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
    if view.playing.is_none() {
        let row = Row::action(QUIT, "Quit reModel", "", false).help("Closes reModel.");
        let quit = out.row(cx, row, &[], |t, did| {
            if matches!(did, Did::Activate) {
                t.actions.push(Action::Quit);
            }
        });
        // Leaving stands apart, last, under no heading.
        out.page.groups.push(Group { title: None, entries: vec![quit] });
    }
}
