//! Who plays on a Model 3 set (docs/play.md, "Players"): the Model 2
//! player's model of who plays (`crate::players::Players`, kept in
//! `players.txt`), its pads (`crate::padhub`) and its Players page
//! (`launcher::PlayersScreen`), over this player's menu.
//!
//! The player lends the session its model, its pad hub and the pad in use
//! while the set plays ([`Session::lend_pads`]) and takes them back as it
//! ends (`Ended`). The pads play as on a Model 2 game, by the same code
//! (`Session::pad`, `read_pads`): the model says which player each device
//! plays (`Players::plays`); just you, everything plays player 1. A Model 3
//! set's bindings say whose each input is (a pad's buttons its own
//! player's, `binds::Does::Hold`), so a player is a player number here.
//!
//! A player who loses their controller in play pauses the set under the
//! Model 2 player's box (`crate::lost`), by the same code, with the same
//! answers: [`Session::watch_players`], [`Session::lost_answer`].
//!
//! It lends the session its named devices too ([`Session::lend_joy`]):
//! one `devices.txt` and one profile of each kind of cabinet, so a wheel
//! set up over either board's game drives the other's.

use super::binds::{Does, Input};
use super::Session;
use crate::launcher::{PlayersGoes, PlayersOutcome, PlayersScreen, PlayersView};
use crate::padhub::PadHub;
use crate::players::{Players, Who};
use gilrs::{GamepadId, Gilrs};

/// What who plays is asked about set `set` before any pad is seen: its kind
/// of cabinet and `n` players, nothing set applying yet.
pub(super) fn bare_seating(set: &str, n: usize) -> crate::Seating {
    let kind = romset::catalogue::find(set).map_or(romset::Cabinet::Special, |e| e.cabinet);
    crate::Seating { kind, players: n, rigs: Vec::new(), claimed: Vec::new(), applies: false }
}

/// Whether nobody sits at a Model 3 run of `args` (`unattended`: the
/// player's run is one, [`Session::alone`]).
pub(crate) fn alone(args: &super::Args, unattended: bool) -> bool {
    unattended
        || args.preview
        || args.scripted()
        || args.frames.is_some()
        || args.seconds.is_some()
        || args.shot.is_some()
}

impl Session {
    /// The player's model of who plays, pad hub and pad in use, for the
    /// session to play by (and change on the Players page); `close` gives
    /// them back.
    pub fn lend_pads(&mut self, who: Players<GamepadId>, hub: PadHub<GamepadId>, pad: Option<GamepadId>) {
        (self.who, self.hub, self.pad) = (who, hub, pad);
    }

    /// The set starts, its pads and devices lent (`gil`: the player's
    /// pads): who plays it is said, by the same words as a Model 2 game's
    /// start (`Play::start_session`; `players::Players::begin_game`,
    /// `start_line`).
    pub fn begin_players(&mut self, gil: Option<&Gilrs>) {
        self.seating = self.seating_now(gil);
        let ctx = self.seating.ctx();
        if let Some(name) = self.who.begin_game(&ctx) {
            println!("players       {name} is not connected, so anything plays this time");
            let kept = if self.who.is_from_kept(&ctx) { "Kept setup: " } else { "" };
            self.menu.warn(format!("{kept}{name} is not connected, so anything plays this time"));
        } else if let Some(line) = self.who.start_line(&ctx) {
            self.menu.notify(line);
        }
    }

    /// What who plays is asked about this set now, as the Model 2 player's
    /// `Seating::of` asks it of a game: its kind of cabinet, how many
    /// players (a cabinet's, or the machines linked on this screen; a
    /// network game's one, this machine's), the devices set up together in
    /// its controls (`gil`'s pads: none without), the pads its bindings name,
    /// and whether what is set applies (not in a preview or a scripted run).
    pub(super) fn seating_now(&self, gil: Option<&Gilrs>) -> crate::Seating {
        let real = !self.args.scripted() && !self.args.preview;
        let mut seating = match romset::catalogue::find(self.set()) {
            Some(entry) => {
                crate::Seating::new(entry, Some(self.seat_n), Some(&self.bindings), gil, &self.joy, self.hub.claimed())
            }
            None => bare_seating(self.set(), self.seat_n),
        };
        if self.net {
            seating.players = 1;
        }
        seating.applies = real;
        seating
    }

