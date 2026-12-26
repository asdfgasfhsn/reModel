//! Wheel force: its row on the wheel's tab, its page, and the first run's
//! steps. It shows what [`crate::wheel_force`] says and passes on what the
//! player does; nothing here decides anything about a force.

use super::devices::{self, Card};
use super::{toast, Controls, Outcome, View};
use crate::kit::spec::{
    Control, DeviceInfo, Entry, Group, Listening, Meter, Meters, Page, Question, Row, Slider, StepBack, StepBlock,
    Steps,
};
use crate::kit::Value;
use crate::wheel_force::{
    Cause, Ended, Limits, Offer, Push, Refusal, Saved, Saw, Side, Stage, State, Stop, Why, GAME, PULSE_MAX, WARNING,
};
use romset::bindings::Capture as Pressed;
use romset::bindings::Input;

/// The row on the wheel's tab that opens the page.
pub const ROW: &str = "wheel-force";
const STRENGTH: &str = "wheel-strength";
const CENTRING: &str = "wheel-centring";
const STOP: &str = "wheel-stop";
const TEST: &str = "wheel-test";
const STATUS: &str = "wheel-status";
/// The direction step's row that asks for the same push once more.
pub const AGAIN: &str = "wheel-again";
const STEP_NAMES: [&str; 4] = ["Before you start", "Direction", "Stop key", "Strength"];
const LEAVING: &str = "Leaving now leaves wheel force off.";
const LEAVING_PASSED: &str = "Start again tests anew, and clears this pass.";

fn title() -> &'static str {
    romset::games::find(GAME).map_or("Indianapolis 500", |g| g.title)
}

fn scope(os: &str) -> String {
    if os == "windows" {
        format!("Experimental, never tried on a real wheel: only {}.", title())
    } else {
        format!("Experimental: only {} sends forces so far.", title())
    }
}

/// What to check after a test in which the wheel never moved. (G29: the one
/// wheel reported so far.)
fn what_to_check(os: &str) -> [&'static str; 3] {
    if os == "windows" {
        ["On a G29, the switch at PS4", "G HUB running, its strength up", "Then plug the wheel in again"]
    } else {
        ["On a G29, the switch at PS3", "Nothing else turning it down", "Then plug the wheel in again"]
    }
}

fn percent(of_one: f32) -> String {
    format!("{:.0}%", of_one * 100.0)
}

fn info(id: &str, name: &str, value: &str) -> Entry {
    Entry::Row(Row::info(id, name, value))
}

/// The pause menu's row for the game's wheel: what force is doing, and why
/// not. None: not this game, or no wheel on its steering.
pub fn paused(force: &crate::wheel_force::Force) -> Option<String> {
    if !force.active() {
        return None;
    }
    let status = force.status();
    status.device.as_ref()?;
    // (The page's own look is the newer, where it has looked.)
    let saved = force.here().map_or(status.saved, |h| h.saved);
    let text = if force.held_off() {
        "Off until restart"
    } else if status.state == State::Stopped(Cause::Swing) {
        "Stopped: swinging"
    } else if status.state == State::Stopped(Cause::Drift) {
        "Stopped: centring"
    } else if force.cli == Some(false) {
        "Off for this run"
    } else if force.cli != Some(true) && !saved.on {
        if saved.tested {
            "Off: turned off"
        } else {
            "Off: not tested"
        }
    } else if !saved.tested {
        "Off: not tested"
    } else if status.failed.is_some() {
        "Not opened"
    } else if status.refusal.is_some() && saved == status.saved {
        "Not available"
    } else {
        "On"
    };
    Some(text.into())
}

/// The wheel's row, where the game can send forces (or for every game).
pub fn row(v: &View) -> Option<Row> {
    if v.game.is_some_and(|g| g != title()) {
        return None;
    }
    let here = v.force.here()?;
    let value = match &here.wheel {
        None => "Not connected",
        Some(_) if here.saved.on && here.saved.tested => "On",
        Some(_) => "Off · experimental",
    };
    let help = "The game's steering forces, played by the wheel's motor: the pull to the middle and the knocks from \
                walls and kerbs. Off until you turn it on and pass a short test.";
    let mut row = Row::link(ROW, "Wheel force", value).help(help);
    row.scope_line = Some(scope(v.force.system()));
    Some(row)
}

