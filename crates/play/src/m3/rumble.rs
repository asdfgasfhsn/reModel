//! A Model 3 set's rumble (docs/force-feedback.md, "Model 3"; docs/play.md,
//! "Rumble"): the Model 2 player's stage 1, fed from this board.
//!
//! The bytes: the board model's thread switches the bus's tap
//! (`model3::bus::Bus::ff_tap`, the drive board's port `0xF004_0010`) on
//! while the player wants it ([`Feed::before`]), and after each of the
//! real machine's frames hands that frame's bytes to the window
//! ([`Feed::after`]). Run-ahead's shadow has no tap: the rumble is the real
//! machine's, as the sound is, never a frame ahead run on a guess of the
//! controls, so no command is felt twice or felt for a frame that is
//! thrown away; it comes as many frames after the picture as run-ahead
//! is set to (none with it off).
//!
//! The rest is the Model 2 player's: the window (`Play::m3_ff`, main.rs)
//! takes the frames at each wake ([`Session::ff_poll`]) and gives them,
//! one game frame at a time, to `ff::Run` ([`drive`]), on the same gilrs,
//! pad and settings (`force_feedback`, `ff_gain`), with the same log and
//! Test rumble. The bumps and the ground the game keeps in its RAM
//! (`romset::games::bumps`, `ground`) go with each frame's bytes
//! ([`Frame::ram`]). Stopped with the menu open, in photo mode and operator
//! mode, on a reset or a load, a pad going away, and as the set is left.
//! A set's bytes decode by its protocol (`romset::games::m3_force_feedback`);
//! a set with none has no rumble and no Rumble tab.

use super::Session;
use crate::ff;
use gilrs::{GamepadId, Gilrs};
use model3::inputs::DIAL_COUNT;
use model3::Machine;
use romset::ground::Word;
use romset::signal_port::SignalPort;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Frames of bytes kept for the window at most (two seconds): past it the
/// oldest go (a window that has not woken for that long is not playing).
pub(super) const FEED_MOST: usize = 120;

/// One frame of the real machine, as the window's side takes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub number: u64,
    /// The bytes the game sent its drive board.
    pub bytes: Vec<u8>,
    /// The dials and the ports of switches, to tell whether anyone is there
    /// (`wheel_force::Presence`).
    pub dials: [u8; DIAL_COUNT],
    pub buttons: [u8; 4],
    /// The game's words asked for ([`Feed::set_words`]) as the frame left them.
    pub ram: Vec<(Word, u32)>,
}

impl Frame {
    /// A word of the game's RAM, if it is one of those asked for: what
    /// `bus.peek` is to the Model 2 player's `ff_frame`.
    pub fn peek(&self, at: u32, size: usize) -> Option<u32> {
        self.ram.iter().find(|(w, _)| *w == (at, size as u8)).map(|w| w.1)
    }
}

/// A word as the game's PowerPC reads it.
fn read(bus: &model3::bus::Bus, (at, size): Word) -> Option<u32> {
    Some(bus.signal_ram(at, size as usize)?.iter().fold(0, |v, &b| v << 8 | u32::from(b)))
}

/// Between the board model's thread and the window.
#[derive(Default)]
pub(super) struct Feed {
    /// The player wants the bytes.
    on: AtomicBool,
    /// Each frame run with the tap on, oldest first.
    frames: Mutex<VecDeque<Frame>>,
    /// The words read for each (the window can't look: the machine is the
    /// board model's).
    words: Mutex<Vec<Word>>,
    /// The game was reset or a state loaded since the window last looked:
    /// what it asked of the motors before is over.
    restarted: AtomicBool,
    /// The set's rumble is in its lamps byte (`FfProtocol::in_lamp_byte`):
    /// each frame hands that byte on, as the Model 2 player's `ff_frame`
    /// hands on its lamp byte, in place of the tap's bytes.
    lamps: AtomicBool,
}

