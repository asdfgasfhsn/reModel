//! The page from the kit's events to the bindings, and its limits.

use super::scenes::{Desk, GAMES, PEDALS, WHEEL};
use super::*;
use crate::figure::Part;
use crate::joy::source::Id as DeviceId;
use crate::joy::{Class, RoleRef, Setup as State};
use crate::kit::limits::problems;
use crate::kit::spec::StepBack;
use crate::kit::Value;
use romset::bindings::joy::Element;
use romset::bindings::Capture as Pressed;
use romset::controls::RoleKind as K;
use romset::{PadAxis, PadButton};

const A: fn(u16) -> Element = Element::axis;
/// A button with a number that is a joystick's on every system (on Linux those
/// start at BTN_TRIGGER; below are keys).
const B: fn(u16) -> Element = |n| Element::button(0x120 + n);

fn page(d: &mut Desk) -> Page {
    match d.screen().layout {
        Layout::Page(p) => p,
        l => panic!("{l:?}"),
    }
}

fn steps(d: &mut Desk) -> Steps {
    match d.screen().layout {
        Layout::Steps(s) => s,
        l => panic!("{l:?}"),
    }
}

fn find(d: &mut Desk, id: &str) -> Row {
    let p = page(d);
    let rows = p.groups.into_iter().flat_map(|g| g.entries);
    let mut rows = rows.filter_map(|e| if let Entry::Row(r) = e { Some(r) } else { None });
    rows.find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id}"))
}

fn input(d: &mut Desk, id: &str) -> String {
    match find(d, id).control {
        Control::Binding { input, .. } => input,
        c => panic!("{c:?}"),
    }
}

fn options(d: &mut Desk, id: &str) -> Vec<String> {
    match find(d, id).control {
        Control::Binding { options, .. } => options,
        c => panic!("{c:?}"),
    }
}

fn option(d: &mut Desk, id: &str, name: &str) -> Vec<Outcome> {
    let i = options(d, id).iter().position(|o| o == name).unwrap_or_else(|| panic!("{id} has no {name}"));
    d.act(Event::Option(id.into(), i))
}

fn cards(d: &mut Desk) -> Vec<DeviceState> {
    let p = page(d);
    let list = p.groups.iter().flat_map(|g| &g.entries);
    let list = list.filter_map(|e| if let Entry::Device(d) = e { Some(d.info.state.clone()) } else { None });
    list.chain(p.devices.iter().map(|d| d.state.clone())).collect()
}

fn listening(d: &mut Desk, id: &str) -> Option<String> {
    match find(d, id).control {
        Control::Binding { listening, .. } => listening.map(|l| l.prompt),
        _ => None,
    }
}

fn words(out: &[Outcome]) -> String {
    let of = |o: &Outcome| if let Outcome::Toast(t) = o { format!("{} {}\n", t.word, t.text) } else { String::new() };
    out.iter().map(of).collect()
}

/// Every tab and sub-page of the page as it is.
fn all(d: &mut Desk) -> Vec<Screen> {
    let mut v = Vec::new();
    for tab in 0..4 {
        d.act(Event::SubTab(tab));
        v.push(d.screen());
    }
    for (tab, links) in [(DEVICES, &["tuning"][..]), (PAD, &["steering", "response", "rumble"])] {
        d.act(Event::SubTab(tab));
        for link in links {
            d.act(Event::Activate(link.to_string()));
            v.push(d.screen());
            d.act(Event::Back);
        }
    }
    v
}

/// Every set of both boards.
fn both_boards() -> Vec<romset::catalogue::Entry> {
    let model2 = romset::games::ALL.iter().map(|g| romset::catalogue::Entry::model2(g));
    model2.chain(romset::games::model3::SETS.iter().copied()).collect()
}

/// The rows of Controls one board's games have and the other's of the same
/// controls have not, and why; the inputs' own rows are each game's.
/// A new one fails [`both_boards_have_every_controls_row`] until it reaches
/// both, or is listed here with its reason (docs/design/board-interface.md).
const MODEL2_ROWS: &[(&str, &str)] = &[];
const MODEL3_ROWS: &[(&str, &str)] =
    &[("sticks: stick_aim", "swtrilgy's lever puts a sight where it points (m3/lever.rs); no Model 2 lever does yet")];

#[test]
fn both_boards_have_every_controls_row() {
    use romset::catalogue::System;
    use std::collections::{BTreeMap, BTreeSet};
    let mut rows: BTreeMap<(String, bool), BTreeSet<String>> = BTreeMap::new();
    for set in both_boards() {
        for (running, players_set) in [(false, false), (true, false), (true, true)] {
            let mut d = Desk::of(&set);
            (d.running, d.players_set) = (running, players_set);
            d.rumble.sends = Some((set.title.to_string(), true));
            // What the cabinet has, whatever it is called.
            let c = d.rig.b.controls();
            let pedal = |a: &romset::AnalogInput| matches!(a.axis, PadAxis::LeftTrigger | PadAxis::RightTrigger);
            let has = [
                ("a wheel", c.analogs.iter().any(|a| a.steering)),
                ("pedals", c.analogs.iter().any(pedal)),
                ("sticks", c.analogs.iter().any(|a| !a.steering && !pedal(a))),
                ("guns", !c.guns.is_empty()),
                ("its own sight", c.draws_own_sight()),
            ];
            let kind = has.iter().filter(|h| h.1).map(|h| h.0).collect::<Vec<_>>().join(", ");
            d.wheel();
            let ids = all(&mut d).into_iter().flat_map(|s| match s.layout {
                Layout::Page(p) => p.groups.into_iter().flat_map(|g| g.entries).collect(),
                _ => Vec::new(),
            });
            let ids = ids.filter_map(|e| if let Entry::Row(r) = e { Some(r.id) } else { None });
            let general = ids.filter(|id| !["pad.", "key.", "device."].iter().any(|p| id.starts_with(p)));
            rows.entry((kind, set.system == System::Model3)).or_default().extend(general);
        }
    }
    let (mut only2, mut only3) = (BTreeSet::new(), BTreeSet::new());
    let mut compared = 0;
    for ((kind, _), model2) in rows.iter().filter(|(k, _)| !k.1) {
        // (A cabinet only one board has is nothing to compare.)
        let Some(model3) = rows.get(&(kind.clone(), true)) else { continue };
        compared += 1;
        only2.extend(model2.difference(model3).map(|id| format!("{kind}: {id}")));
        only3.extend(model3.difference(model2).map(|id| format!("{kind}: {id}")));
    }
    assert!(compared >= 3, "{compared} sorts of cabinet on both boards");
    let listed = |l: &[(&str, &str)]| l.iter().map(|e| e.0.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(only2, listed(MODEL2_ROWS), "rows only Model 2 games have");
    assert_eq!(only3, listed(MODEL3_ROWS), "rows only Model 3 games have");
}

/// The Shortcuts tab names every key the player takes.
#[test]
fn the_shortcuts_tab_has_every_key() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(SHORTCUTS));
    let p = page(&mut d);
    let text = format!("{p:?}");
    // (F10 stops wheel force: its row is among the wheel's.)
    for key in romset::bindings::RESERVED_KEYS.iter().filter(|k| **k != "F10") {
        let name = if *key == "Escape" { "Esc" } else { key };
        assert!(text.contains(name), "{key}");
    }
}

#[test]
fn every_games_page_keeps_the_kits_limits() {
    for g in both_boards() {
        let mut d = Desk::of(&g);
        d.wheel();
        assert_eq!(problems(&all(&mut d), &[]), Vec::<String>::new(), "{}", g.id);
        d.game = None;
        assert_eq!(problems(&all(&mut d), &[]), Vec::<String>::new(), "{} with no game", g.id);
    }
    let screens: Vec<Screen> = scenes::scenes().into_iter().map(|s| s.screen).collect();
    let steps: Vec<Screen> = screens.into_iter().filter(|s| matches!(s.layout, Layout::Steps(_))).collect();
    assert!(steps.len() >= 7);
    assert_eq!(problems(&steps, &[]), Vec::<String>::new());
}

#[test]
fn ids_are_unique_and_every_input_of_the_game_has_a_row() {
    for g in both_boards() {
        let mut d = Desk::of(&g);
        for tab in [DEVICES, PAD, KEYS] {
            d.act(Event::SubTab(tab));
            let p = page(&mut d);
            let rows = p.groups.iter().flat_map(|g| &g.entries);
            let mut ids: Vec<&str> =
                rows.filter_map(|e| if let Entry::Row(r) = e { Some(r.id.as_str()) } else { None }).collect();
            let n = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), n, "{} tab {tab}", g.id);
            if tab == KEYS {
                // A pedal's unused end is left out, nothing that has a key.
                for (slot, value) in d.rig.b.slots() {
                    let id = format!("key.{}", d.rig.b.slot_name(*slot));
                    let key = value.inputs().iter().any(|i| matches!(i, romset::bindings::Input::Key(_)));
                    assert!(!key || ids.contains(&id.as_str()), "{}: {id}", g.id);
                }
            }
            if tab == PAD {
                for slot in d.rig.b.slots().iter().map(|s| s.0) {
                    use romset::bindings::Slot;
                    let id = format!("pad.{}", d.rig.b.slot_name(slot));
                    let keys = matches!(slot, Slot::Neg(_) | Slot::Pos(_));
                    // (A gun's own fire and reload, with nothing on the pad:
                    // `a_gun_games_pad_page_says_what_fires`.)
                    let c = d.rig.b.controls();
                    let none = d
                        .rig
                        .b
                        .get(slot)
                        .is_some_and(|v| !v.inputs().iter().any(|i| matches!(i, romset::bindings::Input::Pad(_))));
                    let keys = keys || !c.guns.is_empty() && none;
                    let crosshair = matches!(slot, Slot::PadFire | Slot::PadReload);
                    let keys = keys || crosshair && c.gun_has_stick(0);
                    assert!(keys || ids.contains(&id.as_str()), "{}: {id}", g.id);
                }
            }
        }
    }
}

#[test]
fn a_new_wheel_is_set_up_step_by_step_and_drives() {
    let mut d = Desk::new("daytona");
    assert!(cards(&mut d).is_empty());
    let key = d.wheel();
    assert_eq!(cards(&mut d), [DeviceState::NotSetUp]);
    assert_eq!(Controls::attention(&d.rig.j, &d.rig.b), Some(1));
    d.begin_set_up(key);
    let s = steps(&mut d);
    assert_eq!(s.steps, ["Straight", "Both ends", "Range", "Pedals", "Buttons"]);
    assert_eq!((s.at, s.prompt.as_str()), (0, "Hold the wheel straight, feet off the pedals"));
    d.ends();
    let s = steps(&mut d);
    assert_eq!((s.at, s.back), (2, StepBack::PreviousStep));
    // A quarter turn of a wheel that turns 900 degrees.
    d.go(WHEEL, 0, 0.0, -0.2);
    d.run(400);
    d.choose("Next");
    d.go(WHEEL, 0, -0.2, 0.0);
    assert_eq!(d.rig.j.devices(None)[0].rotation, None, "nothing is kept yet");
    // Further than the cabinets': two ways, neither called better.
    let s = steps(&mut d);
    assert_eq!((s.at, s.prompt.as_str()), (2, "Your wheel turns about 900 degrees"));
    assert_eq!(s.buttons, ["Use the middle 270", "Set to 270, measure again"]);
    assert!(s.lead.contains("past the car's limit the wheel turns on"), "{}", s.lead);
    d.choose("Use the middle 270");
    let s = steps(&mut d);
    assert_eq!((s.at, s.prompt.as_str()), (3, "Press the gas all the way, let go, then Next"));
    d.gas();
    d.brake();
    assert_eq!(steps(&mut d).at, 4);
    d.gears();
    let s = steps(&mut d);
    assert_eq!(
        (s.prompt.as_str(), &s.buttons[..]),
        (
            "Try it: turn the wheel, press each pedal",
            &["Done".to_string(), "Change something".into(), "Measure again".into()][..]
        )
    );
    assert!(d.said.contains(&Outcome::KeepBindings));
    assert_eq!(s.lead, "Saved for every driving game. Paddles and buttons: set them in the rows below.");
    assert!(!s.lead.contains("Wheel force"), "none for this one: {}", s.lead);
    assert_eq!(d.rig.j.devices(None)[0].rotation, Some(900));
    // What is still to try is said until it was.
    assert_eq!(s.note, "Still to try: left, right, gas, brake.");
    d.go(WHEEL, 0, 0.0, -1.0);
    d.go(WHEEL, 1, -1.0, 1.0);
    d.go(WHEEL, 1, 1.0, -1.0);
    d.go(WHEEL, 0, -1.0, 0.0);
    assert_eq!(steps(&mut d).note, "Still to try: right, brake.");
    // And there the first of them has focus.
    assert_eq!(d.act(Event::Button(0)), [Outcome::Focus("device.shiftup".into())]);
    // Measured again, it is back where it was started.
    let again = format!("calibrate-{}", devices::id(key));
    d.act(Event::Activate(again.clone()));
    assert_eq!(d.act(Event::Back), [Outcome::Focus(again)]);
    assert_eq!(cards(&mut d), [DeviceState::Ready("Ready · turns 900°".into())]);
    assert_eq!(Controls::attention(&d.rig.j, &d.rig.b), None);
    assert_eq!(input(&mut d, "device.gas.axis"), "Axis 2 · Sample wheel");
    assert!(input(&mut d, "device.gear3").starts_with("Button"));
    let p = page(&mut d);
    let meters = p.meters.unwrap().meters;
    assert!(meters.iter().any(|m| m.label == "Game gets"));
}

#[test]
fn leaving_keeps_what_was_found_and_the_rest_goes_on_from_there() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.turn();
    d.gas();
    let out = d.act(Event::Back);
    assert!(words(&out).contains("Kept Wheel and Gas"), "{out:?}");
    assert!(!d.rig.j.busy());
    assert_eq!(cards(&mut d), [DeviceState::Partly("Brake: not found yet".into())]);
    // Only the pedals are asked for (both: they may share an axis).
    d.begin_set_up(key);
    assert_eq!(steps(&mut d).steps, ["Pedals", "Buttons"]);
    d.gas();
    d.brake();
    d.gears();
    d.run(1200);
    d.act(Event::Button(0));
    assert_eq!(cards(&mut d), [DeviceState::Ready("Ready".into())]);
    // The wheel is as it was measured the first time.
    assert_eq!(input(&mut d, "device.wheel.axis"), "Axis 1 · Sample wheel");
}

#[test]
fn leaving_with_a_pedal_that_was_held_at_the_start_keeps_no_pedal() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    // It came up released, and is held down as the set-up begins.
    d.rig.set(WHEEL, A(1), 1.0);
    d.begin_set_up(key);
    d.turn();
    d.go(WHEEL, 1, 1.0, -1.0);
    d.go(WHEEL, 1, -1.0, 1.0);
    d.run(20);
    d.act(Event::Back);
    assert_eq!(input(&mut d, "device.gas.axis"), "Not set");
    assert_eq!(input(&mut d, "device.wheel.axis"), "Axis 1 · Sample wheel");
}

