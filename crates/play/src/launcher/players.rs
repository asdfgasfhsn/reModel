//! The Players page (docs/play.md, "Players"): who plays. Just you (one card
//! with every device behind it), setting (press in the order you play), and
//! the players set or kept (a card each, with what to swap, take out and
//! keep). A press on a controller joins (the player does that:
//! [`PlayersScreen::pad_press`]); Space or a click gives the mouse and
//! keyboard a place.
//!
//! The page is opened for the launcher's game page (a cabinet of two players,
//! or Play together on one screen), from the game's settings over a running
//! game and from the pause menu. Who plays is `players::Players`', which the
//! page only asks and tells; opening it moves nobody. It is drawn by the kit
//! (`kit::seats`). It is the same for a Model 3 set (`m3`, whose menu opens
//! it too): it is made over a catalogue entry, either board's.

use super::*;
use crate::controls::{self, pad_style, PadStyle};
use crate::figure::Art;
use crate::kit::spec::{
    Layout, List, ListItem, Over, Row, Screen, SeatCard, SeatDevice, SeatInfo, SeatPicture, SeatsPage,
};
use crate::kit::{seat_ink, seats as kit_seats, Event, Input, Kit, Source, Value};
use crate::players::{self, kind_name, presses, Ctx, Players, Scope, Who};
use romset::bindings::Input as Bound;
use romset::{Bindings, Cabinet, PadButton};

/// What Start does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goes {
    /// Start the game: one cabinet.
    Play(String),
    /// Start it as link play on this screen: this many machines.
    Link(String, usize),
    /// Back to the paused game it was opened over.
    Resume,
}

use crate::pages::controls::DeviceTab;

pub enum Outcome {
    Go(Goes),
    Back,
    /// A card's Buttons: Controls on that device's tab, and back here.
    Buttons(DeviceTab),
}

/// What the page needs from the player each frame.
pub struct PlayersView<'a, I> {
    /// The game, as `players::Players` is asked about it.
    pub ctx: Ctx<'a, I>,
    /// The game's controls, for what a device does in it.
    pub bindings: Option<&'a Bindings>,
    /// Two linked pictures stand one above the other.
    pub stacked: bool,
}

/// The seat colours: P1 cyan, P2 red, P3 yellow, P4 green.
pub const SEAT_COLORS: [Color32; players::MAX] = [crate::look::DEFAULT.accent, theme::RED, theme::YELLOW, theme::GREEN];

/// The page's rows and choices, by id.
const SET: &str = "set";
const RUMBLE: &str = "rumble";
const KEEP: &str = "keep";

/// A number of players or machines, as a sentence starts with it.
fn count(n: usize) -> &'static str {
    ["No", "One", "Two", "Three", "Four"][n.min(4)]
}

/// The pad style of a gamepad from its name and the vendor in its SDL UUID
/// (the third two bytes, low byte first).
fn style_of(name: &str, uuid: &str) -> PadStyle {
    let vendor = uuid.get(8..12).and_then(|h| u16::from_str_radix(h, 16).ok()).map(u16::swap_bytes);
    pad_style(name, vendor)
}

pub struct PlayersScreen {
    /// The set, of either board.
    pub game: romset::catalogue::Entry,
    kit: Kit,
    /// How many seats: a cabinet's players, or the machines on the screen.
    pub n: usize,
    /// Machines (link play) rather than the sides of one cabinet.
    pub link: bool,
    pub goes: Goes,
    /// The seat whose new place is being asked.
    moving: Option<usize>,
    /// Opened straight into setting: Back from it leaves the page.
    pub opened_setting: bool,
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

/// Where the page stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    JustYou,
    Setting,
    Set,
}

impl PlayersScreen {
    pub fn new(game: romset::catalogue::Entry, n: usize, link: bool, goes: Goes, pad_used: bool) -> PlayersScreen {
        let mut kit = Kit::on_top();
        kit.set_source(if pad_used { Source::Pad } else { Source::Keys });
        // One press starts.
        kit.focus(kit_seats::GO);
        PlayersScreen { game, kit, n: n.clamp(1, players::MAX), link, goes, moving: None, opened_setting: false }
    }

    /// A press to join (`press`: which) on controller `id` while the page is
    /// up. Just you takes none: there is nobody to join. Some: the player it
    /// is now, and the press was no move on the page.
    pub fn pad_press<I: Copy + PartialEq>(
        &mut self,
        id: I,
        press: u32,
        seats: &mut Players<I>,
        ctx: &Ctx<I>,
        now: Instant,
    ) -> Option<usize> {
        if !seats.setting() && !seats.is_set(ctx) {
            return None;
        }
        let done = seats.join(Who::Pad(id), press, ctx, now);
        if done.is_some() {
            seats.press(Who::Pad(id), now);
        }
        done
    }

