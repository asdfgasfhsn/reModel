//! The Players screen (docs/play.md, "Players"): who plays which seat. A
//! card for each seat (P1 to P4 in the seat's colour, which side or which
//! machine it plays, and the device that holds it, with a lamp that lights
//! while that device is used) over a footer that says how many seats are
//! held and starts the game. A gamepad's first press takes the next free
//! seat (the player does that: `Seats::join_pad`); LB and RB (Q and E) move
//! the selected seat's player one seat over, Y (Delete) has them leave it.
//!
//! The screen is opened for the launcher's game page (a cabinet of two
//! players, or Play together on one screen), from the pause menu while a
//! game runs, and from the settings; it keeps no seats of its own (they are
//! the player's `seats::Seats`, kept between runs), only what it is showing.

use super::*;
use crate::kit::bare::Frame;
use crate::kit::{Cap, Kit, Press};
use crate::look::pal;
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
}

/// The seat colours: P1 cyan, P2 red, P3 yellow, P4 green.
pub const SEAT_COLORS: [Color32; seats::MAX] = [crate::look::DEFAULT.accent, theme::RED, theme::YELLOW, theme::GREEN];

pub struct PlayersScreen {
    pub game: &'static romset::Game,
    /// What draws the frame round the seats.
    kit: Kit,
    /// How many seats: a cabinet's players, or the machines on the screen.
    pub n: usize,
    /// Machines (link play) rather than the sides of one cabinet.
    pub link: bool,
    pub goes: Goes,
    /// The selected seat, or the Start button.
    sel: usize,
    on_button: bool,
    pad_used: bool,
    /// A line over the footer (who joined) and when it goes.
    note: Option<(String, Instant)>,
}

/// What a click or press asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cmd {
    Select(usize),
    Leave,
    Join(usize),
    Go,
    Back,
    MoveBy(i32),
}

impl PlayersScreen {
    pub fn new(game: &'static romset::Game, n: usize, link: bool, goes: Goes, pad_used: bool) -> PlayersScreen {
        PlayersScreen {
            game,
            kit: Kit::default(),
            n: n.clamp(1, seats::MAX),
            link,
            goes,
            sel: 0,
            on_button: false,
            pad_used,
            note: None,
        }
    }

    /// Say something under the seats for a moment.
    pub fn note(&mut self, text: impl Into<String>) {
        self.note = Some((text.into(), Instant::now()));
    }

