//! A control profile: bindings by what an input is for ("gas", "gear 2")
//! instead of a game's own name for it, so one wheel set up once serves
//! every driving game. `<data>/controls/kind-driving.txt`:
//!
//! ```text
//! os = windows
//! steer.axis = joy:1209:0001/a0
//! gas.axis = joy:1209:0001/a2
//! shiftup = joy:1209:0001/b5
//! shiftup = KeyA
//! ```
//!
//! The slots are named as in a game's `controls.txt` with the role in place
//! of the input's name. Between the manifest and the game's own lines, each
//! class of device on its own: a line of keys leaves the pad's bindings as
//! the manifest has them. `key:none` and `pad:none` clear a class.

use super::joy::{self, JoyToken};
use super::{Accepts, Axis, Bindings, Input, Slot, Value};
use crate::controls::RoleKind;

/// Which of a role's slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// A button.
    Button,
    /// An analog's axis, and what holds it at either end.
    Axis,
    Neg,
    Pos,
}

/// A role's slot: what a profile binds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RoleSlot {
    pub role: RoleKind,
    pub side: Side,
}

/// The roles a driving profile has, in the order players see them.
pub const DRIVING: &[RoleKind] = &[
    RoleKind::Steer,
    RoleKind::Gas,
    RoleKind::Brake,
    RoleKind::ShiftUp,
    RoleKind::ShiftDown,
    RoleKind::Gear(1),
    RoleKind::Gear(2),
    RoleKind::Gear(3),
    RoleKind::Gear(4),
    RoleKind::Neutral,
    RoleKind::View(1),
    RoleKind::View(2),
    RoleKind::View(3),
    RoleKind::View(4),
    RoleKind::Coin,
    RoleKind::Start,
    RoleKind::Service,
    RoleKind::Test,
];

/// A driving role's name in a profile.
pub fn role_name(r: RoleKind) -> Option<String> {
    Some(match r {
        RoleKind::Steer => "steer".into(),
        RoleKind::Gas => "gas".into(),
        RoleKind::Brake => "brake".into(),
        RoleKind::ShiftUp => "shiftup".into(),
        RoleKind::ShiftDown => "shiftdown".into(),
        RoleKind::Gear(n) => format!("gear{n}"),
        RoleKind::Neutral => "neutral".into(),
        RoleKind::View(n) => format!("view{n}"),
        RoleKind::Coin => "coin".into(),
        RoleKind::Start => "start".into(),
        RoleKind::Service => "service".into(),
        RoleKind::Test => "test".into(),
        _ => return None,
    })
}

/// What players see a driving role called.
pub fn role_label(r: RoleKind) -> Option<String> {
    Some(match r {
        RoleKind::Steer => "Steering".into(),
        RoleKind::Gas => "Gas".into(),
        RoleKind::Brake => "Brake".into(),
        RoleKind::ShiftUp => "Shift up".into(),
        RoleKind::ShiftDown => "Shift down".into(),
        RoleKind::Gear(n) => format!("Gear {n}"),
        RoleKind::Neutral => "Neutral".into(),
        RoleKind::View(n) => format!("View {n}"),
        RoleKind::Coin => "Coin".into(),
        RoleKind::Start => "Start".into(),
        RoleKind::Service => "Service".into(),
        RoleKind::Test => "Test".into(),
        _ => return None,
    })
}

/// Whether a driving role is an analog input.
pub fn role_analog(r: RoleKind) -> bool {
    matches!(r, RoleKind::Steer | RoleKind::Gas | RoleKind::Brake)
}

impl RoleSlot {
    pub fn name(&self) -> String {
        let r = role_name(self.role).unwrap_or_default();
        match self.side {
            Side::Button => r,
            Side::Axis => format!("{r}.axis"),
            Side::Neg => format!("{r}-"),
            Side::Pos => format!("{r}+"),
        }
    }

    pub fn parse(s: &str) -> Option<RoleSlot> {
        DRIVING.iter().find_map(|&role| {
            let sides: &[Side] = if role_analog(role) { &[Side::Axis, Side::Neg, Side::Pos] } else { &[Side::Button] };
            sides.iter().map(|&side| RoleSlot { role, side }).find(|x| x.name() == s)
        })
    }
}

