//! Every gamepad that holds no seat, together: they all drive player 1.
//!
//! A pad's buttons play whenever it is connected: a second pad, or a second
//! device for one pad (Steam Input adds a virtual pad beside the real one), no
//! longer takes the controls from the one being played, and a press on any of
//! them reaches the game. Each pad has its own [`Gate`] (Start, Select and
//! Mode timing, hotkeys, what the menu keeps from the game), so Start held on
//! one pad is not dropped when another twitches.
//!
//! What one pad alone can give stays with **the pad in use**: its sticks and
//! triggers (steering, pedals, the gun's aim), the menu's stick navigation,
//! and its rumble. That is the pad that last had a *deliberate* input, a
//! button press or a stick or trigger moved at least half way
//! ([`pad::takes_over`]). Merging analog values across pads would be wrong
//! (a trigger that rests at -1 on one pad would beat a pedal held on another,
//! and a noisy second device would add jitter to a stick), and a pad that only
//! drifts or jitters is never the one in use.
//!
//! The hub is generic over the pad's id and fed [`pad::Event`]s, so tests drive
//! it with two fake pads; the player feeds it from gilrs.

use crate::pad::{self, Event, Gate};
use gilrs::Button;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::LazyLock;
use std::time::Instant;

#[derive(Default)]
struct Pad {
    /// Buttons held now, from the events.
    held: HashSet<Button>,
    /// Buttons pressed since the game last read, even if let go since.
    taps: HashSet<Button>,
    gate: Gate,
}

/// What the player does with an event from a pad.
pub struct Routed {
    /// The event for [`crate::App::pad_event`] (through this pad's gate), if any: a pad
    /// that is not in use gives its button events only (the menu follows a press on any
    /// pad; a stick of another pad does not move it).
    pub forward: Option<Event>,
    /// The pad just became the one in use.
    pub took_over: bool,
}

pub struct PadHub<I> {
    pads: HashMap<I, Pad>,
    in_use: Option<I>,
}

impl<I> Default for PadHub<I> {
    fn default() -> Self {
        PadHub { pads: HashMap::new(), in_use: None }
    }
}

static NO_GATE: LazyLock<Gate> = LazyLock::new(Gate::default);

impl<I: Copy + Eq + Hash> PadHub<I> {
    /// The pad in use (its sticks, rumble and menu navigation); the player keeps its own
    /// copy (`App::pad`), set when `event` says a pad took over.
    #[cfg(test)]
    fn in_use(&self) -> Option<I> {
        self.in_use
    }

    /// An event from pad `id`. `playing`: the game is being played (not a menu or a
    /// photo), so a press is kept for the game's next read.
    pub fn event(&mut self, id: I, ev: Event, playing: bool) -> Routed {
        let took_over = pad::takes_over(&ev) && self.in_use != Some(id);
        if took_over {
            self.in_use = Some(id);
        }
        let pad = self.pads.entry(id).or_default();
        match ev {
            Event::Pressed(b) => {
                pad.held.insert(b);
                if playing {
                    pad.taps.insert(b);
                }
            }
            Event::Released(b) => {
                pad.held.remove(&b);
            }
            Event::Axis(..) => {}
        }
        let forward = (self.in_use == Some(id) || matches!(ev, Event::Pressed(_) | Event::Released(_))).then_some(ev);
        Routed { forward, took_over }
    }

    /// Whether the game sees `b`: held (or pressed since the last read) on any pad, through
    /// that pad's gate.
    pub fn button(&self, b: Button) -> bool {
        self.pads.values().any(|p| p.gate.passes(b, p.held.contains(&b) || pad::tappable(b) && p.taps.contains(&b)))
    }

    /// The game read its inputs: presses before now are spent.
    pub fn end_read(&mut self) {
        self.pads.values_mut().for_each(|p| p.taps.clear());
    }

    /// Time passing with the menu closed: true if any pad's Start and Select held together
    /// ask for the menu.
    pub fn tick(&mut self, now: Instant) -> bool {
        self.pads.values_mut().fold(false, |open, p| p.gate.tick(now) | open)
    }