impl Feed {
    /// The window: the bytes wanted or not (off: those kept go).
    pub(super) fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
        if !on {
            self.frames.lock().unwrap().clear();
        }
    }

    /// The set's protocol reads the lamps byte, not the drive board's port.
    pub(super) fn set_lamps(&self, lamps: bool) {
        self.lamps.store(lamps, Ordering::Relaxed);
    }

    /// The words of the game's RAM each frame is to have.
    pub(super) fn set_words(&self, words: Vec<Word>) {
        *self.words.lock().unwrap() = words;
    }

    /// The board model, before a frame of the real machine `m` (a reset's
    /// new machine too): its tap on or off as wanted.
    pub(super) fn before(&self, m: &mut Machine) {
        if self.on.load(Ordering::Relaxed) {
            m.bus.ff_tap.get_or_insert_with(Vec::new);
        } else {
            m.bus.ff_tap = None;
        }
    }

    /// The board model, after the frame: its bytes for the window (a frame
    /// with none too: a pulse counts down by frames).
    pub(super) fn after(&self, m: &mut Machine) {
        let Some(tap) = m.bus.ff_tap.as_mut() else { return };
        let tapped = tap.drain(..).map(|(_, _, byte)| byte).collect();
        let bytes = if self.lamps.load(Ordering::Relaxed) { vec![m.bus.inputs.lamps] } else { tapped };
        let words = self.words.lock().unwrap();
        let ram = words.iter().filter_map(|&w| Some((w, read(&m.bus, w)?))).collect();
        let mut q = self.frames.lock().unwrap();
        if q.len() >= FEED_MOST {
            q.pop_front();
        }
        let i = &m.bus.inputs;
        // (Not the second port: another board answers there in some sets.)
        let buttons = [i.cabinet, i.board, i.first, 0];
        q.push_back(Frame { number: m.frames, bytes, dials: i.dials, buttons, ram });
    }

    /// The board model: the game was reset or a state loaded.
    pub(super) fn restart(&self) {
        self.frames.lock().unwrap().clear();
        self.restarted.store(true, Ordering::Relaxed);
    }

    fn take(&self) -> (Vec<Frame>, bool) {
        let frames = self.frames.lock().unwrap().drain(..).collect();
        (frames, self.restarted.swap(false, Ordering::Relaxed))
    }
}

/// What the window has to do with the rumble at a wake.
#[derive(Debug, Default, PartialEq)]
pub struct Poll {
    /// The game frames run since the last.
    pub frames: Vec<Frame>,
    /// Stop the motors and forget what the game asked (before the frames).
    pub stop: bool,
    /// Because the game was reset or a state loaded.
    pub restarted: bool,
    /// Test rumble asked for on the Rumble tab, at this strength (`None`:
    /// auto).
    pub test: Option<Option<u8>>,
}

/// One wake's rumble: stop first if asked, then each frame in turn, as
/// the Model 2 player's `ff_frame` does a frame (`log`: a frame that sent
/// bytes, a bump or the ground under it, as `--ff-log` writes it). The
/// motors after the last frame.
pub fn drive(
    run: &mut ff::Run,
    poll: &Poll,
    mut host: Option<&mut Gilrs>,
    pad: Option<GamepadId>,
    mut log: impl FnMut(&Frame, &ff::Step, &str, &str),
) -> ff::Motors {
    if poll.stop {
        run.stop();
    }
    let mut motors = ff::Motors::OFF;
    for frame in &poll.frames {
        run.read_ground(|at, n| frame.peek(at, n));
        let bump = run.bump(|at, n| frame.peek(at, n));
        // (Not its wheel: it is for a force's jolts, and no set here has any
        // that count, `romset::Bumps::jolts`.)
        let (step, sink) = run.frame(host.as_deref_mut(), pad, &frame.bytes, bump, 0.0);
        motors = step.motors;
        let ground = run.ground_note();
        if !(frame.bytes.is_empty() && bump.is_none() && ground.is_empty()) {
            log(frame, &step, sink, &ground);
        }
    }
    motors
}

/// Whether the game is held for the player (the menu, photo mode, operator
/// mode, paused): no rumble then.
fn quiet(menu: bool, photo: bool, operator: bool, paused: bool) -> bool {
    menu || photo || operator || paused
}

impl Session {
    /// The set's force feedback protocol: None, not decoded (no rumble).
    pub fn ff_protocol(&self) -> Option<romset::FfProtocol> {
        self.ff_protocol
    }

