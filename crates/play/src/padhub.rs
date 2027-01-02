//! Every gamepad's buttons, each through its own gate. Whose they are is
//! `players::Players::plays`'s to say; here is what one pad holds.
//!
//! A pad's buttons play whenever it is connected: a second pad, or a second
//! device for one pad (Steam Input adds a virtual pad beside the real one), no
//! longer takes the controls from the one being played, and a press on any of
//! them reaches the game. Each pad has its own [`Gate`] (Start, Select and
//! Mode timing, hotkeys, what the menu keeps from the game), so Start held on
//! one pad is not dropped when another twitches.
//!
//! The menus' stick navigation follows **the pad in use**: the one that last
//! had a *deliberate* input, a button press or a stick or trigger moved at
//! least half way ([`pad::takes_over`]).
//!
//! The hub is generic over the pad's id and fed [`pad::Event`]s, so tests drive
//! it with two fake pads; the player feeds it from gilrs.

use crate::pad::{self, Event, Gate};
use gilrs::Button;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
#[cfg(test)]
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
    /// Pads the running game's bindings name (`joy::Joy::claims`): they
    /// play those alone, not the ordinary layout.
    claimed: Vec<I>,
}

impl<I> Default for PadHub<I> {
    fn default() -> Self {
        PadHub { pads: HashMap::new(), claimed: Vec::new() }
    }
}

#[cfg(test)]
static NO_BUTTONS: LazyLock<HashSet<Button>> = LazyLock::new(HashSet::new);
#[cfg(test)]
static NO_GATE: LazyLock<Gate> = LazyLock::new(Gate::default);

impl<I: Copy + Eq + Hash> PadHub<I> {
    /// An event from pad `id`; `in_use` is the pad in use now (the player's `App::pad`, the one
    /// source of truth: link play and the Players screen set it too, so the hub only says when
    /// a pad takes over, for the caller to store).
    pub fn event(&mut self, id: I, ev: Event, in_use: Option<I>) -> Routed {
        let took_over = pad::takes_over(&ev) && in_use != Some(id);
        let in_use = if took_over { Some(id) } else { in_use };
        let pad = self.pads.entry(id).or_default();
        match ev {
            Event::Pressed(b) => {
                pad.held.insert(b);
            }
            Event::Released(b) => {
                pad.held.remove(&b);
            }
            Event::Axis(..) => {}
        }
        let forward = (in_use == Some(id) || matches!(ev, Event::Pressed(_) | Event::Released(_))).then_some(ev);
        Routed { forward, took_over }
    }

    /// The pads the running game's bindings name, from now on.
    pub fn claim(&mut self, ids: Vec<I>) {
        self.claimed = ids;
    }

    pub fn claimed(&self) -> &[I] {
        &self.claimed
    }

    pub fn is_claimed(&self, id: I) -> bool {
        self.claimed.contains(&id)
    }

    /// An event from a claimed pad. While the game plays it does not become
    /// the pad in use (that is an ordinary pad's: its sticks steer); in a
    /// menu it is a pad like any other.
    pub fn claimed_event(&mut self, id: I, ev: Event, in_use: Option<I>, playing: bool) -> Routed {
        let r = self.event(id, ev, in_use);
        if !playing {
            return r;
        }
        Routed { forward: r.forward.filter(|e| !matches!(e, Event::Axis(..))), took_over: false }
    }

    /// Whether the game may see `b` of pad `id` alone (held, or pressed since the last read,
    /// through its gate).
    pub fn pad_button(&self, id: I, b: Button) -> bool {
        self.pads.get(&id).is_some_and(|p| Self::sees(p, b))
    }

    /// Whether `b` of pad `id` is held now, through its gate (not a press
    /// since let go: [`PadHub::pad_button`] has those too). A Model 3 set's
    /// board model reads on a thread of its own and is handed a press that
    /// is over apart from what is held (`m3::feel::Held::tapped`).
    pub fn pad_held(&self, id: I, b: Button) -> bool {
        self.pads.get(&id).is_some_and(|p| p.gate.passes(b, p.held.contains(&b)))
    }

