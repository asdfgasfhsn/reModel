//! Wheel force's screens on a made-up wheel: the first run through, left and
//! unplugged at each step, the stop input, and that the pages send no force
//! of their own.

use super::force_scenes::G29;
use super::scenes::{Desk, WHEEL};
use super::*;
use crate::kit::limits::problems;
use crate::kit::Value;
use crate::wheel_force::{Cause, Push, Saved, Stage, Stop};
use romset::bindings::joy::Element;
use romset::bindings::Capture as Pressed;
use winit::keyboard::KeyCode;

const B: fn(u16) -> Element = |n| Element::button(0x120 + n);

fn desk() -> Desk {
    let mut d = Desk::new("indy500");
    d.force_wheel(G29, "Logitech G29");
    d
}

fn saved(d: &Desk) -> Saved {
    d.rig.j.wheel_saved(d.force.here().unwrap().key)
}

fn stage(d: &Desk) -> Stage {
    d.force.run().expect("a run").stage.clone()
}

fn words(d: &Desk) -> String {
    let of = |o: &Outcome| if let Outcome::Toast(t) = o { format!("{} {}\n", t.word, t.text) } else { String::new() };
    d.said.iter().map(of).collect()
}

fn rows(d: &mut Desk) -> Vec<Row> {
    let Layout::Page(p) = d.screen().layout else { panic!("no page") };
    let entries = p.groups.into_iter().flat_map(|g| g.entries);
    entries.filter_map(|e| if let Entry::Row(r) = e { Some(r) } else { None }).collect()
}

/// Off, untested, no run, and nothing more is sent.
fn left_off(d: &mut Desk, at: &str) {
    assert!(d.force.run().is_none(), "{at}");
    let s = saved(d);
    assert!(!s.on && !s.tested, "{at}: {s:?}");
    d.device.forget();
    d.force_run(8000);
    assert!(!d.device.pushed(), "{at}: a force after the run ended");
}

/// Every step, and the states between, each reached from the start.
const STEPS: [&str; 7] = ["before", "warning", "pushing", "asking", "stop", "strength", "trying"];

fn reach(at: &str) -> Desk {
    let mut d = desk();
    match at {
        "stop" => d.reach_stop_step(),
        "strength" => d.reach_strength_step(),
        "trying" => {
            d.reach_strength_step();
            d.act(Event::Button(0));
            d.force_run(3100);
        }
        _ => {
            d.start_test();
            if at != "before" {
                d.act(Event::Button(0));
                d.force_run(if at == "warning" { 500 } else { 3100 });
            }
            if at == "asking" {
                d.force_run(1300);
            }
        }
    }
    d
}

#[test]
fn the_wheel_alone_answers_every_step_but_the_last_button() {
    let mut d = desk();
    d.start_test();
    d.wheel_button(0);
    assert_eq!(stage(&d), Stage::Direction);
    d.force_run(3100);
    assert!(d.device.level() > 0, "pushed left");
    d.force_run(1300);
    // A button pushes again, without an answer.
    d.wheel_button(0);
    assert!(matches!(d.force.run().unwrap().push, Push::Warning(_)));
    d.after_push();
    d.turn_and_hold(false);
    d.after_push();
    d.turn_and_hold(true);
    assert_eq!(stage(&d), Stage::StopKey);
    d.force_run(3100);
    d.force_run(400);
    assert!(d.device.level() > 0, "the steady push");
    d.wheel_button(7);
    assert_eq!(stage(&d), Stage::Strength);
    d.force_run(400);
    assert_eq!(d.device.level(), 0, "let go once chosen");
    assert_eq!(saved(&d).stop, Stop::Button(B(7)));
    assert!(!saved(&d).on && !saved(&d).tested);
    // Another button tries it; the stop button stops the try.
    d.wheel_button(2);
    d.force_run(3100);
    assert!(d.device.level() > 0);
    d.wheel_button(7);
    d.force_run(200);
    assert_eq!((d.device.level(), d.force.run().unwrap().push), (0, Push::None));
    // (The last button is the screen's.)
    d.act(Event::Button(1));
    let s = saved(&d);
    assert!(s.on && s.tested && !s.invert && d.force.run().is_none(), "{s:?}");
    assert!(words(&d).contains("Wheel force on for Logitech G29, at 30%. Button 295 stops it."), "{}", words(&d));
    assert!(d.said.contains(&Outcome::SaveDevices));
}

