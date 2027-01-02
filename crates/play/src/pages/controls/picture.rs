//! The picture of the pad, the keyboard, or the game's own kind of controls,
//! with what the game has on each part.

use super::binds::{self, Bind};
use super::View;
use crate::figure::{self, ArcadePart, Art, Figure, GunPart, KeyMark, Mark, Part, TwinPart, WheelPart};
use crate::joy::ClassSel;
use romset::bindings::joy::{ElementKind, JoyToken};
use romset::bindings::{Axis, Input};
use romset::controls::RoleKind as K;
use romset::{Cabinet, PadButton};

/// The picture of a tab. None: there is none of this kind of controls (flight
/// sticks, handlebars, boards and skis).
/// `listens`: what is pressed now is lit too.
pub fn figure(v: &View, class: ClassSel, listens: bool) -> Option<Figure> {
    let rows = binds::rows(v, class);
    let lit = |r: &Bind| v.focused == Some(r.id.as_str());
    match class {
        ClassSel::Keyboard => Some(keyboard(&rows, lit)),
        ClassSel::Pad => Some(pad(v, &rows, lit, listens)),
        ClassSel::Named => {
            let art = match v.b.kind()? {
                Cabinet::Driving => Art::Wheel,
                Cabinet::Gun => Art::Gun,
                Cabinet::TwinStick => Art::Twin,
                Cabinet::StickAndButtons => Art::Arcade,
                _ => return None,
            };
            Some(device(v, art, &rows, lit, listens))
        }
    }
}

/// The parts with what is on each, a name and its group.
#[derive(Default)]
struct Parts(Vec<(Mark, Vec<(String, String)>)>);

impl Parts {
    /// Add a row's name to its part: each part has one label.
    fn add(&mut self, part: Part, name: &str, group: &str, lit: bool, set: bool) {
        let at = self.0.iter().position(|m| m.0.part == part).unwrap_or_else(|| {
            self.0.push((Mark { part, text: String::new(), lit: false, set: false }, Vec::new()));
            self.0.len() - 1
        });
        let (m, names) = &mut self.0[at];
        (m.lit, m.set) = (m.lit | lit, m.set | set);
        if !names.iter().any(|n| n.0 == name) {
            names.push((name.into(), group.into()));
        }
    }

    fn marks(self) -> Vec<Mark> {
        self.0.into_iter().map(|(m, names)| Mark { text: label(m.part, &names), ..m }).collect()
    }
}

/// A row's name on a picture: "Stick" for "Stick up and down", which is on
/// the d-pad's two ways too.
fn short(r: &Bind) -> String {
    if matches!(r.kind(), Some(K::StickX | K::StickY)) && r.analog {
        "Stick".into()
    } else {
        r.said()
    }
}

/// One label for all of a part's names: "Trigger" for both players' triggers
/// (which are "Trigger" and "Trigger 2"), "Right stick" for its four ways.
fn label(part: Part, names: &[(String, String)]) -> String {
    let (first, group) = &names[0];
    match part {
        // Both players' part, by the first one's name.
        Part::Arcade(ArcadePart::Stick) => return "Stick".into(),
        Part::Arcade(_) => return first.clone(),
        _ => {}
    }
    let stick =
        matches!(part, Part::Pad(PadButton::LeftStick | PadButton::RightStick) | Part::Twin(_, TwinPart::Stick));
    let grouped = group.to_lowercase().ends_with("stick") && names.iter().all(|n| n.1 == *group);
    if stick && names.len() > 1 && grouped {
        return group.clone();
    }
    let second = |n: &str| n.strip_prefix(first.as_str()).is_some_and(|r| ["", "2", " 2", " (player 2)"].contains(&r));
    if names.iter().all(|n| second(&n.0)) {
        return first.clone();
    }
    names.iter().map(|n| n.0.as_str()).collect::<Vec<_>>().join(" / ")
}

