//! Speed and input lag: the game's pace, what takes lag off, and the overlay
//! that shows both.

use super::{Cx, Out};
use crate::hints::{run_ahead_help, run_ahead_max, run_ahead_note, run_ahead_shown, RUN_AHEAD};
use crate::kit::spec::{Entry, Row};
use crate::overlay::{Corner, Mode};

/// A link or network game keeps what it started with.
const FIXED: &str = "Fixed in link play";

fn every_game(mut entry: Entry) -> Entry {
    if let Entry::Row(row) = &mut entry {
        *row = Row::every_game(row.clone());
    }
    entry
}

pub(super) fn build(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let fixed = view.running || view.link.is_some();
    let help = "The board's 57.5 frames a second. Off runs one a refresh: about 4% fast.";
    let mut rows =
        vec![out.switch(cx, ("exact", "Exact arcade speed"), &["exact"], s.exact, help, |t, v| t.s.exact = v)];
    let (id, help) = (("smooth", "In-between frames"), "Draws extra frames for screens faster than 60 Hz.");
    rows.push(if fixed {
        out.unavailable(cx, id, &["smooth"], FIXED, help)
    } else if s.geo_chip {
        out.unavailable(cx, id, &["smooth"], "Needs the Native geometrizer", help)
    } else {
        out.switch(cx, id, &["smooth"], s.smooth, help, |t, v| t.s.smooth = v)
    });
    out.group("Speed", rows);
    let mut rows = Vec::new();
    if run_ahead_shown(view.game) {
        let max = run_ahead_max(view.game);
        let (id, help) = (("run_ahead", "Run-ahead"), run_ahead_help(view.game));
        let help = help.as_str();
        rows.push(if fixed {
            out.unavailable(cx, id, &["run_ahead"], FIXED, help)
        } else {
            let now = s.run_ahead.min(max);
            let list = RUN_AHEAD.iter().filter(|(n, _)| *n <= max).map(|(n, t)| (*n, t.to_string())).collect();
            let mut row = out.pick(cx, id, &["run_ahead"], list, &now, help, |t, v| t.s.run_ahead = v);
            if let Entry::Row(row) = &mut row {
                let mut note = run_ahead_note(view.run_ahead_room, max, now).unwrap_or_default();
                if view.run_ahead_dropped {
                    note = "Switched off: it could not keep up. Choose it again to retry.".into();
                }
                row.scope_line = (!note.is_empty()).then_some(note);
            }
            row
        });
    }
    if let Some(vrr) = cx.vrr {
        let help = "For a G-Sync or FreeSync display, fullscreen: the display follows the game.";
        let row = out.switch(cx, ("vrr", "Variable refresh"), &[], vrr, help, |t, v| {
            if let Some(to) = t.prefs.vrr.as_deref_mut() {
                *to = v;
            }
        });
        rows.push(every_game(row));
    }
    out.group("Input lag", rows);
    if let Some(o) = cx.overlay {
        let modes = Mode::ALL.iter().map(|m| (*m, m.label().to_string())).collect();
        let help = "Frame rate and speed over the game. F7 cycles it while playing.";
        let id = ("overlay", "Performance overlay");
        let mode = out.pick(cx, id, &[], modes, &o.mode, help, |t, v| {
            if let Some(to) = t.prefs.overlay.as_deref_mut() {
                to.mode = v;
            }
        });
        let corners = Corner::ALL.iter().map(|c| (*c, c.label().to_string())).collect();
        let help = "The top corner the performance overlay sits in.";
        let corner = out.pick(cx, ("corner", "Overlay corner"), &[], corners, &o.corner, help, |t, v| {
            if let Some(to) = t.prefs.overlay.as_deref_mut() {
                to.corner = v;
            }
        });
        out.group("Overlay", vec![every_game(mode), every_game(corner)]);
    }
}
