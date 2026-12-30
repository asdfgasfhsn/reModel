//! The rules of who plays, without a controller, a window or a file.

use super::*;
use crate::players::Shoulders;

const DESK: Who<u32> = Who::Desk;

fn pad(id: u32) -> Who<u32> {
    Who::Pad(id)
}

fn key(name: &str, place: u64) -> PadKey {
    PadKey {
        name: name.to_string(),
        uuid: format!("u-{}", name.replace(' ', "_")),
        serial: None,
        place: (place > 0).then_some(place),
    }
}

fn ctx(players: usize) -> Ctx<'static, u32> {
    Ctx { kind: Cabinet::Gun, players, rigs: &[], claimed: &[], applies: true }
}

fn of(kind: Cabinet, players: usize) -> Ctx<'static, u32> {
    Ctx { kind, ..ctx(players) }
}

/// A model with these pads connected: id, model name, place (0: not told).
fn with(pads: &[(u32, &str, u64)]) -> Players<u32> {
    let mut m = Players::default();
    m.sight_all(pads.iter().map(|&(id, n, p)| (id, key(n, p), "Wired".to_string(), false)).collect());
    m
}

fn plug(m: &mut Players<u32>, id: u32, name: &str, place: u64) {
    m.sight(id, key(name, place), "Wired".into(), false);
}

fn who(m: &Players<u32>, c: &Ctx<u32>, devices: &[Who<u32>]) -> Vec<Option<usize>> {
    devices.iter().map(|&d| m.plays(d, c)).collect()
}

struct Clock(Instant);

impl Clock {
    fn new() -> Clock {
        Clock(Instant::now())
    }

    /// A moment later than any before.
    fn next(&mut self) -> Instant {
        self.0 += Duration::from_secs(1);
        self.0
    }
}

fn join(m: &mut Players<u32>, t: &mut Clock, w: Who<u32>, c: &Ctx<u32>) -> Option<usize> {
    m.join(w, presses::SHOULDERS, c, t.next())
}

#[test]
fn just_you_is_every_device_as_player_one() {
    let m = with(&[(1, "a", 1), (2, "b", 2)]);
    for n in 1..=4 {
        let c = ctx(n);
        assert!(!m.is_set(&c));
        assert_eq!(who(&m, &c, &[DESK, pad(1), pad(2)]), [Some(0); 3]);
        assert_eq!(m.pads_of(0, &c), [1, 2]);
        assert!(m.pads_of(1, &c).is_empty() && m.missing(&c).is_empty());
    }
}

/// NOTES, "One person, two pads": both play, last touched is in charge; to
/// stop the spare, set who plays and keep.
#[test]
fn case_one_person_two_pads() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), ctx(2), Clock::new());
    assert_eq!(m.in_charge(0, &c), None, "nothing used yet");
    m.press(pad(1), t.next());
    assert_eq!(m.in_charge(0, &c), Some(pad(1)));
    m.press(pad(2), t.next());
    assert_eq!(m.in_charge(0, &c), Some(pad(2)));
    join(&mut m, &mut t, pad(1), &c);
    m.keep(Some(Scope::Every), &c);
    assert_eq!(who(&m, &c, &[DESK, pad(1), pad(2)]), [None, Some(0), None]);
    m.press(pad(2), t.next());
    assert_eq!(m.in_charge(0, &c), Some(pad(1)), "the spare cannot take over");
}

/// NOTES, "Mouse plus pad in a gun game, alone": both aim gun 1; the mouse no
/// longer makes the pad player 2.
#[test]
fn case_mouse_and_pad_alone_in_a_gun_game() {
    let (mut m, c, mut t) = (with(&[(1, "gun", 1)]), ctx(2), Clock::new());
    let sweep = |m: &mut Players<u32>, t: &mut Clock| {
        let now = t.next();
        m.mouse_moved((0.0, 0.0), now);
        m.mouse_moved((300.0, 10.0), now + MOUSE_HOLD);
    };
    m.press(pad(1), t.next());
    assert_eq!(m.aim(0, &c), Some(pad(1)));
    sweep(&mut m, &mut t);
    assert_eq!(m.aim(0, &c), Some(DESK));
    assert_eq!(who(&m, &c, &[DESK, pad(1)]), [Some(0); 2]);
    assert_eq!(m.aim(1, &c), None, "nobody aims gun 2");
    m.press(pad(1), t.next());
    assert_eq!(m.aim(0, &c), Some(pad(1)), "a trigger takes it back");
}

/// NOTES, "Mouse and pad, two people": player 1 clicks, player 2 holds both
/// shoulders.
#[test]
fn case_mouse_and_pad_two_people() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1)]), ctx(2), Clock::new());
    m.start_again();
    assert_eq!(m.join(DESK, presses::CLICK, &c, t.next()), Some(0));
    assert_eq!(join(&mut m, &mut t, pad(1), &c), Some(1));
    assert_eq!(who(&m, &c, &[DESK, pad(1)]), [Some(0), Some(1)]);
    assert_eq!((m.aim(0, &c), m.aim(1, &c)), (Some(DESK), Some(pad(1))));
}

/// NOTES, "Two light guns": each pulls its trigger in turn (guns that are
/// gamepads; two mouse-mode guns are one mouse until #22).
#[test]
fn case_two_light_guns() {
    let (mut m, c, mut t) = (with(&[(1, "gun", 1), (2, "gun", 2)]), ctx(2), Clock::new());
    m.start_again();
    assert_eq!(m.join(pad(2), presses::BUTTON, &c, t.next()), Some(0));
    assert_eq!(m.join(pad(1), presses::BUTTON, &c, t.next()), Some(1));
    assert_eq!((m.aim(0, &c), m.aim(1, &c)), (Some(pad(2)), Some(pad(1))));
}

/// NOTES, "Two twins": press order decides, and the lamp says which.
#[test]
fn case_two_identical_pads() {
    for order in [[1, 2], [2, 1]] {
        let (mut m, c, mut t) = (with(&[(1, "DualSense", 1), (2, "DualSense", 2)]), ctx(2), Clock::new());
        assert_eq!(join(&mut m, &mut t, pad(order[0]), &c), Some(0));
        assert_eq!(join(&mut m, &mut t, pad(order[1]), &c), Some(1));
        m.press(pad(order[1]), Instant::now());
        assert!(m.lit(1, &c) && !m.lit(0, &c));
    }
}

/// NOTES, "Wheel with separate pedals": what was set up together comes in
/// together.
#[test]
fn case_a_wheel_brings_its_pedals() {
    let mut m = with(&[(9, "pad", 9)]);
    for (id, name) in [(1, "wheel"), (2, "pedals"), (3, "shifter")] {
        m.sight(id, key(name, u64::from(id)), "Wired".into(), true);
    }
    let rigs = vec![vec![1, 2, 3]];
    let c = Ctx { rigs: &rigs, ..of(Cabinet::Driving, 1) };
    let mut t = Clock::new();
    assert_eq!(m.pads(), 1, "a wheel is no gamepad");
    assert_eq!(join(&mut m, &mut t, pad(2), &c), Some(0), "pressed on the pedals");
    assert_eq!(who(&m, &c, &[pad(1), pad(2), pad(3), pad(9)]), [Some(0), Some(0), Some(0), None]);
    assert_eq!(m.describe(0, &c).unwrap(), ("pedals".into(), "With wheel and shifter".into()));
    // Each is needed, and is waited for.
    m.unplug(2);
    assert_eq!((m.missing(&c), m.describe(0, &c).unwrap()), (vec![0], ("pedals".into(), "Not connected".into())));
    plug(&mut m, 4, "pedals", 2);
    assert!(m.missing(&c).is_empty());
    // A rig read later (another game's controls) counts too.
    let mut m = with(&[]);
    m.sight(1, key("wheel", 1), String::new(), true);
    m.sight(2, key("pedals", 2), String::new(), true);
    join(&mut m, &mut t, pad(1), &of(Cabinet::Driving, 1));
    assert_eq!(m.plays(pad(2), &of(Cabinet::Driving, 1)), None);
    assert_eq!(m.plays(pad(2), &c), Some(0));
}