fn pad(v: &View, rows: &[Bind], lit: impl Fn(&Bind) -> bool, listens: bool) -> Figure {
    let mut marks = Parts::default();
    for r in rows {
        let inputs: Vec<Input> = r.tokens().iter().filter_map(|t| Input::parse(t)).collect();
        let mut parts = figure::pad_parts(&inputs);
        let axes = r.tokens().iter().filter_map(|t| Axis::parse(t));
        parts.extend(axes.flat_map(|a| figure::axis_buttons(a.axis)).map(|b| Part::Pad(*b)));
        for p in parts {
            marks.add(p, &short(r), r.group(), lit(r), true);
        }
    }
    // A pad aims a gun with either stick.
    let c = v.b.controls();
    if c.aims_dials() || !c.guns.is_empty() && !c.gun_has_stick(0) {
        for p in [PadButton::LeftStick, PadButton::RightStick] {
            marks.add(Part::Pad(p), "Aim", "", false, true);
        }
    }
    let mut marks = marks.marks();
    if listens {
        for b in v.pad.pressed() {
            match marks.iter_mut().find(|m| m.part == Part::Pad(b)) {
                Some(m) => m.lit = true,
                // (Nothing is on it yet: its own name.)
                None => marks.push(Mark { part: Part::Pad(b), text: v.pad.style.name(b).into(), lit: true, set: true }),
            }
        }
    }
    Figure { art: Some(Art::pad(v.pad.style)), marks, ..Figure::default() }
}

fn keyboard(rows: &[Bind], lit: impl Fn(&Bind) -> bool) -> Figure {
    let drawn = figure::keyboard();
    let (mut keys, mut loose): (Vec<(String, KeyMark)>, Vec<String>) = (Vec::new(), Vec::new());
    for r in rows {
        let codes = r.tokens().iter().filter_map(|t| match Input::parse(t) {
            Some(Input::Key(k)) => Some(k),
            _ => None,
        });
        for code in codes {
            if !drawn.iter().any(|c| c.code == code) {
                loose.push(format!("{} ({})", r.said(), Input::Key(code).text()));
                continue;
            }
            match keys.iter_mut().find(|k| k.0 == code) {
                Some((_, m)) => (m.lit, m.clash) = (m.lit | lit(r), r.shares()),
                None => keys.push((code, KeyMark { bound: true, lit: lit(r), clash: false })),
            }
        }
    }
    Figure { keys, loose, ..Figure::default() }
}

/// "Views" for "Next view" and the view buttons together: the line has room
/// for little.
fn views(mut names: Vec<String>) -> Vec<String> {
    let view = |n: &String| n.starts_with("View ");
    let next = |n: &String| n == "Next view";
    if names.iter().any(view) && names.iter().any(next) {
        let at = names.iter().position(|n| view(n) || next(n)).unwrap_or(0);
        names.retain(|n| !view(n) && !next(n));
        names.insert(at, "Views".into());
    }
    names
}

/// "Gear 1 to 4" for four names that count up.
fn runs(names: Vec<String>) -> Vec<String> {
    let split = |n: &str| {
        let (word, number) = n.rsplit_once(' ')?;
        Some((word.to_string(), number.parse::<u32>().ok()?))
    };
    // Each with the word and number of the last one in its run.
    let mut out: Vec<(String, Option<(String, u32)>)> = Vec::new();
    for n in names {
        let at = split(&n);
        match (out.last_mut(), &at) {
            (Some((said, Some((word, last)))), Some((w, i))) if word == w && *i == *last + 1 => {
                let first = said.split(" to ").next().unwrap_or(said).to_string();
                (*said, *last) = (format!("{first} to {i}"), *i);
            }
            _ => out.push((n, at)),
        }
    }
    out.into_iter().map(|o| o.0).collect()
}

