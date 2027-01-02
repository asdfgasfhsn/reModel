//! The gamepad besides the game's own controls: as navigation (`PadNav`:
//! `Nav`s for the launcher and the menu, directions repeating while held),
//! and the gate between the pad and the game (`Gate`): the menu's buttons
//! (Guide, or Start and Select together) open the menu without the game
//! seeing them, and buttons pressed in the menu stay away from the game
//! until they're released.

use crate::launcher::Nav;
use gilrs::{Axis, Button};
use std::time::{Duration, Instant};

/// A gamepad event: from gilrs, or scripted (`--nav`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Pressed(Button),
    Released(Button),
    Axis(Axis, f32),
}

impl Event {
    pub fn from_gilrs(ev: &gilrs::EventType) -> Option<Event> {
        use gilrs::EventType;
        match *ev {
            EventType::ButtonPressed(b, _) => Some(Event::Pressed(b)),
            EventType::ButtonReleased(b, _) => Some(Event::Released(b)),
            EventType::AxisChanged(a, v, _) => Some(Event::Axis(a, v)),
            _ => None,
        }
    }
}

/// Whether a gilrs event from a pad that is not the one in use makes it the one in use: a
/// button press, or a stick or trigger moved well off its rest. A device that only drifts or
/// jitters (a second, virtual pad that a Steam Input setup adds beside the real one, a
/// motion sensor) must not take the controls from the pad being played, which would drop
/// what that pad holds and hand the game a pad that holds nothing.
pub fn takes_over(ev: &Event) -> bool {
    match *ev {
        Event::Pressed(_) => true,
        Event::Axis(_, v) => deliberate(v),
        Event::Released(_) => false,
    }
}

/// Whether a press of `b` that was over before the game read is still given to it (a tap
/// shorter than a frame): not Start, Select or Mode, which the gate times itself.
pub fn tappable(b: Button) -> bool {
    !matches!(b, Button::Start | Button::Select | Button::Mode)
}

/// Whether `ev` is the stick a pad points a gun with, which then moves
/// nothing else (a gun held off centre would scroll a menu for ever): the
/// left stick of an unseated pad (`seat` None), or of one in a seat among the
/// first `guns` (those with a gun to point; 0 when no stick points).
pub fn gun_stick(ev: &Event, seat: Option<usize>, guns: usize) -> bool {
    matches!(ev, Event::Axis(Axis::LeftStickX | Axis::LeftStickY, _)) && seat.unwrap_or(0) < guns
}

/// Whether an axis value is a stick or trigger moved on purpose, not drift or jitter.
fn deliberate(v: f32) -> bool {
    v.abs() >= TAKE_OVER_DEFLECTION
}

/// How far an axis goes to take the controls (a stick or trigger half way).
const TAKE_OVER_DEFLECTION: f32 = 0.5;

/// The triggers as the tuning dock reads them, to tell a tap from a hold:
/// whether LT and RT are down on the pad in use, or by a script (`--nav`).
#[derive(Default)]
pub struct Triggers([bool; 2]);

impl Triggers {
    const BOTH: [Button; 2] = [Button::LeftTrigger2, Button::RightTrigger2];

    /// A script's event.
    pub fn scripted(&mut self, ev: Event) {
        let (Event::Pressed(b) | Event::Released(b)) = ev else { return };
        if let Some(i) = Self::BOTH.iter().position(|t| *t == b) {
            self.0[i] = matches!(ev, Event::Pressed(_));
        }
    }

    pub fn held(&self, pad: Option<gilrs::Gamepad>) -> [bool; 2] {
        std::array::from_fn(|i| self.0[i] || pad.is_some_and(|p| p.is_pressed(Self::BOTH[i])))
    }
}

/// The gamepad as `Nav`s: buttons, and the d-pad and left stick repeating
/// while held.
#[derive(Default)]
pub struct PadNav {
    /// The direction held (by the stick or d-pad), since when, and when it
    /// last repeated.
    held: Option<(Nav, Instant, Instant)>,
    stick: (f32, f32),
    dpad: Option<Nav>,
    /// The stick was pushed for something else: it moves nothing until it
    /// has been back in the middle.
    spent: bool,
}