/// Two sticks set up as twin sticks are one player's, and two such pairs are two.
#[test]
fn twin_sticks_are_one_players() {
    let m0 = [(1, "stick", 1), (2, "stick", 2), (3, "pad", 3)];
    let (mut m, mut t) = (with(&m0), Clock::new());
    let rigs = vec![vec![1, 2]];
    let c = Ctx { rigs: &rigs, claimed: &[1, 2], ..of(Cabinet::TwinStick, 2) };
    assert_eq!(join(&mut m, &mut t, pad(1), &c), Some(0));
    assert_eq!(join(&mut m, &mut t, pad(2), &c), None, "in already, with the first");
    assert_eq!(join(&mut m, &mut t, pad(3), &c), Some(1));
    assert_eq!(who(&m, &c, &[pad(1), pad(2), pad(3)]), [Some(0), Some(0), Some(1)]);
    assert_eq!(m.in_charge(0, &c), None, "their sticks are read by what names them");
}

/// NOTES, "Couple, one pad and a keyboard".
#[test]
fn case_one_pad_and_a_keyboard() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1)]), ctx(2), Clock::new());
    m.start_again();
    assert_eq!(join(&mut m, &mut t, pad(1), &c), Some(0));
    assert_eq!(m.join(DESK, presses::SPACE, &c, t.next()), Some(1));
    assert_eq!(m.join(DESK, presses::CLICK, &c, t.next()), None, "mouse and keyboard are one player's");
    assert_eq!(who(&m, &c, &[pad(1), DESK]), [Some(0), Some(1)]);
}

/// NOTES, "Set up months ago": kept for light gun games, and only for them.
#[test]
fn case_set_up_months_ago() {
    let (mut m, gun, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), ctx(2), Clock::new());
    join(&mut m, &mut t, pad(1), &gun);
    join(&mut m, &mut t, pad(2), &gun);
    m.keep(Some(Scope::Kind), &gun);
    assert_eq!(m.kept_as(&gun), Some(Scope::Kind));
    assert!(m.take_dirty());
    let mut next = Players::<u32>::from_text(&m.to_text());
    plug(&mut next, 7, "b", 2);
    plug(&mut next, 8, "a", 1);
    assert_eq!(next.begin_game(&gun), None);
    assert_eq!(next.kept_as(&gun), Some(Scope::Kind));
    assert_eq!(who(&next, &gun, &[pad(8), pad(7), DESK]), [Some(0), Some(1), None]);
    assert!(!next.is_set(&of(Cabinet::StickAndButtons, 2)));
    // "Not kept" is one move away: the run keeps them, the file does not.
    next.keep(None, &gun);
    assert!(next.is_set(&gun) && next.to_text().is_empty(), "{}", next.to_text());
}

#[test]
fn the_narrower_kept_setup_wins_and_what_is_set_now_wins_over_both() {
    let (mut m, mut t) = (with(&[(1, "a", 1), (2, "b", 2), (3, "c", 3)]), Clock::new());
    let (gun, fight) = (ctx(2), of(Cabinet::StickAndButtons, 2));
    join(&mut m, &mut t, pad(1), &gun);
    m.keep(Some(Scope::Every), &gun);
    m.start_again();
    join(&mut m, &mut t, pad(2), &gun);
    assert_eq!(m.plays(pad(2), &fight), Some(0), "set in this run: for every game");
    assert_eq!(m.kept_as(&gun), None);
    m.keep(Some(Scope::Kind), &gun);
    assert_eq!((m.plays(pad(2), &gun), m.plays(pad(1), &gun)), (Some(0), None));
    assert_eq!((m.plays(pad(1), &fight), m.plays(pad(2), &fight)), (Some(0), None));
    assert_eq!((m.kept_as(&gun), m.kept_as(&fight)), (Some(Scope::Kind), Some(Scope::Every)));
    // "Every game" chosen over a kind's: the kind's goes, or it would win.
    m.keep(Some(Scope::Every), &gun);
    assert_eq!((m.kept_as(&gun), m.plays(pad(2), &fight)), (Some(Scope::Every), Some(0)));
}

#[test]
fn saving_and_reading_keeps_every_device() {
    let mut m = with(&[(1, "Sample wheel", 1), (2, "pedals", 0), (3, "Xbox Wireless Controller", 3)]);
    let mut t = Clock::new();
    let rigs = vec![vec![1, 2]];
    let c = Ctx { rigs: &rigs, ..of(Cabinet::Driving, 4) };
    join(&mut m, &mut t, pad(1), &c);
    m.join(DESK, presses::SPACE, &c, t.next());
    let now = t.next();
    m.join(pad(3), presses::SHOULDERS, &c, now);
    // The same controller seen twice.
    plug(&mut m, 4, "virtual", 0);
    m.join(pad(4), presses::SHOULDERS, &c, now + Duration::from_millis(5));
    m.keep(Some(Scope::Kind), &c);
    m.keep(Some(Scope::Every), &of(Cabinet::StickAndButtons, 2));
    m.choose_rumble(3);
    let text = m.to_text();
    assert_eq!(Players::<u32>::from_text(&text).to_text(), text);
    assert!(text.contains("3 also pad u-virtual - - virtual\n"), "{text}");
    assert!(text.contains("2 has desk\n"), "{text}");
    assert_eq!(Players::<u32>::from_text("garbage\n[kind nothing]\n1 has desk\n[every]\n9 has desk\n").to_text(), "");
}

/// An existing `seats.txt` is not this file: everyone starts at just you.
#[test]
fn an_old_seats_file_is_nothing() {
    let old = "keyboard 2\npad 1 u-a a\nplace 1 0000000000000001\nrumble u-a a\n";
    let mut m = Players::<u32>::from_text(old);
    plug(&mut m, 1, "a", 1);
    assert!(!m.is_set(&ctx(2)));
}

#[test]
fn unplugged_devices_are_waited_for_and_return_in_any_order() {
    let (mut m, mut t) = (with(&[(1, "a", 1), (2, "a", 2), (3, "a", 3)]), Clock::new());
    let c = ctx(4);
    for id in 1..=3 {
        join(&mut m, &mut t, pad(id), &c);
    }
    for id in 1..=3 {
        m.unplug(id);
    }
    assert_eq!(m.missing(&c), [0, 1, 2]);
    for (id, place) in [(13, 3), (11, 1), (12, 2)] {
        plug(&mut m, id, "a", place);
    }
    assert!(m.missing(&c).is_empty());
    assert_eq!(who(&m, &c, &[pad(11), pad(12), pad(13)]), [Some(0), Some(1), Some(2)]);
}