#[test]
fn a_part_passed_over_by_the_player_is_not_missed() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.turn();
    d.gas();
    while d.choose("Skip this") {}
    let s = steps(&mut d);
    assert!(s.lead.contains("Not set: Brake"), "{}", s.lead);
    d.act(Event::Button(0));
    assert_eq!(cards(&mut d), [DeviceState::Ready("Ready".into())]);
    assert_eq!(input(&mut d, "device.brake.axis"), "No device");
}

#[test]
fn a_wheel_unplugged_in_the_middle_says_so() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.run(1200);
    d.rig.unplug(WHEEL);
    d.run(20);
    let s = steps(&mut d);
    assert!(s.lead.contains("unplugged"), "{}", s.lead);
    d.act(Event::Button(0));
    page(&mut d);
}

#[test]
fn a_device_is_ignored_and_taken_back() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.card(key, 1);
    // It is out of the way, behind a row.
    assert!(cards(&mut d).is_empty());
    assert_eq!(Controls::attention(&d.rig.j, &d.rig.b), None);
    d.act(Event::Activate("ignored-devices".into()));
    assert_eq!(cards(&mut d), [DeviceState::Ignored]);
    d.begin_set_up(key);
    assert_eq!(cards(&mut d), [DeviceState::NotSetUp]);
}

#[test]
fn a_row_listens_binds_asks_and_flips() {
    let mut d = Desk::new("daytona");
    d.set_up();
    let (gas, brake) = ("device.gas.axis", "device.brake.axis");
    d.act(Event::Listen(brake.into()));
    assert_eq!(listening(&mut d, brake).as_deref(), Some("Press the pedal fully…"));
    d.go(WHEEL, 1, -1.0, 1.0);
    d.run(500);
    assert_eq!(listening(&mut d, brake).as_deref(), Some("Now let go…"));
    d.go(WHEEL, 1, 1.0, -1.0);
    d.run(900);
    let Some(Over::Question(q)) = d.screen().over else { panic!("no question") };
    assert!(q.sentence.contains("is Gas") && q.sentence.contains("Brake instead"), "{}", q.sentence);
    // The wait's own end comes late: the question stays.
    d.act(Event::CancelListen(brake.into()));
    assert!(d.screen().over.is_some());
    d.act(Event::Close);
    assert!(d.screen().over.is_none() && !d.rig.j.busy());
    assert_eq!(input(&mut d, gas), "Axis 2 · Sample wheel");
    // Again, and yes.
    d.act(Event::Listen(brake.into()));
    d.go(WHEEL, 1, -1.0, 1.0);
    d.run(500);
    d.go(WHEEL, 1, 1.0, -1.0);
    d.run(900);
    d.act(Event::Button(1));
    assert_eq!((input(&mut d, brake), input(&mut d, gas)), ("Axis 2 · Sample wheel".into(), "No device".into()));
    // Only what has two ways can be flipped.
    assert!(!options(&mut d, brake).iter().any(|o| o.contains("Flip")));
    let was = d.rig.b.joy_for(d.rig.b.slot_named("wheel.axis").unwrap()).to_vec();
    option(&mut d, "device.wheel.axis", "Flip the direction");
    let now = d.rig.b.joy_for(d.rig.b.slot_named("wheel.axis").unwrap()).to_vec();
    assert!(was != now && was[0].element == now[0].element);
    option(&mut d, brake, "Clear");
    assert_eq!(input(&mut d, brake), "No device");
}

#[test]
fn another_input_goes_beside_the_first() {
    let mut d = Desk::new("daytona");
    d.set_up();
    let up = "device.shiftup";
    for (n, add) in [(6, false), (7, true)] {
        if add {
            option(&mut d, up, "Add another");
        } else {
            d.act(Event::Listen(up.into()));
        }
        d.rig.set(WHEEL, B(n), 1.0);
        d.run(400);
        d.rig.set(WHEEL, B(n), 0.0);
        d.run(400);
    }
    let slot = d.rig.b.slot_named("shiftup").unwrap();
    assert_eq!(d.rig.b.joy_for(slot).len(), 2);
    // Without "add", the next takes their place.
    d.act(Event::Listen(up.into()));
    d.rig.set(WHEEL, B(8), 1.0);
    d.run(400);
    assert_eq!(d.rig.b.joy_for(slot).len(), 1);
}

#[test]
fn keys_and_pad_buttons_are_set_for_the_kind_and_go_back() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(KEYS));
    let id = "key.shiftup";
    let first = input(&mut d, id);
    d.act(Event::Listen(id.into()));
    assert!(d.page.listens());
    // The player's own key is refused, and the wait goes on.
    let out = d.press(None, Pressed::Key("F5".into()));
    assert!(words(&out).contains("reModel uses F5 itself: pick another"), "{out:?}");
    assert!(d.page.listens());
    d.press(None, Pressed::Key("KeyP".into()));
    assert!(!d.page.listens());
    assert_eq!(input(&mut d, id), "P");
    assert_eq!(find(&mut d, id).changed, Some(format!("Only for {}", d.game.unwrap())));
    assert!(d.rig.j.profile(Cabinet::Driving).slots().is_empty(), "not for the kind");
    // The pad's half of the same input was not changed.
    d.act(Event::SubTab(PAD));
    assert!(find(&mut d, "pad.shiftup").changed.is_none());
    d.act(Event::SubTab(KEYS));
    option(&mut d, id, "Add another");
    d.press(None, Pressed::Key("KeyO".into()));
    assert_eq!(input(&mut d, id), "P, O");
    option(&mut d, id, "Back to default");
    assert_eq!(input(&mut d, id), first);
    // One end of the steering keeps the other's key.
    let (left, right) = ("key.wheel-", "key.wheel+");
    let was = input(&mut d, right);
    d.act(Event::Listen(left.into()));
    d.press(None, Pressed::Key("KeyJ".into()));
    assert_eq!((input(&mut d, left), input(&mut d, right)), ("J".into(), was));

    d.act(Event::SubTab(PAD));
    d.act(Event::Listen("pad.shiftup".into()));
    d.press(Some(0), Pressed::Key("KeyQ".into()));
    assert!(d.page.listens(), "a key is no pad button");
    d.press(Some(0), Pressed::Button(PadButton::North));
    assert_eq!(input(&mut d, "pad.shiftup"), "Y");
    d.act(Event::Listen("pad.gas.axis".into()));
    let out = d.press(Some(0), Pressed::Button(PadButton::South));
    assert!(words(&out).contains("stick or a trigger"));
    d.press(Some(0), Pressed::Button(PadButton::LeftTrigger));
    assert!(input(&mut d, "pad.gas.axis").contains("LT"), "{}", input(&mut d, "pad.gas.axis"));
}

/// What a game says for itself is changed there: set for the kind, it would
/// not show.
#[test]
fn a_games_own_binding_is_changed_for_that_game() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(KEYS));
    let slot = d.rig.b.slot_named("shiftup").unwrap();
    d.rig.b.set(slot, romset::bindings::Value::Inputs(vec![romset::bindings::Input::Key("KeyU".into())]));
    let id = "key.shiftup";
    let r = find(&mut d, id);
    let own = format!("Only for {}", d.game.unwrap());
    assert_eq!((input(&mut d, id).as_str(), r.changed), ("U", Some(own)));
    d.act(Event::Listen(id.into()));
    d.press(None, Pressed::Key("KeyI".into()));
    assert_eq!(input(&mut d, id), "I");
    assert!(d.rig.j.profile(Cabinet::Driving).slots().is_empty());
    d.act(Event::Remove(id.into()));
    assert!(find(&mut d, id).changed.is_none());
}

#[test]
fn two_sticks_of_one_model_are_told_apart_first() {
    for swap in [false, true] {
        let mut d = Desk::new("von");
        d.sticks();
        let id = "device.lup";
        d.act(Event::Listen(id.into()));
        d.run(20);
        // A button of the other one says so, and asks on.
        d.rig.set(20, B(1), 1.0);
        d.run(20);
        d.rig.set(20, B(1), 0.0);
        let Some(Over::Question(q)) = d.screen().over else { panic!("no question") };
        assert!(q.sentence.contains("belongs to the other"), "{}", q.sentence);
        let Some(Over::Question(q)) = d.screen().over else { panic!("no question") };
        assert_eq!(q.buttons, ["Keep this order", "Swap them"]);
        assert!(listening(&mut d, id).is_none(), "the question has the page");
        d.act(Event::Button(swap as usize));
        d.run(20);
        assert!(d.screen().over.is_none());
        assert!(listening(&mut d, id).is_some(), "and then it listens");
        d.act(Event::CancelListen(id.into()));
        assert!(!d.rig.j.busy());
        // The page can still exchange them.
        assert!(matches!(find(&mut d, "swap").control, Control::Link { .. }));
        assert!(words(&d.act(Event::Activate("swap".into()))).contains("Swapped"));
    }
}

#[test]
fn a_stick_is_measured_both_ways() {
    let mut d = Desk::new("skytargt");
    let key = d.rig.plug(5, 9, "Sample stick", Class::Named, &[(A(0), 0.0), (A(1), 0.0)]);
    d.begin_set_up(key);
    assert_eq!(steps(&mut d).steps.len(), 3);
    for n in [0, 1] {
        d.run(1200);
        assert_eq!(steps(&mut d).at, 1 + n as usize);
        d.go(5, n, 0.0, -1.0);
        d.run(800);
        d.go(5, n, -1.0, 1.0);
        d.run(800);
        d.rig.set(5, A(n), 0.0);
    }
    assert_eq!(steps(&mut d).prompt, "Measured and set");
    d.act(Event::Button(0));
    assert_eq!(input(&mut d, "device.stickx.axis"), "Axis 1 · Sample stick");
    assert_eq!(input(&mut d, "device.sticky.axis"), "Axis 2 · Sample stick");
    assert_eq!(d.rig.j.devices(Some(&d.rig.b))[0].setup, State::Ready);
}

#[test]
fn a_device_with_buttons_only_is_set_row_by_row() {
    let mut d = Desk::new("vf2");
    let key = d.rig.plug(5 as DeviceId, 9, "Sample box", Class::Named, &[(B(0), 0.0)]);
    d.begin_set_up(key);
    assert!(matches!(&d.said[..], [Outcome::Focus(id), Outcome::Toast(_)] if id.starts_with("device.")));
    page(&mut d);
}

/// A lever that aims a sight has "Stick aim" too, in its own words, and its
/// stick's rows work either way.
#[test]
fn stick_aim_is_for_a_levers_sight_too() {
    let mut d = Desk::of(&romset::catalogue::find("swtrilgy").unwrap());
    d.act(Event::SubTab(PAD));
    d.act(Event::Activate("response".into()));
    assert!(find(&mut d, "stick_aim").help.contains("lever"));
    assert_eq!(d.act(Event::Set("stick_aim".into(), Value::Index(1))), vec![Outcome::Keep(vec!["stick_aim"])]);
    assert!(d.settings.stick_point && find(&mut d, "stick_dead").unavailable.is_none());
}

/// "Stick aim" is offered where a stick moves a crosshair, and there alone;
/// pointing, the sticks' tuning does nothing.
#[test]
fn stick_aim_is_for_guns_a_stick_aims() {
    let rows = |id: &str| {
        let mut d = Desk::new(id);
        d.act(Event::SubTab(PAD));
        d.act(Event::Activate("response".into()));
        let all = page(&mut d).groups.into_iter().flat_map(|g| g.entries);
        (all.filter_map(|e| if let Entry::Row(r) = e { Some(r.id) } else { None }).collect::<Vec<_>>(), d)
    };
    for id in ["bel", "gunblade", "hotd", "vcop", "vcop2"] {
        assert!(rows(id).0.contains(&"stick_aim".to_string()), "{id}");
    }
    assert!(!rows("rchase2").0.contains(&"stick_aim".to_string()));
    let (_, mut d) = rows("hotd");
    let keep = vec![Outcome::Keep(vec!["stick_aim"])];
    assert_eq!(d.act(Event::Set("stick_aim".into(), Value::Index(1))), keep);
    assert!(d.settings.stick_point);
    assert!(find(&mut d, "stick_dead").unavailable.is_some());
}

/// The row that opens the crosshairs' settings is the first of the tabs for
/// guns and pads, for the games that have them.
#[test]
fn the_crosshairs_row_is_first() {
    for tab in [DEVICES, PAD] {
        for (id, there) in [("hotd", true), ("vcop", true), ("bel", true), ("rchase2", false), ("daytona", false)] {
            let mut d = Desk::new(id);
            d.act(Event::SubTab(tab));
            let first = match page(&mut d).groups.remove(0).entries.remove(0) {
                Entry::Row(r) => r.id,
                _ => String::new(),
            };
            assert_eq!(first == "crosshairs", there, "{id} {tab}");
        }
        let mut d = Desk::new("hotd");
        d.act(Event::SubTab(tab));
        assert_eq!(d.act(Event::Activate("crosshairs".into())), vec![Outcome::Crosshair]);
    }
}

/// Pointing a running gun game, the pad's rows say the left stick can't be
/// bound.
#[test]
fn a_pointing_stick_says_why_it_cannot_be_bound() {
    let says = |id: &str, running: bool, point: bool| {
        let mut d = Desk::new(id);
        d.running = running;
        d.settings.stick_point = point;
        d.act(Event::SubTab(PAD));
        let rows = page(&mut d).groups.into_iter().flat_map(|g| g.entries);
        rows.filter_map(|e| if let Entry::Row(r) = e { Some(r.help) } else { None })
            .any(|h| h.ends_with("can't be bound while it points a gun."))
    };
    assert!(says("hotd", true, true));
    assert!(!says("hotd", false, true) && !says("hotd", true, false) && !says("daytona", true, true));
}

#[test]
fn tuning_rows_set_their_settings() {
    let mut d = Desk::new("daytona");
    let keep = |k: &[&'static str]| vec![Outcome::Keep(k.to_vec())];
    assert_eq!(d.act(Event::Set("steer_lock".into(), Value::Number(540.0))), keep(&["steer_lock"]));
    assert_eq!(d.settings.wheel.lock, 540);
    assert_eq!(d.act(Event::Set("gear_lever".into(), Value::Index(1))), keep(&["gear_lever"]));
    assert!(d.settings.gear_gate);
    let custom = Event::Set("steer_feel".into(), Value::Index(3));
    assert_eq!(d.act(custom), keep(&["steer_feel", "steer_turn", "steer_back"]));
    d.act(Event::Set("ff_gain".into(), Value::Number(40.0)));
    assert_eq!(d.settings.ff_gain, Some(40));
    d.act(Event::Set("ff_gain".into(), Value::Number(0.0)));
    assert_eq!(d.settings.ff_gain, None);
    // Each choice of each row is one the settings take.
    for s in all(&mut d) {
        let Layout::Page(p) = s.layout else { continue };
        for e in p.groups.into_iter().flat_map(|g| g.entries) {
            let Entry::Row(r) = e else { continue };
            let values: Vec<Value> = match &r.control {
                Control::Stepper { choices, .. } => (0..choices.len()).map(Value::Index).collect(),
                Control::Switch { .. } => vec![Value::Index(0), Value::Index(1)],
                Control::Slider(s) => vec![Value::Number(s.min), Value::Number(s.max)],
                _ => continue,
            };
            for value in values {
                let out = d.act(Event::Set(r.id.clone(), value.clone()));
                assert!(matches!(&out[..], [Outcome::Keep(_)]), "{} {value:?}: {out:?}", r.id);
            }
        }
    }
}

#[test]
fn closing_ends_everything_and_a_notice_opens_the_device() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.run(100);
    d.page.close(&mut d.rig.j);
    assert!(!d.rig.j.busy());
    d.act(Event::Listen("device.gas.axis".into()));
    assert!(d.rig.j.busy());
    d.page.close(&mut d.rig.j);
    assert!(!d.rig.j.busy() && !d.page.listens());
    d.act(Event::SubTab(KEYS));
    let n = Notice { device: key, name: "Sample wheel".into(), setup: State::NotSetUp };
    assert_eq!(d.page.notice(&[n], 1).button.as_deref(), Some("Set up"));
    let out = d.notice_opened();
    assert_eq!(out, [Outcome::Focus(devices::id(key))]);
    assert_eq!(page(&mut d).sub_tab, DEVICES);
}

