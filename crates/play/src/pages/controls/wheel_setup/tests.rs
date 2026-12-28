//! A wheel we know, one that poses as a gamepad, and one on no list.

use super::super::scenes::{Desk, WHEEL};
use super::super::{devices, DEVICES, PAD};
use super::RANGE_ROW;
use crate::joy::{Class, How, RoleRef, Scope, Setup as State, Target, Token};
use crate::kit::spec::{DeviceState, Entry, Layout, Page, StepBack, Steps};
use crate::kit::Event;
use crate::pages::Outcome;
use romset::bindings::joy::{Element, JoyToken, Part};
use romset::controls::RoleKind;

const A: fn(u16) -> Element = Element::axis;
const B: fn(u16) -> Element = |n| Element::button(0x120 + n);
const G29: (u16, u16) = (0x046d, 0xc24f);
const G920: (u16, u16) = (0x046d, 0xc262);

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
fn ids(p: &Page) -> Vec<String> {
    let rows = p.groups.iter().flat_map(|g| &g.entries);
    rows.filter_map(|e| if let Entry::Row(r) = e { Some(r.id.clone()) } else { None }).collect()
}
/// The devices' names and states.
fn cards(d: &mut Desk) -> Vec<(String, DeviceState)> {
    let p = page(d);
    let list = p.groups.iter().flat_map(|g| &g.entries);
    let list = list.filter_map(|e| if let Entry::Device(d) = e { Some(d.info.clone()) } else { None });
    list.chain(p.devices).map(|i| (i.name, i.state)).collect()
}
/// What the wheel's axes are when nobody touches it, heard.
fn rest(d: &mut Desk) {
    for (n, v) in [(0, 0.0), (1, -1.0), (2, 1.0)] {
        d.rig.set(WHEEL, A(n), v);
    }
}

#[test]
fn play_now_is_the_ends_and_the_pedals_and_leaves_the_rest_to_later() {
    let mut d = Desk::new("daytona");
    let key = d.rig.plug_usb(WHEEL, G29, "G29", &[(A(0), 0.0), (A(1), -1.0), (A(2), 1.0), (B(0), 0.0)]);
    rest(&mut d);
    d.card(key, 0);
    let p = page(&mut d);
    assert_eq!(ids(&p), ["play-now", "set-up-fully", "something-else"]);
    assert_eq!(p.devices[0].name, "Logitech G29");
    d.act(Event::Activate("play-now".into()));
    let s = steps(&mut d);
    assert_eq!(s.steps, ["Straight", "Both ends", "Pedals"]);
    assert_eq!(s.back, StepBack::Leave);
    d.ends();
    d.gas();
    d.brake();
    let s = steps(&mut d);
    assert_eq!(s.buttons, ["Done", "Change something", "Set up fully"]);
    // Said only where this wheel can have force: its range first, then the test.
    let says = |d: &mut Desk| steps(d).lead.contains("Wheel force stays off until the turning range is measured");
    assert_eq!(says(&mut d), crate::wheel_force::supported());
    d.rig.j.set_wheel(key, crate::wheel_force::Saved { on: true, tested: true, ..Default::default() }).unwrap();
    assert_eq!(says(&mut d), crate::wheel_force::supported(), "a passed test alone is not enough");
    assert_eq!(steps(&mut d).lead.contains("Its test is kept"), crate::wheel_force::supported());
    // Straight on to the rest of it, if wanted.
    d.choose("Set up fully");
    assert_eq!(steps(&mut d).steps[2], "Range");
    d.act(Event::Back);
    assert!(matches!(cards(&mut d)[0].1, DeviceState::Ready(_)), "what was set is still set");
}