/// Another device that presses takes the lost player's place.
#[test]
fn a_press_takes_a_lost_players_place_before_a_free_one() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2), (3, "c", 3)]), ctx(4), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    m.unplug(1);
    assert_eq!(m.describe(0, &c), Some(("a".into(), "Not connected".into())));
    assert_eq!(m.plays(pad(3), &c), None, "not by plugging in or pressing a button");
    m.press(pad(3), t.next());
    assert_eq!(m.plays(pad(3), &c), None);
    assert_eq!(join(&mut m, &mut t, pad(3), &c), Some(0));
    // The old one, back, has no place any more.
    plug(&mut m, 4, "a", 1);
    assert_eq!(who(&m, &c, &[pad(3), pad(2), pad(4)]), [Some(0), Some(1), None]);
}

#[test]
fn one_player_whose_device_is_absent_starts_as_just_you() {
    let (mut m, c, mut t) = (with(&[(1, "Sample wheel", 1)]), of(Cabinet::Driving, 1), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    m.keep(Some(Scope::Every), &c);
    assert_eq!(m.begin_game(&c), None);
    assert_eq!(m.plays(DESK, &c), None);
    m.unplug(1);
    assert_eq!(m.missing(&c), [0], "lost in play: the player is told of");
    assert_eq!(m.begin_game(&c), Some("Sample wheel".into()));
    assert!(!m.is_set(&c) && m.plays(DESK, &c) == Some(0));
    plug(&mut m, 2, "Sample wheel", 1);
    assert!(!m.is_set(&c), "anything plays this time");
    assert_eq!(m.begin_game(&c), None);
    assert_eq!(m.plays(DESK, &c), None, "kept, and back");
    // Two players are not given up like that.
    let c = ctx(2);
    join(&mut m, &mut t, DESK, &c);
    m.unplug(2);
    assert_eq!(m.begin_game(&c), None);
    assert!(m.is_set(&c) && m.missing(&c) == [0]);
}

#[test]
fn take_out_swap_and_start_again() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2), (3, "c", 3)]), ctx(4), Clock::new());
    for id in 1..=3 {
        join(&mut m, &mut t, pad(id), &c);
    }
    m.take_out(1, &c);
    assert_eq!(who(&m, &c, &[pad(1), pad(2), pad(3)]), [Some(0), None, Some(2)], "the others keep their numbers");
    assert_eq!(join(&mut m, &mut t, pad(2), &c), Some(1), "the next press fills the gap");
    assert!(m.swap(0, 2, &c));
    assert!(m.swap(1, 3, &c), "to a free place");
    assert!(!m.swap(0, 4, &c) && !m.swap(1, 1, &c));
    assert_eq!(who(&m, &c, &[pad(1), pad(2), pad(3)]), [Some(2), Some(3), Some(0)]);
    for p in 0..4 {
        m.take_out(p, &c);
    }
    assert!(!m.is_set(&c), "taking out the last goes back to just you");
    join(&mut m, &mut t, pad(1), &c);
    m.start_again();
    assert!(!m.is_set(&c), "done with nobody in is just you");
}

/// Two pads on one cabinet's two places and no more; a full set takes nobody.
#[test]
fn a_cabinet_takes_two() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2), (3, "c", 3)]), ctx(2), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    assert_eq!(join(&mut m, &mut t, pad(3), &c), None);
    assert_eq!(m.plays(pad(3), &c), None);
    assert_eq!(m.plays(pad(2), &ctx(1)), None, "a game of one player has no player 2");
}

/// Issue 32: one controller seen twice works in every mode.
#[test]
fn a_controller_seen_twice_is_one_player() {
    let c = ctx(2);
    let pads = [(1, "real", 1), (2, "virtual", 0)];
    // Just you: both are player 1.
    assert_eq!(who(&with(&pads), &c, &[pad(1), pad(2)]), [Some(0); 2]);
    for order in [[1, 2], [2, 1]] {
        let (mut m, mut t) = (with(&pads), Clock::new());
        let now = t.next();
        assert_eq!(m.join(pad(order[0]), presses::SHOULDERS, &c, now), Some(0));
        assert_eq!(m.join(pad(order[1]), presses::SHOULDERS, &c, now + Duration::from_millis(8)), Some(0));
        assert_eq!(who(&m, &c, &[pad(1), pad(2)]), [Some(0); 2], "one player, no second");
        // Either alone is enough.
        m.unplug(2);
        assert!(m.missing(&c).is_empty());
        plug(&mut m, 2, "virtual", 0);
        m.unplug(1);
        assert!(m.missing(&c).is_empty());
    }
    // Apart in time, or another press: two controllers.
    for (press, after) in [(presses::SHOULDERS, 200), (presses::BUTTON + 1, 8)] {
        let (mut m, now) = (with(&pads), Instant::now());
        m.join(pad(1), presses::SHOULDERS, &c, now);
        assert_eq!(m.join(pad(2), press, &c, now + Duration::from_millis(after)), Some(1));
    }
    // One already in presses first, its other self a moment later.
    let (mut m, mut t) = (with(&pads), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    let now = t.next();
    assert_eq!(m.join(pad(1), presses::SHOULDERS, &c, now), None);
    assert_eq!(m.join(pad(2), presses::SHOULDERS, &c, now + Duration::from_millis(3)), Some(0));
    // Two players who are both in and press as one stay two.
    let (mut m, mut t) = (with(&pads), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    let now = t.next();
    m.join(pad(1), presses::SHOULDERS, &c, now);
    m.join(pad(2), presses::SHOULDERS, &c, now);
    assert_eq!(who(&m, &c, &[pad(1), pad(2)]), [Some(0), Some(1)]);
}

#[test]
fn both_shoulders_held_together_is_told_once() {
    let mut s = Shoulders::<u32>::default();
    let t = Instant::now();
    s.button(1, false, true, t);
    assert!(s.due(t + SHOULDERS_HOLD).is_empty(), "one is not both");
    s.button(1, true, true, t);
    assert!(s.due(t + SHOULDERS_HOLD / 2).is_empty(), "not held long enough");
    assert_eq!(s.due(t + SHOULDERS_HOLD), [(1, t + SHOULDERS_HOLD, presses::SHOULDERS)]);
    assert!(s.due(t + SHOULDERS_HOLD * 3).is_empty(), "once");
    s.button(1, true, false, t);
    s.button(1, true, true, t);
    assert_eq!(s.due(t + SHOULDERS_HOLD).len(), 1);
}

// What says a device was used on purpose.

#[test]
fn a_drifting_stick_or_a_nudged_mouse_takes_nothing_over() {
    let (mut m, c) = (with(&[(1, "a", 1), (2, "drifts", 2)]), ctx(1));
    let t = Instant::now();
    m.press(pad(1), t);
    // Drift, and a knock over half way that is gone at once.
    m.axis(2, 0, 0.3, t);
    m.axis(2, 0, 0.9, t);
    m.axis(2, 0, 0.1, t + AXIS_HOLD / 2);
    m.tick(t + AXIS_HOLD * 2);
    assert_eq!(m.in_charge(0, &c), Some(pad(1)));
    // A bump of the desk: a few pixels, then a jump that is over at once.
    for (x, at) in [(0.0, 0), (6.0, 40), (12.0, 400), (90.0, 410), (90.0, 420)] {
        m.mouse_moved((x, 0.0), t + Duration::from_millis(at));
    }
    assert_eq!(m.in_charge(0, &c), Some(pad(1)));
    // Slow creep, with rests between, is no travel.
    for i in 0..20 {
        m.mouse_moved((f64::from(i) * 9.0, 0.0), t + Duration::from_millis(1000 + u64::from(i as u32) * 300));
    }
    assert_eq!(m.in_charge(0, &c), Some(pad(1)));
    // Held over, or moved in earnest, they do.
    let later = t + Duration::from_secs(20);
    m.axis(2, 0, -0.8, later);
    m.tick(later + AXIS_HOLD / 2);
    assert_eq!(m.in_charge(0, &c), Some(pad(1)));
    m.tick(later + AXIS_HOLD);
    assert_eq!(m.in_charge(0, &c), Some(pad(2)));
    // One that stays held does not take it back again from a press.
    m.press(pad(1), later + AXIS_HOLD);
    m.tick(later + AXIS_HOLD * 5);
    assert_eq!(m.in_charge(0, &c), Some(pad(1)));
    for i in 0..10 {
        m.mouse_moved((f64::from(i) * 8.0, 0.0), later + Duration::from_millis(1000 + u64::from(i as u32) * 20));
    }
    // The mouse takes the aim; the sticks and pedals are never its.
    assert_eq!((m.aim(0, &c), m.in_charge(0, &c)), (Some(DESK), Some(pad(1))));
}

#[test]
fn a_key_takes_neither_the_aim_nor_the_pedals() {
    let (mut m, c, mut t) = (with(&[(1, "gun", 1)]), ctx(2), Clock::new());
    m.press(pad(1), t.next());
    m.press(DESK, t.next());
    assert_eq!((m.in_charge(0, &c), m.aim(0, &c)), (Some(pad(1)), Some(pad(1))));
    m.click(t.next());
    assert_eq!(m.aim(0, &c), Some(DESK));
}

// Report 4, "role or player changes the user did not ask for".

/// 1: mouse motion moved the pad from gun 1 to gun 2 for the rest of the run.
#[test]
fn unasked_1_mouse_motion_moves_no_player() {
    let (mut m, c, t) = (with(&[(1, "a", 1)]), ctx(2), Instant::now());
    let before = m.to_text();
    for i in 0..50 {
        m.mouse_moved((f64::from(i) * 30.0, 0.0), t + Duration::from_millis(20 * i as u64));
    }
    assert_eq!(who(&m, &c, &[DESK, pad(1)]), [Some(0); 2]);
    assert!(!m.is_set(&c) && m.to_text() == before && !m.take_dirty());
}

/// 2: choosing the rumble controller made it player 1 and the keyboard player 2.
#[test]
fn unasked_2_choosing_rumble_moves_no_player() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), ctx(2), Clock::new());
    assert!(m.choose_rumble(2));
    assert_eq!(who(&m, &c, &[DESK, pad(1), pad(2)]), [Some(0); 3]);
    assert_eq!(m.rumble_for(&c, Some(1)), Some(2));
    // With players set, the rumble is player 1's own, whatever was chosen.
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    assert_eq!(m.rumble_for(&c, Some(2)), Some(1));
    m.choose_rumble(1);
    assert_eq!(who(&m, &c, &[pad(1), pad(2)]), [Some(0), Some(1)]);
    // A player 1 on the keyboard rumbles nobody else's controller.
    m.start_again();
    join(&mut m, &mut t, DESK, &c);
    join(&mut m, &mut t, pad(1), &c);
    assert_eq!(m.rumble_for(&c, Some(1)), None);
}

