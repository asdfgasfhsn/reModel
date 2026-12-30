//! A player's controller has gone in play: the game is paused and a Question
//! box over it says so, until it is back, another takes its place, or the
//! player says to go on without it.

use crate::kit::{Event, Input, Kit, Layout, Over, Screen};
use crate::launcher::Nav;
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
}
