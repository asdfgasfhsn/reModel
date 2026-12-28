//! The launcher's network link play panel (docs/play.md, "Network link
//! play"): the host's lobby (this machine's address and port, the players
//! who have joined, Start) and the joiner's (an address to type, or a host
//! found on the network), then the wait for the start. Everything polled
//! from the launcher's draw; when the session is agreed the page hands it
//! over as `Action::PlayNet`.

use crate::focus::Focus;
use crate::kit::spec::{Entry, Row, SidePanel};
use crate::kit::{Event, Input, Kit, Layout, Screen, Source, Value};
use crate::launcher::{Action, Nav};
use crate::menu;
use crate::theme::{self, Chip};
use egui::vec2;
use linknet::{Browser, Config, Discovery, Found, Host, HostStatus, Join, JoinStatus};
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::Duration;

/// The most hosts the join list shows: more would run past the foot.
const MOST_LISTED: usize = 8;

pub enum NetState {
    /// Waiting for players; `starting` once Start is pressed.
    Host { host: Box<Host>, lan: String, starting: bool },
    /// Choosing a host to join: an address typed, or one found.
    Pick {
        discovery: Option<Discovery>,
        /// The mDNS browse (none where multicast is not available: the broadcast carries on alone).
        browser: Option<Browser>,
        addr: String,
        /// The hosts found, merged and with the reason each cannot be joined, if it cannot.
        list: Vec<(Found, Option<String>)>,
        /// The games whose ROMs this player has.
        have: Vec<String>,
    },
    /// Joining a host.
    Join { join: Box<Join>, status: String, names: Vec<String> },
    /// Something went wrong; only Back is left.
    Failed(String),
}

pub struct NetPage {
    pub game: &'static romset::Game,
    pub focus: Focus,
    pub cfg: Config,
    pub state: NetState,
    /// Hosts: start by itself when this many have joined (`--net-players`; 0: Start does).
    pub auto: usize,
    /// A message under the heading (a refusal, a mistake in the address).
    pub note: Option<String>,
    /// The host's session starts on the game's own FREE PLAY setting (`free_play` setting):
    /// carried in the settings the master sends, so every machine runs it.
    pub free_play: bool,
    /// The host's input delay D (`net_delay` setting): 0 Automatic (follows the network), else fixed.
    pub net_delay: u8,
    /// Draws the lobby, on the kit's side panel.
    pub kit: Kit,
    /// The pad was used last: its buttons are the ones named.
    pub pad_used: bool,
    /// This frame's presses came from the keyboard.
    pub from_keys: bool,
}

/// The kit for the lobby, on Start.
fn lobby_kit() -> Kit {
    let mut kit = Kit::default();
    kit.focus("start");
    kit
}

/// The lobby: how to get in, who is in (the host's own name is changed here), Start.
fn lobby(
    game: &str,
    names: &[String],
    trips: &[Option<f32>],
    (address, port): (&str, u16),
    max: usize,
    starting: bool,
    note: Option<&str>,
) -> Screen {
    let own = names.first().map_or("", String::as_str);
    let mut lead = format!(
        "Waiting for players. They choose Join a network game and pick {own}'s game, or type this address.\n\n\
         If they can't join, allow UDP port {port} in your firewall."
    );
    if let Some(note) = note {
        lead = format!("{note}\n\n{lead}");
    }
    let how = vec![Entry::Row(Row::info("address", "Address", address))];
    // (The names are agreed once it starts.)
    let you = match starting {
        true => Row::info("name", "Your name", own),
        false => Row::text("name", "Your name", own).keyboard(linknet::MAX_NAME),
    };
    let mut players = vec![Entry::Row(you)];
    players.extend(names.iter().enumerate().skip(1).map(|(i, name)| {
        let trip = trips.get(i - 1).copied().flatten().map_or(String::new(), |r| format!("{r:.0} ms"));
        Entry::Row(Row::info(&format!("player{i}"), name, &trip))
    }));
    let count = format!("{} of {max}", names.len());
    let start = match starting {
        true => Row::info("starting", "Starting...", ""),
        false => Row::action("start", "Start the game", &count, false),
    };
    let panel = SidePanel {
        game: game.to_string(),
        heading: "Host a network game".into(),
        lead,
        blocks: vec![how, players, vec![Entry::Row(start)]],
        ..SidePanel::default()
    };
    Screen { layout: Layout::Side(panel), over: None }
}