/// 4: one global memory made a pad player 2 in games nobody chose that for.
#[test]
fn unasked_4_no_old_memory_seats_anyone() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1)]), of(Cabinet::Driving, 4), Clock::new());
    join(&mut m, &mut t, DESK, &c);
    join(&mut m, &mut t, pad(1), &c);
    // Not kept: gone when reModel closes.
    let mut next = Players::<u32>::from_text(&m.to_text());
    plug(&mut next, 1, "a", 1);
    assert_eq!(who(&next, &ctx(2), &[DESK, pad(1)]), [Some(0); 2]);
    // Kept for driving games: nothing to do with a gun game.
    m.keep(Some(Scope::Kind), &c);
    let mut next = Players::<u32>::from_text(&m.to_text());
    plug(&mut next, 1, "a", 1);
    assert_eq!(who(&next, &ctx(2), &[DESK, pad(1)]), [Some(0); 2]);
}

/// 5: another pad of the same model took the first one's seat.
#[test]
fn unasked_5_another_pad_of_the_model_takes_no_place() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), ctx(2), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    m.unplug(1);
    // A spare that was there when it went does not take over; one of the model
    // arriving, the only one, is the same one in another port.
    assert_eq!(m.missing(&c), vec![0]);
    plug(&mut m, 3, "a", 77);
    assert_eq!((m.plays(pad(3), &c), m.missing(&c)), (Some(0), vec![]));
    // Where the system cannot tell them apart, one of one is taken to be it.
    let mut m = with(&[(1, "a", 0), (2, "b", 2)]);
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    m.unplug(1);
    plug(&mut m, 3, "a", 0);
    assert_eq!(m.plays(pad(3), &c), Some(0));
}

/// 6: in split screen, any button on an unseated pad joined it, and it was remembered.
#[test]
fn unasked_6_a_button_joins_nobody() {
    let (mut m, c, t) = (with(&[(1, "a", 1), (2, "b", 2)]), of(Cabinet::Driving, 4), Instant::now());
    m.join(DESK, presses::SPACE, &c, t);
    m.press(pad(1), t);
    m.axis(2, 0, 1.0, t);
    m.tick(t + AXIS_HOLD);
    assert_eq!(who(&m, &c, &[DESK, pad(1), pad(2)]), [Some(0), None, None]);
}

/// 7: whichever pad moved took the sticks and pedals, and a held pedal let go.
#[test]
fn unasked_7_a_spare_cannot_take_a_set_players_pedals() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "spare", 2)]), of(Cabinet::Driving, 1), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    m.press(pad(2), t.next());
    m.axis(2, 0, 1.0, t.next());
    m.tick(t.next());
    assert_eq!((m.in_charge(0, &c), m.pads_of(0, &c)), (Some(pad(1)), vec![1]));
}

/// 8: a replacement pad played as player 1 by itself.
#[test]
fn unasked_8_a_replacement_waits_to_be_asked() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), ctx(2), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    m.unplug(2);
    plug(&mut m, 3, "new", 3);
    m.press(pad(3), t.next());
    assert_eq!((m.plays(pad(3), &c), m.missing(&c)), (None, vec![1]));
}

/// 9: naming a pad in the controls took its seat away.
#[test]
fn unasked_9_a_pad_the_controls_name_stays_its_players() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), ctx(2), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    let named = Ctx { claimed: &[2], ..c };
    assert_eq!(who(&m, &named, &[pad(1), pad(2)]), [Some(0), Some(1)]);
}

/// 10: a device read as a wheel from now on lost its seat.
#[test]
fn unasked_10_a_device_read_another_way_stays_its_players() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), ctx(2), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    m.sight(2, key("b", 2), "Wired".into(), true);
    assert_eq!(who(&m, &c, &[pad(1), pad(2)]), [Some(0), Some(1)]);
}

