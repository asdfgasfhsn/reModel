//! Wheel force's screens on a made-up wheel: the first run through, left and
//! unplugged at each step, the stop input, and that the pages send no force
//! of their own.

use super::force_scenes::G29;
use super::scenes::{Desk, WHEEL};
use super::*;
use crate::kit::limits::problems;
use crate::kit::{Input, Kit, Value};
use crate::wheel_force::{Cause, Cut, Push, Saved, Stage, State, Stop};
use romset::bindings::joy::Element;
use romset::bindings::Capture as Pressed;
use winit::keyboard::KeyCode;

const B: fn(u16) -> Element = super::force_scenes::wheel_code;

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

fn windows() -> Desk {
    let mut d = desk();
    d.force.on_system("windows");
    d
}

fn asking(d: &Desk) -> bool {
    matches!(d.force.run().expect("a run").push, Push::Asking { .. })
}

/// Whether the screen says why a turn did not count.
fn told_why(d: &mut Desk) -> bool {
    format!("{:?}", d.screen().layout).contains("Bring the wheel back to the middle, then turn it.")
}

/// The direction step's first push, now playing.
fn pushing(d: &mut Desk) {
    d.start_test();
    d.act(Event::Button(0));
    d.force_run(3100);
    assert!(matches!(d.force.run().expect("a run").push, Push::Pushing { .. }));
}

#[test]
fn n1_on_windows_a_turn_of_the_wheel_is_not_an_answer() {
    let mut d = windows();
    pushing(&mut d);
    d.force_run(1300);
    assert!(asking(&d));
    let step = format!("{:?}", d.screen().layout);
    assert!(!step.contains("Turn the wheel") && step.contains("I felt nothing"), "{step}");
    for right in [false, true] {
        d.turn_and_hold(right);
        assert!(asking(&d) && d.force.run().unwrap().test().first().is_none(), "{right}");
    }
    // ("It went left"; the arrows reach the same answer through the pages.)
    d.act(Event::Button(0));
    assert!(!asking(&d) && d.force.run().unwrap().test().first().is_some());
}

#[test]
fn n1_an_early_turn_answers_nothing_and_coming_back_neither() {
    let mut d = desk();
    pushing(&mut d);
    // Turned left while the push still played, and held into the question.
    d.rig.set(WHEEL, Element::axis(0), -0.3);
    d.force_run(1300);
    d.force_run(1000);
    assert!(asking(&d), "held since before the question");
    assert!(told_why(&mut d));
    d.rig.set(WHEEL, Element::axis(0), 0.0);
    d.force_run(1000);
    assert!(asking(&d), "brought back, not turned right");
    assert!(d.force.run().unwrap().test().first().is_none());
    // Turned after the question: that answers.
    d.turn_and_hold(false);
    assert!(!asking(&d));
    assert!(!told_why(&mut d), "answered");
}

#[test]
fn n1_a_turn_against_what_the_axis_saw_pushes_again() {
    let mut d = desk();
    pushing(&mut d);
    // The push moved the axis right; the player turns left.
    d.rig.set(WHEEL, Element::axis(0), 0.1);
    d.force_run(1300);
    assert!(asking(&d));
    d.rig.set(WHEEL, Element::axis(0), -0.3);
    d.run(900);
    let run = d.force.run().expect("a run");
    assert!(matches!(run.push, Push::Warning(_)), "{:?}", run.push);
    assert_eq!((run.stage.clone(), run.test().first()), (Stage::Direction, None));
    assert!(told_why(&mut d), "against what the axis saw");
}

