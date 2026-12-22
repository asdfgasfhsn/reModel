//! Game: for now, the way to the menu's own page.

use super::{Cx, Out};
use crate::kit::spec::Row;
use crate::menu::{Page, Tab};

pub(super) fn build(_: &Cx, out: &mut Out) {
    let row = Row::link("game", "Game", "").help("Free play, the geometrizer and factory settings.");
    let rows = vec![out.goto(row, Page::Settings, Tab::More)];
    out.group("", rows);
}