/// 11: two of one model with no place to tell them were taken in order, silently.
#[test]
fn unasked_11_twins_that_cannot_be_told_apart_are_not_guessed() {
    let (mut m, c, mut t) = (with(&[(1, "a", 0), (2, "a", 0)]), ctx(2), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    m.keep(Some(Scope::Every), &c);
    let mut next = with(&[]);
    next = Players { live: std::mem::take(&mut next.live), ..Players::from_text(&m.to_text()) };
    next.sight_all(vec![(5, key("a", 0), String::new(), false), (6, key("a", 0), String::new(), false)]);
    assert_eq!(who(&next, &c, &[pad(5), pad(6)]), [None, None]);
    assert_eq!(next.missing(&c), [0, 1]);
    // They are asked: each presses.
    assert_eq!(join(&mut next, &mut t, pad(6), &c), Some(0));
    assert_eq!(join(&mut next, &mut t, pad(5), &c), Some(1));
    // One unplugged while the other stays can only be itself.
    // (Its twin stays connected: it waits to be asked.)
    next.unplug(5);
    plug(&mut next, 7, "a", 0);
    assert_eq!(next.plays(pad(7), &c), None);
    assert_eq!(join(&mut next, &mut t, pad(7), &c), Some(1));
}

/// 12: moving or clicking the mouse hid another player's crosshair.
#[test]
fn unasked_12_the_mouse_leaves_another_players_aim_alone() {
    let (mut m, c, mut t) = (with(&[(1, "gun", 1), (2, "gun", 2)]), ctx(2), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    m.click(t.next());
    assert_eq!((m.aim(0, &c), m.aim(1, &c)), (Some(pad(1)), Some(pad(2))));
}

#[test]
fn outside_a_game_of_your_own_nothing_set_applies() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), ctx(2), Clock::new());
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    let net = Ctx { applies: false, ..c };
    assert_eq!(who(&m, &net, &[DESK, pad(1), pad(2)]), [Some(0); 3]);
    assert!(!m.is_set(&net) && m.join(pad(1), 1, &net, t.next()).is_none());
    assert!(m.is_set(&c), "as they were");
}

#[test]
fn the_keyboard_can_be_kept_out() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1)]), of(Cabinet::Driving, 2), Clock::new());
    m.set_desk(false);
    assert_eq!(who(&m, &c, &[DESK, pad(1)]), [None, Some(0)]);
    assert_eq!(join(&mut m, &mut t, DESK, &c), None);
    m.set_desk(true);
    assert_eq!(m.plays(DESK, &c), Some(0));
}

#[test]
fn the_rumble_choice_survives_unplugging_and_a_restart() {
    let mut m = with(&[(1, "a", 1), (2, "a", 2)]);
    assert!(m.choose_rumble(2) && !m.choose_rumble(2) && !m.choose_rumble(9));
    for order in [[1, 2], [2, 1]] {
        let mut next = Players::<u32>::from_text(&m.to_text());
        order.iter().for_each(|&p| plug(&mut next, p + 10, "a", u64::from(p)));
        assert_eq!(next.rumble_pad(), Some(12));
    }
    m.unplug(2);
    assert_eq!(m.rumble_pad(), Some(1), "the other of its model meanwhile");
    m.clear_rumble();
    assert!(!m.rumble_chosen() && m.to_text().is_empty());
}

/// A second number of players in the same game: a one-player game is not left
/// dead by a setup for two.
#[test]
fn a_setup_for_two_does_not_silence_a_one_player_game() {
    let mut t = Clock::new();
    let mut m = with(&[(1, "a", 1), (2, "b", 2)]);
    let two = ctx(2);
    join(&mut m, &mut t, pad(1), &two);
    join(&mut m, &mut t, pad(2), &two);
    m.take_out(0, &two);
    let one = ctx(1);
    assert!(!m.is_set(&one));
    assert_eq!(who(&m, &one, &[DESK, pad(1), pad(2)]), [Some(0); 3]);
    assert!(m.is_set(&two), "and the two-player game keeps its second");
    // Player 1's controller gone, in a one-player game.
    join(&mut m, &mut t, pad(1), &two);
    m.unplug(1);
    m.play_on(&one);
    assert_eq!(who(&m, &one, &[DESK, pad(2)]), [Some(0); 2]);
    assert_eq!(m.begin_game(&one), Some("a".to_string()));
    // Nobody set for this game has a device here: just you.
    m.unplug(2);
    assert_eq!(m.begin_game(&two), Some("a".to_string()));
    assert_eq!(who(&m, &two, &[DESK]), [Some(0)]);
}

#[test]
fn unplugging_gives_the_place_to_no_spare() {
    let mut t = Clock::new();
    let mut m = with(&[(1, "a", 0), (2, "a", 0)]);
    let c = ctx(2);
    join(&mut m, &mut t, pad(1), &c);
    m.unplug(1);
    assert_eq!((m.plays(pad(2), &c), m.missing(&c)), (None, vec![0]));
    assert_eq!(m.begin_game(&c), Some("a".to_string()), "nor at a game's start");
    assert_eq!(m.missing(&c), Vec::<usize>::new(), "everything plays this time");
}

#[test]
fn a_place_two_controllers_share_tells_nothing() {
    let kept = "[every]\n1 has pad u-a - 0000000000000007 a\n";
    let mut m = Players::<u32>::from_text(kept);
    m.sight_all(vec![(1, key("a", 7), String::new(), false), (2, key("a", 7), String::new(), false)]);
    let c = ctx(2);
    assert_eq!(m.missing(&c), [0]);
    assert_eq!(who(&m, &c, &[pad(1), pad(2)]), [None, None]);
}

#[test]
fn another_port_is_followed_only_when_there_is_no_doubt() {
    let c = ctx(2);
    let mut t = Clock::new();
    // The one of its model, plugged back elsewhere: its place, and kept there.
    let mut m = with(&[(1, "a", 1)]);
    join(&mut m, &mut t, pad(1), &c);
    m.keep(Some(Scope::Every), &c);
    m.unplug(1);
    plug(&mut m, 1, "a", 5);
    assert_eq!(m.plays(pad(1), &c), Some(0));
    assert!(m.to_text().contains("0000000000000005"), "{}", m.to_text());
    // With its own serial number it is followed past its twin.
    let with_serial = |serial, place| PadKey { serial: Some(serial), ..key("a", place) };
    let mut m = Players::<u32>::default();
    m.sight(1, with_serial(10, 1), String::new(), false);
    m.sight(2, with_serial(20, 2), String::new(), false);
    join(&mut m, &mut t, pad(1), &c);
    m.unplug(1);
    m.sight(3, with_serial(10, 9), String::new(), false);
    assert_eq!((m.plays(pad(3), &c), m.plays(pad(2), &c)), (Some(0), None));
    // Two players lost, one of the model back elsewhere: it could be either.
    let mut m = with(&[(1, "a", 1), (2, "a", 2)]);
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    m.unplug(1);
    m.unplug(2);
    plug(&mut m, 3, "a", 9);
    assert_eq!((m.plays(pad(3), &c), m.missing(&c)), (None, vec![0, 1]));
    // Until it joins, which fills the lost place first.
    assert_eq!(join(&mut m, &mut t, pad(3), &c), Some(0));
}

#[test]
fn names_are_kept_as_they_are() {
    let mut m = Players::<u32>::default();
    m.sight(1, key(" Pad  with spaces ", 1), String::new(), false);
    m.choose_rumble(1);
    let read = Players::<u32>::from_text(&m.to_text());
    assert_eq!(read.to_text(), m.to_text());
    assert!(m.to_text().ends_with(" Pad  with spaces \n"));
}

