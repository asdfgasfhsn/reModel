//! Speed and input lag: for now, the way to the menu's own page.

use super::{Cx, Out};
use crate::kit::spec::Row;
use crate::menu::{Page, Tab};

pub(super) fn build(_: &Cx, out: &mut Out) {
    let row = Row::link("speed", "Speed and input lag", "").help("Exact speed, run-ahead and the performance overlay.");
    let rows = vec![out.goto(row, Page::Settings, Tab::Motion)];
    out.group("", rows);
}