/// First repeat of a held direction, then every `REPEAT`.
pub const REPEAT_DELAY: Duration = Duration::from_millis(380);
pub const REPEAT: Duration = Duration::from_millis(110);

impl PadNav {
    /// An event that was meant for something else (an input to bind): it asks
    /// for nothing, and a stick it leaves pushed does not either.
    pub fn swallow(&mut self, ev: Event, now: Instant) {
        self.event(ev, now);
        (self.held, self.dpad) = (None, None);
        if matches!(ev, Event::Axis(..)) {
            self.spent = !self.centred();
        }
    }

    /// Forget where the stick is: it has become a gun's ([`gun_stick`]), and
    /// sends the menu nothing more.
    pub fn release_stick(&mut self) {
        (self.stick, self.spent) = ((0.0, 0.0), false);
        if self.dpad.is_none() {
            self.held = None;
        }
    }

    fn centred(&self) -> bool {
        self.stick.0.abs() < 0.4 && self.stick.1.abs() < 0.4
    }

    /// What `ev` asks for, if anything (directions also repeat: `repeat`).
    pub fn event(&mut self, ev: Event, now: Instant) -> Option<Nav> {
        match ev {
            Event::Pressed(b) => {
                let nav = match b {
                    Button::South => Nav::Accept,
                    Button::Start => Nav::Start,
                    Button::East => Nav::Back,
                    Button::Select => Nav::View,
                    Button::North => Nav::Continue,
                    Button::West => Nav::Saves,
                    Button::LeftTrigger => Nav::PrevGroup,
                    Button::RightTrigger => Nav::NextGroup,
                    Button::LeftTrigger2 => Nav::PrevFilter,
                    Button::RightTrigger2 => Nav::NextFilter,
                    Button::DPadLeft => Nav::Left,
                    Button::DPadRight => Nav::Right,
                    Button::DPadUp => Nav::Up,
                    Button::DPadDown => Nav::Down,
                    _ => return None,
                };
                if matches!(nav, Nav::Left | Nav::Right | Nav::Up | Nav::Down) {
                    self.dpad = Some(nav);
                    self.held = Some((nav, now, now));
                }
                Some(nav)
            }
            Event::Released(b) => {
                let nav = match b {
                    Button::DPadLeft => Nav::Left,
                    Button::DPadRight => Nav::Right,
                    Button::DPadUp => Nav::Up,
                    Button::DPadDown => Nav::Down,
                    _ => return None,
                };
                if self.dpad == Some(nav) {
                    self.dpad = None;
                    self.held = None;
                }
                None
            }
            Event::Axis(axis, v) => {
                match axis {
                    Axis::LeftStickX => self.stick.0 = v,
                    Axis::LeftStickY => self.stick.1 = v,
                    _ => return None,
                }
                if self.spent {
                    self.spent = !self.centred();
                    return None;
                }
                let (x, y) = self.stick;
                // Up is positive in gilrs.
                let dir = if x.abs() > 0.6 && x.abs() > y.abs() {
                    Some(if x < 0.0 { Nav::Left } else { Nav::Right })
                } else if y.abs() > 0.6 {
                    Some(if y > 0.0 { Nav::Up } else { Nav::Down })
                } else {
                    None
                };
                let held = self.held.map(|h| h.0);
                if dir.is_some() && dir != held {
                    self.held = dir.map(|d| (d, now, now));
                    return dir;
                }
                if dir.is_none() && x.abs() < 0.4 && y.abs() < 0.4 && self.dpad.is_none() {
                    self.held = None;
                }
                None
            }
        }
    }

    /// The held direction again, when it's due to repeat.
    pub fn repeat(&mut self, now: Instant) -> Option<Nav> {
        let (nav, since, last) = self.held?;
        let due = if last == since { since + REPEAT_DELAY } else { last + REPEAT };
        if now >= due {
            self.held = Some((nav, since, now));
            return Some(nav);
        }
        None
    }
}