/// What a profile says of one slot: per class, nothing (`None`: the
/// manifest's stand) or its bindings (none, on purpose, if empty).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub keys: Option<Vec<String>>,
    pub pad: Option<Vec<super::PadButton>>,
    /// The pad axis (an `.axis` slot).
    pub axis: Option<Axis>,
    pub joy: Option<Vec<JoyToken>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    slots: Vec<(RoleSlot, Entry)>,
    /// Lines for named devices from other systems, kept as they are.
    foreign: joy::Foreign,
}

impl Profile {
    /// Read a profile; lines that don't parse, or bind a key in `reserved`,
    /// are ignored.
    pub fn parse(text: &str, reserved: &[&str]) -> Profile {
        Profile::parse_on(text, reserved, joy::this_os())
    }

    pub(super) fn parse_on(text: &str, reserved: &[&str], here: &str) -> Profile {
        let (mut p, mut os) = (Profile::default(), String::new());
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            let Some((name, value)) = line.split_once('=').filter(|_| !line.starts_with('#')) else { continue };
            let (name, value) = (name.trim(), value.trim());
            if name == "os" {
                os = value.to_ascii_lowercase();
                continue;
            }
            let slot = RoleSlot::parse(name);
            if let Some(tokens) = joy::parse_list(value) {
                if os != here {
                    p.foreign.keep(&os, line);
                } else if let (Some(slot), Some(t)) = (slot, tokens) {
                    p.entry(slot).joy = Some(t);
                }
                continue;
            }
            let Some(slot) = slot else { continue };
            if slot.side == Side::Axis {
                if let Some(a) = Axis::parse(value) {
                    p.entry(slot).axis = Some(a);
                }
                continue;
            }
            let (mut keys, mut pad, mut ok) = (None::<Vec<String>>, None::<Vec<_>>, true);
            for t in value.split_whitespace() {
                match t {
                    "key:none" => keys = Some(Vec::new()),
                    "pad:none" => pad = Some(Vec::new()),
                    t => match Input::parse(t) {
                        Some(Input::Key(k)) if !reserved.contains(&k.as_str()) => keys.get_or_insert_default().push(k),
                        Some(Input::Pad(b)) => pad.get_or_insert_default().push(b),
                        _ => ok = false,
                    },
                }
            }
            if ok {
                let e = p.entry(slot);
                (e.keys, e.pad) = (keys.or(e.keys.take()), pad.or(e.pad.take()));
            }
        }
        p
    }

    /// The profile as stored; empty when it says nothing.
    pub fn text(&self) -> String {
        self.text_on(joy::this_os())
    }

    pub(super) fn text_on(&self, here: &str) -> String {
        let mut out = String::new();
        for (s, e) in &self.slots {
            if let Some(a) = e.axis {
                out += &format!("{} = {}\n", s.name(), a.token());
            }
            let mut t: Vec<String> = Vec::new();
            match &e.keys {
                Some(k) if k.is_empty() => t.push("key:none".into()),
                k => t.extend(k.iter().flatten().cloned()),
            }
            match &e.pad {
                Some(b) if b.is_empty() => t.push("pad:none".into()),
                b => t.extend(b.iter().flatten().map(|b| Input::Pad(*b).token())),
            }
            if !t.is_empty() {
                out += &format!("{} = {}\n", s.name(), t.join(" "));
            }
        }
        let line = |(s, e): &(RoleSlot, Entry)| Some(format!("{} = {}\n", s.name(), joy::list_text(e.joy.as_ref()?)));
        out + &self.foreign.text(here, &self.slots.iter().filter_map(line).collect::<String>())
    }

    /// `theirs` (the file as someone else left it) with what this one changed
    /// since `base` on top.
    pub fn merged(&self, base: &Profile, theirs: &Profile) -> Profile {
        fn pick<T: Clone + PartialEq>(ours: &T, base: &T, theirs: &mut T) {
            if ours != base {
                *theirs = ours.clone();
            }
        }
        let (mut out, none) = (theirs.clone(), Entry::default());
        for s in self.slots.iter().chain(&base.slots).map(|s| s.0) {
            let (a, b) = (self.get(s).unwrap_or(&none), base.get(s).unwrap_or(&none));
            if a != b {
                let t = out.entry(s);
                pick(&a.keys, &b.keys, &mut t.keys);
                pick(&a.pad, &b.pad, &mut t.pad);
                pick(&a.axis, &b.axis, &mut t.axis);
                pick(&a.joy, &b.joy, &mut t.joy);
            }
        }
        out
    }

    pub fn get(&self, s: RoleSlot) -> Option<&Entry> {
        self.slots.iter().find(|x| x.0 == s).map(|x| &x.1)
    }

    /// The slot's entry, made if there is none.
    pub fn entry(&mut self, s: RoleSlot) -> &mut Entry {
        let i = self.slots.iter().position(|x| x.0 == s).unwrap_or_else(|| {
            self.slots.push((s, Entry::default()));
            self.slots.len() - 1
        });
        &mut self.slots[i].1
    }

    /// Set a slot's named devices (`None`: say nothing).
    pub fn set_joy(&mut self, s: RoleSlot, v: Option<Vec<JoyToken>>) {
        self.entry(s).joy = v;
    }

    pub fn slots(&self) -> &[(RoleSlot, Entry)] {
        &self.slots
    }

    /// The system whose lines it holds while it has none of this one's.
    pub fn other_system(&self) -> Option<&str> {
        self.foreign.first().filter(|_| self.slots.iter().all(|s| s.1.joy.is_none()))
    }
}