/// The words for a wheel that can have none: the row's, the status' and the
/// help's.
fn refused(why: &Why, os: &str) -> (String, String, String) {
    let (row, status, help): (&str, &str, &str) = match why {
        Why::Broken => (
            "Restart reModel",
            "Off: internal error",
            "reModel had an internal error, so wheel force is off. Restart reModel to have it back.",
        ),
        Why::System => {
            let name = if os == "macos" { "macOS" } else { "this system" };
            let not = format!("Not on {name} yet");
            let help = "Wheel force works on Linux, and experimentally on Windows. Steering, pedals and gears work \
                        here as before.";
            return (not.clone(), not, help.into());
        }
        Why::Model(Refusal::Switch) => (
            "Set the wheel's switch to PS3",
            "No force effects offered",
            "On a G29 the switch behind the lights must be at PS3; at PS4 the wheel offers a computer no force. Set \
             it, then plug the wheel in again.",
        ),
        Why::Model(Refusal::Queued) => (
            "Not for the G920 and G923 yet",
            "Not supported yet",
            "These wheels take commands in a queue, and it is not yet proven that rumble stays out of the way of the \
             force.",
        ),
        Why::Model(Refusal::DirectDrive | Refusal::Unknown) => (
            "Not for direct drive wheels yet",
            "Direct drive: not supported yet",
            "A direct drive base is strong enough to hurt, and none has been tested with reModel. A wheel reModel \
             does not know is treated the same way.",
        ),
        Why::Twins => (
            "Unplug one of the two wheels",
            "Two wheels of one kind",
            "Two wheels of this kind are connected and can't be told apart, so neither gets force.",
        ),
        Why::Uncalibrated => (
            "Set up the steering first",
            "Steering not measured",
            "The test needs to know where the wheel's centre is. Go back and set the wheel up.",
        ),
        Why::NoForce if os == "windows" => (
            "This wheel offers no force",
            "No force effects offered",
            "Windows lists no force effects for this wheel. On a G29 the switch behind the lights must be at PS4, and \
             Logitech's own software may be needed. Plug the wheel in again after changing either.",
        ),
        Why::NoForce => (
            "This wheel offers no force",
            "No force effects offered",
            "The wheel's driver lists no force effects: a wheel without a motor, or a driver that hides it. Rumble on \
             a pad is not affected.",
        ),
        Why::Open(e) => return ("The wheel can't be opened".into(), "Not opened".into(), e.clone()),
    };
    (row.into(), status.into(), help.into())
}

fn kind(offer: &Offer) -> Option<&'static str> {
    match offer {
        Offer::Ready(_) | Offer::Not(Why::Model(Refusal::Switch)) => Some("Wheel · gear or belt drive"),
        Offer::Not(Why::Model(Refusal::DirectDrive)) => Some("Wheel · direct drive"),
        _ => None,
    }
}

fn meter(value: f32) -> Meters {
    let reading = if value == 0.0 { "+0%".into() } else { format!("{:+.0}%", value * 100.0) };
    let m = Meter { label: "Force".into(), value, centred: true, reading, watched: false };
    Meters { title: "What the wheel gets now".into(), meters: vec![m] }
}

/// Whether the settings start low here (Windows).
fn low(limits: Limits) -> bool {
    limits.centring == 0
}

fn strength(saved: Saved, limits: Limits) -> Row {
    let value = f32::from(saved.tune_for(limits).strength.min(limits.strength));
    let slider = Slider {
        min: 5.0,
        max: f32::from(limits.strength),
        // (The kit wants seven steps or more: finer under the lower cap.)
        step: if limits.strength < 40 { 1.0 } else { 5.0 },
        value,
        decimals: 0,
        unit: "%".into(),
        named_stop: None,
    };
    if low(limits) {
        let help = "How hard the game may push, of the wheel's full strength. It starts low: raise it a little at a \
                    time, hands on the wheel.";
        return Row::new(STRENGTH, "Strength", Control::Slider(slider)).help(help);
    }
    Row::new(STRENGTH, "Strength", Control::Slider(slider))
        .help(&format!("How hard the game may push, of the wheel's full strength. {}% suits most.", limits.default))
}

impl Controls {
    fn wheel_card(&self, v: &View, offer: &Offer) -> Option<DeviceInfo> {
        let key = v.force.here()?.key;
        let card = devices::cards(v.joy, v.b).into_iter().find(|c: &Card| c.key == key)?;
        let mut info = card.info;
        if let Some(kind) = kind(offer) {
            info.kind = kind.into();
        }
        Some(info)
    }

