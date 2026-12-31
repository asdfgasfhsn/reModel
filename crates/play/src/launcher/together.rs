//! The Together place: games hosted on the network, the games that can be
//! hosted, and the games for two on this screen, as three lists to choose
//! from. Choosing opens what the game's panel already offers.

use super::*;
use crate::kit::poster::Tile;
use crate::kit::together::{HostCard, Shelf, ShelfItem, Together, LOBBY};

/// What a row of Together does.
#[derive(Clone, Copy)]
enum Target {
    /// Join this host (of `lan_hosts`).
    Join(usize),
    /// The game's Play together panel, on "Host a network game".
    Host(&'static romset::Game),
    /// Two on one cabinet: the Players screen.
    Cabinet(&'static romset::Game),
    /// Two linked machines on this screen.
    Split(&'static romset::Game),
}

impl Target {
    fn card(self) -> Option<&'static romset::Game> {
        match self {
            Target::Join(_) => None,
            Target::Host(c) | Target::Cabinet(c) | Target::Split(c) => Some(c),
        }
    }
}

/// How long A does nothing after the focus was moved for the player.
const MOVED: std::time::Duration = std::time::Duration::from_millis(700);

impl Launcher {
    /// The lit host's address, the focus being on one.
    pub(super) fn together_lit(&self) -> Option<std::net::SocketAddr> {
        let (row, col) = self.together_cursor();
        (row == LOBBY).then(|| self.hosts().nth(col).map(|f| f.addr)).flatten()
    }

    /// The games that can be hosted and those for two on this screen, each
    /// with what you get, by title.
    fn together_shelves(&self) -> [Vec<(Target, String)>; 2] {
        let (mut host, mut here) = (Vec::new(), Vec::new());
        for &card in &self.cards {
            let version = library::chosen_version(card, &self.versions_of(card), &self.chosen);
            let split = crate::link::play_for(version.id).is_some();
            if let Some(machines) = crate::link::title_machines(card.id).filter(|_| split) {
                let detail = match machines {
                    2 => "2 machines".to_string(),
                    n => format!("2 to {n} machines"),
                };
                host.push((Target::Host(card), detail));
            }
            if crate::cabinet::cabinet_players(&version.controls) > 1 {
                here.push((Target::Cabinet(card), "One cabinet".to_string()));
            } else if split {
                here.push((Target::Split(card), "Split screen".to_string()));
            }
        }
        for list in [&mut host, &mut here] {
            list.sort_by_key(|(t, _)| t.card().map_or("", |c| c.title));
        }
        [host, here]
    }

    fn together_lens(&self) -> [usize; 3] {
        let [host, here] = self.together_shelves().map(|c| c.len());
        [self.lan_hosts.len() + self.lan_full.len(), host, here]
    }

    /// Where the focus is: its band and place, or the nearest there is.
    pub(super) fn together_cursor(&self) -> (usize, usize) {
        let lens = self.together_lens();
        let (row, cols) = (self.together_row.min(2), self.together_cols);
        let row = if lens[row] > 0 { row } else { (1..3).chain([0]).find(|&r| lens[r] > 0).unwrap_or(1) };
        // The lit host is followed where the list moves it; one that is gone
        // leaves the focus on the nearest card.
        let followed = self.together_host.filter(|_| row == LOBBY);
        let col = followed.and_then(|addr| self.hosts().position(|f| f.addr == addr)).unwrap_or(cols[row]);
        (row, col.min(lens[row].saturating_sub(1)))
    }

    /// The hosted games as the band lists them: those with a place first.
    fn hosts(&self) -> impl Iterator<Item = &linknet::Found> {
        self.lan_hosts.iter().chain(&self.lan_full)
    }

    /// The focus is on a game that can't be joined.
    pub(super) fn together_full(&self) -> bool {
        let (row, col) = self.together_cursor();
        row == LOBBY && col >= self.lan_hosts.len() && col < self.hosts().count()
    }

    /// The first time Together opens with a game to join, on it.
    pub(super) fn together_enter(&mut self) {
        if !self.together_entered && !self.lan_hosts.is_empty() {
            (self.together_entered, self.together_row, self.together_cols[LOBBY]) = (true, LOBBY, 0);
            self.together_host = None;
        }
    }

    /// Keep what the cursor resolves to.
    pub(super) fn together_settle(&mut self) {
        let (row, col) = self.together_cursor();
        self.together_row = row;
        self.together_cols[row] = col;
        if row == LOBBY {
            let host = self.hosts().nth(col).map(|f| f.addr);
            self.together_host = host;
        }
    }

    /// A direction: up and down between the bands, left and right inside one.
    pub(super) fn together_move(&mut self, nav: Nav) {
        self.together_settle();
        let lens = self.together_lens();
        let (mut row, col) = (self.together_row, self.together_cols[self.together_row]);
        match nav {
            Nav::Up => row = (0..row).rev().find(|&r| lens[r] > 0).unwrap_or(row),
            Nav::Down => row = (row + 1..3).find(|&r| lens[r] > 0).unwrap_or(row),
            Nav::Left => self.together_cols[row] = col.saturating_sub(1),
            Nav::Right => self.together_cols[row] = (col + 1).min(lens[row].saturating_sub(1)),
            _ => {}
        }
        // (The press has moved on: the host is taken from the new place.)
        self.together_host = None;
        self.together_row = row;
        self.together_settle();
    }

    /// A click: the focused one is chosen, another takes the focus.
    pub(super) fn together_click(&mut self, at: (usize, usize), view: &View, actions: &mut Vec<Action>) {
        if at == self.together_cursor() {
            self.together_choose(at, view, actions);
        } else {
            self.together_row = at.0.min(2);
            self.together_cols[self.together_row] = at.1;
            self.together_host = None;
            self.together_settle();
        }
    }

    /// The wheel over a row: the focus goes along it (up as Left), and
    /// nothing is chosen.
    pub(super) fn together_scroll(&mut self, row: usize, turned: i32) {
        self.together_settle();
        let Some(len) = self.together_lens().get(row).copied().filter(|&n| n > 0) else { return };
        let col = self.together_cols[row].saturating_add_signed(-(turned as isize));
        self.together_row = row;
        self.together_cols[row] = col.min(len - 1);
        self.together_host = None;
        self.together_settle();
    }

    /// Choose what had the focus at the press, `at` (band and place): a
    /// join, a game's panel, or the Players screen.
    pub(super) fn together_choose(&mut self, at: (usize, usize), view: &View, actions: &mut Vec<Action>) {
        // (Meant for the host that was there a moment ago.)
        if self.together_moved.is_some_and(|t| t.elapsed() < MOVED) {
            return;
        }
        let (row, col) = at;
        if let Some(f) = self.lan_full.get(col.wrapping_sub(self.lan_hosts.len())).filter(|_| row == LOBBY) {
            if f.version != env!("CARGO_PKG_VERSION") {
                self.say(format!("You have {}: both need the same", env!("CARGO_PKG_VERSION")));
            }
            return;
        }
        let target = if row == LOBBY {
            (col < self.lan_hosts.len()).then_some(Target::Join(col))
        } else {
            self.together_shelves()[row - 1].get(col).map(|t| t.0)
        };
        let Some(target) = target else { return };
        match target {
            Target::Join(i) => self.join_found(i, actions),
            // (Straight to the lobby: Back leaves it for Together.)
            Target::Host(card) => {
                self.select(card);
                self.filter_gives_way();
                self.apply(Click::NetHost, view, actions);
            }
            Target::Split(card) => {
                self.select(card);
                self.filter_gives_way();
                self.open_page(page::Level::Together);
                if let Some(page) = &mut self.page {
                    page.want("players2");
                }
            }
            Target::Cabinet(card) => {
                self.select(card);
                self.filter_gives_way();
                self.apply(Click::PlayTogether, view, actions);
            }
        }
    }

    pub(super) fn together_data(&self) -> Together {
        let hosts = self
            .hosts()
            .map(|f| {
                let card = self.cards.iter().copied().find(|c| library::is_version_of(&f.game, c));
                let art = match card.map(|c| (c, self.covers.tile(c.id))) {
                    Some((_, Some(Some(t)))) => Tile { art: Some(t.id()), ..Tile::default() },
                    Some((c, _)) => Tile { title: None, ..self.tile(c) },
                    None => Tile::default(),
                };
                HostCard {
                    key: f.addr,
                    art,
                    title: card.map_or_else(|| f.game.clone(), |c| c.title.to_string()),
                    who: f.name.clone(),
                    players: f.players,
                    max: f.max,
                    why: self.lan_refusal(f),
                }
            })
            .collect();
        let [host, here] = self.together_shelves().map(|list| {
            let item = |(target, detail): (Target, String)| {
                let card = target.card()?;
                let titled = self.tile(card);
                let plain = match self.covers.tile(card.id) {
                    Some(Some(t)) => Tile { art: Some(t.id()), ..Tile::default() },
                    _ => Tile { title: None, ..titled.clone() },
                };
                Some(ShelfItem { name: card.title.to_string(), detail, titled, plain })
            };
            list.into_iter().filter_map(item).collect::<Vec<_>>()
        });
        let count = |n: usize, one: &str, many: &str| {
            if n == 1 {
                format!("1 game {one}")
            } else {
                format!("{n} games {many}")
            }
        };
        Together {
            shelves: [
                Shelf {
                    title: "Host a game",
                    summary: count(host.len(), "links over a network", "link over a network"),
                    empty: "None of your games link over a network.",
                    items: host,
                },
                Shelf {
                    title: "Two on this screen",
                    summary: count(here.len(), "takes two players here", "take two players here"),
                    empty: "None of your games take two here.",
                    items: here,
                },
            ],
            hosts,
            at: self.together_cursor(),
            cols: self.together_cols,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{games, Rig};
    use super::*;

    fn names(t: &Together, shelf: usize) -> Vec<&str> {
        t.shelves[shelf].items.iter().map(|i| i.name.as_str()).collect()
    }

    fn rig(ids: &[&str]) -> Rig {
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(ids), &[]);
        r.l.open_together();
        r.press(1, Nav::Down);
        r.press(1, Nav::Up);
        r.actions.clear();
        r
    }

    #[test]
    fn together_shelves_what_can_be_played_and_a_opens_the_right_panel_row() {
        let mut r = rig(&["daytona", "vf2", "vcop2"]);
        let data = r.l.together_data();
        assert!(data.hosts.is_empty(), "nobody hosts in a test");
        assert_eq!(names(&data, 0), ["Daytona USA"], "what links");
        assert_eq!(names(&data, 1).len(), 3, "Daytona split, two on one cabinet");
        assert_eq!(data.at, (1, 0), "with nobody hosting the focus starts on Host");
        r.press(1, Nav::Up);
        assert_eq!(r.l.together_cursor().0, 1, "the quiet band takes no focus");
        r.press(1, Nav::Accept);
        assert!(
            r.actions.iter().any(|a| matches!(a, Action::NetHost { set } if set == "daytona")),
            "Host hosts, with no page between"
        );
        assert!(r.l.page.is_none());
        assert_eq!(r.l.section(), Section::Together);
        // Daytona is first of the second shelf: the split.
        r.actions.clear();
        r.press(1, Nav::Down).press(1, Nav::Accept).press(1, Nav::Accept);
        assert!(
            r.actions.iter().any(|a| matches!(a, Action::Players { link: Some(2), .. })),
            "2 players on this screen has the focus"
        );
        r.press(1, Nav::Back).press(1, Nav::Back);
        r.press(1, Nav::Right).press(1, Nav::Accept);
        assert!(
            r.actions.iter().any(|a| matches!(a, Action::Players { link: None, .. })),
            "one cabinet: the Players screen"
        );
    }

    #[test]
    fn each_band_keeps_its_place() {
        let mut r = rig(&["daytona", "srallyc", "vf2"]);
        r.press(1, Nav::Right);
        assert_eq!(r.l.together_cursor(), (1, 1));
        r.press(1, Nav::Down).press(2, Nav::Right);
        assert_eq!(r.l.together_cursor(), (2, 2));
        r.press(1, Nav::Up);
        assert_eq!(r.l.together_cursor(), (1, 1));
        r.press(1, Nav::Down);
        assert_eq!(r.l.together_cursor(), (2, 2));
    }

    fn host(n: u8, game: &str, players: usize, max: usize) -> linknet::Found {
        linknet::Found {
            addr: std::net::SocketAddr::from(([192, 168, 1, n], 47890)),
            game: game.into(),
            name: format!("host{n}"),
            players,
            max,
            version: env!("CARGO_PKG_VERSION").into(),
            rom_hash: None,
            delay: 2,
            lobby: if players < max { linknet::Lobby::Open } else { linknet::Lobby::Full },
            addrs: Vec::new(),
            mdns: true,
            broadcast: false,
        }
    }

    fn hear(r: &mut Rig, hosts: Vec<linknet::Found>) {
        let ctx = r.ctx.clone();
        r.l.hear(hosts, &ctx);
        r.frame(&[], Vec::new());
    }

    #[test]
    fn a_host_that_appears_waits_for_the_player_and_up_reaches_it() {
        let mut r = rig(&["daytona"]);
        hear(&mut r, vec![host(1, "daytona", 2, 8)]);
        assert_eq!(r.l.together_cursor().0, 1, "the focus is not moved for the player");
        r.press(1, Nav::Up);
        assert_eq!(r.l.together_cursor(), (0, 0));
        r.press(1, Nav::Accept);
        assert!(r.l.page.is_some(), "Join: the game's panel");
        r.press(1, Nav::Accept);
        assert!(r.actions.iter().any(|a| matches!(a, Action::NetJoinAt { .. })), "Join has the panel's focus");
    }

    #[test]
    fn the_second_host_of_a_game_is_the_one_joined_and_no_other_takes_its_place() {
        let joins = |r: &Rig| {
            r.actions
                .iter()
                .filter_map(|a| match a {
                    Action::NetJoinAt { addr, .. } => Some(addr.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let mut r = rig(&["daytona"]);
        hear(&mut r, vec![host(1, "daytona", 2, 8), host(2, "daytona", 1, 8)]);
        r.press(1, Nav::Up).press(1, Nav::Right).press(1, Nav::Accept);
        assert!(r.shows("Join host2's game"), "{:?}", r.texts());
        r.press(1, Nav::Accept);
        assert_eq!(joins(&r), ["192.168.1.2:47890"]);
        // It leaves with the panel open: nothing is joined in its place.
        r.actions.clear();
        hear(&mut r, vec![host(1, "daytona", 2, 8)]);
        assert!(r.shows("Join host2's game") && r.shows("No longer open"), "{:?}", r.texts());
        r.press(1, Nav::Accept);
        assert!(joins(&r).is_empty(), "{:?}", joins(&r));
    }

    #[test]
    fn a_direction_after_a_in_one_frame_does_not_change_what_a_chose() {
        let mut r = rig(&["daytona"]);
        hear(&mut r, vec![host(1, "daytona", 2, 8), host(2, "daytona", 1, 8)]);
        r.press(1, Nav::Up);
        r.frame(&[Nav::Accept, Nav::Right], Vec::new());
        r.frame(&[], Vec::new());
        r.press(1, Nav::Accept);
        assert!(
            r.actions.iter().any(|a| matches!(a, Action::NetJoinAt { addr, .. } if addr == "192.168.1.1:47890")),
            "the first host's"
        );
    }

    #[test]
    fn a_host_leaving_under_the_focus_does_not_hand_its_press_on() {
        let mut r = rig(&["daytona"]);
        hear(&mut r, vec![host(1, "daytona", 2, 8), host(2, "daytona", 1, 8)]);
        r.press(1, Nav::Up);
        hear(&mut r, vec![host(2, "daytona", 1, 8)]);
        r.press(1, Nav::Accept);
        assert!(r.l.page.is_none(), "not the host that took its place");
        // A moment later it is a press like any other.
        r.l.together_moved = None;
        r.press(1, Nav::Accept);
        assert!(r.l.page.is_some());
    }

    #[test]
    fn view_joins_the_lit_host_and_nothing_else_there() {
        let mut r = rig(&["daytona"]);
        hear(&mut r, vec![host(1, "daytona", 2, 8), host(2, "daytona", 1, 8)]);
        r.press(1, Nav::View);
        assert!(r.l.page.is_none(), "the focus is on Host a game");
        r.press(1, Nav::Up).press(1, Nav::Right).press(1, Nav::View);
        assert!(r.shows("Join host2's game"), "{:?}", r.texts());
    }

    #[test]
    fn a_page_offers_the_host_of_another_version_and_joining_takes_it() {
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(&["daytona", "daytonase"]), &[]);
        r.l.select_set("daytona");
        hear(&mut r, vec![host(1, "daytonase", 2, 8)]);
        r.l.open_page(page::Level::Together);
        r.frame(&[], Vec::new());
        assert!(r.shows("Join host1's game"), "{:?}", r.texts());
        assert_eq!(r.selected(), "daytona", "nothing is switched by looking");
        r.l.page.as_mut().unwrap().want("join hosted");
        r.frame(&[], Vec::new());
        r.press(1, Nav::Accept);
        assert!(r.actions.iter().any(|a| matches!(a, Action::NetJoinAt { set, .. } if set == "daytonase")));
        assert_eq!(r.selected(), "daytonase");
    }

    #[test]
    fn the_main_version_played_is_shown_again_over_one_chosen_since() {
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(&["daytona", "daytonase"]), &[]);
        r.l.select_set("daytonase");
        assert_eq!(r.selected(), "daytonase");
        r.l.select_set("daytona");
        assert_eq!(r.selected(), "daytona");
    }

    #[test]
    fn opening_together_on_a_host_starts_on_it() {
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(&["daytona"]), &[]);
        hear(&mut r, vec![host(1, "daytona", 8, 8), host(2, "daytona", 1, 8)]);
        r.l.open_together();
        r.frame(&[], Vec::new());
        assert_eq!(r.l.together_cursor(), (0, 0));
        let data = r.l.together_data();
        assert_eq!(data.hosts[0].who, "host2", "the one with a place first");
    }

    #[test]
    fn a_full_game_is_listed_and_cannot_be_joined() {
        let mut r = rig(&["daytona"]);
        hear(&mut r, vec![host(1, "daytona", 8, 8)]);
        assert!(r.l.lan_hosts.is_empty(), "no banner or Join for it");
        r.press(1, Nav::Up);
        assert_eq!(r.l.together_cursor(), (0, 0));
        assert!(r.l.together_full());
        r.press(1, Nav::Accept);
        assert!(r.l.page.is_none() && r.actions.is_empty());
    }

    /// Two machines a release apart said "Nobody is hosting" to each other.
    #[test]
    fn a_host_with_another_remodel_is_listed_with_the_reason() {
        let mut r = rig(&["daytona"]);
        let other = linknet::Found { version: "0.1.0".into(), ..host(1, "daytona", 1, 8) };
        hear(&mut r, vec![other, host(2, "vf2", 1, 2)]);
        assert!(r.l.lan_hosts.is_empty(), "no banner or Join for them");
        let why: Vec<_> = r.l.together_data().hosts.into_iter().map(|h| h.why.unwrap()).collect();
        assert_eq!(why, ["Has reModel 0.1.0", "You don't have this game"]);
        r.press(1, Nav::Up);
        assert!(r.l.together_full());
        r.press(1, Nav::Accept);
        assert!(r.l.page.is_none() && r.actions.is_empty());
        let (said, _) = r.l.note.clone().unwrap();
        assert_eq!(said, format!("You have {}: both need the same", env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn the_focus_follows_its_host_and_falls_to_the_nearest() {
        let mut r = rig(&["daytona"]);
        let all = [host(1, "daytona", 1, 8), host(2, "daytona", 1, 8), host(3, "daytona", 1, 8)];
        hear(&mut r, all.to_vec());
        r.press(1, Nav::Up).press(1, Nav::Right);
        assert_eq!(r.l.together_cursor(), (0, 1));
        // The first fills: it goes to the end, and the focus stays with its host.
        hear(&mut r, vec![host(1, "daytona", 8, 8), all[1].clone(), all[2].clone()]);
        assert_eq!(r.l.together_cursor(), (0, 0));
        // Its host goes: the nearest card.
        hear(&mut r, vec![host(1, "daytona", 8, 8), all[2].clone()]);
        assert_eq!(r.l.together_cursor(), (0, 0));
        r.press(1, Nav::Right);
        hear(&mut r, vec![all[2].clone()]);
        assert_eq!(r.l.together_cursor(), (0, 0), "the last card gone: the one before");
        hear(&mut r, Vec::new());
        assert_eq!(r.l.together_cursor().0, 1, "none left: Host a game");
        hear(&mut r, vec![all[0].clone()]);
        assert_eq!(r.l.together_cursor().0, 1, "and it is not moved back");
    }

    /// Where the heading `name` was painted.
    fn tall(r: &Rig, name: &str) -> f32 {
        r.l.front.text_at(name).expect("a heading").top()
    }

    #[test]
    fn the_shelf_with_the_focus_grows_and_the_other_shrinks() {
        let mut r = rig(&["daytona", "vf2"]);
        let at_rest = |r: &mut Rig| (tall(r, "Host a game"), tall(r, "Two on this screen"));
        r.press(4, Nav::Left);
        let (host, here) = at_rest(&mut r);
        r.press(1, Nav::Down).press(4, Nav::Left);
        let (host_after, here_after) = at_rest(&mut r);
        assert!((host - host_after).abs() < 1.0, "the first heading stays");
        assert!(here_after < here - 40.0, "the second starts higher: it is the large one now: {here} {here_after}");
    }

    #[test]
    fn a_new_host_slides_in_and_under_reduced_motion_is_just_there() {
        for reduced in [false, true] {
            let mut r = rig(&["daytona"]);
            crate::kit::motion::set_reduced(&r.ctx, reduced);
            r.press(1, Nav::Right);
            let ctx = r.ctx.clone();
            r.l.hear(vec![host(1, "daytona", 1, 8)], &ctx);
            r.frame(&[], Vec::new());
            let first = r.l.front.text_at("host1 is hosting").expect("its card").left();
            for _ in 0..8 {
                r.frame(&[], Vec::new());
            }
            let rest = r.l.front.text_at("host1 is hosting").expect("its card").left();
            assert_eq!(first > rest + 1.0, !reduced, "reduced {reduced}: {first} {rest}");
        }
    }

    fn wheel(r: &mut Rig, at: egui::Pos2, points: f32) {
        r.frame(&[], vec![egui::Event::PointerMoved(at)]);
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, points),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Unknown,
        };
        r.frame(&[], vec![wheel]);
        r.press(0, Nav::Down);
    }

    #[test]
    fn the_wheel_goes_along_the_row_under_the_pointer_and_chooses_nothing() {
        let mut r = rig(&["daytona", "srallyc", "vf2"]);
        let (w, h) = (r.size.x, r.size.y);
        // Low on the screen: the second shelf, which has the focus then.
        let second = egui::pos2(w / 2.0, h * 0.82);
        wheel(&mut r, second, -40.0);
        assert_eq!(r.l.together_cursor(), (2, 1));
        wheel(&mut r, second, -400.0);
        assert_eq!(r.l.together_cursor().0, 2);
        let end = r.l.together_cursor().1;
        wheel(&mut r, second, -40.0);
        assert_eq!(r.l.together_cursor(), (2, end), "the end stays put, and is not chosen");
        wheel(&mut r, second, 40.0);
        assert_eq!(r.l.together_cursor(), (2, end - 1));
        assert!(r.l.page.is_none() && r.actions.is_empty());
    }

    #[test]
    fn a_click_on_a_poster_at_the_faded_edge_brings_it_to_the_middle() {
        let ids: Vec<&str> = romset::games::ALL.iter().map(|g| g.id).collect();
        let mut r = rig(&ids);
        let at = egui::pos2(r.size.x * 0.935, r.size.y * 0.4);
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        r.frame(&[], vec![egui::Event::PointerMoved(at)]);
        r.frame(&[], vec![click(true)]);
        r.frame(&[], vec![click(false)]);
        r.press(0, Nav::Down);
        let (band, col) = r.l.together_cursor();
        assert_eq!(band, 1);
        assert!(col > 1, "the poster at the right edge: {col}");
        assert!(r.l.page.is_none() && r.actions.is_empty(), "lit, not chosen");
        // The same place now holds one further along: it was moved in.
        r.frame(&[], vec![click(true)]);
        r.frame(&[], vec![click(false)]);
        r.press(0, Nav::Down);
        assert!(r.l.together_cursor().1 > col, "the row moved along under the pointer");
    }
}