    fn state<I: Copy + PartialEq>(&self, seats: &Players<I>, ctx: &Ctx<I>) -> State {
        match () {
            _ if seats.setting() => State::Setting,
            _ if seats.is_set(ctx) => State::Set,
            _ => State::JustYou,
        }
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
            (_, 1, _) => "",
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

    /// The players that are in.
    fn taken<I: Copy + PartialEq>(&self, seats: &Players<I>, ctx: &Ctx<I>) -> Vec<usize> {
        (0..self.n).filter(|&p| seats.describe(p, ctx).is_some()).collect()
    }

    /// The mouse and keyboard may still take a place.
    fn desk_waits<I: Copy + PartialEq>(&self, seats: &Players<I>, ctx: &Ctx<I>) -> bool {
        self.state(seats, ctx) != State::JustYou && seats.desk_on() && seats.seat(Who::Desk, ctx).is_none()
    }

    fn lead<I: Copy + PartialEq>(&self, seats: &Players<I>, ctx: &Ctx<I>) -> String {
        match self.state(seats, ctx) {
            State::Setting => "Press in the order you want to play.".into(),
            State::JustYou => {
                let devices = if seats.desk_on() { "Every device" } else { "Every controller" };
                let first = format!("Just you. {devices} here plays as player 1");
                match () {
                    _ if seats.has_kept(ctx) => format!("{first}. The kept setup is not in use just now."),
                    _ if self.link => format!("{first}; the other {}s have nobody at them.", self.noun()),
                    _ => format!("{first}, and the one you touched last is in charge."),
                }
            }
            State::Set => {
                let who = if self.link {
                    format!("{} {}s on this screen", count(self.n), self.noun())
                } else {
                    let k = self.taken(seats, ctx).len();
                    format!("{} player{}", count(k), if k == 1 { "" } else { "s" })
                };
                let kept = match seats.kept_as(ctx) {
                    Some(Scope::Kind) => format!("kept for {}", kind_name(ctx.kind).to_lowercase()),
                    Some(Scope::Every) => "kept for every game".into(),
                    None => "until reModel closes".into(),
                };
                let missing = seats.missing(ctx);
                let then = match missing.first() {
                    _ if seats.would_fall_back(ctx) => {
                        return format!(
                            "{who}, {kept}. None of their devices is connected, so a game started now has \
                             every device as player 1."
                        )
                    }
                    Some(p) => format!("Player {}'s device is not connected.", p + 1),
                    None => "Nothing else can take over the game.".into(),
                };
                format!("{who}, {kept}. {then}")
            }
        }
    }

    /// The foot's line (none where the choice to keep stands there).
    fn status<I: Copy + PartialEq>(&self, seats: &Players<I>, ctx: &Ctx<I>) -> String {
        let (n, taken) = (self.n, self.taken(seats, ctx));
        match self.state(seats, ctx) {
            State::JustYou if n > 1 => "Nothing needs setting. Set who plays when someone joins you.".into(),
            State::JustYou => "Nothing needs setting.".into(),
            State::Set => String::new(),
            State::Setting => match taken.len() {
                0 => "Nobody in yet. Done now is just you.".into(),
                k if k == n => "Everyone is in.".into(),
                1 => format!("1 of {n} in. Done now leaves player {} playing alone.", taken[0] + 1),
                k if self.link => {
                    let (one, on) = (self.noun(), "stay on the grid");
                    format!("{k} of {n} in. {}{}s with no player {on}.", one[..1].to_uppercase(), &one[1..])
                }
                k => format!("{k} of {n} in."),
            },
        }
    }

    /// The foot's button: what starts, or ends setting.
    fn button<I: Copy + PartialEq>(&self, seats: &Players<I>, ctx: &Ctx<I>) -> String {
        let state = self.state(seats, ctx);
        match &self.goes {
            _ if state == State::Setting => "Done".into(),
            Goes::Play(_) => "Play".into(),
            Goes::Link(..) if state == State::JustYou => "Start".into(),
            Goes::Link(..) => match self.taken(seats, ctx).len() {
                1 => "Start, 1 player".into(),
                k => format!("Start, {k} players"),
            },
            Goes::Resume => "Resume".into(),
        }
    }

    /// The places seat `from` can move to.
    fn others(&self, from: usize) -> Vec<usize> {
        (0..self.n).filter(|&i| i != from).collect()
    }

    /// The picture of a gamepad or named device that is `model`.
    fn art(&self, model: &str, uuid: &str, named: bool) -> Option<SeatPicture> {
        let art = if named {
            match self.game.cabinet {
                Cabinet::Gun => Art::Gun,
                Cabinet::Driving | Cabinet::Handlebar => Art::Wheel,
                Cabinet::TwinStick => Art::Twin,
                Cabinet::StickAndButtons => Art::Arcade,
                Cabinet::RideOn | Cabinet::FlightStick | Cabinet::Special => return None,
            }
        } else {
            Art::pad(style_of(model, uuid))
        };
        Some(SeatPicture::Art(art))
    }

    /// The line under a controller's name.
    fn detail<I>(&self, d: &players::Device<I>) -> String {
        if !d.named || d.detail != "Gamepad" {
            return d.detail.clone();
        }
        let what = match self.game.cabinet {
            Cabinet::Gun => "Light gun",
            Cabinet::Driving => "Wheel",
            Cabinet::Handlebar => "Handlebars",
            Cabinet::TwinStick => "Twin sticks",
            Cabinet::StickAndButtons => "Arcade stick",
            Cabinet::RideOn | Cabinet::FlightStick | Cabinet::Special => "Controller",
        };
        what.to_string()
    }

    /// What a device does in this game, in a line.
    fn about<I: Copy + PartialEq>(&self, who: Who<I>, seats: &Players<I>, bindings: Option<&Bindings>) -> String {
        let Some(b) = bindings else { return String::new() };
        let c = b.controls();
        let of = |name: &str| c.buttons.iter().position(|x| x.name == name).map_or(&[][..], |i| b.button(i));
        let gun = !c.guns.is_empty();
        match who {
            Who::Desk => {
                let key = |name| of(name).iter().find(|i| matches!(i, Bound::Key(_))).map(Bound::text);
                // (A Model 3 set's bindings say whose each input is: its own few words.)
                let keys = match self.game.system {
                    romset::catalogue::System::Model3 => crate::m3::binds::keys_summary(b),
                    romset::catalogue::System::Model2 => crate::cabinet::keys_summary(b),
                };
                let play = if gun { "Mouse aims and fires".to_string() } else { keys };
                let start = key("start").map(|k| format!("{k} starts"));
                let coin = key("coin1").or_else(|| key("coin")).map(|k| format!("{k} adds a coin"));
                let system: Vec<String> = start.into_iter().chain(coin).collect();
                [play, system.join(", ")].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("; ") + "."
            }
            Who::Pad(id) => {
                let Some(d) = seats.connected().into_iter().find(|d| d.id == id && !d.named) else {
                    return String::new();
                };
                let style = style_of(&d.model, &d.uuid);
                let pad = |inputs: &[Bound]| {
                    inputs.iter().find_map(|i| match i {
                        Bound::Pad(p) => Some(style.name(*p)),
                        _ => None,
                    })
                };
                let mut says = Vec::new();
                if gun {
                    says.push("A stick aims".to_string());
                    says.extend(pad(b.pad_fire()).map(|p| format!("{p} fires")));
                }
                says.extend(pad(of("start")).map(|p| format!("{p} starts")));
                if !gun {
                    says.extend(pad(of("coin1")).map(|p| format!("{p} adds a coin")));
                }
                if says.is_empty() {
                    String::new()
                } else {
                    says.join(", ") + "."
                }
            }
        }
    }

    /// The one card of just you: the device in charge, and behind it the rest.
    fn just_you<I: Copy + PartialEq>(&self, seats: &Players<I>) -> SeatCard {
        let pads = seats.connected();
        let desk = seats.desk_on();
        let (used, main) = self.in_charge(seats);
        // (The mouse and keyboard are what this page is worked with before
        // any controller is touched.)
        let pressed = match used {
            None if main != Who::Desk => (String::new(), String::new()),
            _ => ("In charge: you touched it last".into(), String::new()),
        };
        let of = |id: I| pads.iter().find(|d| d.id == id);
        let (name, detail, picture) = match main {
            Who::Desk => ("Mouse and keyboard".to_string(), String::new(), Some(SeatPicture::Desk)),
            Who::Pad(id) => of(id).map_or_else(Default::default, |d| {
                (d.name.clone(), self.detail(d), self.art(&d.model, &d.uuid, d.named))
            }),
        };
        let line = |name: &str, value: &str, who: Who<I>| SeatInfo {
            name: name.into(),
            value: value.into(),
            lit: Some(seats.used_lately(who)),
        };
        let mut info = Vec::new();
        if desk && main != Who::Desk {
            info.push(line("Mouse", "Move it to take over", Who::Desk));
            info.push(line("Keyboard", "Press a key to take over", Who::Desk));
        }
        let rest = pads.iter().filter(|d| main != Who::Pad(d.id));
        info.extend(rest.map(|d| line(&d.name, "Press a button to take over", Who::Pad(d.id))));
        let mut rows = vec![self.buttons(0, main, seats)];
        // One player: which controller rumbles, the one in use or one kept to.
        if self.n == 1 && (!pads.is_empty() || seats.rumble_chosen()) {
            let mut choices = vec!["The controller in use"];
            choices.extend(pads.iter().map(|d| d.name.as_str()));
            let chosen = seats.rumble_pad().and_then(|id| pads.iter().position(|d| d.id == id));
            let at = match chosen {
                Some(i) => i + 1,
                None if seats.rumble_chosen() => {
                    choices.push("One that is not connected");
                    choices.len() - 1
                }
                None => 0,
            };
            rows.push(Row::stepper(RUMBLE, "Rumble", &choices, at));
        }
        let why = if self.n == 1 { "To keep to one device" } else { "For a second player, or to keep to one device" };
        rows.push(Row::link(SET, "Set who plays", why));
        SeatCard {
            spare: true,
            player: "Player 1".into(),
            place: "Just you".into(),
            colour: seat_ink(0, SEAT_COLORS[0]),
            device: Some(SeatDevice { name, detail, gone: false, lit: true, pressed }),
            picture,
            info_heading: if info.is_empty() { String::new() } else { "Also player 1".into() },
            info,
            rows,
            ..SeatCard::default()
        }
    }

    /// How each kind of device joins, for an empty seat.
    fn ways<I: Copy + PartialEq>(&self, seats: &Players<I>, ctx: &Ctx<I>) -> (Vec<SeatInfo>, String) {
        let pad = controls::pad_in_use();
        let shoulders =
            format!("Hold {} and {}", pad.name(PadButton::LeftShoulder), pad.name(PadButton::RightShoulder));
        let line = |name: &str, value: &str| SeatInfo { name: name.into(), value: value.into(), lit: None };
        let mut ways = vec![line("Controller", &format!("{shoulders} together"))];
        let mut short = vec![shoulders];
        if self.desk_waits(seats, ctx) {
            ways.push(line("Keyboard", "Press Space"));
            ways.push(line("Mouse", "Click"));
            short.push("press Space".into());
            short.push("or click".into());
        }
        match self.game.cabinet {
            Cabinet::Gun => ways.push(line("Light gun", "Pull the trigger, or hold Start")),
            Cabinet::Driving | Cabinet::Handlebar => ways.push(line("Wheel", "A button or paddle on it")),
            _ => {}
        }
        (ways, short.join(", ") + ".")
    }

    /// The card of player `i` while setting, or set.
    /// A card's way to its device's controls.
    fn buttons<I: Copy + PartialEq>(&self, i: usize, who: Who<I>, seats: &Players<I>) -> Row {
        let name = match self.device_tab(who, seats) {
            DeviceTab::Devices if self.game.cabinet == Cabinet::Driving => "Wheel and pedals",
            _ => "Buttons",
        };
        Row::link(&row_id(i, "buttons"), name, "")
    }

    /// The Controls tab of a device: a gamepad's, the keyboard's, or the one
    /// for the kind's own devices.
    fn device_tab<I: Copy + PartialEq>(&self, who: Who<I>, seats: &Players<I>) -> DeviceTab {
        match who {
            Who::Desk => DeviceTab::Keys,
            Who::Pad(id) => match seats.connected().iter().any(|d| d.id == id && d.named) {
                true => DeviceTab::Devices,
                false => DeviceTab::Pad,
            },
        }
    }

    /// Just you: the device in charge, and which of them it is.
    fn in_charge<I: Copy + PartialEq>(&self, seats: &Players<I>) -> (Option<Who<I>>, Who<I>) {
        let pads = seats.connected();
        let desk = seats.desk_on();
        let used = seats.last_used().filter(|w| match w {
            Who::Desk => desk,
            Who::Pad(id) => pads.iter().any(|d| d.id == *id),
        });
        // Before anything is used: the only gamepad, else the mouse and keyboard.
        let main = used.unwrap_or_else(|| match (pads.len(), pads.first()) {
            (n, Some(d)) if n == 1 || !desk => Who::Pad(d.id),
            _ => Who::Desk,
        });
        (used, main)
    }

    fn card<I: Copy + PartialEq>(&self, i: usize, seats: &Players<I>, view: &PlayersView<I>) -> SeatCard {
        let at = &view.ctx;
        let setting = seats.setting();
        let mut card = SeatCard {
            player: format!("Player {}", i + 1),
            place: self.place(i, view.stacked).to_string(),
            colour: seat_ink(i, SEAT_COLORS[i]),
            ..SeatCard::default()
        };
        let Some((name, detail)) = seats.describe(i, at) else {
            let (info, short) = self.ways(seats, at);
            card.ask = ("Press to join".into(), short);
            card.about = "The press only joins: it does nothing else.".into();
            card.info = info;
            return card;
        };
        let who = seats.device_of(i, at);
        let desk = who == Some(Who::Desk);
        card.picture = match who {
            Some(Who::Desk) => Some(SeatPicture::Desk),
            Some(Who::Pad(id)) => {
                seats.connected().iter().find(|d| d.id == id).and_then(|d| self.art(&d.model, &d.uuid, d.named))
            }
            // (Gone: by the name it was known by.)
            None => self.art(&name, "", false),
        };
        let words = match (desk, self.n > 2) {
            (true, false) => ("This one is being used", "Move or press to find it"),
            (false, false) => ("This one is being pressed", "Press a button to find it"),
            (true, true) => ("Being used", "Press to find it"),
            (false, true) => ("Being pressed", "Press to find it"),
        };
        let gone = seats.missing(at).contains(&i);
        let pressed = if gone { Default::default() } else { (words.0.to_string(), words.1.to_string()) };
        let here = match who {
            Some(Who::Pad(id)) => seats.connected().into_iter().find(|d| d.id == id),
            _ => None,
        };
        // (A wheel or a stick says what it is, where nothing says how it is
        // connected.)
        let detail = match here {
            _ if gone => "Not connected".into(),
            Some(d) if detail == d.detail => self.detail(&d),
            _ => detail,
        };
        card.device = Some(SeatDevice { name, detail, gone, lit: seats.lit(i, at), pressed });
        if let Some(who) = who {
            card.about = self.about(who, seats, view.bindings);
        }
        let row = |what: &str, name: &str| Row::action(&row_id(i, what), name, "", false);
        if !setting {
            card.rows.extend(who.map(|who| self.buttons(i, who, seats)));
            card.spare = !card.rows.is_empty();
            if self.n == 2 {
                let other = 2 - i;
                let how = if seats.describe(1 - i, at).is_some() { "Swap with" } else { "Move to" };
                card.rows.push(row("move", &format!("{how} player {other}")));
            } else if self.n > 2 {
                card.rows.push(row("move", "Move\u{2026}"));
            }
        }
        card.rows.push(row("leave", "Take out"));
        card
    }

    /// The devices that are in no card, and what they do meanwhile.
    fn strip<I: Copy + PartialEq>(&self, seats: &Players<I>, ctx: &Ctx<I>) -> (String, Vec<(String, String)>) {
        let setting = seats.setting();
        let mut out = Vec::new();
        let idle = |plays: &str| format!("{plays} the menus, not the game");
        if seats.desk_on() && seats.seat(Who::Desk, ctx).is_none() {
            let state = if setting { "One player has both".into() } else { idle("Work") };
            out.push(("Mouse and keyboard".to_string(), state));
        }
        for d in seats.connected() {
            if seats.seat(Who::Pad(d.id), ctx).is_none() {
                let state = if setting { self.detail(&d) } else { idle("Works") };
                out.push((d.name, state));
            }
        }
        // (With nobody in, everything would read as player 1: all are listed.)
        if setting && !seats.is_set(ctx) {
            out.clear();
            if seats.desk_on() {
                out.push(("Mouse and keyboard".into(), "One player has both".into()));
            }
            out.extend(seats.connected().into_iter().map(|d| {
                let detail = self.detail(&d);
                (d.name, detail)
            }));
        }
        let title = if setting { "Not in yet" } else { "Not playing" };
        (title.into(), out)
    }

    fn screen<I: Copy + PartialEq>(&self, seats: &Players<I>, view: &PlayersView<I>) -> Screen {
        let at = &view.ctx;
        let state = self.state(seats, at);
        let cards = match state {
            State::JustYou => vec![self.just_you(seats)],
            _ => (0..self.n).map(|i| self.card(i, seats, view)).collect(),
        };
        let (strip_title, strip) = match state {
            State::JustYou => Default::default(),
            _ => self.strip(seats, at),
        };
        let keep = (state == State::Set).then(|| {
            let kinds = kind_name(at.kind);
            let on = match seats.kept_as(at) {
                None => 0,
                Some(Scope::Kind) => 1,
                Some(Scope::Every) => 2,
            };
            Row::stepper(KEEP, "Keep this setup", &["Not kept", kinds, "Every game"], on)
        });
        let second = match state {
            State::JustYou => None,
            State::Setting => Some("Start again".to_string()),
            State::Set => Some("Set again".to_string()),
        };
        let page = SeatsPage {
            who: self.game.title.to_string(),
            lead: self.lead(seats, at),
            joins: state == State::Setting,
            seats: cards,
            strip_title,
            strip,
            status: self.status(seats, at),
            keep,
            second,
            button: self.button(seats, at),
        };
        let over = self.moving.map(|from| {
            let items = self.others(from).into_iter().map(|i| {
                let there = match seats.describe(i, at) {
                    Some(_) => format!("swap with player {}", i + 1),
                    None => "empty".to_string(),
                };
                ListItem::choice(self.place(i, view.stacked), &there, false)
            });
            Over::List(List { title: "Move to".into(), items: items.collect(), ..List::default() })
        });
        Screen { layout: Layout::Seats(Box::new(page)), over }
    }

    fn move_to<I: Copy + PartialEq>(&mut self, from: usize, to: usize, seats: &mut Players<I>, ctx: &Ctx<I>) {
        if seats.describe(from, ctx).is_some() && seats.swap(from, to, ctx) {
            self.kit.focus(&row_id(to, "move"));
        }
    }

    /// Space or a click: the mouse and keyboard take a place.
    fn desk_joins<I: Copy + PartialEq>(&mut self, press: u32, seats: &mut Players<I>, ctx: &Ctx<I>) {
        if self.desk_waits(seats, ctx) && seats.join(Who::Desk, press, ctx, Instant::now()).is_some() {
            self.kit.focus(kit_seats::GO);
        }
    }

    fn apply<I: Copy + PartialEq>(&mut self, event: Event, seats: &mut Players<I>, ctx: &Ctx<I>) -> Option<Outcome> {
        // What leaves the focus without its row hands it to the button.
        let mut done = false;
        match event {
            Event::Activate(id) => match (id.as_str(), row_of_seat(&id)) {
                (SET, _) => {
                    seats.start_setting();
                    done = true;
                }
                (kit_seats::PAGE, _) => self.desk_joins(presses::CLICK, seats, ctx),
                (_, Some((i, "buttons"))) => {
                    let who = match seats.is_set(ctx) {
                        true => seats.device_of(i, ctx),
                        false => Some(self.in_charge(seats).1),
                    };
                    // (A device that is gone: a gamepad's tab.)
                    return Some(Outcome::Buttons(who.map_or(DeviceTab::Pad, |w| self.device_tab(w, seats))));
                }
                (_, Some((i, "move"))) if self.n == 2 => self.move_to(i, 1 - i, seats, ctx),
                (_, Some((i, "move"))) => self.moving = Some(i),
                (_, Some((i, "leave"))) => {
                    seats.take_out(i, ctx);
                    done = true;
                }
                _ => {}
            },
            Event::Set(id, Value::Index(k)) if id == KEEP => {
                let to = match k {
                    0 => None,
                    1 => Some(Scope::Kind),
                    _ => Some(Scope::Every),
                };
                seats.keep(to, ctx);
            }
            Event::Set(id, Value::Index(k)) if id == RUMBLE => match k.checked_sub(1) {
                None => seats.clear_rumble(),
                Some(k) => {
                    if let Some(d) = seats.connected().get(k) {
                        seats.choose_rumble(d.id);
                    }
                }
            },
            Event::Choose(k) => {
                if let Some(from) = self.moving.take() {
                    if let Some(&to) = self.others(from).get(k) {
                        self.move_to(from, to, seats, ctx);
                    }
                }
            }
            Event::Close => self.moving = None,
            Event::Button(1) => {
                // Start again, or Set again: the same.
                seats.start_setting();
                done = true;
            }
            Event::Button(_) if seats.setting() => {
                seats.end_setting();
                // (Done: what is set again from here goes back to it.)
                self.opened_setting = false;
                done = true;
            }
            Event::Button(_) => return Some(Outcome::Go(self.goes.clone())),
            Event::Back => {
                if seats.cancel_setting() && !self.opened_setting {
                    done = true;
                } else {
                    return Some(Outcome::Back);
                }
            }
            _ => {}
        }
        if done {
            self.kit.focus(kit_seats::GO);
        }
        None
    }

    /// Draw the page over everything and act on the input: `navs` are the pad's,
    /// the keyboard's are read from `ctx`, and taken: what is under the page
    /// gets none. The outcome, once it has one.
    pub fn ui<I: Copy + PartialEq>(
        &mut self,
        ctx: &egui::Context,
        navs: &[Nav],
        seats: &mut Players<I>,
        view: &PlayersView<I>,
    ) -> Option<Outcome> {
        let at = &view.ctx;
        // Space joins while the mouse and keyboard have no place; after that
        // it presses what is focused.
        let space = self.moving.is_none()
            && self.desk_waits(seats, at)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
        // The lamps: a keyboard key lights the keyboard's.
        let typed = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })));
        if typed || space {
            seats.press(Who::Desk, Instant::now());
        }
        if space {
            self.desk_joins(presses::SPACE, seats, at);
        }
        let screen = self.screen(seats, view);
        // (The shoulders join, and X and Y are other pages': none moves here.)
        let taken = [Nav::PrevGroup, Nav::NextGroup, Nav::Saves, Nav::Continue];
        let pad: Vec<(Nav, bool)> = navs.iter().filter(|n| !taken.contains(n)).map(|&n| (n, false)).collect();
        if pad.is_empty() && navs.iter().any(|n| taken.contains(n)) {
            self.kit.set_source(Source::Pad);
        }
        let events = self.kit.show(ctx, &screen, &Input { pad: &pad, ..Input::default() }).events;
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. })));
        if (0..self.n).any(|i| seats.lit(i, at)) || seats.last_used().is_some_and(|w| seats.used_lately(w)) {
            ctx.request_repaint_after(players::LAMP);
        }
        for event in events {
            if let Some(out) = self.apply(event, seats, at) {
                seats.end_setting();
                return Some(out);
            }
        }
        None
    }
}

