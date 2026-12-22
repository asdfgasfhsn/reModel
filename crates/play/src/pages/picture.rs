//! Picture: for now, the way to the menu's own page.

use super::{Cx, Out};
use crate::kit::spec::Row;
use crate::menu::{Page, Tab};

pub(super) fn build(_: &Cx, out: &mut Out) {
    let row = Row::link("picture", "Picture styles", "").help("Picture style, brightness and the rendering settings.");
    let rows = vec![out.goto(row, Page::Picture, Tab::Display)];
    out.group("", rows);
}