    /// The player's named devices (`crate::joy::Joy`), for the session to
    /// play by and set up on its Controls page; `close` gives them back.
    /// The set's bindings take its kind of cabinet's profile under its own
    /// lines from now, as a Model 2 game's (`settings::load_bindings`).
    pub fn lend_joy(&mut self, joy: crate::joy::Joy) {
        self.joy = joy;
        self.take_profile();
    }

    /// The player's wheel force, given back in [`super::Ended`]: one device
    /// open, one stop and one test for both boards.
    pub fn lend_wheel(&mut self, force: crate::wheel_force::Force) {
        self.menu.pages.wheel = force;
        self.menu.pages.wheel.next_game();
    }

    /// The profile of the set's kind of cabinet, as the player's devices
    /// have it now, under the set's own lines; what the player reads is
    /// made again from them.
    pub(super) fn take_profile(&mut self) {
        if let Some(kind) = self.bindings.kind() {
            self.bindings.set_profile(self.joy.profile(kind), romset::bindings::RESERVED_KEYS);
        }
        self.joy.game_changed(&self.bindings);
        self.binds = self.layout.binds(&self.bindings);
    }

    /// What a key, a mouse button or the mouse's place holds: its
    /// bindings' controls, of the player the mouse and keyboard play
    /// (`Players::plays`). The keyboard's player 1 keys are that player's
    /// (a control the player has not got, a cabinet's switch, stays player
    /// 1's), and player 2's own keys stay player 2's. The keyboard of no
    /// player plays nothing, and the mouse then aims player 1's gun.
    pub(super) fn keyed(&self, input: Input) -> Vec<(usize, f32)> {
        let mouse = matches!(input, Input::Mouse(_) | Input::Point(_));
        let player = match self.who.plays(Who::Desk, &self.seating.ctx()) {
            Some(p) => p as u8 + 1,
            None if mouse => 1,
            None => return Vec::new(),
        };
        if player == 1 {
            return self.held_by(input, 1);
        }
        self.binds
            .iter()
            .filter(|(i, _)| *i == input)
            .filter_map(|(_, does)| match *does {
                Does::Hold(name, whose, amount) => {
                    let to = if whose <= 1 { player } else { whose };
                    self.control(name, to).or_else(|| self.control(name, 1)).map(|k| (k, amount))
                }
                Does::Shift(_) | Does::Gear(_) => None,
            })
            .collect()
    }

    /// The pause panel's Players row: the page over the menu, for this
    /// set's players (a cabinet's, or the machines linked on this screen),
    /// as over a Model 2 game (`Play::open_players_in_game`): as it is.
    pub(super) fn open_players(&mut self) {
        let Some(entry) = romset::catalogue::find(self.set()) else {
            return self.menu.warn("Players: this set is not in the catalogue");
        };
        self.who.cancel_setting();
        let pad_used = self.menu.pad_used;
        let link = !self.views.is_empty();
        // (The menu is open: the game's controls were let go as it opened.)
        self.players = Some(PlayersScreen::new(entry, self.seat_n, link, PlayersGoes::Resume, pad_used));
    }

    /// The Players page's frame, over the menu: true while it is up (it
    /// takes the pad's `navs`, and egui's keys).
    pub(super) fn players_ui(
        screen: &mut Option<PlayersScreen>,
        who: &mut Players<GamepadId>,
        view: &PlayersView<GamepadId>,
        ctx: &egui::Context,
        navs: &[crate::launcher::Nav],
        out: &mut Option<PlayersOutcome>,
    ) -> bool {
        let Some(s) = screen.as_mut() else { return false };
        let navs = crate::launcher::Nav::view_as_back(navs);
        *out = s.ui(ctx, &navs, who, view);
        true
    }