    /// Pad `id`'s gate (made if it has none).
    pub fn gate_mut(&mut self, id: I) -> &mut Gate {
        &mut self.pads.entry(id).or_default().gate
    }

    /// Pad `id`'s gate, or a fresh one.
    pub fn gate(&self, id: Option<I>) -> &Gate {
        id.and_then(|i| self.pads.get(&i)).map_or(&*NO_GATE, |p| &p.gate)
    }

    /// Every pad's gate.
    pub fn gates_mut(&mut self) -> impl Iterator<Item = &mut Gate> {
        self.pads.values_mut().map(|p| &mut p.gate)
    }

    /// The pad left (unplugged, or took a seat): nothing it held stays held.
    pub fn forget(&mut self, id: I) {
        self.pads.remove(&id);
        if self.in_use == Some(id) {
            self.in_use = None;
        }
    }

    /// The buttons pad `id` holds, for the player's sticks on the pad in use.
    #[cfg(test)]
    fn held(&self, id: I) -> bool {
        self.pads.get(&id).is_some_and(|p| !p.held.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gilrs::Axis;
    use std::time::Duration;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Feed `ev` as the player does: through the hub, then the gate of the pad it came from
    /// (`press` and `release`, as `App::pad_event` does). True if it opens the menu.
    fn feed(h: &mut PadHub<u8>, id: u8, ev: Event, now: Instant, playing: bool) -> bool {
        let r = h.event(id, ev, playing);
        let mut open = false;
        match r.forward {
            Some(Event::Pressed(b)) => open = h.gate_mut(id).press(b, now, false),
            Some(Event::Released(b)) => h.gate_mut(id).release(b, now),
            _ => {}
        }
        open
    }

    const JUMP: Button = Button::South;

    #[test]
    fn a_tap_on_the_real_pad_survives_a_twin_sending_axis_noise() {
        let (mut h, t) = (PadHub::<u8>::default(), Instant::now());
        // The real pad (1) presses and lets go; the twin (2) jitters its stick around it.
        feed(&mut h, 2, Event::Axis(Axis::LeftStickX, 0.03), t, true);
        feed(&mut h, 1, Event::Pressed(JUMP), t, true);
        feed(&mut h, 2, Event::Axis(Axis::LeftStickX, -0.04), t, true);
        feed(&mut h, 1, Event::Released(JUMP), t + ms(5), true);
        feed(&mut h, 2, Event::Axis(Axis::LeftStickY, 0.02), t + ms(6), true);
        assert!(h.button(JUMP), "the press is read, though it was over before the read");
        h.end_read();
        assert!(!h.button(JUMP), "and for one read only");
        assert_eq!(h.in_use(), Some(1), "noise does not take the controls");
    }

    #[test]
    fn two_pads_pressing_at_once_both_count_and_a_release_on_one_keeps_the_other() {
        let (mut h, t) = (PadHub::<u8>::default(), Instant::now());
        feed(&mut h, 1, Event::Pressed(JUMP), t, true);
        feed(&mut h, 2, Event::Pressed(Button::West), t, true);
        assert!(h.button(JUMP) && h.button(Button::West));
        h.end_read();
        feed(&mut h, 1, Event::Released(JUMP), t + ms(50), true);
        assert!(!h.button(JUMP) && h.button(Button::West), "pad 2 still holds its button");
        // The same button held on both (a twin): one release does not let it go.
        feed(&mut h, 1, Event::Pressed(JUMP), t + ms(60), true);
        feed(&mut h, 2, Event::Pressed(JUMP), t + ms(61), true);
        h.end_read();
        feed(&mut h, 1, Event::Released(JUMP), t + ms(90), true);
        assert!(h.button(JUMP));
        feed(&mut h, 2, Event::Released(JUMP), t + ms(95), true);
        assert!(!h.button(JUMP));
    }

    #[test]
    fn start_held_on_one_pad_is_not_dropped_when_the_other_twitches() {
        let (mut h, t) = (PadHub::<u8>::default(), Instant::now());
        // Select is the coin: pressed and let go on pad 1 while pad 2 moves its stick and
        // presses a button in between (it becomes the pad in use).
        feed(&mut h, 1, Event::Pressed(Button::Select), t, true);
        feed(&mut h, 2, Event::Axis(Axis::LeftStickX, 0.9), t + ms(10), true);
        feed(&mut h, 2, Event::Pressed(JUMP), t + ms(20), true);
        assert_eq!(h.in_use(), Some(2));
        feed(&mut h, 1, Event::Released(Button::Select), t + ms(60), true);
        // Select let go: the gate gives the game the coin as a tap, whatever pad is in use.
        assert!(h.button(Button::Select), "the coin reaches the game");
        h.tick(t + ms(60));
        assert!(h.button(Button::Select), "for the length of a tap");
        h.tick(t + ms(1000));
        assert!(!h.button(Button::Select));
    }

    #[test]
    fn start_and_select_together_on_one_pad_open_the_menu_whoever_is_in_use() {
        let (mut h, t) = (PadHub::<u8>::default(), Instant::now());
        feed(&mut h, 1, Event::Pressed(Button::Select), t, true);
        assert!(feed(&mut h, 1, Event::Pressed(Button::Start), t + ms(30), true));
        // Start on one pad and Select on another are two players' buttons, not the chord.
        let mut h = PadHub::<u8>::default();
        feed(&mut h, 1, Event::Pressed(Button::Select), t, true);
        assert!(!feed(&mut h, 2, Event::Pressed(Button::Start), t + ms(30), true));
    }

    #[test]
    fn takeover_needs_a_press_or_half_a_stick() {
        let (mut h, t) = (PadHub::<u8>::default(), Instant::now());
        assert!(!h.event(1, Event::Axis(Axis::LeftStickX, 0.2), true).took_over);
        assert_eq!(h.in_use(), None);
        assert!(h.event(1, Event::Axis(Axis::LeftStickX, 0.6), true).took_over);
        assert!(!h.event(1, Event::Axis(Axis::LeftStickX, 0.9), true).took_over, "already in use");
        assert!(!h.event(2, Event::Axis(Axis::RightStickY, -0.49), true).took_over);
        assert_eq!(h.in_use(), Some(1));
        assert!(h.event(2, Event::Axis(Axis::RightStickY, -0.5), true).took_over);
        assert!(h.event(1, Event::Pressed(JUMP), true).took_over, "a press takes it back");
        let _ = t;
    }

    #[test]
    fn a_pad_not_in_use_gives_its_buttons_to_the_menu_not_its_sticks() {
        let mut h = PadHub::<u8>::default();
        h.event(1, Event::Pressed(JUMP), true);
        assert_eq!(h.event(2, Event::Axis(Axis::LeftStickX, 0.1), true).forward, None);
        assert_eq!(h.event(2, Event::Released(Button::East), true).forward, Some(Event::Released(Button::East)));
        assert_eq!(
            h.event(1, Event::Axis(Axis::LeftStickX, 0.1), true).forward,
            Some(Event::Axis(Axis::LeftStickX, 0.1))
        );
    }

    #[test]
    fn presses_outside_play_are_not_kept_and_a_pad_that_left_holds_nothing() {
        let (mut h, t) = (PadHub::<u8>::default(), Instant::now());
        feed(&mut h, 1, Event::Pressed(JUMP), t, false);
        feed(&mut h, 1, Event::Released(JUMP), t + ms(3), false);
        assert!(!h.button(JUMP), "pressed in a menu: not the game's");
        feed(&mut h, 1, Event::Pressed(Button::West), t, true);
        assert!(h.held(1));
        h.forget(1);
        assert!(!h.button(Button::West) && h.in_use().is_none());
    }

    #[test]
    fn menu_keeps_buttons_from_the_game_per_pad() {
        let (mut h, t) = (PadHub::<u8>::default(), Instant::now());
        feed(&mut h, 1, Event::Pressed(Button::Start), t, true);
        h.gate_mut(1).menu_changed();
        assert!(!h.button(Button::Start), "Start held when the menu opened is kept from the game");
        assert!(h.gates_mut().count() == 1);
    }
}