fn play_of(game: &romset::Game) -> &'static romset::LinkPlay {
    crate::link::play_for(game.id).expect("a game that links")
}

/// A game's title for a list row (its set name if reModel does not know it).
fn game_title(set: &str) -> String {
    romset::games::find(set).map_or_else(|_| set.to_string(), |g| g.title.to_string())
}

/// The master's settings the others start from: the host's own settings file for the store the
/// game keeps them in (EEPROM, I/O board record or backup SRAM), with free play set as asked. A
/// file that is not this game's record is left out, with a line saying so.
fn base_for(play: &romset::LinkPlay, game: &romset::Game, free_play: bool) -> Option<Vec<u8>> {
    let name = match play.settings.store {
        romset::SettingsStore::Eeprom => "eeprom.bin",
        romset::SettingsStore::IoBoard => romset::kept::Kept::IoBoard.file(),
        romset::SettingsStore::BackupRam => romset::kept::Kept::BackupRam.file(),
    };
    let own = std::fs::read(crate::settings::data_dir().join(game.id).join(name)).ok();
    // A game whose settings image runs on into the backup SRAM (`sgt24h`'s coin settings) also takes the host's `sram.bin`.
    let sram = play
        .has_sram_part()
        .then(|| std::fs::read(crate::settings::data_dir().join(game.id).join("sram.bin")).ok())
        .flatten();
    let (base, why) = play.host_base(own.as_deref(), sram.as_deref(), free_play);
    if let Some(why) = why {
        println!("net link play: {} ({name}): {why}; the session starts from the game's default settings", game.id);
    }
    base
}

/// An address as typed: `host:port`, or just `host` (the default port).
fn parse_addr(text: &str) -> Result<SocketAddr, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err("Type the host's address, like 192.168.1.20:47890".into());
    }
    let with_port = if t.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) {
        t.to_string()
    } else {
        format!("{t}:{}", linknet::DEFAULT_PORT)
    };
    with_port
        .to_socket_addrs()
        .map_err(|_| format!("Can't make an address of \"{t}\""))?
        .next()
        .ok_or_else(|| format!("No such address: {t}"))
}

impl NetPage {
    pub fn host(game: &'static romset::Game, cfg: Config, mut host: Host, auto: usize) -> NetPage {
        match host.advertise() {
            Ok(()) => println!("net link play advertising on mDNS ({})", linknet::mdns::SERVICE),
            Err(e) => println!(
                "net link play: mDNS unavailable ({e}); other players find this host by broadcast or its address"
            ),
        }
        let lan = linknet::lan_address().map_or_else(|| "this machine's address".to_string(), |i| i.to_string());
        NetPage {
            game,
            focus: Focus::default(),
            cfg,
            state: NetState::Host { host: Box::new(host), lan, starting: false },
            auto,
            note: None,
            free_play: false,
            net_delay: 0,
            kit: lobby_kit(),
            pad_used: false,
            from_keys: false,
        }
    }

    pub fn pick(game: &'static romset::Game, cfg: Config, addr: String, have: Vec<String>) -> NetPage {
        let discovery = Discovery::broadcast().ok();
        let browser = match Browser::start() {
            Ok(b) => Some(b),
            Err(e) => {
                println!("net link play: mDNS unavailable ({e}); looking for hosts by broadcast only");
                None
            }
        };
        NetPage {
            game,
            focus: Focus::default(),
            cfg,
            state: NetState::Pick { discovery, browser, addr, list: Vec::new(), have },
            auto: 0,
            note: None,
            free_play: false,
            net_delay: 0,
            kit: lobby_kit(),
            pad_used: false,
            from_keys: false,
        }
    }