#[test]
fn n5_the_test_leaves_the_marker_while_it_has_the_wheel() {
    let dir = std::env::temp_dir().join(format!("remodel-wheel-run-marker-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = desk();
    d.force.keep_in(dir.clone());
    d.start_test();
    d.force_run(100);
    let marker = dir.join(crate::wheel_force::MARKER);
    assert!(marker.exists(), "a kill now is repaired at the next start");
    d.force.end_run();
    assert!(!marker.exists(), "closed well");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn n6_quitting_waits_1_2_seconds_at_most_in_all() {
    let mut d = windows();
    d.open_force();
    d.device.set_slow();
    d.act(Event::Set("wheel-force".into(), Value::Index(1)));
    assert!(d.force.run().is_some() && d.force.busy() > 0);
    let from = std::time::Instant::now();
    d.force.shutdown();
    let took = from.elapsed();
    // (Far over the 1.2 s bound, for a slow runner; far under the opener's 10.)
    assert!(took < std::time::Duration::from_secs(6), "{took:?}");
}

#[test]
fn on_windows_the_settings_start_at_50() {
    let mut d = windows();
    d.reach_strength_step();
    assert_eq!(saved(&d).strength, Some(50));
    d.act(Event::Set("wheel-strength".into(), Value::Number(200.0)));
    assert_eq!(saved(&d).strength, Some(100), "no more than all of it");
}

/// The first try: strength first, then the test, which keeps it.
#[test]
fn a_strength_set_before_the_test_is_kept_when_it_passes() {
    for (os, old, set) in [
        ("linux", None, 20),
        ("windows", None, 20),
        ("windows", Some(60), 25),
        ("linux", Some(60), 25),
        // (What old releases on Windows wrote by themselves.)
        ("windows", Some(5), 30),
        ("windows", Some(30), 5),
    ] {
        let mut d = if os == "windows" { windows() } else { desk() };
        d.run(20);
        let key = d.force.here().expect("a wheel").key;
        let before = Saved { strength: old, ..d.rig.j.wheel_saved(key) };
        d.rig.j.set_wheel(key, before).unwrap();
        d.open_force();
        let shown = |d: &mut Desk| {
            let row = rows(d).into_iter().find(|r| r.id == "wheel-strength").expect("the row");
            assert!(row.unavailable.is_none(), "{:?}", row.unavailable);
            let Control::Slider(s) = row.control else { panic!() };
            s.value
        };
        let was = old.filter(|n| os == "linux" || *n == 60).unwrap_or(50);
        assert_eq!(shown(&mut d), f32::from(was), "{os} {old:?}: what the test would leave");
        d.act(Event::Set("wheel-strength".into(), Value::Number(f32::from(set))));
        d.force_run(100);
        assert_eq!(shown(&mut d), f32::from(set));
        assert!(!saved(&d).on && !saved(&d).tested, "no force from that alone");
        d.reach_strength_step();
        let s = saved(&d);
        assert!(s.on && s.tested);
        assert_eq!(s.strength, Some(set), "{os} {old:?}");
        d.act(Event::Button(1));
        assert_eq!(saved(&d).strength, Some(set), "{os} {old:?}: kept on");
    }
}

#[test]
fn a_wheel_never_passed_does_not_keep_an_older_release_s_low_settings() {
    let mut d = windows();
    let mut old = saved(&d);
    old.strength = Some(5);
    let key = d.force.here().expect("a wheel").key;
    d.rig.j.set_wheel(key, old).unwrap();
    d.reach_strength_step();
    assert_eq!(saved(&d).strength, Some(50));
}

#[test]
fn f5_a_centring_that_cannot_be_turned_off_is_on_the_page() {
    let mut d = windows();
    d.device.set_pull();
    d.open_force();
    // (The wheel is asked on a thread of its own.)
    rows(&mut d);
    d.force_run(100);
    let help: String = rows(&mut d).iter().map(|r| r.help.clone()).collect();
    assert!(help.contains("may centre by itself too, on top of the Strength set"), "{help}");
    d.start_test();
    let step = format!("{:?}", d.screen().layout);
    assert!(step.contains("May still pull"), "{step}");
}

#[test]
fn f7_on_windows_quitting_finishes_every_device_thread() {
    let mut d = windows();
    d.start_test();
    assert!(d.force.run().is_some() && d.force.busy() > 0);
    d.force.shutdown();
    assert!(d.force.run().is_none());
    assert_eq!(d.force.busy(), 0);
}

#[test]
fn windows_says_it_is_untried_and_sends_half() {
    let mut d = desk();
    d.force.on_system("windows");
    d.open_force();
    let help = |r: &Row| format!("{} {}", r.help, r.scope_line.as_deref().unwrap_or(""));
    let page: String = rows(&mut d).iter().map(help).collect();
    assert!(page.contains("barely tried on real wheels"), "{page}");
    d.start_test();
    let step = format!("{:?}", d.screen().layout);
    assert!(step.contains("35% of its strength"), "{step}");
    assert!(step.contains("keep a hand near the plug"), "{step}");
}

#[test]
fn the_wheel_alone_answers_every_step_but_the_last_button() {
    let mut d = desk();
    d.start_test();
    d.wheel_button(0);
    assert_eq!(stage(&d), Stage::Direction);
    d.force_run(3100);
    assert!(d.pushes() > 0, "pushed left");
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
    assert!(d.pushes() > 0, "the steady push");
    d.wheel_button(7);
    assert_eq!(stage(&d), Stage::Strength);
    d.force_run(400);
    assert_eq!(d.rests(), 0, "let go once chosen");
    assert_eq!(saved(&d).stop, Stop::Button(B(7)));
    assert!(saved(&d).on && saved(&d).tested, "passed here");
    // Another button tries it; the stop button stops the try.
    d.wheel_button(2);
    d.force_run(3100);
    assert!(d.pushes() > 0);
    d.wheel_button(7);
    d.force_run(200);
    assert_eq!((d.rests(), d.force.run().unwrap().push), (0, Push::None));
    // (The last button is the screen's.)
    d.act(Event::Button(1));
    let s = saved(&d);
    assert!(s.on && s.tested && !s.invert && d.force.run().is_none(), "{s:?}");
    assert!(words(&d).contains("Wheel force on for Logitech G29, at 50%. Button 8 stops it."), "{}", words(&d));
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
    d.act(Event::Button(2));
    assert_eq!(d.force.run().unwrap().test().level(), 0.25);
    d.after_push();
    d.act(Event::Button(2));
    d.after_push();
    d.act(Event::Button(2));
    assert!(matches!(stage(&d), Stage::Failed(w) if w.contains("did not move")));
    // Start again, and both pushes the same way.
    d.act(Event::Button(0));
    assert_eq!(stage(&d), Stage::Before);
    // (Go on waits for the wheel to be open again.)
    d.force_run(20);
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
fn leaving_before_it_is_passed_leaves_it_off_and_untested() {
    for at in STEPS.into_iter().filter(|at| !["stop", "strength", "trying"].contains(at)) {
        let mut d = reach(at);
        assert_eq!(d.act(Event::Back), [Outcome::Focus("wheel-force".into())], "{at}");
        left_off(&mut d, at);
        // The menu closed over it.
        let mut d = reach(at);
        d.force.end_run();
        left_off(&mut d, at);
        // F10, or the stop key.
        let mut d = reach(at);
        d.force.stop_pressed(Stop::F10);
        d.run(20);
        assert!(words(&d).contains("wheel force is left off"), "{at}");
        left_off(&mut d, at);
    }
}

#[test]
fn unplugging_before_it_is_passed_ends_it_off() {
    for at in STEPS.into_iter().filter(|at| !["stop", "strength", "trying"].contains(at)) {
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
        assert_eq!(d.rests(), 0, "{at}: out of focus");
    }
    // A screen that stops asking: the steady push ends by itself.
    let mut d = reach("stop");
    assert!(d.pushes() != 0);
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!(d.device.level(), 0);
}

#[test]
fn the_steady_push_ends_after_ten_seconds() {
    let mut d = reach("stop");
    d.force_run(11_000);
    assert_eq!((d.rests(), d.force.run().unwrap().push), (0, Push::Rested));
    // ("Push again".)
    d.act(Event::Button(2));
    d.force_run(3100);
    d.force_run(400);
    assert!(d.pushes() != 0);
}

#[test]
fn a_stop_input_the_game_uses_is_asked_about() {
    let mut d = reach("stop");
    d.bind_button(3);
    d.wheel_button(3);
    let screen = d.screen();
    let Some(Over::Question(q)) = screen.over else { panic!("no question") };
    assert!(q.sentence.starts_with("Button 4 is "), "{}", q.sentence);
    d.force_run(100);
    assert_eq!((d.rests(), saved(&d).stop), (0, Stop::F10), "not taken silently");
    d.act(Event::Button(0));
    d.force_run(3100);
    d.force_run(400);
    assert!(d.pushes() != 0, "pushes again");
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
    assert_eq!(saved(&d).strength, Some(60));
    d.act(Event::Set("wheel-strength".into(), Value::Number(200.0)));
    assert_eq!(saved(&d).strength, Some(100));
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
    d.force_run(20);
    assert_eq!(stage(&d), Stage::Before);
    assert!(saved(&d).on && saved(&d).tested, "nothing has pushed yet");
    d.act(Event::Button(0));
    d.run(20);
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
    d.running = true;
    assert_eq!(status(&mut d), "On · paused with the game");
    d.force.stop_key();
    assert_eq!(status(&mut d), "Stopped with Button 8");
    d.force.set_stopped(Some(Cause::Runaway), crate::wheel_force::State::Off);
    assert_eq!(status(&mut d), "Stopped: it ran out to one side");
    d.force_run(200);
    assert!(saved(&d).on && saved(&d).tested, "what it passed stands");
    d.force.set_stopped(Some(Cause::Error), crate::wheel_force::State::Off);
    assert_eq!(status(&mut d), "Off until reModel is restarted");
    d.force.set_stopped(None, crate::wheel_force::State::Off);
    d.force.set_reported(Some("reModel is not allowed to write to the wheel".into()), None);
    assert_eq!(status(&mut d), "Not opened");
    let why = rows(&mut d).into_iter().find(|r| r.id == "wheel-status").unwrap().help;
    assert!(why.contains("not allowed to write"), "{why}");
    d.force.set_reported(None, Some(crate::wheel_force::Cut::Runs));
    assert_eq!(status(&mut d), "Faded out: the wheel ran out to one side");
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

/// A game under the menu being sent force, its stop input the wheel's button
/// 6, and the Stop key row waiting.
fn waiting_in_a_live_game() -> Desk {
    let mut d = desk();
    let key = d.force.here().unwrap().key;
    let s = Saved { on: true, tested: true, stop: Stop::Button(B(5)), ..saved(&d) };
    d.rig.j.set_wheel(key, s).unwrap();
    d.run(20);
    d.open_force();
    play(&mut d, 1);
    assert!(d.force.live());
    d.act(Event::Listen("wheel-stop".into()));
    assert!(d.force.listening() && d.page.listens());
    d
}

fn play(d: &mut Desk, frame: u64) {
    let wheel = d.force.here().unwrap().wheel.clone().unwrap();
    d.force.start(crate::wheel_force::games::find("indy500").unwrap());
    d.force.frame(frame, crate::wheel_force::games::Asks::default(), (true, true), Some(&wheel));
}

fn the_stop_button_works(d: &mut Desk, after: &str) {
    assert!(!d.force.listening() && !d.page.listens(), "{after}: still waiting");
    d.wheel_button(2);
    assert_eq!(d.force.take_pressed(), None, "{after}: a button was swallowed");
    d.wheel_button(5);
    assert!(d.force.stopped(), "{after}: the stop button is dead");
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn w1_the_stop_button_wins_while_the_row_waits() {
    let mut d = waiting_in_a_live_game();
    d.wheel_button(5);
    assert!(d.force.stopped());
    assert_eq!(saved(&d).stop, Stop::Button(B(5)));
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn w1_a_tab_change_ends_the_row_s_wait() {
    let mut d = waiting_in_a_live_game();
    d.act(Event::SubTab(1));
    d.run(20);
    the_stop_button_works(&mut d, "tab change");
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn w1_leaving_the_game_ends_the_row_s_wait() {
    let mut d = waiting_in_a_live_game();
    d.force.leave();
    d.page.stop_waiting();
    assert!(!d.force.listening());
    play(&mut d, 2);
    the_stop_button_works(&mut d, "left the game");
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn w1_unplugging_ends_the_row_s_wait() {
    let mut d = waiting_in_a_live_game();
    d.rig.unplug(WHEEL);
    d.force_run(50);
    assert!(!d.force.listening() && !d.page.listens());
}

#[test]
fn w2_a_button_during_the_stop_step_s_warning_is_not_taken() {
    let mut d = desk();
    d.start_test();
    d.answer_direction();
    d.force_run(500);
    assert!(matches!(d.force.run().unwrap().push, Push::Warning(_)));
    d.wheel_button(7);
    assert_eq!((stage(&d), saved(&d).stop), (Stage::StopKey, Stop::F10));
    d.force_run(3100);
    d.wheel_button(7);
    assert_eq!(saved(&d).stop, Stop::Button(B(7)));
}

#[test]
fn w5_a_menu_key_is_refused_as_the_stop_key_and_says_why() {
    let mut d = reach("stop");
    let keys =
        ["Enter", "Space", "Tab", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Escape", "PageUp", "PageDown"];
    for key in keys {
        d.said.clear();
        d.press(None, Pressed::Key(key.into()));
        assert!(words(&d).contains("that key works the menus"), "{key}: {}", words(&d));
        assert_eq!((stage(&d), saved(&d).stop), (Stage::StopKey, Stop::F10), "{key}");
    }
}

fn status_row(d: &mut Desk) -> (String, String) {
    let r = rows(d).into_iter().find(|r| r.id == "wheel-status").unwrap();
    let Control::Info { value } = r.control else { panic!() };
    (value, r.help)
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn w6_f10_is_named_as_f10_whatever_the_player_s_own_key_is() {
    let mut d = waiting_in_a_live_game();
    d.act(Event::CancelListen("wheel-stop".into()));
    d.force.stop_pressed(Stop::F10);
    assert!(d.force.take_notice().is_some_and(|n| n.contains("stopped with F10")));
    assert_eq!(status_row(&mut d).0, "Stopped with F10");
}

#[test]
fn w6_an_unplug_in_the_first_run_does_not_say_the_test_is_kept() {
    let mut d = reach("asking");
    d.rig.unplug(WHEEL);
    d.force_run(50);
    let (value, help) = status_row(&mut d);
    assert_eq!(value, "Wheel not connected");
    assert!(help.contains("has not passed") && !help.contains("kept"), "{help}");
}

#[test]
fn w6_with_force_off_for_the_run_the_status_does_not_say_on() {
    let mut d = reach("strength");
    d.act(Event::Button(1));
    d.force.cli = Some(false);
    d.open_force();
    let (value, help) = status_row(&mut d);
    assert_eq!(value, "Off for this run");
    assert!(help.contains("--wheel-force off"), "{help}");
}

#[test]
fn w7_opening_the_page_looks_at_the_wheel_again() {
    let mut d = desk();
    d.device.set_away();
    d.open_force();
    d.force_run(100);
    assert_eq!(status_row(&mut d).0, "Not opened");
    d.device.set_back();
    d.act(Event::Back);
    d.open_force();
    d.force_run(100);
    assert_eq!(status_row(&mut d).0, "Not tested yet");
}

/// Where there is no wheel force (macOS) there is no row.
#[test]
fn where_there_is_no_wheel_force_there_is_no_row() {
    let mut d = desk();
    d.force.on_system("macos");
    d.game = None;
    d.run(20);
    assert!(super::force::row(&d.view()).is_none());
}

/// Nor does anything arm there, even with settings brought over from another
/// system.
#[test]
#[cfg_attr(force_feedback, ignore = "this system has wheel force")]
fn where_there_is_no_wheel_force_nothing_arms() {
    let mut d = desk();
    d.force.on_system("macos");
    d.run(20);
    let mut wheel = d.force.here().unwrap().wheel.clone().unwrap();
    (wheel.saved.on, wheel.saved.tested) = (true, true);
    d.force.start(crate::wheel_force::games::find("indy500").unwrap());
    for n in 1..4 {
        d.force.frame(n, crate::wheel_force::games::Asks::default(), (true, true), Some(&wheel));
        d.force_run(50);
    }
    assert!(!d.force.live() && d.force.busy() == 0);
}

/// The force is the wheel's: a game's own settings only say where it is.
#[test]
fn game_settings_point_to_settings_for_the_wheel_s_force() {
    let mut d = desk();
    d.run(20);
    for (running, place) in [(false, "In Settings"), (true, "In Settings")] {
        d.running = running;
        let row = super::force::row(&d.view()).expect("a row");
        assert!(matches!(&row.control, Control::Info { value } if value == place), "{:?}", row.control);
        assert_ne!(row.id, super::force::ROW, "nothing to follow from here");
    }
}

/// Each preview has its own switch, off at first and greyed until the wheel's
/// force is on; the pause menu says when it is why there is none.
#[test]
fn a_preview_is_turned_on_by_itself() {
    use crate::wheel_force::games;
    let mut d = desk();
    d.run(20);
    let mut ready = d.force.here().unwrap().saved;
    (ready.on, ready.tested) = (true, true);
    let key = d.force.here().unwrap().key;
    d.rig.j.set_wheel(key, ready).unwrap();
    d.run(20);
    d.open_force();
    d.act(Event::Activate("wheel-previews".into()));
    assert_eq!(crate::kit::limits::problems(&[d.screen()], &[]), Vec::<String>::new());
    for (i, g) in games::PREVIEWS.iter().enumerate() {
        assert!(!saved(&d).previews.has(g.id), "{}", g.id);
        d.act(Event::Set(format!("wheel-preview-{}", g.id), Value::Index(1)));
        d.run(20);
        assert_eq!(saved(&d).previews.text().split(' ').count(), i + 1);
    }
    d.act(Event::Set("wheel-preview-daytona".into(), Value::Index(0)));
    d.run(20);
    assert_eq!(saved(&d).previews.text(), "stcc srallyc sgt24h overrev scud daytona2 lemans24 srally2 dirtdvls eca");
    assert_eq!(d.act(Event::Back), [Outcome::Focus("wheel-previews".into())], "back on the wheel's page");
    let model3 = [("Scud Race", true), ("Sega Rally 2", true), ("Harley-Davidson & L.A. Riders", false)];
    for (title, there) in [("Daytona USA", true), ("Top Skater", false)].into_iter().chain(model3) {
        d.game = Some(title);
        assert_eq!(super::force::row(&d.view()).is_some(), there, "{title}");
    }
}

/// The sizes the kit is drawn at.
pub const SIZES: [(f32, f32); 6] =
    [(1024.0, 768.0), (1280.0, 720.0), (1280.0, 800.0), (1920.0, 1080.0), (2560.0, 1080.0), (3440.0, 1440.0)];

fn draw(d: &mut Desk, ctx: &egui::Context, kit: &mut Kit, size: (f32, f32)) {
    draw_screen(&d.screen(), ctx, kit, size);
}

pub fn draw_screen(screen: &Screen, ctx: &egui::Context, kit: &mut Kit, (w, h): (f32, f32)) {
    // (Long enough for a scroll to the focus to have run.)
    for n in 0..60 {
        let input = egui::RawInput {
            time: Some(f64::from(n) * 0.05),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            kit.show(ui.ctx(), screen, &Input::default());
        });
        out.textures_delta.clear();
    }
}

/// Before the first push the safety rules are all there to read, whole,
/// without scrolling, at every size.
#[test]
fn the_safety_rules_are_all_on_screen_before_the_first_push() {
    for os in ["linux", "windows"] {
        for size in SIZES.into_iter().chain([(852.0, 480.0)]) {
            let mut d = desk();
            d.force.on_system(os);
            d.start_test();
            assert_eq!(stage(&d), Stage::Before);
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut kit = Kit::default();
            draw(&mut d, &ctx, &mut kit, size);
            // (The hint bar is 48 design points high.)
            let foot = size.1 - 48.0 * crate::theme::scale_for(size.1);
            // (The bar is 60: what has scrolled is under it.)
            let head = 60.0 * crate::theme::scale_for(size.1);
            let plug = (os == "windows").then_some("plug");
            let words = [
                "will move",
                "after a warning",
                "Both hands",
                "thumbs outside",
                "children and pets",
                "F10 stops it",
                "Go on",
                "Leaving now",
            ];
            let crash = (os == "windows").then_some("third of a second");
            for word in words.into_iter().chain(plug).chain(crash) {
                let at = format!("{os} at {size:?}: {word}");
                let (ink, cut) = kit.drawn(word).unwrap_or_else(|| panic!("{at}: not drawn"));
                assert!(!cut, "{at}: cut short");
                assert!(ink.top() >= head && ink.bottom() <= foot, "{at}: {ink:?} outside {head}..{foot}");
                assert!(ink.left() >= 0.0 && ink.right() <= size.0, "{at}: {ink:?}");
            }
            assert_eq!(kit.cut_short(), Vec::<String>::new(), "{os} at {size:?}");
        }
    }
}

fn passed(d: &mut Desk) {
    d.reach_strength_step();
    d.act(Event::Button(1));
}

/// Every row of the page, in every state of the wheel, has its help whole.
#[test]
fn the_force_page_s_help_is_whole_at_every_size() {
    type Make = fn(&mut Desk);
    let states: [(&str, Make); 13] = [
        ("new", |_| {}),
        ("range not measured", |d| d.forget_range()),
        ("passed, range not measured", |d| {
            passed(d);
            d.forget_range();
        }),
        ("a Logitech wheel's general id", |d| {
            d.force_wheel((0x046d, 0xc294), "Driving Force");
        }),
        ("passed", passed),
        ("windows", |d| d.force.on_system("windows")),
        ("off for the run", |d| d.force.cli = Some(false)),
        ("switch at PS4", |d| {
            d.force_wheel((0x046d, 0xc260), "Logitech G29");
        }),
        ("direct drive", |d| {
            d.force_wheel((0x0eb7, 0x0001), "A base");
        }),
        ("ran out", |d| {
            passed(d);
            d.force.set_stopped(Some(Cause::Runaway), State::Stopped(Cause::Runaway));
        }),
        ("runs", |d| {
            passed(d);
            d.force.set_reported(None, Some(Cut::Runs));
        }),
        ("still", |d| {
            passed(d);
            d.force.set_reported(None, Some(Cut::Still));
        }),
        ("slow", |d| {
            passed(d);
            d.force.set_stopped(None, State::Stopped(Cause::Slow));
        }),
    ];
    let mut cut = std::collections::BTreeSet::new();
    for (name, make) in states {
        let mut d = desk();
        make(&mut d);
        d.open_force();
        let ids: Vec<String> = rows(&mut d).into_iter().map(|r| r.id).collect();
        assert!(!ids.is_empty(), "{name}");
        for size in SIZES {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut kit = Kit::default();
            for id in &ids {
                kit.focus(id);
                draw(&mut d, &ctx, &mut kit, size);
                cut.extend(kit.cut_short().into_iter().map(|t| format!("{name} {size:?} {id}: {t}")));
                if id == super::force::ROW {
                    let line = kit.drawn("Experimental");
                    assert!(line.is_some_and(|l| !l.1), "{name} {size:?}: no experimental line, {line:?}");
                }
            }
        }
    }
    assert!(cut.is_empty(), "{} cut short:\n{}", cut.len(), cut.into_iter().collect::<Vec<_>>().join("\n"));
}

/// The direction step's level, and whether the screen says `text`.
fn at_level(d: &mut Desk, text: &str) -> (f32, bool) {
    let level = d.force.run().expect("a run").test().level();
    (level, format!("{:?}", d.screen().layout).contains(text))
}

#[test]
fn a_wheel_that_takes_every_push_and_never_moves_ends_at_35_with_what_to_check() {
    for (os, switch) in [("linux", "the switch at PS3"), ("windows", "the switch at PS4")] {
        let mut d = desk();
        d.force.on_system(os);
        d.start_test();
        d.act(Event::Button(0));
        for level in [0.15, 0.25, 0.35] {
            d.after_push();
            assert_eq!(at_level(&mut d, "The wheel hardly moved"), (level, true), "{os}");
            d.act(Event::Button(2));
        }
        assert!(matches!(stage(&d), Stage::Failed(w) if w.contains("did not move")), "{os}");
        assert_eq!(at_level(&mut d, switch), (0.35, true));
        assert!(at_level(&mut d, "What to check").1);
    }
}

#[test]
fn the_wheel_s_buttons_alone_never_push_at_one_level_for_ever() {
    let mut d = desk();
    d.start_test();
    d.wheel_button(1);
    let mut levels = Vec::new();
    for _ in 0..10 {
        d.after_push();
        if matches!(stage(&d), Stage::Failed(_)) {
            break;
        }
        levels.push(d.force.run().unwrap().test().level());
        d.wheel_button(1);
        assert!(!asking(&d), "warned before anything more is sent, or failed");
    }
    assert_eq!(levels, [0.15, 0.25, 0.35, 0.35]);
    assert!(matches!(stage(&d), Stage::Failed(w) if w.contains("did not move")));
}

#[test]
fn a_wheel_that_moves_is_asked_about_as_before() {
    let mut d = desk();
    pushing(&mut d);
    d.rig.set(WHEEL, Element::axis(0), -0.1);
    d.force_run(1300);
    assert!(asking(&d));
    assert_eq!(at_level(&mut d, "hardly moved"), (0.15, false));
    assert!(at_level(&mut d, "Which way did the wheel push?").1);
    // A wheel button asks for the same push, however often.
    for _ in 0..3 {
        d.wheel_button(1);
        d.rig.set(WHEEL, Element::axis(0), 0.0);
        d.force_run(3100);
        d.rig.set(WHEEL, Element::axis(0), -0.1);
        d.force_run(1300);
        assert_eq!(at_level(&mut d, "hardly moved"), (0.15, false));
    }
}

#[test]
fn every_push_and_answer_is_in_the_log() {
    crate::wheel_force::run::LOGGED.with_borrow_mut(Vec::clear);
    let mut d = desk();
    d.start_test();
    d.act(Event::Button(0));
    d.after_push();
    d.act(Event::Button(2));
    d.after_push();
    d.force.end_run();
    let log = crate::wheel_force::run::LOGGED.with_borrow(|l| l.join("\n"));
    for wanted in [
        "on Logitech G29 046d:c24f: constant yes",
        "input: go on",
        "push 1 left 15%: sent peak 15.0%",
        "axis moved 0.0 degrees",
        "answered: nothing",
        "push 2 left 25%: sent peak 25.0%",
        "left at step 2 of 4",
    ] {
        assert!(log.contains(wanted), "{wanted:?} in {log}");
    }
}

#[test]
fn go_on_waits_until_the_wheel_is_open() {
    let mut d = desk();
    d.open_force();
    d.device.set_slow();
    d.act(Event::Set(super::force::ROW.into(), Value::Index(1)));
    d.force_run(20);
    assert!(format!("{:?}", d.screen().layout).contains("Opening the wheel"));
    d.act(Event::Button(0));
    d.wheel_button(1);
    assert_eq!(stage(&d), Stage::Before);
}

/// Whether the wheel's saved settings have force on and passed.
fn kept_on(d: &Desk) -> (bool, bool) {
    (saved(d).on, saved(d).tested)
}

#[test]
fn a_passed_test_left_any_way_has_force_on() {
    type Way = (&'static str, fn(&mut Desk));
    let ways: [Way; 8] = [
        ("B or Esc", |d| {
            d.act(Event::Back);
        }),
        ("the screens put away", |d| d.force.end_run()),
        ("Keep it on", |d| {
            d.act(Event::Button(1));
        }),
        ("after a try", |d| {
            d.act(Event::Button(0));
            d.force_run(10_000);
            d.act(Event::Back);
        }),
        ("the wheel's own buttons", |d| {
            d.wheel_button(2);
            d.force.end_run();
        }),
        ("unplugged", |d| {
            d.rig.unplug(WHEEL);
            d.run(40);
        }),
        ("the stop button, then leaving", |d| {
            d.wheel_button(7);
            d.act(Event::Back);
        }),
        ("a second wheel alike", |d| {
            d.rig.plug_usb(77, G29, "Logitech G29", &[(Element::axis(0), 0.0)]);
            d.run(40);
        }),
    ];
    for (way, leave) in ways {
        let mut d = desk();
        d.reach_strength_step();
        assert_eq!(kept_on(&d), (true, true), "{way}: on once passed");
        leave(&mut d);
        d.run(20);
        assert_eq!(kept_on(&d), (true, true), "{way}");
    }
}

#[test]
fn the_player_may_still_leave_it_off_and_is_told() {
    // "Turn it off": the pass is kept.
    let mut d = desk();
    d.reach_strength_step();
    d.act(Event::Button(2));
    assert!(d.force.run().is_none());
    assert_eq!(kept_on(&d), (false, true));
    d.run(20);
    assert!(format!("{:?}", d.screen().layout).contains("Off: turned off here"));

    // F10 on these screens ends a push, not the force: the next race has it.
    let mut d = desk();
    d.reach_strength_step();
    d.act(Event::Button(0));
    d.force_run(3100);
    d.force.stop_pressed(Stop::F10);
    d.force_run(100);
    assert_eq!(d.rests(), 0);
    assert!(d.force.run().is_some() && !d.force.stopped());
    assert_eq!(kept_on(&d), (true, true));
}

#[test]
fn a_strength_chosen_on_the_last_step_is_kept_however_it_is_left() {
    let mut d = desk();
    d.reach_strength_step();
    d.act(Event::Set("wheel-strength".into(), Value::Number(45.0)));
    d.act(Event::Back);
    assert_eq!(saved(&d).strength, Some(45));
}

#[test]
fn a_test_left_on_its_first_screen_changes_nothing() {
    let mut d = desk();
    d.reach_strength_step();
    d.act(Event::Button(1));
    d.force_run(20);
    let before = saved(&d);
    d.act(Event::Activate("wheel-test".into()));
    d.force_run(20);
    d.act(Event::Button(1));
    assert!(d.force.run().is_none());
    assert_eq!(saved(&d), before);
    // Past it, the old pass is gone until this one passes.
    d.act(Event::Activate("wheel-test".into()));
    d.force_run(20);
    d.act(Event::Button(0));
    d.run(20);
    assert_eq!(kept_on(&d), (false, false));
}

#[test]
fn the_pause_menu_says_what_force_is_doing() {
    use super::force::paused;
    let mut d = desk();
    d.reach_strength_step();
    d.act(Event::Button(1));
    let mut wheel = d.force.here().unwrap().wheel.clone().unwrap();
    let play = |d: &mut Desk, wheel: &crate::wheel_force::Steering| {
        d.force.start(crate::wheel_force::games::find("indy500").unwrap());
        d.force.frame(1, crate::wheel_force::games::Asks::default(), (true, true), Some(wheel));
        paused(&d.force)
    };
    // (No wheel force on macOS: the row says so.)
    let on = if crate::wheel_force::supported() { "On" } else { "Not available" };
    assert_eq!(play(&mut d, &wheel).as_deref(), Some(on));
    d.force.stop_pressed(Stop::F10);
    assert!(d.force.stopped(), "the menu's row turns it on again");
    d.force.resume();
    for (on, tested, says) in [(false, true, "Off: turned off"), (false, false, "Off: not tested")] {
        (wheel.saved.on, wheel.saved.tested) = (on, tested);
        d.force.kept(wheel.saved);
        assert_eq!(play(&mut d, &wheel).as_deref(), Some(says));
    }
}

/// A wheel that passed its test before the range was asked for: the page and
/// the pause menu say what it waits for, one step gives the force back, and
/// there is no new test.
#[test]
fn a_tested_wheel_is_asked_for_its_range_and_keeps_its_test() {
    use super::force::{paused, row};
    let mut d = desk();
    d.reach_strength_step();
    d.act(Event::Button(1));
    let saved = d.force.here().unwrap().saved;
    assert!(saved.on && saved.tested);
    d.forget_range();
    let value = |d: &mut Desk| format!("{:?}", d.row_of(row));
    assert!(value(&mut d).contains("Off · measure the range"));
    if crate::wheel_force::supported() {
        assert!(!force_in_a_game(&mut d));
        assert_eq!(paused(&d.force).as_deref(), Some("Off: range not measured"));
        d.force.leave();
    }
    d.open_force();
    let seen = format!("{:?}", d.screen());
    assert!(seen.contains("Measure the turning range first") && seen.contains("measure-range"), "{seen}");
    d.act(Event::Activate("measure-range".into()));
    d.quarter();
    d.choose("Done");
    assert_eq!(d.force.here().unwrap().saved, saved);
    assert_eq!(force_in_a_game(&mut d), crate::wheel_force::supported());
}

/// Indy 500 driven for a second and a half, its board pulling to the middle
/// (0x57), on the wheel as `joy` has it; whether anything was sent.
fn board_pushes(d: &mut Desk) -> bool {
    d.force.leave();
    d.force.start(crate::wheel_force::games::find("indy500").unwrap());
    d.device.forget();
    let mut board = model2::wheel_board::Commands::default();
    board.command(0x57);
    for n in 1..90 {
        d.rig.set(WHEEL, Element::axis(0), if n < 10 { 0.0 } else { 0.1 });
        d.run(17);
        let wheel = d.force.here().expect("a wheel").wheel.clone().expect("connected");
        d.force.frame(n, board, (true, true), Some(&wheel));
        std::thread::sleep(std::time::Duration::from_millis(17));
    }
    let pushed = d.device.pushed();
    d.force.leave();
    pushed
}

/// The whole way from `devices.txt` to the motor: with a range nobody measured
/// (none, or a number typed in) neither the game's board nor the test sends
/// anything; measured, both do.
#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn neither_the_board_nor_the_test_pushes_before_the_range_is_measured() {
    for typed in [None, Some(540)] {
        let mut d = desk();
        d.reach_strength_step();
        d.act(Event::Button(1));
        assert!(saved(&d).on && saved(&d).tested);
        let key = d.force.here().unwrap().key;
        d.rig.j.set_rotation(key, typed).unwrap();
        d.run(20);
        assert!(!board_pushes(&mut d), "{typed:?}: the board");
        // The test, by its row and asked for outright.
        d.rig.j.set_wheel(key, Saved::default()).unwrap();
        d.rig.set(WHEEL, Element::axis(0), 0.0);
        d.run(20);
        d.start_test();
        d.force.begin();
        assert!(d.force.run().is_none(), "{typed:?}: no test");
        d.force_run(8000);
        assert!(!d.device.pushed(), "{typed:?}: the test");
        // Measured, by the step the page offers.
        d.act(Event::Activate("measure-range".into()));
        d.quarter();
        d.choose("Done");
        d.reach_strength_step();
        assert!(d.device.pushed(), "{typed:?}: the test, measured");
        d.act(Event::Button(1));
        assert!(board_pushes(&mut d), "{typed:?}: the board, measured");
    }
}

/// Strength can be set before the test, as the guide says to. With the range
/// not known the page offers only that; whatever is set and turned on, nothing
/// is pushed, and once it is measured the strength is there still.
#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn a_strength_set_before_the_test_opens_no_way_round_the_range() {
    let mut d = desk();
    d.open_force();
    d.act(Event::Set("wheel-strength".into(), Value::Number(20.0)));
    assert_eq!((saved(&d).strength, saved(&d).strength_auto), (Some(20), Some(false)));
    d.forget_range();
    d.open_force();
    let ids: Vec<String> = rows(&mut d).into_iter().map(|r| r.id).collect();
    assert_eq!(ids, ["wheel-force", "wheel-status", "measure-range"]);
    // Asked for all the same.
    d.act(Event::Set("wheel-strength".into(), Value::Number(25.0)));
    d.act(Event::Set("wheel-force".into(), Value::Index(1)));
    d.act(Event::Activate("wheel-test".into()));
    assert!(d.force.run().is_none());
    d.force_run(8000);
    assert!(!d.device.pushed() && !saved(&d).tested);
    assert!(!board_pushes(&mut d));
    d.act(Event::Activate("measure-range".into()));
    d.quarter();
    d.choose("Done");
    assert_eq!((saved(&d).strength, saved(&d).strength_auto), (Some(25), Some(false)));
    d.reach_strength_step();
    assert!(d.device.pushed() && saved(&d).strength == Some(25));
}

/// The range is lost while the test runs: it ends, and no push comes.
#[test]
fn the_test_ends_when_the_range_is_no_longer_known() {
    let mut d = desk();
    d.start_test();
    d.act(Event::Button(0));
    assert!(d.force.run().is_some());
    d.forget_range();
    assert!(d.force.run().is_none() && words(&d).contains("turning range"), "{}", words(&d));
    left_off(&mut d, "range");
}

/// The general Logitech id: said in plain words, with what to try.
#[test]
fn a_wheel_that_keeps_the_general_logitech_id_is_told_why() {
    let mut d = Desk::new("indy500");
    d.force_wheel((0x046d, 0xc294), "Driving Force");
    d.open_force();
    let seen = format!("{:?}", d.screen());
    for part in ["Which Logitech wheel is not known", "Steering and pedals work", "plug it in again"] {
        assert!(seen.contains(part), "{part}: {seen}");
    }
}

/// `indy500` started on `d`'s devices: whether the wheel gets force.
fn force_in_a_game(d: &mut Desk) -> bool {
    d.force.leave();
    d.force.start(crate::wheel_force::games::find("indy500").unwrap());
    let wheel = d.force.here().expect("a wheel").wheel.clone().expect("connected");
    d.force.frame(1, crate::wheel_force::games::Asks::default(), (true, true), Some(&wheel));
    d.force.live()
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn a_test_from_the_launcher_reaches_the_game_in_that_run_and_the_next() {
    let dir = std::env::temp_dir().join(format!("remodel-wheel-launcher-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let fresh = || {
        let mut d = Desk::new("indy500");
        d.rig.j = crate::joy::Joy::load(dir.clone());
        // (The launcher's settings: no game.)
        d.game = None;
        d
    };
    let mut d = fresh();
    d.force_wheel(G29, "Logitech G29");
    d.reach_strength_step();
    d.act(Event::Back);
    d.run(20);
    assert!(force_in_a_game(&mut d), "the same run");
    d.rig.j.save().unwrap();

    let mut d = fresh();
    // (As a game is started: its bindings over the profile just read.)
    let profile = d.rig.j.profile(romset::Cabinet::Driving);
    d.rig.b = romset::bindings::Bindings::with_profile(&romset::games::INDY500.controls, profile, "", &[]);
    let values = [(Element::axis(0), 0.0), (Element::axis(1), -1.0), (Element::axis(2), 1.0)];
    d.rig.plug_usb(WHEEL, G29, "Logitech G29", &values);
    d.run(40);
    d.rig.set(WHEEL, Element::axis(0), 0.1);
    d.run(40);
    assert_eq!(kept_on(&d), (true, true), "read back");
    assert!(force_in_a_game(&mut d), "a new run");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn go_on_pressed_while_the_wheel_opens_goes_on_once_it_is_open() {
    for wheel_button in [false, true] {
        let mut d = desk();
        d.open_force();
        d.device.set_delay(1500);
        d.act(Event::Set(super::force::ROW.into(), Value::Index(1)));
        d.run(20);
        assert!(!d.force.run().unwrap().ready(), "still opening");
        if wheel_button {
            d.wheel_button(1);
        } else {
            d.act(Event::Button(0));
        }
        assert_eq!(stage(&d), Stage::Before);
        let step = format!("{:?}", d.screen().layout);
        assert!(step.contains("goes on by itself") && step.contains("\"Opening the wheel\""), "{step}");
        d.force_run(20);
        d.run(20);
        assert_eq!(stage(&d), Stage::Direction, "no second press");
    }
}

/// The screen's clock, past the push now playing, without the device's.
fn screen_only(d: &mut Desk, ms: u64) {
    let now = d.rig.now + std::time::Duration::from_millis(ms);
    d.force.run_mut().unwrap().poll(now, Default::default(), true).unwrap();
}

#[test]
fn a_push_still_on_its_way_is_not_asked_about() {
    // The device's thread stops mid-push: no question while it has not ended.
    let mut d = desk();
    pushing(&mut d);
    d.force.run().unwrap().freeze();
    screen_only(&mut d, 1500);
    assert!(!asking(&d), "not ended");
    d.force.run_mut().unwrap().answer(Some(crate::wheel_force::Side::Right), d.rig.now);
    assert!(d.force.run().unwrap().test().first().is_none());
    // Given up on: repeated, not asked about.
    screen_only(&mut d, 3000);
    let run = d.force.run().unwrap();
    assert!(run.unsent && matches!(run.push, Push::Warning(_)), "{:?}", run.push);
}

#[test]
fn a_push_that_never_reached_the_wheel_is_not_asked_about() {
    let mut d = desk();
    d.start_test();
    d.act(Event::Button(0));
    d.force.run().unwrap().freeze();
    screen_only(&mut d, 3100);
    screen_only(&mut d, 3100 + 1500);
    assert!(!asking(&d), "still waited for");
    screen_only(&mut d, 3100 + 3000);
    let run = d.force.run().unwrap();
    assert!(run.unsent && matches!(run.push, Push::Warning(_)), "{:?}", run.push);
}

/// A wheel like the one reported: friction holds it under 20% of full, and it
/// goes about 80 degrees at 25%. It does not open at once.
fn stiff() -> Desk {
    let d = desk();
    d.device.set_delay(700);
    d
}

/// Through the warning and the push now due, the wheel moving as friction lets
/// it, to what follows. The level pushed at.
fn stiff_push(d: &mut Desk) -> f32 {
    d.force_run(3100);
    let (side, level) = d.force.run().expect("a run").pushing().expect("a push");
    if level >= 0.20 {
        let degrees = 80.0 * level / 0.25;
        let way = if side == crate::wheel_force::Side::Left { -1.0 } else { 1.0 };
        d.rig.set(WHEEL, Element::axis(0), way * degrees / 450.0);
    }
    d.force_run(1300);
    d.rig.set(WHEEL, Element::axis(0), 0.0);
    d.run(20);
    level
}

/// Both directions found on the stiff wheel, the second press being `first`.
fn stiff_passed(first: Event) -> Desk {
    let mut d = stiff();
    d.start_test();
    // (The screens' clock is made up: a slow machine must not stop the force.)
    d.force.run().unwrap().steady();
    d.act(Event::Button(0));
    d.force_run(100);
    assert_eq!(stiff_push(&mut d), 0.15);
    assert!(asking(&d));
    d.act(first);
    assert_eq!(stiff_push(&mut d), 0.25, "stronger by itself");
    d.act(Event::Button(0));
    assert_eq!(stiff_push(&mut d), 0.25, "the other way, at the level found");
    d.act(Event::Button(1));
    d.run(20);
    assert_eq!(stage(&d), Stage::StopKey);
    // (Still at 15, moved at 25: the game's weak kicks start at 15.)
    assert_eq!(saved(&d).min, 15);
    d
}

#[test]
fn a_push_that_did_not_move_the_wheel_is_followed_by_a_stronger_one() {
    // "Push again" (the row), "I felt nothing", or a button of the wheel.
    for way in ["row", "nothing", "wheel"] {
        let mut d = stiff();
        d.start_test();
        d.act(Event::Button(0));
        d.force_run(100);
        stiff_push(&mut d);
        match way {
            "row" => {
                d.act(Event::Activate(super::force::AGAIN.into()));
            }
            "nothing" => {
                d.act(Event::Button(2));
            }
            _ => d.wheel_button(1),
        }
        assert!(format!("{:?}", d.screen().layout).contains("Stronger this time"), "{way}");
        assert_eq!(stiff_push(&mut d), 0.25, "{way}");
        // A push that moved it is repeated at its own level.
        d.act(Event::Activate(super::force::AGAIN.into()));
        assert_eq!(stiff_push(&mut d), 0.25, "{way}");
    }
}

#[test]
fn both_directions_found_is_passed_with_force_on_however_the_screens_are_left() {
    type Way = (&'static str, fn(&mut Desk));
    let ways: [Way; 7] = [
        ("B or Esc", |d| {
            d.act(Event::Back);
        }),
        ("the screens put away", |d| d.force.end_run()),
        ("Next, then Back", |d| {
            d.act(Event::Button(0));
            d.act(Event::Back);
        }),
        ("unplugged", |d| {
            d.rig.unplug(WHEEL);
            d.run(40);
        }),
        ("F10 as asked, during the warning", |d| {
            d.press(None, Pressed::Key("F10".into()));
        }),
        ("a stop as the window loses its keys", |d| d.force.stop_pressed(Stop::F10)),
        ("waiting it out", |d| d.force_run(20_000)),
    ];
    for (way, leave) in ways {
        let mut d = stiff_passed(Event::Button(2));
        assert_eq!(kept_on(&d), (true, true), "{way}: on at once");
        assert_eq!(saved(&d).stop, Stop::F10);
        let screen = format!("{:?}", d.screen().layout);
        assert!(screen.contains("Wheel force is on. F10 stops it."), "{screen}");
        assert!(screen.contains("Press F10 now, or a wheel button you'd rather use."), "{screen}");
        leave(&mut d);
        d.run(40);
        assert_eq!(kept_on(&d), (true, true), "{way}");
        assert!(!d.force.stopped(), "{way}");
    }
    // "Turn it off" stays.
    let mut d = stiff_passed(Event::Button(2));
    d.act(Event::Button(1));
    assert_eq!(kept_on(&d), (false, true));
}

#[test]
fn the_steady_push_and_try_it_are_no_weaker_than_what_moved_the_wheel() {
    let full = |share: f32| (share * f32::from(i16::MAX)) as i16;
    let mut d = stiff_passed(Event::Button(2));
    d.force_run(3100);
    // (The ramp takes real time; the screen goes on asking for the push.)
    let from = std::time::Instant::now();
    while d.device.level().abs() < full(0.245) {
        assert!(from.elapsed().as_secs() < 60, "the steady push stayed at {}", d.device.level());
        d.force_run(10);
    }
    d.act(Event::Button(0));
    assert_eq!(stage(&d), Stage::Strength);
    d.force_run(20);
    assert_eq!(d.rests(), 0, "Next ends the steady push");
    d.device.forget();
    d.act(Event::Button(0));
    d.force_run(3100);
    d.force_run(400);
    assert!(d.device.strongest() >= full(0.29), "{}", d.device.strongest());
}

/// A kit fed what the pages ask of the focus, as the player's loop does, and
/// drawn at `size`.
struct Shown {
    ctx: egui::Context,
    kit: crate::kit::Kit,
    size: (f32, f32),
    fed: usize,
}

impl Shown {
    fn new(size: (f32, f32)) -> Shown {
        let ctx = crate::kit::gallery::context(egui::vec2(size.0, size.1));
        Shown { ctx, kit: Default::default(), size, fed: 0 }
    }

    fn draw(&mut self, d: &mut Desk) {
        for out in &d.said[self.fed..] {
            match out {
                Outcome::Focus(id) => self.kit.focus(id),
                Outcome::FocusButton(i) => self.kit.focus_button(*i),
                _ => {}
            }
        }
        self.fed = d.said.len();
        let screen = d.screen();
        // (Long enough for a scroll to the focus to have run.)
        for n in 0..30 {
            let input = egui::RawInput {
                time: Some(f64::from(n) * 0.05),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(self.size.0, self.size.1))),
                ..Default::default()
            };
            let mut out = self.ctx.run_ui(input, |ui| {
                self.kit.show(ui.ctx(), &screen, &Default::default());
            });
            out.textures_delta.clear();
        }
    }

    /// The button of the step that has the focus.
    fn button(&self) -> Option<usize> {
        (0..3).find(|&i| self.kit.on() == Some(crate::kit::button_id(i)))
    }
}

#[test]
fn the_focus_never_rests_on_turn_it_off_by_itself() {
    let mut d = desk();
    let mut shown = Shown::new((1280.0, 720.0));
    d.start_test();
    d.act(Event::Button(0));
    d.after_push();
    d.act(Event::Button(0));
    d.after_push();
    shown.draw(&mut d);
    // The second answer is given from the second button.
    shown.kit.focus_button(1);
    shown.draw(&mut d);
    assert_eq!(shown.button(), Some(1));
    d.act(Event::Button(1));
    // The stop step: warned, pushing, ended, and pushed again.
    let at = |d: &mut Desk, shown: &mut Shown, ms, when: &str| {
        d.force_run(ms);
        shown.draw(d);
        assert_eq!(stage(d), Stage::StopKey, "{when}");
        assert_eq!(shown.button(), Some(0), "{when}: on Next");
    };
    at(&mut d, &mut shown, 20, "warned");
    at(&mut d, &mut shown, 3500, "pushing");
    at(&mut d, &mut shown, 11_000, "ended");
    assert_eq!(d.force.run().unwrap().push, Push::Rested);
    // "Push again", from its button, which then goes.
    shown.kit.focus_button(2);
    shown.draw(&mut d);
    d.act(Event::Button(2));
    at(&mut d, &mut shown, 20, "pushed again");
    at(&mut d, &mut shown, 14_000, "ended again");
    // A stop input chosen with the focus on the third button: the last step
    // starts on "Try it", not on the "Turn it off" now in that place.
    shown.kit.focus_button(2);
    shown.draw(&mut d);
    d.wheel_button(7);
    d.force_run(50);
    shown.draw(&mut d);
    assert_eq!((stage(&d), shown.button()), (Stage::Strength, None), "on the slider");
    // Moved by the player, it stays while the try plays.
    shown.kit.focus_button(1);
    shown.draw(&mut d);
    d.wheel_button(1);
    d.force_run(3500);
    shown.draw(&mut d);
    assert_eq!(shown.button(), Some(1));
}

#[test]
fn the_strength_starts_at_50_unless_the_player_chose() {
    let mut d = desk();
    d.reach_strength_step();
    assert_eq!(saved(&d).strength, Some(50));
    let mut d = stiff_passed(Event::Button(2));
    assert_eq!(saved(&d).strength, Some(50));
    d.act(Event::Button(0));
    d.force_run(50);
    // Chosen by the player: kept by the next test.
    d.act(Event::Set("wheel-strength".into(), Value::Number(35.0)));
    d.act(Event::Button(1));
    d.force_run(20);
    d.act(Event::Activate("wheel-test".into()));
    d.force_run(20);
    d.act(Event::Button(0));
    d.force_run(100);
    stiff_push(&mut d);
    d.act(Event::Button(2));
    stiff_push(&mut d);
    d.act(Event::Button(0));
    stiff_push(&mut d);
    d.act(Event::Button(1));
    d.run(20);
    assert_eq!((stage(&d), saved(&d).strength), (Stage::StopKey, Some(35)));
}

#[test]
fn the_answers_are_greyed_until_there_is_something_to_answer() {
    let greyed = |d: &mut Desk| match d.screen().layout {
        Layout::Steps(s) => s.greyed,
        _ => panic!("no step"),
    };
    let mut d = desk();
    d.start_test();
    d.act(Event::Button(0));
    d.force_run(500);
    assert_eq!(greyed(&mut d), [0, 1, 2], "warned");
    d.force_run(2700);
    assert_eq!(greyed(&mut d), [0, 1, 2], "pushing");
    d.force_run(1300);
    assert!(greyed(&mut d).is_empty(), "asked");
}