    /// The page under the wheel's row.
    pub(super) fn force_page(&self, offer: &Offer, v: &View, p: &mut Page) {
        let Some(here) = v.force.here() else { return };
        let saved = here.saved;
        let status = v.force.status();
        p.devices = self.wheel_card(v, offer).into_iter().collect();
        let force = if matches!(offer, Offer::Not(_) | Offer::NotConnected) { 0.0 } else { status.force };
        p.meters = Some(meter(force));
        if let Offer::Not(why) = offer {
            let (short, state, help) = refused(why, v.force.system());
            let mut row = Row::switch(ROW, "Wheel force", ["Off", "On"], 0).unavailable(&short).help(&help);
            row.scope_line = Some(scope(v.force.system()));
            let mut state_row = Row::info(STATUS, "Status", &state).help(&help);
            state_row.scope_line = Some(scope(v.force.system()));
            p.groups.push(Group::new("Force", vec![Entry::Row(row), Entry::Row(state_row)]));
            return;
        }
        let away = *offer == Offer::NotConnected;
        let on = saved.on && saved.tested;
        let off = (!on).then_some("Needs Wheel force on");
        let grey = |row: Row, why: Option<&str>| match why {
            Some(why) => Entry::Row(row.unavailable(why)),
            None => Entry::Row(row),
        };
        let mut switch = Row::switch(ROW, "Wheel force", ["Off", "On"], usize::from(on)).help(if saved.tested {
            "The game's steering forces, played by the wheel's motor."
        } else {
            "On starts a short test first: the wheel pushes once each way and you say which way it went. It takes \
             about a minute. Leave the test at any point and wheel force stays off."
        });
        switch.scope_line = Some(scope(v.force.system()));
        let limits = v.force.limits();
        let centring = Slider {
            min: 0.0,
            max: 100.0,
            step: if low(limits) { 5.0 } else { 10.0 },
            value: f32::from(saved.tune_for(limits).centring),
            decimals: 0,
            unit: "%".into(),
            named_stop: None,
        };
        let centring = Row::new(CENTRING, "Centring", Control::Slider(centring)).help(if low(limits) {
            "How much of the game's pull to the middle reaches the wheel. Off to start with: the test does not \
                 try it. Raise it a little at a time."
        } else {
            "How much of the game's pull to the middle reaches the wheel."
        });
        let no_centring =
            matches!(offer, Offer::Ready(Some(c)) if !c.spring && !c.autocentre).then_some("No spring on this wheel");
        p.groups.push(Group::new(
            "Force",
            vec![Entry::Row(switch), grey(strength(saved, v.force.limits()), off), grey(centring, off.or(no_centring))],
        ));

        let listening = self.stop_listen.then(|| Listening {
            prompt: "Press the key or wheel button".into(),
            ends_with: crate::kit::spec::Ends::AnyKey,
            hold_back: false,
        });
        let control =
            Control::Binding { input: saved.stop.name(), gone: false, listening, options: vec!["Back to F10".into()] };
        let stop = Row::new(STOP, "Stop key", control)
            .help("Stops the force at once, in a game or here. F10 always does too.");
        let went = match (saved.tested, saved.invert) {
            (false, _) => "",
            (true, false) => "Left is left",
            (true, true) => "Reversed",
        };
        let test = Row::link(TEST, "Test the direction", went).help("Go through the first run's steps once more.");
        let test_off = if away { Some("Wheel not connected") } else { off };
        let playing = v.game.is_some();
        let state = if away {
            "Wheel not connected".to_string()
        } else if status.held == Some(Cause::Key) {
            format!("Stopped with {}", v.force.stopped_by().name())
        } else if status.held == Some(Cause::Error) {
            "Off until reModel is restarted".into()
        } else if status.state == State::Stopped(Cause::Swing) {
            "Stopped: the wheel was swinging".into()
        } else if status.state == State::Stopped(Cause::Drift) {
            "Stopped: centring pulled to a side".into()
        } else if status.failed.is_some() {
            "Not opened".into()
        } else if status.halved {
            "Reduced: the wheel was swinging".into()
        } else if v.force.cli == Some(false) {
            "Off for this run".into()
        } else if !saved.tested {
            "Not tested yet".into()
        } else if !on {
            "Off: turned off here".into()
        } else if playing {
            "On · paused with the game".into()
        } else {
            "On · starts when you drive".into()
        };
        let caps = match offer {
            Offer::Ready(Some(c)) if c.spring => " It offers constant force and a spring.".to_string(),
            Offer::Ready(Some(c)) if c.autocentre => " It offers constant force and autocentre.".to_string(),
            Offer::Ready(Some(_)) => " It offers constant force but no spring: there is no centring.".to_string(),
            _ => String::new(),
        };
        let name = self.wheel_card(v, offer).map_or_else(|| "The wheel".to_string(), |d| d.name);
        let help = if away && !saved.tested {
            "The wheel is not connected, so nothing is sent. It has not passed the test.".to_string()
        } else if away {
            "The wheel is not connected, so nothing is sent. Its settings and its test are kept: plugged in again, \
             force fades back in once you drive, with no new test."
                .to_string()
        } else if v.force.cli == Some(false) {
            "reModel was started with --wheel-force off: no force in this run, whatever is set here.".to_string()
        } else if let Some(why) = &status.failed {
            format!("{why}.")
        } else {
            format!(
                "{name}, gear or belt drive, through the system's own wheel driver.{caps} Force starts once you are \
                 driving and have turned the wheel, and fades in over a second."
            )
        };
        let help = if v.force.own_pull() {
            format!(
                "{help} reModel could not switch off or read the wheel's own centring, so it may pull as well: the \
                 {} limit is of what reModel sends.",
                percent(v.force.limits().total)
            )
        } else {
            help
        };
        let mut state = Row::info(STATUS, "Status", &state).help(&help);
        state.scope_line = Some(scope(v.force.system()));
        p.groups.push(Group::new("Stop and check", vec![Entry::Row(stop), grey(test, test_off), Entry::Row(state)]));
    }

