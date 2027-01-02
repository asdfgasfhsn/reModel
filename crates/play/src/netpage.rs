//! The launcher's network link play panel (docs/play.md, "Network link
//! play"): the host's lobby (this machine's address and port, the players
//! who have joined, Start) and the joiner's (an address to type, or a host
//! found on the network), then the wait for the start. Everything polled
//! from the launcher's draw; when the session is agreed the page hands it
//! over as `Action::PlayNet`.

use crate::kit::spec::{Entry, Row, SidePanel};
use crate::kit::{Event, Input, Kit, Layout, Screen, Source, Value};
use crate::launcher::{Action, Nav};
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

/// The game a network page is for, either board's: its set and its title.
#[derive(Clone, Copy, Debug)]
pub struct NetGame {
    pub id: &'static str,
    pub title: &'static str,
}

impl NetGame {
    pub fn model2(game: &'static romset::Game) -> NetGame {
        NetGame { id: game.id, title: game.title }
    }

    pub fn of(entry: &romset::catalogue::Entry) -> NetGame {
        NetGame { id: entry.id, title: entry.title }
    }
}

pub struct NetPage {
    pub game: NetGame,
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
    /// Draws every state, on the kit's side panel.
    pub kit: Kit,
    /// The pad was used last: its buttons are the ones named.
    pub pad_used: bool,
    /// This frame's presses came from the keyboard.
    pub from_keys: bool,
}

/// The most characters an address holds: an IPv6 one with its port, or a host's name.
const ADDRESS: usize = 64;

/// The panel's kit, on the row `on`.
fn kit_on(on: &str) -> Kit {
    let mut kit = Kit::default();
    kit.focus(on);
    kit
}

/// The player's own name, typed here or with the on-screen keyboard.
fn your_name(name: &str) -> Entry {
    Entry::Row(Row::text("name", "Your name", name).keyboard(linknet::MAX_NAME))
}

/// A side panel of this page.
fn side(game: &str, heading: &str, lead: String, blocks: Vec<Vec<Entry>>) -> Screen {
    let blocks = blocks.into_iter().filter(|b| !b.is_empty()).collect();
    let panel = SidePanel { game: game.into(), heading: heading.into(), lead, blocks, ..SidePanel::default() };
    Screen { layout: Layout::Side(panel), over: None }
}

/// The row of the host at `addr`.
fn host_row(addr: SocketAddr) -> String {
    format!("host {addr}")
}

/// Choosing a host: those found (of any game), an address to type, your name.
fn choosing(game: NetGame, list: &[(Found, Option<String>)], addr: &str, name: &str, note: Option<&str>) -> Screen {
    let hosts = list.iter().take(MOST_LISTED).map(|(f, why)| {
        // (One of this game says who is in; another, which game it is.)
        let value = if f.game == game.id { format!("{} of {}", f.players, f.max) } else { game_title(&f.game) };
        let row = Row::link(&host_row(f.addr), &format!("{}'s game", f.name), &value);
        Entry::Row(match why {
            Some(why) => row.unavailable(why),
            None => row,
        })
    });
    let mut lead = match list.len() {
        0 => {
            "Looking for games on this network... You can also type the address shown on the host's screen.".to_string()
        }
        n if n > MOST_LISTED => {
            format!("Found on this network, {MOST_LISTED} of {n}. Any other is joined by its address.")
        }
        _ => "Found on this network. You can also type the address shown on the host's screen.".to_string(),
    };
    if let Some(note) = note {
        lead = format!("{note}\n\n{lead}");
    }
    let address = Row::text("address", "Address", addr).keyboard(ADDRESS);
    side(game.title, JOIN, lead, vec![hosts.collect(), vec![Entry::Row(address)], vec![your_name(name)]])
}

/// Joining: how it stands, and who is in.
fn joining(game: &str, status: &str, names: &[String]) -> Screen {
    let rows = names.iter().enumerate();
    let rows = rows.map(|(i, n)| Entry::Row(Row::info(&format!("player{i}"), n, if i == 0 { "host" } else { "" })));
    side(game, JOIN, status.to_string(), vec![rows.collect()])
}

/// It could not be done; only Back is left.
fn failed(game: &str, why: &str) -> Screen {
    side(game, JOIN, why.to_string(), vec![vec![Entry::Row(Row::action("back", "Back", "", false))]])
}

const JOIN: &str = "Join a network game";

