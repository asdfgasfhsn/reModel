//! Display: the window, the game's pace, what takes lag off, and the overlay
//! that shows both.

use super::{Cx, Out};
use crate::hints::{run_ahead_help, run_ahead_max, run_ahead_note, run_ahead_shown, RUN_AHEAD};
use crate::kit::spec::{Entry, Row};
use crate::overlay::{Corner, Mode};

fn every_game(mut entry: Entry) -> Entry {
    if let Entry::Row(row) = &mut entry {
        *row = Row::every_game(row.clone());
    }
    entry
}

pub(super) fn build(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let full = super::screen::fullscreen(cx, out);
    out.group("Window", vec![full]);
    // A link or network game keeps what it started with: no rows for those.
    let fixed = view.running || view.link.is_some();
    let mut rows = Vec::new();
    if run_ahead_shown(view.game) && !fixed {
        let max = run_ahead_max(view.game);
        let help = run_ahead_help(view.game);
        let now = s.run_ahead.min(max);
        let list = RUN_AHEAD.iter().filter(|(n, _)| *n <= max).map(|(n, t)| (*n, t.to_string())).collect();
        let id = ("run_ahead", "Run-ahead");
        let mut row = out.pick(cx, id, &["run_ahead"], list, &now, &help, |t, v| t.s.run_ahead = v);
        if let Entry::Row(row) = &mut row {
            let mut note = run_ahead_note(view.run_ahead_room, max, now).unwrap_or_default();
            if view.run_ahead_dropped {
                note = "Switched off: it could not keep up. Choose it again to retry.".into();
            }
            row.scope_line = (!note.is_empty()).then_some(note).or_else(|| row.scope_line.take());
        }
        rows.push(row);
    }
    out.group("Input lag", rows);
    pace(cx, out);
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

/// The game's pace: in Display, and a chapter of a game's settings, where
/// players look for it.
pub(super) fn pace(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let fixed = view.running || view.link.is_some();
    // (The board's own speed: `Offers::exact_help`.)
    let help = view.offers.exact_help;
    let mut rows =
        vec![out.switch(cx, ("exact", "Exact arcade speed"), &["exact"], s.exact, help, |t, v| t.s.exact = v)];
    let (id, help) = (("smooth", "In-between frames"), "Draws extra frames for screens faster than 60 Hz.");
    if !fixed {
        // (A Model 3 set's in-betweens are its lister's, whatever the geometrizer.)
        rows.push(if s.geo_chip && !view.offers.model3 {
            out.unavailable(cx, id, &["smooth"], "Needs the Native geometrizer", help)
        } else {
            out.switch(cx, id, &["smooth"], s.smooth, help, |t, v| t.s.smooth = v)
        });
    }
    if let Some(vrr) = cx.vrr {
        let help = "For a G-Sync or FreeSync display, full screen: the display follows the game.";
        let row = out.switch(cx, ("vrr", "Variable refresh"), &[], vrr, help, |t, v| {
            if let Some(to) = t.prefs.vrr.as_deref_mut() {
                *to = v;
            }
        });
        let mut row = every_game(row);
        if let Entry::Row(row) = &mut row {
            // (Among rows that are one game's it says that it is not.)
            row.beside = cx.game().then(|| (false, "Every game".into()));
        }
        rows.push(row);
    }
    // (The chapter has the name already.)
    out.group(if cx.game() { "" } else { "Speed" }, rows);
}