    /// Join a host at once (`--join`).
    pub fn join(game: &'static romset::Game, cfg: Config, addr: &str) -> NetPage {
        let mut p = NetPage::pick(game, cfg, addr.to_string(), vec![game.id.to_string()]);
        println!(
            "net link play: joining {addr} (asks for up to {} s, in case the host is not up yet)",
            linknet::setup::HELLO_WAIT.as_secs()
        );
        p.connect(addr);
        p
    }

    fn connect(&mut self, text: &str) {
        match parse_addr(text).and_then(|a| Join::connect(self.cfg.clone(), a).map_err(|e| e.to_string())) {
            Ok(join) => {
                self.note = None;
                self.state = NetState::Join { join: Box::new(join), status: "Connecting".into(), names: Vec::new() };
            }
            Err(e) => self.note = Some(e),
        }
    }

    /// The port this page hosted on, for the launcher to know its own game by.
    pub fn hosted(&self) -> Option<u16> {
        match &self.state {
            NetState::Host { host, .. } => Some(host.local_addr().port()),
            _ => None,
        }
    }

    /// The lobby's on-screen keyboard is up: the keys are the name's.
    pub fn keyboard_up(&self, ctx: &egui::Context) -> bool {
        self.kit.keyboard_up(ctx)
    }

    /// Leave the page: tell the others.
    pub fn close(&mut self) {
        match &mut self.state {
            NetState::Host { host, .. } => host.close(),
            NetState::Join { join, .. } => join.leave(),
            _ => {}
        }
    }

