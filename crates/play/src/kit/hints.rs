//! What the hint bar says, written from the focused item. A page can't set
//! it.

use super::bar::{cap, Cap, Hint, Rank};
use super::spec::{BackTo, Control, Dock, Ends, Layout, ListItem, Over, Row, StepBack, Steps};
use super::{Press, Source};

/// The hint bar's entries and the note at its right.
#[derive(Clone, Debug, Default)]
pub struct Bar {
    pub hints: Vec<Hint>,
    pub note: String,
}

/// What has focus.
#[derive(Clone, Copy, Debug)]
pub enum Focused<'a> {
    Row(&'a Row),
    /// A Device card's button.
    Device,
    /// A save slot's card: with or without a save in it, and what the page
    /// says A does with it.
    Slot {
        empty: bool,
        verb: Option<&'static str>,
    },
    Button(&'a str),
    Text,
    Nothing,
}

/// What the kit is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    No,
    Armed,
    Typing,
}

fn hint(caps: Vec<Cap>, what: &str, press: Option<Press>, rank: Rank) -> Hint {
    Hint { caps, what: what.into(), press, rank }
}

/// What X does to a changed row.
fn taking(row: &Row) -> &str {
    row.takes.as_deref().unwrap_or("Follow Settings")
}

/// What Del does to a row set at `place` ("This game", "Driving games").
fn remove_note(row: &Row, place: &str) -> String {
    if let Some(what) = &row.takes {
        let mut c = what.chars();
        return format!("Del: {}{}", c.next().map(|x| x.to_ascii_lowercase()).unwrap_or_default(), c.as_str());
    }
    let p = place.to_lowercase();
    match p.as_str() {
        "this game" => "Del: remove this game's setting".into(),
        _ if p.ends_with('s') && !p.ends_with("like this") => format!("Del: remove {p}' setting"),
        _ => format!("Del: remove the setting for {p}"),
    }
}

/// The word on a toast's button that [`Press::Undo`] presses too.
pub const UNDO: &str = "Undo";

/// The word on a toast's button to the Players page, which the same press
/// presses.
pub const PLAYERS: &str = "Players";

/// The cap of the press a toast's button takes.
pub fn undo_cap(pad: bool) -> Cap {
    cap(Press::Undo, if pad { Source::Pad } else { Source::Keys })
}

impl Bar {
    /// Name what undoes, before Back, while a toast offers it (a narrow bar
    /// drops others first).
    pub fn with_offer(mut self, source: Source, word: &str) -> Bar {
        let at = self.hints.iter().position(|h| h.rank == Rank::Last).unwrap_or(self.hints.len());
        self.hints.insert(at, hint(vec![cap(Press::Undo, source)], word, Some(Press::Undo), Rank::Last));
        self
    }
}

