//! Controls: for now, the way to the menu's own Controls pages.

use super::{Cx, Out};
use crate::kit::spec::Row;
use crate::menu::{Page, Tab};

pub(super) fn build(cx: &Cx, out: &mut Out) {
    let mut rows = Vec::new();
    if cx.view.game.is_some() {
        let row = Row::link("controls", "Controls", "")
            .help("This game's buttons and axes, steering and rumble, and the controller check.");
        rows.push(out.goto(cx, row, Page::Controls, Tab::Display));
    } else {
        let row = Row::link("steering", "Steering and rumble", "")
            .help("Steering feel, pedals, sticks and rumble, for every game.");
        rows.push(out.goto(cx, row, Page::Steering, Tab::Display));
        let row = Row::link("players", "Players", "").help("Which controller is which player.");
        rows.push(out.goto(cx, row, Page::Players, Tab::Display));
    }
    out.group("", rows);
}
