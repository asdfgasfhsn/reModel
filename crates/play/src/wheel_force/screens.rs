//! What the screens ask of [`Force`]: the wheel that steers, whether it can
//! have force, the first run and the stop input.

use super::engine::Limits;
use super::output::{Failed, Output};
use super::run::{At, FirstRun, Push, Stage};
use super::{bound, classify, classify_on, counted, Backend, Caps, Cause, Force, Refusal, Saved, Steering, Stop};
use crate::joy::Joy;
use romset::bindings::joy::{DeviceKey, Element, ElementKind};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Instant;
use winit::keyboard::KeyCode;

/// The wheel bound to the steering, connected or not.
#[derive(Clone, Debug)]
pub struct Here {
    pub key: DeviceKey,
    pub saved: Saved,
    /// None: not connected.
    pub wheel: Option<Steering>,
}

/// Why a wheel cannot have force.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// An internal error: restart reModel.
    Broken,
    /// Linux and Windows only.
    System,
    Model(Refusal),
    Twins,
    Uncalibrated,
    /// Its turning range was neither measured nor read.
    Range,
    /// Windows: the steering is not on the axis that is read for it.
    NotX,
    /// Its driver offers no constant force.
    NoForce,
    /// The system would not open it.
    Open(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    /// None: not looked yet.
    Ready(Option<Caps>),
    NotConnected,
    Not(Why),
}

/// Why the first run ended by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// An internal error.
    Broken,
    Unplugged,
    Twins,
    /// Its turning range is no longer known.
    Range,
    /// The stop input, or F10.
    Stopped,
}

type Probe = mpsc::Receiver<Result<Caps, String>>;

/// A wheel asked what it offers: its path, the answer's channel, the answer.
type Asked = (PathBuf, Option<Probe>, Option<Result<Caps, String>>);

pub struct Screens {
    pub(super) run: Option<FirstRun>,
    here: Option<Here>,
    /// Each pad's event device.
    paths: BTreeMap<usize, PathBuf>,
    /// The wheel opened to see what it offers: what, or why not.
    probe: Option<Asked>,
    ended: Option<Ended>,
    /// A wheel button pressed at the stop step, for the screen to judge.
    pressed: Option<Element>,
    /// The page waits for a wheel button for the stop input.
    listening: bool,
    /// What the run's settings were when last handed over to be kept.
    written: Option<Saved>,
    /// The system, as `std::env::consts::OS` names it.
    os: &'static str,
}

impl Default for Screens {
    fn default() -> Self {
        Screens {
            run: None,
            here: None,
            paths: BTreeMap::new(),
            probe: None,
            ended: None,
            pressed: None,
            listening: false,
            written: None,
            // (The shared tests see Linux's pages on every system, and ask
            // for another's where they mean it.)
            os: if cfg!(test) { "linux" } else { std::env::consts::OS },
        }
    }
}

impl Force {
    /// Where each connected pad's event device is.
    pub fn set_paths(&mut self, paths: BTreeMap<usize, PathBuf>) {
        self.screens.paths = paths;
    }

    /// Find the wheel `b` steers with.
    pub fn look(&mut self, joy: &Joy, b: &romset::Bindings) {
        self.screens.here = match bound(joy, b) {
            Some((key, id, mut s)) => {
                s.path = self.screens.paths.get(&id).cloned();
                Some(Here { key, saved: s.saved, wheel: Some(s) })
            }
            None => b.controls().analogs.iter().position(|a| a.steering).and_then(|i| {
                let t = b.joy_for(romset::bindings::Slot::Axis(i)).iter().find(|t| !t.element.is_pad())?;
                Some(Here { key: t.device, saved: joy.wheel_pass(t), wheel: None })
            }),
        };
    }

    /// The wheel's settings were just changed.
    pub fn kept(&mut self, saved: Saved) {
        // (A game under the menu has its new stop input at once.)
        let id = self.screens.here.as_ref().and_then(|h| h.wheel.as_ref()).map(|w| w.id);
        if let Some(w) = self.playing.as_mut().and_then(|p| p.wheel.as_mut()).filter(|w| Some(w.0) == id) {
            w.1 = saved.stop;
        }
        if let Some(h) = &mut self.screens.here {
            h.saved = saved;
            if let Some(w) = &mut h.wheel {
                w.saved = saved;
            }
        }
    }