/// The pad whose caps the sample `name` is drawn with, if not the usual.
#[cfg(test)]
pub fn sample_pad(name: &str) -> Option<PadStyle> {
    name.contains("-ps-").then_some(PadStyle::SideBySide)
}

/// The page for the gallery, as it says it itself, in each of its states:
/// made-up devices, long names, and two of one model.
#[cfg(test)]
pub fn samples() -> Vec<(&'static str, Screen)> {
    use crate::players::PadKey;
    const LONG: &str = "8BitDo Ultimate 2C Wireless Controller for Windows and Android";
    const XBOX: &str = "Xbox Wireless Controller";
    const DS: &str = "DualShock 4";
    let pads: [(&str, &str, &str, bool); 5] = [
        (DS, "030000004c050000cc09000000000000", "Wireless · 62%", false),
        (XBOX, "030000005e040000130b000000000000", "Wired", false),
        (XBOX, "030000005e040000130b000000000000", "Wireless · 80%", false),
        (LONG, "03000000c82d00000a31000000000000", "Wireless · charged", false),
        ("Sample wheel", "03000000999900000100000000000000", "Gamepad", true),
    ];
    // (The name, the game, machines linked (0: one cabinet), and what is done:
    // "s" start setting, a digit that pad joins, "k" the mouse and keyboard,
    // "d" done, "K" keep for the kind, "u" unplug pad 0, "m" ask where to move.)
    let states: [(&str, &str, usize, &str); 18] = [
        ("players-1-just-you", "daytona", 0, ""),
        ("players-1-setting", "daytona", 0, "s"),
        ("players-1-set", "daytona", 0, "s4dK"),
        ("players-2-just-you", "vcop2", 0, ""),
        ("players-2-just-you-long", "vcop2", 0, "3"),
        ("players-2-setting", "vcop2", 0, "s"),
        ("players-2-setting-one", "vcop2", 0, "s3"),
        ("players-2-setting-full", "vf2", 0, "s12"),
        ("players-2-kept", "vcop2", 0, "sk0dK"),
        ("players-2-set-twins", "vf2", 0, "s12d"),
        ("players-2-set-one", "vcop2", 0, "s3d"),
        ("players-2-set-gone", "vf2", 0, "s01du"),
        ("players-3-set", "daytona", 3, "s031d"),
        ("players-4-setting", "daytona", 4, "s30"),
        ("players-4-set", "daytona", 4, "s4312dK"),
        ("players-move", "daytona", 4, "s4312dm"),
        // (With the PlayStation's caps.)
        ("players-ps-setting-one", "vcop2", 0, "s0"),
        ("players-ps-set", "vf2", 0, "s01d"),
    ];
    let build = |(name, game, machines, does): (&'static str, &str, usize, &str)| {
        let game = romset::catalogue::find(game).unwrap();
        let n = if machines > 0 { machines } else { crate::cabinet::cabinet_players(game.controls()) };
        let goes = match machines {
            0 => Goes::Play(game.id.into()),
            m => Goes::Link(game.id.into(), m),
        };
        let mut s = PlayersScreen::new(game, n, machines > 0, goes, true);
        let ctx = Ctx { kind: game.cabinet, players: n, rigs: &[], claimed: &[], applies: true };
        let mut seats = Players::<u32>::default();
        for (id, (model, uuid, detail, named)) in pads.iter().enumerate() {
            // (The wheel only where a game is driven.)
            if !*named || game.cabinet == Cabinet::Driving {
                let key = PadKey { name: model.to_string(), uuid: uuid.to_string(), serial: None, place: None };
                seats.sight(id as u32, key, detail.to_string(), *named);
            }
        }
        for (step, what) in does.chars().enumerate() {
            let now = Instant::now() + std::time::Duration::from_secs(step as u64);
            match what {
                's' => seats.start_setting(),
                'k' => {
                    seats.join(Who::Desk, presses::SPACE, &ctx, now);
                }
                'd' => seats.end_setting(),
                'K' => seats.keep(Some(Scope::Kind), &ctx),
                'u' => seats.unplug(0),
                'm' => s.moving = Some(0),
                digit => {
                    let id = digit.to_digit(10).unwrap();
                    if seats.setting() {
                        seats.join(Who::Pad(id), presses::SHOULDERS, &ctx, now);
                    }
                    seats.press(Who::Pad(id), now);
                }
            }
        }
        let bindings = Bindings::defaults(game.controls());
        let view = PlayersView { ctx, bindings: Some(&bindings), stacked: false };
        let before = controls::pad_in_use();
        if let Some(style) = sample_pad(name) {
            controls::set_pad_in_use(style);
        }
        let screen = s.screen(&seats, &view);
        controls::set_pad_in_use(before);
        (name, screen)
    };
    states.into_iter().map(build).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::PadKey;
    use std::time::Duration;

    /// The page as the player runs it: egui frames, pad presses, the
    /// keyboard and the pointer.
    struct Rig {
        s: PlayersScreen,
        seats: Players<u32>,
        ctx: egui::Context,
        size: egui::Vec2,
        frames: u32,
        now: Instant,
        bindings: Bindings,
    }

    impl Rig {
        fn new(game: &str, machines: usize) -> Rig {
            Rig::at(game, machines, vec2(1280.0, 720.0))
        }

        fn at(game: &str, machines: usize, size: egui::Vec2) -> Rig {
            let game = romset::catalogue::find(game).unwrap();
            let n = if machines > 0 { machines } else { crate::library::offers(&game).players };
            let goes = match machines {
                0 => Goes::Play(game.id.into()),
                m => Goes::Link(game.id.into(), m),
            };
            let s = PlayersScreen::new(game, n, machines > 0, goes, true);
            let ctx = crate::kit::gallery::context(size);
            let bindings = Bindings::defaults(game.controls());
            let mut r = Rig { s, seats: Players::default(), ctx, size, frames: 0, now: Instant::now(), bindings };
            r.settle();
            r
        }

        fn game(&self) -> Ctx<'static, u32> {
            Ctx { kind: self.s.game.cabinet, players: self.s.n, rigs: &[], claimed: &[], applies: true }
        }

        fn frame(&mut self, navs: &[Nav], events: Vec<egui::Event>) -> Option<Outcome> {
            self.frames += 1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(f64::from(self.frames) * 0.1),
                events,
                ..Default::default()
            };
            let game = self.game();
            let view = PlayersView { ctx: game, bindings: Some(&self.bindings), stacked: false };
            let (s, seats) = (&mut self.s, &mut self.seats);
            let mut out = None;
            let mut full = self.ctx.run_ui(input, |ui| out = s.ui(ui.ctx(), navs, seats, &view));
            full.textures_delta.clear();
            out
        }

        fn settle(&mut self) {
            self.frame(&[], Vec::new());
            self.frame(&[], Vec::new());
        }

        fn press(&mut self, nav: Nav) -> Option<Outcome> {
            let out = self.frame(&[nav], Vec::new());
            out.or_else(|| self.frame(&[], Vec::new()))
        }

        fn key(&mut self, key: egui::Key) -> Option<Outcome> {
            let event = |pressed| egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            let out = self.frame(&[], vec![event(true)]);
            out.or_else(|| self.frame(&[], vec![event(false)]))
        }

        fn click(&mut self, pos: Pos2) {
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            self.frame(&[], vec![egui::Event::PointerMoved(pos), button(true)]);
            self.frame(&[], vec![button(false)]);
            self.settle();
        }

        /// A on the row or button `id`.
        fn act(&mut self, id: &str) -> Option<Outcome> {
            self.s.kit.focus(id);
            self.settle();
            self.press(Nav::Accept)
        }

        fn pad(&mut self, id: u32, name: &str) {
            let key = PadKey { name: name.into(), uuid: name.into(), serial: None, place: None };
            self.seats.sight(id, key, "Wired".into(), false);
            self.settle();
        }

        /// Controller `id` holds both shoulders.
        fn hold(&mut self, id: u32) -> Option<usize> {
            self.now += Duration::from_secs(1);
            let game = self.game();
            let done = self.s.pad_press(id, presses::SHOULDERS, &mut self.seats, &game, self.now);
            self.settle();
            done
        }

        /// The player each of these devices is set as.
        fn seated(&self, who: &[Who<u32>]) -> Vec<Option<usize>> {
            who.iter().map(|&w| self.seats.seat(w, &self.game())).collect()
        }

        fn state(&self) -> State {
            self.s.state(&self.seats, &self.game())
        }

        fn says(&self, part: &str) -> bool {
            self.s.kit.painted_part(part)
        }
    }

    const P1: Who<u32> = Who::Pad(1);
    const P2: Who<u32> = Who::Pad(2);

    /// Every card with a device has Buttons, first; it asks for that
    /// device's Controls tab, and a wheel's row says the tab's name.
    #[test]
    fn a_cards_buttons_row_asks_for_its_devices_tab() {
        let mut r = Rig::new("vcop2", 0);
        r.pad(1, "Pad one");
        assert!(matches!(r.act("seat0-buttons"), Some(Outcome::Buttons(DeviceTab::Pad))));
        assert!(r.says("Buttons"));
        r.act(SET);
        assert!(!r.says("Buttons"), "not while setting");
        r.hold(1);
        r.key(egui::Key::Space);
        r.press(Nav::Accept);
        assert!(matches!(r.act("seat0-buttons"), Some(Outcome::Buttons(DeviceTab::Pad))));
        assert!(matches!(r.act("seat1-buttons"), Some(Outcome::Buttons(DeviceTab::Keys))));
        let mut r = Rig::new("daytona", 0);
        let key = PadKey { name: "Sample wheel".into(), uuid: "w".into(), serial: None, place: Some(9) };
        r.seats.sight(9, key, "Wheel".into(), true);
        r.settle();
        assert!(r.says("Wheel and pedals"));
        assert!(matches!(r.act("seat0-buttons"), Some(Outcome::Buttons(DeviceTab::Devices))));
    }

    #[test]
    fn just_you_sets_who_plays_and_nothing_joins_before_that() {
        let mut r = Rig::new("vcop2", 0);
        r.pad(1, "Pad one");
        r.pad(2, "Pad two");
        assert!(r.says("Just you") && r.says("ALSO PLAYER 1"));
        assert_eq!(r.hold(1), None, "nobody to join yet");
        assert!(r.state() == State::JustYou);
        // One press plays; Back goes back.
        assert!(matches!(r.press(Nav::Accept), Some(Outcome::Go(Goes::Play(_)))));
        assert!(matches!(r.press(Nav::Back), Some(Outcome::Back)));
        assert!(r.act(SET).is_none());
        assert!(r.state() == State::Setting && r.says("Press in the order"));
        assert_eq!(r.hold(2), Some(0));
        assert_eq!(r.hold(1), Some(1));
        assert_eq!(r.seated(&[P1, P2]), [Some(1), Some(0)]);
        assert!(r.says("Everyone is in."));
    }

    /// A Model 3 set's page is the same page: two places for a set of two
    /// players, as a Model 2 game's.
    #[test]
    fn a_model_3_set_has_the_same_page() {
        let r = Rig::new("vf3a", 0);
        assert_eq!((r.s.n, r.s.game.system), (2, romset::catalogue::System::Model3));
    }

    /// Back leaves only from the setting the page was opened in.
    #[test]
    fn back_from_set_again_returns_to_the_setup() {
        let mut r = Rig::new("vcop2", 0);
        r.pad(1, "Pad one");
        // As Play together opens it.
        r.seats.start_setting();
        r.s.opened_setting = true;
        r.settle();
        assert_eq!(r.hold(1), Some(0));
        assert!(r.act(kit_seats::GO).is_none(), "Done");
        r.act(kit_seats::SECOND);
        assert!(r.state() == State::Setting);
        assert!(r.press(Nav::Back).is_none(), "the page stays");
        assert_eq!(r.seated(&[P1]), [Some(0)]);
    }

    #[test]
    fn done_shows_the_set_players_and_keep_keeps_them() {
        let mut r = Rig::new("vcop2", 0);
        r.pad(1, "Pad one");
        r.pad(2, "Pad two");
        r.act(SET);
        r.hold(1);
        assert!(r.says("1 of 2 in. Done now leaves player 1 playing alone."));
        assert!(r.press(Nav::Accept).is_none(), "Done ends setting and stays");
        assert!(r.state() == State::Set && r.says("Nothing else can take over") && r.says("until reModel closes"));
        assert!(r.says("Works the menus, not the game"), "the other pad");
        assert!(!r.says("Every device"));
        let game = r.game();
        r.s.kit.focus(KEEP);
        r.settle();
        r.press(Nav::Right);
        assert_eq!(r.seats.kept_as(&game), Some(Scope::Kind));
        assert!(r.says("kept for light gun games"));
        r.press(Nav::Right);
        assert_eq!(r.seats.kept_as(&game), Some(Scope::Every));
        r.press(Nav::Left);
        r.press(Nav::Left);
        assert_eq!(r.seats.kept_as(&game), None);
        assert_eq!(r.seated(&[P1]), [Some(0)], "not kept, still set");
        // From the choice, down is the button, which now plays.
        r.press(Nav::Down);
        assert!(matches!(r.press(Nav::Accept), Some(Outcome::Go(_))));
    }

    #[test]
    fn swap_move_and_take_out() {
        let mut r = Rig::new("vcop2", 0);
        r.pad(1, "Pad one");
        r.pad(2, "Pad two");
        r.act(SET);
        r.hold(1);
        r.hold(2);
        r.press(Nav::Accept);
        r.act("seat0-move");
        assert_eq!(r.seated(&[P1, P2]), [Some(1), Some(0)]);
        r.act("seat0-leave");
        assert_eq!(r.seated(&[P1, P2]), [Some(1), None]);
        r.act("seat1-move");
        assert_eq!(r.seated(&[P1, P2]), [Some(0), None], "moved to the free place");
        // Taking the last player out is just you.
        r.act("seat0-leave");
        assert!(r.state() == State::JustYou);
    }

    #[test]
    fn four_move_by_asking_where() {
        let mut r = Rig::new("daytona", 4);
        r.pad(1, "Pad one");
        r.pad(2, "Pad two");
        r.act(SET);
        r.hold(1);
        r.hold(2);
        r.press(Nav::Accept);
        assert!(r.says("Four cars on this screen"));
        r.act("seat0-move");
        assert_eq!(r.s.moving, Some(0));
        assert!(r.press(Nav::Back).is_none());
        assert_eq!(r.s.moving, None);
        r.act("seat0-move");
        r.press(Nav::Down);
        r.press(Nav::Accept);
        assert_eq!(r.seated(&[P1, P2]), [Some(2), Some(1)]);
    }

    #[test]
    fn start_again_and_set_again_empty_the_places() {
        let mut r = Rig::new("vf2", 0);
        r.pad(1, "Pad one");
        r.act(SET);
        r.hold(1);
        r.act(crate::kit::seats::SECOND);
        assert!(r.state() == State::Setting && r.says("Nobody in yet"));
        r.hold(1);
        r.act(crate::kit::seats::GO);
        r.act(crate::kit::seats::SECOND);
        assert!(r.state() == State::Setting && r.says("Nobody in yet"));
        r.act(crate::kit::seats::GO);
        assert!(r.state() == State::JustYou, "Done with nobody in");
    }

    #[test]
    fn backing_out_with_nobody_in_changes_nothing() {
        let mut r = Rig::new("vf2", 0);
        r.pad(1, "Pad one");
        r.act(SET);
        r.hold(1);
        r.press(Nav::Accept);
        r.s.kit.focus(KEEP);
        r.settle();
        r.press(Nav::Right);
        let before = r.seats.to_text();
        r.act(crate::kit::seats::SECOND);
        assert!(r.press(Nav::Back).is_none(), "out of setting, not of the page");
        assert!(r.state() == State::Set && r.seats.to_text() == before);
        assert_eq!(r.seats.kept_as(&r.game()), Some(Scope::Kind));
        // With somebody in halfway, it is as before all the same.
        r.act(crate::kit::seats::SECOND);
        r.hold(1);
        assert!(r.press(Nav::Back).is_none());
        assert!(!r.seats.setting() && r.seats.to_text() == before);
    }

    #[test]
    fn space_and_a_click_give_the_mouse_and_keyboard_a_place() {
        for click in [false, true] {
            let mut r = Rig::new("vcop2", 0);
            r.act(SET);
            if click {
                // Beside the cards.
                r.click(egui::pos2(8.0, 400.0));
            } else {
                r.key(egui::Key::Space);
            }
            assert_eq!(r.seated(&[Who::Desk]), [Some(0)], "click: {click}");
            r.key(egui::Key::Escape);
        }
        // Just you: neither joins anybody.
        let mut r = Rig::new("vcop2", 0);
        r.click(egui::pos2(8.0, 400.0));
        assert!(r.state() == State::JustYou);
    }

    #[test]
    fn a_one_player_game_keeps_the_rumble_where_it_is_told() {
        let mut r = Rig::new("daytona", 0);
        r.pad(1, "Pad one");
        r.pad(2, "Pad two");
        r.s.kit.focus(RUMBLE);
        r.settle();
        r.press(Nav::Right);
        r.press(Nav::Right);
        assert_eq!(r.seats.rumble_pad(), Some(2));
        assert!(r.state() == State::JustYou, "nobody is set by it");
        r.press(Nav::Left);
        r.press(Nav::Left);
        assert!(!r.seats.rumble_chosen());
    }

    #[test]
    fn a_missing_device_is_said_and_nothing_false_is_claimed() {
        let mut r = Rig::new("vf2", 0);
        r.pad(1, "Pad one");
        r.pad(2, "Pad two");
        r.act(SET);
        r.hold(1);
        r.hold(2);
        r.press(Nav::Accept);
        r.seats.unplug(2);
        r.settle();
        assert!(r.says("Player 2's device is not connected.") && !r.says("Nothing else can take over"));
        r.seats.unplug(1);
        r.settle();
        assert!(r.says("None of their devices is connected") && !r.says("Nothing else can take over"));
        // A kept setup put aside is not forgotten, and says so.
        let mut r = Rig::new("vf2", 0);
        r.pad(1, "Pad one");
        r.act(SET);
        r.hold(1);
        r.press(Nav::Accept);
        r.s.kit.focus(KEEP);
        r.settle();
        r.press(Nav::Right);
        r.act(crate::kit::seats::SECOND);
        r.act(crate::kit::seats::GO);
        assert!(r.says("The kept setup is not in use just now."));
    }

    /// The page's set states, a second pad in no card in most of them.
    fn set_states() -> Vec<(&'static str, Rig)> {
        let set = |game: &str, joins: &[u32]| {
            let mut r = Rig::new(game, 0);
            r.pad(1, "Pad one");
            r.pad(2, "Pad two");
            r.pad(3, "Pad three");
            r.act(SET);
            for &id in joins {
                r.hold(id);
            }
            r.press(Nav::Accept);
            r
        };
        let mut gone = set("vf2", &[1, 2]);
        gone.seats.unplug(1);
        gone.seats.unplug(2);
        gone.settle();
        vec![
            ("two", set("vcop2", &[1, 2])),
            ("one of two", set("vf2", &[1])),
            ("one player game", set("daytona", &[1])),
            ("gone", gone),
        ]
    }

    /// What a press of a pad that plays nobody does before it moves the page.
    fn passes(r: &mut Rig, button: gilrs::Button) -> bool {
        use crate::players::wiring::{gun_fire, on_screen, PadEv};
        use crate::players::Shoulders;
        let game = r.game();
        let gun = (game.kind == Cabinet::Gun).then(|| gun_fire(&r.bindings, button, |_| true, |_| false)).flatten();
        let mut held = Shoulders::default();
        let ev = PadEv::Down(button);
        on_screen(&mut r.s, &mut held, &mut r.seats, 3, ev, false, gun, &game, r.now) == (false, None)
    }

    #[test]
    fn set_again_then_done_is_just_you_from_every_set_state_with_any_device() {
        use gilrs::Button;
        for by in ["pad", "keyboard", "mouse"] {
            for (what, mut r) in set_states() {
                let what = format!("{what}, by {by}");
                assert!(r.state() == State::Set, "{what}");
                match by {
                    // A pad in no card: left to Set again, A, A.
                    "pad" => {
                        assert!(passes(&mut r, Button::DPadLeft) && passes(&mut r, Button::South), "{what}");
                        r.press(Nav::Left);
                        r.press(Nav::Accept);
                        assert!(r.state() == State::Setting && r.says("Done now is just you."), "{what}");
                        r.press(Nav::Accept);
                    }
                    "keyboard" => {
                        r.key(egui::Key::ArrowLeft);
                        r.key(egui::Key::Enter);
                        assert!(r.state() == State::Setting, "{what}");
                        r.key(egui::Key::Enter);
                    }
                    _ => {
                        for button in ["Set again", "Done"] {
                            let at = r.s.kit.text_at(button).expect(button).center();
                            r.click(at);
                        }
                    }
                }
                assert!(r.state() == State::JustYou, "{what}");
                assert_eq!(r.seated(&[P1, P2, Who::Desk]), [None, None, None], "{what}");
            }
        }
    }

    #[test]
    fn what_each_card_and_line_says() {
        let mut r = Rig::new("daytona", 0);
        // The mouse and keyboard in charge, as a pad is.
        assert!(r.says("In charge: you touched it last"));
        let mut r2 = Rig::new("vf2", 0);
        r2.pad(1, "Pad one");
        r2.pad(2, "Pad two");
        r2.act(SET);
        r2.hold(1);
        r2.press(Nav::Accept);
        r2.seats.unplug(1);
        r2.settle();
        assert!(r2.says("Not connected") && !r2.says("Press a button to find it"));
        // A wheel is called one.
        let key = PadKey { name: "Sample wheel".into(), uuid: "w".into(), serial: None, place: None };
        r.seats.sight(5, key, "Gamepad".into(), true);
        r.settle();
        r.act(SET);
        assert!(r.says("Wheel") && !r.says("Gamepad"));
        let mut r = Rig::new("daytona", 4);
        r.pad(1, "Pad one");
        r.pad(2, "Pad two");
        r.act(SET);
        r.hold(1);
        r.hold(2);
        assert!(r.says("2 of 4 in. Cars with no player stay on the grid."));
    }

    /// No page says "seat", and no card's row lies under its words.
    #[test]
    fn rows_stand_clear_of_the_words_at_every_size() {
        let sizes = [(1024, 768), (1280, 720), (1280, 960), (1920, 1080), (3440, 1440), (900, 1600), (854, 480)];
        for look in [crate::look::Look::Default, crate::look::Look::ThreeInks] {
            for (w, h) in sizes {
                // (A list over the page lies over its rows.)
                for (name, screen) in samples().into_iter().filter(|s| s.1.over.is_none()) {
                    let what = format!("{name} at {w}x{h}, {look:?}");
                    let (kit, page) = drawn(&screen, vec2(w as f32, h as f32), look);
                    assert!(!kit.painted_part("seat") && !kit.painted_part("Seat"), "{what}");
                    for row in page.seats.iter().flat_map(|c| &c.rows) {
                        assert_eq!(kit.over_row(&row.id), Vec::<String>::new(), "{what}: {}", row.id);
                    }
                }
            }
        }
        crate::look::apply(crate::look::Look::Default);
    }

    fn drawn(screen: &Screen, size: egui::Vec2, look: crate::look::Look) -> (Kit, SeatsPage) {
        // (The drawing thread's own.)
        crate::look::apply(look);
        let ctx = crate::kit::gallery::context(size);
        let mut kit = Kit::on_top();
        for t in 1..4 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(f64::from(t) * 0.1),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                kit.show(ui.ctx(), screen, &Input::default());
            });
            full.textures_delta.clear();
        }
        let Layout::Seats(page) = &screen.layout else { unreachable!() };
        (kit, (**page).clone())
    }

    #[test]
    fn a_gun_games_waiting_card_says_how_a_gun_joins() {
        let mut r = Rig::new("vcop2", 0);
        r.act(SET);
        assert!(r.says("hold Start"));
    }

    /// Every state at every shape: nothing cut, every row in the window and
    /// clear of the others, the foot clear of the cards.
    #[test]
    fn it_holds_at_every_size() {
        let sizes = [(1024, 768), (1280, 720), (1280, 960), (1920, 1080), (3440, 1440), (900, 1600), (854, 480)];
        for (w, h) in sizes {
            for (name, screen) in samples() {
                let size = vec2(w as f32, h as f32);
                let ctx = crate::kit::gallery::context(size);
                let mut kit = Kit::on_top();
                for t in 1..4 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        time: Some(f64::from(t) * 0.1),
                        ..Default::default()
                    };
                    let mut full = ctx.run_ui(input, |ui| {
                        kit.show(ui.ctx(), &screen, &Input::default());
                    });
                    full.textures_delta.clear();
                }
                let what = format!("{name} at {w}x{h}");
                assert_eq!(kit.cut_short(), Vec::<String>::new(), "{what}");
                let all = Rect::from_min_size(Pos2::ZERO, size);
                let Layout::Seats(page) = &screen.layout else { unreachable!() };
                let ids = page.seats.iter().flat_map(|c| &c.rows).chain(&page.keep).map(|r| r.id.as_str());
                let rows: Vec<(&str, Rect)> = ids.filter_map(|id| kit.row_rect(id).map(|r| (id, r))).collect();
                for (i, (id, a)) in rows.iter().enumerate() {
                    assert!(all.contains_rect(*a), "{what}: {id} {a:?}");
                    let over = rows[..i].iter().find(|b| a.shrink(1.0).intersects(b.1));
                    assert!(over.is_none(), "{what}: {id} over {:?}", over.map(|b| b.0));
                }
            }
        }
    }
}
