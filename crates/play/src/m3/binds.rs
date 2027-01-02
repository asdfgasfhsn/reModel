//! The Model 3 player's bindings. A game's controls are a manifest in
//! romset (`romset::games::model3_controls`, the same form as a Model 2
//! game's), which the Model 2 player's Controls page shows and edits as
//! `romset::Bindings`, and `settings` keeps the changes to as Model 2's
//! are kept. [`Layout::binds`] turns those into what the player reads its
//! inputs by.
//!
//! How a manifest names its controls (`.p2`, the gear lever's steps, the
//! coin chute's pad input) is said in `model3_controls`. The mouse's
//! bindings (a gun's aim and its buttons) are fixed here ([`MOUSE`]): the
//! page names them on the buttons they work too.
//!
//! Named devices (a wheel, pedals, a shifter: `crate::joy`) are bound as
//! a Model 2 game's are, in the same `romset::Bindings`: the game's own
//! lines, then its kind of cabinet's profile (`controls/kind-driving.txt`
//! and so on, `Bindings::joy_for`), so a wheel set up once drives either
//! board's games. Each of their elements is an [`Input::Joy`].

use gilrs::{Axis, Button};
use model3::controls::{Control, Kind};
use romset::bindings::joy::JoyToken;
use romset::bindings::{Bindings, Input as Bound, Slot};
use romset::controls::AxisUse;
use romset::{PadAxis, PadButton};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

/// What a person works a game with: a key, the mouse (its buttons, and
/// where it points in the picture: across, or down if `true`) or a
/// gamepad (its buttons, and a stick's axis, the other way round if
/// `true`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Input {
    Key(KeyCode),
    Mouse(MouseButton),
    Point(bool),
    Pad(Button),
    Stick(Axis, bool),
    /// A stick pushed one way (`true`: left or down), as a key: its
    /// push times the binding's amount. Only a remap makes these (a
    /// stick's direction in the keys of a wheel's or a dial's way).
    Dir(Axis, bool),
    /// An element of a named device, read as a Model 2 game reads it
    /// (`crate::joy::Joy`): bound to an analog's axis, how that analog
    /// moves (its position, past the device's calibration and the
    /// player's wheel tuning); else held as a button (an axis past half
    /// its travel).
    Joy(JoyToken, Option<AxisUse>),
}

/// What an input does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    /// Holds the named control of `player` (0: the gamepad's own
    /// player's) at `amount` while it is held: 1, or for a wheel's or a
    /// dial's two keys -1 and 1. A stick gives its own amount, and a
    /// pedal or a switch on a stick only its half.
    Hold(&'static str, u8, f32),
    /// Moves the gear lever a place up (`true`) or down.
    Shift(bool),
    /// Puts the gear lever in a place: 1 to 4, or 0 neutral (an H gate's
    /// buttons, as a Model 2 game's shifter has them).
    Gear(u8),
}

pub type Bind = (Input, Does);

/// The mouse's bindings, the first player's, for a game with the control
/// each works: it aims a gun (across and down) and its buttons shoot. They
/// are the player's own, never remapped: Model 2's mouse is its player's
/// too (`romset::Gun`), and a Model 3 gun's aim is a pair of dials, not a
/// Model 2 gun's place in the view. The manifests' labels name them.
const MOUSE: [(Input, &str); 9] = [
    (Input::Point(false), "aimx"),
    (Input::Point(true), "aimy"),
    (Input::Mouse(MouseButton::Left), "trigger"),
    (Input::Mouse(MouseButton::Right), "reload"),
    (Input::Mouse(MouseButton::Left), "leftshot"),
    (Input::Mouse(MouseButton::Right), "rightshot"),
    // `swtrilgy`'s, whose lever the mouse aims by itself (`super::lever`).
    (Input::Mouse(MouseButton::Left), "fire0"),
    (Input::Mouse(MouseButton::Right), "fire1"),
    (Input::Mouse(MouseButton::Middle), "event0"),
];