/// Where a slot's bindings come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Manifest,
    Profile,
    Game,
}

impl Bindings {
    /// The role slot game slot `s` is (player 1's and the cabinet's own).
    pub fn role_slot(&self, s: Slot) -> Option<RoleSlot> {
        let c = self.controls;
        let (name, side) = match s {
            Slot::Button(i) => (c.buttons[i].name, Side::Button),
            Slot::Axis(i) => (c.analogs[i].name, Side::Axis),
            Slot::Neg(i) => (c.analogs[i].name, Side::Neg),
            Slot::Pos(i) => (c.analogs[i].name, Side::Pos),
            _ => return None,
        };
        let r = c.role_of(name).filter(|r| r.player <= 1 && role_name(r.kind).is_some())?;
        Some(RoleSlot { role: r.kind, side })
    }

    /// The manifest's bindings, then `profile`, then the game's own lines.
    pub fn with_profile(
        controls: &'static crate::Controls,
        profile: &Profile,
        overrides: &str,
        reserved: &[&str],
    ) -> Bindings {
        Bindings::layered(Bindings::defaults(controls).under(profile), overrides, reserved, joy::this_os())
    }

    /// Take a changed profile, keeping the game's own changes.
    pub fn set_profile(&mut self, profile: &Profile, reserved: &[&str]) {
        *self = Bindings::with_profile(self.controls, profile, &self.overrides(), reserved);
    }

    /// Put `profile` over these bindings, which are the manifest's.
    pub(super) fn under(mut self, profile: &Profile) -> Bindings {
        for i in 0..self.slots.len() {
            let slot = self.slots[i].0;
            let Some(e) = self.role_slot(slot).and_then(|r| profile.get(r)) else { continue };
            if let Some(j) = &e.joy {
                self.profile_joy.push((slot, j.clone()));
            }
            let value = match (&self.slots[i].1, self.accepts(slot)) {
                (_, Accepts::Axis) => e.axis.map(Value::Axis),
                (Value::Inputs(old), _) if e.keys.is_some() || e.pad.is_some() => {
                    let of = |key: bool| old.iter().filter(move |i| matches!(i, Input::Key(_)) == key).cloned();
                    let mut v: Vec<Input> = match &e.keys {
                        Some(k) => k.iter().cloned().map(Input::Key).collect(),
                        None => of(true).collect(),
                    };
                    match &e.pad {
                        Some(b) => v.extend(b.iter().map(|b| Input::Pad(*b))),
                        None => v.extend(of(false)),
                    }
                    Some(Value::Inputs(v))
                }
                _ => None,
            };
            if let Some(v) = value {
                self.slots[i].1 = v.clone();
                self.defaults[i] = v;
                self.from_profile.push(slot);
            }
        }
        self
    }