    /// What the page said, as over a Model 2 game: a card's Buttons opens
    /// Controls on that device's tab (the page set aside, and up again when
    /// Controls is left: [`Session::return_from_buttons`]); Back returns to
    /// the pause panel, and its button goes on to the game. Who plays is
    /// kept.
    pub(super) fn players_said(&mut self, out: PlayersOutcome) {
        match out {
            PlayersOutcome::Buttons(tab) => {
                self.players_held = self.players.take();
                self.menu.controls_over_pause();
                self.menu.pages.show_device_tab(tab);
            }
            PlayersOutcome::Go(goes) => {
                self.players = None;
                if matches!(goes, PlayersGoes::Resume) {
                    self.set_menu(false);
                }
            }
            PlayersOutcome::Back => self.players = None,
        }
        self.who.save();
    }

    /// Controls left: the Players page again.
    pub(super) fn return_from_buttons(&mut self) {
        if self.menu.on_settings() || self.players_held.is_none() {
            return;
        }
        self.players = self.players_held.take().filter(|_| self.menu.open);
    }

    /// The page is gone with the menu closing: who plays is kept.
    pub(super) fn close_players(&mut self) {
        if self.players.take().is_some() || self.players_held.take().is_some() {
            self.who.save();
        }
    }

    /// Nobody sits at this run, so a lost controller puts up no box, as over
    /// a Model 2 game (`unattended`): the player's run that ends by itself or
    /// replays ([`Session::unattended`]), a scripted run (`--keys`, the
    /// session's own `--frames`, `--seconds`, `--shot`) or the launcher's
    /// preview.
    pub(super) fn alone(&self) -> bool {
        alone(&self.args, self.unattended)
    }

    /// A set that has lost the controller of a player who was set or kept is
    /// paused under the box, once it is in play, as a Model 2 game is
    /// (`Play::watch_players`, the same `lost::Watch`): not under the menu,
    /// photo mode or the Players page (the box comes once they are closed),
    /// never in a network game (it plays on: `lost::said_gone`), nor in a run
    /// nobody sits at ([`Session::alone`]).
    pub(super) fn watch_players(&mut self, now: std::time::Instant) {
        let aside = self.menu.open || self.photo.is_some() || self.players.is_some() || self.players_held.is_some();
        let on = !self.net && !self.alone() && !aside;
        let ctx = self.seating.ctx();
        if self.lost.watch(on, &self.who, &ctx, now) {
            // The board waits under it, and what is held stays out of the
            // game until let go.
            self.shared.paused.store(true, std::sync::atomic::Ordering::Relaxed);
            self.let_go();
            self.shoulders.clear();
        }
    }

    /// What was said to the box, as over a Model 2 game (`Play::lost_answer`,
    /// `lost::Watch::answer`): Players opens the Players page over the pause
    /// menu, as its Players row does; Play on plays on without those gone;
    /// Resume goes on. What was held is not the game's until let go.
    pub(super) fn lost_answer(&mut self, answer: crate::lost::Answer) {
        let ctx = self.seating.ctx();
        let Some(answer) = self.lost.answer(answer, &mut self.who, &ctx) else { return };
        self.let_go();
        self.joy.keep_down();
        if answer == crate::lost::Answer::Players {
            self.set_menu(true);
            self.menu.pad_used = true;
            self.open_players();
        } else {
            self.resume_board();
        }
    }

