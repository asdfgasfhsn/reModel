//! A player's controller has gone in play: the game is paused and a Question
//! box over it says so, until it is back, another takes its place, or the
//! player says to go on without it.
//!
//! Both boards' players keep it by this one code ([`Watch`]): the Model 2
//! player (`Play::watch_players`, `Play::heard`, `Play::lost_answer`) and a
//! Model 3 set's session (`m3::Session::watch_players`, `Session::pad`,
//! `Session::lost_answer`). Each says only when its game is in play and
//! what its own pause, menu and Players page are.

use crate::kit::{Event, Input, Kit, Layout, Over, Screen};
use crate::launcher::Nav;
use crate::players::wiring::{self, PadEv};
use crate::players::{presses, Ctx, Players, Shoulders, Who};
use std::time::{Duration, Instant};

/// How long the box takes no press: a button mashed in play answers nothing.
pub const GUARD: Duration = Duration::from_secs(1);

/// What was said to the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Open the Players page.
    Players,
    /// Play on without those who have gone.
    PlayOn,
    /// Everyone is back: go on.
    Resume,
}

pub struct LostBox {
    kit: Kit,
    /// Since it last changed.
    since: Instant,
    /// Who is without a controller (0 for player 1), and their devices'
    /// names; empty once all are back.
    pub players: Vec<usize>,
    names: Vec<String>,
    /// Who it first said was gone, for what it says once they are back.
    were: Vec<usize>,
}

/// "a", "a and b", "a, b and c".
fn and(words: &[String]) -> String {
    match words {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => words.concat(),
    }
}

impl LostBox {
    pub fn new(players: Vec<usize>, names: Vec<String>, now: Instant) -> LostBox {
        LostBox { kit: Kit::on_top(), since: now, were: players.clone(), players, names }
    }

    /// Who is gone now.
    pub fn update(&mut self, players: Vec<usize>, names: Vec<String>, now: Instant) {
        if players != self.players {
            if !players.is_empty() {
                self.were.clone_from(&players);
            }
            (self.players, self.names, self.since) = (players, names, now);
        }
    }

    /// As if it had been up a while.
    #[cfg(test)]
    pub fn age(&mut self) {
        self.since = self.since.checked_sub(GUARD * 2).unwrap_or(self.since);
    }