/// From the settings, and so from the pause menu: the one step alone.
#[test]
fn the_range_is_measured_again_by_itself() {
    let mut d = Desk::new("daytona");
    d.set_up();
    assert!(matches!(&cards(&mut d)[0].1, DeviceState::Ready(t) if t.contains("900")));
    d.act(Event::Activate("tuning".into()));
    let p = page(&mut d);
    let row = p.groups.iter().flat_map(|g| &g.entries).find_map(|e| match e {
        Entry::Row(r) if r.id == RANGE_ROW => Some((r.name.clone(), r.help.clone())),
        _ => None,
    });
    let (name, help) = row.expect("on the wheel's page");
    assert!(name == "Feels wrong? Measure again" && help.contains("the wheel turns on"), "{name}: {help}");
    d.act(Event::Activate(RANGE_ROW.into()));
    assert_eq!(steps(&mut d).steps, ["Range"]);
    // Now it is set to 270.
    d.go(WHEEL, 0, 0.0, -2.0 / 3.0);
    d.run(400);
    d.choose("Next");
    let s = steps(&mut d);
    assert!(s.prompt.starts_with("Try it") && s.buttons.last().unwrap() == "Measure again", "{s:?}");
    assert!(format!("{s:?}").contains("270°, measured"));
    d.choose("Done");
    assert_eq!(d.rig.j.devices(None)[0].rotation, Some(270));
}

/// Of two wheels that steer, the one that is there is measured, not the
/// first one bound.
#[test]
fn the_connected_wheel_is_the_one_measured_again() {
    let mut d = Desk::new("daytona");
    d.set_up();
    let old = d.rig.j.devices(None)[0].key;
    d.rig.unplug(WHEEL);
    let key = d.force_wheel((0x046d, 0xc299), "Logitech G25");
    for (device, add) in [(old, false), (key, true)] {
        let at = Target { role: RoleRef::Role(RoleKind::Steer), scope: Scope::Kind };
        let token = Token::Joy(JoyToken { device, element: A(0), part: Part::Whole });
        d.rig.j.bind(&at, token, How { add, ..Default::default() }, &mut d.rig.b).unwrap();
    }
    d.rig.j.set_rotation(key, None).unwrap();
    d.act(Event::Activate("tuning".into()));
    d.act(Event::Activate(RANGE_ROW.into()));
    d.go(WHEEL, 0, 0.0, -0.2);
    d.run(400);
    d.choose("Next");
    d.choose("Use the middle 270");
    d.choose("Done");
    assert_eq!(d.rig.j.range_of(key), Some((900, crate::joy::range::From::Measured)));
}

/// "Use the middle 270" is just that, wherever full lock was set before.
#[test]
fn the_middle_270_sets_full_lock_there() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.settings.wheel.lock = 540;
    d.begin_set_up(key);
    d.ends();
    d.quarter();
    assert_eq!(d.settings.wheel.lock, 270);
}

#[test]
fn a_pedal_that_reads_pressed_at_rest_is_not_tried() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.turn();
    // The foot stays on the gas, and Next is pressed twice all the same.
    d.go(WHEEL, 1, -1.0, 1.0);
    d.choose("Next");
    assert!(steps(&mut d).warn && steps(&mut d).lead.contains("Let go"));
    d.choose("Next");
    d.brake();
    while d.choose("Skip this") {}
    d.go(WHEEL, 1, 1.0, -1.0);
    d.run(50);
    let s = steps(&mut d);
    assert!(s.note.contains("Gas reads pressed"), "{}", s.note);
}

#[test]
fn back_is_the_step_before_and_at_the_first_out() {
    let mut d = Desk::new("daytona");
    let key = d.wheel();
    d.begin_set_up(key);
    d.turn();
    d.gas();
    assert!(steps(&mut d).prompt.contains("brake"));
    d.act(Event::PreviousStep);
    d.run(20);
    let s = steps(&mut d);
    assert!(s.prompt.contains("gas") && s.back == StepBack::PreviousStep, "{}", s.prompt);
    let mut n = 0;
    while steps(&mut d).back == StepBack::PreviousStep {
        d.act(Event::PreviousStep);
        d.run(20);
        n += 1;
        assert!(n < 9);
    }
    assert_eq!(steps(&mut d).at, 0);
    d.act(Event::Back);
    page(&mut d);
}

#[test]
fn a_wheel_that_poses_as_a_gamepad_is_offered_and_may_stay_one() {
    let mut d = Desk::new("daytona");
    let key = d.rig.pad(WHEEL, G920, "Xbox controller");
    d.act(Event::SubTab(DEVICES));
    assert_eq!(cards(&mut d), [("Logitech G920".to_string(), DeviceState::NotSetUp)]);
    // Begun and left: a gamepad.
    d.card(key, 0);
    d.act(Event::Activate("play-now".into()));
    assert!(d.rig.j.is_named(WHEEL));
    d.act(Event::Back);
    assert!(!d.rig.j.is_named(WHEEL));
    // Ignored: a gamepad, and not spoken of again.
    assert_eq!(d.card_out(key, 1).last(), Some(&Outcome::Focus("every-device".into())));
    assert!(cards(&mut d).is_empty());
    let info = &d.rig.j.devices(None)[0];
    assert!(info.class == Class::Pad && !info.poses && info.setup != State::Ignored);
}