    /// The named devices that drive `slot`: the game's own lines, else the
    /// profile's; none in the manifest.
    pub fn joy_for(&self, slot: Slot) -> &[JoyToken] {
        self.joy(slot).or_else(|| self.profile_joy(slot)).unwrap_or(&[])
    }

    fn profile_joy(&self, slot: Slot) -> Option<&[JoyToken]> {
        self.profile_joy.iter().find(|j| j.0 == slot).map(|j| &j.1[..])
    }

    /// Where [`joy_for`](Self::joy_for)'s come from.
    pub fn joy_source(&self, slot: Slot) -> Source {
        match (self.joy(slot), self.profile_joy(slot)) {
            (Some(_), _) => Source::Game,
            (_, Some(_)) => Source::Profile,
            _ => Source::Manifest,
        }
    }

    /// Where the keys and pad bindings of `slot` come from.
    pub fn source(&self, slot: Slot) -> Source {
        if !self.is_default(slot) {
            Source::Game
        } else if self.from_profile.contains(&slot) {
            Source::Profile
        } else {
            Source::Manifest
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{PadAxis, PadButton, RESERVED_KEYS};
    use super::*;
    use crate::games;

    const TEXT: &str = "steer.axis = LeftStickX\nshiftup = KeyP\nview1 = pad:none\nos = linux\nsteer.axis = joy:346e:0004/a0\ngas.axis = joy:346e:0004/a2\nshiftup = joy:346e:0004/b5\n";

    fn t(s: &str) -> JoyToken {
        JoyToken::parse(s).unwrap()
    }

    fn game(id: &str, profile: &str, own: &str) -> Bindings {
        let c = &games::find(id).unwrap().controls;
        let p = Profile::parse_on(profile, RESERVED_KEYS, "linux");
        Bindings::layered(Bindings::defaults(c).under(&p), own, RESERVED_KEYS, "linux")
    }

    #[test]
    fn a_profile_round_trips() {
        let p = Profile::parse_on(TEXT, RESERVED_KEYS, "linux");
        let again = Profile::parse_on(&p.text_on("linux"), RESERVED_KEYS, "linux");
        assert_eq!(p, again);
        assert_eq!(Profile::parse_on("", RESERVED_KEYS, "linux").text_on("linux"), "");
        for &r in DRIVING {
            assert!(role_label(r).is_some());
            let side = if role_analog(r) { Side::Axis } else { Side::Button };
            let s = RoleSlot { role: r, side };
            assert_eq!(RoleSlot::parse(&s.name()), Some(s));
        }
    }

    /// One wheel in the profile reaches every driving game, whatever each
    /// calls its inputs.
    #[test]
    fn a_wheel_in_the_profile_reaches_every_driving_game() {
        for g in games::ALL.iter().filter(|g| g.cabinet == crate::Cabinet::Driving) {
            let b = game(g.id, TEXT, "");
            let steer = g.controls.analogs.iter().position(|a| a.steering).unwrap();
            assert_eq!(b.joy_for(Slot::Axis(steer)), [t("joy:346e:0004/a0")], "{}", g.id);
            let gas = b.slot_named("gas.axis").unwrap_or_else(|| panic!("{}", g.id));
            assert_eq!(b.joy_for(gas), [t("joy:346e:0004/a2")]);
            assert_eq!(b.joy_source(gas), Source::Profile);
            assert_eq!(b.joy_for(b.slot_named("brake.axis").unwrap()), []);
            let up = b.slot_named("shiftup").unwrap();
            assert_eq!(b.joy_for(up), [t("joy:346e:0004/b5")]);
            assert_eq!(b.overrides(), "", "{}: nothing of the game's own", g.id);
        }
    }

    #[test]
    fn each_class_comes_from_its_own_highest_layer() {
        let b = game("daytona", TEXT, "gas.axis = RightStickY\nshiftup = KeyJ\n");
        let s = |n: &str| b.slot_named(n).unwrap();
        // An old line decides the pad; the wheel's gas still comes from the profile.
        assert_eq!(b.get(s("gas.axis")).unwrap().axis().axis, PadAxis::RightStickY);
        assert_eq!((b.source(s("gas.axis")), b.joy_source(s("gas.axis"))), (Source::Game, Source::Profile));
        // Keys and pad together, as it always was.
        assert_eq!(b.get(s("shiftup")).unwrap().inputs(), [Input::Key("KeyJ".into())]);
        // The profile's own lines decide a class each: view 1 keeps its key, loses the pad's.
        assert_eq!(b.get(s("view1")).unwrap().inputs(), [Input::Key("KeyV".into())]);
        assert_eq!((b.source(s("view1")), b.source(s("view2"))), (Source::Profile, Source::Manifest));
        // With no game line, the profile's key joins the manifest's pad buttons.
        let up = game("daytona", TEXT, "");
        let v = up.get(up.slot_named("shiftup").unwrap()).unwrap().inputs().to_vec();
        assert_eq!(v[0], Input::Key("KeyP".into()));
        assert!(v.contains(&Input::Pad(PadButton::RightShoulder)) && !v.contains(&Input::Key("KeyA".into())));
        // A game can say none, or its own.
        let own = game("daytona", TEXT, "os = linux\ngas.axis = joy:none\nsteer.axis = joy:346e:0004/a9\n");
        assert_eq!(own.joy_for(own.slot_named("gas.axis").unwrap()), []);
        assert_eq!(own.joy_source(own.slot_named("gas.axis").unwrap()), Source::Game);
    }

    #[test]
    fn a_profile_from_another_system_is_kept_and_not_used() {
        let mut p = Profile::parse_on(TEXT, RESERVED_KEYS, "windows");
        assert_eq!(p.other_system(), Some("linux"));
        assert!(p.slots().iter().all(|s| s.1.joy.is_none()));
        assert!(p.text_on("windows").contains("os = linux\nsteer.axis = joy:346e:0004/a0\n"));
        assert!(p.text_on("windows").contains("shiftup = KeyP\n"), "keys are the same everywhere");
        p.set_joy(RoleSlot::parse("gas.axis").unwrap(), Some(vec![t("joy:346e:0004/a1")]));
        assert!(p.text_on("windows").contains("os = windows\ngas.axis = joy:346e:0004/a1\nos = linux\nsteer.axis"));
        assert_eq!(p.other_system(), None);
    }

    #[test]
    fn changes_go_on_top_of_what_someone_else_wrote() {
        let read = |t: &str| Profile::parse_on(t, RESERVED_KEYS, "linux");
        let s = |n: &str| RoleSlot::parse(n).unwrap();
        let base = read("os = linux\ngas.axis = joy:346e:0004/a2\nbrake.axis = joy:346e:0004/a5\n");
        let theirs = read("shiftup = KeyP\nos = linux\ngas.axis = joy:346e:0004/a2\nbrake.axis = joy:346e:0004/a7\n");
        let mut ours = base.clone();
        ours.set_joy(s("gas.axis"), Some(vec![t("joy:346e:0004/a9")]));
        let m = ours.merged(&base, &theirs);
        assert_eq!(m.get(s("gas.axis")).unwrap().joy, Some(vec![t("joy:346e:0004/a9")]), "changed here");
        assert_eq!(m.get(s("brake.axis")).unwrap().joy, Some(vec![t("joy:346e:0004/a7")]), "changed there");
        assert_eq!(m.get(s("shiftup")).unwrap().keys, Some(vec!["KeyP".to_string()]));
    }

    /// No profile: exactly the bindings there were.
    #[test]
    fn an_empty_profile_changes_nothing() {
        for g in games::ALL {
            let (a, b) = (Bindings::defaults(&g.controls), game(g.id, "", ""));
            assert_eq!(a.slots(), b.slots(), "{}", g.id);
            assert!(b.slots().iter().all(|s| b.joy_for(s.0).is_empty() && b.source(s.0) == Source::Manifest));
        }
    }
}