    pub fn guarded(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) < GUARD
    }

    /// The box, `shoulders` naming the two that are held to join.
    pub fn screen(&self, shoulders: &str) -> Screen {
        let gone = !self.players.is_empty();
        let of = if gone { &self.players } else { &self.were };
        let numbers: Vec<String> = of.iter().map(|p| (p + 1).to_string()).collect();
        let whose = match of.len() {
            1 => format!("Player {}'s controller", numbers[0]),
            _ => format!("The controllers of players {}", and(&numbers)),
        };
        let (is, has, place) = if of.len() == 1 { ("is", "has", "its place") } else { ("are", "have", "their places") };
        let (title, sentence, other) = if gone {
            let other = match of.len() {
                1 => format!("Play on without player {}", numbers[0]),
                _ => "Play on without them".into(),
            };
            let what = and(&self.names);
            let turn = if of.len() == 1 { "it" } else { "them" };
            let sentence = format!(
                "{what} {is} not connected, so the game is paused. Turn {turn} back on, or hold {shoulders} on \
                 another controller to take {place}."
            );
            (format!("{whose} {has} gone"), sentence, other)
        } else {
            (format!("{whose} {is} back"), "The game is still paused.".into(), "Resume".into())
        };
        let question = crate::kit::Question {
            title,
            sentence,
            buttons: ["Players".into(), other],
            safe: usize::from(!gone),
            stays: true,
            ..Default::default()
        };
        Screen { layout: Layout::Under, over: Some(Over::Question(question)) }
    }

    /// A frame of it over the game, as either board's player draws it: it is
    /// drawn (naming the shoulder buttons of the pad in use), and what it was
    /// told is returned. Space takes a lost place for the mouse and keyboard.
    pub fn frame<I: Copy + PartialEq>(
        &mut self,
        who: &mut Players<I>,
        ctx: &egui::Context,
        navs: &[Nav],
        seating: &Ctx<I>,
        now: Instant,
    ) -> Option<Answer> {
        let pad = crate::controls::pad_in_use();
        let shoulders =
            format!("{} and {}", pad.name(romset::PadButton::LeftShoulder), pad.name(romset::PadButton::RightShoulder));
        let out = self.ui(ctx, navs, &shoulders, now);
        if !self.players.is_empty() && !self.guarded(now) && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            who.join(Who::Desk, presses::SPACE, seating, now);
        }
        out
    }

    /// Draw it over the game and take what was pressed.
    pub fn ui(&mut self, ctx: &egui::Context, navs: &[Nav], shoulders: &str, now: Instant) -> Option<Answer> {
        let deaf = self.guarded(now);
        if deaf {
            // (What is pressed meanwhile is not kept for later.)
            // (Let go is let through, or egui would hold it down.)
            let press = |e: &egui::Event| {
                matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::PointerButton { pressed: true, .. })
            };
            ctx.input_mut(|i| i.events.retain(|e| !press(e)));
            ctx.request_repaint_after(GUARD);
        }
        let pad: Vec<(Nav, bool)> = if deaf { Vec::new() } else { navs.iter().map(|&n| (n, false)).collect() };
        let screen = self.screen(shoulders);
        let events = self.kit.show(ctx, &screen, &Input { pad: &pad, deaf, ..Input::default() }).events;
        events.into_iter().filter(|_| !deaf).find_map(|e| match e {
            Event::Button(0) => Some(Answer::Players),
            Event::Button(_) if self.players.is_empty() => Some(Answer::Resume),
            Event::Button(_) => Some(Answer::PlayOn),
            _ => None,
        })
    }
}

/// The box over a game as either board's player keeps it: the box while it
/// is up, and the players played on without ([`Answer::PlayOn`]), not asked
/// about again in this game while they stay away.
#[derive(Default)]
pub struct Watch {
    pub up: Option<LostBox>,
    pub waived: Vec<usize>,
}

/// What a controller's event did under the box ([`Watch::heard`]).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Heard {
    /// It joined, as this player (0 for player 1).
    pub joined: Option<usize>,
    /// A named device's press works the box: this move, for the box's navs.
    pub nav: Option<Nav>,
    /// That was all it did: nothing else is to have it.
    pub all: bool,
}

impl Watch {
    pub fn is_up(&self) -> bool {
        self.up.is_some()
    }

    /// Up, with somebody still without a controller.
    pub fn missing(&self) -> bool {
        self.up.as_ref().is_some_and(|b| !b.players.is_empty())
    }

    /// The game has ended: no box, and nobody is played on without.
    pub fn end(&mut self) {
        (self.up, self.waived) = (None, Vec::new());
    }

    /// Look at who plays: `on`, the game is in play with someone sitting at
    /// it (not a preview, a network game, a scripted or replayed run, nor
    /// under a menu, photo mode or the Players page); otherwise there is no
    /// box. The box goes up for those set or kept who have lost a controller
    /// (not those played on without), and says who is back. True when it
    /// has just gone up: the caller pauses, and lets go of what is held
    /// (what is held stays out of the game until let go).
    pub fn watch<I: Copy + PartialEq>(&mut self, on: bool, who: &Players<I>, ctx: &Ctx<I>, now: Instant) -> bool {
        if !on {
            self.up = None;
            return false;
        }
        let missing = who.lost_now(ctx);
        self.waived.retain(|p| missing.contains(p));
        let gone: Vec<usize> = missing.into_iter().filter(|p| !self.waived.contains(p)).collect();
        let names = gone.iter().filter_map(|&p| who.describe(p, ctx)).map(|d| d.0).collect();
        match &mut self.up {
            Some(b) => b.update(gone, names, now),
            None if !gone.is_empty() => {
                self.up = Some(LostBox::new(gone, names, now));
                return true;
            }
            None => {}
        }
        false
    }