/// What a button of the manifest works.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Works {
    /// The control's name, and whose it is for its keys and its pad
    /// buttons (0: the pad's own player's).
    control: &'static str,
    keys: u8,
    pad: u8,
    /// What it does to the gear lever, instead of holding a control.
    lever: Option<Lever>,
}

/// What a button does to the gear lever.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lever {
    /// A step up (`true`) or down.
    Step(bool),
    /// A place (0 neutral).
    Place(u8),
}

impl Works {
    /// What manifest button `name` works, by `model3_controls`'s rules.
    fn of(name: &'static str, shifter: Option<&romset::Shifter>) -> Works {
        let lever = shifter.and_then(|s| match s.gears.iter().position(|g| *g == name) {
            Some(i) => Some(Lever::Place(i as u8 + 1)),
            None if name == s.neutral => Some(Lever::Place(0)),
            None if name == s.up || name == s.down => Some(Lever::Step(name == s.up)),
            None => None,
        });
        if lever.is_some() {
            return Works { control: name, keys: 1, pad: 0, lever };
        }
        match name.strip_suffix(".p2") {
            Some(control) => Works { control, keys: 2, pad: 2, lever: None },
            // One coin chute does for both players' pads.
            None if name == "coin" => Works { control: name, keys: 1, pad: 1, lever: None },
            None => Works { control: name, keys: 1, pad: 0, lever: None },
        }
    }

    /// What an input bound to it does: `keys` for a key's (or a named
    /// device's: it plays for the player whose input it is bound to, as
    /// on Model 2), else a pad's.
    fn does(&self, keys: bool) -> Does {
        match self.lever {
            Some(Lever::Step(up)) => Does::Shift(up),
            Some(Lever::Place(n)) => Does::Gear(n),
            None => Does::Hold(self.control, if keys { self.keys } else { self.pad }, 1.0),
        }
    }
}

/// A game's bindings as a manifest for the menu and `romset::Bindings`,
/// and what each of its buttons works.
#[derive(Clone)]
pub struct Layout {
    pub controls: &'static romset::Controls,
    /// By the manifest's buttons.
    works: Vec<Works>,
    /// The mouse's bindings, which are not remapped.
    fixed: Vec<Bind>,
}

/// The manifest of `set`'s controls (`romset::games::model3_controls`):
/// the launcher's Controls page for a Model 3 set edits the bindings of
/// the same manifest the player plays by.
pub fn controls_of(set: &str) -> &'static romset::Controls {
    romset::games::model3_controls::of(set)
}

/// How many players one cabinet of a game with `controls` seats, as the
/// Model 2 player's `cabinet::cabinet_players`: 2 if the second player has
/// controls of their own besides a start button, else 1.
pub fn players(controls: &[Control]) -> usize {
    if controls.iter().any(|c| c.player == 2 && c.name != "start") {
        2
    } else {
        1
    }
}

/// The keys of player 1's game buttons in a few words ("Arrows, X V Z"),
/// for the keyboard's line on the Players page (`cabinet::keys_of`): not
/// the cabinet's switches, nor a `.p2` button's (player 2's own keys).
pub fn keys_summary(b: &Bindings) -> String {
    crate::cabinet::keys_of(b, |name| {
        let lever = matches!(name, "gearup" | "geardown" | "gear1" | "gear2" | "gear3" | "gear4" | "neutral");
        !name.ends_with(".p2") && !lever && !matches!(name, "coin" | "start" | "service" | "test")
    })
}

/// A stick's axis pushed one way (`back`: as `Input::Stick`) as the stick
/// direction the manifest names.
fn dir_button(axis: Axis, back: bool) -> Option<PadButton> {
    use PadButton::*;
    Some(match (axis, back) {
        (Axis::LeftStickY, false) => LeftStickUp,
        (Axis::LeftStickY, true) => LeftStickDown,
        (Axis::LeftStickX, true) => LeftStickLeft,
        (Axis::LeftStickX, false) => LeftStickRight,
        (Axis::RightStickY, false) => RightStickUp,
        (Axis::RightStickY, true) => RightStickDown,
        (Axis::RightStickX, true) => RightStickLeft,
        (Axis::RightStickX, false) => RightStickRight,
        _ => return None,
    })
}