    /// Draw the panel and carry the session on. True when the page should go.
    pub fn paint(&mut self, ctx: &egui::Context, navs: &[Nav], show_focus: bool, actions: &mut Vec<Action>) -> bool {
        ctx.request_repaint_after(Duration::from_millis(40));
        self.focus.show = show_focus;
        let rest = self.focus.begin(navs);
        let mut back = rest.iter().any(|n| matches!(n, Nav::Back));
        let play = play_of(self.game);
        let mut do_start = false;
        let mut do_connect: Option<String> = None;
        let mut ready = None;
        let mut fail = None;
        match &mut self.state {
            NetState::Host { host, starting, .. } => {
                match host.poll() {
                    HostStatus::Ready(s, p) => ready = Some((s, p)),
                    HostStatus::Failed(e) => fail = Some(e),
                    _ => {}
                }
                // As the start will have it: the suggestion within Automatic's range.
                if self.net_delay == 0 {
                    host.set_auto_delay(Some((linknet::AUTO_MIN, linknet::AUTO_MAX)));
                }
                // With the round trips measured (so D is picked from them).
                let measured = host.joiners().iter().all(|(_, r)| r.is_some());
                if !*starting && self.auto > 0 && host.players() >= self.auto && measured {
                    do_start = true;
                }
            }
            NetState::Pick { discovery, browser, list, have, .. } => {
                let bc: Vec<Found> = discovery.as_mut().map(|d| d.poll().to_vec()).unwrap_or_default();
                let md: Vec<Found> = browser.as_mut().map(|b| b.poll()).unwrap_or_default();
                let mine =
                    linknet::Mine { game: self.game.id, version: &self.cfg.version, rom_hash: self.cfg.rom_hash };
                let have = |g: &str| have.iter().any(|h| h == g);
                *list = linknet::merge(&[&md, &bc])
                    .into_iter()
                    .map(|f| {
                        let why = linknet::blocker(&f, &mine, &have);
                        (f, why)
                    })
                    .collect();
            }
            NetState::Join { join, status, names } => match join.poll() {
                JoinStatus::Connecting => {
                    let left = linknet::setup::HELLO_WAIT.saturating_sub(join.waited()).as_secs();
                    *status = if join.waited() < Duration::from_secs(2) {
                        format!("Connecting to {}", join.host_addr())
                    } else {
                        format!("Waiting for the host at {}... {left} s left (Back cancels)", join.host_addr())
                    }
                }
                JoinStatus::Lobby { players, names: n } => {
                    *names = n;
                    *status = format!("Joined. {players} players so far; waiting for the host to start")
                }
                JoinStatus::Params(p) => {
                    let node = p.hosts[join.index()].nodes[0] as usize;
                    join.accept(linknet::settings_hash(play, p.base.as_deref(), node, p.nodes(), &[]));
                    *status = "Starting".into();
                }
                JoinStatus::Waiting => *status = "Starting".into(),
                JoinStatus::Ready(s, p) => ready = Some((s, p)),
                JoinStatus::Failed(e) => fail = Some(e),
            },
            NetState::Failed(_) => {}
        }
        if let Some(e) = fail {
            println!("net link play: could not join: {e}");
            self.state = NetState::Failed(e);
        }
        if let Some((session, params)) = ready {
            actions.push(Action::PlayNet { set: self.game.id.to_string(), session, params: Box::new(params) });
            self.focus.end();
            return true;
        }

        let hints = [(Chip::A, "Choose"), (Chip::B, "Back"), (Chip::Key("Esc"), "Close")];
        let heading = match &self.state {
            NetState::Host { .. } => "",
            NetState::Pick { .. } | NetState::Join { .. } | NetState::Failed(_) => "Join a network game",
        };
        let spec = menu::PanelSpec { game: self.game.title, heading, back: true, extra_h: 0.0 };
        if let NetState::Host { host, lan, starting } = &mut self.state {
            let names = host.names();
            let trips: Vec<Option<f32>> = host.joiners().iter().map(|j| j.1).collect();
            let port = host.local_addr().port();
            let screen = lobby(
                self.game.title,
                &names,
                &trips,
                (&format!("{lan}:{port}"), port),
                self.cfg.max_hosts,
                *starting,
                self.note.as_deref(),
            );
            self.kit.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
            let pad: Vec<(Nav, bool)> = navs.iter().map(|&n| (n, false)).collect();
            let input = Input { pad: &pad, from_keys: self.from_keys, ..Input::default() };
            back = false;
            for event in self.kit.show(ctx, &screen, &input).events {
                match event {
                    Event::Back | Event::Close => back = true,
                    Event::Set(id, Value::Text(name)) if id == "name" => {
                        host.set_name(&name);
                        self.cfg.name = host.name().to_string();
                        actions.push(Action::SetPlayerName(self.cfg.name.clone()));
                    }
                    Event::Activate(id) if id == "start" => {
                        if names.len() < 2 {
                            self.note = Some("Wait for another player to join first.".into());
                        } else {
                            do_start = true;
                        }
                    }
                    _ => {}
                }
            }
        }
        let NetPage { focus, state, note, .. } = self;
        let hosting = matches!(state, NetState::Host { .. });
        let mut found_pick: Option<String> = None;
        let mut state_back = false;
        back |= !hosting
            && menu::side_panel(ctx, &spec, &hints, |ui, reg| {
                let s = theme::scale(ui.ctx());
                ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(24.0 * s, 0.0))), |ui| {
                    ui.add_space(12.0 * s);
                    let dim = |t: String| egui::RichText::new(t).size(15.0 * s).color(crate::look::pal().text_2);
                    match state {
                        // (Drawn by the kit, above.)
                        NetState::Host { .. } => {}
                        NetState::Pick { addr, list, .. } => {
                            ui.label(dim("The host's address, shown on its screen:".into()));
                            ui.add_space(6.0 * s);
                            let edit = egui::TextEdit::singleline(addr)
                                .hint_text("192.168.1.20:47890")
                                .desired_width(f32::INFINITY)
                                .font(egui::FontId::new(18.0 * s, egui::FontFamily::Proportional));
                            let r = ui.add(edit);
                            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            ui.add_space(8.0 * s);
                            if focus.menu_row(ui, "Connect", "") || enter {
                                do_connect = Some(addr.clone());
                            }
                            ui.add_space(14.0 * s);
                            ui.label(dim(if list.is_empty() {
                                "Looking for hosts on this network...".to_string()
                            } else if list.len() > MOST_LISTED {
                                // (Any other is joined by its address, above.)
                                format!("Found on this network, {MOST_LISTED} of {}:", list.len())
                            } else {
                                "Found on this network:".to_string()
                            }));
                            for (f, why) in list.iter().take(MOST_LISTED) {
                                let title = format!("{} · {}", f.name, game_title(&f.game));
                                let sub = match why {
                                    Some(w) => format!("Can't join: {w}"),
                                    None => format!("{} of {} players · {}", f.players, f.max, f.addr),
                                };
                                ui.add_enabled_ui(why.is_none(), |ui| {
                                    if focus.menu_row2(ui, f.addr, &title, &sub) {
                                        found_pick = Some(f.addr.to_string());
                                    }
                                });
                            }
                        }
                        NetState::Join { status, names, .. } => {
                            ui.label(dim(status.clone()));
                            if !names.is_empty() {
                                ui.add_space(8.0 * s);
                                for (i, n) in names.iter().enumerate() {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}. {n}{}",
                                            i + 1,
                                            if i == 0 { "  (host)" } else { "" }
                                        ))
                                        .size(15.0 * s)
                                        .color(crate::look::pal().text),
                                    );
                                }
                            }
                        }
                        NetState::Failed(e) => {
                            ui.label(egui::RichText::new(e.clone()).size(16.0 * s).color(crate::look::pal().yellow));
                            ui.add_space(12.0 * s);
                            if focus.menu_row(ui, "Back", "") {
                                state_back = true;
                            }
                        }
                    }
                    if let Some(n) = note.as_ref() {
                        ui.add_space(8.0 * s);
                        ui.label(egui::RichText::new(n.clone()).size(14.0 * s).color(crate::look::pal().yellow));
                    }
                });
                false
            });
        self.focus.end();
        if let Some(a) = found_pick {
            do_connect = Some(a);
        }
        if let Some(t) = do_connect {
            self.connect(&t);
        }
        if do_start {
            if let NetState::Host { host, starting, .. } = &mut self.state {
                if !*starting {
                    let base = base_for(play, self.game, self.free_play);
                    host.set_auto_delay((self.net_delay == 0).then_some((linknet::AUTO_MIN, linknet::AUTO_MAX)));
                    let fixed = (self.net_delay > 0).then_some(self.net_delay as usize);
                    match host.start(fixed, base, &|p, h| {
                        linknet::settings_hash(play, p.base.as_deref(), p.hosts[h].nodes[0] as usize, p.nodes(), &[])
                    }) {
                        Ok(()) => *starting = true,
                        Err(e) => self.note = Some(e),
                    }
                }
            }
        }
        if (back || state_back) && !matches!(self.state, NetState::Failed(_)) {
            self.close();
        }
        back || state_back
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lobby_says_how_to_join_in_the_player_s_words() {
        let names = vec!["Sam".to_string(), "Kim".to_string()];
        let screen = lobby("Daytona USA", &names, &[Some(23.0)], ("10.0.0.2:47890", 47890), 2, false, None);
        let Layout::Side(panel) = &screen.layout else { panic!() };
        assert!(panel.lead.contains("pick Sam's game"), "{}", panel.lead);
        assert!(panel.lead.contains("UDP port 47890"));
        let said = format!("{panel:?}");
        assert!(!said.contains("master") && !said.contains("delay") && said.contains("23 ms"), "{said}");
    }

    #[test]
    fn the_host_s_name_can_be_changed_until_it_starts() {
        let names = vec!["Sam".to_string()];
        let editable = |starting| {
            let screen = lobby("Daytona USA", &names, &[], ("10.0.0.2:47890", 47890), 2, starting, None);
            let Layout::Side(panel) = screen.layout else { panic!() };
            let rows = panel.blocks.into_iter().flatten();
            rows.filter(|e| matches!(e, Entry::Row(r) if r.id == "name" && r.keyboard == linknet::MAX_NAME)).count()
        };
        assert_eq!((editable(false), editable(true)), (1, 0));
    }
}