    /// What was said to the box: it goes, and Play on plays on without
    /// those who are gone (their places stay theirs; with nobody left
    /// whole, every device plays). The answer is returned for the caller's
    /// part (Players opens its Players page over its menu); None without a
    /// box.
    pub fn answer<I: Copy + PartialEq>(
        &mut self,
        answer: Answer,
        who: &mut Players<I>,
        ctx: &Ctx<I>,
    ) -> Option<Answer> {
        let b = self.up.take()?;
        if answer == Answer::PlayOn {
            self.waived.extend(b.players);
            who.play_on(ctx);
        }
        Some(answer)
    }

    /// A pad's button pressed under the box is kept from the game until let
    /// go (Start and Select are kept by the gates' own `menu_changed`).
    pub fn holds_back(&self, b: gilrs::Button) -> bool {
        self.is_up() && !matches!(b, gilrs::Button::Start | gilrs::Button::Select)
    }

    /// What controller `id` said (`said`, at `at`; `named`: it is read as a
    /// named device), before the menus or the game have it. Under the box
    /// (`under`: no menu or Players page over it), past its first second,
    /// while somebody is missing, a press that joins takes a lost place: both
    /// shoulders held ([`Watch::shoulders_tick`]), a gun's fire button
    /// (`gun`, asked only in a gun game: `wiring::gun_fire`), a wheel's any
    /// button. A named device works the box itself (the menus never read
    /// it): its paddles move the focus (`turn`: `wiring::wheel_move`), any
    /// other press presses what is lit.
    #[allow(clippy::too_many_arguments)]
    pub fn heard<I: Copy + PartialEq>(
        &self,
        under: bool,
        shoulders: &mut Shoulders<I>,
        who: &mut Players<I>,
        id: I,
        said: PadEv,
        named: bool,
        gun: impl FnOnce(gilrs::Button) -> Option<bool>,
        turn: impl FnOnce(gilrs::Button) -> Option<Nav>,
        ctx: &Ctx<I>,
        at: Instant,
        now: Instant,
    ) -> Heard {
        let mut heard = Heard::default();
        let seated = who.seat(Who::Pad(id), ctx).is_some();
        let missing = self.missing();
        if let Some(b) = self.up.as_ref().filter(|_| under && missing) {
            if !b.guarded(now) && !seated {
                let gun = match said {
                    PadEv::Down(button) if ctx.kind == romset::Cabinet::Gun => gun(button),
                    _ => None,
                };
                let (all, press) = wiring::join_press(shoulders, id, said, named, gun, ctx.kind, seated, at);
                heard.joined = press.and_then(|press| who.join(Who::Pad(id), press, ctx, at));
                if all {
                    heard.all = true;
                    return heard;
                }
            }
        }
        let answers = named && under && self.is_up() && (seated || !missing);
        if let (true, PadEv::Down(button)) = (answers, said) {
            heard.nav = Some(turn(button).unwrap_or(Nav::Accept));
            heard.all = true;
        }
        heard
    }

    /// Both shoulder buttons held long enough under the box (`under`), while
    /// somebody is missing: those pads join, each returned with the player
    /// it is now. Otherwise what was held is forgotten.
    pub fn shoulders_tick<I: Copy + PartialEq>(
        &self,
        under: bool,
        shoulders: &mut Shoulders<I>,
        who: &mut Players<I>,
        ctx: &Ctx<I>,
        now: Instant,
    ) -> Vec<(I, usize)> {
        if !(under && self.missing()) {
            shoulders.clear();
            return Vec::new();
        }
        let due = shoulders.due(now).into_iter();
        due.filter_map(|(id, at, press)| who.join(Who::Pad(id), press, ctx, at).map(|p| (id, p))).collect()
    }
}