/// The other way round: a stick direction as an axis and a way.
fn dir_axis(b: PadButton) -> Option<(Axis, bool)> {
    [Axis::LeftStickX, Axis::LeftStickY, Axis::RightStickX, Axis::RightStickY]
        .into_iter()
        .flat_map(|a| [(a, false), (a, true)])
        .find(|&(a, back)| dir_button(a, back) == Some(b))
}

/// A whole axis as the player reads it (gilrs's, the other way round if
/// `back`) as the manifest's: x right and y down, inverted if need be.
fn pad_axis(axis: Axis, back: bool) -> Option<romset::bindings::Axis> {
    let (a, invert) = match axis {
        Axis::LeftStickX => (PadAxis::LeftStickX, back),
        Axis::LeftStickY => (PadAxis::LeftStickY, !back),
        Axis::RightStickX => (PadAxis::RightStickX, back),
        Axis::RightStickY => (PadAxis::RightStickY, !back),
        _ => return None,
    };
    Some(romset::bindings::Axis { axis: a, invert })
}

impl Layout {
    /// The layout of `set`, whose board has `controls`: its manifest, what
    /// each of its buttons works, and the mouse's bindings for those of
    /// `controls` it works.
    pub fn of_set(set: &str, controls: &[Control]) -> Layout {
        let manifest = controls_of(set);
        let works = manifest.buttons.iter().map(|b| Works::of(b.name, manifest.shifter.as_ref())).collect();
        let fixed = MOUSE
            .iter()
            .filter(|(_, name)| controls.iter().any(|c| c.name == *name && c.player == 1))
            .map(|&(input, name)| (input, Does::Hold(name, 1, 1.0)))
            .collect();
        Layout { controls: manifest, works, fixed }
    }

    /// How keys and pad buttons move each of `controls` (the board's, by
    /// its order): the manifest's key ramp of a wheel's or a dial's
    /// analog, `model3_controls::KEY_RAMP` for a pedal (a button in the
    /// manifest, as players press it); None for a switch or a gun's aim,
    /// which go where they are held at once.
    pub fn key_ramps(&self, controls: &[Control]) -> Vec<Option<romset::KeyRamp>> {
        controls
            .iter()
            .map(|c| match c.kind {
                Kind::Pedal(..) => Some(romset::games::model3_controls::KEY_RAMP),
                Kind::Wheel(..) => self.controls.analogs.iter().find(|a| a.name == c.name).and_then(|a| a.key_ramp),
                Kind::Switch(..) | Kind::Aim(..) => None,
            })
            .collect()
    }

