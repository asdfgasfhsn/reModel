//! The Players screen (docs/play.md, "Players"): who plays which seat. A card
//! for each seat, where its picture or its side of the cabinet is, with what
//! holds it (a lamp lights while that is used) and rows to move it, leave it
//! or take it with the keyboard; under them a line that says how many seats
//! are held and the button that starts the game. A gamepad's first press
//! takes a free seat (the player does that: `Seats::join_pad`; with one seat,
//! `Seats::take_first`). LB and RB (Q and E) move the selected seat's player
//! one seat over, X (Delete) has them leave it and J gives the keyboard one.
//!
//! The screen is opened for the launcher's game page (a cabinet of two
//! players, or Play together on one screen), from the game's settings over a
//! running game and from the pause menu; it keeps no seats of its own (they
//! are the player's `seats::Seats`, kept between runs), only what it is
//! showing. It is drawn by the kit (`kit::seats`).

use super::*;
use crate::kit::spec::{Layout, List, ListItem, Over, Row, Screen, SeatCard, SeatDevice, SeatsPage};
use crate::kit::{seat_ink, Event, Input, Kit, Source};
use crate::seats::{self, Seats, Who};
use std::time::Duration;

/// What Start does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goes {
    /// Start the game: one cabinet.
    Play(String),
    /// Start it as link play on this screen: this many machines.
    Link(String, usize),
    /// Just go back (the seats were the point): the pause menu's.
    Done,
}

pub enum Outcome {
    Go(Goes),
    Back,
}

/// What the screen needs from the player each frame.
pub struct PlayersView<'a> {
    /// The keyboard's keys in a few words ("Arrows, X V Z").
    pub keys: &'a str,
    /// Two linked pictures stand one above the other.
    pub stacked: bool,
}

/// The seat colours: P1 cyan, P2 red, P3 yellow, P4 green.
pub const SEAT_COLORS: [Color32; seats::MAX] = [crate::look::DEFAULT.accent, theme::RED, theme::YELLOW, theme::GREEN];

pub struct PlayersScreen {
    pub game: &'static romset::Game,
    kit: Kit,
    /// How many seats: a cabinet's players, or the machines on the screen.
    pub n: usize,
    /// Machines (link play) rather than the sides of one cabinet.
    pub link: bool,
    pub goes: Goes,
    /// The seat the shortcuts act on: the one whose rows had the focus last.
    sel: usize,
    /// The focus is on the start button, on no seat's row.
    on_go: bool,
    /// The seat whose new place is being asked.
    moving: Option<usize>,
    /// A line at the foot (who joined) and when it goes.
    note: Option<(String, Instant)>,
}

/// What a pad's press did on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// It is the controller that rumbles now.
    Rumbles,
    /// It took this seat.
    Seat(usize),
}

/// The one box of a one-player game: all it chooses is which controller
/// rumbles (the chosen one; with none, or with it unplugged, the one in use).
fn rumble_card<I: Copy + PartialEq>(seats: &Seats<I>) -> SeatCard {
    let device = seats.describe_rumble().map(|(name, detail)| SeatDevice {
        name,
        detail,
        lit: seats.rumble_lit(),
        pressed: ("This one is being pressed".into(), "Press another controller to move the rumble".into()),
    });
    let rows = if seats.rumble_chosen() {
        vec![Row::action(&row_id(0, "follow"), "Follow the controller in use", "", false)]
    } else {
        Vec::new()
    };
    SeatCard {
        place: "Rumble".into(),
        player: String::new(),
        colour: seat_ink(0, SEAT_COLORS[0]),
        device,
        ask: ("The controller in use".into(), "Press a button on one to keep the rumble there.".into()),
        rows,
    }
}

/// A row of seat `i`'s card.
fn row_id(i: usize, what: &str) -> String {
    format!("seat{i}-{what}")
}

/// The seat and the row of a row's id.
fn row_of_seat(id: &str) -> Option<(usize, &str)> {
    let (seat, what) = id.strip_prefix("seat")?.split_once('-')?;
    Some((seat.parse().ok()?, what))
}