/// Why `f` cannot be joined, if it cannot, in a row's few words. A host of
/// another game of the player's can be: it is joined as that game.
fn why_not(f: &Found, mine: &linknet::Mine, have: &dyn Fn(&str) -> bool) -> Option<String> {
    let own = f.game == mine.game;
    if !own && !have(&f.game) {
        return Some(format!("You don't have {}", game_title(&f.game)));
    }
    if f.version != mine.version {
        return Some(format!("Has reModel {}", f.version));
    }
    // (Another game's ROMs are compared once it is joined.)
    let rom_hash = if own { mine.rom_hash } else { f.rom_hash.unwrap_or(mine.rom_hash) };
    let why = linknet::blocker(f, &linknet::Mine { game: &f.game, version: mine.version, rom_hash }, have)?;
    let mut letters = why.chars();
    Some(letters.next().map_or(String::new(), |c| c.to_uppercase().chain(letters).collect()))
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
        true => Entry::Row(Row::info("name", "Your name", own)),
        false => your_name(own),
    };
    let mut players = vec![you];
    players.extend(names.iter().enumerate().skip(1).map(|(i, name)| {
        let trip = trips.get(i - 1).copied().flatten().map_or(String::new(), |r| format!("{r:.0} ms"));
        Entry::Row(Row::info(&format!("player{i}"), name, &trip))
    }));
    let count = format!("{} of {max}", names.len());
    let start = match starting {
        true => Row::info("starting", "Starting...", ""),
        false => Row::action("start", "Start the game", &count, false),
    };
    side(game, "Host a network game", lead, vec![how, players, vec![Entry::Row(start)]])
}

fn play_of(game: NetGame) -> &'static romset::LinkPlay {
    crate::link::play_for(game.id).expect("a game that links")
}

/// A game's title for a list row (its set name if reModel does not know it).
fn game_title(set: &str) -> String {
    romset::catalogue::find(set).map_or_else(|| set.to_string(), |e| e.title.to_string())
}