    fn sees(p: &Pad, b: Button) -> bool {
        p.gate.passes(b, p.held.contains(&b) || pad::tappable(b) && p.taps.contains(&b))
    }

    /// `b` was pressed on pad `id` during play, and the pad's gate (which has seen the press by
    /// now) does not keep it from the game (a hotkey's second half, a press the menu or the
    /// operator mode took): keep it for the game's next read, so a press over before the read
    /// still lasts a frame. Call after the gate.
    pub fn tap(&mut self, id: I, b: Button) {
        if let Some(p) = self.pads.get_mut(&id) {
            if !p.gate.keeps(b) {
                p.taps.insert(b);
            }
        }
    }

    /// Whether any pad's `b` is seen (not a claimed pad's).
    #[cfg(test)]
    pub(crate) fn button(&self, b: Button) -> bool {
        self.pads.iter().any(|(id, p)| !self.is_claimed(*id) && Self::sees(p, b))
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

    /// The buttons pad `id` pressed since the game last read.
    #[cfg(test)]
    fn taps(&self, id: Option<I>) -> &HashSet<Button> {
        id.and_then(|i| self.pads.get(&i)).map_or(&*NO_BUTTONS, |p| &p.taps)
    }

    /// Pad `id`'s gate, or a fresh one.
    #[cfg(test)]
    fn gate(&self, id: Option<I>) -> &Gate {
        id.and_then(|i| self.pads.get(&i)).map_or(&*NO_GATE, |p| &p.gate)
    }

    /// Every pad's gate.
    pub fn gates_mut(&mut self) -> impl Iterator<Item = &mut Gate> {
        self.pads.values_mut().map(|p| &mut p.gate)
    }

    /// The pad left (unplugged, or took a seat): nothing it held stays held.
    pub fn forget(&mut self, id: I) {
        self.pads.remove(&id);
    }

    #[cfg(test)]
    fn knows(&self, id: I) -> bool {
        self.pads.contains_key(&id)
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

    /// The hub and the player's `pad` (the pad in use), fed as `App::poll_pads` and
    /// `App::pad_event` do: the hub, then the pad's gate (a hotkey, else a press), then the tap.
    struct Sim {
        hub: PadHub<u8>,
        pad: Option<u8>,
        now: Instant,
        /// The menu is open (`App::pad_event` gives `press` open = true and the gate keeps it).
        menu: bool,
    }

    impl Sim {
        fn new() -> Sim {
            Sim { hub: PadHub::default(), pad: None, now: Instant::now(), menu: false }
        }

        /// Feed `ev`; true if it opens the menu.
        fn feed(&mut self, id: u8, ev: Event, at_ms: u64, playing: bool) -> bool {
            let now = self.now + ms(at_ms);
            let r = self.hub.event(id, ev, self.pad);
            if r.took_over {
                self.pad = Some(id);
            }
            let mut open = false;
            match r.forward {
                Some(Event::Pressed(b)) => {
                    let gate = self.hub.gate_mut(id);
                    if gate.hotkey(b).is_none() {
                        open = gate.press(b, now, self.menu);
                    }
                    if playing && !open {
                        self.hub.tap(id, b);
                    }
                }
                Some(Event::Released(b)) => self.hub.gate_mut(id).release(b, now),
                _ => {}
            }
            open
        }
    }

    const JUMP: Button = Button::South;

    #[test]
    fn a_tap_on_the_real_pad_survives_a_twin_sending_axis_noise() {
        let mut s = Sim::new();
        // The real pad (1) presses and lets go; the twin (2) jitters its stick around it.
        s.feed(2, Event::Axis(Axis::LeftStickX, 0.03), 0, true);
        s.feed(1, Event::Pressed(JUMP), 0, true);
        s.feed(2, Event::Axis(Axis::LeftStickX, -0.04), 1, true);
        s.feed(1, Event::Released(JUMP), 5, true);
        s.feed(2, Event::Axis(Axis::LeftStickY, 0.02), 6, true);
        assert!(s.hub.button(JUMP), "the press is read, though it was over before the read");
        s.hub.end_read();
        assert!(!s.hub.button(JUMP), "and for one read only");
        assert_eq!(s.pad, Some(1), "noise does not take the controls");
    }

    #[test]
    fn two_pads_pressing_at_once_both_count_and_a_release_on_one_keeps_the_other() {
        let mut s = Sim::new();
        s.feed(1, Event::Pressed(JUMP), 0, true);
        s.feed(2, Event::Pressed(Button::West), 0, true);
        assert!(s.hub.button(JUMP) && s.hub.button(Button::West));
        s.hub.end_read();
        s.feed(1, Event::Released(JUMP), 50, true);
        assert!(!s.hub.button(JUMP) && s.hub.button(Button::West), "pad 2 still holds its button");
        // The same button held on both (a twin): one release does not let it go.
        s.feed(1, Event::Pressed(JUMP), 60, true);
        s.feed(2, Event::Pressed(JUMP), 61, true);
        s.hub.end_read();
        s.feed(1, Event::Released(JUMP), 90, true);
        assert!(s.hub.button(JUMP));
        s.feed(2, Event::Released(JUMP), 95, true);
        assert!(!s.hub.button(JUMP));
    }

    #[test]
    fn select_held_on_one_pad_is_not_dropped_when_the_other_twitches() {
        let mut s = Sim::new();
        // Select is the coin: pressed and let go on pad 1 while pad 2 moves its stick and
        // presses a button in between (it becomes the pad in use).
        s.feed(1, Event::Pressed(Button::Select), 0, true);
        s.feed(2, Event::Axis(Axis::LeftStickX, 0.9), 10, true);
        s.feed(2, Event::Pressed(JUMP), 20, true);
        assert_eq!(s.pad, Some(2));
        s.feed(1, Event::Released(Button::Select), 60, true);
        // Select let go: the gate gives the game the coin as a tap, whatever pad is in use.
        assert!(s.hub.button(Button::Select), "the coin reaches the game");
        s.hub.tick(s.now + ms(60));
        assert!(s.hub.button(Button::Select), "for the length of a tap");
        s.hub.tick(s.now + ms(1000));
        assert!(!s.hub.button(Button::Select));
    }

    #[test]
    fn start_and_select_together_on_one_pad_open_the_menu_whoever_is_in_use() {
        let mut s = Sim::new();
        s.feed(1, Event::Pressed(Button::Select), 0, true);
        assert!(s.feed(1, Event::Pressed(Button::Start), 30, true));
        // Start on one pad and Select on another are two players' buttons, not the chord.
        let mut s = Sim::new();
        s.feed(1, Event::Pressed(Button::Select), 0, true);
        assert!(!s.feed(2, Event::Pressed(Button::Start), 30, true));
    }

    #[test]
    fn takeover_needs_a_press_or_half_a_stick() {
        let mut s = Sim::new();
        s.feed(1, Event::Axis(Axis::LeftStickX, 0.2), 0, true);
        assert_eq!(s.pad, None);
        s.feed(1, Event::Axis(Axis::LeftStickX, 0.6), 1, true);
        assert_eq!(s.pad, Some(1));
        s.feed(2, Event::Axis(Axis::RightStickY, -0.49), 2, true);
        assert_eq!(s.pad, Some(1));
        s.feed(2, Event::Axis(Axis::RightStickY, -0.5), 3, true);
        assert_eq!(s.pad, Some(2));
        s.feed(1, Event::Pressed(JUMP), 4, true);
        assert_eq!(s.pad, Some(1), "a press takes it back");
    }

    #[test]
    fn a_pad_set_elsewhere_is_taken_back_by_a_press_after_link_play() {
        // The player set the pad in use to B by hand; back in single play, A's press takes over
        // (the hub does not keep a copy that could say A is already the one).
        let mut s = Sim::new();
        s.feed(1, Event::Pressed(JUMP), 0, true);
        assert_eq!(s.pad, Some(1));
        s.pad = Some(2); // link play: `self.pad = Some(B)`
        s.feed(1, Event::Released(JUMP), 10, true);
        assert_eq!(s.pad, Some(2));
        s.feed(1, Event::Pressed(JUMP), 20, true);
        assert_eq!(s.pad, Some(1), "A's press is a takeover again");
        // A pad that is unplugged: the player clears its own copy and the hub forgets it.
        s.hub.forget(1);
        s.pad = None;
        assert!(!s.hub.knows(1) && !s.hub.button(JUMP));
    }

    #[test]
    fn a_pad_not_in_use_gives_its_buttons_to_the_menu_not_its_sticks() {
        let mut h = PadHub::<u8>::default();
        assert!(h.event(1, Event::Pressed(JUMP), None).took_over);
        assert_eq!(h.event(2, Event::Axis(Axis::LeftStickX, 0.1), Some(1)).forward, None);
        assert_eq!(h.event(2, Event::Released(Button::East), Some(1)).forward, Some(Event::Released(Button::East)));
        let axis = Event::Axis(Axis::LeftStickX, 0.1);
        assert_eq!(h.event(1, axis, Some(1)).forward, Some(axis));
    }

    #[test]
    fn a_hotkeys_second_half_is_not_a_tap_for_the_game() {
        let mut s = Sim::new();
        // Select held, then RB (quick save) pressed and let go within a frame.
        s.feed(1, Event::Pressed(Button::Select), 0, true);
        s.feed(1, Event::Pressed(Button::RightTrigger), 100, true);
        s.feed(1, Event::Released(Button::RightTrigger), 103, true);
        assert!(!s.hub.button(Button::RightTrigger), "no one-frame leak after the release clears `kept`");
        // The same button alone is the game's.
        s.feed(1, Event::Released(Button::Select), 200, true);
        s.hub.end_read();
        s.feed(1, Event::Pressed(Button::RightTrigger), 300, true);
        s.feed(1, Event::Released(Button::RightTrigger), 303, true);
        assert!(s.hub.button(Button::RightTrigger));
    }

    #[test]
    fn a_press_the_menu_keeps_is_not_a_tap_either() {
        // The menu opened in the same batch of events (a chord's second press): the gate
        // keeps the button, and the press must not come back as a tap once the release
        // lets go of `kept`.
        let mut s = Sim::new();
        s.menu = true;
        s.feed(1, Event::Pressed(JUMP), 0, true);
        assert!(!s.hub.button(JUMP), "kept from the game while held");
        s.feed(1, Event::Released(JUMP), 5, true);
        assert!(!s.hub.button(JUMP), "and no one-frame tap after the release");
        // With the menu shut the same press and release is a tap.
        s.menu = false;
        s.feed(1, Event::Pressed(JUMP), 10, true);
        s.feed(1, Event::Released(JUMP), 12, true);
        assert!(s.hub.button(JUMP));
    }

    #[test]
    fn a_pads_taps_and_gate_are_the_hubs() {
        // The pad's gate over (held or tapped).
        let mut s = Sim::new();
        s.feed(1, Event::Pressed(JUMP), 0, true);
        s.feed(1, Event::Released(JUMP), 4, true);
        let read = |s: &Sim, b: Button| s.hub.gate(Some(1)).passes(b, s.hub.taps(Some(1)).contains(&b));
        assert!(read(&s, JUMP), "a tap shorter than a frame reaches P1");
        s.hub.end_read();
        assert!(!read(&s, JUMP));
        assert!(s.hub.taps(None).is_empty() && s.hub.taps(Some(9)).is_empty());
    }

    #[test]
    fn presses_outside_play_are_not_kept_and_a_pad_that_left_holds_nothing() {
        let mut s = Sim::new();
        s.feed(1, Event::Pressed(JUMP), 0, false);
        s.feed(1, Event::Released(JUMP), 3, false);
        assert!(!s.hub.button(JUMP), "pressed in a menu: not the game's");
        s.feed(1, Event::Pressed(Button::West), 10, true);
        assert!(s.hub.button(Button::West));
        s.hub.forget(1);
        assert!(!s.hub.button(Button::West));
    }

    #[test]
    fn menu_keeps_buttons_from_the_game_per_pad() {
        let mut s = Sim::new();
        s.feed(1, Event::Pressed(Button::Start), 0, true);
        s.hub.gate_mut(1).menu_changed();
        assert!(!s.hub.button(Button::Start), "Start held when the menu opened is kept from the game");
        assert!(s.hub.gates_mut().count() == 1);
    }
}