impl PlayersScreen {
    pub fn new(game: &'static romset::Game, n: usize, link: bool, goes: Goes, pad_used: bool) -> PlayersScreen {
        let mut kit = Kit::on_top();
        kit.set_source(if pad_used { Source::Pad } else { Source::Keys });
        // One press starts.
        kit.focus(crate::kit::seats::GO);
        PlayersScreen {
            game,
            kit,
            n: n.clamp(1, seats::MAX),
            link,
            goes,
            sel: 0,
            on_go: true,
            moving: None,
            note: None,
        }
    }

    /// Say something at the foot for a moment.
    pub fn note(&mut self, text: impl Into<String>) {
        self.note = Some((text.into(), Instant::now()));
    }

    /// A button press on pad `id` while the screen is up. With one seat it
    /// chooses the controller that rumbles, and nobody takes a seat; else a
    /// pad with no seat takes the next free one. Some: the press did that (and
    /// is no move on the screen), with what to say.
    pub fn pad_press<I: Copy + PartialEq>(&mut self, id: I, seats: &mut Seats<I>) -> Option<Pressed> {
        let done = if self.n == 1 {
            seats.choose_rumble(id).then_some(Pressed::Rumbles)
        } else if seats.seat_of(Who::Pad(id)).is_none() {
            seats.join_pad(id, self.n).map(Pressed::Seat)
        } else {
            None
        };
        if done.is_some() {
            seats.used(Who::Pad(id));
        }
        done
    }