/// Players who lost a controller just now (`gone`), as either board's player
/// hears it: said in the log (`alone`: nobody sits at this run, so no box).
/// A network game can't be paused for it (the others would wait): every
/// device plays on, so this player isn't locked out, and what to warn of is
/// returned.
pub fn said_gone<I: Copy + PartialEq>(
    gone: &[usize],
    net: bool,
    alone: bool,
    who: &mut Players<I>,
    ctx: &Ctx<I>,
) -> Option<&'static str> {
    for p in gone {
        let alone = if alone { " (nobody sits at this run: no box)" } else { "" };
        println!("players       player {} lost their controller{alone}", p + 1);
    }
    if net && !gone.is_empty() {
        who.play_on(ctx);
        return Some("Your controller is gone: any device plays now");
    }
    None
}

/// A key pressed under the box (`up`) is not the game's until let go,
/// repeats and all: true while it is kept from it (`held`: those kept).
pub fn key_held_back<K: Copy + Eq + std::hash::Hash>(
    held: &mut std::collections::HashSet<K>,
    code: K,
    pressed: bool,
    repeat: bool,
    up: bool,
) -> bool {
    if !pressed || !up && !repeat {
        held.remove(&code);
    } else if up {
        held.insert(code);
    }
    held.contains(&code)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rig {
        b: LostBox,
        ctx: egui::Context,
        now: Instant,
        frames: u32,
    }

    impl Rig {
        fn new(players: Vec<usize>, names: &[&str]) -> Rig {
            let now = Instant::now();
            let b = LostBox::new(players, names.iter().map(|n| n.to_string()).collect(), now);
            let ctx = crate::kit::gallery::context(egui::vec2(1280.0, 720.0));
            Rig { b, ctx, now, frames: 0 }
        }

        fn frame(&mut self, navs: &[Nav]) -> Option<Answer> {
            self.frames += 1;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                time: Some(f64::from(self.frames) * 0.1),
                ..Default::default()
            };
            let (b, now) = (&mut self.b, self.now);
            let mut out = None;
            let mut full = self.ctx.run_ui(input, |ui| out = b.ui(ui.ctx(), navs, "L1 and R1", now));
            full.textures_delta.clear();
            out
        }

        fn after(&mut self, secs: f32) {
            self.now += Duration::from_secs_f32(secs);
        }

        fn press(&mut self, nav: Nav) -> Option<Answer> {
            let out = self.frame(&[nav]);
            out.or_else(|| self.frame(&[]))
        }
    }

    /// No press counts in the first second; then A is Players, never playing
    /// on, which takes a move first.
    #[test]
    fn the_box_waits_a_second_and_starts_on_players() {
        let mut r = Rig::new(vec![1], &["DualShock 4"]);
        r.frame(&[]);
        assert!(r.b.kit.painted_part("Player 2's controller has gone"));
        assert!(r.b.kit.painted("Players") && r.b.kit.painted("Play on without player 2"));
        assert!(!r.b.kit.painted("Cancel"), "B does nothing, so no hint offers it");
        assert_eq!(r.press(Nav::Accept), None);
        r.after(0.9);
        assert_eq!(r.press(Nav::Accept), None);
        assert_eq!(r.press(Nav::Right), None);
        r.after(0.2);
        r.frame(&[]);
        assert_eq!(r.press(Nav::Back), None, "B answers nothing");
        assert_eq!(r.press(Nav::Accept), Some(Answer::Players));
        assert_eq!(r.press(Nav::Right), None);
        assert_eq!(r.press(Nav::Accept), Some(Answer::PlayOn));
    }

    #[test]
    fn once_they_are_back_the_button_is_resume() {
        let mut r = Rig::new(vec![0, 1], &["a", "b"]);
        r.frame(&[]);
        assert!(r.b.kit.painted_part("players 1 and 2"));
        assert!(r.b.kit.painted("Play on without them"));
        r.b.update(Vec::new(), Vec::new(), r.now);
        r.frame(&[]);
        assert!(r.b.kit.painted("Resume") && !r.b.kit.painted("Play on without them"));
        assert_eq!(r.press(Nav::Accept), None, "guarded again");
        r.after(1.1);
        r.frame(&[]);
        assert_eq!(r.press(Nav::Accept), Some(Answer::Resume));
    }

    /// Two players' pads set (1 and 2) on a two-player cabinet.
    fn two() -> (Players<u8>, Ctx<'static, u8>) {
        let ctx = Ctx { kind: romset::Cabinet::StickAndButtons, players: 2, rigs: &[], claimed: &[], applies: true };
        let mut who = Players::default();
        let now = Instant::now();
        who.start_setting();
        for id in [1, 2] {
            plug(&mut who, id, &ctx);
            who.join(Who::Pad(id), presses::SHOULDERS, &ctx, now + Duration::from_secs(u64::from(id)));
        }
        who.end_setting();
        (who, ctx)
    }

    fn plug(who: &mut Players<u8>, id: u8, ctx: &Ctx<u8>) {
        let key = || {
            let name = format!("Pad {id}");
            (crate::players::PadKey { uuid: name.clone(), name, serial: None, place: None }, "Wired".into())
        };
        wiring::seen(who, id, PadEv::Here, false, key, ctx, Instant::now());
    }

    fn unplug(who: &mut Players<u8>, id: u8, ctx: &Ctx<u8>) -> Vec<usize> {
        wiring::seen(who, id, PadEv::Gone, false, || unreachable!(), ctx, Instant::now())
    }

    fn gone(w: &Watch) -> Option<Vec<usize>> {
        w.up.as_ref().map(|b| b.players.clone())
    }

    /// What both boards' players do with it (`Play::watch_players`,
    /// `m3::Session::watch_players`): up once in play, not under what is
    /// aside, Play on never asks again about those it played on without.
    #[test]
    fn the_box_goes_up_in_play_and_play_on_drops_those_gone() {
        let (mut who, ctx) = two();
        let (mut w, now) = (Watch::default(), Instant::now());
        assert!(!w.watch(true, &who, &ctx, now) && !w.is_up(), "everyone is here");
        assert_eq!(unplug(&mut who, 2, &ctx), [1]);
        assert!(!w.watch(false, &who, &ctx, now) && !w.is_up(), "not under a menu");
        assert!(w.watch(true, &who, &ctx, now), "up: the caller pauses");
        assert!(!w.watch(true, &who, &ctx, now), "only once");
        assert_eq!(gone(&w), Some(vec![1]));
        // Back by itself: the box stays, to be answered, with Resume.
        plug(&mut who, 2, &ctx);
        w.watch(true, &who, &ctx, now);
        assert_eq!(gone(&w), Some(vec![]));
        assert!(!w.missing());
        assert_eq!(w.answer(Answer::Resume, &mut who, &ctx), Some(Answer::Resume));
        assert!(!w.watch(true, &who, &ctx, now));
        assert_eq!(w.answer(Answer::Resume, &mut who, &ctx), None, "no box, no answer");
        // Both gone; played on without, they are not asked about again, and
        // with nobody whole every device plays.
        unplug(&mut who, 1, &ctx);
        unplug(&mut who, 2, &ctx);
        w.watch(true, &who, &ctx, now);
        assert_eq!(gone(&w), Some(vec![0, 1]));
        w.answer(Answer::PlayOn, &mut who, &ctx);
        assert!(!w.watch(true, &who, &ctx, now) && !w.is_up());
        assert_eq!(who.plays(Who::Desk, &ctx), Some(0));
        // A new game asks again.
        w.end();
        who.end_game();
        plug(&mut who, 1, &ctx);
        plug(&mut who, 2, &ctx);
        who.begin_game(&ctx);
        unplug(&mut who, 2, &ctx);
        assert!(w.watch(true, &who, &ctx, now));
        assert_eq!(gone(&w), Some(vec![1]));
    }

    #[test]
    fn under_the_box_a_join_takes_the_lost_place_after_its_first_second() {
        use gilrs::Button as B;
        let (mut who, ctx) = two();
        let (mut w, mut shoulders) = (Watch::default(), Shoulders::default());
        let now = Instant::now();
        unplug(&mut who, 2, &ctx);
        w.watch(true, &who, &ctx, now);
        plug(&mut who, 3, &ctx);
        let (none, no_nav) = (|_| None, |_| None);
        let mut hold = |w: &Watch, who: &mut Players<u8>, at: Instant, now: Instant| {
            let mut all = true;
            for b in [B::LeftTrigger, B::RightTrigger] {
                let h = w.heard(true, &mut shoulders, who, 3, PadEv::Down(b), false, none, no_nav, &ctx, at, now);
                all &= h.all;
            }
            let joined = w.shoulders_tick(true, &mut shoulders, who, &ctx, now + Duration::from_secs(3));
            for b in [B::LeftTrigger, B::RightTrigger] {
                w.heard(true, &mut shoulders, who, 3, PadEv::Up(b), false, none, no_nav, &ctx, at, now);
            }
            (all, joined)
        };
        assert_eq!(hold(&w, &mut who, now, now), (false, vec![]), "deaf in its first second");
        let later = now + Duration::from_secs(2);
        assert_eq!(hold(&w, &mut who, later, later), (true, vec![(3, 1)]), "pad 3 is player 2");
        w.watch(true, &who, &ctx, later);
        assert_eq!(gone(&w), Some(vec![]), "nobody missing: the box says Resume");
        // Under a menu, held shoulders are forgotten.
        assert!(w.shoulders_tick(false, &mut shoulders, &mut who, &ctx, later).is_empty());
    }

    #[test]
    fn a_wheel_works_the_box_and_a_pad_s_press_is_kept_from_the_game() {
        use gilrs::Button as B;
        let (mut who, ctx) = two();
        let (mut w, mut shoulders) = (Watch::default(), Shoulders::default());
        let now = Instant::now() + Duration::from_secs(2);
        unplug(&mut who, 2, &ctx);
        w.watch(true, &who, &ctx, Instant::now());
        plug(&mut who, 2, &ctx);
        w.watch(true, &who, &ctx, now);
        let paddle = |b| (b == B::LeftTrigger).then_some(Nav::Left);
        let mut said =
            |b| w.heard(true, &mut shoulders, &mut who, 9, PadEv::Down(b), true, |_| None, paddle, &ctx, now, now);
        assert_eq!(said(B::South).nav, Some(Nav::Accept));
        assert_eq!(said(B::LeftTrigger).nav, Some(Nav::Left));
        assert!(w.holds_back(B::South) && !w.holds_back(B::Start) && !w.holds_back(B::Select));
        w.answer(Answer::Resume, &mut who, &ctx);
        assert!(!w.holds_back(B::South));
    }

    #[test]
    fn a_network_game_plays_on_without_a_box() {
        let (mut who, ctx) = two();
        let lost = unplug(&mut who, 2, &ctx);
        assert_eq!(said_gone(&lost, false, false, &mut who, &ctx), None);
        assert_eq!(
            said_gone(&lost, true, false, &mut who, &ctx),
            Some("Your controller is gone: any device plays now")
        );
    }

    #[test]
    fn a_key_pressed_under_the_box_waits_to_be_let_go() {
        let mut held = std::collections::HashSet::new();
        assert!(key_held_back(&mut held, 'z', true, false, true));
        assert!(key_held_back(&mut held, 'z', true, true, false), "its repeat after the answer");
        assert!(!key_held_back(&mut held, 'z', false, false, false));
        assert!(!key_held_back(&mut held, 'z', true, false, false), "pressed afresh it is the game's");
    }
}