#[test]
fn the_pads_meters_show_what_the_game_gets() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(PAD));
    d.pad.axes[PadAxis::ALL.iter().position(|a| *a == PadAxis::LeftStickX).unwrap()] = 1.0;
    d.run(1000);
    let m = page(&mut d).meters.unwrap().meters;
    assert_eq!((m[0].value, m[1].label.as_str()), (1.0, "Game gets"));
    assert!(m[1].value > 0.9, "{}", m[1].value);
    let role = d.rig.j.bindings(&d.rig.b)[0].role;
    assert_eq!(role, RoleRef::Role(K::Steer));
    assert_eq!(GAMES.len(), 5);
}

/// Reset in Settings is for its own tab: the other two, what was measured and
/// the other games' own lines stay.
#[test]
fn a_tabs_reset_leaves_the_others_alone() {
    use romset::bindings::{Input, Value};
    let tabs = [(DEVICES, "device"), (PAD, "pad"), (KEYS, "key")];
    let ids = ["device.gas.axis", "pad.shiftup", "key.shiftup"];
    let look = |d: &mut Desk| {
        let mut all = Vec::new();
        for (i, (tab, _)) in tabs.iter().enumerate() {
            d.act(Event::SubTab(*tab));
            all.push(input(d, ids[i]));
        }
        all
    };
    let plain = look(&mut Desk::new("daytona"));
    for (i, (tab, name)) in tabs.iter().enumerate() {
        // Set for the kind, and for this game itself.
        for own in [false, true] {
            let mut d = Desk::new("daytona");
            d.game = None;
            let reset = format!("reset-bindings-{name}");
            d.act(Event::SubTab(*tab));
            assert_eq!(find(&mut d, &reset).unavailable.as_deref(), Some("Nothing to reset"));
            let key = d.set_up();
            // A gear lever's line is one this game has; what it has not goes too.
            if own {
                let slot = d.rig.b.slot_named("shiftup").unwrap();
                let v = vec![Input::Key("KeyU".into()), Input::Pad(PadButton::North)];
                d.rig.b.set(slot, Value::Inputs(v));
            } else {
                d.act(Event::SubTab(PAD));
                d.act(Event::Listen("pad.shiftup".into()));
                d.press(Some(0), Pressed::Button(PadButton::North));
                d.act(Event::SubTab(KEYS));
                d.act(Event::Listen("key.shiftup".into()));
                d.press(None, Pressed::Key("KeyU".into()));
            }
            let was = look(&mut d);
            assert!(was.iter().zip(&plain).all(|(a, b)| a != b), "{was:?}");
            let cal = d.rig.j.live(key).into_iter().map(|l| l.cal).collect::<Vec<_>>();
            d.act(Event::SubTab(*tab));
            let row = find(&mut d, &reset);
            assert!(row.unavailable.is_none() && row.help.contains("all driving games"), "{}", row.help);
            let out = d.act(Event::Activate(reset.clone()));
            assert!(out.contains(&Outcome::KeepBindings) && words(&out).contains("for all driving games"), "{out:?}");
            assert_eq!(find(&mut d, &reset).unavailable.as_deref(), Some("Nothing to reset"));
            let mut want = was;
            want[i] = plain[i].clone();
            assert_eq!(look(&mut d), want, "{name}, own: {own}");
            assert_eq!(d.rig.j.live(key).into_iter().map(|l| l.cal).collect::<Vec<_>>(), cal, "still measured");
        }
    }
}

/// The kind has inputs this game has not (or another set them): they go too.
#[test]
fn a_reset_is_for_the_whole_kind() {
    let kind = |d: &Desk| d.rig.j.profile(Cabinet::Driving).slots().iter().filter(|s| s.1.keys.is_some()).count();
    let mut d = Desk::new("daytona");
    d.game = None;
    d.act(Event::SubTab(KEYS));
    d.act(Event::Listen("key.gear4".into()));
    d.press(None, Pressed::Key("KeyU".into()));
    assert_eq!(kind(&d), 1);
    // A driving game with no gear lever.
    let mut driving = romset::games::ALL.iter().copied().filter(|g| g.cabinet == Cabinet::Driving);
    let other = driving.find(|g| Bindings::defaults(&g.controls).slot_named("gear4").is_none()).unwrap();
    d.rig.b = Bindings::defaults(&other.controls);
    d.rig.b.set_profile(d.rig.j.profile(Cabinet::Driving), romset::bindings::RESERVED_KEYS);
    d.act(Event::Activate("reset-bindings-key".into()));
    assert_eq!(kind(&d), 0);
}

/// Every value the page changes is lent, and nothing else.
#[test]
fn lending_the_tuning_lends_all_of_it() {
    use crate::settings::KEYS as ALL;
    let mut from = GameSettings::default();
    let other = [
        ("steer_lock", "540"),
        ("wheel_dead", "7"),
        ("wheel_curve", "quick"),
        ("gear_lever", "gate"),
        ("steer_feel", "custom"),
        ("steer_dead", "9"),
        ("steer_sens", "120"),
        ("steer_curve", "quick"),
        ("steer_smooth", "strong"),
        ("steer_turn", "11"),
        ("steer_back", "13"),
        ("pedal_dead", "6"),
        ("pedal_sens", "130"),
        ("pedal_curve", "quick"),
        ("stick_dead", "8"),
        ("stick_sens", "110"),
        ("stick_curve", "quick"),
        ("stick_aim", "point"),
        ("force_feedback", "rumble"),
        ("ff_gain", "40"),
    ];
    assert_eq!(other.map(|o| o.0), tune::KEYS);
    for (k, v) in other {
        assert!(from.set(k, v), "{k} {v}");
    }
    let plain = GameSettings::default();
    let mut to = plain.clone();
    from.set("sfx_db", "4");
    lend(&from, &mut to);
    for k in ALL {
        let want = if tune::KEYS.contains(&k) { from.get(k) } else { plain.get(k) };
        assert_eq!(to.get(k), want, "{k}");
    }
}

/// A keyboard's side interface that the system lists as a joystick: no axis,
/// a few buttons, a keyboard's name.
#[test]
fn a_keyboards_side_interface_is_no_controller() {
    use crate::joy::source::could_be_controller as could;
    let code = Element::button;
    let keyboard = "Keychron Keychron K8 Pro System Control";
    let mut d = Desk::new("daytona");
    let keys = [(code(0x74), 0.0), (code(0x8e), 0.0), (code(0x8f), 0.0)];
    let key = d.rig.plug(30, 40, keyboard, Class::Named, &keys);
    assert!(cards(&mut d).is_empty());
    assert_eq!(Controls::attention(&d.rig.j, &d.rig.b), None);
    // Its power key was pressed: still a keyboard, and nobody is told.
    d.rig.set(30, code(0x74), 1.0);
    d.rig.set(30, code(0x74), 0.0);
    assert!(cards(&mut d).is_empty() && d.rig.j.notice(Some(&d.rig.b)).is_none());
    // The controller check still has it.
    assert!(d.rig.j.devices(None).iter().any(|i| i.key == key));
    // A real one beside it counts.
    d.wheel();
    assert_eq!(Controls::attention(&d.rig.j, &d.rig.b), Some(1));

    // On Linux, by the kernel's codes.
    let linux = |name: &str, has: &[Element], used: bool| could(name, has.iter().copied(), used, "linux");
    assert!(!linux(keyboard, &[code(0x74), code(0x8e)], true));
    assert!(!linux("Some Keyboard Consumer Control", &[A(0x20), A(0x28), code(0x73)], true), "a volume wheel");
    assert!(!linux("Sample box", &[code(0x74)], false), "nobody touched it");
    assert!(linux("Sample box", &[code(0x74)], true));
    for has in [A(0), code(0x120), code(0x130), code(0x2c0)] {
        assert!(linux("Sample box", &[has], false), "{has:?}");
    }
}

/// The pad fires with its own two inputs, whichever player's gun it aims: a
/// trigger that is "Not set" beside that would be read as "does not fire".
#[test]
fn a_gun_games_pad_page_says_what_fires() {
    let guns: Vec<_> = romset::games::ALL.iter().filter(|g| !g.controls.guns.is_empty()).collect();
    assert!(guns.len() >= 4);
    for g in guns {
        let mut d = Desk::new(g.id);
        d.act(Event::SubTab(PAD));
        let c = d.rig.b.controls();
        let ids: Vec<String> = {
            let rows = binds::rows(&d.view(), ClassSel::Pad);
            rows.into_iter().map(|r| r.id).collect()
        };
        if c.gun_has_stick(0) {
            // (Aimed as a stick: its trigger is a button like any other.)
            assert!(!ids.contains(&"pad.pad.fire".to_string()), "{}", g.id);
            assert!(!input(&mut d, &format!("pad.{}", c.guns[0].trigger)).contains("Not set"), "{}", g.id);
            continue;
        }
        assert_eq!(&ids[..2], ["pad.pad.fire", "pad.pad.reload"], "{}", g.id);
        assert_eq!(input(&mut d, "pad.pad.fire"), "RT, A", "{}", g.id);
        assert_eq!(input(&mut d, "pad.pad.reload"), "LT, B", "{}", g.id);
        assert!(find(&mut d, "pad.pad.fire").name.starts_with("Trigger"), "{}", g.id);
        for gun in c.guns {
            assert!(!ids.contains(&format!("pad.{}", gun.trigger)), "{}: {} not set", g.id, gun.trigger);
        }
        // One that has a pad button besides is shown with it.
        let slot = d.rig.b.slot_named(c.guns[0].trigger).unwrap();
        let north = romset::bindings::Input::Pad(PadButton::North);
        d.rig.b.set(slot, romset::bindings::Value::Inputs(vec![north]));
        assert_eq!(input(&mut d, &format!("pad.{}", c.guns[0].trigger)), "Y", "{}", g.id);
    }
}

/// With no game there is no Players page to go to.
#[test]
fn every_link_of_the_page_with_no_game_leads_somewhere() {
    let mut d = Desk::new("daytona");
    d.game = None;
    for tab in [DEVICES, PAD, KEYS] {
        d.act(Event::SubTab(tab));
        let entries: Vec<Entry> = page(&mut d).groups.into_iter().flat_map(|g| g.entries).collect();
        for e in entries {
            let Entry::Row(r) = e else { continue };
            let link = matches!(&r.control, Control::Link { .. }) && r.unavailable.is_none();
            // (Trying a controller acts in place.)
            if !link || r.id.starts_with("reset-") || r.id.starts_with("try-") {
                continue;
            }
            let out = d.act(Event::Activate(r.id.clone()));
            assert!(d.page.sub.is_some() || out == [Outcome::Check], "{}: {out:?}", r.id);
            d.act(Event::SubTab(tab));
        }
    }
}

/// Taken back with Del or X, a change goes from where it was made.
#[test]
fn a_kinds_binding_and_a_tuning_are_removed_where_they_were_set() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(KEYS));
    let id = "key.shiftup";
    let was = input(&mut d, id);
    set_for_the_kind(&mut d, id, "KeyU");
    let out = d.act(Event::Remove(id.into()));
    assert!(words(&out).contains("for this game only"), "{out:?}");
    assert_eq!(input(&mut d, id), was);
    assert_eq!(keys_of_another(&d), "U", "the other driving games keep theirs");
    // The tuning.
    let mut s = crate::settings::Settings::default();
    s.no_write = true;
    let kind = Scope::Cabinet(Cabinet::Driving);
    s.save_at(Some("daytona"), kind, &["steer_feel", "steer_turn"], &GameSettings::default(), false).unwrap();
    s.save_at(Some("daytona"), Scope::Game("daytona"), &["wheel_dead"], &GameSettings::default(), false).unwrap();
    d.page.refresh(&mut s, Some("daytona"));
    let out = d.act(Event::Remove("steer_feel".into()));
    // Over a game the kind's line stays, for the other driving games.
    assert_eq!(out[0], Outcome::Own(vec!["steer_feel", "steer_turn"]));
    assert!(words(&out).contains("for this game only"), "{out:?}");
    let out = d.act(Event::Remove("wheel_dead".into()));
    assert_eq!(out[0], Outcome::Drop(Scope::Game("daytona"), vec!["wheel_dead"]));
    assert!(words(&out).contains("this game's own setting"), "{out:?}");
    assert!(d.act(Event::Remove("steer_lock".into())).iter().all(|o| !matches!(o, Outcome::Drop(..))));
}

/// Bound in Settings, for every game of the kind, then back over the game.
fn set_for_the_kind(d: &mut Desk, id: &str, key: &str) {
    let game = d.game.take();
    d.act(Event::Listen(id.into()));
    d.press(None, Pressed::Key(key.into()));
    d.game = game;
}

/// What is bound over a game is that game's: another of its kind keeps its
/// own.
#[test]
fn a_new_binding_in_a_game_is_for_that_game_alone() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(KEYS));
    let id = "key.shiftup";
    // The kind's binding applies until the game has its own.
    set_for_the_kind(&mut d, id, "KeyK");
    assert_eq!(input(&mut d, id), "K");
    let note = find(&mut d, id).scope_line;
    assert_eq!(note.as_deref(), Some("Only for this game."));
    d.act(Event::Listen(id.into()));
    d.press(None, Pressed::Key("KeyU".into()));
    assert_eq!(input(&mut d, id), "U");
    assert_eq!(find(&mut d, id).changed, Some(format!("Only for {}", d.game.unwrap())));
    assert_eq!(keys_of_another(&d), "K");
    option(&mut d, id, "Clear");
    assert_eq!(keys_of_another(&d), "K");
}

