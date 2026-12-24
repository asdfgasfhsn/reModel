//! `remodel-play --wheel-force-test`: the push test from a terminal, until
//! there is a screen for it. It opens no game and no window.

use super::device::classify;
use super::output::{Failed, Output};
use super::push_test::{PushTest, Side, Step};
use super::{open, Saved, Steering, GAME};
use crate::joy::Joy;
use romset::bindings::joy::DeviceKey;
use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

pub const FLAG: &str = "--wheel-force-test";

/// The longest a pulse is watched: its ramps and hold, and a little.
const WATCH: Duration = Duration::from_millis(1200);

/// Play one pulse on `out` and give how far the wheel went from where it
/// was, the furthest point, degrees.
fn pulse(out: &Output, number: u32, push: f32, degrees: &mut impl FnMut() -> Option<f32>) -> Result<f32, String> {
    let start = degrees();
    out.tell(|i| i.pulse = (number, push));
    let (end, mut far) = (Instant::now() + WATCH, 0.0_f32);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
        let now = degrees();
        // (An axis not yet heard from starts where it is first heard.)
        if let Some(d) = now.zip(start.or(now)).map(|(n, s)| n - s) {
            if d.abs() > far.abs() {
                far = d;
            }
        }
        match out.report().failed {
            None => {}
            Some(Failed::Open(e) | Failed::Upload(e)) => return Err(e),
            Some(Failed::Gone) => return Err("the wheel was unplugged".into()),
        }
    }
    Ok(far)
}

fn line(input: &mut impl BufRead) -> Result<String, String> {
    let mut s = String::new();
    match input.read_line(&mut s) {
        Ok(0) => Err("no answer: stopped".into()),
        Ok(_) => Ok(s.trim().to_ascii_lowercase()),
        Err(e) => Err(e.to_string()),
    }
}

/// The questions and pulses. `degrees` reads the wheel. Returns what to keep
/// of the wheel.
pub(super) fn ask(
    out: &Output,
    mut saved: Saved,
    degrees: &mut impl FnMut() -> Option<f32>,
    input: &mut impl BufRead,
    to: &mut impl Write,
) -> Result<Saved, String> {
    let w = |to: &mut dyn Write, s: &str| writeln!(to, "{s}").and_then(|_| to.flush()).map_err(|e| e.to_string());
    w(to, "The wheel will move by itself. Hold it lightly at the centre, hands on the rim,")?;
    w(to, "fingers and thumbs outside the spokes. Nothing hanging from it; children and pets clear.")?;
    w(to, "Ctrl-C stops it at any time. Type yes and press Enter to start.")?;
    if line(input)? != "yes" {
        return Err("not started".into());
    }
    let mut test = PushTest::default();
    let mut number = 0;
    let invert = loop {
        match test.step() {
            Step::Passed { invert } => break invert,
            Step::Failed(why) => return Err(format!("the test failed: {why}. No force for this wheel.")),
            Step::Pulse { side, level } => {
                number += 1;
                w(to, &format!("Pushing {} at {:.0}%...", side.name(), level * 100.0))?;
                let push = if side == Side::Left { -level } else { level };
                let moved = pulse(out, number, push, degrees)?;
                let saw = loop {
                    w(to, "Which way did it go: l (left), r (right), n (nothing)?")?;
                    match line(input)?.as_str() {
                        "l" | "left" => break Some(Side::Left),
                        "r" | "right" => break Some(Side::Right),
                        "n" | "nothing" => break None,
                        _ => {}
                    }
                };
                test.answer(moved, saw);
            }
        }
    };
    (saved.tested, saved.invert) = (true, invert);
    w(to, if invert { "Passed: this wheel's forces are reversed." } else { "Passed." })?;
    w(to, "Turn wheel force on for this wheel in Indianapolis 500? y/N")?;
    saved.on = matches!(line(input).as_deref(), Ok("y" | "yes"));
    w(
        to,
        if saved.on {
            "On. F10 stops it while playing."
        } else {
            "Left off: --wheel-force on turns it on for one run."
        },
    )?;
    Ok(saved)
}

/// The steering device of `indy500`, among those `joy` has.
fn steering(joy: &Joy, gilrs: &gilrs::Gilrs) -> Option<(DeviceKey, Steering)> {
    let game = romset::games::find(GAME).ok()?;
    super::find(joy, &crate::settings::load_bindings(game, joy.profile(game.cabinet)), gilrs)
}

fn run(input: &mut impl BufRead, to: &mut impl Write) -> Result<(), String> {
    if !cfg!(target_os = "linux") {
        return Err("wheel force is not supported on this system yet".into());
    }
    let mut joy = Joy::load(crate::settings::data_dir());
    let mut gilrs = crate::joy::source::builder().with_force_feedback(false).build().map_err(|e| e.to_string())?;
    let pump = |joy: &mut Joy, gilrs: &mut gilrs::Gilrs| {
        let mut raw = Vec::new();
        loop {
            let next = crate::joy::source::pump(gilrs, |g, id| joy.names(id, &g.gamepad(id)), &mut raw);
            raw.drain(..).for_each(|e| joy.event(e, Instant::now()));
            if next.is_none() {
                break;
            }
        }
    };
    // A second for the devices and their first values.
    let end = Instant::now() + Duration::from_secs(1);
    while Instant::now() < end {
        pump(&mut joy, &mut gilrs);
        std::thread::sleep(Duration::from_millis(5));
    }
    let (key, wheel) = steering(&joy, &gilrs).ok_or(
        "no wheel steers Indianapolis 500: set it up first (Settings > Controls), with the game's steering on it",
    )?;
    let driver = classify(wheel.usb).map_err(|e| format!("{}: {e}", wheel.name))?;
    if !wheel.calibrated {
        return Err(format!("{}: set its steering up first (Settings > Controls, Set up)", wheel.name));
    }
    let path = wheel.path.clone().ok_or("the wheel has no event device")?;
    writeln!(to, "Wheel: {} ({})", wheel.name, path.display()).map_err(|e| e.to_string())?;
    let out = Output::start(move || open(&path), driver, wheel.saved.tune(), None);
    let mut degrees = || {
        pump(&mut joy, &mut gilrs);
        steering(&joy, &gilrs).and_then(|(_, s)| s.degrees())
    };
    let saved = ask(&out, wheel.saved, &mut degrees, input, to)?;
    drop(out);
    joy.set_wheel(key, saved).map_err(|e| e.0)?;
    joy.save().map_err(|e| e.0)
}

/// The command; returns the exit code.
pub fn run_cli() -> i32 {
    match run(&mut std::io::stdin().lock(), &mut std::io::stdout()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("wheel force test: {e}");
            1
        }
    }
}