#[test]
fn any_device_can_be_said_to_be_a_wheel() {
    let mut d = Desk::new("daytona");
    // A gamepad on no list, which is a wheel all the same.
    let key = d.rig.pad(WHEEL, (0x1209, 0x0077), "Xbox controller");
    assert!(cards(&mut d).is_empty());
    d.act(Event::SubTab(PAD));
    d.act(Event::Activate(devices::EVERY.into()));
    let row = format!("any-{}", devices::id(key));
    assert_eq!(ids(&page(&mut d)), [row.as_str(), "not-listed"]);
    d.act(Event::Activate(row));
    assert_eq!(page(&mut d).sub_page.as_deref(), Some("What is it?"));
    d.act(Event::Activate("is-wheel".into()));
    rest(&mut d);
    d.turn();
    d.act(Event::Back);
    assert!(d.rig.j.is_named(WHEEL), "it steers now");
}

/// A pedal set, a shifter and a handbrake on no list are set up all the same.
#[test]
fn pedals_a_shifter_and_a_handbrake_on_no_list_can_be_set_up() {
    let mut d = Desk::new("daytona");
    let has: [(&str, Vec<(Element, f32)>); 3] = [
        ("is-pedals", vec![(A(1), -1.0), (A(2), 1.0)]),
        ("is-shifter", (0..6).map(|n| (B(n), 0.0)).collect()),
        ("is-handbrake", vec![(A(0), -1.0)]),
    ];
    for (n, (is, has)) in has.into_iter().enumerate() {
        let (id, usb) = (WHEEL + n, (0x1209, 0x0070 + n as u16));
        assert!(crate::joy::wheels::known(Some(usb)).is_none());
        let key = d.rig.plug_usb(id, usb, "USB device", &has);
        assert!(d.rig.j.notice(None).is_none(), "{is}: not spoken of first");
        d.act(Event::SubTab(DEVICES));
        d.act(Event::Activate(devices::EVERY.into()));
        let row = format!("any-{}", devices::id(key));
        assert!(ids(&page(&mut d)).contains(&row), "{is}");
        d.act(Event::Activate(row));
        let out = d.act(Event::Activate(is.into()));
        let focus = out.iter().find_map(|o| if let Outcome::Focus(f) = o { Some(f.as_str()) } else { None });
        match is {
            "is-pedals" => {
                d.gas();
                d.brake();
                d.choose("Done");
            }
            "is-shifter" => assert_eq!(focus, Some("device.gear1")),
            _ => assert!(focus.is_some_and(|f| f.starts_with("device.")), "a row to put it on: {out:?}"),
        }
        assert!(d.rig.j.is_named(id) && !d.rig.j.busy(), "{is}");
    }
    let bound = |d: &mut Desk, id: &str| {
        let p = page(d);
        let row = p.groups.iter().flat_map(|g| &g.entries).find_map(|e| match e {
            Entry::Row(r) if r.id == id => Some(format!("{:?}", r.control)),
            _ => None,
        });
        row.unwrap()
    };
    for (row, axis) in [("device.gas.axis", "Axis 1 · USB device"), ("device.brake.axis", "Axis 2 · USB device")] {
        let now = bound(&mut d, row);
        assert!(now.contains(axis), "{row}: {now}");
    }
}

#[test]
fn a_wheel_that_is_still_waking_has_no_card() {
    let mut d = Desk::new("daytona");
    d.rig.plug_usb(WHEEL, (0x046d, 0xc294), "Driving Force", &[(A(0), 0.0)]);
    d.act(Event::SubTab(DEVICES));
    assert!(cards(&mut d).is_empty());
    d.run(5_100);
    d.rig.j.tick(d.rig.now);
    assert_eq!(cards(&mut d).len(), 1);
}