/// A wheel is part of the machine: its first set-up is for the kind, though
/// made over a game, and the next driving game does not ask again. The one
/// after that is the game's own.
#[test]
fn a_first_set_up_over_a_game_is_for_the_kind_and_the_next_is_the_games() {
    let mut d = Desk::new("daytona");
    let key = d.set_up();
    let kind = |d: &Desk| d.rig.j.profile(Cabinet::Driving).slots().to_vec();
    let first = kind(&d);
    assert!(!first.is_empty());
    let gas = d.rig.b.slot_named("gas.axis").unwrap();
    assert!(d.rig.b.joy(gas).is_none(), "no line of the game's own");
    let mut other = Bindings::defaults(&romset::games::find("srallyc").unwrap().controls);
    other.set_profile(d.rig.j.profile(Cabinet::Driving), romset::bindings::RESERVED_KEYS);
    let gas_there = other.slot_named("gas.axis").unwrap();
    assert!(!other.joy_for(gas_there).is_empty());
    assert_eq!(Controls::attention(&d.rig.j, &other), None, "not asked again");
    // Measured again over the game: the kind's stays as it was.
    d.act(Event::Activate(format!("calibrate-{}", devices::id(key))));
    d.turn();
    d.gas();
    d.brake();
    d.gears();
    d.run(1200);
    let s = steps(&mut d);
    assert!(s.lead.starts_with(&format!("Saved for {}.", d.game.unwrap())), "{}", s.lead);
    assert_eq!(kind(&d), first);
    assert!(d.rig.b.joy(gas).is_some());
}

/// With the chooser on top, every kind's page is still within the kit's
/// limits, with devices plugged in and set up.
#[test]
fn every_kinds_page_in_settings_keeps_the_kits_limits_with_the_chooser() {
    let kinds = super::kinds_of(romset::games::ALL);
    let offered: Vec<Cabinet> = kinds.iter().map(|g| g.cabinet).collect();
    for g in kinds {
        let mut d = Desk::new(g.id);
        d.game = None;
        d.page.kinds = offered.clone();
        d.wheel();
        d.rig.pad(1, XBOX, STICKS);
        d.rig.pad(2, XBOX, STICKS);
        assert!(find(&mut d, "controls-kind").unavailable.is_none());
        // (The chooser stands on each of the tabs it is for.)
        assert_eq!(problems(&all(&mut d), &["controls-kind"]), Vec::<String>::new(), "{}", g.id);
    }
    let mut d = Desk::new("daytona");
    d.game = None;
    d.page.kinds = offered;
    d.set_up();
    assert_eq!(problems(&all(&mut d), &["controls-kind"]), Vec::<String>::new(), "a wheel set up");
}

/// Settings > Controls chooses the kind of cabinet, among those there are.
#[test]
fn settings_controls_chooses_the_kind() {
    let games: Vec<_> = ["daytona", "srallyc", "hotd"].iter().map(|id| romset::games::find(id).unwrap()).collect();
    let kinds: Vec<Cabinet> = super::kinds_of(&games).iter().map(|g| g.cabinet).collect();
    assert_eq!(kinds, [Cabinet::Driving, Cabinet::Gun]);
    let mut d = Desk::new("daytona");
    d.game = None;
    d.page.kinds = kinds;
    let row = find(&mut d, "controls-kind");
    assert!(matches!(&row.control, Control::List { .. }), "{row:?}");
    let out = d.act(Event::Set("controls-kind".into(), crate::kit::Value::Index(1)));
    assert_eq!(out, [Outcome::Kind(Cabinet::Gun)]);
    // Over a game there is nothing to choose.
    d.game = Some("Daytona USA");
    assert!(page(&mut d)
        .groups
        .iter()
        .flat_map(|g| &g.entries)
        .all(|e| { !matches!(e, Entry::Row(r) if r.id == "controls-kind") }));
}

/// Reset over a game: that game alone, and the other games keep theirs.
#[test]
fn reset_in_a_game_leaves_the_other_games_of_the_kind_theirs() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(KEYS));
    let (id, reset) = ("key.shiftup", "reset-bindings-key");
    let was = input(&mut d, id);
    assert_eq!(find(&mut d, reset).unavailable.as_deref(), Some("Nothing to reset"));
    set_for_the_kind(&mut d, id, "KeyK");
    let out = d.act(Event::Activate(reset.into()));
    assert!(words(&out).contains(&format!("only for {}", d.game.unwrap())), "{out:?}");
    assert_eq!(input(&mut d, id), was);
    assert_eq!(find(&mut d, id).changed, Some(format!("Only for {}", d.game.unwrap())));
    assert_eq!(keys_of_another(&d), "K");
}

#[test]
fn two_sticks_first_set_up_over_a_game_are_for_the_kind() {
    let mut d = sticks(XBOX);
    d.game = Some(romset::games::find("von").unwrap().title);
    set_up_sticks(&mut d, false);
    // The first time: for every twin stick game.
    let kind = d.rig.b.kind().unwrap();
    let first = lines(d.rig.j.profile(kind));
    assert!(!first.is_empty());
    assert!(steps(&mut d).lead.starts_with("Saved for every twin stick game."));
    d.act(Event::Button(0));
    // And then: the game's own.
    set_up_sticks(&mut d, true);
    assert_eq!(lines(d.rig.j.profile(kind)), first);
    assert!(steps(&mut d).lead.starts_with(&format!("Saved for {}.", d.game.unwrap())));
}

/// What another driving game has for Gear up on the keyboard.
fn keys_of_another(d: &Desk) -> String {
    let mut b = Bindings::defaults(&romset::games::find("srallyc").unwrap().controls);
    b.set_profile(d.rig.j.profile(Cabinet::Driving), romset::bindings::RESERVED_KEYS);
    let slot = b.slot_named("shiftup").expect("a gear lever");
    let keys = b.get(slot).map_or(Vec::new(), |v| v.inputs().to_vec());
    keys.iter().filter(|i| matches!(i, romset::bindings::Input::Key(_))).map(|i| i.text()).collect()
}

/// "Back to default" in a game's controls follows X's rule.
#[test]
fn back_to_default_in_a_game_leaves_the_other_games_of_the_kind_theirs() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(KEYS));
    let id = "key.shiftup";
    let was = input(&mut d, id);
    set_for_the_kind(&mut d, id, "KeyU");
    option(&mut d, id, "Back to default");
    assert_eq!(input(&mut d, id), was);
    assert_eq!(keys_of_another(&d), "U");
    // The game's own line goes back to the kind's: theirs stays.
    option(&mut d, id, "Back to default");
    assert_eq!(input(&mut d, id), "U");
    assert_eq!(keys_of_another(&d), "U");
}

/// A game's keys and pad buttons are one line: one half goes back to what the
/// kind has, the other stays the game's.
#[test]
fn back_to_default_is_for_the_keys_or_the_pad_alone() {
    use romset::bindings::{Input, Value};
    for (tab, id, other_tab, other, key) in
        [(KEYS, "key.shiftup", PAD, "pad.shiftup", true), (PAD, "pad.shiftup", KEYS, "key.shiftup", false)]
    {
        let mut d = Desk::new("daytona");
        // What the kind has is not the manifest's.
        let game = d.game.take();
        d.act(Event::SubTab(KEYS));
        d.act(Event::Listen("key.shiftup".into()));
        d.press(None, Pressed::Key("KeyK".into()));
        d.act(Event::SubTab(PAD));
        d.act(Event::Listen("pad.shiftup".into()));
        d.press(Some(0), Pressed::Button(PadButton::West));
        d.game = game;
        let slot = d.rig.b.slot_named("shiftup").unwrap();
        d.rig.b.set(slot, Value::Inputs(vec![Input::Key("KeyU".into()), Input::Pad(PadButton::North)]));
        d.act(Event::SubTab(tab));
        option(&mut d, id, "Back to default");
        assert_eq!(input(&mut d, id), if key { "K" } else { "X" }, "{id}: the kind's");
        let own = format!("Only for {}", d.game.unwrap());
        assert_ne!(find(&mut d, id).changed.as_ref(), Some(&own));
        d.act(Event::SubTab(other_tab));
        assert_eq!(input(&mut d, other), if key { "Y" } else { "U" }, "{other} stays");
        assert_eq!(find(&mut d, other).changed, Some(own));
        option(&mut d, other, "Back to default");
        assert_eq!(d.rig.b.source(slot), romset::bindings::profile::Source::Profile, "nothing is left of the line");
    }
    // A gun's reload, which no kind has.
    let mut d = Desk::new("hotd");
    let slot = d.rig.b.slot_named("gun1.reload").unwrap();
    d.rig.b.set(slot, Value::Inputs(vec![Input::Key("KeyU".into()), Input::Pad(PadButton::North)]));
    d.act(Event::SubTab(KEYS));
    option(&mut d, "key.gun1.reload", "Back to default");
    assert_eq!(input(&mut d, "key.gun1.reload"), "R");
    d.act(Event::SubTab(PAD));
    assert_eq!(input(&mut d, "pad.gun1.reload"), "Y");
}

/// A wheel, then pedals on their own plug: neither is asked for the other's.
#[test]
fn separate_pedals_are_their_own_device() {
    let mut d = Desk::new("daytona");
    let wheel = d.wheel();
    d.begin_set_up(wheel);
    d.turn();
    let s = steps(&mut d);
    assert!(s.lead.contains("Pedals with their own plug are set up after this: skip this."), "{}", s.lead);
    // Both pedals, then the buttons and gears.
    while d.choose("Skip this") {}
    assert!(steps(&mut d).lead.contains("Not set: Gas, Brake"), "{}", steps(&mut d).lead);
    d.act(Event::Button(0));
    // Two axes, and nothing to say what it is: it is asked.
    let pedals = d.rig.plug(PEDALS, 2, "Sample pedals", Class::Named, &[(A(0), -1.0), (A(1), -1.0)]);
    let out = d.act(Event::Device(devices::id(pedals), 0));
    assert_eq!(out, [Outcome::Focus("is-pedals".into())]);
    assert_eq!(page(&mut d).sub_page.as_deref(), Some("What is it?"));
    d.act(Event::Activate("is-pedals".into()));
    let measure = |d: &mut Desk| {
        assert_eq!(steps(d).steps, ["Pedals"]);
        for n in [0, 1] {
            assert!(!steps(d).lead.contains("own plug"));
            d.go(PEDALS, n, -1.0, 1.0);
            d.go(PEDALS, n, 1.0, -1.0);
            d.choose("Next");
        }
        assert!(!steps(d).lead.contains("Not set"), "{}", steps(d).lead);
        d.act(Event::Button(0));
    };
    measure(&mut d);
    assert_eq!(input(&mut d, "device.gas.axis"), "Axis 1 · Sample pedals");
    // Again: the pedals' own parts only, and the wheel's only the wheel.
    d.act(Event::Activate(format!("calibrate-{}", devices::id(pedals))));
    measure(&mut d);
    d.act(Event::Activate(format!("calibrate-{}", devices::id(wheel))));
    assert_eq!(steps(&mut d).steps, ["Straight", "Both ends", "Range"]);
    // Skipped, it is set all the same.
    d.choose("Next");
    d.choose("Skip this");
    assert!(!steps(&mut d).lead.contains("Not set"));
    d.act(Event::Button(0));
    assert_eq!(input(&mut d, "device.wheel.axis"), "Axis 1 · Sample wheel");
}

/// What is asked for is what the device can be.
#[test]
fn a_handbrake_and_a_shifter_are_not_asked_to_turn() {
    let focus =
        |out: &[Outcome]| out.iter().find_map(|o| if let Outcome::Focus(f) = o { Some(f.clone()) } else { None });
    let mut d = Desk::new("daytona");
    let brake = d.rig.plug(40, 50, "Sample handbrake", Class::Named, &[(A(0), -1.0)]);
    d.card(brake, 0);
    assert!(!d.rig.j.busy());
    // Back leads to its card.
    assert_eq!(d.act(Event::Back), [Outcome::Focus(devices::id(brake))]);
    d.card(brake, 0);
    let out = d.act(Event::Activate("is-handbrake".into()));
    assert_eq!(focus(&out).as_deref(), Some("device.shiftup"), "a button's row, never the wheel's: {out:?}");
    assert!(!d.rig.j.busy());
    d.card(brake, 0);
    let out = d.act(Event::Activate("is-other".into()));
    assert_eq!(focus(&out).as_deref(), Some("device.shiftup"));
    // Buttons only: a shifter goes to the gears.
    let lever = d.rig.plug(41, 51, "Sample shifter", Class::Named, &[(B(0), 0.0), (B(1), 0.0)]);
    let out = d.act(Event::Device(devices::id(lever), 0));
    assert_eq!(focus(&out).as_deref(), Some("is-shifter"), "an axis may only show once it moves");
    let out = d.act(Event::Activate("is-shifter".into()));
    assert_eq!(focus(&out).as_deref(), Some("device.gear1"));
    assert!(!d.rig.j.busy());
    // A lever with an axis as well says what it is, and is asked for gears.
    let lever = d.rig.plug(42, 52, "Sample lever", Class::Named, &[(A(0), 0.0), (B(0), 0.0)]);
    d.card(lever, 0);
    d.act(Event::Activate("is-shifter".into()));
    assert_eq!(steps(&mut d).steps, ["Hands off", "Gears", "Hands off"]);
}

/// The second of two sticks starts at what the first left, not over it.
#[test]
fn setting_up_a_second_device_goes_to_what_is_not_set() {
    let mut d = Desk::new("von");
    let on: Vec<(Element, f32)> = (0..6).map(|n| (B(n), 0.0)).collect();
    d.rig.plug(20, 7, "Sample left stick", Class::Named, &on);
    let second = d.rig.plug(21, 8, "Sample right stick", Class::Named, &on);
    let bind = |d: &mut Desk, id: &str, n: u16| {
        d.act(Event::Listen(id.into()));
        d.rig.set(20, B(n % 6), 1.0);
        d.run(400);
        d.rig.set(20, B(n % 6), 0.0);
        d.run(400);
        if d.screen().over.is_some() {
            d.act(Event::Button(1));
        }
    };
    bind(&mut d, "device.lup", 0);
    bind(&mut d, "device.ldown", 1);
    let out = d.act(Event::Device(devices::id(second), 0));
    let first = binds::first_unset(&d.view(), |_| true).unwrap();
    assert!(first != "device.lup" && first != "device.ldown");
    assert_eq!(out[0], Outcome::Focus(first));
    // Nothing is left: it says so.
    let rows: Vec<String> = binds::rows(&d.view(), ClassSel::Named).into_iter().map(|r| r.id).collect();
    for id in rows {
        let i = options(&mut d, &id).iter().position(|o| o == "Clear");
        if let Some(i) = i {
            d.act(Event::Option(id, i));
        } else {
            let r = binds::rows(&d.view(), ClassSel::Named).into_iter().find(|r| r.id == id).unwrap();
            let at = r.target().unwrap();
            d.rig.j.clear(&at, ClassSel::Named, &mut d.rig.b);
        }
    }
    let out = d.act(Event::Device(devices::id(second), 0));
    assert!(words(&out).contains("Every button is set"), "{out:?}");
}