    /// What the player reads its inputs by, from `b` (this layout's
    /// manifest's bindings, the player's changes on them).
    pub fn binds(&self, b: &Bindings) -> Vec<Bind> {
        let mut out = self.fixed.clone();
        let key = |k: &Bound| match k {
            Bound::Key(name) => crate::controls::key_code(name).map(Input::Key),
            Bound::Pad(p) => match dir_axis(*p) {
                Some((axis, back)) => Some(Input::Stick(axis, back)),
                None => {
                    Some(Input::Pad(crate::controls::button(*p))).filter(|i| *i != Input::Pad(gilrs::Button::Unknown))
                }
            },
        };
        for (slot, value) in b.slots() {
            // A named device's elements bound to it: the game's own lines,
            // else its kind's profile's (as a Model 2 game's).
            let joy = b.joy_for(*slot).iter().copied();
            match *slot {
                Slot::Button(i) => {
                    let w = self.works[i];
                    for bound in value.inputs() {
                        let Some(input) = key(bound) else { continue };
                        out.push((input, w.does(matches!(bound, Bound::Key(_)))));
                    }
                    out.extend(joy.map(|t| (Input::Joy(t, None), w.does(true))));
                }
                Slot::Axis(i) => {
                    let name = self.controls.analogs[i].name;
                    let how = self.controls.axis_use(i);
                    out.extend(joy.map(|t| (Input::Joy(t, Some(how)), Does::Hold(name, 1, 1.0))));
                    let a = value.axis();
                    let turn = if a.invert { -1.0 } else { 1.0 };
                    let pad = |b: PadButton| Input::Pad(crate::controls::button(b));
                    match a.axis {
                        PadAxis::None => {}
                        PadAxis::LeftTrigger => out.push((pad(PadButton::LeftTrigger), Does::Hold(name, 0, turn))),
                        PadAxis::RightTrigger => out.push((pad(PadButton::RightTrigger), Does::Hold(name, 0, turn))),
                        PadAxis::Triggers => {
                            out.push((pad(PadButton::RightTrigger), Does::Hold(name, 0, turn)));
                            out.push((pad(PadButton::LeftTrigger), Does::Hold(name, 0, -turn)));
                        }
                        stick => {
                            let (axis, back) =
                                [Axis::LeftStickX, Axis::LeftStickY, Axis::RightStickX, Axis::RightStickY]
                                    .into_iter()
                                    .flat_map(|x| [(x, false), (x, true)])
                                    .find(|&(x, back)| {
                                        pad_axis(x, back)
                                            == Some(romset::bindings::Axis { axis: stick, invert: a.invert })
                                    })
                                    .expect("a stick's axis");
                            out.push((Input::Stick(axis, back), Does::Hold(name, 0, 1.0)));
                        }
                    }
                }
                Slot::Neg(i) | Slot::Pos(i) => {
                    let name = self.controls.analogs[i].name;
                    let way = if matches!(slot, Slot::Neg(_)) { -1.0 } else { 1.0 };
                    out.extend(joy.map(|t| (Input::Joy(t, None), Does::Hold(name, 1, way))));
                    for bound in value.inputs() {
                        let Some(input) = key(bound) else { continue };
                        out.push(match input {
                            Input::Key(_) => (input, Does::Hold(name, 1, way)),
                            Input::Stick(axis, back) => (Input::Dir(axis, back), Does::Hold(name, 0, way)),
                            _ => (input, Does::Hold(name, 0, way)),
                        });
                    }
                }
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model3::controls;
    use romset::bindings::{Value, RESERVED_KEYS};

    /// A set of each Model 3 game (docs/games/), and some of their other
    /// sets.
    pub const SETS: [&str; 28] = [
        "vf3a",
        "vf3tb",
        "fvipers2",
        "vs2",
        "vs299b",
        "scud",
        "scudj",
        "srally2",
        "daytona2",
        "dayto2pe",
        "harley",
        "lostwsga",
        "spikeout",
        "spikeofe",
        "von2",
        "von254g",
        "skichamp",
        "magtruck",
        "bass",
        "getbass",
        "lemans24",
        "dirtdvls",
        "eca",
        "ecap",
        "swtrilgy",
        "swtrilgyp",
        "oceanhun",
        "lamachin",
    ];

    fn on_keys(input: &Input) -> bool {
        matches!(input, Input::Key(_) | Input::Mouse(_) | Input::Point(_))
    }

    /// Bindings as a set, to compare.
    fn sorted(binds: &[Bind]) -> Vec<String> {
        let mut v: Vec<String> = binds.iter().map(|b| format!("{b:?}")).collect();
        v.sort();
        v.dedup();
        v
    }

    /// A player's remap of `layout`'s defaults that keeps every control
    /// bound and no input on two: the first player's first two buttons
    /// swap their keys, the first then gets KeyP (which no game has) in
    /// place of its first, and the first analog's axis is inverted. Read
    /// back from the text the settings keep, which is returned too.
    fn remap(layout: &Layout) -> (Bindings, String) {
        let mut b = Bindings::defaults(layout.controls);
        let with_keys: Vec<Slot> = b
            .slots()
            .iter()
            .filter(|(slot, v)| {
                matches!(slot, Slot::Button(_)) && v.inputs().iter().any(|i| matches!(i, Bound::Key(_)))
            })
            .map(|s| s.0)
            .collect();
        let keys = |b: &Bindings, s: Slot| -> Vec<Bound> {
            b.get(s).unwrap().inputs().iter().filter(|i| matches!(i, Bound::Key(_))).cloned().collect()
        };
        let pads = |b: &Bindings, s: Slot| -> Vec<Bound> {
            b.get(s).unwrap().inputs().iter().filter(|i| matches!(i, Bound::Pad(_))).cloned().collect()
        };
        // Swap the keys of two of the first player's buttons.
        let mine: Vec<Slot> = with_keys
            .iter()
            .copied()
            .filter(|&s| matches!(s, Slot::Button(i) if layout.works[i].keys == 1 && layout.works[i].lever.is_none()))
            .collect();
        if let [x, y, ..] = mine[..] {
            let (kx, ky) = (keys(&b, x), keys(&b, y));
            let (px, py) = (pads(&b, x), pads(&b, y));
            b.set(x, Value::Inputs(ky.into_iter().chain(px).collect()));
            b.set(y, Value::Inputs(kx.into_iter().chain(py).collect()));
        }
        let first = mine[0];
        b.assign(first, Some(0), Bound::Key("KeyP".into()), RESERVED_KEYS).unwrap();
        if let Some(axis) = b.slots().iter().map(|s| s.0).find(|s| matches!(s, Slot::Axis(_))) {
            b.invert(axis);
        }
        let text = b.overrides();
        assert!(!text.is_empty());
        let again = Bindings::with_overrides(layout.controls, &text, RESERVED_KEYS);
        assert_eq!(again.overrides(), text, "the changes read back as they were written");
        (again, text)
    }

    /// The committed controls files (`crates/play/golden/`, a remap as
    /// `remap` makes it, written as the menu writes it) still read as the
    /// remap they were, every line of them: a control renamed, or a
    /// binding spelled another way, fails here. A player's remaps must
    /// load in every later reModel (docs/play.md, "Files").
    /// `REMODEL_BLESS=1` writes them again, only for a deliberate change.
    #[test]
    fn the_golden_controls_files_still_read() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("golden");
        for set in ["vf3a", "srally2"] {
            let layout = Layout::of_set(set, &controls::of(set));
            let path = dir.join(format!("model3-{set}-controls-1.txt"));
            if std::env::var_os("REMODEL_BLESS").is_some() {
                let head =
                    format!("# remodel-play controls for model3/{set} (only changes from its defaults); format 1\n");
                std::fs::write(&path, head + &remap(&layout).1).unwrap();
            }
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let loaded = Bindings::with_overrides(layout.controls, &text, RESERVED_KEYS);
            let lines: String = text.lines().filter(|l| !l.starts_with('#')).map(|l| format!("{l}\n")).collect();
            assert!(!lines.is_empty(), "{set}");
            assert_eq!(loaded.overrides(), lines, "{set}: every line of the file still reads as it did");
        }
    }

    /// What a set's controls are for a player, in words: the seats, the
    /// manifest the Controls page shows (its buttons and analogs in order,
    /// their default keys and pad inputs, labels and steering), and every
    /// binding the player plays by with the defaults (the mouse's too),
    /// sorted. The key ramp is the feel's, pinned in `feel`'s tests.
    fn described(set: &str) -> String {
        let controls = controls::of(set);
        let layout = Layout::of_set(set, &controls);
        let mut out = format!("players {}\n", players(&controls));
        let defaults = Bindings::defaults(layout.controls);
        out += &format!("keys summary {:?}\n", keys_summary(&defaults));
        for b in layout.controls.buttons {
            out += &format!("button {} keys={:?} pad={:?} label={:?}\n", b.name, b.keys, b.pad, b.label());
        }
        for a in layout.controls.analogs {
            out += &format!(
                "analog {} axis={:?} neg={:?} pos={:?} pad_neg={:?} pad_pos={:?} steering={} label={:?}\n",
                a.name,
                a.axis,
                a.keys_neg,
                a.keys_pos,
                a.pad_neg,
                a.pad_pos,
                a.steering,
                a.label()
            );
        }
        for b in sorted(&layout.binds(&defaults)) {
            out += &format!("bind {b}\n");
        }
        out
    }

    /// Every Model 3 set the launcher lists plays with the controls it
    /// always had: its default keys, pad inputs, labels and bindings as
    /// the committed file (`crates/play/golden/model3-default-controls.txt`)
    /// gives them, sets of the same controls together. Saved remaps are
    /// changes from these defaults, so a default that moves changes what a
    /// player's file means. `REMODEL_BLESS=1` writes it again, only for a
    /// deliberate change.
    #[test]
    fn every_sets_default_controls_are_as_they_were() {
        let mut groups: Vec<(Vec<&str>, String)> = Vec::new();
        for e in romset::games::model3::SETS {
            let d = described(e.id);
            match groups.iter_mut().find(|(_, g)| *g == d) {
                Some((sets, _)) => sets.push(e.id),
                None => groups.push((vec![e.id], d)),
            }
        }
        let mut text = String::from(
            "# The default controls of each Model 3 set, as the player plays by them\n\
             # (crates/play/src/m3/binds.rs, every_sets_default_controls_are_as_they_were).\n",
        );
        for (sets, d) in &groups {
            text += &format!("\n[{}]\n{d}", sets.join(" "));
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("golden/model3-default-controls.txt");
        if std::env::var_os("REMODEL_BLESS").is_some() {
            std::fs::write(&path, &text).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if want != text {
            let at = want.lines().zip(text.lines()).position(|(a, b)| a != b).unwrap_or(0);
            let line = |t: &str| t.lines().nth(at).unwrap_or("").to_string();
            panic!("line {}: was {:?}, is {:?}", at + 1, line(&want), line(&text));
        }
    }

    /// Each set's bindings, as the player plays by them: the defaults as
    /// the manifest gives them back, and a remap of them.
    fn both(set: &str) -> [(&'static str, Vec<Bind>); 2] {
        let layout = Layout::of_set(set, &controls::of(set));
        let defaults = layout.binds(&Bindings::defaults(layout.controls));
        let remapped = layout.binds(&remap(&layout).0);
        [("defaults", defaults), ("remapped", remapped)]
    }

    /// The defaults store as no changes: nothing for the files.
    #[test]
    fn the_defaults_are_no_changes() {
        for set in SETS {
            let layout = Layout::of_set(set, &controls::of(set));
            assert_eq!(Bindings::defaults(layout.controls).overrides(), "", "{set}");
        }
    }

    /// Every control of every game has a key (or the mouse) and a
    /// gamepad's input: the first player's on the keys, both players'
    /// on their pads. Only the cabinet's service and test switches have
    /// no pad's. So with the defaults, and with a remap.
    #[test]
    fn every_control_of_every_game_is_bound() {
        for set in SETS {
            let controls = controls::of(set);
            for (which, binds) in both(set) {
                let missing = |on: fn(&Input) -> bool, c: &Control, ways: &[f32]| {
                    ways.iter().any(|&way| {
                        !binds.iter().any(|(input, does)| {
                            on(input)
                                && match *does {
                                    Does::Hold(name, player, amount) => {
                                        name == c.name
                                            && (player == c.player || player == 0)
                                            && (matches!(input, Input::Stick(..) | Input::Point(_)) || amount == way)
                                    }
                                    Does::Shift(_) | Does::Gear(_) => c.name.starts_with("gear"),
                                }
                        })
                    })
                };
                // A lever of places alone (`eca`'s H gate, beside its
                // own shift buttons) has no steps on the keys or the pad,
                // and its places none of their own (the owner's call,
                // 2026-12-31): a shifter or a remap binds them.
                let places_alone =
                    romset::games::model3_controls::of(set).shifter.as_ref().is_some_and(|s| s.up.is_empty());
                for c in controls.iter().filter(|c| !(places_alone && c.name.starts_with("gear"))) {
                    // A wheel or a dial on keys has a key each way.
                    let ways: &[f32] = if matches!(c.kind, Kind::Wheel(..)) { &[-1.0, 1.0] } else { &[1.0] };
                    if c.player == 1 || c.name == "start" {
                        assert!(!missing(on_keys, c, ways), "{set} ({which}): {} has no key", c.name);
                    }
                    if !["service", "test"].contains(&c.name) {
                        let on_pad = |input: &Input| !on_keys(input);
                        assert!(
                            !missing(on_pad, c, &[1.0]),
                            "{set} ({which}): player {}'s {} has no pad's input",
                            c.player,
                            c.name
                        );
                    }
                }
            }
        }
    }

    /// No key, button or way of a stick works two of a game's controls,
    /// with the defaults or the remap.
    #[test]
    fn no_input_works_two_controls_of_a_game() {
        for set in SETS {
            let controls = controls::of(set);
            for (which, binds) in both(set) {
                let mut works = std::collections::HashMap::<Input, (&str, u8)>::new();
                for (input, does) in binds {
                    let what = match does {
                        Does::Hold(name, player, _) => (name, player),
                        Does::Shift(_) | Does::Gear(_) => ("the gear lever", 1),
                    };
                    // A wheel, a dial or an aim on a stick takes both its ways.
                    let whole = |name| {
                        controls.iter().any(|c| c.name == name && matches!(c.kind, Kind::Wheel(..) | Kind::Aim(..)))
                    };
                    let places = match input {
                        Input::Stick(axis, _) if whole(what.0) => {
                            vec![Input::Stick(axis, false), Input::Stick(axis, true)]
                        }
                        Input::Dir(axis, back) => vec![Input::Stick(axis, back)],
                        _ => vec![input],
                    };
                    // Two dials the manifest puts on one axis with the same
                    // keys are one pair the player moves together
                    // (`skichamp`'s incline and swing, as `skisuprg`'s).
                    let manifest = romset::games::model3_controls::of(set);
                    let analog = |n: &str| manifest.analogs.iter().find(|a| a.name == n);
                    let paired = |a: (&str, u8), b: (&str, u8)| {
                        a.1 == b.1
                            && analog(a.0).zip(analog(b.0)).is_some_and(|(x, y)| {
                                x.axis == y.axis && x.keys_neg == y.keys_neg && x.keys_pos == y.keys_pos
                            })
                    };
                    for place in places {
                        let had = works.insert(place, what);
                        assert!(
                            had.is_none_or(|had| had == what || paired(had, what)),
                            "{set} ({which}): {place:?} works {had:?} and {what:?}"
                        );
                    }
                }
            }
        }
    }

    /// A remap is kept and read back as the Model 2 player's are (the
    /// same file, under the set's own place), and plays as it was made.
    #[test]
    fn a_remap_is_saved_loaded_and_played_by() {
        for set in ["vf3a", "srally2", "lostwsga", "scudj"] {
            let controls = controls::of(set);
            let layout = Layout::of_set(set, &controls);
            let (b, text) = remap(&layout);
            let id = format!("{}-{}", super::super::menu::id_of(set), std::process::id());
            crate::settings::save_bindings_of(&id, None, &b);
            let file = crate::settings::data_dir().join(&id).join("controls.txt");
            let kept = std::fs::read_to_string(&file).unwrap();
            assert!(kept.ends_with(&text), "{set}: {kept}");
            let loaded = crate::settings::load_bindings_of(&id, None, layout.controls, &Default::default());
            assert_eq!(loaded.overrides(), text, "{set}");
            assert_eq!(sorted(&layout.binds(&loaded)), sorted(&layout.binds(&b)), "{set}");
            // KeyP now works what the first button's first key did.
            let first = b.slots().iter().find(|(_, v)| v.inputs().contains(&Bound::Key("KeyP".into()))).unwrap().0;
            let Slot::Button(i) = first else { panic!("{set}: KeyP on {first:?}") };
            assert!(layout.binds(&loaded).iter().any(|(input, does)| {
                *input == Input::Key(KeyCode::KeyP) && *does == Does::Hold(layout.works[i].control, 1, 1.0)
            }));
            // Back to the defaults: no file.
            let mut reset = loaded;
            reset.reset_all();
            crate::settings::save_bindings_of(&id, None, &reset);
            assert!(!file.exists(), "{set}");
            assert_eq!(
                sorted(&layout.binds(&reset)),
                sorted(&layout.binds(&Bindings::defaults(layout.controls))),
                "{set}"
            );
        }
    }

    /// A clone reads its parent's remap until it has its own.
    #[test]
    fn a_clone_plays_by_its_parents_remap_until_it_has_its_own() {
        let layout = Layout::of_set("scudj", &controls::of("scudj"));
        let pid = std::process::id();
        let (parent, child) = (format!("model3/scud-{pid}"), format!("model3/scudj-{pid}"));
        let (b, text) = remap(&layout);
        crate::settings::save_bindings_of(&parent, None, &b);
        let read = crate::settings::load_bindings_of(&child, Some(&parent), layout.controls, &Default::default());
        assert_eq!(read.overrides(), text);
        // Its own (the defaults again) keeps an empty file, so the parent's stay away.
        let mut own = read;
        own.reset_all();
        crate::settings::save_bindings_of(&child, Some(&parent), &own);
        let read = crate::settings::load_bindings_of(&child, Some(&parent), layout.controls, &Default::default());
        assert_eq!(read.overrides(), "");
    }

    /// A stick's way put in a wheel's keys turns it that way as far as the
    /// stick is pushed; an axis inverted or on the triggers comes out so.
    #[test]
    fn sticks_and_triggers_in_a_wheels_slots() {
        let controls = controls::of("srally2");
        let layout = Layout::of_set("srally2", &controls);
        let mut b = Bindings::defaults(layout.controls);
        let wheel = layout.controls.analogs.iter().position(|a| a.name == "wheel").unwrap();
        b.assign(Slot::Neg(wheel), None, Bound::Pad(PadButton::RightStickLeft), RESERVED_KEYS).unwrap();
        let binds = layout.binds(&b);
        assert!(binds.contains(&(Input::Dir(Axis::RightStickX, true), Does::Hold("wheel", 0, -1.0))));
        b.invert(Slot::Axis(wheel));
        assert!(layout.binds(&b).contains(&(Input::Stick(Axis::LeftStickX, true), Does::Hold("wheel", 0, 1.0))));
        b.set(Slot::Axis(wheel), Value::Axis(romset::bindings::Axis { axis: PadAxis::Triggers, invert: false }));
        let binds = layout.binds(&b);
        assert!(binds.contains(&(Input::Pad(Button::RightTrigger2), Does::Hold("wheel", 0, 1.0))));
        assert!(binds.contains(&(Input::Pad(Button::LeftTrigger2), Does::Hold("wheel", 0, -1.0))));
    }

    /// What the Controls page lists: the players' controls by name, the
    /// mouse's beside them, a gear lever's steps.
    #[test]
    fn the_page_names_the_controls() {
        let labels = |set: &str| -> Vec<String> {
            let layout = Layout::of_set(set, &controls::of(set));
            layout.controls.buttons.iter().map(|b| b.label()).collect()
        };
        let vf3 = labels("vf3a");
        assert!(vf3.contains(&"Start (player 2)".to_string()) && vf3.contains(&"Punch".to_string()), "{vf3:?}");
        let gun = labels("lostwsga");
        assert!(gun.contains(&"Trigger".to_string()), "{gun:?}");
        assert!(labels("srally2").contains(&"View 1".to_string()));
        assert!(labels("scud").contains(&"Gear up".to_string()), "{:?}", labels("scud"));
    }

    /// A Model 3 cabinet seats two where the second player has controls of
    /// their own (the Players screen's seats), and the keyboard's line there
    /// names player 1's keys.
    #[test]
    fn players_and_their_keys() {
        let n = |set: &str| players(&controls::of(set));
        assert_eq!(
            (n("vf3a"), n("fvipers2"), n("vs2"), n("lostwsga"), n("magtruck"), n("oceanhun")),
            (2, 2, 2, 2, 2, 2)
        );
        assert_eq!((n("daytona2"), n("scud"), n("von2"), n("spikeout"), n("skichamp")), (1, 1, 1, 1, 1));
        let vf3 = Layout::of_set("vf3a", &controls::of("vf3a"));
        assert_eq!(keys_summary(&Bindings::defaults(vf3.controls)), "Arrows, X V Z A");
    }
}
