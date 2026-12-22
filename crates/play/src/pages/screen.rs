//! Screen: for now, the way to the menu's own page.

use super::{Cx, Out};
use crate::kit::spec::Row;
use crate::menu::{Page, Tab};

pub(super) fn build(_: &Cx, out: &mut Out) {
    let row = Row::link("screen", "Screen", "").help("Screen shape, fullscreen and the frame around the picture.");
    let rows = vec![out.goto(row, Page::Settings, Tab::Display)];
    out.group("", rows);
}