/// Unplugged in the middle, what was found is kept as when leaving.
#[test]
fn unplugging_keeps_what_was_found() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.turn();
    d.gas();
    d.rig.unplug(WHEEL);
    d.run(20);
    let s = steps(&mut d);
    assert!(s.lead.contains("Kept: Wheel and Gas") && s.buttons == ["Done"], "{} {:?}", s.lead, s.buttons);
    d.act(Event::Button(0));
    d.wheel();
    assert_eq!(input(&mut d, "device.gas.axis"), "Axis 2 · Sample wheel");
    assert_eq!(cards(&mut d), [DeviceState::Partly("Brake: not found yet".into())]);
    // A stick, in its second way.
    let mut d = Desk::new("skytargt");
    let key = d.rig.plug(5, 9, "Sample stick", Class::Named, &[(A(0), 0.0), (A(1), 0.0)]);
    d.begin_set_up(key);
    d.run(1200);
    d.go(5, 0, 0.0, -1.0);
    d.run(800);
    d.go(5, 0, -1.0, 1.0);
    d.run(1200);
    d.rig.unplug(5);
    d.run(20);
    let s = steps(&mut d);
    assert!(s.lead.contains("Left and right is set") && !s.lead.contains("Nothing was changed"), "{}", s.lead);
}

/// The toast of another device, pressed in the middle of a set-up.
#[test]
fn a_notice_opened_in_a_set_up_keeps_what_was_found() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.turn();
    let other = d.rig.plug(40, 50, "Sample handbrake", Class::Named, &[(A(0), -1.0)]);
    d.page.notice(&[Notice { device: other, name: "Sample handbrake".into(), setup: State::NotSetUp }], 1);
    let out = d.notice_opened();
    assert!(words(&out).contains("Kept Wheel"), "{out:?}");
    assert_eq!(out.last(), Some(&Outcome::Focus(devices::id(other))));
    assert_eq!(input(&mut d, "device.wheel.axis"), "Axis 1 · Sample wheel");
}

/// Two cards at most, then a row for the rest; the game's own rows come next,
/// and what is seldom needed after them.
#[test]
fn many_devices_are_folded_and_the_rows_are_in_order_of_use() {
    let mut d = Desk::new("daytona");
    let keys: Vec<_> = (0..5)
        .map(|i| d.rig.plug(50 + i, 60 + i as u16, &format!("Sample {i}"), Class::Named, &[(A(0), 0.0)]))
        .collect();
    assert_eq!(problems(&all(&mut d), &[]), Vec::<String>::new());
    d.act(Event::SubTab(DEVICES));
    let p = page(&mut d);
    assert_eq!(p.groups[0].entries.len(), 3);
    assert_eq!(find(&mut d, "more-devices").name, "3 more devices to set up");
    let heads: Vec<String> = p.groups.iter().filter_map(|g| g.title.clone()).filter(|t| !t.is_empty()).collect();
    assert_eq!(heads.first().map(String::as_str), Some("Driving"));
    assert_eq!(heads[heads.len() - 2..], ["Devices", "Start over"]);
    let ids: Vec<String> = binds::rows(&d.view(), ClassSel::Named).into_iter().map(|r| r.id).collect();
    assert_eq!(&ids[..3], ["device.wheel.axis", "device.gas.axis", "device.brake.axis"]);
    let place = |id: &str| ids.iter().position(|x| x.starts_with(id)).unwrap_or_else(|| panic!("{id} in {ids:?}"));
    assert!(place("device.gear1") < place("device.view1") && place("device.view1") < place("device.start"));
    assert!(place("device.start") < place("device.coin1") && place("device.coin1") < place("device.service"));
    // The rest are a page further, and one noticed there is found there.
    d.act(Event::Activate("more-devices".into()));
    assert_eq!(cards(&mut d).len(), 5);
    assert_eq!(d.act(Event::Back), [Outcome::Focus("more-devices".into())]);
    let n = Notice { device: keys[4], name: "Sample 4".into(), setup: State::NotSetUp };
    d.page.notice(std::slice::from_ref(&n), 1);
    assert_eq!(d.notice_opened(), [Outcome::Focus(devices::id(keys[4]))]);
    assert_eq!(cards(&mut d).len(), 5);
    // Of several none is named: the first that waits.
    let t = d.page.notice(&[n], 5);
    assert_eq!(t.text, "5 devices are not set up");
    assert_eq!(d.notice_opened(), [Outcome::Focus(devices::id(keys[0]))]);
    // The pad's bindings come before what every pad has.
    d.act(Event::SubTab(PAD));
    let heads: Vec<_> = page(&mut d).groups.into_iter().filter_map(|g| g.title).collect();
    assert_eq!(heads[heads.len() - 2..], ["Every pad", "Start over"]);
}

/// Nothing is there only to fill the space, and nothing that can't apply.
#[test]
fn what_does_not_apply_is_not_shown() {
    let links = |d: &mut Desk| {
        let rows = page(d).groups.into_iter().flat_map(|g| g.entries);
        rows.filter_map(|e| if let Entry::Row(r) = e { Some(r.id) } else { None }).collect::<Vec<_>>()
    };
    let mut d = Desk::new("daytona");
    assert!(page(&mut d).meters.is_none() && !links(&mut d).contains(&"tuning".to_string()));
    d.act(Event::SubTab(PAD));
    assert!(page(&mut d).meters.is_some());
    d.pad.connected = false;
    assert!(page(&mut d).meters.is_none());
    // Buttons alone need no dead zones.
    let mut d = Desk::new("vf2");
    d.act(Event::SubTab(PAD));
    let l = links(&mut d);
    assert!(!l.contains(&"response".to_string()) && !l.contains(&"steering".to_string()));
}

/// Handlebars and boards are asked for by their own names.
#[test]
fn a_handlebar_game_is_worded_for_one() {
    for g in romset::games::ALL.iter().filter(|g| g.cabinet == Cabinet::Handlebar) {
        let mut d = Desk::new(g.id);
        let key = d.wheel();
        d.begin_set_up(key);
        let mut said = Vec::new();
        for _ in 0..6 {
            let Layout::Steps(s) = d.screen().layout else { break };
            said.push(format!("{} {} {}", s.prompt, s.lead, s.steps.join(" ")));
            d.run(1100);
            d.act(Event::Button(0));
        }
        let said = said.join("\n").to_lowercase();
        assert!(said.contains("handlebar") && !said.contains("wheel") && !said.contains("pedal"), "{}: {said}", g.id);
        assert!(said.contains("throttle") && !said.contains("gas"), "{}: {said}", g.id);
    }
}

/// Measured again, a device is asked only for what it can do.
#[test]
fn calibrate_never_asks_a_handbrake_or_a_shifter_to_steer() {
    let again = |d: &mut Desk, key| {
        let id = format!("calibrate-{}", devices::id(key));
        let rows = page(d).groups.into_iter().flat_map(|g| g.entries);
        let there = rows.into_iter().any(|e| matches!(e, Entry::Row(r) if r.id == id));
        (id, there)
    };
    // A button on a view row: nothing to measure, whatever else is missing.
    let mut d = Desk::new("daytona");
    let brake = d.rig.plug(40, 50, "Sample handbrake", Class::Named, &[(B(0), 0.0)]);
    let bind = |d: &mut Desk, id: &str, device, n: u16| {
        d.act(Event::Listen(id.into()));
        d.rig.set(device, B(n), 1.0);
        d.run(400);
        d.rig.set(device, B(n), 0.0);
        d.run(400);
    };
    bind(&mut d, "device.view1", 40, 0);
    assert!(input(&mut d, "device.view1").contains("handbrake"));
    let (id, there) = again(&mut d, brake);
    assert!(!there);
    d.act(Event::Activate(id));
    assert!(!d.rig.j.busy());
    // A shifter with no wheel set up: the gears, and not the missing wheel.
    let mut d = Desk::new("daytona");
    let lever = d.rig.plug(41, 51, "Sample shifter", Class::Named, &[(B(0), 0.0), (B(1), 0.0)]);
    bind(&mut d, "device.gear1", 41, 0);
    assert!(input(&mut d, "device.gear1").contains("shifter"));
    let (id, _) = again(&mut d, lever);
    d.act(Event::Activate(id));
    assert_eq!(steps(&mut d).steps, ["Hands off", "Gears", "Hands off"]);
}

/// The pedals first, on their own plug: nobody asks them to steer, not even
/// while there is no wheel.
#[test]
fn pedals_set_up_before_the_wheel_are_never_asked_to_steer() {
    let mut d = Desk::new("daytona");
    let pedals = d.rig.plug(PEDALS, 2, "Sample pedals", Class::Named, &[(A(0), -1.0), (A(1), -1.0)]);
    d.card(pedals, 0);
    d.act(Event::Activate("is-pedals".into()));
    // The gas only; the brake is still to be found.
    d.go(PEDALS, 0, -1.0, 1.0);
    d.go(PEDALS, 0, 1.0, -1.0);
    d.choose("Next");
    d.act(Event::Back);
    assert_eq!(cards(&mut d), [DeviceState::Partly("Brake: not found yet".into())]);
    d.card(pedals, 0);
    assert_eq!(steps(&mut d).steps, ["Pedals"]);
    for n in [0, 1] {
        d.go(PEDALS, n, -1.0, 1.0);
        d.go(PEDALS, n, 1.0, -1.0);
        d.choose("Next");
    }
    let out = d.act(Event::Button(0));
    assert_eq!(out, [Outcome::Focus("device.shiftup".into())], "not the wheel's row");
    // Done, though there is no wheel.
    assert_eq!(cards(&mut d), [DeviceState::Ready("Ready".into())]);
    d.act(Event::Activate(format!("calibrate-{}", devices::id(pedals))));
    assert_eq!(steps(&mut d).steps, ["Pedals"]);
}

/// A wrong answer does not quietly take the gas from the pedals that work.
#[test]
fn a_step_says_what_it_would_replace() {
    let mut d = Desk::new("daytona");
    let wheel = d.wheel();
    d.begin_set_up(wheel);
    d.turn();
    assert!(!steps(&mut d).lead.contains("replaces"));
    d.gas();
    d.brake();
    d.act(Event::Back);
    let was = input(&mut d, "device.gas.axis");
    let brake = d.rig.plug(40, 50, "Sample handbrake", Class::Named, &[(A(0), -1.0)]);
    d.card(brake, 0);
    d.act(Event::Activate("is-pedals".into()));
    assert_eq!(steps(&mut d).lead, "This replaces: Axis 2 on Sample wheel. Skip this to keep it.");
    d.choose("Skip this");
    d.act(Event::Back);
    assert_eq!(input(&mut d, "device.gas.axis"), was);
}

/// Whatever the kind of game: a pad's player starts on the pad unless one of
/// their devices plays this kind.
#[test]
fn the_page_opens_on_what_plays_this_kind_of_game() {
    for (id, _) in GAMES {
        let mut d = Desk::new(id);
        let on: Vec<(Element, f32)> = (0..4).map(|n| (B(n), 0.0)).collect();
        d.rig.plug(20, 7, "Sample box", Class::Named, &on);
        assert_eq!(d.opens_on(), PAD, "{id}: it does nothing yet");
        d.pad.connected = false;
        assert_eq!(d.opens_on(), KEYS, "{id}");
        d.pad.connected = true;
        let row = binds::rows(&d.view(), ClassSel::Named).into_iter().find(|r| !r.analog).unwrap().id;
        d.act(Event::SubTab(DEVICES));
        d.act(Event::Listen(row.clone()));
        d.rig.set(20, B(0), 1.0);
        d.run(400);
        d.rig.set(20, B(0), 0.0);
        d.run(400);
        assert!(input(&mut d, &row).contains("Sample box"), "{id} {row}");
        assert_eq!(d.opens_on(), DEVICES, "{id}: it plays this");
    }
    // A wheel that drives is nothing to a fighting game.
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.turn();
    d.act(Event::Back);
    assert_eq!(d.opens_on(), DEVICES);
    let vf2 = &romset::games::VF2;
    d.rig.b = romset::Bindings::defaults(&vf2.controls);
    d.rig.b.set_profile(d.rig.j.profile(vf2.cabinet), romset::bindings::RESERVED_KEYS);
    assert_eq!(d.opens_on(), PAD);
}

/// "What is it?" starts on what the name says; the player still answers.
#[test]
fn the_name_says_where_the_question_starts() {
    for (name, axes, on) in [
        ("Synthetic Handbrake", 1, "is-handbrake"),
        ("Synthetic Pedals", 2, "is-pedals"),
        ("Synthetic SHIFTER", 0, "is-shifter"),
        ("Synthetic Base", 1, "is-wheel"),
        ("Racing Wheel and Pedals", 3, "is-wheel"),
        ("Synthetic Box", 0, "is-other"),
    ] {
        let mut d = Desk::new("daytona");
        let mut has: Vec<(Element, f32)> = (0..axes).map(|n| (A(n), 0.0)).collect();
        has.push((B(0), 0.0));
        let key = d.rig.plug(40, 50, name, Class::Named, &has);
        let out = d.act(Event::Device(devices::id(key), 0));
        assert_eq!(out, [Outcome::Focus(on.into())], "{name}");
        assert!(!d.rig.j.busy(), "{name}: always asked first");
    }
}

/// A sub-page whose last device is pulled out goes back to the page, with
/// something to focus.
#[test]
fn a_sub_page_with_no_device_left_closes() {
    for (sub, button) in [("what", 0), ("waiting", 0)] {
        let mut d = Desk::new("daytona");
        let keys: Vec<_> =
            (0..3).map(|i| d.rig.plug(50 + i, 60 + i as u16, "Sample box", Class::Named, &[(B(0), 0.0)])).collect();
        if sub == "what" {
            d.card(keys[0], button);
        } else {
            d.act(Event::Activate("more-devices".into()));
        }
        assert!(page(&mut d).sub_page.is_some(), "{sub}");
        (0..3).for_each(|i| d.rig.unplug(50 + i));
        let v = d.poll();
        assert!(matches!(&v[..], [Outcome::Focus(id)] if id == "device.shiftup"), "{sub}: {v:?}");
        assert_eq!(page(&mut d).sub_page, None, "{sub}");
    }
}

/// The same devices get their cards under every system's rule.
#[test]
fn made_up_devices_count_as_controllers_on_every_system() {
    for os in ["linux", "windows", "macos"] {
        for elements in [&[(B(0), 0.0)][..], &[(A(0), 0.0)], &[(A(0), 0.0), (B(5), 0.0)]] {
            let mut d = Desk::new("daytona");
            d.rig.j.set_os(os);
            let key = d.rig.plug(40, 50, "Sample box", Class::Named, elements);
            assert_eq!(cards(&mut d), [DeviceState::NotSetUp], "{os} {elements:?}");
            d.card(key, 1);
            d.act(Event::Activate("ignored-devices".into()));
            assert_eq!(cards(&mut d), [DeviceState::Ignored], "{os} {elements:?}");
        }
        // A keyboard's side interface: its keys are none.
        let mut d = Desk::new("daytona");
        d.rig.j.set_os(os);
        d.rig.plug(41, 51, "Keychron K8 Pro", Class::Named, &[(Element::button(30), 0.0)]);
        d.rig.set(41, Element::button(30), 1.0);
        assert_eq!(cards(&mut d).is_empty(), os == "linux", "{os}");
    }
}