/// Start alone waits this long for Select before the game gets it
/// (pressed within it, the two open the menu). Select alone waits for
/// more than that: see [`Gate`].
pub const TOGETHER: Duration = Duration::from_millis(100);
/// Start and Select held together this long open the menu.
pub const HOLD: Duration = Duration::from_millis(500);
/// A tap of Start or Select shorter than `TOGETHER` reaches the game
/// afterwards, held for this long.
pub const TAP: Duration = Duration::from_millis(100);

/// Start or Select, as the game sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Held {
    #[default]
    Up,
    /// Pressed, not passed on yet (it may be the menu's chord).
    Waiting(Instant),
    /// Passed on while held.
    Game,
    /// Released while waiting: passed on until then.
    Tap(Instant),
}

const PAIR: [Button; 2] = [Button::Start, Button::Select];

/// What Select held with another button does (the pad's hotkeys; the
/// keyboard's own keys are F8, F5, F9, F6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hotkey {
    /// Select + Y: photo mode.
    Photo,
    /// Select + R1: quick save.
    QuickSave,
    /// Select + L1: quick load.
    QuickLoad,
    /// Select + X: the operator menu (asks twice).
    Operator,
    /// Select + B: the steering feel, or Direct (A/B).
    Steering,
}

impl Hotkey {
    /// The button that makes `self` with Select.
    pub const ALL: [(Button, Hotkey); 5] = [
        (Button::North, Hotkey::Photo),
        (Button::RightTrigger, Hotkey::QuickSave),
        (Button::LeftTrigger, Hotkey::QuickLoad),
        (Button::West, Hotkey::Operator),
        (Button::East, Hotkey::Steering),
    ];

    fn of(b: Button) -> Option<Hotkey> {
        Hotkey::ALL.iter().find(|(x, _)| *x == b).map(|(_, h)| *h)
    }
}

/// Between the last used pad and the game: which of its buttons the game
/// sees, and when the pad opens or closes the menu.
#[derive(Default)]
pub struct Gate {
    /// Start and Select.
    pair: [Held; 2],
    /// Since when both have been held (not kept).
    both_since: Option<Instant>,
    /// Kept from the game until released.
    kept: Vec<Button>,
    /// Select was held through a hotkey: it is a chord, never a coin, and
    /// the other hotkeys work while it is held.
    chording: bool,
    /// Operator mode (`operator`): the d-pad's down and A are not the
    /// game's, they are service and test.
    pub operator: bool,
}

fn pair_index(b: Button) -> Option<usize> {
    PAIR.iter().position(|&p| p == b)
}

impl Gate {
    /// `b` was pressed (`open`: with the menu open): true if it opens or
    /// closes the menu. Pressed in the menu, the game doesn't see it until
    /// it's released.
    pub fn press(&mut self, b: Button, now: Instant, open: bool) -> bool {
        if b == Button::Mode {
            self.keep(b);
            return true;
        }
        if open {
            self.keep(b);
            return false;
        }
        let Some(i) = pair_index(b) else { return false };
        if let Held::Waiting(t) = self.pair[1 - i] {
            if now.saturating_duration_since(t) <= TOGETHER {
                self.chord();
                return true;
            }
        }
        self.kept.retain(|k| *k != b);
        self.pair[i] = Held::Waiting(now);
        false
    }

    /// `b` was pressed with the menu closed: the hotkey it makes with
    /// Select, if Select is held (and was not taken by anything else). The
    /// game sees neither button: Select is kept until released. Call before
    /// `press`; a press that is a hotkey is not for `press`.
    pub fn hotkey(&mut self, b: Button) -> Option<Hotkey> {
        let hotkey = Hotkey::of(b)?;
        if !(self.chording || matches!(self.pair[1], Held::Waiting(_))) {
            return None;
        }
        self.keep(Button::Select);
        self.keep(b);
        self.chording = true;
        self.both_since = None;
        Some(hotkey)
    }

    /// `b` was released.
    pub fn release(&mut self, b: Button, now: Instant) {
        self.kept.retain(|k| *k != b);
        if b == Button::Select {
            self.chording = false;
        }
        if let Some(i) = pair_index(b) {
            self.pair[i] = match self.pair[i] {
                Held::Waiting(_) => Held::Tap(now + TAP),
                held @ Held::Tap(_) => held,
                _ => Held::Up,
            };
        }
    }