    /// Keep the wheel's settings.
    fn keep_wheel(&self, saved: Saved, v: &mut View) -> Vec<Outcome> {
        let Some(key) = v.force.here().map(|h| h.key) else { return Vec::new() };
        // (What the next row set this frame starts from.)
        v.force.kept(saved);
        match v.joy.set_wheel(key, saved) {
            Ok(()) => vec![Outcome::SaveDevices],
            Err(e) => vec![toast("device", "Failed:", e.to_string())],
        }
    }

    fn start_run(&mut self, v: &mut View) -> Vec<Outcome> {
        self.stop_listen = false;
        v.force.begin();
        Vec::new()
    }

    fn turned_on(&self, saved: Saved, v: &View) -> Outcome {
        let name = self.wheel_card(v, &Offer::Ready(None)).map_or_else(|| "the wheel".to_string(), |d| d.name);
        let strength = saved.tune_for(v.force.limits()).strength;
        toast("wheel", "Wheel force on", format!("for {name}, at {strength}%. {} stops it.", saved.stop.name()))
    }

    /// A row of the page was set; false: not one of them.
    pub(super) fn set_force(&mut self, id: &str, value: &Value, v: &mut View) -> Option<Vec<Outcome>> {
        if ![ROW, STRENGTH, CENTRING].contains(&id) {
            return None;
        }
        let Some(mut saved) = v.force.here().map(|h| h.saved) else { return Some(Vec::new()) };
        let before = saved;
        match (id, value) {
            (ROW, Value::Index(1)) if !saved.tested => return Some(self.start_run(v)),
            (ROW, Value::Index(i)) => {
                saved.on = *i == 1;
                let mut out = self.keep_wheel(saved, v);
                if saved.on {
                    v.force.resume();
                    out.push(self.turned_on(saved, v));
                }
                return Some(out);
            }
            (STRENGTH, Value::Number(n)) => {
                // (On the last step it is the run's until it is turned on.)
                if let Some(run) = v.force.run_mut() {
                    run.set_strength(n.round() as u8);
                    let saved = run.saved;
                    return Some(self.keep_wheel(saved, v));
                }
                saved.strength = Some((n.round() as u8).min(v.force.limits().strength));
            }
            (CENTRING, Value::Number(n)) => saved.centring = Some((n.round() as u8).min(100)),
            _ => return Some(Vec::new()),
        }
        let limits = v.force.limits();
        let first = low(limits) && before.tune_for(limits).centring == 0 && saved.tune_for(limits).centring > 0;
        let mut out = self.keep_wheel(saved, v);
        if first {
            out.push(toast("wheel", "A new force:", "the test did not try centring"));
        }
        Some(out)
    }

    /// The page's links and stop row; false: not one of them.
    pub(super) fn force_activate(&mut self, id: &str, v: &mut View) -> Option<Vec<Outcome>> {
        match id {
            TEST => Some(self.start_run(v)),
            _ => None,
        }
    }

    pub(super) fn force_listen(&mut self, on: bool, v: &mut View) {
        self.stop_listen = on;
        v.force.listen(on);
    }

    pub(super) fn is_stop_row(id: &str) -> bool {
        id == STOP
    }

    pub(super) fn default_stop(&mut self, v: &mut View) -> Vec<Outcome> {
        let Some(mut saved) = v.force.here().map(|h| h.saved) else { return Vec::new() };
        saved.stop = Stop::F10;
        self.keep_wheel(saved, v)
    }

    /// The stop step, or the page's row, waits for a key or wheel button.
    pub(super) fn wants_stop(&self) -> bool {
        self.stop_listen || self.stop_step
    }