#[test]
fn the_file_is_written_whole() {
    let dir = std::env::temp_dir().join(format!("remodel-players-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("players.txt");
    write_whole(&path, "one").unwrap();
    write_whole(&path, "two").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing left beside it");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_change_of_class_is_noticed() {
    let mut m = with(&[(1, "a", 1)]);
    let c = ctx(1);
    assert_eq!(m.in_charge(0, &c), Some(pad(1)));
    m.set_named(1, true);
    assert_eq!(m.in_charge(0, &c), None);
}

mod on_the_screen {
    use super::*;
    use crate::launcher::{PlayersGoes, PlayersScreen};
    use crate::players::wiring::{on_screen, screen_tick, PadEv};
    use gilrs::Button;

    fn screen(n: usize) -> PlayersScreen {
        let game = romset::games::find("vf2").unwrap();
        PlayersScreen::new(game, n, false, PlayersGoes::Resume, true)
    }

    /// B and every other button are the screen's; the two shoulders held
    /// together, a gun's fire button and a wheel's button join.
    #[test]
    fn only_the_joining_gestures_join() {
        let (mut s, mut sh, c) = (screen(2), Shoulders::default(), of(Cabinet::StickAndButtons, 2));
        let mut m = with(&[(1, "a", 1), (2, "b", 2), (3, "wheel", 3)]);
        m.start_setting();
        let t = Instant::now();
        for b in [Button::East, Button::South, Button::North, Button::Start, Button::DPadUp] {
            assert_eq!(
                on_screen(&mut s, &mut sh, &mut m, 1, PadEv::Down(b), false, None, &c, t),
                (false, None),
                "{b:?}"
            );
        }
        assert!(!m.is_set(&c));
        for b in [Button::LeftTrigger, Button::RightTrigger] {
            assert_eq!(on_screen(&mut s, &mut sh, &mut m, 1, PadEv::Down(b), false, None, &c, t), (true, None));
        }
        assert!(screen_tick(&mut s, &mut sh, &mut m, &c, t + SHOULDERS_HOLD / 2).is_empty());
        let done = screen_tick(&mut s, &mut sh, &mut m, &c, t + SHOULDERS_HOLD);
        assert_eq!(done, [(1, 0)]);
        let trigger = PadEv::Down(Button::RightTrigger2);
        let second = on_screen(&mut s, &mut sh, &mut m, 2, trigger, false, Some(true), &c, t + Duration::from_secs(1));
        assert_eq!(second, (true, Some(1)));
        m.take_out(1, &c);
        let wheel = PadEv::Down(Button::East);
        let third = on_screen(&mut s, &mut sh, &mut m, 3, wheel, true, None, &c, t + Duration::from_secs(2));
        assert_eq!(third, (true, Some(1)));
    }
}

/// The second review's points, driven as the player drives them: the event
/// wiring (`wiring`), the screen's `pad_press` and `tick`.
mod as_the_player_does_it {
    use super::*;
    use crate::launcher::{PlayersGoes, PlayersScreen};
    use crate::players::wiring::{on_screen, screen_tick, seen, PadEv};
    use gilrs::Button;

    struct Room {
        m: Players<u32>,
        s: PlayersScreen,
        sh: Shoulders<u32>,
        t: Instant,
    }

    const MS: Duration = Duration::from_millis(1);

    impl Room {
        fn new() -> Room {
            let game = romset::games::find("vf2").unwrap();
            let s = PlayersScreen::new(game, 2, false, PlayersGoes::Resume, true);
            let mut m = Players::default();
            m.start_setting();
            Room { m, s, sh: Shoulders::default(), t: Instant::now() }
        }

        fn say(&mut self, id: u32, ev: PadEv, c: &Ctx<u32>, at: Instant) -> Vec<usize> {
            let name = if id >= 10 { "b" } else { "a" };
            let describe = || (key(name, u64::from(id)), String::new());
            seen(&mut self.m, id, ev, false, describe, c, at)
        }

        fn plug(&mut self, id: u32, c: &Ctx<u32>) {
            let t = self.t;
            self.say(id, PadEv::Here, c, t);
        }

        /// A button with the Players screen open.
        fn press_on_screen(&mut self, id: u32, b: Button, at: Instant) -> Option<usize> {
            let c = ctx(2);
            self.say(id, PadEv::Down(b), &c, at);
            on_screen(&mut self.s, &mut self.sh, &mut self.m, id, PadEv::Down(b), false, None, &c, at).1
        }

        /// What the screen's frame does at `at`.
        fn frame(&mut self, at: Instant) {
            screen_tick(&mut self.s, &mut self.sh, &mut self.m, &ctx(2), at);
        }

        fn join(&mut self, id: u32, at: Instant) -> Option<usize> {
            self.s.pad_press(id, presses::SHOULDERS, &mut self.m, &ctx(2), at)
        }

        /// Pads 1 and 2 are one controller seen twice, both player 1.
        fn doubled(&mut self) -> Instant {
            let c = ctx(2);
            self.plug(1, &c);
            self.plug(2, &c);
            let t = self.t;
            self.join(1, t);
            self.join(2, t + 5 * MS);
            t + 5 * MS
        }

        fn who(&self, c: &Ctx<u32>, ids: &[u32]) -> Vec<Option<usize>> {
            ids.iter().map(|&i| self.m.plays(pad(i), c)).collect()
        }
    }

    /// Pads that joined on one press are one player until taken out: nothing
    /// pressed afterwards parts them, and taking them out does.
    #[test]
    fn two_that_joined_as_one_stay_one_until_taken_out() {
        let mut r = Room::new();
        let t = r.doubled() + 1000 * MS;
        r.press_on_screen(1, Button::South, t);
        r.frame(t + 100 * MS);
        assert_eq!(r.who(&ctx(2), &[1, 2]), [Some(0), Some(0)]);
        r.m.take_out(0, &ctx(2));
        r.join(1, t + 200 * MS);
        r.join(2, t + 1000 * MS);
        assert_eq!(r.who(&ctx(2), &[1, 2]), [Some(0), Some(1)]);
    }

    #[test]
    fn a_gun_also_joins_by_holding_start() {
        let game = romset::games::find("vcop2").unwrap();
        let mut s = PlayersScreen::new(game, 2, false, PlayersGoes::Resume, true);
        let (mut sh, t) = (Shoulders::default(), Instant::now());
        let mut c = ctx(2);
        c.kind = Cabinet::Gun;
        let mut m = with(&[(1, "gun", 1)]);
        m.start_setting();
        let (down, up) = (PadEv::Down(Button::Start), PadEv::Up(Button::Start));
        // Let go too soon: nothing.
        assert_eq!(on_screen(&mut s, &mut sh, &mut m, 1, down, false, None, &c, t), (true, None));
        on_screen(&mut s, &mut sh, &mut m, 1, up, false, None, &c, t + 100 * MS);
        assert!(screen_tick(&mut s, &mut sh, &mut m, &c, t + 400 * MS).is_empty());
        // Held.
        on_screen(&mut s, &mut sh, &mut m, 1, down, false, None, &c, t + 500 * MS);
        let joined = screen_tick(&mut s, &mut sh, &mut m, &c, t + 800 * MS);
        assert_eq!(joined, [(1, 0)]);
        // In, its Start is the screen's.
        on_screen(&mut s, &mut sh, &mut m, 1, up, false, None, &c, t + 900 * MS);
        assert_eq!(on_screen(&mut s, &mut sh, &mut m, 1, down, false, None, &c, t + 1000 * MS), (false, None));
        // Not a gun game: Start is never a way in.
        let mut m = with(&[(1, "a", 1)]);
        m.start_setting();
        c.kind = Cabinet::Driving;
        assert_eq!(on_screen(&mut s, &mut sh, &mut m, 1, down, false, None, &c, t), (false, None));
    }

    /// An unplugged player's pad never takes a lost place over by a
    /// reconnecting spare.
    #[test]
    fn r5_a_spare_that_comes_and_goes_takes_nothing() {
        let (mut r, c) = (Room::new(), ctx(2));
        r.plug(1, &c);
        r.plug(2, &c);
        let t = r.t;
        r.join(1, t);
        r.say(1, PadEv::Gone, &c, t);
        r.say(2, PadEv::Gone, &c, t);
        r.plug(2, &c);
        assert_eq!(r.who(&c, &[2]), [None]);
        assert_eq!(r.m.begin_game(&c), Some("a".to_string()));
    }

    /// Also one that left before the player's own did.
    #[test]
    fn r5_a_spare_gone_before_the_player_is_still_a_spare() {
        let (mut r, c) = (Room::new(), ctx(2));
        r.plug(1, &c);
        r.plug(2, &c);
        let t = r.t;
        r.join(1, t);
        r.say(2, PadEv::Gone, &c, t);
        r.say(1, PadEv::Gone, &c, t);
        r.plug(2, &c);
        assert_eq!(r.who(&c, &[2]), [None]);
    }

    #[test]
    fn r6_another_serial_number_is_another_controller() {
        let (mut r, c) = (Room::new(), ctx(2));
        let with = |serial, place| move || (PadKey { serial: Some(serial), ..key("a", place) }, String::new());
        let t = r.t;
        seen(&mut r.m, 1, PadEv::Here, false, with(10, 1), &c, t);
        r.join(1, t);
        r.say(1, PadEv::Gone, &c, t);
        seen(&mut r.m, 2, PadEv::Here, false, with(20, 9), &c, t);
        assert_eq!(r.who(&c, &[2]), [None]);
    }

    /// Player 1's pad goes in a one-player game, and comes back.
    #[test]
    fn r3_a_game_that_fell_back_stays_just_you() {
        let (mut r, two, one) = (Room::new(), ctx(2), ctx(1));
        r.plug(1, &two);
        r.plug(10, &two);
        let t = r.t;
        r.join(1, t);
        r.say(1, PadEv::Gone, &one, t);
        // ("Play on without" at the box.)
        r.m.play_on(&one);
        assert_eq!(r.who(&one, &[10]), [Some(0)]);
        r.plug(1, &one);
        assert_eq!(r.who(&one, &[10, 1]), [Some(0), Some(0)]);
    }

    #[test]
    fn r3_pedals_without_their_wheel_are_not_enough() {
        let (mut r, one) = (Room::new(), ctx(1));
        r.plug(1, &one);
        r.plug(2, &one);
        r.plug(10, &one);
        let rigs = vec![vec![1, 2]];
        let together = Ctx { rigs: &rigs, ..ctx(2) };
        let t = r.t;
        r.m.join(pad(1), presses::SPACE, &together, t);
        r.say(1, PadEv::Gone, &one, t);
        assert_eq!(r.m.lost_now(&one), [0]);
        r.m.play_on(&one);
        assert_eq!(r.who(&one, &[10]), [Some(0)]);
    }

    /// Both players' pads were away at the start; one is back and joins.
    #[test]
    fn r4_a_returned_pad_can_join_after_the_fallback() {
        let (mut r, c) = (Room::new(), ctx(2));
        r.plug(1, &c);
        r.plug(10, &c);
        let t = r.t;
        r.join(1, t);
        r.join(10, t + 1000 * MS);
        r.say(1, PadEv::Gone, &c, t);
        r.say(10, PadEv::Gone, &c, t);
        r.m.begin_game(&c);
        r.plug(1, &c);
        assert_eq!(r.join(1, t + 2000 * MS), Some(0));
        assert!(r.m.describe(0, &c).is_some());
    }

    #[test]
    fn r4_every_device_plays_a_one_player_game_that_fell_back() {
        let (mut r, two, one) = (Room::new(), ctx(2), ctx(1));
        r.plug(1, &two);
        r.plug(10, &two);
        let t = r.t;
        r.join(1, t);
        r.join(10, t + 1000 * MS);
        r.say(1, PadEv::Gone, &two, t);
        r.m.begin_game(&one);
        assert_eq!(r.who(&one, &[10]), [Some(0)]);
    }

    /// The trigger of an ordinary pad is not a gun's.
    #[test]
    fn r8_an_ordinary_pads_trigger_joins_nobody() {
        let mut r = Room::new();
        r.plug(1, &ctx(2));
        let t = r.t;
        assert_eq!(r.press_on_screen(1, Button::RightTrigger2, t), None);
    }
}

/// A gun joins by the button that fires it, and by no other.
#[test]
fn r8_a_gun_joins_by_its_fire_button() {
    use crate::launcher::{PlayersGoes, PlayersScreen};
    use crate::players::wiring::{on_screen, PadEv};
    use gilrs::Button;
    let game = romset::games::find("vcop2").unwrap();
    let mut s = PlayersScreen::new(game, 2, false, PlayersGoes::Resume, true);
    let (mut sh, c, t) = (Shoulders::default(), ctx(2), Instant::now());
    let mut m = with(&[(1, "gun", 1)]);
    m.start_setting();
    let ev = PadEv::Down(Button::South);
    // Another of its buttons; then the one that fires.
    assert_eq!(on_screen(&mut s, &mut sh, &mut m, 1, ev, true, Some(false), &c, t), (false, None));
    let fired = on_screen(&mut s, &mut sh, &mut m, 1, ev, false, Some(true), &c, t);
    assert_eq!(fired, (true, Some(0)));
}

#[test]
fn r8_a_gun_is_a_device_bound_to_a_trigger() {
    use crate::players::wiring::gun_fire;
    use gilrs::Button;
    use romset::bindings::joy::{DeviceKey, Element, JoyToken, Model, Part};
    use romset::bindings::{Bindings, Slot};
    let c = &romset::games::find("vcop2").unwrap().controls;
    let mut b = Bindings::defaults(c);
    let none = |_: &JoyToken| false;
    assert_eq!(gun_fire(&b, Button::South, |_| true, none), None, "nothing bound by name");
    let device = DeviceKey { model: Model::parse("1234:5678").unwrap(), unit: 1 };
    let element = Element::of_pad_button(romset::PadButton::South);
    let i = c.buttons.iter().position(|x| x.name == c.guns[0].trigger).unwrap();
    assert!(b.set_joy(Slot::Button(i), Some(vec![JoyToken { device, element, part: Part::Whole }])));
    assert_eq!(gun_fire(&b, Button::South, |_| true, none), Some(true));
    assert_eq!(gun_fire(&b, Button::East, |_| true, none), Some(false));
    assert_eq!(gun_fire(&b, Button::South, |_| false, none), None, "another device");
}

/// What the screen chose is there the next time, by the calls the player makes
/// (`save` and `load` are these over the data folder).
#[test]
fn what_the_screen_chose_is_saved_and_read() {
    use crate::launcher::{PlayersGoes, PlayersScreen};
    let game = romset::games::find("daytona").unwrap();
    let mut s = PlayersScreen::new(game, 1, false, PlayersGoes::Resume, true);
    let mut m = with(&[(1, "a", 1)]);
    m.start_setting();
    let c = of(Cabinet::Driving, 1);
    assert_eq!(s.pad_press(1, presses::SHOULDERS, &mut m, &c, Instant::now()), Some(0));
    m.end_setting();
    m.keep(Some(Scope::Kind), &c);
    let dir = std::env::temp_dir().join(format!("remodel-players-saved-{}", std::process::id()));
    let path = dir.join("players.txt");
    m.save_to(&path);
    let mut next = Players::<u32>::load_from(&path);
    plug(&mut next, 7, "a", 1);
    assert_eq!(next.seat(pad(7), &c), Some(0));
    std::fs::remove_dir_all(dir).unwrap();
}

/// A device's class can change while it is connected.
#[test]
fn the_wiring_tells_the_model_a_device_is_named_now() {
    use crate::players::wiring::{seen, PadEv};
    use gilrs::Button;
    let (mut m, c, t) = (with(&[(1, "a", 1)]), ctx(1), Instant::now());
    assert_eq!(m.in_charge(0, &c), Some(pad(1)));
    let describe = || (key("a", 1), String::new());
    seen(&mut m, 1, PadEv::Down(Button::South), true, describe, &c, t);
    assert_eq!(m.in_charge(0, &c), None);
}

/// A row that says who plays names your device while it is just you.
#[test]
fn the_row_names_your_device_while_it_is_just_you() {
    let (mut m, c, mut t) = (with(&[(1, "DualShock 4", 1), (2, "Pad", 2)]), of(Cabinet::Driving, 2), Clock::new());
    assert_eq!((m.summary(&c).value.as_str(), m.summary(&c).short.as_str()), ("Just you", "Just you"));
    m.press(pad(1), t.next());
    assert_eq!(m.summary(&c).value, "Just you, DualShock 4");
    assert_eq!(m.summary(&c).short, "Just you, controller");
    m.press(DESK, t.next());
    assert_eq!(m.summary(&c).value, "Just you, mouse and keyboard");
    assert_eq!(m.summary(&c).short, "Just you, keyboard");
    join(&mut m, &mut t, pad(2), &c);
    assert_eq!(m.summary(&c).value, "Just you, Pad", "set as player 1: that one");
    join(&mut m, &mut t, pad(1), &c);
    assert_eq!(m.summary(&c), Summary { value: "2 players".into(), short: "2 players".into() });
}

/// A controller that comes is told of once a run, never one there from the
/// start or one that is a player's.
#[test]
fn a_new_controller_is_news_once_and_never_a_players() {
    let (mut m, c, mut t) = (with(&[(1, "a", 1)]), of(Cabinet::Gun, 2), Clock::new());
    m.settle_arrivals();
    let news = |m: &mut Players<u32>| {
        m.arrivals(Instant::now() + std::time::Duration::from_secs(10)).into_iter().map(|d| d.name).collect::<Vec<_>>()
    };
    assert!(!m.has_arrivals());
    plug(&mut m, 2, "b", 2);
    assert_eq!(news(&mut m), ["b"]);
    m.unplug(2);
    plug(&mut m, 3, "b", 2);
    assert!(news(&mut m).is_empty(), "the same one again");
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(3), &c);
    m.keep(Some(Scope::Every), &c);
    m.unplug(3);
    let mut next = Players { seen: Vec::new(), ..Players::default() };
    next.every = m.every.clone();
    plug(&mut next, 4, "b", 2);
    assert!(news(&mut next).is_empty(), "a kept player's just plays");
}

#[test]
fn a_game_says_of_a_new_controller_only_what_there_is_to_do() {
    let (mut m, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), Clock::new());
    let (one, two) = (of(Cabinet::Driving, 1), of(Cabinet::Gun, 2));
    assert_eq!(m.arrival_note("Pad", &one), None);
    assert_eq!(
        m.arrival_note("Pad", &two).unwrap(),
        "New controller: Pad. For a second player, pause and choose Players."
    );
    join(&mut m, &mut t, pad(1), &two);
    let set = "New controller: Pad. It is not playing: pause and choose Players.";
    assert_eq!(m.arrival_note("Pad", &two).unwrap(), set);
}

