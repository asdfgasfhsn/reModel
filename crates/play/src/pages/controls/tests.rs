//! The page from the kit's events to the bindings, and its limits.

use super::scenes::{Desk, GAMES, WHEEL};
use super::*;
use crate::joy::source::Id as DeviceId;
use crate::joy::{Class, RoleRef, Setup as State};
use crate::kit::limits::problems;
use crate::kit::Value;
use romset::bindings::joy::Element;
use romset::controls::RoleKind as K;
use romset::{PadAxis, PadButton};

const A: fn(u16) -> Element = Element::axis;
const B: fn(u16) -> Element = Element::button;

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

#[test]
fn every_games_page_keeps_the_kits_limits() {
    for g in romset::games::ALL {
        let mut d = Desk::new(g.id);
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
    for g in romset::games::ALL {
        let mut d = Desk::new(g.id);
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
    d.card(key, 0);
    let s = steps(&mut d);
    assert_eq!(s.steps, ["Hands off", "Wheel", "Pedals", "Gears", "Hands off"]);
    assert_eq!((s.at, s.prompt.as_str()), (0, "Hands off the wheel and feet off the pedals"));
    d.turn();
    let s = steps(&mut d);
    assert_eq!((s.at, s.prompt.as_str()), (2, "Press the gas to the floor, then let go"));
    d.gas();
    d.brake();
    assert_eq!(steps(&mut d).at, 3);
    d.gears();
    let s = steps(&mut d);
    assert_eq!((s.at, s.prompt.as_str()), (4, "Hands and feet off once more"));
    d.run(1200);
    let s = steps(&mut d);
    assert_eq!((s.prompt.as_str(), &s.buttons[..]), ("All set", &["Done".to_string(), "Start again".into()][..]));
    assert!(d.said.contains(&Outcome::KeepBindings));
    let out = d.act(Event::Button(0));
    assert!(matches!(&out[..], [Outcome::Focus(id)] if id.starts_with("calibrate-")), "{out:?}");
    assert_eq!(cards(&mut d), [DeviceState::Ready("Ready".into())]);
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
    d.card(key, 0);
    d.turn();
    d.gas();
    let out = d.act(Event::Back);
    assert!(words(&out).contains("Kept Wheel and Gas"), "{out:?}");
    assert!(!d.rig.j.busy());
    assert_eq!(cards(&mut d), [DeviceState::Partly("Brake: not found yet".into())]);
    // Only the pedals are asked for (both: they may share an axis).
    d.card(key, 0);
    assert_eq!(steps(&mut d).steps, ["Hands off", "Pedals", "Gears", "Hands off"]);
    d.run(1100);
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
    d.card(key, 0);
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
    d.card(key, 0);
    d.turn();
    d.gas();
    d.act(Event::Button(0));
    d.act(Event::Button(0));
    d.run(1200);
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
    d.card(key, 0);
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
    assert_eq!(cards(&mut d), [DeviceState::Ignored]);
    assert_eq!(Controls::attention(&d.rig.j, &d.rig.b), None);
    d.card(key, 0);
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
    assert_eq!((input(&mut d, brake), input(&mut d, gas)), ("Axis 2 · Sample wheel".into(), "Not set".into()));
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
    assert!(words(&out).contains("own keys"), "{out:?}");
    assert!(d.page.listens());
    d.press(None, Pressed::Key("KeyP".into()));
    assert!(!d.page.listens());
    assert_eq!(input(&mut d, id), "P");
    assert!(find(&mut d, id).changed.is_none(), "for the kind, not this game");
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
    assert_eq!((input(&mut d, id).as_str(), r.changed.as_deref()), ("U", Some("This game")));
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
    d.card(key, 0);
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
    assert_eq!(steps(&mut d).prompt, "All set");
    d.act(Event::Button(0));
    assert_eq!(input(&mut d, "device.stickx.axis"), "Axis 1 · Sample stick");
    assert_eq!(input(&mut d, "device.sticky.axis"), "Axis 2 · Sample stick");
    assert_eq!(d.rig.j.devices(Some(&d.rig.b))[0].setup, State::Ready);
}

#[test]
fn a_device_with_buttons_only_is_set_row_by_row() {
    let mut d = Desk::new("vf2");
    let key = d.rig.plug(5 as DeviceId, 9, "Sample box", Class::Named, &[(B(0), 0.0)]);
    d.card(key, 0);
    assert!(matches!(&d.said[..], [Outcome::Focus(id), Outcome::Toast(_)] if id.starts_with("device.")));
    page(&mut d);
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
    d.card(key, 0);
    d.run(100);
    d.page.close(&mut d.rig.j);
    assert!(!d.rig.j.busy());
    d.act(Event::Listen("device.gas.axis".into()));
    assert!(d.rig.j.busy());
    d.page.close(&mut d.rig.j);
    assert!(!d.rig.j.busy() && !d.page.listens());
    d.act(Event::SubTab(KEYS));
    let n = Notice { device: key, name: "Sample wheel".into(), setup: State::NotSetUp };
    assert_eq!(d.page.notice(&n).button.as_deref(), Some("Set up"));
    let out = d.page.open_noticed(&mut d.rig.j);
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

/// Reset is for its own tab: the other two, what was measured and the other
/// games' own lines stay.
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
            assert_eq!(row.help.contains("of its own"), own && i > 0, "{}", row.help);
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
    let keyboard = "Keychron Keychron K8 Pro System Control";
    let mut d = Desk::new("daytona");
    let keys = [(B(0x74), 0.0), (B(0x8e), 0.0), (B(0x8f), 0.0)];
    let key = d.rig.plug(30, 40, keyboard, Class::Named, &keys);
    assert!(cards(&mut d).is_empty());
    assert_eq!(Controls::attention(&d.rig.j, &d.rig.b), None);
    // Its power key was pressed: still a keyboard, and nobody is told.
    d.rig.set(30, B(0x74), 1.0);
    d.rig.set(30, B(0x74), 0.0);
    assert!(cards(&mut d).is_empty() && d.rig.j.notice(Some(&d.rig.b)).is_none());
    // The controller check still has it.
    assert!(d.rig.j.devices(None).iter().any(|i| i.key == key));
    // A real one beside it counts.
    d.wheel();
    assert_eq!(Controls::attention(&d.rig.j, &d.rig.b), Some(1));

    // On Linux, by the kernel's codes.
    let linux = |name: &str, has: &[Element], used: bool| could(name, has.iter().copied(), used, "linux");
    assert!(!linux(keyboard, &[B(0x74), B(0x8e)], true));
    assert!(!linux("Some Keyboard Consumer Control", &[A(0x20), A(0x28), B(0x73)], true), "a volume wheel");
    assert!(!linux("Sample box", &[B(0x74)], false), "nobody touched it");
    assert!(linux("Sample box", &[B(0x74)], true));
    for has in [A(0), B(0x120), B(0x130), B(0x2c0)] {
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
            if !link || r.id.starts_with("reset-") {
                continue;
            }
            let out = d.act(Event::Activate(r.id.clone()));
            assert!(d.page.sub.is_some() || out == [Outcome::Check], "{}: {out:?}", r.id);
            d.act(Event::SubTab(tab));
        }
    }
}