#[test]
fn a_reversed_wheel_is_put_right_at_the_stop_step_and_the_try() {
    let mut d = desk();
    d.start_test();
    d.act(Event::Button(0));
    d.after_push();
    assert!(d.force.asks_side());
    d.act(Event::Button(1));
    d.after_push();
    d.act(Event::Button(0));
    assert_eq!(stage(&d), Stage::StopKey);
    d.force_run(3100);
    d.force_run(400);
    assert!(d.device.level() < 0, "left, on a reversed wheel: {}", d.device.level());
    d.press(None, Pressed::Key("KeyK".into()));
    assert_eq!(saved(&d).stop, Stop::Key(KeyCode::KeyK));
}

#[test]
fn nothing_felt_and_answers_that_disagree() {
    let mut d = desk();
    d.start_test();
    d.act(Event::Button(0));
    d.after_push();
    d.act(Event::Activate("wheel-nothing".into()));
    assert_eq!(d.force.run().unwrap().test().level(), 0.15);
    d.after_push();
    d.act(Event::Activate("wheel-nothing".into()));
    d.after_push();
    d.act(Event::Activate("wheel-nothing".into()));
    assert!(matches!(stage(&d), Stage::Failed(w) if w.contains("did not move")));
    // Start again, and both pushes the same way.
    d.act(Event::Button(0));
    assert_eq!(stage(&d), Stage::Before);
    d.act(Event::Button(0));
    d.after_push();
    d.act(Event::Button(0));
    d.after_push();
    d.act(Event::Button(0));
    assert!(matches!(stage(&d), Stage::Failed(w) if w.contains("same way")));
    d.act(Event::Button(1));
    left_off(&mut d, "failed");
}

#[test]
fn leaving_at_any_step_leaves_it_off_and_untested() {
    for at in STEPS {
        let mut d = reach(at);
        assert_eq!(d.act(Event::Back), [Outcome::Focus("wheel-force".into())], "{at}");
        left_off(&mut d, at);
        // The menu closed over it.
        let mut d = reach(at);
        d.force.end_run();
        left_off(&mut d, at);
        // F10, or the stop key.
        let mut d = reach(at);
        d.force.stop_pressed();
        d.run(20);
        assert!(words(&d).contains("wheel force is left off"), "{at}");
        left_off(&mut d, at);
    }
}

#[test]
fn unplugging_at_any_step_ends_it() {
    for at in STEPS {
        let mut d = reach(at);
        d.rig.unplug(WHEEL);
        d.force_run(50);
        assert!(words(&d).contains("the wheel was unplugged"), "{at}: {}", words(&d));
        left_off(&mut d, at);
        assert!(rows(&mut d).iter().any(|r| r.id == "wheel-status"), "{at}: the page stays");
    }
}

#[test]
fn a_push_stops_without_the_focus_or_the_screen() {
    for at in ["pushing", "stop"] {
        let mut d = reach(at);
        if at == "pushing" {
            d.force_run(200);
        }
        d.force.focus(false);
        d.force_run(100);
        assert_eq!(d.device.level(), 0, "{at}: out of focus");
    }
    // A screen that stops asking: the steady push ends by itself.
    let d = reach("stop");
    assert!(d.device.level() != 0);
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!(d.device.level(), 0);
}

#[test]
fn the_steady_push_ends_after_half_a_minute() {
    let mut d = reach("stop");
    d.force_run(31_000);
    assert_eq!((d.device.level(), d.force.run().unwrap().push), (0, Push::Rested));
    d.act(Event::Button(1));
    d.force_run(3100);
    d.force_run(400);
    assert!(d.device.level() != 0);
}

#[test]
fn a_stop_input_the_game_uses_is_asked_about() {
    let mut d = reach("stop");
    d.bind_button(3);
    d.wheel_button(3);
    let screen = d.screen();
    let Some(Over::Question(q)) = screen.over else { panic!("no question") };
    assert!(q.sentence.starts_with("Button 291 is "), "{}", q.sentence);
    d.force_run(100);
    assert_eq!((d.device.level(), saved(&d).stop), (0, Stop::F10), "not taken silently");
    d.act(Event::Button(0));
    d.force_run(3100);
    d.force_run(400);
    assert!(d.device.level() != 0, "pushes again");
    d.wheel_button(3);
    d.act(Event::Button(1));
    assert_eq!((stage(&d), saved(&d).stop), (Stage::Strength, Stop::Button(B(3))));

    let mut d = reach("stop");
    d.press(None, Pressed::Key("F5".into()));
    assert!(words(&d).contains("reModel uses that key already"));
    assert_eq!(stage(&d), Stage::StopKey);
    d.press(None, Pressed::Key("KeyA".into()));
    assert!(matches!(d.screen().over, Some(Over::Question(_))));
    d.act(Event::Button(1));
    assert_eq!(saved(&d).stop, Stop::Key(KeyCode::KeyA));
    // F10 itself is a fine answer.
    let mut d = reach("stop");
    d.press(None, Pressed::Key("F10".into()));
    assert_eq!((stage(&d), saved(&d).stop), (Stage::Strength, Stop::F10));
}

