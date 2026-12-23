//! What the search needs of Controls: the rows of every tab and tuning page,
//! and going to one.

use super::{Controls, Sub, View, DEVICES, PAD, SHORTCUTS};
use crate::kit::spec::{Entry, Layout};

/// The pages under a tab's links, by the link's id.
const SUBS: [(&str, Sub, usize); 4] = [
    ("tuning", Sub::Wheel, DEVICES),
    ("steering", Sub::Steering, PAD),
    ("response", Sub::Response, PAD),
    ("rumble", Sub::Rumble, PAD),
];

/// A row of the page: where it is (tab, sub-page), its id, name, help, and
/// the place in words.
pub struct Row {
    pub at: (usize, Option<usize>),
    pub id: String,
    pub name: String,
    pub help: String,
    pub place: String,
}

impl Controls {
    pub fn index(&mut self, v: &View) -> Vec<Row> {
        let was = (self.tab, self.sub);
        let mut out = Vec::new();
        let mut links = Vec::new();
        for tab in 0..=SHORTCUTS {
            (self.tab, self.sub) = (tab, None);
            links.extend(self.rows(v, (tab, None), &mut out));
        }
        for (i, (link, sub, tab)) in SUBS.iter().enumerate() {
            if links.iter().any(|l| l == link) {
                (self.tab, self.sub) = (*tab, Some(*sub));
                self.rows(v, (*tab, Some(i)), &mut out);
            }
        }
        (self.tab, self.sub) = was;
        out
    }

    /// Add the screen's rows as it is now; returns their ids.
    fn rows(&self, v: &View, at: (usize, Option<usize>), out: &mut Vec<Row>) -> Vec<String> {
        let screen = self.screen(v);
        let Layout::Page(p) = screen.layout else { return Vec::new() };
        let tab = p.sub_tabs.get(at.0).map(|t| t.label.clone());
        let place = match (tab, p.sub_page) {
            (Some(t), _) => format!("Controls · {t}"),
            (None, Some(s)) => format!("Controls · {s}"),
            (None, None) => "Controls".into(),
        };
        let mut ids = Vec::new();
        for entry in p.groups.iter().flat_map(|g| &g.entries) {
            if let Entry::Row(r) = entry {
                ids.push(r.id.clone());
                let (id, name, help) = (r.id.clone(), r.name.clone(), r.help.clone());
                out.push(Row { at, id, name, help, place: place.clone() });
            }
        }
        ids
    }

    /// Show the tab, or the page under one of its links.
    pub fn go(&mut self, (tab, sub): (usize, Option<usize>)) {
        (self.tab, self.sub, self.choose) = (tab, sub.and_then(|i| SUBS.get(i)).map(|s| s.1), false);
    }
}