    /// What the machines are called: cars in a racing game.
    fn noun(&self) -> &'static str {
        if self.game.kind == romset::Kind::Racing {
            "car"
        } else {
            "machine"
        }
    }

    /// Where seat `i` plays: the side of the cabinet, or where its machine's picture is.
    fn place(&self, i: usize, stacked: bool) -> &'static str {
        match (self.link, self.n, i) {
            (_, 1, _) => "Rumble",
            (false, _, 0) => "Left side",
            (false, ..) => "Right side",
            (true, 2, 0) if stacked => "Top",
            (true, 2, _) if stacked => "Bottom",
            (true, 2, 0) => "Left",
            (true, 2, _) => "Right",
            (true, _, 0) => "Top left",
            (true, _, 1) => "Top right",
            (true, _, 2) => "Bottom left",
            _ => "Bottom right",
        }
    }

    fn lead(&self) -> String {
        let n = ["No", "One", "Two", "Three", "Four"][self.n];
        match (self.link, self.n) {
            (false, 1) => "One player. Choose which controller rumbles.".to_string(),
            (false, _) => format!("One cabinet, {} players.", n.to_lowercase()),
            (true, _) => format!("{n} {}s on this screen. Each player has their own.", self.noun()),
        }
    }

    /// The foot's line for who holds what, and the button's label.
    fn status<I: Copy + PartialEq>(&self, seats: &Seats<I>) -> (String, String) {
        let (n, taken) = (self.n, seats.taken(self.n));
        let line = if n == 1 {
            "Every controller and the keyboard still play.".to_string()
        } else if taken >= n {
            "Everyone is in.".to_string()
        } else if self.link {
            format!("{taken} of {n} seats taken. An empty seat's {} stays on the grid.", self.noun())
        } else if taken == 0 {
            "No seat is taken. A controller plays the left side.".to_string()
        } else if seats.held(0).is_none() {
            format!("{taken} of {n} seats taken. A controller with no seat plays the left side.")
        } else {
            format!("{taken} of {n} seats taken. Nobody plays the right side.")
        };
        let label = match &self.goes {
            Goes::Play(_) => "Play".to_string(),
            Goes::Link(..) if taken == 0 => "Start".to_string(),
            Goes::Link(..) => format!("Start, {taken} player{}", if taken == 1 { "" } else { "s" }),
            Goes::Done => "Done".to_string(),
        };
        (line, label)
    }

    /// The places seat `from` can move to.
    fn others(&self, from: usize) -> Vec<usize> {
        (0..self.n).filter(|&i| i != from).collect()
    }

    fn card<I: Copy + PartialEq>(&self, i: usize, seats: &Seats<I>, view: &PlayersView) -> SeatCard {
        if self.n == 1 {
            return rumble_card(seats);
        }
        let held = seats.held(i);
        let keys = held == Some(Who::Keyboard);
        let device = seats.describe(i).map(|(name, detail)| SeatDevice {
            name,
            detail: if keys { view.keys.to_string() } else { detail },
            lit: seats.lit(i),
            pressed: if self.n > 2 {
                ("Being pressed".into(), "Press to find it".into())
            } else {
                ("This one is being pressed".into(), "Press a button to find it".into())
            },
        });
        let ask = if self.n > 2 {
            ("Press a button".to_string(), "on a controller".to_string())
        } else {
            ("Press a button on a controller".to_string(), "That press only takes the seat.".to_string())
        };
        let row = |what: &str, name: &str| Row::action(&row_id(i, what), name, "", false);
        let mut rows = Vec::new();
        if held.is_some() {
            let to = match self.n {
                2 => {
                    let place = self.place(1 - i, view.stacked);
                    let at = if self.link { "" } else { "the " };
                    format!("Move to {at}{}", place.to_lowercase())
                }
                _ => "Move…".to_string(),
            };
            rows.push(row("move", &to));
            rows.push(row("leave", "Leave this seat"));
        } else if seats.keyboard_on() {
            rows.push(row("keys", "Use the keyboard here"));
        }
        SeatCard {
            place: self.place(i, view.stacked).to_string(),
            player: format!("Player {}", i + 1),
            colour: seat_ink(i, SEAT_COLORS[i]),
            device,
            ask,
            rows,
        }
    }

    fn screen<I: Copy + PartialEq>(&self, seats: &Seats<I>, view: &PlayersView) -> Screen {
        let (status, button) = self.status(seats);
        let status = self.note.as_ref().map_or(status, |n| n.0.clone());
        let page = SeatsPage {
            who: self.game.title.to_string(),
            lead: self.lead(),
            seats: (0..self.n).map(|i| self.card(i, seats, view)).collect(),
            status,
            button,
        };
        let over = self.moving.map(|from| {
            let items = self.others(from).into_iter().map(|i| {
                let there = seats.describe(i).map_or("empty".to_string(), |d| format!("swap with {}", d.0));
                ListItem::choice(self.place(i, view.stacked), &there, false)
            });
            Over::List(List { title: "Move to".into(), items: items.collect(), ..List::default() })
        });
        Screen { layout: Layout::Seats(Box::new(page)), over }
    }

    fn move_to<I: Copy + PartialEq>(&mut self, from: usize, to: usize, seats: &mut Seats<I>) {
        if seats.move_seat(from, to, self.n) {
            let name = seats.describe(to).map_or(String::new(), |d| d.0);
            self.sel = to;
            // (On the start button it stays there: A still starts.)
            if !self.on_go {
                self.kit.focus(&row_id(to, "move"));
            }
            self.note(format!("{name} is now player {}", to + 1));
        }
    }

    /// One player: the rumble follows whichever controller is in use again.
    fn follow<I: Copy + PartialEq>(&mut self, seats: &mut Seats<I>) {
        if seats.rumble_chosen() {
            seats.clear_rumble();
            self.kit.focus(crate::kit::seats::GO);
        }
    }

    fn leave<I: Copy + PartialEq>(&mut self, i: usize, seats: &mut Seats<I>) {
        if self.n == 1 {
            return self.follow(seats);
        }
        if let Some((name, _)) = seats.describe(i) {
            seats.leave(i);
            self.sel = i;
            self.kit.focus(&row_id(i, "keys"));
            self.note(format!("{name} left player {}'s seat", i + 1));
        }
    }

    /// Give seat `i` to the keyboard, from wherever it is.
    fn keyboard_to<I: Copy + PartialEq>(&mut self, i: usize, seats: &mut Seats<I>) {
        let taken = match seats.keyboard_seat() {
            Some(at) => seats.move_seat(at, i, seats::MAX),
            None => seats.join_keyboard_at(i, self.n),
        };
        if taken {
            self.sel = i;
            self.kit.focus(&row_id(i, "leave"));
            self.note(format!("Keyboard is player {}", i + 1));
        }
    }

    fn apply<I: Copy + PartialEq>(&mut self, event: Event, seats: &mut Seats<I>) -> Option<Outcome> {
        match event {
            Event::Activate(id) => match row_of_seat(&id) {
                Some((i, "move")) if self.n == 2 => self.move_to(i, 1 - i, seats),
                Some((i, "move")) => self.moving = Some(i),
                Some((i, "leave")) => self.leave(i, seats),
                Some((i, "keys")) => self.keyboard_to(i, seats),
                Some((_, "follow")) => self.follow(seats),
                _ => {}
            },
            Event::Choose(k) => {
                if let Some(from) = self.moving.take() {
                    if let Some(&to) = self.others(from).get(k) {
                        self.move_to(from, to, seats);
                    }
                }
            }
            Event::Close => self.moving = None,
            Event::Button(_) => return Some(Outcome::Go(self.goes.clone())),
            Event::Back => return Some(Outcome::Back),
            _ => {}
        }
        None
    }

    /// Draw the screen over everything and act on the input: `navs` are the pad's, the
    /// keyboard's are read from `ctx`, and taken: what is under the screen gets none.
    /// The outcome, once it has one.
    pub fn ui<I: Copy + PartialEq>(
        &mut self,
        ctx: &egui::Context,
        navs: &[Nav],
        seats: &mut Seats<I>,
        view: &PlayersView,
    ) -> Option<Outcome> {
        // The shortcuts: not while a place is being asked.
        let none = egui::Modifiers::NONE;
        let (q, e, delete, join) = ctx.input_mut(|i| {
            (
                i.consume_key(none, egui::Key::Q),
                i.consume_key(none, egui::Key::E),
                i.consume_key(none, egui::Key::Delete),
                i.consume_key(none, egui::Key::J),
            )
        });
        // The lamps: a keyboard key lights the keyboard's.
        let typed = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })));
        if typed || q || e || delete || join {
            seats.used(Who::Keyboard);
        }
        if self.moving.is_none() {
            let step = |d: isize| navs.contains(if d < 0 { &Nav::PrevGroup } else { &Nav::NextGroup });
            for d in [-1isize, 1] {
                if step(d) || (d < 0 && q) || (d > 0 && e) {
                    // Of two seats either button swaps them, whichever is chosen.
                    if self.n == 2 {
                        let from = if seats.held(self.sel).is_some() { self.sel } else { 1 - self.sel };
                        self.move_to(from, 1 - from, seats);
                    } else if let Some(to) = self.sel.checked_add_signed(d) {
                        self.move_to(self.sel, to, seats);
                    }
                }
            }
            if delete || navs.contains(&Nav::Saves) {
                self.leave(self.sel, seats);
            }
            if join && self.n > 1 && seats.keyboard_seat().is_none() {
                let free = |i: &usize| seats.held(*i).is_none();
                if let Some(at) = Some(self.sel).filter(free).or_else(|| (0..self.n).find(free)) {
                    self.keyboard_to(at, seats);
                }
            }
        }
        if self.note.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(3500)) {
            self.note = None;
        }
        let screen = self.screen(seats, view);
        // (Y is Continue elsewhere: it does nothing here.)
        let taken = [Nav::PrevGroup, Nav::NextGroup, Nav::Saves, Nav::Continue];
        let pad: Vec<(Nav, bool)> = navs.iter().filter(|n| !taken.contains(n)).map(|&n| (n, false)).collect();
        if pad.is_empty() && navs.iter().any(|n| taken.contains(n)) {
            self.kit.set_source(Source::Pad);
        }
        let events = self.kit.show(ctx, &screen, &Input { pad: &pad, ..Input::default() }).events;
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. })));
        let row = self.kit.focused_row(&screen).and_then(row_of_seat).map(|r| r.0);
        self.on_go = row.is_none();
        self.sel = row.unwrap_or(self.sel);
        let lit = if self.n == 1 { seats.rumble_lit() } else { (0..self.n).any(|i| seats.lit(i)) };
        if lit {
            ctx.request_repaint_after(seats::LAMP);
        }
        if self.note.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        for event in events {
            if let Some(out) = self.apply(event, seats) {
                return Some(out);
            }
        }
        None
    }
}