    /// A key while the stop input is waited for.
    pub(super) fn stop_key_pressed(&mut self, c: &Pressed, v: &mut View) -> Vec<Outcome> {
        let Pressed::Key(name) = c else { return Vec::new() };
        // (Not before the push is on: the key that answered the step before
        // may bounce.)
        let early = v.force.run().is_some_and(|r| !matches!(r.push, Push::Holding(_) | Push::Rested));
        if early && !self.stop_listen {
            return Vec::new();
        }
        if name == "F10" {
            return self.stop_chosen(Stop::F10, v);
        }
        if crate::controls::key_code(name).is_some_and(Stop::menu_key) {
            return vec![toast("wheel", "Not that one:", "that key works the menus")];
        }
        if romset::bindings::RESERVED_KEYS.contains(&name.as_str()) {
            return vec![toast("wheel", "Not that one:", "reModel uses that key already")];
        }
        let Some(code) = crate::controls::key_code(name) else {
            return vec![toast("wheel", "Not that one:", "pick another key")];
        };
        let used = v.b.slots().iter().find_map(|(slot, value)| {
            let has = value.inputs().iter().any(|i| matches!(i, Input::Key(k) if k == name));
            has.then(|| v.b.label(*slot))
        });
        match used {
            Some(does) => self.ask_stop(Stop::Key(code), &does, v),
            None => self.stop_chosen(Stop::Key(code), v),
        }
    }

    /// A button of the wheel while the stop input is waited for.
    fn stop_button_pressed(&mut self, e: romset::bindings::joy::Element, v: &mut View) -> Vec<Outcome> {
        let Some(key) = v.force.here().map(|h| h.key) else { return Vec::new() };
        let used = devices::uses(v.joy, v.b).into_iter().find(|u| u.0.device == key && u.0.element == e);
        match used {
            Some(u) => self.ask_stop(Stop::Button(e), &u.2, v),
            None => self.stop_chosen(Stop::Button(e), v),
        }
    }

    fn ask_stop(&mut self, stop: Stop, does: &str, v: &mut View) -> Vec<Outcome> {
        if let Some(run) = v.force.run_mut() {
            run.rest();
        }
        // (The question has the keys and buttons until it is answered.)
        if self.stop_listen {
            self.force_listen(false, v);
        }
        let text = format!("{} is {does} in this game. Use it to stop wheel force too?", stop.name());
        self.ask = Some(super::Ask::Stop { stop, text });
        Vec::new()
    }

    pub(super) fn stop_question(text: &str) -> Question {
        Question {
            title: "Already in use".into(),
            sentence: text.into(),
            buttons: ["Pick another".into(), "Use it anyway".into()],
            safe: 0,
        }
    }

    /// The question was answered.
    pub(super) fn stop_answer(&mut self, stop: Stop, yes: bool, v: &mut View) -> Vec<Outcome> {
        if yes {
            return self.stop_chosen(stop, v);
        }
        let now = v.now;
        match v.force.run_mut() {
            Some(run) => run.again(now),
            // (The row waits again for the other one.)
            None => self.force_listen(true, v),
        }
        Vec::new()
    }

    fn stop_chosen(&mut self, stop: Stop, v: &mut View) -> Vec<Outcome> {
        if let Some(run) = v.force.run_mut() {
            run.chose(stop);
            self.stop_step = false;
            let saved = run.saved;
            // (A stop from before the test is past.)
            v.force.resume();
            return self.keep_wheel(saved, v);
        }
        self.force_listen(false, v);
        let Some(mut saved) = v.force.here().map(|h| h.saved) else { return Vec::new() };
        saved.stop = stop;
        self.keep_wheel(saved, v)
    }

    /// Once a frame.
    pub(super) fn poll_force(&mut self, v: &mut View) -> Vec<Outcome> {
        v.force.look(v.joy, v.b);
        v.force.poll_run(v.now);
        // (A wheel gone, or a wait ended some other way.)
        if self.stop_listen && v.force.here().is_none_or(|h| h.wheel.is_none()) {
            self.stop_listen = false;
        }
        if !self.stop_listen && v.force.listening() {
            v.force.listen(false);
        }
        self.offer = (self.sub == Some(super::Sub::Force)).then(|| v.force.offer());
        let mut out = Vec::new();
        if let Some(saved) = v.force.take_wipe() {
            out.extend(self.keep_wheel(saved, v));
        }
        if let Some(why) = v.force.take_ended() {
            self.stop_step = false;
            if matches!(self.ask, Some(super::Ask::Stop { .. })) {
                self.ask = None;
            }
            let on = v.force.here().is_some_and(|h| h.saved.on && h.saved.tested);
            out.push(match why {
                Ended::Unplugged if on => toast("wheel", "Unplugged:", "wheel force stays on for when it is back"),
                Ended::Unplugged => toast("wheel", "Stopped:", "the wheel was unplugged. Wheel force is off"),
                Ended::Twins => toast("wheel", "Stopped:", "two wheels of this kind are connected"),
                Ended::Stopped if v.force.stopped() => {
                    toast("wheel", "Stopped:", "wheel force is off until you turn it on again")
                }
                Ended::Stopped => toast("wheel", "Stopped:", "wheel force is left off"),
                Ended::Broken => toast("wheel", "Stopped:", "reModel had an internal error. Restart reModel"),
            });
            out.push(Outcome::Focus(STATUS.into()));
        }
        if let Some(e) = v.force.take_pressed() {
            if self.wants_stop() && self.ask.is_none() {
                out.extend(self.stop_button_pressed(e, v));
            }
        }
        self.stop_step = v.force.run().is_some_and(|r| r.stage == Stage::StopKey);
        // (The direction step's focus is where Enter raises no strength, on
        // "Push again", until a push is seen to have moved nothing: then on
        // "I felt nothing".)
        let direction = v.force.run().filter(|r| r.stage == Stage::Direction).map(|r| r.seen());
        if direction.is_some() && direction != self.direction {
            out.push(match direction {
                Some(Some(Saw::Still)) => Outcome::FocusButton(2),
                _ => Outcome::Focus(AGAIN.into()),
            });
        }
        self.direction = direction;
        out
    }