/// The master's settings the others start from: the host's own settings file for the store the
/// game keeps them in (EEPROM, I/O board record or backup SRAM), with free play set as asked. A
/// file that is not this game's record is left out, with a line saying so.
fn base_for(play: &romset::LinkPlay, game: NetGame, free_play: bool) -> Option<Vec<u8>> {
    let name = match play.settings.store {
        romset::SettingsStore::Eeprom => "eeprom.bin",
        romset::SettingsStore::IoBoard => romset::kept::Kept::IoBoard.file(),
        romset::SettingsStore::BackupRam => romset::kept::Kept::BackupRam.file(),
        // A Model 3 cabinet's settings are its kept file, taken as it is.
        romset::SettingsStore::Model3Kept | romset::SettingsStore::Model3Backup => return None,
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
    pub fn host(game: NetGame, cfg: Config, mut host: Host, auto: usize) -> NetPage {
        match host.advertise() {
            Ok(()) => println!("net link play advertising on mDNS ({})", linknet::mdns::SERVICE),
            Err(e) => println!(
                "net link play: mDNS unavailable ({e}); other players find this host by broadcast or its address"
            ),
        }
        let lan = linknet::lan_address().map_or_else(|| "this machine's address".to_string(), |i| i.to_string());
        NetPage {
            game,
            cfg,
            state: NetState::Host { host: Box::new(host), lan, starting: false },
            auto,
            note: None,
            free_play: false,
            net_delay: 0,
            kit: kit_on("start"),
            pad_used: false,
            from_keys: false,
        }
    }

    pub fn pick(game: NetGame, cfg: Config, addr: String, have: Vec<String>) -> NetPage {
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
            cfg,
            state: NetState::Pick { discovery, browser, addr, list: Vec::new(), have },
            auto: 0,
            note: None,
            free_play: false,
            net_delay: 0,
            kit: kit_on("address"),
            pad_used: false,
            from_keys: false,
        }
    }

    /// Join a host at once (`--join`).
    pub fn join(game: NetGame, cfg: Config, addr: &str) -> NetPage {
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
                self.kit = Kit::default();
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

    /// The on-screen keyboard is up: the keys are its own.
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
    pub fn paint(&mut self, ctx: &egui::Context, navs: &[Nav], actions: &mut Vec<Action>) -> bool {
        ctx.request_repaint_after(Duration::from_millis(40));
        let play = play_of(self.game);
        let mut do_start = false;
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
                        let why = why_not(&f, &mine, &have);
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
            self.kit = kit_on("back");
        }
        if let Some((session, params)) = ready {
            actions.push(Action::PlayNet { set: self.game.id.to_string(), session, params: Box::new(params) });
            return true;
        }

        let screen = match &self.state {
            NetState::Host { host, lan, starting } => {
                let trips: Vec<Option<f32>> = host.joiners().iter().map(|j| j.1).collect();
                let port = host.local_addr().port();
                lobby(
                    self.game.title,
                    &host.names(),
                    &trips,
                    (&format!("{lan}:{port}"), port),
                    self.cfg.max_hosts,
                    *starting,
                    self.note.as_deref(),
                )
            }
            NetState::Pick { addr, list, .. } => choosing(self.game, list, addr, &self.cfg.name, self.note.as_deref()),
            NetState::Join { status, names, .. } => joining(self.game.title, status, names),
            NetState::Failed(why) => failed(self.game.title, why),
        };
        self.kit.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
        let pad: Vec<(Nav, bool)> = navs.iter().map(|&n| (n, false)).collect();
        let input = Input { pad: &pad, from_keys: self.from_keys, ..Input::default() };
        let mut back = false;
        for event in self.kit.show(ctx, &screen, &input).events {
            match event {
                Event::Back | Event::Close => back = true,
                Event::Activate(id) if id == "back" => back = true,
                Event::Set(id, Value::Text(name)) if id == "name" => {
                    self.cfg.name = linknet::name_or_default(&name);
                    if let NetState::Host { host, .. } = &mut self.state {
                        host.set_name(&self.cfg.name);
                    }
                    actions.push(Action::SetPlayerName(self.cfg.name.clone()));
                }
                // Typed, it is joined.
                Event::Set(id, Value::Text(text)) if id == "address" => {
                    if let NetState::Pick { addr, .. } = &mut self.state {
                        addr.clone_from(&text);
                    }
                    self.note = None;
                    if !text.trim().is_empty() {
                        self.connect(&text);
                    }
                }
                Event::Activate(id) if id == "start" => match &self.state {
                    NetState::Host { host, .. } if host.players() < 2 => {
                        self.note = Some("Wait for another player to join first.".into());
                    }
                    _ => do_start = true,
                },
                Event::Activate(id) => {
                    let NetState::Pick { list, .. } = &self.state else { continue };
                    let Some((f, _)) = list.iter().find(|(f, why)| why.is_none() && host_row(f.addr) == id) else {
                        continue;
                    };
                    let (set, addr) = (f.game.clone(), f.addr.to_string());
                    if set == self.game.id {
                        self.connect(&addr);
                    } else {
                        // Another game or version: this page goes, for one of that game.
                        actions.push(Action::NetJoinAt { set, addr });
                        return true;
                    }
                }
                _ => {}
            }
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
        if back && !matches!(self.state, NetState::Failed(_)) {
            self.close();
        }
        back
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

    fn found(game: &str, n: u8) -> Found {
        Found {
            addr: SocketAddr::from(([192, 168, 1, n], 47890)),
            game: game.into(),
            name: "W".repeat(linknet::MAX_NAME),
            players: 1,
            max: 8,
            version: "1".into(),
            rom_hash: Some(7),
            delay: 2,
            lobby: linknet::Lobby::Open,
            addrs: Vec::new(),
            mdns: true,
            broadcast: false,
        }
    }

    #[test]
    fn a_host_of_another_game_of_mine_can_be_joined_and_the_rest_say_why_not() {
        let mine = linknet::Mine { game: "daytona", version: "1", rom_hash: 7 };
        let have = |g: &str| ["daytona", "daytonase"].contains(&g);
        assert_eq!(why_not(&found("daytona", 1), &mine, &have), None);
        assert_eq!(why_not(&Found { rom_hash: Some(9), ..found("daytonase", 1) }, &mine, &have), None);
        let why = |f: Found| why_not(&f, &mine, &have).unwrap();
        assert_eq!(why(found("overrev", 1)), "You don't have Over Rev");
        assert_eq!(why(Found { rom_hash: Some(9), ..found("daytona", 1) }), "Different ROMs");
        assert_eq!(why(Found { version: "0.9".into(), ..found("daytona", 1) }), "Has reModel 0.9");
        assert_eq!(why(Found { players: 8, ..found("daytonase", 1) }), "Full");
    }

    #[test]
    fn the_join_panels_keep_the_kit_s_limits_and_take_a_pad_s_typing() {
        let game = romset::games::find("daytona").unwrap();
        let list: Vec<_> = (1..12).map(|n| (found("daytona", n), (n == 2).then(|| "Full".to_string()))).collect();
        let screens = [
            choosing(NetGame::model2(game), &list, "", "Sam", Some("No such address: x")),
            choosing(NetGame::model2(game), &[], "", "Sam", None),
            joining(game.title, "Connecting", &["Sam".into(), "Kim".into()]),
            failed(game.title, "The host refused."),
        ];
        assert_eq!(crate::kit::limits::problems(&screens, &["name", "address"]), Vec::<String>::new());
        let Layout::Side(panel) = &screens[0].layout else { panic!() };
        let rows: Vec<&Row> =
            panel.blocks.iter().flatten().filter_map(|e| if let Entry::Row(r) = e { Some(r) } else { None }).collect();
        assert_eq!(rows.iter().filter(|r| r.id.starts_with("host ")).count(), MOST_LISTED);
        for id in ["address", "name"] {
            assert!(rows.iter().any(|r| r.id == id && r.keyboard > 0), "{id}");
        }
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