/// The screen for the gallery, as it says it itself: `n` seats holding
/// `holders` (None: empty; "Keyboard": the keyboard), made-up controllers.
#[cfg(test)]
pub fn sample(n: usize, holders: &[Option<(&str, &str)>], moving: Option<usize>) -> Screen {
    let link = n > 2;
    let game = romset::games::find(if link { "daytona" } else { "vf2" }).unwrap();
    let goes = match (n, link) {
        (1, _) => Goes::Done,
        (_, true) => Goes::Link(game.id.into(), n),
        _ => Goes::Play(game.id.into()),
    };
    let mut s = PlayersScreen::new(game, n, link, goes, true);
    s.moving = moving;
    let mut seats = Seats::<u32>::default();
    seats.leave(0);
    for (i, holder) in holders.iter().enumerate() {
        match holder {
            Some(("Keyboard", _)) => {
                seats.join_keyboard_at(i, seats::MAX);
            }
            Some((name, detail)) => {
                let key = seats::PadKey { name: name.to_string(), uuid: format!("u{i}"), place: None };
                seats.sight(i as u32, key, detail.to_string());
                if n == 1 {
                    seats.choose_rumble(i as u32);
                    seats.used(Who::Pad(i as u32));
                    continue;
                }
                seats.join_pad(i as u32, seats::MAX);
                if let Some(at) = seats.seat_of(Who::Pad(i as u32)) {
                    seats.move_seat(at, i, seats::MAX);
                }
                if i == 0 {
                    seats.used(Who::Pad(0));
                }
            }
            None => {}
        }
    }
    let mut screen = s.screen(&seats, &PlayersView { keys: "Arrows, X V Z", stacked: false });
    if let Layout::Seats(page) = &mut screen.layout {
        page.who = "Sample Racer".into();
    }
    screen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(game: &str, n: usize, link: bool) -> PlayersScreen {
        let g = romset::games::find(game).unwrap();
        let goes = if link { Goes::Link(game.into(), n) } else { Goes::Play(game.into()) };
        PlayersScreen::new(g, n, link, goes, true)
    }

    const VIEW: PlayersView = PlayersView { keys: "Arrows, X V Z", stacked: false };

    struct Rig {
        s: PlayersScreen,
        seats: Seats<u32>,
        ctx: egui::Context,
        size: egui::Vec2,
        frames: u32,
    }

    impl Rig {
        fn new(s: PlayersScreen) -> Rig {
            Rig::at(s, vec2(1280.0, 720.0))
        }

        fn at(s: PlayersScreen, size: egui::Vec2) -> Rig {
            let ctx = crate::kit::gallery::context(size);
            let mut r = Rig { s, seats: Seats::default(), ctx, size, frames: 0 };
            r.frame(&[], Vec::new());
            r.frame(&[], Vec::new());
            r
        }

        fn frame(&mut self, navs: &[Nav], events: Vec<egui::Event>) -> Option<Outcome> {
            self.frames += 1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(f64::from(self.frames) * 0.1),
                events,
                ..Default::default()
            };
            let mut out = None;
            let mut left = 0;
            let (s, seats) = (&mut self.s, &mut self.seats);
            let mut full = self.ctx.run_ui(input, |ui| {
                out = s.ui(ui.ctx(), navs, seats, &VIEW);
                left = ui.input(|i| i.events.iter().filter(|e| matches!(e, egui::Event::Key { .. })).count());
            });
            assert_eq!(left, 0, "no key reaches what is under the screen");
            full.textures_delta.clear();
            out
        }

        /// One pad press, then a frame for what it changed.
        fn press(&mut self, nav: Nav) -> Option<Outcome> {
            let out = self.frame(&[nav], Vec::new());
            out.or_else(|| self.frame(&[], Vec::new()))
        }

        fn key(&mut self, key: egui::Key) -> Option<Outcome> {
            let event = egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            };
            let out = self.frame(&[], vec![event]);
            out.or_else(|| self.frame(&[], Vec::new()))
        }

        /// The focused row's id; "" on the button.
        fn on(&self) -> String {
            let screen = self.s.screen(&self.seats, &VIEW);
            self.s.kit.focused_row(&screen).unwrap_or_default().to_string()
        }

        fn pad(&mut self, id: u32, name: &str) {
            let key = seats::PadKey { name: name.to_string(), uuid: format!("u{id}"), place: None };
            self.seats.sight(id, key, "Wired".to_string());
        }

        /// A pad connects and takes a seat, and the screen shows it.
        fn join(&mut self, id: u32, n: usize) {
            self.pad(id, "Pad");
            self.seats.join_pad(id, n);
            self.frame(&[], Vec::new());
        }

        fn held(&self) -> Vec<Option<Who<u32>>> {
            (0..self.s.n).map(|i| self.seats.held(i)).collect()
        }
    }

    const KB: Option<Who<u32>> = Some(Who::Keyboard);
    const PAD: Option<Who<u32>> = Some(Who::Pad(1));

    /// The lead, the foot and the button for `n` seats of which `held` are
    /// taken by the keyboard (the first) and pads.
    fn says(game: &str, n: usize, held: &[usize]) -> (String, String, String) {
        let link = n > 2;
        let s = screen(game, n, link);
        let mut seats = Seats::<u32>::default();
        seats.leave(0);
        for (k, &i) in held.iter().enumerate() {
            seats.sight(
                k as u32,
                seats::PadKey { name: "Pad".into(), uuid: format!("u{k}"), place: None },
                "Wired".into(),
            );
            seats.join_pad(k as u32, seats::MAX);
            let at = seats.seat_of(Who::Pad(k as u32)).unwrap();
            seats.move_seat(at, i, seats::MAX);
        }
        let (status, button) = s.status(&seats);
        (s.lead(), status, button)
    }

    #[test]
    fn every_count_and_state_has_its_own_true_line() {
        let line = |held: &[usize]| says("vf2", 2, held).1;
        assert_eq!(says("vf2", 2, &[]).0, "One cabinet, two players.");
        assert_eq!(line(&[0, 1]), "Everyone is in.");
        assert_eq!(line(&[0]), "1 of 2 seats taken. Nobody plays the right side.");
        assert_eq!(line(&[1]), "1 of 2 seats taken. A controller with no seat plays the left side.");
        assert_eq!(line(&[]), "No seat is taken. A controller plays the left side.");
        assert_eq!(says("vf2", 2, &[0]).2, "Play");
        for (n, cars) in [(3, "Three"), (4, "Four")] {
            let all: Vec<usize> = (0..n).collect();
            for taken in 0..=n {
                let (lead, status, button) = says("daytona", n, &all[..taken]);
                assert_eq!(lead, format!("{cars} cars on this screen. Each player has their own."));
                let want = if taken == n {
                    "Everyone is in.".to_string()
                } else {
                    format!("{taken} of {n} seats taken. An empty seat's car stays on the grid.")
                };
                assert_eq!(status, want);
                let label = match taken {
                    0 => "Start".to_string(),
                    1 => "Start, 1 player".to_string(),
                    t => format!("Start, {t} players"),
                };
                assert_eq!(button, label);
            }
        }
        let (lead, status, _) = says("daytona", 1, &[0]);
        assert_eq!(lead, "One player. Choose which controller rumbles.");
        assert_eq!(status, "Every controller and the keyboard still play.");
    }

    #[test]
    fn places_name_the_sides_or_the_pictures() {
        let vf = screen("vf2", 2, false);
        assert_eq!((vf.place(0, false), vf.place(1, false)), ("Left side", "Right side"));
        let dt = screen("daytona", 4, true);
        let places: Vec<&str> = (0..4).map(|i| dt.place(i, false)).collect();
        assert_eq!(places, ["Top left", "Top right", "Bottom left", "Bottom right"]);
        let two = screen("daytona", 2, true);
        assert_eq!((two.place(1, false), two.place(1, true)), ("Right", "Bottom"));
    }

    #[test]
    fn one_press_starts_and_back_goes_back() {
        for (game, n, link) in [("vf2", 2, false), ("daytona", 4, true), ("daytona", 1, false)] {
            let mut r = Rig::new(screen(game, n, link));
            assert!(matches!(r.press(Nav::Accept), Some(Outcome::Go(_))), "{game} {n}");
            assert!(matches!(r.press(Nav::Back), Some(Outcome::Back)));
            assert!(matches!(r.key(egui::Key::Enter), Some(Outcome::Go(_))));
            assert!(matches!(r.key(egui::Key::Escape), Some(Outcome::Back)));
        }
    }

    #[test]
    fn the_rows_move_leave_and_take_with_the_keyboard() {
        let mut r = Rig::new(screen("vf2", 2, false));
        r.join(1, 2);
        assert_eq!(r.on(), "");
        // Up from the button to the nearer card, left and right between them.
        r.press(Nav::Up);
        assert_eq!(r.on(), "seat1-leave");
        r.press(Nav::Left);
        assert_eq!(r.on(), "seat0-leave");
        r.press(Nav::Up);
        assert_eq!(r.on(), "seat0-move");
        r.press(Nav::Accept);
        assert_eq!(r.held(), [PAD, KB]);
        assert_eq!(r.on(), "seat1-move", "the focus follows the player");
        r.press(Nav::Down);
        r.press(Nav::Accept);
        assert_eq!(r.held(), [PAD, None]);
        assert_eq!(r.on(), "seat1-keys");
        r.press(Nav::Accept);
        assert_eq!(r.held(), [PAD, KB]);
        r.press(Nav::Down);
        assert_eq!(r.on(), "", "past the last row is the button");
    }

    #[test]
    fn four_seats_are_walked_and_a_move_asks_where() {
        let mut r = Rig::new(screen("daytona", 4, true));
        r.join(1, 4);
        assert_eq!(r.held(), [KB, PAD, None, None]);
        r.press(Nav::Up);
        assert_eq!(r.on(), "seat3-keys");
        r.press(Nav::Up);
        assert_eq!(r.on(), "seat1-leave");
        r.press(Nav::Up);
        r.press(Nav::Left);
        assert_eq!(r.on(), "seat0-move");
        r.press(Nav::Accept);
        assert_eq!(r.s.moving, Some(0));
        // Back closes the question and nothing else.
        assert!(r.press(Nav::Back).is_none());
        assert_eq!((r.s.moving, r.held()), (None, vec![KB, PAD, None, None]));
        r.press(Nav::Accept);
        // Top right, bottom left, bottom right.
        r.press(Nav::Down);
        r.press(Nav::Accept);
        assert_eq!(r.held(), [None, PAD, KB, None]);
        assert_eq!(r.on(), "seat2-move");
        r.press(Nav::Down);
        r.press(Nav::Down);
        assert_eq!(r.on(), "");
    }

    #[test]
    fn three_seats_leave_the_fourth_place_empty() {
        let mut r = Rig::new(screen("daytona", 3, true));
        assert!(!r.s.kit.painted("Bottom right") && r.s.kit.painted("Bottom left"));
        let at = |r: &Rig, t: &str| r.s.kit.text_at(t).unwrap();
        assert!(at(&r, "Bottom left").top() > at(&r, "Top left").top());
        assert!((at(&r, "Bottom left").left() - at(&r, "Top left").left()).abs() <= 2.0);
        // Nothing to the right of the third card.
        r.press(Nav::Up);
        r.press(Nav::Up);
        assert_eq!(r.on(), "seat0-leave");
    }

    /// LB and RB (Q and E) move the selected seat's player, X (Delete) has them leave; the
    /// keyboard comes back with J.
    #[test]
    fn the_old_shortcuts_still_work() {
        let mut r = Rig::new(screen("vf2", 2, false));
        r.join(1, 2);
        r.press(Nav::NextGroup);
        assert_eq!(r.held(), [PAD, KB]);
        // (Of two seats either button swaps them.)
        r.press(Nav::NextGroup);
        assert_eq!(r.held(), [KB, PAD]);
        r.key(egui::Key::Q);
        assert_eq!(r.held(), [PAD, KB]);
        r.key(egui::Key::Q);
        assert_eq!(r.held(), [KB, PAD]);
        // (Y is Continue elsewhere: it takes no seat away.)
        r.press(Nav::Continue);
        assert_eq!(r.seats.taken(2), 2);
        r.press(Nav::Saves);
        assert_eq!(r.held(), [None, PAD]);
        // From the empty side too: the one player there is moves.
        r.press(Nav::NextGroup);
        assert_eq!(r.held(), [PAD, None]);
        r.press(Nav::PrevGroup);
        assert_eq!(r.held(), [None, PAD]);
        r.press(Nav::Right);
        r.key(egui::Key::Delete);
        assert_eq!(r.seats.taken(2), 0);
        r.key(egui::Key::J);
        assert_eq!(r.seats.taken(2), 1);
    }

    /// A swap from the start button leaves the focus there.
    #[test]
    fn a_swap_does_not_take_the_start_away() {
        let mut r = Rig::new(screen("vf2", 2, false));
        r.join(1, 2);
        r.press(Nav::NextGroup);
        assert_eq!(r.held(), [PAD, KB]);
        assert!(matches!(r.key(egui::Key::Enter), Some(Outcome::Go(_))), "one press starts it still");
    }

    /// The rumble's choice in a one-player game gives nobody a player: the
    /// next gun game has the keyboard and mouse as player 1, now and after a
    /// restart.
    #[test]
    fn choosing_the_rumble_leaves_the_players_of_a_gun_game_alone() {
        let mut r = Rig::new(screen("daytona", 1, false));
        r.pad(1, "Pad");
        assert_eq!(r.s.pad_press(1, &mut r.seats), Some(Pressed::Rumbles));
        let gun = romset::games::find("vcop2").unwrap();
        let players = seats::cabinet_players(&gun.controls);
        let holders = |s: &Seats<u32>| [0, 1].map(|i| crate::cabinet::holder(s, i, &[]));
        assert_eq!(players, 2);
        assert_eq!(holders(&r.seats), [KB, None]);
        assert!(!crate::cabinet::active(&r.seats, players, &[]));
        let mut next = Seats::<u32>::from_text(&r.seats.to_text());
        next.sight(1, seats::PadKey { name: "Pad".into(), uuid: "u1".into(), place: None }, "Wired".into());
        assert_eq!(holders(&next), [KB, None], "{}", r.seats.to_text());
    }

    /// With one seat the box is the rumble's: a press on a pad takes it,
    /// and its one row hands it back to whichever is in use.
    #[test]
    fn one_seat_chooses_the_rumble_and_nothing_else() {
        let mut r = Rig::new(screen("daytona", 1, false));
        r.pad(1, "Pad");
        r.frame(&[], Vec::new());
        assert!(r.s.kit.painted("The controller in use") && !r.s.kit.painted("Leave this seat"));
        assert!(!r.s.kit.painted("Use the keyboard here"));
        // The shortcuts have nothing to do here.
        r.press(Nav::Saves);
        r.key(egui::Key::J);
        assert_eq!(r.held(), [KB]);
        assert_eq!(r.s.pad_press(1, &mut r.seats), Some(Pressed::Rumbles));
        assert_eq!(r.s.pad_press(1, &mut r.seats), None, "the chosen one's press moves on the screen");
        assert_eq!((r.seats.held(0), r.seats.held(1)), (KB, None), "no seat moves");
        r.frame(&[], Vec::new());
        assert!(r.s.kit.painted("Pad") && r.s.kit.painted("Rumble"));
        r.press(Nav::Up);
        assert_eq!(r.on(), "seat0-follow");
        r.press(Nav::Accept);
        assert!(!r.seats.rumble_chosen(), "follows the one in use");
        assert_eq!((r.seats.held(0), r.seats.held(1)), (KB, None), "as it was");
        // Chosen and then unplugged: the row still lets it go.
        r.s.pad_press(1, &mut r.seats);
        r.seats.unplug(1);
        r.frame(&[], Vec::new());
        assert!(r.s.kit.painted("The controller in use") && r.s.kit.painted("Follow the controller in use"));
    }

    #[test]
    fn it_holds_at_every_size() {
        let sizes = crate::kit::gallery::SIZES.iter().copied().chain([(854, 480)]);
        for (w, h) in sizes {
            for (game, n, link) in [("vf2", 1, false), ("vf2", 2, false), ("daytona", 3, true), ("daytona", 4, true)] {
                for pads in [0, n] {
                    let size = vec2(w as f32, h as f32);
                    let mut r = Rig::at(screen(game, n, link), size);
                    for id in 0..pads as u32 {
                        r.pad(id + 1, "Xbox Wireless Controller");
                        if n == 1 {
                            r.seats.choose_rumble(id + 1);
                        } else {
                            r.seats.join_pad(id + 1, n);
                        }
                    }
                    r.frame(&[], Vec::new());
                    r.frame(&[], Vec::new());
                    let what = format!("{w}x{h} {n} seats, {pads} pads");
                    assert_eq!(r.s.kit.cut_short(), Vec::<String>::new(), "{what}");
                    let all = Rect::from_min_size(Pos2::ZERO, size);
                    let Layout::Seats(page) = r.s.screen(&r.seats, &VIEW).layout else { unreachable!() };
                    let rows: Vec<Rect> =
                        page.seats.iter().flat_map(|c| &c.rows).map(|row| r.s.kit.row_rect(&row.id).unwrap()).collect();
                    for (i, a) in rows.iter().enumerate() {
                        assert!(all.contains_rect(*a), "{what}: {a:?}");
                        assert!(rows[..i].iter().all(|b| !a.shrink(1.0).intersects(*b)), "{what}: rows overlap");
                    }
                }
            }
        }
    }
}