/// Every part a game binds has one label, inside the panel at every size and
/// whole; what is lit is the focused row's. Every drawn kind and no other has
/// a picture.
#[test]
fn the_pictures_label_what_the_game_binds() {
    use crate::controls::PadStyle;
    use crate::figure::{self, Part};
    use crate::kit::gallery;
    use romset::bindings::Input;
    use std::cell::Cell;
    use std::collections::HashSet;
    use std::rc::Rc;
    for g in romset::games::ALL {
        let mut d = Desk::new(g.id);
        for style in [PadStyle::Offset, PadStyle::SideBySide] {
            d.pad.style = style;
            for (tab, class) in [(DEVICES, ClassSel::Named), (PAD, ClassSel::Pad), (KEYS, ClassSel::Keyboard)] {
                d.act(Event::SubTab(tab));
                d.focused = None;
                let drawn = tab != DEVICES
                    || matches!(
                        g.cabinet,
                        Cabinet::Driving | Cabinet::Gun | Cabinet::TwinStick | Cabinet::StickAndButtons
                    );
                let Some(f) = d.figure() else {
                    assert!(!drawn, "{} tab {tab}: no picture", g.id);
                    continue;
                };
                assert!(drawn, "{} tab {tab}", g.id);
                let parts: HashSet<Part> = f.marks.iter().map(|m| m.part).collect();
                assert_eq!(parts.len(), f.marks.len(), "{} tab {tab}: a part labelled twice", g.id);
                let rows = binds::rows(&d.view(), class);
                for r in rows {
                    d.focused = Some(r.id.clone());
                    let lit = d.figure().unwrap();
                    let at = format!("{} {}", g.id, r.id);
                    let marks: HashSet<Part> = lit.marks.iter().filter(|m| m.lit).map(|m| m.part).collect();
                    let keys: HashSet<&str> = lit.keys.iter().filter(|k| k.1.lit).map(|k| k.0.as_str()).collect();
                    let inputs: Vec<Input> = r.tokens().iter().filter_map(|t| Input::parse(t)).collect();
                    match class {
                        // Its own inputs' parts and no others.
                        ClassSel::Pad => {
                            let mut own: HashSet<Part> = figure::pad_parts(&inputs).into_iter().collect();
                            for a in r.tokens().iter().filter_map(|t| romset::bindings::Axis::parse(t)) {
                                own.extend(figure::axis_buttons(a.axis).iter().map(|b| Part::Pad(*b)));
                            }
                            assert_eq!(marks, own, "{at}");
                            assert!(own.is_empty() == r.tokens().is_empty(), "{at}: nowhere");
                        }
                        ClassSel::Keyboard => {
                            for i in &inputs {
                                let Input::Key(k) = i else { continue };
                                let listed = f.loose.iter().any(|l| *l == format!("{} ({})", r.name, i.text()));
                                assert!(keys.contains(k.as_str()) != listed, "{at}: {k}");
                            }
                            assert!(keys.iter().all(|k| inputs.contains(&Input::Key(k.to_string()))), "{at}: {keys:?}");
                        }
                        // One part, what the row does; none for the rest.
                        ClassSel::Named => {
                            use figure::{ArcadePart as A, GunPart as G, TwinPart as T, WheelPart as W};
                            let slot = r.id.trim_start_matches("device.");
                            let own = match (g.cabinet, r.kind()) {
                                (Cabinet::Driving, Some(K::Steer)) => Some(Part::Wheel(W::Rim)),
                                (Cabinet::Driving, Some(K::Gas)) => Some(Part::Wheel(W::Gas)),
                                (Cabinet::Driving, Some(K::Brake)) => Some(Part::Wheel(W::Brake)),
                                (Cabinet::Driving, Some(K::ShiftUp)) => Some(Part::Wheel(W::PaddleRight)),
                                (Cabinet::Driving, Some(K::ShiftDown)) => Some(Part::Wheel(W::PaddleLeft)),
                                (Cabinet::Gun, Some(K::Trigger)) => Some(Part::Gun(G::Trigger)),
                                // (By von's own names.)
                                (Cabinet::TwinStick, _) => match slot {
                                    "lup" | "ldown" | "lleft" | "lright" => Some(Part::Twin(true, T::Stick)),
                                    "rup" | "rdown" | "rleft" | "rright" => Some(Part::Twin(false, T::Stick)),
                                    "lshot" => Some(Part::Twin(true, T::Trigger)),
                                    "rshot" => Some(Part::Twin(false, T::Trigger)),
                                    "ldash" => Some(Part::Twin(true, T::Top)),
                                    "rdash" => Some(Part::Twin(false, T::Top)),
                                    _ => None,
                                },
                                (Cabinet::StickAndButtons, Some(K::Lever(_))) => Some(Part::Arcade(A::Stick)),
                                (Cabinet::StickAndButtons, Some(K::Button(n))) => Some(Part::Arcade(A::Button(n))),
                                (Cabinet::StickAndButtons, Some(K::Start)) => Some(Part::Arcade(A::MenuRight)),
                                (Cabinet::StickAndButtons, Some(K::Coin)) => Some(Part::Arcade(A::MenuLeft)),
                                _ => None,
                            };
                            assert_eq!(marks, own.into_iter().collect(), "{at}");
                        }
                    }
                }
                d.focused = None;
                let screen = d.screen();
                for size in gallery::SIZES {
                    let at = format!("{} tab {tab} {style:?} at {size:?}", g.id);
                    let size = egui::vec2(size.0 as f32, size.1 as f32);
                    let ctx = gallery::context(size);
                    let mut kit = crate::kit::Kit::default();
                    let seen = Rc::new(Cell::new(None));
                    let (to, fig) = (seen.clone(), f.clone());
                    kit.set_figure(Some(Box::new(move |p, r, s| {
                        let laid = fig.lay(p, r, s);
                        for l in &laid.placed {
                            let t = &laid.tags[l.index].text;
                            let font = figure::semibold(s, 16.0);
                            let w = p.layout_no_wrap(t.clone(), font, egui::Color32::WHITE).size().x;
                            assert!(r.contains_rect(l.label), "{t}: {:?} out of {r:?}", l.label);
                            assert!(w <= l.label.width() - 4.0 * s, "{t}: {w} in {}", l.label.width());
                        }
                        assert!(r.expand(0.5).contains_rect(laid.picture));
                        assert!(!fig.loose_line(p, laid.line.width(), s).elided, "{:?} is cut", fig.loose);
                        to.set(Some((laid.placed.len(), r.height() / s)));
                    })));
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let mut out = ctx.run_ui(input, |ui| {
                        kit.show(ui.ctx(), &screen, &crate::kit::Input::default());
                    });
                    out.textures_delta.clear();
                    // (At 4:3 there is no detail panel, and no picture.)
                    let Some((labels, h)) = seen.get() else {
                        assert!(size.x / size.y < 1.4, "{at}: not drawn");
                        continue;
                    };
                    assert_eq!(labels, f.marks.len(), "{at}");
                    assert!(h >= f.height() - 0.5, "{at}: only {h}");
                }
            }
        }
    }
}

/// The sticks' labels, by the game: its own names in its own order, and none
/// on a button it does not have.
#[test]
fn the_sticks_say_what_each_game_does_with_them() {
    use crate::figure::{ArcadePart as A, Part};
    let labels = |game: &str| -> Vec<(Part, String)> {
        let f = Desk::new(game).figure().unwrap();
        assert!(f.note.is_some());
        f.marks.into_iter().map(|m| (m.part, m.text)).collect()
    };
    let von: Vec<String> = labels("von").into_iter().map(|l| l.1).collect();
    for name in ["Left stick", "Left shot", "Left dash", "Right stick", "Right shot", "Right dash"] {
        assert!(von.iter().any(|v| v == name), "{name}: {von:?}");
    }
    assert_eq!(von.len(), 6);
    let games: [(&str, &[&str]); 3] =
        [("vf2", &["Guard", "Punch", "Kick"]), ("doa", &["Hold", "Punch", "Kick"]), ("zerogun", &["Shot", "Bomb"])];
    for (game, names) in games {
        let mut want: Vec<(Part, String)> = vec![
            (Part::Arcade(A::Stick), "Stick".into()),
            (Part::Arcade(A::MenuRight), "Start".into()),
            (Part::Arcade(A::MenuLeft), "Coin".into()),
        ];
        want.extend(names.iter().zip(1..).map(|(n, i)| (Part::Arcade(A::Button(i)), n.to_string())));
        let got = labels(game);
        assert!(want.iter().all(|w| got.contains(w)) && got.len() == want.len(), "{game}: {got:?}");
    }
}

/// Under the wheel two rows are enough for all a driving game can have bound.
#[test]
fn what_the_wheel_has_no_place_for_fits_under_it() {
    use crate::figure::Figure;
    let mut most = Figure::default();
    for g in romset::games::ALL.iter().filter(|g| g.cabinet == Cabinet::Driving) {
        let mut d = Desk::new(g.id);
        let key = d.wheel();
        for r in d.rig.j.bindings(&d.rig.b).into_iter().filter(|r| r.in_game && !r.analog).enumerate() {
            let (n, r) = r;
            let element = Element::button(0x120 + n as u16);
            let token = crate::joy::Token::Joy(romset::bindings::joy::JoyToken {
                device: key,
                element,
                part: romset::bindings::joy::Part::Whole,
            });
            let at = crate::joy::Target { role: r.role, scope: crate::joy::Scope::Game };
            let _ = d.rig.j.bind(&at, token, Default::default(), &mut d.rig.b);
        }
        let f = d.figure().unwrap();
        if f.loose.join(", ").len() > most.loose.join(", ").len() {
            most = f;
        }
    }
    println!("{:?}", most.loose);
    assert!(most.loose.len() > 3, "{:?}", most.loose);
    for size in crate::kit::gallery::SIZES {
        let ctx = crate::kit::gallery::context(egui::vec2(size.0 as f32, size.1 as f32));
        let s = crate::theme::scale_for(size.1 as f32);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            // (The panel at its narrowest.)
            assert!(!most.loose_line(ui.painter(), 420.0 * s, s).elided, "{size:?}: {:?}", most.loose);
        });
        out.textures_delta.clear();
    }
}

/// While a row listens what is pressed is lit, and only then.
#[test]
fn what_is_pressed_is_lit_while_a_row_listens() {
    use crate::figure::Part;
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(PAD));
    d.pad.held = 1 << PadButton::ALL.iter().position(|b| *b == PadButton::LeftStick).unwrap();
    let lit = |d: &mut Desk| -> Vec<Part> {
        d.figure().unwrap().marks.into_iter().filter(|m| m.lit).map(|m| m.part).collect()
    };
    assert_eq!(lit(&mut d), []);
    d.act(Event::Listen("pad.shiftup".into()));
    assert_eq!(lit(&mut d), [Part::Pad(PadButton::LeftStick)]);
    // A wheel's part by its role, from what is bound to it.
    let mut d = Desk::new("daytona");
    d.set_up();
    d.act(Event::Listen("device.shiftup".into()));
    assert_eq!(lit(&mut d), []);
    d.rig.set(super::scenes::WHEEL, Element::axis(1), 0.4);
    assert_eq!(lit(&mut d).len(), 1);
}

/// The same on the sticks: the focused row's part, and what is held on the
/// other side only while a row listens.
#[test]
fn the_sticks_light_the_row_and_what_is_pressed() {
    use crate::figure::{ArcadePart as A, Part, TwinPart as T};
    use romset::controls::{Dir, RoleKind as K};
    // (The game, the row, its part, the action whose button is held, its part.)
    let cases = [
        ("von", "device.lshot", Part::Twin(true, T::Trigger), K::RightButton(1), Part::Twin(false, T::Trigger)),
        ("von", "device.rdash", Part::Twin(false, T::Top), K::LeftLever(Dir::Up), Part::Twin(true, T::Stick)),
        ("vf2", "device.up", Part::Arcade(A::Stick), K::Button(3), Part::Arcade(A::Button(3))),
        ("vf2", "device.guard", Part::Arcade(A::Button(1)), K::Start, Part::Arcade(A::MenuRight)),
    ];
    for (game, on, part, other, pressed) in cases {
        let mut d = Desk::new(game);
        d.bind_all();
        d.focused = Some(on.into());
        let lit = |d: &mut Desk| -> std::collections::HashSet<Part> {
            d.figure().unwrap().marks.into_iter().filter(|m| m.lit).map(|m| m.part).collect()
        };
        let rows = d.rig.j.bindings(&d.rig.b);
        let slot = rows
            .iter()
            .filter(|r| r.in_game && !r.analog)
            .position(|r| r.role == crate::joy::RoleRef::Role(other))
            .unwrap_or_else(|| panic!("{game}: no {other:?}"));
        d.rig.set(super::scenes::STICK, Element::button(0x120 + slot as u16), 1.0);
        assert_eq!(lit(&mut d), [part].into(), "{game}: {on}");
        d.act(Event::Listen(on.into()));
        assert_eq!(lit(&mut d), [part, pressed].into(), "{game}: {on} with {other:?}");
        d.act(Event::CancelListen(on.into()));
        assert_eq!(lit(&mut d), [part].into(), "{game}: {on}");
    }
}

/// The note under the sticks is one row in the narrowest panel.
#[test]
fn the_sticks_note_is_one_row() {
    for game in ["von", "vf2"] {
        let f = Desk::new(game).figure().unwrap();
        for size in crate::kit::gallery::SIZES {
            let ctx = crate::kit::gallery::context(egui::vec2(size.0 as f32, size.1 as f32));
            let s = crate::theme::scale_for(size.1 as f32);
            let mut out = ctx.run_ui(Default::default(), |ui| {
                assert_eq!(f.note_rows(ui.painter(), 420.0 * s, s), 1, "{game} {size:?}");
            });
            out.textures_delta.clear();
        }
    }
}

/// At 4:3 the Pad tab gives the meters' room to the list, whatever has focus;
/// they come while a row waits, and stay on the tuning pages.
#[test]
fn the_pad_tab_has_no_meters_at_4_3_until_a_row_waits() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(PAD));
    for on in [None, Some("pad.gas.axis"), Some("pad.shiftup"), Some("steering")] {
        d.focused = on.map(String::from);
        let p = page(&mut d);
        assert!(p.meters.is_some() && p.meters_folded_narrow, "{on:?}");
    }
    d.act(Event::Listen("pad.gas.axis".into()));
    assert!(!page(&mut d).meters_folded_narrow);
    d.act(Event::CancelListen("pad.gas.axis".into()));
    assert!(page(&mut d).meters_folded_narrow);
    d.act(Event::Activate("steering".into()));
    let p = page(&mut d);
    assert!(p.meters.is_some() && !p.meters_folded_narrow);
}