    /// The menu, photo mode or the box is gone: the board model goes on,
    /// unless a lost controller's box goes up over the game at once, which
    /// keeps it waiting (no frame runs between the two).
    pub(super) fn resume_board(&mut self) {
        self.watch_players(std::time::Instant::now());
        let waits = self.menu.open || self.photo.is_some() || self.lost.is_up();
        self.shared.paused.store(waits, std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    //! The box over a lost controller on Model 3 sets: the Model 2 player's
    //! (`crate::lost`, tested there and over a running Model 2 game,
    //! `lost_controller_tests`), asked about Model 3 sets as a session asks.
    use super::*;
    use crate::lost::{Answer, Watch};
    use crate::players::wiring::{seen, PadEv};
    use crate::players::{presses, PadKey};
    use std::time::{Duration, Instant};

    fn pad(n: usize) -> GamepadId {
        // SAFETY: an id is a `usize` alone (the size is checked as it is
        // compiled), and gilrs, which hands them out, is not here (as the
        // Model 2 player's `lost_controller_tests`).
        unsafe { std::mem::transmute::<usize, GamepadId>(n) }
    }

    /// Set `set` as a session asks about it, with `pads` there and set as
    /// its players in this order.
    fn set_up(set: &str, pads: &[usize]) -> (Players<GamepadId>, crate::Seating) {
        let n = super::super::binds::players(&model3::controls::of(set));
        let seating = crate::Seating { applies: true, ..bare_seating(set, n) };
        let mut who = Players::default();
        let now = Instant::now();
        who.start_setting();
        for (i, &id) in pads.iter().enumerate() {
            let key = PadKey { name: format!("Pad {id}"), uuid: format!("{id}"), serial: None, place: None };
            who.sight(pad(id), key, "Wired".into(), false);
            who.join(Who::Pad(pad(id)), presses::SHOULDERS, &seating.ctx(), now + Duration::from_secs(i as u64 + 1));
        }
        who.end_setting();
        (who, seating)
    }

    fn unplug(who: &mut Players<GamepadId>, seating: &crate::Seating, id: usize) -> Vec<usize> {
        seen(who, pad(id), PadEv::Gone, false, || unreachable!(), &seating.ctx(), Instant::now())
    }

    #[test]
    fn a_model_3_set_pauses_under_the_model_2_box() {
        let (mut who, seating) = set_up("vf3a", &[1, 2]);
        let (ctx, now) = (seating.ctx(), Instant::now());
        let mut lost = Watch::default();
        assert!(!lost.watch(true, &who, &ctx, now), "everyone is here");
        assert_eq!(unplug(&mut who, &seating, 2), [1]);
        assert!(lost.watch(true, &who, &ctx, now), "up: the session pauses");
        assert_eq!(lost.up.as_ref().map(|b| b.players.clone()), Some(vec![1]));
        // Players opens the page over the menu; under it, no box.
        assert_eq!(lost.answer(Answer::Players, &mut who, &ctx), Some(Answer::Players));
        assert!(!lost.watch(false, &who, &ctx, now) && !lost.is_up());
        // Back to the game: the box again, while the controller is away.
        assert!(lost.watch(true, &who, &ctx, now));
        // Play on without player 2: player 1's pad stays theirs alone.
        assert_eq!(lost.answer(Answer::PlayOn, &mut who, &ctx), Some(Answer::PlayOn));
        assert!(!lost.watch(true, &who, &ctx, now), "not asked again");
        assert_eq!(who.plays(Who::Pad(pad(1)), &ctx), Some(0));
        assert_eq!(who.plays(Who::Desk, &ctx), None);
    }

    #[test]
    fn a_one_player_model_3_set_shows_the_box_too() {
        let (mut who, seating) = set_up("daytona2", &[1]);
        let mut lost = Watch::default();
        unplug(&mut who, &seating, 1);
        assert!(lost.watch(true, &who, &seating.ctx(), Instant::now()));
        assert_eq!(lost.up.as_ref().map(|b| b.players.clone()), Some(vec![0]));
    }

    #[test]
    fn a_model_3_network_game_plays_on() {
        let (mut who, seating) = set_up("daytona2", &[1]);
        let gone = unplug(&mut who, &seating, 1);
        let text = crate::lost::said_gone(&gone, true, false, &mut who, &seating.ctx());
        assert_eq!(text, Some("Your controller is gone: any device plays now"));
        assert_eq!(who.plays(Who::Desk, &seating.ctx()), Some(0), "every device plays");
    }

    /// As over a Model 2 game (`unattended`): a scripted run, a run that ends
    /// by itself, a preview have no box.
    #[test]
    fn a_model_3_run_nobody_sits_at_has_no_box() {
        let mut args = crate::args::model3_line(vec!["vf3a".into()]).expect("a command line");
        assert!(!alone(&args, false), "somebody plays");
        assert!(alone(&args, true), "the player's --seconds, --frames, --shot or a replay");
        args.frames = Some(600);
        assert!(alone(&args, false));
        args.frames = None;
        args.preview = true;
        assert!(alone(&args, false));
    }
}