/// Every step's words, and those of the check at the end, are whole and need
/// no scrolling at any size of the kit's (in the smallest window the prompt): a wheel of four axes that can have force too.
#[test]
fn every_step_is_whole_at_every_size() {
    use super::super::force_tests::{draw_screen, SIZES};
    let mut screens: Vec<(String, crate::kit::Screen)> = super::super::scenes::scenes()
        .into_iter()
        .filter(|s| s.name.contains("setup-"))
        .map(|s| (s.name.to_string(), s.screen))
        .collect();
    assert!(screens.len() >= 9, "{}", screens.len());
    for quick in [false, true] {
        for tested in [false, true] {
            let mut d = Desk::new("indy500");
            let axes = [(A(0), 0.0), (A(1), -1.0), (A(2), 1.0), (A(3), 1.0), (B(0), 0.0)];
            let key = d.rig.plug_usb(WHEEL, G29, "G29", &axes);
            axes.into_iter().for_each(|(e, v)| d.rig.set(WHEEL, e, v));
            d.card(key, 0);
            d.act(Event::Activate(if quick { "play-now" } else { "set-up-fully" }.into()));
            d.ends();
            if !quick {
                d.quarter();
            }
            d.gas();
            d.brake();
            while d.choose("Skip this") {}
            let saved = crate::wheel_force::Saved { on: tested, tested, ..Default::default() };
            d.rig.j.set_wheel(key, saved).unwrap();
            assert!(steps(&mut d).prompt.starts_with("Try it"));
            screens.push((format!("G29, quick {quick}, tested {tested}"), d.screen()));
            // A pedal that reads pressed: what to choose is a button there is.
            d.go(WHEEL, 1, -1.0, 1.0);
            let s = steps(&mut d);
            let choose = s.note.split("choose ").nth(1).unwrap().trim_end_matches('.');
            assert!(s.note.contains("reads pressed") && s.buttons.iter().any(|b| b == choose), "{}", s.note);
            screens.push((format!("G29, quick {quick}, tested {tested}, gas held"), d.screen()));
        }
    }
    // The longest: nothing but the wheel, all else skipped.
    let mut d = Desk::new("daytona");
    let axes = [(A(0), 0.0), (A(1), -1.0), (A(2), 1.0), (A(3), 1.0), (B(0), 0.0)];
    let key = d.rig.plug_usb(WHEEL, G29, "G29", &axes);
    axes.into_iter().for_each(|(e, v)| d.rig.set(WHEEL, e, v));
    d.card(key, 0);
    d.act(Event::Activate("set-up-fully".into()));
    d.ends();
    while d.choose("Skip this") {}
    assert!(steps(&mut d).lead.contains("Not set: Gas, Brake and buttons."), "{}", steps(&mut d).lead);
    screens.push(("G29, all skipped".into(), d.screen()));
    let mut wrong = Vec::new();
    for (name, screen) in &screens {
        let Layout::Steps(s) = &screen.layout else { continue };
        for size in SIZES.into_iter().chain([(854.0, 480.0)]) {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut kit = crate::kit::Kit::default();
            draw_screen(screen, &ctx, &mut kit, size);
            let scale = crate::theme::scale_for(size.1);
            let (head, foot) = (60.0 * scale, size.1 - 48.0 * scale);
            wrong.extend(kit.cut_short().into_iter().map(|t| format!("{name} {size:?}: cut {t}")));
            let first = |t: &str| t.split_whitespace().take(3).collect::<Vec<_>>().join(" ");
            // (In the smallest window the buttons and the line under them are
            // below: the page scrolls to the button that has the focus.)
            let small = size.1 < 720.0;
            let note = (!small).then_some(&s.note);
            for text in [&s.prompt, &s.lead].into_iter().chain(note).filter(|t| !t.is_empty()) {
                match kit.drawn(&first(text)) {
                    Some((ink, false)) if ink.top() >= head && ink.bottom() <= foot => {}
                    seen => wrong.push(format!("{name} {size:?}: {:?} {seen:?}", first(text))),
                }
            }
            if small && s.buttons[0] == "Done" {
                kit.focus_button(0);
                draw_screen(screen, &ctx, &mut kit, size);
                let seen = kit.drawn("Done");
                if !seen.is_some_and(|(ink, cut)| !cut && ink.top() >= head && ink.bottom() <= foot) {
                    wrong.push(format!("{name} {size:?}: Done {seen:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