    /// The set's rumble settings now: `force_feedback`, `ff_gain`.
    pub fn ff_settings(&self) -> (ff::Mode, Option<u8>) {
        (self.values.force_feedback, self.values.ff_gain)
    }

    /// `--ff-log`'s file.
    pub fn ff_log_file(&self) -> Option<&Path> {
        self.args.ff_log.as_deref()
    }

    /// The board model's tap on or off.
    pub fn ff_tap(&self, on: bool) {
        self.shared.ff.set_on(on);
    }

    /// What the rumble is to do now: the frames run since the last poll
    /// (none while the game is held for the player), whether to stop, and
    /// a Test rumble asked for.
    pub fn ff_poll(&mut self) -> Poll {
        let held = quiet(
            self.menu.open,
            self.photo.is_some(),
            self.operator.is_some(),
            self.shared.paused.load(Ordering::Relaxed),
        );
        let (frames, restarted) = self.shared.ff.take();
        let stop = held || restarted || std::mem::take(&mut self.ff_stop);
        Poll { frames: if held { Vec::new() } else { frames }, stop, restarted, test: self.ff_test.take() }
    }

    /// The pad that drives the cabinet, and so gets its rumble, as on a
    /// Model 2 game (`Play::ff_pad`, `players::Players::rumble_for`): player
    /// 1's own with players set, else the one chosen, else the pad in use.
    pub fn ff_pad(&self) -> Option<GamepadId> {
        self.who.rumble_for(&self.seating.ctx(), self.pad)
    }

    /// Where each pedal is in frame `f`, and where it rests.
    pub fn ff_pedals(&self, f: &Frame) -> Vec<(u8, u8)> {
        let pedal = |c: &super::Control| match c.kind {
            model3::controls::Kind::Pedal(dial, rest, _) => Some((f.dials[dial], rest)),
            _ => None,
        };
        self.controls.iter().filter_map(pedal).collect()
    }

    /// The wheel that steers the game, for its force.
    pub fn ff_steering(&self, gilrs: Option<&Gilrs>) -> Option<crate::wheel_force::Steering> {
        let (_, mut s) = crate::wheel_force::find(&self.joy, &self.bindings, gilrs?)?;
        s.lock = self.values.wheel.lock;
        Some(s)
    }

    /// Whether it may have wheel force: as a Model 2 game, not in link play
    /// and not at `--fast`.
    pub fn ff_wheel_may(&self) -> bool {
        self.alone && !self.args.fast
    }

    /// Say `text` over the game.
    pub fn ff_warn(&mut self, text: String) {
        self.menu.warn(text);
    }

    /// The player's wheel force: the session's while it runs (`lend_wheel`).
    pub fn wheel(&mut self) -> &mut crate::wheel_force::Force {
        &mut self.menu.pages.wheel
    }

    pub fn wheel_ref(&self) -> &crate::wheel_force::Force {
        &self.menu.pages.wheel
    }

    /// The named devices, lent (`lend_joy`).
    pub fn ff_joy(&self) -> &crate::joy::Joy {
        &self.joy
    }

    /// The menu shows one of the settings' pages.
    pub fn ff_on_pages(&self) -> bool {
        self.menu.on_pages()
    }

    /// The model of a wheel whose turn is not known is asked for once.
    pub fn ff_ask_range(&mut self, s: &crate::wheel_force::Steering) -> Option<String> {
        self.joy.ask_range(s)
    }

    /// The player (from 0) pad `id` plays, if players are set.
    pub fn ff_seat_of(&self, id: GamepadId) -> Option<usize> {
        self.who.seat(crate::players::Who::Pad(id), &self.seating.ctx())
    }

    /// The menu is open (the Rumble tab's line is wanted).
    pub fn ff_menu_open(&self) -> bool {
        self.menu.open
    }