/// A game starting says who plays it, and nothing while it is just you.
#[test]
fn the_start_line_says_who_plays_unless_it_is_just_you() {
    let (mut m, c, mut t) = (with(&[(1, "DualShock 4", 1)]), of(Cabinet::Gun, 2), Clock::new());
    assert_eq!(m.start_line(&c), None);
    join(&mut m, &mut t, DESK, &c);
    join(&mut m, &mut t, pad(1), &c);
    assert_eq!(m.start_line(&c).unwrap(), "Player 1: mouse and keyboard. Player 2: DualShock 4.");
    m.keep(Some(Scope::Kind), &c);
    assert!(m.is_from_kept(&c));
    let kept = "Player 1: mouse and keyboard. Player 2: DualShock 4. Kept for light gun games.";
    assert_eq!(m.start_line(&c).unwrap(), kept);
    m.unplug(1);
    assert_eq!(m.start_line(&c), None, "the box says it");
}

/// A pad seen twice (beside a virtual one) is told of once, and one moved to
/// another port not at all.
#[test]
fn a_doubled_pad_is_one_note_and_a_moved_one_none() {
    let mut m = with(&[(1, "a", 1)]);
    m.settle_arrivals();
    let now = Instant::now();
    let later = |ms| now + std::time::Duration::from_millis(ms);
    plug(&mut m, 2, "b", 2);
    plug(&mut m, 3, "virtual", 3);
    assert_eq!(m.arrivals(now).len(), 1);
    plug(&mut m, 4, "c", 4);
    assert_eq!(m.arrivals(later(400)).len(), 0, "within a second of it");
    plug(&mut m, 5, "d", 5);
    assert_eq!(m.arrivals(later(3000)).len(), 1);
    m.unplug(2);
    plug(&mut m, 6, "b", 9);
    assert_eq!(m.arrivals(later(6000)).len(), 0, "the same one, on another port");
    // A second of a model, beside the first, is news.
    plug(&mut m, 7, "d", 11);
    assert_eq!(m.arrivals(later(9000)).len(), 1);
}