/// The entries for `layout` (under `over`) with `focused` focused.
pub fn bar(layout: &Layout, over: Option<&Over>, focused: Focused, source: Source, waiting: Waiting) -> Bar {
    let pad = source == Source::Pad;
    let one = |press: Press, what: &str, rank| hint(vec![cap(press, source)], what, Some(press), rank);
    let back = |what: &str| one(Press::Back, what, Rank::Last);
    let mut out = Bar::default();
    let h = &mut out.hints;
    match waiting {
        Waiting::Armed => {
            h.push(one(Press::Accept, "Confirm", Rank::Last));
            h.push(back("Cancel"));
            out.note = "Stops by itself after 10 s".into();
            return out;
        }
        Waiting::Typing => {
            h.push(hint(vec![Cap::Key("Enter")], "Keep", Some(Press::Accept), Rank::Last));
            h.push(hint(vec![Cap::Key("Esc")], "Drop", Some(Press::Back), Rank::Last));
            return out;
        }
        Waiting::No => {}
    }
    if let Focused::Row(Row { control: Control::Binding { listening: Some(l), .. }, .. }) = focused {
        if l.ends_with == Ends::Never {
            h.push(match l.hold_back {
                true => hint(vec![Cap::B], "Hold to end", Some(Press::Back), Rank::Last),
                false => back("End"),
            });
            out.note = "Nothing moves the menu until it ends".into();
            return out;
        }
        h.push(hint(vec![Cap::Key(l.ends_with.words())], "sets it", None, Rank::Normal));
        if pad && l.hold_back {
            h.push(hint(vec![Cap::B], "Hold to cancel", Some(Press::Back), Rank::Last));
        } else {
            h.push(back("Cancel"));
        }
        out.note = "Stops by itself after 10 s".into();
        return out;
    }
    if let (Layout::Seats(v), None) = (layout, over) {
        if v.joins {
            let caps = if pad { vec![Cap::Key("LB"), Cap::Key("RB")] } else { vec![Cap::Key("Space")] };
            h.push(hint(caps, "Join", None, Rank::Normal));
        }
        match focused {
            Focused::Button(label) => h.push(one(Press::Accept, label, Rank::Normal)),
            Focused::Row(Row { control: Control::Stepper { .. }, .. }) => {
                h.push(hint(vec![Cap::Arrows], "Change", Some(Press::Right), Rank::Normal));
            }
            _ => h.push(one(Press::Accept, "Choose", Rank::Normal)),
        }
        if v.seats.iter().any(|s| !s.rows.is_empty()) {
            h.push(hint(vec![Cap::UpDown], "Row", Some(Press::Down), Rank::Normal));
        }
        h.push(back("Back"));
        return out;
    }
    if let (Layout::Dock(d), None) = (layout, over) {
        return dock(d, focused, source);
    }
    match over {
        Some(Over::Question(q)) => {
            h.push(hint(vec![Cap::Arrows], "Button", Some(Press::Right), Rank::Normal));
            h.push(one(Press::Accept, "Choose", Rank::Normal));
            if !q.stays {
                h.push(back(if q.close.is_empty() { "Cancel" } else { &q.buttons[1 - q.safe.min(1)] }));
            }
            return out;
        }
        Some(Over::List(list)) => {
            h.push(hint(vec![Cap::UpDown], "Move", Some(Press::Down), Rank::Normal));
            if matches!(focused, Focused::Row(_)) {
                h.push(hint(vec![Cap::Arrows], "Change", Some(Press::Right), Rank::Normal));
            } else if list.items.iter().any(|i| matches!(i, ListItem::Choice { .. })) {
                h.push(one(Press::Accept, "Choose", Rank::Normal));
            }
            h.push(back("Close"));
            return out;
        }
        None => {}
    }
    if matches!(layout, Layout::Steps(s) if s.answers) && over.is_none() {
        h.push(hint(vec![Cap::Key("Any gamepad")], "answers", None, Rank::Normal));
        if pad {
            h.push(hint(vec![Cap::B], "Hold to stop", Some(Press::Back), Rank::Last));
            return out;
        }
    }
    if let Layout::Start(page) = layout {
        if matches!(focused, Focused::Row(_)) {
            h.push(one(Press::Accept, "Choose", Rank::Normal));
        }
        if !page.back.is_empty() {
            h.push(back(&page.back));
        }
        return out;
    }
    let (sections, sub_tabs) = match layout {
        Layout::Page(p) => (p.sections.len() > 1, p.sub_tabs.len() > 1),
        Layout::Game(g) => (g.tabs.len() > 1, false),
        _ => (false, false),
    };
    if matches!(layout, Layout::Page(_)) {
        h.push(hint(vec![Cap::UpDown], "Row", Some(Press::Down), Rank::Normal));
    }
    let change = |what| hint(vec![Cap::Arrows], what, Some(Press::Right), Rank::Normal);
    match focused {
        Focused::Row(row) if row.unavailable.is_none() => {
            match &row.control {
                Control::Stepper { .. } | Control::Switch { .. } | Control::Slider(_) => {
                    h.push(change("Change"));
                    // A step's side-by-side choice is taken with A.
                    if let (Layout::Steps(_), Some(what)) = (layout, row.accept_hint.as_deref()) {
                        h.push(one(Press::Accept, what, Rank::Normal));
                    }
                    // The Esc panel names A too: most of its rows use it.
                    if matches!(layout, Layout::Side(_)) && !matches!(row.control, Control::Slider(_)) {
                        h.push(one(Press::Accept, "Choose", Rank::Normal));
                    }
                }
                Control::List { .. } => h.push(one(Press::Accept, "Choose", Rank::Normal)),
                // (Only the dock has one, and it shows no hint bar.)
                Control::Strip { .. } => {}
                Control::Link { chevron, .. } => {
                    let usual = if *chevron { "Open" } else { "Choose" };
                    h.push(one(Press::Accept, row.accept_hint.as_deref().unwrap_or(usual), Rank::Normal))
                }
                Control::Binding { options, .. } => {
                    h.push(one(Press::Accept, "Set", Rank::Normal));
                    if !options.is_empty() {
                        let press = if pad { Press::Extra } else { Press::Options };
                        h.push(one(press, "Options", Rank::Normal));
                    }
                }
                Control::Text { .. } if pad && row.keyboard == 0 => {
                    h.push(hint(vec![Cap::Key("Keyboard")], "Needs a keyboard", None, Rank::Normal))
                }
                Control::Text { .. } => h.push(one(Press::Accept, "Type", Rank::Normal)),
                Control::Info { .. } | Control::Nothing => {}
            }
            if row.changed.is_some() {
                h.push(one(Press::SaveFor, taking(row), Rank::Normal));
            }
            if let Some(place) = row.changed.as_deref().filter(|_| !pad) {
                out.note = remove_note(row, place);
            }
        }
        // (One that can't be changed now can still be taken back.)
        Focused::Row(row) => {
            if row.changed.is_some() {
                h.push(one(Press::SaveFor, taking(row), Rank::Normal));
            }
            if let Some(place) = row.changed.as_deref().filter(|_| !pad) {
                out.note = remove_note(row, place);
            }
        }
        Focused::Nothing => {}
        Focused::Device => h.push(one(Press::Accept, "Choose", Rank::Normal)),
        // (An empty slot of the panel is saved to at once.)
        Focused::Slot { empty, verb } => {
            let what = match layout {
                Layout::Side(_) if empty => "Save here",
                _ => "Open",
            };
            if matches!(layout, Layout::Game(g) if g.shelf.tall) {
                h.push(change("Cover"));
            }
            // (A card with nothing to do says nothing.)
            if verb != Some("") {
                h.push(one(Press::Accept, verb.unwrap_or(what), Rank::Normal));
            }
        }
        Focused::Button(label) => match layout {
            // (Arrows that answer are no way between the buttons.)
            Layout::Steps(Steps { arrows: Some(what), .. }) => h.push(change(what)),
            // (Nothing to say for an action that is off.)
            Layout::Game(g) if !g.actions.iter().any(|a| a.off && a.label == label) => {
                h.push(one(Press::Accept, label, Rank::Normal));
            }
            Layout::Game(_) => {}
            _ => {
                h.push(one(Press::Accept, label, Rank::Normal));
                h.push(change("Button"));
            }
        },
        Focused::Text => h.push(change("Scroll")),
    }
    if let Layout::Steps(s) = layout {
        let also = s.also.iter().map(|(cap, what)| hint(vec![Cap::Key(cap)], what, None, Rank::Normal));
        // (Before "Button": what answers stands together.)
        let at = h.len().saturating_sub(usize::from(s.arrows.is_none() && matches!(focused, Focused::Button(_))));
        h.splice(at..at, also);
        out.note.clone_from(&s.aside);
    }
    if matches!(layout, Layout::Game(g) if g.shelf.tall) {
        h.push(one(Press::Extra, "More, title and fit", Rank::Normal));
    }
    let pair = |a: Press, b: Press, what: &str| hint(vec![cap(a, source), cap(b, source)], what, Some(b), Rank::First);
    if sections {
        h.push(pair(Press::SectionPrev, Press::SectionNext, "Section"));
    }
    if sub_tabs {
        h.push(pair(Press::SubPrev, Press::SubNext, "Tab"));
    }
    match layout {
        Layout::Dock(_) => h.push(back("Back")),
        Layout::Side(s) => h.push(back(match s.back {
            BackTo::Back => "Back",
            BackTo::Resume => "Resume",
        })),
        Layout::Steps(s) => {
            for (press, what) in &s.actions {
                h.push(one(*press, what, Rank::Normal));
            }
            h.push(back(match s.back {
                StepBack::Leave => "Leave",
                StepBack::PreviousStep => "Previous step",
                StepBack::Skip => "Skip",
            }))
        }
        Layout::Game(g) => h.push(back(match g.home {
            "Together" => "Back to Together",
            _ => "Back to games",
        })),
        Layout::Page(p) => {
            for (press, what) in &p.actions {
                h.push(one(*press, what, Rank::Normal));
            }
            h.push(back("Back"));
        }
        Layout::Start(_) | Layout::Under | Layout::Seats(_) => {}
    }
    out
}