    /// Left or right at the direction step: an answer. False: not waited for.
    pub fn answer_side(&mut self, right: bool, v: &mut View) -> bool {
        let now = v.now;
        let Some(run) = v.force.run_mut().filter(|r| r.stage == Stage::Direction) else { return false };
        run.answer(Some(if right { Side::Right } else { Side::Left }), now);
        true
    }

    /// Leave the steps.
    pub(super) fn leave_run(&mut self, v: &mut View) -> Vec<Outcome> {
        // (A passed test is left with force on: said as it goes.)
        let passed = v.force.run().filter(|r| r.stage == Stage::Strength).map(|r| r.saved);
        v.force.end_run();
        self.stop_step = false;
        let mut out: Vec<Outcome> = passed.into_iter().map(|saved| self.turned_on(saved, v)).collect();
        out.push(Outcome::Focus(ROW.into()));
        out
    }

    /// The last step's "Turn it off": the pass is kept.
    fn turn_off(&mut self, v: &mut View) -> Vec<Outcome> {
        let Some(mut saved) = v.force.run().map(|r| r.saved) else { return Vec::new() };
        v.force.end_run();
        self.stop_step = false;
        saved.on = false;
        let mut out = self.keep_wheel(saved, v);
        out.push(toast("wheel", "Wheel force off:", "you turned it off. The test is kept"));
        out.push(Outcome::Focus(ROW.into()));
        out
    }

    /// One of a step's buttons, or its row.
    pub(super) fn run_button(&mut self, i: usize, v: &mut View) -> Vec<Outcome> {
        let now = v.now;
        let Some(run) = v.force.run_mut() else { return Vec::new() };
        match (run.stage.clone(), i) {
            (Stage::Before, 0) => run.go_on(now),
            (Stage::Direction, 0) => run.answer(Some(Side::Left), now),
            (Stage::Direction, 1) => run.answer(Some(Side::Right), now),
            (Stage::Direction, 2) => run.answer(None, now),
            (Stage::StopKey, 1) => run.again(now),
            (Stage::Strength, 0) => run.try_it(now),
            (Stage::Strength, 2) => return self.turn_off(v),
            (Stage::Strength, 1) => {
                let Some(saved) = v.force.finish_run() else { return Vec::new() };
                let mut out = self.keep_wheel(saved, v);
                out.push(self.turned_on(saved, v));
                out.push(Outcome::Focus(STATUS.into()));
                return out;
            }
            (Stage::Failed(_), 0) => {
                v.force.end_run();
                return self.start_run(v);
            }
            _ => return self.leave_run(v),
        }
        Vec::new()
    }

    /// The row "Push again".
    pub(super) fn push_again(&mut self, id: &str, v: &mut View) -> bool {
        if id != AGAIN {
            return false;
        }
        let now = v.now;
        if let Some(run) = v.force.run_mut() {
            run.again(now);
        }
        true
    }