    /// What the machines are called: cars in a racing game.
    fn noun(&self) -> &'static str {
        if self.game.kind == romset::Kind::Racing {
            "car"
        } else {
            "machine"
        }
    }

    /// The seat's place: the side of the cabinet, or the machine and where its picture is.
    fn tag(&self, i: usize) -> String {
        if !self.link {
            return if i == 0 { "Left side" } else { "Right side" }.to_string();
        }
        let noun = self.noun();
        let noun = format!("{}{}", noun[..1].to_uppercase(), &noun[1..]);
        let at = match (self.n, i) {
            (2, 0) => "left",
            (2, _) => "right",
            (_, 0) => "top left",
            (_, 1) => "top right",
            (_, 2) => "bottom left",
            _ => "bottom right",
        };
        format!("{noun} {} · {at}", i + 1)
    }

    fn context(&self) -> (&'static str, String) {
        if self.link {
            let noun = self.noun();
            ("Play together", format!("{} {noun}s on this screen. Each seat drives its own {noun}.", self.n))
        } else {
            ("One cabinet", format!("{} players. P1 plays the left side, P2 the right.", self.n))
        }
    }

    /// The footer's line, and the start button's label.
    fn status(&self, taken: usize) -> (String, String) {
        let n = self.n;
        let line = if self.link {
            if taken >= n {
                "Everyone is in.".to_string()
            } else {
                format!("{taken} of {n} seats held. Empty seats' {}s stay on the grid.", self.noun())
            }
        } else if taken >= n {
            "Ready.".to_string()
        } else {
            format!("{taken} of {n} seats held. A seat with no controller plays nothing.")
        };
        let label = match &self.goes {
            Goes::Play(_) => "Play".to_string(),
            Goes::Link(..) => format!("Start, {taken} player{}", if taken == 1 { "" } else { "s" }),
            Goes::Done => "Done".to_string(),
        };
        (line, label)
    }

    fn apply<I: Copy + PartialEq>(&mut self, cmd: Cmd, seats: &mut Seats<I>) -> Option<Outcome> {
        match cmd {
            Cmd::Select(i) => {
                self.sel = i.min(self.n - 1);
                self.on_button = false;
            }
            Cmd::Leave => {
                if self.on_button {
                    return None;
                }
                if let Some((name, _)) = seats.describe(self.sel) {
                    seats.leave(self.sel);
                    self.note(format!("{name} left seat P{}", self.sel + 1));
                }
            }
            Cmd::Join(i) => {
                self.sel = i;
                if seats.join_keyboard_at(i, self.n) {
                    self.note(format!("Keyboard took seat P{}", i + 1));
                }
            }
            Cmd::MoveBy(d) => {
                let to = self.sel as i32 + d;
                if !self.on_button && to >= 0 && seats.move_seat(self.sel, to as usize, self.n) {
                    let name = seats.describe(to as usize).map_or(String::new(), |d| d.0);
                    self.sel = to as usize;
                    self.note(format!("{name} moved to P{}", to + 1));
                }
            }
            Cmd::Go => return Some(Outcome::Go(self.goes.clone())),
            Cmd::Back => return Some(Outcome::Back),
        }
        None
    }

    /// Draw the screen over everything and act on the input: `navs` are the pad's, the
    /// keyboard's are read here. The outcome, once it has one.
    pub fn ui<I: Copy + PartialEq>(
        &mut self,
        ctx: &egui::Context,
        navs: &[Nav],
        seats: &mut Seats<I>,
        view: &PlayersView,
    ) -> Option<Outcome> {
        let keys = Launcher::keys(ctx);
        let (join, delete) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::J),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Delete),
            )
        });
        if !navs.is_empty() {
            self.pad_used = true;
        } else if !keys.is_empty() || join || delete {
            self.pad_used = false;
        }
        let mut cmds: Vec<Cmd> = Vec::new();
        // (The keyboard's S is the game page's key: not leaving a seat; Delete is.)
        for &nav in Nav::view_as_back(navs).iter().chain(keys.iter().filter(|&&k| k != Nav::Saves)) {
            let n = self.n;
            match nav {
                Nav::Left if !self.on_button => self.sel = self.sel.saturating_sub(1),
                Nav::Right if !self.on_button => self.sel = (self.sel + 1).min(n - 1),
                Nav::Down => self.on_button = true,
                Nav::Up => self.on_button = false,
                Nav::PrevGroup => cmds.push(Cmd::MoveBy(-1)),
                Nav::NextGroup => cmds.push(Cmd::MoveBy(1)),
                Nav::Saves => cmds.push(Cmd::Leave),
                Nav::Accept => cmds.push(Cmd::Go),
                Nav::Back => cmds.push(Cmd::Back),
                _ => {}
            }
        }
        if delete {
            cmds.push(Cmd::Leave);
        }
        if join && seats.keyboard_seat().is_none() {
            let at = if seats.held(self.sel).is_none() {
                Some(self.sel)
            } else {
                (0..self.n).find(|&i| seats.held(i).is_none())
            };
            cmds.extend(at.map(Cmd::Join));
        }
        // The lamps: a keyboard key lights the keyboard's.
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))) {
            seats.used(Who::Keyboard);
        }
        if self.note.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(3500)) {
            self.note = None;
        }

        let screen = ctx.content_rect();
        let u = theme::scale(ctx);
        let mut clicks: Vec<Cmd> = Vec::new();
        let taken = seats.taken(self.n);
        let (status, label) = self.status(taken);
        let status = self.note.as_ref().map_or(status, |n| n.0.clone());
        let any_lit = (0..self.n).any(|i| seats.lit(i));
        let (mode, text) = self.context();
        let lead = format!("{mode} · {text}");
        let hints = self.hints(seats, &label);
        egui::Area::new(Id::unique("players screen"))
            .fixed_pos(screen.min)
            .order(egui::Order::Tooltip)
            .interactable(true)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                let frame = Frame {
                    heading: "Players",
                    who: self.game.title,
                    lead: &lead,
                    status: &status,
                    button: &label,
                    focused: self.on_button,
                    hints,
                };
                let framed = self.kit.frame(ctx, ui, frame);
                if framed.button {
                    clicks.push(Cmd::Go);
                }
                clicks.extend(framed.presses.iter().filter_map(|press| match press {
                    Press::Accept => Some(Cmd::Go),
                    Press::Back => Some(Cmd::Back),
                    Press::SaveFor | Press::Remove => Some(Cmd::Leave),
                    _ => None,
                }));

                // The seat cards.
                let p = ui.painter().clone();
                let body = framed.body;
                let gap = 20.0 * u;
                let w = (body.width() - gap * (self.n as f32 - 1.0)) / self.n as f32;
                let h = body.height().min(280.0 * u);
                for i in 0..self.n {
                    let rect = Rect::from_min_size(pos2(body.left() + i as f32 * (w + gap), body.top()), vec2(w, h));
                    self.paint_seat(ui, &p, rect, i, seats, view, u, &mut clicks);
                }
            });
        if any_lit {
            ctx.request_repaint_after(seats::LAMP);
        }
        if self.note.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        for cmd in cmds.into_iter().chain(clicks) {
            if let Some(out) = self.apply(cmd, seats) {
                return Some(out);
            }
        }
        None
    }

    /// The hint bar's entries for the input used last.
    fn hints<I: Copy + PartialEq>(&self, seats: &Seats<I>, go: &str) -> Vec<(Vec<Cap>, String, Option<Press>)> {
        let go = match &self.goes {
            Goes::Link(..) => "Start",
            _ => go,
        };
        let hint = |caps: Vec<Cap>, what: &str, press| (caps, what.to_string(), press);
        let leave = Some(Press::SaveFor);
        if self.pad_used {
            vec![
                hint(vec![Cap::Key("LB"), Cap::Key("RB")], "Move my seat", None),
                hint(vec![Cap::X], "Leave seat", leave),
                hint(vec![Cap::A], go, Some(Press::Accept)),
                hint(vec![Cap::B], "Back", Some(Press::Back)),
            ]
        } else {
            let mut h = vec![
                hint(vec![Cap::Key("Q"), Cap::Key("E")], "Move my seat", None),
                hint(vec![Cap::Key("Del")], "Leave seat", leave),
            ];
            if seats.keyboard_seat().is_none() {
                h.push(hint(vec![Cap::Key("J")], "Keyboard joins", None));
            }
            h.push(hint(vec![Cap::Key("Enter")], go, Some(Press::Accept)));
            h.push(hint(vec![Cap::Key("Esc")], "Back", Some(Press::Back)));
            h
        }
    }

    /// One seat's card.
    #[allow(clippy::too_many_arguments)]
    fn paint_seat<I: Copy + PartialEq>(
        &self,
        ui: &mut Ui,
        p: &Painter,
        rect: Rect,
        i: usize,
        seats: &Seats<I>,
        view: &PlayersView,
        u: f32,
        clicks: &mut Vec<Cmd>,
    ) {
        let color = SEAT_COLORS[i];
        let r = ui.interact(rect, Id::unique(("players seat", i)), Sense::click());
        if r.clicked() {
            clicks.push(if seats.held(i).is_none() && seats.keyboard_seat().is_none() {
                Cmd::Join(i)
            } else {
                Cmd::Select(i)
            });
        }
        let held = seats.describe(i);
        let sel = self.sel == i && !self.on_button;
        let radius = 18.0 * u;
        if held.is_some() {
            p.rect_filled(rect, radius, Color32::from_white_alpha(if r.hovered() { 30 } else { 22 }));
        } else {
            p.rect_filled(rect, radius, Color32::from_white_alpha(8));
        }
        if sel {
            p.rect_stroke(rect, radius, Stroke::new(2.5 * u, pal().accent), StrokeKind::Inside);
        } else if held.is_none() {
            let pts = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()];
            p.extend(egui::Shape::dashed_line(
                &pts,
                Stroke::new(1.6 * u, Color32::from_white_alpha(46)),
                10.0 * u,
                7.0 * u,
            ));
        }
        let pad = 22.0 * u;
        let ink = if held.is_some() { color } else { color.gamma_multiply(0.35) };
        p.text(
            pos2(rect.left() + pad, rect.top() + 14.0 * u),
            Align2::LEFT_TOP,
            format!("P{}", i + 1),
            theme::seat_numeral(66.0 * u),
            ink,
        );
        let tag_font = FontId::new(12.0 * u, theme::bold());
        let tag = fit_text(p, &self.tag(i).to_uppercase(), &tag_font, rect.width() - pad * 2.0 - 80.0 * u);
        p.text(pos2(rect.right() - pad, rect.top() + 30.0 * u), Align2::RIGHT_TOP, tag, tag_font, pal().text_dim);
        let strip = Rect::from_min_size(
            pos2(rect.left() + pad * 0.8, rect.bottom() - 92.0 * u),
            vec2(rect.width() - pad * 1.6, 72.0 * u),
        );
        match held {
            Some((name, detail)) => {
                p.rect_filled(strip, 12.0 * u, Color32::from_white_alpha(14));
                let icon = Rect::from_min_size(strip.min + vec2(12.0 * u, 14.0 * u), vec2(60.0 * u, 44.0 * u));
                p.rect_filled(icon, 8.0 * u, color);
                let kb = seats.held(i) == Some(Who::Keyboard);
                p.text(
                    icon.center(),
                    Align2::CENTER_CENTER,
                    if kb { "KEYS" } else { "PAD" },
                    FontId::new(15.0 * u, theme::bold()),
                    pal().ink,
                );
                let lamp = pos2(strip.right() - 18.0 * u, strip.center().y);
                let lit = seats.lit(i);
                if lit {
                    p.circle_filled(lamp, 12.0 * u, theme::GREEN.gamma_multiply(0.25));
                }
                p.circle_filled(lamp, 6.5 * u, if lit { theme::GREEN } else { Color32::from_white_alpha(40) });
                let room = lamp.x - 16.0 * u - (icon.right() + 14.0 * u);
                let detail = if kb { view.keys.to_string() } else { detail };
                let font = FontId::new(20.0 * u, theme::bold());
                let name = fit_text(p, &name, &font, room);
                let small = FontId::new(14.0 * u, FontFamily::Proportional);
                let two = !detail.is_empty();
                let x = icon.right() + 14.0 * u;
                p.text(
                    pos2(x, strip.center().y - if two { 11.0 * u } else { 0.0 }),
                    Align2::LEFT_CENTER,
                    name,
                    font,
                    pal().text,
                );
                if two {
                    p.text(
                        pos2(x, strip.center().y + 13.0 * u),
                        Align2::LEFT_CENTER,
                        fit_text(p, &detail, &small, room),
                        small,
                        pal().text_dim,
                    );
                }
            }
            None => {
                let font = FontId::new(16.0 * u, FontFamily::Proportional);
                let text = if seats.keyboard_seat().is_none() {
                    "Press a button on a controller, or J for the keyboard"
                } else {
                    "Press a button on a controller"
                };
                // (A narrow card says the short of it, whole.)
                let room = strip.width() - 20.0 * u;
                let wide = p.layout_no_wrap(text.to_string(), font.clone(), pal().text_dim).size().x;
                let text = fit_text(p, if wide > room { "Press to join" } else { text }, &font, room);
                p.text(strip.center(), Align2::CENTER_CENTER, text, font, pal().text_dim);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(game: &str, n: usize, link: bool) -> PlayersScreen {
        let g = romset::games::find(game).unwrap();
        let goes = if link { Goes::Link(game.into(), n) } else { Goes::Play(game.into()) };
        PlayersScreen::new(g, n, link, goes, true)
    }

    /// A frame of the screen, headless: the pad's `navs` and these keys pressed.
    fn frame(
        s: &mut PlayersScreen,
        seats: &mut Seats<u32>,
        ctx: &egui::Context,
        navs: &[Nav],
        keys: &[egui::Key],
    ) -> Option<Outcome> {
        let events = keys
            .iter()
            .map(|&k| egui::Event::Key {
                key: k,
                physical_key: Some(k),
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            })
            .collect();
        run(s, seats, ctx, navs, events)
    }

    fn run(
        s: &mut PlayersScreen,
        seats: &mut Seats<u32>,
        ctx: &egui::Context,
        navs: &[Nav],
        events: Vec<egui::Event>,
    ) -> Option<Outcome> {
        let size = vec2(1280.0, 720.0);
        let input =
            egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), events, ..Default::default() };
        theme::sync(ctx, size.y);
        let mut out = None;
        let mut full = ctx.run_ui(input, |ui| {
            let view = PlayersView { keys: "Arrows, X V Z" };
            out = s.ui(ui.ctx(), navs, seats, &view);
        });
        full.textures_delta.clear();
        out
    }

    fn ctx() -> egui::Context {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        ctx
    }

    fn pad(seats: &mut Seats<u32>, id: u32, name: &str) {
        let key = seats::PadKey { name: name.to_string(), uuid: format!("u{id}") };
        seats.sight(id, key, "Wired".to_string());
    }

    #[test]
    fn the_context_lines_name_the_cabinet_or_the_machines() {
        let vf = screen("vf2", 2, false);
        assert_eq!(vf.context().0, "One cabinet");
        assert!(vf.context().1.starts_with("2 players. P1 plays the left side"));
        assert_eq!((vf.tag(0), vf.tag(1)), ("Left side".to_string(), "Right side".to_string()));
        let dt = screen("daytona", 4, true);
        assert_eq!(dt.context().1, "4 cars on this screen. Each seat drives its own car.");
        assert_eq!(dt.tag(0), "Car 1 · top left");
        assert_eq!(dt.tag(3), "Car 4 · bottom right");
        assert_eq!(screen("daytona", 2, true).tag(1), "Car 2 · right");
    }

    #[test]
    fn the_footer_counts_the_seats() {
        let vf = screen("vf2", 2, false);
        assert_eq!(vf.status(2).0, "Ready.");
        assert_eq!(vf.status(1).0, "1 of 2 seats held. A seat with no controller plays nothing.");
        assert_eq!(vf.status(2).1, "Play");
        let dt = screen("daytona", 4, true);
        assert_eq!(
            dt.status(3),
            ("3 of 4 seats held. Empty seats' cars stay on the grid.".to_string(), "Start, 3 players".to_string())
        );
        assert_eq!(dt.status(1).1, "Start, 1 player");
        assert_eq!(dt.status(4).0, "Everyone is in.");
    }

    #[test]
    fn it_draws_and_a_plays_b_goes_back() {
        let (ctx, mut seats) = (ctx(), Seats::<u32>::default());
        let mut s = screen("vf2", 2, false);
        assert!(frame(&mut s, &mut seats, &ctx, &[], &[]).is_none());
        assert!(
            matches!(frame(&mut s, &mut seats, &ctx, &[Nav::Accept], &[]), Some(Outcome::Go(Goes::Play(g))) if g == "vf2")
        );
        assert!(matches!(frame(&mut s, &mut seats, &ctx, &[Nav::Back], &[]), Some(Outcome::Back)));
        assert!(matches!(frame(&mut s, &mut seats, &ctx, &[], &[egui::Key::Escape]), Some(Outcome::Back)));
        let mut s = screen("daytona", 4, true);
        assert!(matches!(
            frame(&mut s, &mut seats, &ctx, &[], &[egui::Key::Enter]),
            Some(Outcome::Go(Goes::Link(_, 4)))
        ));
    }

    /// LB and RB (Q and E) move the selected seat's player, X (Delete) has them leave; the
    /// keyboard comes back with J.
    #[test]
    fn a_player_moves_leaves_and_the_keyboard_rejoins() {
        let (ctx, mut seats) = (ctx(), Seats::<u32>::default());
        pad(&mut seats, 1, "Pad");
        seats.join_pad(1, 2);
        let mut s = screen("vf2", 2, false);
        // P1 (the keyboard) selected: RB moves it to P2, and the pad to P1.
        frame(&mut s, &mut seats, &ctx, &[Nav::NextGroup], &[]);
        assert_eq!((seats.held(0), seats.held(1)), (Some(Who::Pad(1)), Some(Who::Keyboard)));
        assert_eq!(s.sel, 1, "the selection follows the player");
        // At the right edge there is no further to go.
        frame(&mut s, &mut seats, &ctx, &[Nav::NextGroup], &[]);
        assert_eq!(seats.keyboard_seat(), Some(1));
        // Q moves it back.
        frame(&mut s, &mut seats, &ctx, &[], &[egui::Key::Q]);
        assert_eq!(seats.keyboard_seat(), Some(0));
        // (Y is Continue elsewhere: it takes no seat away.)
        frame(&mut s, &mut seats, &ctx, &[Nav::Continue], &[]);
        assert_eq!(seats.taken(2), 2);
        // X leaves the selected seat: P1, the keyboard.
        frame(&mut s, &mut seats, &ctx, &[Nav::Saves], &[]);
        assert_eq!((seats.held(0), seats.held(1)), (None, Some(Who::Pad(1))));
        // Delete leaves the pad's seat (P2) once it is selected.
        frame(&mut s, &mut seats, &ctx, &[Nav::Right], &[]);
        frame(&mut s, &mut seats, &ctx, &[], &[egui::Key::Delete]);
        assert_eq!(seats.taken(2), 0);
        // J: the keyboard takes the selected seat, if it is free.
        frame(&mut s, &mut seats, &ctx, &[], &[egui::Key::J]);
        assert_eq!(seats.keyboard_seat(), Some(1));
    }

    #[test]
    fn a_click_selects_a_seat_and_an_empty_one_takes_the_keyboard_when_it_is_out() {
        let (ctx, mut seats) = (ctx(), Seats::<u32>::default());
        let mut s = screen("vf2", 2, false);
        frame(&mut s, &mut seats, &ctx, &[], &[]);
        let click = |s: &mut PlayersScreen, seats: &mut Seats<u32>, at: Pos2| {
            run(s, seats, &ctx, &[], vec![egui::Event::PointerMoved(at)]);
            for pressed in [true, false] {
                let ev = vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ];
                run(s, seats, &ctx, &[], ev);
            }
        };
        click(&mut s, &mut seats, pos2(900.0, 400.0));
        assert_eq!(s.sel, 1);
        // The keyboard leaves P1; a click on the empty P1 seats it again.
        seats.leave(0);
        click(&mut s, &mut seats, pos2(300.0, 400.0));
        assert_eq!(seats.keyboard_seat(), Some(0));
    }
}