/// The dock's hint bar: six entries at most, Y's "Hide" only where the rest
/// leave room for it.
fn dock(d: &Dock, focused: Focused, source: Source) -> Bar {
    let cap = |press: Press, source| dock_cap(d, press, source);
    let one = |press: Press, what: &str, rank| hint(vec![cap(press, source)], what, Some(press), rank);
    // (A pair of keys that stands for one cap of arrows.)
    let arrows = |one: Cap, a: Press, b: Press| match (source, d.keys.iter().any(|k| k.0 == a)) {
        (Source::Keys, true) => vec![cap(a, source), cap(b, source)],
        _ => vec![one],
    };
    let back = one(Press::Back, &d.back, Rank::Last);
    let mut out = Bar::default();
    let h = &mut out.hints;
    if d.hidden {
        h.push(one(Press::Extra, "Show the settings", Rank::Normal));
        if let Some(what) = &d.accept {
            h.push(one(Press::Accept, what, Rank::Normal));
        }
        h.push(back);
        out.note.clone_from(&d.note);
        return out;
    }
    h.push(hint(arrows(Cap::Arrows, Press::Left, Press::Right), "Setting", Some(Press::Right), Rank::Normal));
    h.push(hint(arrows(Cap::UpDown, Press::Up, Press::Down), "Change", Some(Press::Up), Rank::Normal));
    let row = match focused {
        Focused::Row(r) if r.unavailable.is_none() => Some(r),
        _ => None,
    };
    let button = row.is_some_and(|r| matches!(r.control, Control::Link { .. }));
    match &d.accept {
        Some(what) if !button => h.push(one(Press::Accept, what, Rank::Normal)),
        _ if button => h.push(one(Press::Accept, "Choose", Rank::Normal)),
        _ if row.is_some_and(|r| matches!(r.control, Control::List { .. })) => {
            h.push(one(Press::Accept, "List", Rank::Normal))
        }
        _ => {}
    }
    if let Some(row) = row.filter(|r| r.changed.is_some()) {
        h.push(one(Press::SaveFor, taking(row), Rank::Normal));
    }
    if let Some(what) = &d.triggers {
        let caps = vec![cap(Press::SubPrev, source), cap(Press::SubNext, source)];
        h.push(hint(caps, what, Some(Press::SubNext), Rank::Last));
    }
    if h.len() < 5 {
        h.push(one(Press::Extra, "Hide", Rank::Normal));
    }
    h.push(back);
    out
}

/// The cap for `press` on the dock: its own key where it has one.
pub(super) fn dock_cap(d: &Dock, press: Press, source: Source) -> Cap {
    let own = d.keys.iter().find(|k| k.0 == press).filter(|_| source == Source::Keys);
    own.map_or_else(|| cap(press, source), |k| Cap::Key(k.1))
}
