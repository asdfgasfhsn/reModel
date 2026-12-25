//! The Channels launcher: one game's preview over the whole window, and the
//! Wall of every game ([`super::wall`]). The focus is the selected game, so
//! no filter, view or return from a game can lose it. The kit draws both
//! views (`kit::front`).

use super::covers::Want;
use super::*;
use crate::kit::front::{Body, Cap, Event, Front, Hint as Entry, HINTS};

impl Launcher {
    /// The card `by` places from the selected one, round the list.
    fn neighbour(&self, by: i32) -> Option<&'static romset::Game> {
        let n = self.grid.len() as i32;
        let at = self.index()? as i32;
        Some(self.grid[(at + by).rem_euclid(n) as usize])
    }

    /// The covers the screen needs: the channel's and its neighbours' in
    /// full, and a small copy of every card, the nearest first.
    pub(super) fn channel_art(&mut self, ctx: &egui::Context) {
        let Some(card) = self.cur else { return };
        let shown = |card: &'static romset::Game| library::chosen_version(card, &self.versions_of(card), &self.chosen);
        let mut full = vec![shown(card)];
        for other in [1, -1].into_iter().filter_map(|by| self.neighbour(by)) {
            let other = shown(other);
            if !full.iter().any(|g| g.id == other.id) {
                full.push(other);
            }
        }
        let at = self.cards.iter().position(|c| c.id == card.id).unwrap_or(0);
        let mut cards: Vec<(usize, &'static romset::Game)> = self.cards.iter().copied().enumerate().collect();
        cards.sort_by_key(|(i, _)| i.abs_diff(at));
        let cards: Vec<&'static romset::Game> = cards.into_iter().map(|c| c.1).collect();
        self.covers.frame(ctx, Want { full: &full, cards: &cards }, &mut self.posters, &mut self.blurs);
    }

    /// One frame of Channels or the Wall: the presses (none while something
    /// lies over it), then the picture of what they left. `join`: View was
    /// pressed.
    pub(super) fn front_frame(
        &mut self,
        ctx: &egui::Context,
        view: &View,
        navs: Vec<Nav>,
        join: bool,
        clicks: &mut Vec<Click>,
    ) {
        // Nothing here takes a widget's focus.
        self.pending_focus = None;
        let blocked = view.menu_open || self.net_page.is_some();
        let links = self.cur.is_some_and(|c| crate::link::title_links(c.id));
        if !blocked {
            let key = |k: egui::Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
            if links && key(egui::Key::L) {
                clicks.push(Click::OpenAt(page::Level::Together));
            }
            if self.cur.is_some_and(|c| self.versions_of(c).len() > 1) && key(egui::Key::V) {
                clicks.push(Click::OpenAt(page::Level::Version));
            }
            if !self.lan_hosts.is_empty() && key(egui::Key::J) {
                clicks.push(Click::LanJoin);
            }
            if join && !self.lan_hosts.is_empty() {
                clicks.push(Click::LanJoin);
            } else if join && links {
                clicks.push(Click::OpenAt(page::Level::Together));
            }
        }
        for nav in navs {
            self.front_nav(nav, clicks);
        }
        // (Again, for what the presses moved to: its cover, this frame.)
        self.channel_art(ctx);
        let front = self.front_data(ctx, view);
        let events = self.front.front(ctx, &front, self.pad_used);
        for event in events {
            if let Event::Packed { cols, first_row } = event {
                self.packed = (cols, first_row);
                continue;
            }
            if blocked {
                continue;
            }
            match event {
                Event::Press(nav) => self.front_nav(nav, clicks),
                Event::View(i) => self.set_mode(Style::Channels.views()[i.min(1)]),
                Event::Filter(i) => {
                    if let Some(&f) = self.chips.get(i) {
                        self.set_filter(f);
                    }
                }
                Event::Tile(i) => {
                    if let Some(&game) = self.grid.get(i) {
                        // A second click watches it.
                        if self.cur.map(|c| c.id) == Some(game.id) {
                            self.set_mode(ViewMode::Channels);
                        }
                        self.select(game);
                    }
                }
                Event::Banner => clicks.push(Click::LanJoin),
                Event::Packed { .. } => {}
            }
        }
    }

    fn front_nav(&mut self, nav: Nav, clicks: &mut Vec<Click>) {
        let wall = self.mode == ViewMode::Wall;
        match nav {
            Nav::Start | Nav::Settings => clicks.push(Click::Settings),
            Nav::PrevGroup | Nav::NextGroup => self.set_mode(self.mode.other()),
            Nav::Continue => clicks.push(Click::Continue),
            Nav::Saves => clicks.push(Click::OpenPage),
            Nav::Back if wall && self.filter != Filter::All => self.set_filter(Filter::All),
            Nav::Back => clicks.push(Click::Quit),
            Nav::Accept if wall => self.set_mode(ViewMode::Channels),
            Nav::PrevFilter if wall => self.cycle_filter(-1),
            Nav::NextFilter if wall => self.cycle_filter(1),
            Nav::Left | Nav::Right | Nav::Up | Nav::Down if wall => self.wall_move(nav),
            _ => {}
        }
    }

    fn hints(&self, view: &View) -> Vec<Entry> {
        let pad = self.pad_used;
        let either = |p: Cap, k: &'static str| if pad { p } else { Cap::Key(k) };
        let entry = |cap, what: &str, press| Entry { cap, what: what.to_string(), short: None, press };
        let mut out = vec![
            entry(either(Cap::Key("D-pad"), "Arrows"), "Move", Nav::Right),
            entry(either(Cap::A, "Enter"), "Watch", Nav::Accept),
        ];
        out.push(entry(either(Cap::X, "S"), "Game page", Nav::Saves));
        if let Some(c) = view.cont {
            let mut e = entry(either(Cap::Y, "C"), &format!("Continue {}", c.game.title), Nav::Continue);
            e.short = Some("Continue".to_string());
            out.push(e);
        }
        let settings = match self.waiting {
            Some(1) => "1 device to set up".to_string(),
            Some(n) => format!("{n} devices to set up"),
            None => "Settings".into(),
        };
        out.push(entry(either(Cap::Key("Start"), "Tab"), &settings, Nav::Settings));
        if out.len() < HINTS {
            let back = if self.filter != Filter::All { "All games" } else { "Quit" };
            out.push(entry(either(Cap::B, "Esc"), back, Nav::Back));
        }
        out
    }

    /// What the frame shows.
    fn front_data(&mut self, ctx: &egui::Context, view: &View) -> Front {
        let logo = self.logo(ctx).map(|t| (t.id(), t.size()[0] as f32 / t.size()[1].max(1) as f32));
        let (shown, of) = self.counts();
        let who = match shown == of {
            true => format!("{of} game{}", if of == 1 { "" } else { "s" }),
            false => format!("{shown} of {of} games"),
        };
        let pad = self.pad_used;
        let banner = self.lan_hosts.first().map(|f| {
            let title = romset::games::find(&f.game).map_or_else(|_| f.game.clone(), |g| g.title.to_string());
            format!("{} is hosting {title} · {} to join", f.name, if pad { "View" } else { "J" })
        });
        Front {
            logo,
            tab: 1,
            who,
            banner,
            hints: self.hints(view),
            covered: view.menu_open,
            body: Body::Wall(self.wall_data()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{continuing, games, Rig, SET};
    use super::*;

    /// The Channels launcher over `ids`, drawn headless.
    fn rig(ids: &[&str], recent: &[&str]) -> Rig {
        let mut r = Rig::new(ids, recent);
        r.l.set_style(Style::Channels);
        settle(&mut r);
        r
    }

    fn settle(r: &mut Rig) {
        r.frame(&[], Vec::new());
        r.frame(&[], Vec::new());
        r.actions.clear();
    }

    fn wall(ids: &[&str], recent: &[&str]) -> Rig {
        let mut r = rig(ids, recent);
        r.press(1, Nav::NextGroup);
        r
    }

    fn all_games() -> Vec<&'static str> {
        romset::games::ALL.iter().map(|g| g.id).collect()
    }

    /// The selected game is one the view lists.
    fn focused(r: &Rig) -> bool {
        r.l.index().is_some()
    }

    #[test]
    fn the_wall_moves_by_its_rows_and_stops_at_the_edges() {
        let ids = all_games();
        let mut r = wall(&ids, &[]);
        assert_eq!(r.l.mode, ViewMode::Wall);
        assert!(!r.l.wants_preview(), "the Wall runs no preview");
        let (cols, n) = (r.l.packed.0, r.l.grid.len());
        assert!(cols > 1 && n > cols, "{cols} of {n}");
        r.press(n, Nav::Up).press(n, Nav::Left);
        assert_eq!(r.l.index(), Some(0));
        r.press(n, Nav::Right);
        assert_eq!(r.l.index(), Some(cols - 1), "the row's end, not the next row");
        r.press(1, Nav::Down);
        assert_eq!(r.l.index(), Some((2 * cols - 1).min(n - 1)));
        r.press(n, Nav::Down).press(n, Nav::Right);
        assert_eq!(r.l.index(), Some(n - 1), "a short last row ends the way down and right");
        r.press(1, Nav::Down);
        assert_eq!(r.l.index(), Some(n - 1));
    }

    #[test]
    fn filters_and_views_never_lose_the_focus() {
        let ids = all_games();
        let mut r = wall(&ids, &["vf2"]);
        for _ in 0..r.l.chips.len() * 2 {
            r.press(1, Nav::NextFilter);
            assert!(focused(&r), "{:?}", r.l.filter);
            r.press(1, Nav::Right);
            r.press(1, Nav::PrevGroup);
            assert!(focused(&r) && r.l.mode == ViewMode::Channels, "{:?}", r.l.filter);
            r.press(1, Nav::Right);
            assert!(focused(&r));
            r.press(1, Nav::NextGroup);
            assert!(focused(&r) && r.l.mode == ViewMode::Wall);
        }
        // The game keeps the focus across a filter that has it.
        r.l.set_filter(Filter::All);
        r.l.select_set("srallyc");
        r.l.set_filter(Filter::Kind(romset::Kind::Racing));
        assert_eq!(r.selected(), "srallyc");
        // And coming back from a game the filter does not have shows all.
        r.l.set_games(&games(&ids), &["vf2".to_string()]);
        r.l.select_set("vf2");
        settle(&mut r);
        assert_eq!((r.selected(), r.l.filter), ("vf2", Filter::All));
        assert!(focused(&r));
    }

    #[test]
    fn b_leaves_a_filter_before_it_asks_to_quit() {
        let mut r = wall(&SET, &[]);
        let asked = |r: &Rig| r.actions.iter().filter(|a| matches!(a, Action::AskQuit)).count();
        r.press(1, Nav::NextFilter);
        assert_ne!(r.l.filter, Filter::All);
        r.press(1, Nav::Back);
        assert_eq!((r.l.filter, asked(&r)), (Filter::All, 0));
        r.press(1, Nav::Back);
        assert_eq!(asked(&r), 1);
    }

    #[test]
    fn the_keys_and_the_pad_reach_settings_continue_and_the_other_view() {
        let mut r = wall(&SET, &["stcc"]);
        r.cont = continuing("stcc", Start::Resume);
        r.press(1, Nav::Continue);
        assert_eq!(r.played(), [("stcc".to_string(), Start::Resume)]);
        r.actions.clear();
        r.press(1, Nav::Settings);
        assert!(matches!(r.actions[..], [Action::Settings]));
        r.key(egui::Key::Q);
        assert_eq!(r.l.mode, ViewMode::Channels);
        r.key(egui::Key::E);
        assert_eq!(r.l.mode, ViewMode::Wall);
        r.key(egui::Key::Enter);
        assert_eq!(r.l.mode, ViewMode::Channels);
        // Behind the menu nothing moves.
        let game = r.selected();
        r.menu_open = true;
        r.press(2, Nav::Right);
        assert_eq!(r.selected(), game);
    }

    #[test]
    fn the_hint_bar_has_six_at_most_and_every_tile_can_be_clicked() {
        let mut r = wall(&SET, &["stcc"]);
        r.cont = continuing("stcc", Start::Resume);
        r.frame(&[], Vec::new());
        let view = tests_view(&r);
        assert!(r.l.hints(&view).len() <= HINTS);
        // All of them at 4:3 too, the way back included.
        for size in [r.size, egui::vec2(1024.0, 768.0)] {
            r.size = size;
            r.frame(&[], Vec::new());
            r.frame(&[], Vec::new());
            for what in ["Watch", "Game page", "Settings", "Quit"] {
                assert!(r.l.front.painted(what), "{size:?} {what}");
            }
        }
    }

    fn tests_view(r: &Rig) -> View<'static> {
        View {
            preview: None,
            progress: None,
            no_preview: None,
            resume: None,
            cont: r.cont,
            menu_open: false,
            capturing: false,
            menu_owns_keys: false,
            picture: "",
        }
    }
}