/// A gun read as a named device that fires by an axis joins by Start held.
#[test]
fn a_named_gun_joins_by_start_held() {
    use crate::players::wiring::{join_press, PadEv};
    let mut shoulders = Shoulders::default();
    let now = Instant::now();
    let start = gilrs::Button::Start;
    let (all, _) = join_press(&mut shoulders, 1, PadEv::Down(start), true, Some(false), Cabinet::Gun, false, now);
    assert!(all);
    assert_eq!(shoulders.due(now + std::time::Duration::from_secs(2)).len(), 1);
    join_press(&mut shoulders, 1, PadEv::Down(start), true, Some(false), Cabinet::Gun, false, now);
    join_press(&mut shoulders, 1, PadEv::Up(start), true, None, Cabinet::Gun, false, now);
    assert_eq!(shoulders.due(now + std::time::Duration::from_secs(4)).len(), 0, "let go");
}

/// Set again, or Start again, and left with one in: the setup from before.
#[test]
fn backing_out_of_setting_puts_the_setup_back() {
    let (mut m, mut t) = (with(&[(1, "a", 1), (2, "b", 2)]), Clock::new());
    let c = of(Cabinet::Gun, 2);
    join(&mut m, &mut t, pad(1), &c);
    join(&mut m, &mut t, pad(2), &c);
    m.start_setting();
    m.start_again();
    join(&mut m, &mut t, pad(2), &c);
    assert!(m.cancel_setting());
    assert_eq!(who(&m, &c, &[pad(1), pad(2)]), [Some(0), Some(1)]);
}