    /// What the Rumble tab says (the player's, from its gilrs).
    pub fn set_rumble_view(&mut self, v: crate::menu::RumbleView) {
        self.rumble_view = v;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use romset::FfProtocol;

    fn machine() -> Machine {
        Machine::new(model3::rom::Roms::program_only(vec![0; 1 << 20]))
    }

    fn sent(number: u64, bytes: &[u8]) -> Frame {
        Frame { number, bytes: bytes.to_vec(), ..Frame::default() }
    }

    /// The board model's side: the tap is on only while wanted, a frame's
    /// bytes reach the window with its number, a frame with none too, and
    /// a reset ends what was kept.
    #[test]
    fn the_feed_takes_the_real_machines_bytes_a_frame_at_a_time() {
        // (The bus's own test has the port's writes reach the tap:
        // `model3`'s `the_ff_tap_sees_the_drive_boards_bytes_and_changes_nothing`.)
        let send = |m: &mut Machine, byte| {
            if let Some(t) = &mut m.bus.ff_tap {
                t.push((0, model3::bus::FF_PORTS[0], byte));
            }
        };
        let (feed, mut m) = (Feed::default(), machine());
        feed.before(&mut m);
        assert!(m.bus.ff_tap.is_none());
        send(&mut m, 0x61);
        feed.after(&mut m);
        assert_eq!(feed.take(), (vec![], false));
        feed.set_on(true);
        feed.before(&mut m);
        send(&mut m, 0x61);
        send(&mut m, 0x38);
        m.frames = 7;
        feed.after(&mut m);
        m.frames = 8;
        feed.before(&mut m);
        feed.after(&mut m);
        assert_eq!(feed.take(), (vec![sent(7, &[0x61, 0x38]), sent(8, &[])], false));
        feed.after(&mut m);
        feed.restart();
        assert_eq!(feed.take(), (vec![], true));
        assert_eq!(feed.take(), (vec![], false));
        // Off: the tap goes, and with it what was kept.
        feed.after(&mut m);
        feed.set_on(false);
        feed.before(&mut m);
        assert!(m.bus.ff_tap.is_none() && feed.take().0.is_empty());
        // A window that does not look keeps the last two seconds.
        feed.set_on(true);
        feed.before(&mut m);
        for _ in 0..FEED_MOST + 5 {
            feed.after(&mut m);
        }
        assert_eq!(feed.take().0.len(), FEED_MOST);
    }

    /// `scud`'s rumble (its protocol holds a vibration until told).
    fn run() -> ff::Run {
        ff::Run::new(
            romset::games::m3_force_feedback("scud").unwrap(),
            romset::Bumps::NONE,
            ff::Mode::Rumble,
            Some(100),
        )
    }

    fn frames(bytes: &[&[u8]]) -> Poll {
        Poll { frames: bytes.iter().enumerate().map(|(k, b)| sent(k as u64, b)).collect(), ..Default::default() }
    }

    /// The window's side: a decoded byte drives the motors and is logged;
    /// a stop (the menu, a reset) ends it before the frames after.
    #[test]
    fn a_decoded_byte_drives_the_motors_until_a_stop() {
        assert_eq!(
            romset::games::m3_force_feedback("scud"),
            Some(FfProtocol::Nibble { side_full: 7, sided: true, from: 1 })
        );
        let mut r = run();
        let mut lines = Vec::new();
        let mut log = |f: &Frame, s: &ff::Step, sink: &str, _: &str| lines.push(ff::log_line(f.number, s, sink));
        drive(&mut r, &frames(&[&[0x3f], &[]]), None, None, &mut log);
        assert_eq!(lines.len(), 1, "a frame with no bytes is not logged");
        assert!(lines[0].starts_with("0 raw=3f decoded=[vibrate:1.00] now=1.00 motors=65535/65535"), "{}", lines[0]);
        // Held from one frame to the next, through a byte of another class.
        let mut steps = Vec::new();
        let mut keep = |_: &Frame, s: &ff::Step, _: &str, _: &str| steps.push(s.motors);
        drive(&mut r, &frames(&[&[0x10]]), None, None, &mut keep);
        assert_eq!(steps, [ff::Motors { strong: 65535, weak: 65535 }]);
        // A stop, then a frame with a byte of another class: nothing is held.
        let mut after = Vec::new();
        let poll = Poll { frames: vec![sent(9, &[0x00])], stop: true, ..Poll::default() };
        drive(&mut r, &poll, None, None, |_, s, _, _| after.push((s.now, s.motors)));
        assert_eq!(after, [(0.0, ff::Motors::OFF)]);
        let mut r = run();
        drive(&mut r, &frames(&[&[0x37]]), None, None, |_, _, _, _| {});
        let mut held = Vec::new();
        drive(&mut r, &Poll { stop: true, ..frames(&[&[], &[0x99]]) }, None, None, |_, s, _, _| held.push(s.motors));
        assert_eq!(held, [ff::Motors::OFF], "nothing held after the stop");
    }

    /// `srally2`'s hits and grass, from its RAM: read on the board model's
    /// side, big-endian, and felt on the window's; the force it sends all
    /// through is not.
    #[test]
    fn hits_and_grass_come_from_the_games_ram() {
        let (feed, mut m) = (Feed::default(), machine());
        feed.set_words(romset::games::m3_feedback_words("srally2"));
        feed.set_on(true);
        let mut r = ff::Run::new(
            romset::games::m3_force_feedback("srally2").unwrap(),
            romset::games::bumps::bumps("srally2"),
            ff::Mode::Rumble,
            Some(100),
        );
        r.set_ground(romset::games::ground::ground("srally2"));
        let mut frame = |push: f32, ground: u32| {
            feed.before(&mut m);
            for (at, v) in [
                (0x22_cf80, 1),
                (0x22_f3a8, 30f32.to_bits()),
                (0x22_42fc, push.to_bits()),
                (0x1b_0c74, ground),
                (0x1b_0c7c, ground),
            ] {
                m.bus.ram[at..at + 4].copy_from_slice(&u32::to_be_bytes(v));
            }
            m.bus.ff_tap.as_mut().unwrap().push((0, model3::bus::FF_PORTS[0], 0x48));
            feed.after(&mut m);
            let poll = Poll { frames: feed.take().0, ..Default::default() };
            let mut got = None;
            drive(&mut r, &poll, None, None, |_, s, _, g| {
                got = Some((s.bump.map(|b| b.name), s.motors, g.to_string()))
            });
            got.unwrap()
        };
        assert_eq!(frame(0.0, 2), (None, ff::Motors::OFF, String::new()), "the road");
        let (bump, motors, note) = frame(0.0, 6);
        assert!(bump.is_none() && motors.strong == 0 && motors.weak > 0 && note.contains("ground=-/grass"), "{note}");
        let (bump, motors, _) = frame(-0.2, 2);
        assert!(bump == Some("crash") && motors.strong == 65535);
    }

    /// `oceanhun`'s rumble is its lamps byte, a frame at a time: the byte
    /// is handed on in place of the port's, a frame with the mount's bit
    /// kicks the motors and the pulse runs out after it.
    #[test]
    fn a_lamps_byte_set_drives_the_mounts_kick() {
        let p = romset::games::m3_force_feedback("oceanhuna").unwrap();
        assert!(p.in_lamp_byte() && romset::games::m3_force_feedback("oceanhun") == Some(p));
        let (feed, mut m) = (Feed::default(), machine());
        feed.set_lamps(true);
        feed.set_on(true);
        feed.before(&mut m);
        m.bus.ff_tap.as_mut().unwrap().push((0, model3::bus::FF_PORTS[0], 0x61));
        m.bus.inputs.lamps = 0x50;
        feed.after(&mut m);
        assert_eq!(feed.take().0, [sent(0, &[0x50])], "the lamps, not the port");
        let mut r = ff::Run::new(p, romset::Bumps::NONE, ff::Mode::Rumble, Some(100));
        let mut on = Vec::new();
        let poll = frames(&[&[0x10], &[0x50], &[0x10]]);
        drive(&mut r, &poll, None, None, |_, s, _, _| on.push(s.motors != ff::Motors::OFF));
        assert_eq!(on, [false, true, true]);
        let mut later = Vec::new();
        let quiet = vec![0x10; ff::PULSE_FRAMES as usize + 2];
        drive(&mut r, &frames(&vec![&quiet[..1]; quiet.len()]), None, None, |_, s, _, _| later.push(s.motors));
        assert_eq!(later.last(), Some(&ff::Motors::OFF), "the kick runs out");
    }

    /// A race's trace (`make m3-rumble-trace`), `SET:FROM:FILE`: the set and its
    /// frames.
    pub(crate) fn trace(arg: &str) -> (String, Vec<Frame>) {
        let mut parts = arg.splitn(3, ':');
        let mut next = || parts.next().expect("SET:FROM:FILE");
        let (set, from, file) = (next(), next().parse::<u64>().unwrap(), next());
        let (raw, sent) = (std::fs::read(file).unwrap(), std::fs::read_to_string(format!("{file}.ff")).unwrap());
        let words = romset::games::m3_feedback_words(set);
        let wide: usize = words.iter().map(|w| w.1 as usize).sum();
        // (A set whose bytes say it all has no words: to its last byte then.)
        let last = sent.lines().last().and_then(|l| l.split_once(' ')?.0.parse::<u64>().ok()).unwrap_or(from);
        let count = raw.len().checked_div(wide).unwrap_or((last + 1 - from) as usize);
        let mut all: Vec<Frame> = (0..count)
            .map(|k| {
                let mut at = k * wide;
                let mut take = |&w: &Word| {
                    at += w.1 as usize;
                    (w, raw[at - w.1 as usize..at].iter().fold(0, |v, &b| v << 8 | u32::from(b)))
                };
                Frame { number: from + k as u64, ram: words.iter().map(&mut take).collect(), ..Frame::default() }
            })
            .collect();
        for l in sent.lines() {
            let (n, b) = l.split_once(' ').unwrap();
            all[(n.parse::<u64>().unwrap() - from) as usize].bytes.push(u8::from_str_radix(b, 16).unwrap());
        }
        (set.to_string(), all)
    }

    /// A trace through the rumble: `REMODEL_M3_TRACE=SET:FROM:FILE`. Says how
    /// much of it a pad rumbles.
    #[test]
    #[ignore = "give it a trace: make m3-rumble-trace SET=..."]
    fn over_a_trace() {
        let (set, all) = trace(&std::env::var("REMODEL_M3_TRACE").expect("REMODEL_M3_TRACE"));
        let (set, count) = (set.as_str(), all.len());
        let bumps = romset::games::bumps::bumps(set);
        let ground = romset::games::ground::ground(set);
        let mut r = ff::Run::new(romset::games::m3_force_feedback(set).unwrap(), bumps, ff::Mode::Rumble, Some(100));
        r.set_ground(ground);
        let (mut driven, mut any, mut strong, mut run, mut longest) = (0, 0, 0, 0, 0);
        let mut felt = std::collections::BTreeMap::<String, Vec<u64>>::new();
        for f in all {
            let peek = |at, n| f.peek(at, n);
            let on = (ground.is_some() || !bumps.and_while.is_empty())
                && ground.is_none_or(|g| {
                    peek(g.only_while.0 .0, 4).is_some_and(|v| (g.only_while.1..=g.only_while.2).contains(&v))
                })
                && bumps.driving(peek);
            let poll = Poll { frames: vec![f.clone()], ..Default::default() };
            let m = drive(&mut r, &poll, None, None, |f, s, _, _| {
                if let Some(b) = s.bump {
                    felt.entry(b.name.to_string()).or_default().push(f.number);
                }
                for d in s.decoded.iter().filter_map(|d| if let romset::Decoded::Is(f) = d { Some(f) } else { None }) {
                    if d.kind == romset::FfKind::Kick && d.strength > 0.0 {
                        felt.entry(format!("kick {:.2}", d.strength)).or_default().push(f.number);
                    }
                }
            });
            run = if m == ff::Motors::OFF { 0 } else { run + 1 };
            longest = longest.max(run);
            (driven, any, strong) = (driven + on as u32, any + (run > 0) as u32, strong + (m.strong > 0) as u32);
        }
        println!("{set}: {count} frames, {driven} driven; rumbling {any}, the big motor {strong}, longest {longest}");
        for (what, at) in felt {
            println!("  {what}: {} {:?}", at.len(), &at[..at.len().min(24)]);
        }
    }

    /// The game held for the player in any way is quiet.
    #[test]
    fn the_menu_photo_mode_operator_mode_and_a_pause_are_quiet() {
        assert!(!quiet(false, false, false, false));
        for k in 0..4 {
            let mut q = [false; 4];
            q[k] = true;
            assert!(quiet(q[0], q[1], q[2], q[3]));
        }
    }
}