    /// Time passing with the menu closed: true if Start and Select have
    /// been held together long enough to open it.
    pub fn tick(&mut self, now: Instant) -> bool {
        let live = |h: Held| matches!(h, Held::Waiting(_) | Held::Game);
        if live(self.pair[0]) && live(self.pair[1]) {
            let since = *self.both_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= HOLD {
                self.chord();
                return true;
            }
        } else {
            self.both_since = None;
        }
        for i in 0..2 {
            self.pair[i] = match self.pair[i] {
                // Select is the coin, and a hotkey's first half: it reaches the game as a tap when
                // released, never while it is held (a slow chord must not leak a coin).
                Held::Waiting(t) if i == 0 && !live(self.pair[1]) && now.saturating_duration_since(t) >= TOGETHER => {
                    Held::Game
                }
                Held::Tap(until) if now >= until => Held::Up,
                held => held,
            };
        }
        false
    }

    /// The menu opened or closed: Start and Select held now are kept from
    /// the game until they're released.
    pub fn menu_changed(&mut self) {
        for (i, b) in PAIR.into_iter().enumerate() {
            if matches!(self.pair[i], Held::Waiting(_) | Held::Game) {
                self.keep(b);
            }
            self.pair[i] = Held::Up;
        }
        self.both_since = None;
        self.chording = false;
    }

    /// Whether the menu or a hotkey keeps `b` from the game until it is released.
    pub fn keeps(&self, b: Button) -> bool {
        self.kept.contains(&b)
    }

    /// Keep `b` from the game until it's released (pressed for something
    /// else: skipping the splash, the menu).
    pub fn keep(&mut self, b: Button) {
        if !self.kept.contains(&b) {
            self.kept.push(b);
        }
        if let Some(i) = pair_index(b) {
            self.pair[i] = Held::Up;
        }
    }

    fn chord(&mut self) {
        PAIR.into_iter().for_each(|b| self.keep(b));
        self.both_since = None;
    }