    /// The step shown now.
    pub(super) fn run_steps(&self, v: &View) -> Option<Steps> {
        let run = v.force.run()?;
        let mut s = Steps {
            back: StepBack::Leave,
            heading: "Set up".into(),
            steps: STEP_NAMES.map(String::from).to_vec(),
            at: run.at(),
            who: run.name.clone(),
            aside: format!("{} stops the force", stop_names(run.saved.stop)),
            ..Steps::default()
        };
        let secs = |until: std::time::Instant| until.saturating_duration_since(v.now).as_secs_f32().ceil().max(1.0);
        let pushes = match run.push {
            Push::Warning(until) => Some(format!(
                "Hands back on the wheel: it pushes in {:.0} of {} seconds.",
                secs(until),
                WARNING.as_secs()
            )),
            Push::Pushing { .. } => Some("The wheel is pushing.".to_string()),
            _ => None,
        };
        // (Said of what is playing now, as it would be sent.)
        let playing = match (run.push, run.pushing()) {
            (Push::Pushing { .. } | Push::Holding(_), Some((side, level))) => {
                if side == Side::Left {
                    -level
                } else {
                    level
                }
            }
            _ => 0.0,
        };
        let meters = StepBlock::Meters(meter(playing));
        let found = |rows: Vec<Entry>| StepBlock::Rows(Group::new("Found so far", rows));
        let buttons = |b: &[&str]| b.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        match &run.stage {
            Stage::Before => {
                s.prompt = "The wheel will move by itself".into();
                s.lead = if run.ready() {
                    format!(
                        "Two short pushes, starting at 10% of this wheel's strength and never over {}. Each comes \
                         {} seconds after a warning.",
                        percent(PULSE_MAX),
                        WARNING.as_secs()
                    )
                } else {
                    "Opening the wheel. Go on works once it is open.".into()
                };
                let rules = [
                    "Both hands on the rim",
                    "Thumbs outside the spokes",
                    "Nothing hanging from the wheel",
                    "Children and pets well clear",
                    "F10 stops it, here and in games",
                ];
                let rules = rules.iter().enumerate().map(|(i, t)| info(&format!("rule{i}"), t, "")).collect();
                let offers = match v.force.probed() {
                    Some(c) if c.spring => "Constant force, spring",
                    Some(c) if c.autocentre => "Constant force, autocentre",
                    Some(_) => "Constant force",
                    None => "",
                };
                let mut wheel = vec![
                    info("name", "Name", &run.name),
                    info("kind", "Kind", "Gear or belt drive"),
                    info("offers", "Offers", offers),
                    info(
                        "most",
                        "Most reModel will send",
                        &format!("{} of its strength", percent(v.force.limits().total)),
                    ),
                ];
                if v.force.own_pull() {
                    wheel.push(info("own", "Its own centring", "May still pull"));
                }
                s.columns = vec![
                    vec![StepBlock::Rows(Group::new("Before you go on", rules))],
                    vec![StepBlock::Rows(Group::new("This wheel", wheel))],
                ];
                s.buttons = buttons(&["Go on", "Not now"]);
                s.note = LEAVING.into();
                s.also = vec![("Any wheel button", "Go on")];
            }
            Stage::Direction => {
                let test = run.test();
                let first = test.first();
                let second = first.is_some();
                s.prompt = match (&run.push, second) {
                    (Push::Asking { .. }, false) => "Which way did the wheel push?",
                    (Push::Asking { .. }, true) => "And this one?",
                    _ => "Hands back on the wheel",
                }
                .into();
                // (On Windows turning the wheel answers nothing.)
                let ask = if run.turns {
                    "Turn the wheel that way and hold it, or press ← or →. Any button on the wheel pushes again."
                } else {
                    "Press ← or →, or use the buttons below. Any button on the wheel pushes again."
                };
                s.warn = first == Some(Side::Right);
                // (Only where a turn answers.)
                let why = "Bring the wheel back to the middle, then turn it.";
                let unsent = "That push was not sent to the wheel. It comes again.";
                let top = test.level() >= PULSE_MAX;
                let told = run.seen().and_then(|seen| match seen {
                    Saw::Moved => None,
                    Saw::Unread => Some(
                        "reModel can't see the wheel's position. Say which way it pushed, or choose I felt nothing.",
                    ),
                    Saw::Still if run.repeated => Some(
                        "reModel saw no movement. Press a wheel button again for a stronger push, or choose I felt \
                         nothing.",
                    ),
                    Saw::Still if top => {
                        Some("reModel saw no movement. If you felt none either, choose I felt nothing.")
                    }
                    Saw::Still => Some(
                        "reModel saw no movement. If you felt none either, choose I felt nothing: the next push is \
                         stronger.",
                    ),
                });
                s.lead = match pushes {
                    Some(p) if run.unsent => format!("{unsent} {p}"),
                    Some(p) if run.uncounted => format!("{why} {p}"),
                    Some(p) => p,
                    None if run.uncounted => why.into(),
                    None if told.is_some() => told.unwrap_or_default().into(),
                    None if s.warn => "The first push went right, not left, so this wheel may be reversed. This one \
                                       is the other way: say which way it really goes."
                        .into(),
                    None => ask.into(),
                };
                let went = match first {
                    None => "waiting",
                    Some(Side::Left) => "went left",
                    Some(Side::Right) => "went right: reversed",
                };
                let again = Row::action(AGAIN, "Push again", "", false).help("The same push once more.");
                s.columns = vec![
                    vec![meters, StepBlock::Rows(Group::new("", vec![Entry::Row(again)]))],
                    vec![found(vec![
                        info("first", "First push", went),
                        info("second", "Second push", if second { "waiting" } else { "" }),
                        info("level", "Strength of this push", &percent(test.level())),
                    ])],
                ];
                s.buttons = buttons(&["It went left", "It went right", "I felt nothing"]);
                s.note = LEAVING.into();
                s.arrows = Some("Answer");
                // (What a wheel button does, as [`FirstRun::wheel_pressed`].)
                s.also = match (run.seen(), run.repeated) {
                    (Some(Saw::Still), true) => vec![("Any wheel button", "Stronger push")],
                    (Some(Saw::Unread), true) => Vec::new(),
                    _ => vec![("Any wheel button", "Push again")],
                };
                if run.turns {
                    s.also.insert(0, ("Turn the wheel", "Answer"));
                }
            }
            Stage::StopKey => {
                s.prompt = "Press the key or wheel button you want for stopping".into();
                s.lead = match run.push {
                    Push::Warning(until) => format!(
                        "Hands back on the wheel: it starts pushing gently to the left in {:.0} seconds.",
                        secs(until)
                    ),
                    Push::Rested => "The push has ended. Press the key or button, or push again.".into(),
                    _ => "The wheel is pushing gently to the left now. Press it once and feel it let go. F10 always \
                          stops it too."
                        .into(),
                };
                let went = if run.saved.invert { "reversed, and put right" } else { "left is left, right is right" };
                s.columns = vec![
                    vec![meters],
                    vec![found(vec![info("direction", "Direction", went), info("stopkey", "Stop key", "waiting")])],
                ];
                s.buttons =
                    buttons(if run.push == Push::Rested { &["Stop here", "Push again"] } else { &["Stop here"] });
                s.note = format!("A wheel button or a keyboard key will do. {LEAVING}");
                s.also = vec![("Key or wheel button", "Stops the force")];
                s.aside = String::new();
            }
            Stage::Strength => {
                s.prompt = "How strong should it be?".into();
                s.lead = pushes.unwrap_or_else(|| {
                    let limits = v.force.limits();
                    if low(limits) {
                        return format!(
                            "Try it pushes left, then right. It starts at {}%: raise it a little at a time; {}% is \
                             the most.",
                            limits.default, limits.strength
                        );
                    }
                    format!(
                        "Try it pushes left, then right, at this strength, but never over {}. {}% suits most; {}% \
                         is the most for this kind of wheel.",
                        percent(PULSE_MAX),
                        v.force.limits().default,
                        v.force.limits().strength
                    )
                });
                let went = if run.saved.invert { "reversed, and put right" } else { "left is left, right is right" };
                let chosen = format!("{}, pressed", run.saved.stop.name());
                s.prompt = "Wheel force is on. How strong?".into();
                s.columns = vec![
                    vec![
                        StepBlock::Rows(Group::new("Set it", vec![Entry::Row(strength(run.saved, v.force.limits()))])),
                        meters,
                    ],
                    vec![found(vec![
                        info("direction", "Direction", went),
                        info("stopkey", "Stop key", &chosen),
                        info("force", "Wheel force", "On"),
                    ])],
                ];
                s.buttons = buttons(&["Try it", "Keep it on", "Turn it off"]);
                s.note = "The test is passed: leaving now keeps wheel force on. Wheel buttons try it.".into();
                s.also = vec![("Any wheel button", "Try it")];
            }
            Stage::Failed(why) => {
                // (A passed test is not undone by what went wrong after it.)
                let passed = run.saved.tested;
                let held = v.force.status().held.is_some() || v.force.held_off();
                s.prompt = if passed { "The wheel stopped answering" } else { "The test did not pass" }.into();
                s.lead = match (passed, held) {
                    (false, _) => format!("{why} Wheel force stays off."),
                    (true, true) => format!("{why} Wheel force is off until reModel is restarted."),
                    (true, false) => format!("{why} The test is passed: wheel force stays on."),
                };
                s.warn = true;
                let (way, force) = match (passed, held) {
                    (false, _) => ("not found", "Off, not tested"),
                    (true, true) => ("found", "Off until restart"),
                    (true, false) => ("found", "On"),
                };
                let so_far = vec![info("direction", "Direction", way), info("force", "Wheel force", force)];
                s.columns = vec![vec![found(so_far)]];
                if run.unmoved {
                    let lines = what_to_check(v.force.system());
                    let check = lines.iter().enumerate();
                    let check = check.map(|(i, t)| info(&format!("check{i}"), t, "")).collect();
                    s.columns.push(vec![StepBlock::Rows(Group::new("What to check", check))]);
                }
                s.buttons = buttons(&["Start again", "Stop here"]);
                s.note = if passed { LEAVING_PASSED } else { "Nothing was turned on." }.into();
                s.aside = String::new();
            }
        }
        Some(s)
    }
}

fn stop_names(stop: Stop) -> String {
    match stop {
        Stop::F10 => "F10".into(),
        other => format!("{} or F10", other.name()),
    }
}