/// Player 2's rows read as player 1's under their own heading, and say whose
/// they are where the heading does not and in every message.
#[test]
fn player_2s_rows_have_player_1s_names() {
    use super::binds::rows;
    for g in romset::games::ALL {
        for class in [ClassSel::Named, ClassSel::Pad, ClassSel::Keyboard] {
            let mut d = Desk::new(g.id);
            let all = rows(&d.view(), class);
            for r in all.iter().filter(|r| r.group().starts_with("Player 2")) {
                let one = r.group().replace("Player 2", "Player 1");
                assert!(all.iter().any(|o| o.group() == one && o.name == r.name), "{} {class:?}: {}", g.id, r.name);
                assert_eq!(r.said(), format!("{} (player 2)", r.name), "{}", g.id);
            }
        }
    }
    let mut d = Desk::new("vf2");
    let all = rows(&d.view(), ClassSel::Named);
    let name = |id: &str| all.iter().find(|r| r.id == id).map(|r| (r.group(), r.name.as_str())).unwrap();
    assert_eq!(name("device.up2"), ("Player 2 stick", "Up"));
    assert_eq!(name("device.guard2"), ("Player 2 buttons", "Guard"));
    assert_eq!(name("device.start2"), ("Cabinet", "Start (player 2)"));
    let slot = d.rig.b.slot_named("guard2").unwrap();
    assert_eq!(d.rig.b.label(slot), "Guard (player 2)");
}

/// The Pad tab's Rumble page.
fn rumble_page(d: &mut Desk) {
    d.act(Event::SubTab(PAD));
    d.act(Event::Activate("rumble".into()));
}

#[test]
fn test_rumble_needs_a_pad_that_can_rumble() {
    let mut d = Desk::new("srallyc");
    rumble_page(&mut d);
    assert_eq!(find(&mut d, "rumble-test").name, "Test");
    d.rumble.pad = None;
    let p = page(&mut d);
    let ids: Vec<_> = p.groups.iter().flat_map(|g| &g.entries).map(|e| format!("{e:?}")).collect();
    assert!(!ids.iter().any(|e| e.contains("rumble-test")), "{ids:?}");
    assert!(matches!(&find(&mut d, "rumble-status").control, Control::Info { value } if value == "No pad can rumble"));
}

#[test]
fn rumble_strength_is_greyed_while_rumble_is_off() {
    let mut d = Desk::new("srallyc");
    rumble_page(&mut d);
    assert_eq!(find(&mut d, "ff_gain").unavailable, None, "on by default");
    d.settings.force_feedback = crate::ff::Mode::Off;
    assert_eq!(find(&mut d, "ff_gain").unavailable.as_deref(), Some("Rumble is off"));
}

/// Where rumble can't work (macOS) the page is still there, to say so.
#[test]
fn the_rumble_page_says_why_where_there_is_no_rumble() {
    let mut d = Desk::new("srallyc");
    d.rumble.never = true;
    d.act(Event::SubTab(PAD));
    assert_eq!(find(&mut d, "rumble").name, "Rumble");
    d.act(Event::Activate("rumble".into()));
    assert!(matches!(&find(&mut d, "rumble-status").control, Control::Info { value } if value == "Not on macOS"));
    let p = page(&mut d);
    assert_eq!(p.groups.iter().map(|g| g.entries.len()).sum::<usize>(), 1);
}

#[test]
fn a_doubled_binding_is_named_on_the_page() {
    let mut d = Desk::new("topskatr");
    let tail = d.rig.b.slot_named("jumptail").unwrap();
    d.rig.b.assign(tail, None, romset::bindings::Input::Key("KeyZ".into()), romset::bindings::RESERVED_KEYS).unwrap();
    d.act(Event::SubTab(KEYS));
    let line = find(&mut d, "key.jumptail").scope_line.unwrap_or_default();
    assert!(line.contains("Also Jump: both get it."), "{line}");
}

fn tried(d: &mut Desk, id: &str) -> Option<(String, bool)> {
    match find(d, id).control {
        Control::Binding { listening, .. } => listening.map(|l| (l.prompt, l.hold_back)),
        _ => None,
    }
}

/// Tried, the pad shows all of itself and sets nothing, until it is told to
/// stop, unplugged or the page left.
#[test]
fn a_pad_is_tried_and_nothing_of_it_is_taken() {
    let mut d = Desk::new("daytona");
    d.act(Event::SubTab(PAD));
    assert_eq!(tried(&mut d, "try-pad"), None);
    d.act(Event::Activate("try-pad".into()));
    assert!(d.page.tries() && d.page.listens() && !d.page.listens_to_keys());
    assert_eq!(tried(&mut d, "try-pad"), Some(("Hold B to end".into(), true)));
    // Its buttons glow, bound or not, and nothing is set by them.
    d.pad.held = 1 << PadButton::ALL.iter().position(|b| *b == PadButton::North).unwrap();
    d.pad.axes[PadAxis::ALL.iter().position(|a| *a == PadAxis::RightStickY).unwrap()] = 1.0;
    let lit = |d: &mut Desk, b| d.figure().unwrap().marks.iter().any(|m| m.part == Part::Pad(b) && m.lit);
    assert!(lit(&mut d, PadButton::North));
    let before = input(&mut d, "pad.shiftup");
    assert_eq!(d.press(Some(0), Pressed::Button(PadButton::North)), []);
    assert_eq!(input(&mut d, "pad.shiftup"), before);
    // And what the game has no use for is measured too.
    let p = page(&mut d);
    assert!(!p.meters_folded && !p.meters_folded_narrow);
    let meters = p.meters.unwrap().meters;
    let labels: Vec<&str> = meters.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(labels, ["Wheel", "Game gets", "Gas", "Brake", "Left stick ↕", "Right stick ↔", "Right stick ↕"]);
    assert_eq!(meters.last().unwrap().value, 1.0);
    assert!(problems(&[d.screen()], &[]).is_empty());
    d.act(Event::CancelListen("try-pad".into()));
    assert!(!d.page.tries() && !d.page.listens());
    assert_eq!(tried(&mut d, "try-pad"), None);
    for end in [Event::SubTab(PAD), Event::Back] {
        d.act(Event::Activate("try-pad".into()));
        d.act(end);
        assert!(!d.page.tries());
    }
    d.act(Event::SubTab(PAD));
    d.act(Event::Activate("try-pad".into()));
    d.pad.connected = false;
    d.run(10);
    assert!(!d.page.tries());
    // Left alone for 30 seconds, it ends: a pad with no B or Guide gets out.
    d.pad.connected = true;
    d.act(Event::Activate("try-pad".into()));
    d.run(29_000);
    assert!(d.page.tries(), "not yet");
    d.pad.held = 0;
    d.run(29_000);
    // (A stick that shakes a little is not input.)
    d.pad.axes[0] = 0.02;
    d.run(100);
    assert!(d.page.tries(), "something was done 29 s ago");
    d.run(2_000);
    assert!(!d.page.tries());
    // The sub-pages with the pad's meters have the row too.
    d.pad.connected = true;
    for link in ["steering", "response"] {
        d.act(Event::Activate(link.into()));
        assert_eq!(tried(&mut d, "try-pad"), None, "{link}");
        d.act(Event::Back);
    }
}

#[test]
fn a_named_device_is_tried_until_it_is_unplugged() {
    let mut d = Desk::new("daytona");
    d.wheel();
    d.run(1000);
    d.act(Event::SubTab(DEVICES));
    d.act(Event::Activate("try-device".into()));
    assert_eq!(tried(&mut d, "try-device"), Some(("Hold B to end".into(), true)));
    assert!(d.page.tries());
    d.pad.connected = false;
    d.run(10);
    // (No pad to hold a B on: the wheel is still tried.)
    assert_eq!(tried(&mut d, "try-device"), Some(("Esc to end".into(), false)));
    d.rig.unplug(WHEEL);
    d.run(20);
    assert!(!d.page.tries());
}

/// A game with a button for each view has "Next view" before them, on the
/// pad's Y; over all driving games too.
#[test]
fn next_view_comes_before_the_single_views() {
    for game in [Some("daytona"), None] {
        let mut d = Desk::new("daytona");
        d.game = game.and(d.game);
        d.act(Event::SubTab(PAD));
        let rows = page(&mut d).groups.into_iter().flat_map(|g| g.entries);
        let views: Vec<String> = rows
            .filter_map(|e| if let Entry::Row(r) = e { Some(r) } else { None })
            .filter(|r| r.id.contains("view"))
            .map(|r| r.name)
            .collect();
        assert_eq!(views, ["Next view", "View 1", "View 2", "View 3", "View 4"], "{game:?}");
        assert_eq!(input(&mut d, "pad.nextview"), "Y");
        assert_eq!(input(&mut d, "pad.view1"), "Not set");
    }
}

/// Two arcade sticks of one model that show up as Xbox 360 controllers
/// (docs/play.md), or of two models.
const XBOX: (u16, u16) = (0x045e, 0x028e);
const STICKS: &str = "Xbox 360 Controller";

fn sticks(other: (u16, u16)) -> Desk {
    let mut d = Desk::new("von");
    d.rig.pad(0, XBOX, STICKS);
    d.rig.pad(1, other, STICKS);
    // In Settings, where a kind of cabinet is set.
    d.game = None;
    d
}

fn tap(d: &mut Desk, id: DeviceId, b: PadButton) {
    let g = crate::controls::button(b);
    d.rig.j.who_pad(id, crate::pad::Event::Pressed(g));
    d.press(Some(id), Pressed::Button(b));
    d.rig.j.who_pad(id, crate::pad::Event::Released(g));
}

/// The left stick pushed up, as a stick rather than a d-pad.
fn push(d: &mut Desk, id: DeviceId) {
    d.rig.j.who_pad(id, crate::pad::Event::Axis(gilrs::Axis::LeftStickY, 1.0));
    d.press(Some(id), Pressed::Axis(PadAxis::LeftStickY, true));
    d.rig.j.who_pad(id, crate::pad::Event::Axis(gilrs::Axis::LeftStickY, 0.0));
}

fn answer(d: &mut Desk, id: DeviceId, stick: bool) {
    if stick {
        push(d, id);
    } else {
        tap(d, id, PadButton::DPadUp);
    }
    tap(d, id, PadButton::South);
    tap(d, id, PadButton::East);
}

fn begin(d: &mut Desk) {
    d.act(Event::Activate("sticks".into()));
    assert!(d.page.asks_pads() && d.page.listens() && !d.page.listens_to_keys());
}

fn set_up_sticks(d: &mut Desk, stick: bool) {
    begin(d);
    answer(d, 0, stick);
    answer(d, 1, stick);
    assert!(!d.page.listens(), "the last step's buttons are the pads' again");
}

/// What `controls/kind-twin-stick.txt` would hold, slot by slot.
fn lines(p: &romset::bindings::profile::Profile) -> Vec<String> {
    let mut v: Vec<String> =
        p.slots().iter().filter_map(|(s, e)| Some(format!("{s:?} {:?}", e.joy.as_ref()?))).collect();
    v.sort();
    v
}

/// The first text example under "One particular gamepad", its lever and
/// buttons of the kind.
fn documented(up: [&str; 4]) -> Vec<String> {
    let doc = include_str!("../../../../../docs/play.md");
    let block = doc.split("#### One particular gamepad").nth(1).unwrap().split("```").nth(1).unwrap();
    let here = format!("os = {}", romset::bindings::joy::this_os());
    let mut text = block.trim_start_matches("text").replace("os = windows", &here);
    for (from, to) in ["DPadUp", "DPadDown", "DPadLeft", "DPadRight"].into_iter().zip(up) {
        text = text.replace(from, to);
    }
    lines(&romset::bindings::profile::Profile::parse(&text, romset::bindings::RESERVED_KEYS))
}

#[test]
fn two_sticks_are_set_up_and_the_file_says_what_the_docs_do() {
    let stick_dirs = ["LeftStickUp", "LeftStickDown", "LeftStickLeft", "LeftStickRight"];
    for (stick, names) in [(false, ["DPadUp", "DPadDown", "DPadLeft", "DPadRight"]), (true, stick_dirs)] {
        let mut d = sticks(XBOX);
        assert!(
            matches!(find(&mut d, "sticks").control, Control::Link { value, .. } if value == "2 gamepads connected")
        );
        set_up_sticks(&mut d, stick);
        let s = steps(&mut d);
        assert_eq!((s.at, s.prompt.as_str()), (2, "Both sticks are set"));
        assert_eq!(s.buttons, ["Done", "Swap the two", "Start again"]);
        assert!(s.note.contains("same model"), "{}", s.note);
        assert!(d.said.contains(&Outcome::KeepBindings));
        let kind = d.rig.b.kind().unwrap();
        assert_eq!(lines(d.rig.j.profile(kind)), documented(names));
        assert_eq!(d.act(Event::Button(0)), [Outcome::Focus("device.lup".into())]);
        let lever = if stick { "L stick ↑" } else { "D-pad ↑" };
        assert_eq!(input(&mut d, "device.lup"), format!("{lever} · {STICKS} (1)"));
        assert_eq!(input(&mut d, "device.rshot"), format!("A · {STICKS} (2)"));
        let p = page(&mut d);
        let used: Vec<_> = p.devices.iter().map(|c| (c.name.clone(), c.used_for.clone())).collect();
        assert_eq!(used[0], (format!("{STICKS} (1)"), "Left stick, Start, Coin".into()));
        assert_eq!(used[1], (format!("{STICKS} (2)"), "Right stick".into()));
        // Just set: nothing is asked, and both pads are the game's by name.
        assert_eq!(d.rig.j.who(&d.rig.b), None);
        assert_eq!(d.rig.j.claims(&d.rig.b), [0, 1]);
        assert_eq!(problems(&all(&mut d), &[]), Vec::<String>::new());
    }
}

#[test]
fn the_left_stick_again_is_said_and_waited_past() {
    let mut d = sticks(XBOX);
    begin(&mut d);
    answer(&mut d, 0, false);
    tap(&mut d, 0, PadButton::DPadUp);
    let s = steps(&mut d);
    assert_eq!((s.at, s.warn), (1, true));
    assert_eq!(s.lead, "That was the left stick again. Push the other one.");
    // Start, Select and a lever's other ways are no answer to anything.
    tap(&mut d, 1, PadButton::DPadDown);
    tap(&mut d, 1, PadButton::South);
    assert_eq!(steps(&mut d).prompt, "Push the right stick up");
    tap(&mut d, 1, PadButton::DPadUp);
    assert!(!steps(&mut d).warn);
    tap(&mut d, 1, PadButton::Start);
    tap(&mut d, 1, PadButton::DPadUp);
    assert_eq!(steps(&mut d).prompt, "Press the right stick's trigger");
}

#[test]
fn skip_stop_and_start_again() {
    let mut d = sticks(XBOX);
    let kind = d.rig.b.kind().unwrap();
    begin(&mut d);
    answer(&mut d, 0, false);
    // Stop here: nothing was changed.
    assert_eq!(d.act(Event::Button(2)), [Outcome::Focus("sticks".into())]);
    assert!(lines(d.rig.j.profile(kind)).is_empty() && !d.page.listens());
    // Start again forgets what was answered.
    begin(&mut d);
    tap(&mut d, 1, PadButton::DPadUp);
    d.act(Event::Button(1));
    assert_eq!(steps(&mut d).prompt, "Push the left stick up");
    // Skip the left trigger and the right top button.
    tap(&mut d, 0, PadButton::DPadUp);
    d.act(Event::Button(0));
    tap(&mut d, 0, PadButton::East);
    tap(&mut d, 1, PadButton::DPadUp);
    tap(&mut d, 1, PadButton::South);
    d.act(Event::Button(0));
    assert_eq!(steps(&mut d).at, 2);
    d.act(Event::Button(0));
    assert_eq!(input(&mut d, "device.lshot"), "Not set");
    assert_eq!(input(&mut d, "device.rdash"), "Not set");
    assert!(input(&mut d, "device.ldash").starts_with("B · "));
}