    pub fn here(&self) -> Option<&Here> {
        self.screens.here.as_ref()
    }

    /// Whether the wheel found can have force.
    pub fn offer(&mut self) -> Offer {
        if self.broken() {
            return Offer::Not(Why::Broken);
        }
        if !matches!(self.screens.os, "linux" | "windows") {
            return Offer::Not(Why::System);
        }
        let Some(s) = self.screens.here.as_ref().and_then(|h| h.wheel.clone()) else {
            self.screens.probe = None;
            return Offer::NotConnected;
        };
        if let Err(e) = classify_on(s.usb, self.screens.os == "windows") {
            return Offer::Not(Why::Model(e));
        }
        if s.twins {
            return Offer::Not(Why::Twins);
        }
        if !s.calibrated {
            return Offer::Not(Why::Uncalibrated);
        }
        if s.not_x(self.screens.os == "windows") {
            return Offer::Not(Why::NotX);
        }
        if super::range_unknown(&s) {
            return Offer::Not(Why::Range);
        }
        let Some(path) = s.path.clone() else { return Offer::NotConnected };
        if self.screens.probe.as_ref().is_none_or(|p| p.0 != path) {
            // (Opening can block: on a thread of its own. Nothing is written.)
            let open = counted((self.open)(&path, s.usb.unwrap_or_default()), &self.busy);
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || tx.send(open().map(|b: Box<dyn Backend>| b.caps())));
            self.screens.probe = Some((path, Some(rx), None));
        }
        let Some((_, rx, got)) = &mut self.screens.probe else { return Offer::Ready(None) };
        if let Some(found) = rx.as_ref().and_then(|r| r.try_recv().ok()) {
            match &found {
                Ok(c) => println!(
                    "wheel force   looked at the wheel: constant force {}, {} effects",
                    if c.constant { "yes" } else { "no" },
                    c.effects
                ),
                Err(e) => println!("wheel force   looked at the wheel: {e}"),
            }
            (*got, *rx) = (Some(found), None);
        }
        match got {
            None => Offer::Ready(None),
            Some(Ok(c)) if c.constant && c.effects > 0 => Offer::Ready(Some(*c)),
            Some(Ok(_)) => Offer::Not(Why::NoForce),
            Some(Err(e)) => Offer::Not(Why::Open(e.clone())),
        }
    }

    /// What the wheel was found to offer, once looked.
    pub fn probed(&self) -> Option<Caps> {
        self.screens.probe.as_ref().and_then(|p| p.2.as_ref()?.as_ref().ok().copied())
    }

    /// Tests: the wheel is still being asked what it offers.
    #[cfg(test)]
    pub fn probing(&self) -> bool {
        self.screens.probe.as_ref().is_some_and(|p| p.2.is_none())
    }

    /// The page waits (or no longer) for a wheel button.
    pub fn listen(&mut self, on: bool) {
        self.screens.listening = on;
        self.screens.pressed = None;
    }

    /// Whether the page waits for a wheel button.
    pub fn listening(&self) -> bool {
        self.screens.listening
    }

    /// The page was opened: a wheel that would not open is looked at again
    /// (the player may have put it right).
    pub fn look_again(&mut self) {
        self.screens.probe = None;
        self.forget_failure();
    }

    /// The system, for the pages' words.
    pub fn system(&self) -> &'static str {
        self.screens.os
    }

    /// The most sent on this system.
    pub fn limits(&self) -> Limits {
        Limits::default()
    }

    /// The gallery and the tests show the other systems.
    #[cfg(test)]
    pub fn on_system(&mut self, os: &'static str) {
        self.screens.os = os;
    }

    pub fn run(&self) -> Option<&FirstRun> {
        self.screens.run.as_ref()
    }

    pub fn run_mut(&mut self) -> Option<&mut FirstRun> {
        self.screens.run.as_mut()
    }

    /// Start the first run on the wheel found. What it wipes is kept only
    /// once it goes past its first screen: [`Force::take_unsaved`].
    pub fn begin(&mut self) {
        if self.broken() {
            return;
        }
        let Offer::Ready(_) = self.offer() else { return };
        let _ = self.begin_on();
    }

    fn begin_on(&mut self) -> Option<()> {
        let s = self.screens.here.as_ref()?.wheel.clone()?;
        let (driver, path, usb) = (classify(s.usb).ok()?, s.path.clone()?, s.usb?);
        let mut saved = s.saved;
        (saved.on, saved.tested) = (false, false);
        saved.reversed = s.axis.map(|a| a.inverted);
        // (A game under the menu gives the wheel up.)
        if let Some(p) = &mut self.playing {
            (p.out, p.on) = (None, None);
        }
        // (A new test: an older release's settings must not stay, but a
        // strength the player chose does.)
        saved.strength = saved.chosen_strength(self.screens.os == "windows");
        saved.strength_auto = saved.strength.map(|_| false);
        // (Killed during the test, autocentre is put back at the next start;
        // a restore still going is let finish first.)
        let marker = self.marker(usb);
        let (open, restoring) = (counted((self.open)(&path, usb), &self.busy), self.restoring.take());
        let open = move || {
            if let Some(r) = restoring {
                let _ = r.join();
            }
            open()
        };
        let out = Output::start(open, driver, saved.tune(), marker);
        let focused = self.focused;
        out.tell(|i| i.unfocused = !focused);
        (self.screens.ended, self.screens.pressed) = (None, None);
        let mut run = FirstRun::new(out, usb, path, s.name, saved);
        run.turns = self.screens.os != "windows";
        self.screens.run = Some(run);
        self.screens.written = None;
        Some(())
    }

    /// The run's settings, where they have changed and are to be kept: once
    /// the test is under way, off and untested in place of an earlier pass (a
    /// test left on its first screen changes nothing); once passed, on.
    pub fn take_unsaved(&mut self) -> Option<Saved> {
        let run = self.screens.run.as_ref().filter(|r| r.stage != Stage::Before)?;
        let saved = run.saved;
        (self.screens.written.replace(saved) != Some(saved)).then_some(saved)
    }

    pub fn end_run(&mut self) {
        self.screens.run = None;
        self.screens.pressed = None;
    }

    /// The player is quitting, its window still there: on Windows, where the
    /// wheel is held for that window, every device thread is finished first,
    /// within [`super::SHUT_WITHIN`].
    pub fn shutdown(&mut self) {
        if self.screens.os != "windows" {
            return;
        }
        // (The waits below and each output's own are all within this.)
        let end = Instant::now() + super::SHUT_WITHIN;
        self.end_run();
        self.screens.probe = None;
        self.playing = None;
        while self.busy.load(Ordering::SeqCst) > 0 && Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        if self.busy.load(Ordering::SeqCst) > 0 {
            println!("wheel force   a device thread did not finish in time");
        }
    }

    /// Whether the wheel may pull by itself beside what is sent.
    pub fn own_pull(&self) -> bool {
        let run = self.screens.run.as_ref().and_then(|r| r.caps());
        [run, self.status.caps, self.probed()].into_iter().flatten().any(|c| c.own_pull)
    }

    /// The last step's "Turn wheel force on": what to keep.
    pub fn finish_run(&mut self) -> Option<Saved> {
        let saved = self.screens.run.take()?.finish()?;
        // (Turned on anew: a stop from before is past.)
        self.resume();
        self.kept(saved);
        Some(saved)
    }

    /// The last frame's state as a stop or an error would leave it.
    #[cfg(test)]
    pub fn set_stopped(&mut self, held: Option<Cause>, state: super::State) {
        (self.held, self.status.held, self.status.state) = (held, held, state);
    }

    /// The last frame's state with a wheel that would not open, or cut.
    #[cfg(test)]
    pub fn set_reported(&mut self, failed: Option<String>, cut: Option<super::Cut>) {
        (self.status.failed, self.status.cut) = (failed, cut);
    }

    /// Once a frame while the screens are up, after [`Force::look`].
    pub fn poll_run(&mut self, now: Instant) {
        let Some(run) = &mut self.screens.run else { return };
        let wheel = self.screens.here.as_ref().and_then(|h| h.wheel.as_ref());
        let Some(s) = wheel.filter(|s| s.path.as_ref() == Some(&run.path) && s.usb == Some(run.usb)) else {
            return self.ended(Ended::Unplugged);
        };
        if s.twins {
            return self.ended(Ended::Twins);
        }
        if super::range_unknown(s) {
            return self.ended(Ended::Range);
        }
        if matches!(run.stage, Stage::Failed(_)) {
            return;
        }
        let at = At { degrees: s.degrees(), wide: s.wide_degrees(), position: s.position };
        match run.poll(now, at, self.focused) {
            Ok(()) => {}
            Err(Failed::Gone) => self.ended(Ended::Unplugged),
            Err(Failed::Open(e)) => run.fail(format!("The wheel could not be opened: {e}.")),
            Err(Failed::Panic) => {
                (self.held, self.broken) = (Some(Cause::Error), true);
                self.ended(Ended::Broken);
            }
            Err(Failed::Unsafe(why)) => {
                run.fail(format!("Wheel force is off: {why}."));
                self.held = Some(Cause::Error);
            }
            Err(Failed::Upload(e)) => {
                run.fail(format!("The wheel refused a command: {e}."));
                self.held = Some(Cause::Error);
            }
        }
    }

    fn ended(&mut self, why: Ended) {
        println!("wheel force   test ended: {why:?}");
        self.end_run();
        self.screens.ended = Some(why);
    }

    pub fn take_ended(&mut self) -> Option<Ended> {
        self.screens.ended.take()
    }

    /// The wheel button pressed at the stop step.
    pub fn take_pressed(&mut self) -> Option<Element> {
        self.screens.pressed.take()
    }

    /// The stop input in force now, beside F10.
    pub fn stop_input(&self) -> Stop {
        let played = self.playing.as_ref().and_then(|p| p.wheel).map(|w| w.1);
        let run = self.screens.run.as_ref().map(|r| r.saved.stop);
        run.or(played).or(self.screens.here.as_ref().map(|h| h.saved.stop)).unwrap_or_default()
    }

    /// Whether `code` stops the force now: F10, or the player's own key. (At
    /// the stop step the screen takes it, as the practice of it.)
    pub fn stops(&self, code: KeyCode) -> bool {
        if let Some(run) = &self.screens.run {
            if run.stage == Stage::StopKey {
                return false;
            }
        }
        code == super::STOP_KEY || self.stop_input() == Stop::Key(code)
    }

    /// The force is stopped until the player turns it on again: by the stop key
    /// or button, or as the wheel ran away.
    pub fn stopped(&self) -> bool {
        matches!(self.held, Some(Cause::Key | Cause::Runaway)) && !self.broken()
    }

    /// The direction step waits to be told which way the wheel went.
    pub fn asks_side(&self) -> bool {
        self.screens.run.as_ref().is_some_and(|r| r.stage == Stage::Direction && matches!(r.push, Push::Asking { .. }))
    }

    /// F10 or the player's stop key went down, with [`Force::live`] or a run:
    /// stop at once.
    pub fn stop_pressed(&mut self, by: Stop) {
        if let Some(run) = &mut self.screens.run {
            // (Past the test a stop ends what is pushing and no more: a press
            // on these screens must not leave the wheel dead in the next race.)
            if run.saved.tested && !matches!(run.stage, Stage::Failed(_)) {
                run.hush();
            } else {
                self.ended(Ended::Stopped);
            }
        } else {
            self.stop_by(by);
        }
    }

    /// A button or axis of a named device changed: the stop button, and the
    /// buttons the first run takes.
    pub fn input(&mut self, id: usize, e: Element, value: f32, now: Instant) {
        if e.kind != ElementKind::Button || value <= 0.5 {
            return;
        }
        let here = self.screens.here.as_ref().and_then(|h| h.wheel.as_ref()).is_some_and(|w| w.id == id);
        let is_stop = self.playing.as_ref().is_some_and(|p| p.wheel == Some((id, Stop::Button(e))));
        let live = self.live() && self.held.is_none();
        let Some(run) = &mut self.screens.run else {
            // (The stop button wins while there is force to stop, whatever
            // else waits for a button.)
            if is_stop && live {
                self.stop_by(Stop::Button(e));
            } else if self.screens.listening && here {
                self.screens.pressed = Some(e);
            }
            return;
        };
        if !here {
            return;
        }
        let stops = run.saved.stop == Stop::Button(e);
        match run.stage {
            Stage::Before => run.go_on(now),
            Stage::Direction if stops => self.ended(Ended::Stopped),
            Stage::Direction => run.wheel_pressed(now),
            // (Not before the push is on, as for a key.)
            Stage::StopKey if matches!(run.push, Push::Holding(_) | Push::Rested) => self.screens.pressed = Some(e),
            Stage::StopKey => {}
            Stage::Strength if stops => run.hush(),
            Stage::Strength => run.try_it(now),
            Stage::Failed(_) => {}
        }
    }
}