/// Where a part of the picture is, by what it does. (Which button is which on
/// the player's own device nobody knows.)
fn place(art: Art, kind: K) -> Option<Part> {
    Some(match (art, kind) {
        (Art::Wheel, K::Steer) => Part::Wheel(WheelPart::Rim),
        (Art::Wheel, K::Gas) => Part::Wheel(WheelPart::Gas),
        (Art::Wheel, K::Brake) => Part::Wheel(WheelPart::Brake),
        (Art::Wheel, K::ShiftUp) => Part::Wheel(WheelPart::PaddleRight),
        (Art::Wheel, K::ShiftDown) => Part::Wheel(WheelPart::PaddleLeft),
        (Art::Gun, K::Trigger) => Part::Gun(GunPart::Trigger),
        (Art::Twin, K::LeftLever(_)) => Part::Twin(true, TwinPart::Stick),
        (Art::Twin, K::RightLever(_)) => Part::Twin(false, TwinPart::Stick),
        // (Button 1 is the shot, 2 the dash.)
        (Art::Twin, K::LeftButton(1)) => Part::Twin(true, TwinPart::Trigger),
        (Art::Twin, K::RightButton(1)) => Part::Twin(false, TwinPart::Trigger),
        (Art::Twin, K::LeftButton(2)) => Part::Twin(true, TwinPart::Top),
        (Art::Twin, K::RightButton(2)) => Part::Twin(false, TwinPart::Top),
        (Art::Arcade, K::Lever(_) | K::StickX | K::StickY) => Part::Arcade(ArcadePart::Stick),
        (Art::Arcade, K::Button(n @ 1..=8)) => Part::Arcade(ArcadePart::Button(n)),
        (Art::Arcade, K::Start) => Part::Arcade(ArcadePart::MenuRight),
        (Art::Arcade, K::Coin) => Part::Arcade(ArcadePart::MenuLeft),
        _ => return None,
    })
}

fn device(v: &View, art: Art, rows: &[Bind], lit: impl Fn(&Bind) -> bool, listens: bool) -> Figure {
    let (mut marks, mut loose) = (Parts::default(), Vec::new());
    for r in rows {
        let set = !r.tokens().is_empty();
        match r.kind().and_then(|k| place(art, k)) {
            Some(part) => marks.add(part, &short(r), r.group(), lit(r) || listens && pressed(v, r), set),
            None if set => loose.push(r.said()),
            None => {}
        }
    }
    let note = matches!(art, Art::Twin | Art::Arcade).then_some("The game's actions; your buttons may sit elsewhere.");
    Figure { art: Some(art), marks: marks.marks(), loose: views(runs(loose)), note, ..Figure::default() }
}

/// Whether what a row has is pressed or moved now.
fn pressed(v: &View, r: &Bind) -> bool {
    r.tokens().iter().filter_map(|t| JoyToken::parse(t)).any(|t| {
        let live = v.joy.live(t.device).into_iter().find(|l| l.element == t.element);
        live.is_some_and(|l| match (l.raw, l.cal) {
            (Some(x), _) if t.element.kind != ElementKind::Axis => x.abs() > 0.5,
            (Some(x), Some(c)) => c.read(t.part, x).abs() > 0.3,
            _ => false,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parts_label_says_all_that_is_on_it() {
        let of = |part, names: &[(&str, &str)]| {
            label(part, &names.iter().map(|n| (n.0.to_string(), n.1.to_string())).collect::<Vec<_>>())
        };
        let (stick, button) = (Part::Pad(PadButton::RightStick), Part::Pad(PadButton::South));
        let ways = [("Right up", "Right stick"), ("Right down", "Right stick")];
        assert_eq!(of(stick, &ways), "Right stick");
        // A button for two of a stick's own buttons is no stick.
        let two = [("Left shot", "Left stick"), ("Left dash", "Left stick")];
        assert_eq!(of(button, &two), "Left shot / Left dash");
        assert_eq!(of(button, &[("Jump", ""), ("Jump tail", "")]), "Jump / Jump tail");
        assert_eq!(of(button, &[("Trigger", "Player 1 gun"), ("Trigger 2", "Player 2 gun")]), "Trigger");
        assert_eq!(of(button, &[("Start", "Cabinet"), ("Start (player 2)", "Cabinet")]), "Start");
    }

    #[test]
    fn names_that_count_up_are_one() {
        let names = ["Gear 1", "Gear 2", "Gear 3", "Neutral", "View 1", "View 3", "Start"];
        let got = runs(names.map(String::from).to_vec());
        assert_eq!(got, ["Gear 1 to 3", "Neutral", "View 1", "View 3", "Start"]);
    }
}