#[test]
fn a_swap_and_a_reset() {
    for other in [XBOX, (0x1209, 0x0001)] {
        let mut d = sticks(other);
        set_up_sticks(&mut d, false);
        let before = d.rig.j.stick_sides(&d.rig.b);
        d.act(Event::Button(1));
        let after = d.rig.j.stick_sides(&d.rig.b);
        // The physical pad 1 is the left one now.
        let left = d.rig.j.gamepads().into_iter().find(|k| Some(*k) == after[0]).unwrap();
        assert_eq!(left.model, before[1].unwrap().model, "{other:?}");
        let up = Element::of_pad_button(PadButton::DPadUp);
        let token =
            romset::bindings::joy::JoyToken { device: left, element: up, part: romset::bindings::joy::Part::Whole };
        assert_eq!(d.rig.b.joy_for(d.rig.b.slot_named("lup").unwrap()), [token]);
        assert_eq!(d.rig.b.joy_for(d.rig.b.slot_named("coin1").unwrap())[0].device, left);
        d.rig.j.who_pad(1, crate::pad::Event::Pressed(gilrs::Button::North));
        assert_eq!(d.rig.j.pad_held(left), [PadButton::North], "it is pad 1");
        d.act(Event::Button(0));
        // Again from the page's row.
        d.act(Event::Activate("swap".into()));
        assert_eq!(d.rig.j.stick_sides(&d.rig.b)[0].map(|k| k.model), before[0].map(|k| k.model));
        // Reset: ordinary pads again, with no claim and nothing named.
        assert!(find(&mut d, "reset-bindings-device").help.contains("every other device bound by name"));
        d.act(Event::Activate("reset-bindings-device".into()));
        assert_eq!(d.rig.j.stick_sides(&d.rig.b), [None, None]);
        assert!(d.rig.j.claims(&d.rig.b).is_empty());
        assert_eq!(input(&mut d, "device.lup"), "Not set");
    }
}

#[test]
fn a_stick_that_is_away_keeps_its_set_up() {
    let mut d = sticks(XBOX);
    set_up_sticks(&mut d, false);
    d.act(Event::Button(0));
    d.rig.unplug(1);
    let p = page(&mut d);
    assert_eq!(p.devices[1].state, DeviceState::NotConnected);
    assert_eq!(p.devices[1].name, format!("{STICKS} (2)"));
    assert!(input(&mut d, "device.rup").ends_with("(2)"));
    let row = find(&mut d, "sticks");
    assert_eq!(row.unavailable.as_deref(), Some("Needs two gamepads: 1 connected"));
    assert!(find(&mut d, "swap").unavailable.is_some());
}

#[test]
fn one_gamepad_greys_the_row_and_an_unplug_ends_the_steps() {
    let mut d = Desk::new("von");
    d.rig.pad(0, XBOX, STICKS);
    assert_eq!(find(&mut d, "sticks").unavailable.as_deref(), Some("Needs two gamepads: 1 connected"));
    d.act(Event::Activate("sticks".into()));
    assert!(!d.page.listens());
    d.rig.pad(1, XBOX, STICKS);
    begin(&mut d);
    answer(&mut d, 0, false);
    d.rig.unplug(0);
    let out = d.poll();
    assert!(words(&out).contains("Nothing was changed"), "{out:?}");
    assert!(!d.page.listens() && lines(d.rig.j.profile(d.rig.b.kind().unwrap())).is_empty());
    // Other games have no such row.
    let mut d = Desk::new("vf2");
    d.rig.pad(0, XBOX, STICKS);
    assert!(!page(&mut d)
        .groups
        .iter()
        .flat_map(|g| &g.entries)
        .any(|e| matches!(e, Entry::Row(r) if r.id == "sticks")));
}

/// What is said over the game of the two sticks.
#[test]
fn the_game_says_which_stick_is_missing_or_asks_which_is_which() {
    let mut d = sticks(XBOX);
    set_up_sticks(&mut d, false);
    let said = |d: &mut Desk| {
        d.rig.j.watch_sticks(&d.rig.b);
        d.rig.j.playing(Some(&d.rig.b), true);
        d.rig.j.who_said(d.rig.now)
    };
    assert_eq!(said(&mut d), None);
    d.rig.unplug(1);
    assert!(said(&mut d).unwrap().starts_with("Right stick unplugged. The left one plays on."));
    d.rig.pad(1, XBOX, STICKS);
    assert_eq!(said(&mut d), None, "known again");
    // The next start, with one plugged in.
    let restart = |d: &mut Desk| {
        for id in [0, 1] {
            d.rig.unplug(id);
        }
        d.rig.j.forget_session();
    };
    restart(&mut d);
    d.rig.pad(1, XBOX, STICKS);
    assert!(said(&mut d).unwrap().starts_with("One of the two sticks is connected. It plays the left lever."));
    assert_eq!(said(&mut d), None, "once");
    d.rig.pad(0, XBOX, STICKS);
    assert_eq!(said(&mut d), None, "as last time: nothing tells them apart, and nothing is asked");
    let model = d.rig.j.gamepads()[0].model;
    d.rig.j.ask_again(model);
    assert_eq!(said(&mut d).as_deref(), Some("Which stick is which? Press a button on the left one."));
    d.rig.j.who_pad(0, crate::pad::Event::Pressed(gilrs::Button::South));
    let after = said(&mut d).unwrap();
    assert_eq!(after, "Left stick: the one you pressed. Wrong way round? Swap the two in Settings, Controls.");
}

/// The next start, the pads plugged in one at a time: what is said.
fn next_start_says(d: &mut Desk, plugged: &[DeviceId], order: [DeviceId; 2]) -> [String; 2] {
    for id in plugged {
        d.rig.unplug(*id);
    }
    d.rig.j.forget_session();
    order.map(|id| {
        d.rig.pad(id, XBOX, STICKS);
        d.rig.j.watch_sticks(&d.rig.b);
        d.rig.j.playing(Some(&d.rig.b), true);
        d.rig.j.who_said(d.rig.now).unwrap_or_default()
    })
}

#[test]
fn the_left_stick_is_number_one_whatever_order_they_connected_in() {
    // An ordinary pad of the model first; then the left stick second.
    for (pads, left, right) in [(3, 1, 2), (2, 1, 0)] {
        let mut d = Desk::new("von");
        for id in 0..pads {
            d.rig.pad(id, XBOX, STICKS);
        }
        begin(&mut d);
        answer(&mut d, left, false);
        answer(&mut d, right, false);
        d.act(Event::Button(0));
        // Just set, each still answers for its own lever.
        d.rig.j.who_pad(left, crate::pad::Event::Pressed(gilrs::Button::North));
        let sides = d.rig.j.stick_sides(&d.rig.b);
        assert_eq!(d.rig.j.pad_held(sides[0].unwrap()), [PadButton::North]);
        assert_eq!(sides.map(|k| k.unwrap().unit), [1, 2]);
        let all: Vec<DeviceId> = (0..pads).collect();
        // Plugged in as before (the ordinary pad left out).
        let mut order = [left, right];
        order.sort();
        let [one, two] = next_start_says(&mut d, &all, order);
        assert!(one.starts_with("One of the two sticks is connected. It plays the left"), "{one}");
        // Asked only where one that was there is not.
        let asks = "Which stick is which? Press a button on the left one.";
        assert_eq!(two, if pads == 3 { asks } else { "" });
        if pads == 2 {
            let unit = |id| d.rig.j.key_of(id).unwrap().unit;
            assert_eq!([left, right].map(unit), [1, 2]);
        }
    }
}

fn add(d: &mut Desk, role: K, id: DeviceId, b: PadButton) {
    let t = d.rig.j.pad_token(id, &Pressed::Button(b), false).unwrap();
    let at = Target { role: RoleRef::Role(role), scope: crate::joy::Scope::Kind };
    d.rig.j.bind(&at, Token::Joy(t), How { take: false, add: true }, &mut d.rig.b).unwrap();
}

const OTHER: (u16, u16) = (0x1209, 0x0001);
const THIRD: (u16, u16) = (0x1209, 0x0002);

#[test]
fn a_swap_carries_whole_lines_and_leaves_other_devices_coin_and_start() {
    let mut d = sticks(OTHER);
    d.rig.pad(2, THIRD, "Sample pad");
    set_up_sticks(&mut d, false);
    add(&mut d, K::LeftLever(romset::controls::Dir::Up), 0, PadButton::North);
    add(&mut d, K::RightButton(1), 1, PadButton::West);
    add(&mut d, K::Coin, 2, PadButton::North);
    add(&mut d, K::Start, 2, PadButton::West);
    let kind = d.rig.b.kind().unwrap();
    let before = lines(d.rig.j.profile(kind));
    let third = d.rig.j.gamepads()[2];
    let of = |d: &Desk, slot| d.rig.b.joy_for(d.rig.b.slot_named(slot).unwrap()).to_vec();
    let (rup, coin) = (of(&d, "rup"), of(&d, "coin1"));
    d.rig.j.swap_sticks(&mut d.rig.b).unwrap();
    assert_eq!(of(&d, "lup"), rup);
    assert_eq!(of(&d, "rup").len(), 2, "both of the left's went across");
    let swapped = of(&d, "coin1");
    assert_eq!(swapped.len(), coin.len());
    assert!(swapped.iter().any(|t| t.device == third) && swapped != coin);
    d.rig.j.swap_sticks(&mut d.rig.b).unwrap();
    assert_eq!(lines(d.rig.j.profile(kind)), before);
}

/// The names under "From your presses".
fn pressed_rows(d: &mut Desk) -> Vec<String> {
    let s = steps(d);
    let groups = s.columns.iter().flatten().filter_map(|b| match b {
        StepBlock::Rows(g) if g.title.as_deref() == Some("From your presses") => Some(g),
        _ => None,
    });
    let rows = groups.flat_map(|g| &g.entries);
    rows.filter_map(|e| if let Entry::Row(r) = e { Some(r.name.clone()) } else { None }).collect()
}

#[test]
fn what_is_skipped_the_second_time_is_not_left_on_the_other_stick() {
    let mut d = sticks(OTHER);
    set_up_sticks(&mut d, false);
    d.act(Event::Button(0));
    // The other way round, the left trigger skipped.
    begin(&mut d);
    tap(&mut d, 1, PadButton::DPadUp);
    d.act(Event::Button(0));
    tap(&mut d, 1, PadButton::East);
    answer(&mut d, 0, false);
    assert_eq!(pressed_rows(&mut d).len(), 5, "{:?}", pressed_rows(&mut d));
    d.act(Event::Button(0));
    assert_eq!(input(&mut d, "device.lshot"), "Not set");
    // The left one skipped entirely: the right can't be it.
    begin(&mut d);
    let left = d.rig.j.stick_sides(&d.rig.b)[0];
    (0..3).for_each(|_| drop(d.act(Event::Button(0))));
    tap(&mut d, 1, PadButton::DPadUp);
    let s = steps(&mut d);
    assert_eq!((s.lead.as_str(), s.warn), ("That one is the left stick already. Push the other one.", true));
    answer(&mut d, 0, false);
    assert_eq!(pressed_rows(&mut d).len(), 3);
    assert_eq!(d.rig.j.stick_sides(&d.rig.b)[0], left);
    // The right one skipped entirely, the old right taken as the left.
    d.act(Event::Button(0));
    begin(&mut d);
    answer(&mut d, 0, false);
    (0..3).for_each(|_| drop(d.act(Event::Button(0))));
    assert_eq!(d.rig.j.stick_sides(&d.rig.b)[1], None);
}

#[test]
fn coin_and_start_of_another_device_stay() {
    let mut d = sticks(OTHER);
    d.rig.pad(2, THIRD, "Sample pad");
    add(&mut d, K::Coin, 2, PadButton::North);
    set_up_sticks(&mut d, false);
    let coin = d.rig.b.joy_for(d.rig.b.slot_named("coin1").unwrap());
    let buttons: Vec<_> = coin.iter().map(|t| t.element.pad_button().unwrap()).collect();
    assert_eq!(buttons, [PadButton::Select, PadButton::North]);
}

#[test]
fn start_again_with_a_stick_away_says_why() {
    let mut d = sticks(XBOX);
    set_up_sticks(&mut d, false);
    d.rig.unplug(1);
    let out = d.act(Event::Button(2));
    assert!(words(&out).contains("Connect the second stick"), "{out:?}");
    assert_eq!(steps(&mut d).at, 2);
}

#[test]
fn a_wrong_pad_taken_as_the_left_keeps_nothing_after_start_again() {
    let mut d = sticks(OTHER);
    d.rig.pad(2, THIRD, "Sample pad");
    begin(&mut d);
    answer(&mut d, 2, false);
    answer(&mut d, 1, false);
    d.act(Event::Button(2));
    answer(&mut d, 0, false);
    answer(&mut d, 1, false);
    assert_eq!(d.rig.j.claims(&d.rig.b), [0, 1]);
    for slot in ["coin1", "start"] {
        assert_eq!(d.rig.b.joy_for(d.rig.b.slot_named(slot).unwrap()).len(), 1, "{slot}");
    }
}

#[test]
fn the_last_page_stays_true_after_a_swap() {
    let mut d = sticks(OTHER);
    // Over the game, for its own names of the inputs.
    d.game = Some(romset::games::find("von").unwrap().title);
    begin(&mut d);
    // The left trigger skipped.
    tap(&mut d, 0, PadButton::DPadUp);
    d.act(Event::Button(0));
    tap(&mut d, 0, PadButton::East);
    answer(&mut d, 1, false);
    let before = pressed_rows(&mut d);
    d.act(Event::Button(1));
    let after = pressed_rows(&mut d);
    assert_eq!((before.len(), after.len()), (5, 5));
    // The skipped one is the right one's trigger now.
    let slot = |d: &Desk, s| d.rig.b.joy_for(d.rig.b.slot_named(s).unwrap()).len();
    assert_eq!((slot(&d, "lshot"), slot(&d, "rshot")), (1, 0));
    let shot = |rows: &[String], i: usize| rows.iter().filter(|r| r.ends_with("shot")).nth(i).cloned();
    assert!(shot(&before, 0).unwrap().starts_with("Right"), "{before:?}");
    assert!(shot(&after, 0).unwrap().starts_with("Left"), "{after:?}");
}

#[test]
fn the_pad_tabs_picture_changes_with_the_pad_in_use() {
    use crate::controls::PadStyle;
    use crate::figure::Art;
    let mut d = Desk::new("vf2");
    d.act(Event::SubTab(PAD));
    // Resting and trying the pad, one pad after the other.
    for trying in [false, true] {
        if trying {
            d.act(Event::Listen("try-pad".into()));
        }
        for style in [PadStyle::Offset, PadStyle::SideBySide, PadStyle::Offset] {
            d.pad.style = style;
            assert_eq!(d.figure().and_then(|f| f.art), Some(Art::pad(style)), "trying: {trying}");
        }
    }
}