    /// Whether the game sees `b`, which the pad has `pressed` or not.
    pub fn passes(&self, b: Button, pressed: bool) -> bool {
        if self.kept.contains(&b) {
            return false;
        }
        if self.operator && matches!(b, Button::DPadDown | Button::South) {
            return false;
        }
        match pair_index(b) {
            Some(i) => matches!(self.pair[i], Held::Game | Held::Tap(_)),
            None => pressed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_big_deflection_is_deliberate() {
        assert!(deliberate(-0.8) && deliberate(0.5) && deliberate(1.0));
        assert!(!deliberate(0.04) && !deliberate(-0.3) && !deliberate(0.0));
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn directions_repeat_while_held() {
        let mut p = PadNav::default();
        let t = Instant::now();
        assert_eq!(p.event(Event::Pressed(Button::DPadRight), t), Some(Nav::Right));
        assert_eq!(p.repeat(t + ms(100)), None);
        assert_eq!(p.repeat(t + REPEAT_DELAY), Some(Nav::Right));
        assert_eq!(p.repeat(t + REPEAT_DELAY + REPEAT), Some(Nav::Right));
        assert_eq!(p.event(Event::Released(Button::DPadRight), t), None);
        assert_eq!(p.repeat(t + Duration::from_secs(5)), None);
        // The stick: a direction once past the threshold, none while held.
        assert_eq!(p.event(Event::Axis(Axis::LeftStickX, -0.9), t), Some(Nav::Left));
        assert_eq!(p.event(Event::Axis(Axis::LeftStickX, -1.0), t), None);
        assert_eq!(p.event(Event::Axis(Axis::LeftStickX, 0.0), t), None);
        assert_eq!(p.event(Event::Pressed(Button::South), t), Some(Nav::Accept));
        assert_eq!(p.event(Event::Pressed(Button::Start), t), Some(Nav::Start));
        assert_eq!(p.event(Event::Pressed(Button::East), t), Some(Nav::Back));
        assert_eq!(p.event(Event::Pressed(Button::RightTrigger), t), Some(Nav::NextGroup));
        // The launcher's: Y continues, X the saves, the triggers the filter.
        assert_eq!(p.event(Event::Pressed(Button::North), t), Some(Nav::Continue));
        assert_eq!(p.event(Event::Pressed(Button::West), t), Some(Nav::Saves));
        assert_eq!(p.event(Event::Pressed(Button::LeftTrigger2), t), Some(Nav::PrevFilter));
        assert_eq!(p.event(Event::Pressed(Button::RightTrigger2), t), Some(Nav::NextFilter));
    }

    /// What the game sees of Start, each `step` from `t` to `until`.
    fn start_seen(g: &mut Gate, t: Instant, until: u64) -> Vec<bool> {
        (0..=until / 10)
            .map(|i| {
                let now = t + ms(i * 10);
                assert!(!g.tick(now));
                g.passes(Button::Start, true)
            })
            .collect()
    }

    #[test]
    fn guide_toggles_and_is_kept() {
        let mut g = Gate::default();
        let t = Instant::now();
        assert!(g.press(Button::Mode, t, false), "opens");
        assert!(g.press(Button::Mode, t + ms(500), true), "closes");
        g.release(Button::Mode, t + ms(600));
        assert!(!g.press(Button::South, t, false), "A is the game's");
        assert!(g.passes(Button::South, true));
    }

    #[test]
    fn a_brief_start_reaches_the_game() {
        let mut g = Gate::default();
        let t = Instant::now();
        assert!(!g.press(Button::Start, t, false));
        assert!(!g.passes(Button::Start, true), "waits for Select a moment");
        g.release(Button::Start, t + ms(40));
        assert!(!g.tick(t + ms(50)));
        assert!(g.passes(Button::Start, false), "then the game sees the tap");
        assert!(!g.tick(t + ms(40) + TAP));
        assert!(!g.passes(Button::Start, false), "for a while");
    }

    #[test]
    fn a_held_start_reaches_the_game_while_held() {
        let mut g = Gate::default();
        let t = Instant::now();
        g.press(Button::Start, t, false);
        let seen = start_seen(&mut g, t, 400);
        assert!(!seen[0] && !seen[5]);
        assert!(seen[10..].iter().all(|s| *s), "from TOGETHER on");
        g.release(Button::Start, t + ms(410));
        assert!(!g.passes(Button::Start, false));
    }

    #[test]
    fn select_alone_is_a_coin_when_released() {
        let mut g = Gate::default();
        let t = Instant::now();
        assert!(!g.press(Button::Select, t, false));
        assert!(!g.tick(t + ms(50)));
        assert!(!g.passes(Button::Select, true), "waits: it may be a chord");
        g.release(Button::Select, t + ms(60));
        assert!(!g.tick(t + ms(70)));
        assert!(g.passes(Button::Select, false), "a quick tap reaches the game");
        assert!(!g.tick(t + ms(60) + TAP));
        assert!(!g.passes(Button::Select, false), "for a moment");
        // A long press is the same: the coin when it is let go, never a hold.
        let t = t + Duration::from_secs(10);
        assert!(!g.press(Button::Select, t, false));
        assert!(!g.tick(t + Duration::from_secs(2)));
        assert!(!g.passes(Button::Select, true));
        g.release(Button::Select, t + Duration::from_secs(2));
        assert!(g.passes(Button::Select, false));
    }

    #[test]
    fn select_with_a_button_is_a_hotkey_however_slow() {
        for (button, hotkey) in Hotkey::ALL {
            for wait in [30, 300, 3000] {
                let mut g = Gate::default();
                let t = Instant::now();
                g.press(Button::Select, t, false);
                assert!(!g.tick(t + ms(wait - 1)));
                assert_eq!(g.hotkey(button), Some(hotkey), "{hotkey:?} after {wait} ms");
                // Neither button reaches the game, held or let go, and no coin follows.
                assert!(!g.passes(button, true) && !g.passes(Button::Select, true));
                assert!(!g.tick(t + ms(wait + 600)));
                assert!(!g.passes(Button::Select, true));
                g.release(button, t + ms(wait + 700));
                assert!(!g.passes(button, false));
                g.release(Button::Select, t + ms(wait + 800));
                assert!(!g.tick(t + ms(wait + 810)));
                assert!(!g.passes(Button::Select, false), "no coin after a chord");
                // Pressed alone afterwards, the button is the game's again.
                assert_eq!(g.hotkey(button), None);
                assert!(g.passes(button, true));
            }
        }
    }

    #[test]
    fn hotkeys_repeat_while_select_is_held_and_need_it() {
        let mut g = Gate::default();
        let t = Instant::now();
        assert_eq!(g.hotkey(Button::North), None, "no Select, no hotkey");
        assert!(g.passes(Button::North, true));
        g.press(Button::Select, t, false);
        assert_eq!(g.hotkey(Button::RightTrigger), Some(Hotkey::QuickSave));
        g.release(Button::RightTrigger, t + ms(100));
        assert_eq!(g.hotkey(Button::LeftTrigger), Some(Hotkey::QuickLoad), "Select is still held");
        g.release(Button::LeftTrigger, t + ms(200));
        g.release(Button::Select, t + ms(300));
        assert_eq!(g.hotkey(Button::LeftTrigger), None, "Select is up");
        // Buttons that are not hotkeys are the game's, with Select held.
        g.press(Button::Select, t + ms(400), false);
        assert_eq!(g.hotkey(Button::South), None);
        assert!(g.passes(Button::South, true));
    }

    #[test]
    fn select_taken_by_the_menu_chord_makes_no_hotkey() {
        let mut g = Gate::default();
        let t = Instant::now();
        g.press(Button::Select, t, false);
        assert!(g.press(Button::Start, t + ms(50), false), "Start and Select together are the menu's");
        assert_eq!(g.hotkey(Button::North), None);
    }

    #[test]
    fn operator_mode_takes_down_and_a_from_the_game() {
        let mut g = Gate::default();
        assert!(g.passes(Button::DPadDown, true) && g.passes(Button::South, true));
        g.operator = true;
        assert!(!g.passes(Button::DPadDown, true) && !g.passes(Button::South, true));
        assert!(g.passes(Button::DPadUp, true) && g.passes(Button::East, true), "the rest passes");
        assert!(g.passes(Button::West, true));
    }

    #[test]
    fn start_and_select_together_open_the_menu() {
        let mut g = Gate::default();
        let t = Instant::now();
        assert!(!g.press(Button::Select, t, false));
        assert!(g.press(Button::Start, t + ms(60), false), "pressed together");
        // Neither reaches the game, even held after the menu closes.
        assert!(!g.tick(t + Duration::from_secs(2)));
        assert!(!g.passes(Button::Start, true) && !g.passes(Button::Select, true));
        g.release(Button::Start, t + Duration::from_secs(3));
        g.press(Button::Start, t + Duration::from_secs(4), false);
        assert!(!g.tick(t + Duration::from_secs(5)), "Select is still kept: no chord");
        assert!(g.passes(Button::Start, true) && !g.passes(Button::Select, true));
    }

    #[test]
    fn start_then_select_held_open_the_menu() {
        let mut g = Gate::default();
        let t = Instant::now();
        g.press(Button::Start, t, false);
        assert!(!g.tick(t + ms(200)));
        assert!(g.passes(Button::Start, true), "Start alone went to the game");
        assert!(!g.press(Button::Select, t + ms(300), false), "too late to be together");
        assert!(!g.tick(t + ms(310)));
        assert!(!g.passes(Button::Select, true), "Select waits while Start is held");
        assert!(!g.tick(t + ms(700)));
        assert!(g.tick(t + ms(820)), "held together for HOLD");
        assert!(!g.passes(Button::Start, true) && !g.passes(Button::Select, true));
    }

    #[test]
    fn start_held_select_tapped_is_a_coin() {
        let mut g = Gate::default();
        let t = Instant::now();
        g.press(Button::Start, t, false);
        g.tick(t + ms(200));
        g.press(Button::Select, t + ms(300), false);
        g.tick(t + ms(320));
        g.release(Button::Select, t + ms(380));
        assert!(!g.tick(t + ms(390)));
        assert!(g.passes(Button::Select, false), "the tap reaches the game");
        assert!(g.passes(Button::Start, true));
    }

    #[test]
    fn buttons_pressed_in_the_menu_are_kept_until_released() {
        let mut g = Gate::default();
        let t = Instant::now();
        assert!(!g.press(Button::South, t, true));
        assert!(!g.press(Button::Start, t, true));
        g.menu_changed();
        assert!(!g.passes(Button::South, true), "A that resumed stays away");
        assert!(!g.tick(t + Duration::from_secs(1)));
        assert!(!g.passes(Button::Start, true), "so does Start");
        g.release(Button::South, t + Duration::from_secs(1));
        assert!(g.passes(Button::South, true), "pressed again, it's the game's");
        // Start held through the menu opening (by the keyboard) is kept too.
        g.release(Button::Start, t);
        g.press(Button::Start, t, false);
        g.tick(t + ms(200));
        g.menu_changed();
        assert!(!g.passes(Button::Start, true));
    }

    /// Bound to the d-pad, a direction still held does not walk the menu.
    #[test]
    fn a_swallowed_direction_does_not_repeat() {
        let t = Instant::now();
        let mut p = PadNav::default();
        p.swallow(Event::Pressed(Button::DPadUp), t);
        assert_eq!(p.repeat(t + REPEAT_DELAY * 2), None);
        p.event(Event::Released(Button::DPadUp), t);
        assert_eq!(p.event(Event::Pressed(Button::DPadUp), t), Some(Nav::Up));
        assert_eq!(p.repeat(t + REPEAT_DELAY), Some(Nav::Up));
    }

    /// A pointing gun's stick is not the menu's: the d-pad, a right stick and
    /// a pad in a seat without a gun are as they were; a stick held when the
    /// pointing began is let go.
    #[test]
    fn a_pointing_guns_stick_moves_no_menu() {
        let held = |seat, guns| gun_stick(&Event::Axis(Axis::LeftStickX, 1.0), seat, guns);
        assert!(held(None, 2) && held(Some(0), 2) && held(Some(1), 2));
        assert!(!held(Some(2), 2) && !held(None, 0) && !held(Some(0), 0));
        assert!(!gun_stick(&Event::Pressed(Button::DPadDown), Some(0), 2));
        assert!(!gun_stick(&Event::Axis(Axis::RightStickX, 1.0), Some(0), 2));
        let t = Instant::now();
        let mut p = PadNav::default();
        assert_eq!(p.event(Event::Axis(Axis::LeftStickY, -1.0), t), Some(Nav::Down));
        p.release_stick();
        assert_eq!(p.repeat(t + Duration::from_secs(1)), None);
        assert_eq!(p.event(Event::Pressed(Button::DPadUp), t), Some(Nav::Up));
        p.release_stick();
        assert_eq!(p.repeat(t + Duration::from_secs(1)), Some(Nav::Up), "the d-pad's stays");
    }

    /// On the settings screen View is Undo, as it is let go; on the other
    /// pages of the menu it is a press like the rest. A script's triggers are
    /// down until it lets them go.
    #[test]
    fn view_is_undo_on_the_settings_screen() {
        let t = Instant::now();
        let (mut p, mut view) = (PadNav::default(), crate::pages::ViewTap::default());
        let (down, up) = (Event::Pressed(Button::Select), Event::Released(Button::Select));
        assert_eq!(view.nav(&mut p, down, t, true), None);
        assert_eq!(view.nav(&mut p, up, t, true), Some(Nav::View));
        // With Start it is the menu's chord.
        view.nav(&mut p, down, t, true);
        view.nav(&mut p, Event::Pressed(Button::Start), t, true);
        assert_eq!(view.nav(&mut p, up, t, true), None);
        assert_eq!(view.nav(&mut p, down, t, false), Some(Nav::View));
        let mut lt = Triggers::default();
        lt.scripted(Event::Pressed(Button::LeftTrigger2));
        lt.scripted(Event::Pressed(Button::South));
        assert_eq!(lt.held(None), [true, false]);
        lt.scripted(Event::Released(Button::LeftTrigger2));
        assert_eq!(lt.held(None), [false, false]);
    }
}