#[test]
fn the_stop_row_takes_a_key_or_a_wheel_button() {
    let mut d = desk();
    d.open_force();
    d.act(Event::Listen("wheel-stop".into()));
    assert!(d.page.listens() && d.page.listens_to_keys());
    d.wheel_button(5);
    assert_eq!(saved(&d).stop, Stop::Button(B(5)));
    d.run(20);
    assert!(!d.page.listens());
    d.act(Event::Listen("wheel-stop".into()));
    d.press(None, Pressed::Key("KeyP".into()));
    assert_eq!(saved(&d).stop, Stop::Key(KeyCode::KeyP));
    d.run(20);
    d.act(Event::Remove("wheel-stop".into()));
    assert_eq!(saved(&d).stop, Stop::F10);
    d.force_run(100);
    assert!(!d.device.pushed());
}

#[test]
fn the_pages_send_no_force_of_their_own() {
    let mut d = desk();
    d.open_force();
    let mut s = Saved { tested: true, ..saved(&d) };
    s.on = false;
    d.rig.j.set_wheel(d.force.here().unwrap().key, s).unwrap();
    d.run(20);
    d.device.forget();
    d.act(Event::Set("wheel-force".into(), Value::Index(1)));
    assert!(saved(&d).on && d.force.run().is_none(), "tested: it is just turned on");
    d.act(Event::Set("wheel-strength".into(), Value::Number(60.0)));
    d.act(Event::Set("wheel-strength".into(), Value::Number(200.0)));
    d.act(Event::Set("wheel-centring".into(), Value::Number(50.0)));
    assert_eq!((saved(&d).strength, saved(&d).centring), (Some(60), Some(50)));
    d.force_run(5000);
    d.act(Event::Set("wheel-force".into(), Value::Index(0)));
    assert!(!saved(&d).on);
    d.force_run(200);
    assert!(!d.device.pushed());
    assert_eq!(problems(&[d.screen()], &[]), Vec::<String>::new());
}

#[test]
fn testing_again_turns_it_off_until_it_passes() {
    let mut d = reach("strength");
    d.act(Event::Button(1));
    d.open_force();
    d.act(Event::Activate("wheel-test".into()));
    assert_eq!(stage(&d), Stage::Before);
    assert!(!saved(&d).on && !saved(&d).tested);
}

#[test]
fn a_stopped_force_says_so_and_a_lost_wheel_keeps_its_settings() {
    let mut d = reach("strength");
    d.act(Event::Button(1));
    d.open_force();
    let status = |d: &mut Desk| {
        let r = rows(d).into_iter().find(|r| r.id == "wheel-status").unwrap();
        let Control::Info { value } = r.control else { panic!() };
        value
    };
    assert_eq!(status(&mut d), "On · paused with the game");
    d.force.stop_key();
    assert_eq!(status(&mut d), "Stopped with Button 295");
    d.force.set_stopped(Some(Cause::Error), crate::wheel_force::State::Off);
    assert_eq!(status(&mut d), "Off until reModel is restarted");
    d.force.set_stopped(None, crate::wheel_force::State::Off);
    d.force.set_reported(Some("reModel is not allowed to write to the wheel".into()), false);
    assert_eq!(status(&mut d), "Not opened");
    let why = rows(&mut d).into_iter().find(|r| r.id == "wheel-status").unwrap().help;
    assert!(why.contains("not allowed to write"), "{why}");
    d.force.set_reported(None, true);
    assert_eq!(status(&mut d), "Reduced: the wheel was swinging");
    d.rig.unplug(WHEEL);
    d.force_run(50);
    assert_eq!(status(&mut d), "Wheel not connected");
    assert!(saved(&d).on && saved(&d).tested);
}

#[test]
fn every_screen_keeps_the_kits_limits() {
    let screens: Vec<Screen> = super::force_scenes::scenes().into_iter().map(|s| s.screen).collect();
    assert!(screens.len() >= 16);
    assert_eq!(problems(&screens, &[]), Vec::<String>::new());
}
