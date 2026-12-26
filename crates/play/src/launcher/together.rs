//! The Together place: games hosted on the network, the games that can be
//! hosted, and the games for two on this screen, as three lists to choose
//! from. Choosing opens what the game's panel already offers.

use super::*;
use crate::kit::front::{Column, Together};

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

impl Launcher {
    fn together_rows(&self) -> [Vec<(Target, String, String)>; 3] {
        let mut hosted = Vec::new();
        for (i, f) in self.lan_hosts.iter().enumerate() {
            let title = romset::games::find(&f.game).map_or_else(|_| f.game.clone(), |g| g.title.to_string());
            hosted.push((Target::Join(i), title, format!("{} · {} of {}", f.name, f.players, f.max)));
        }
        let (mut host, mut here) = (Vec::new(), Vec::new());
        for &card in &self.cards {
            let version = library::chosen_version(card, &self.versions_of(card), &self.chosen);
            let split = crate::link::play_for(version.id).map(crate::link::max_players);
            if let Some(machines) = crate::link::title_machines(card.id).filter(|_| split.is_some()) {
                host.push((
                    Target::Host(card),
                    card.title.to_string(),
                    match machines {
                        2 => "2 machines".to_string(),
                        n => format!("2 to {n} machines"),
                    },
                ));
            }
            if crate::seats::cabinet_players(&version.controls) > 1 {
                here.push((Target::Cabinet(card), card.title.to_string(), "One cabinet".to_string()));
            } else if split.is_some() {
                here.push((Target::Split(card), card.title.to_string(), "Split screen".to_string()));
            }
        }
        host.sort_by(|a, b| a.1.cmp(&b.1));
        here.sort_by(|a, b| a.1.cmp(&b.1));
        [hosted, host, here]
    }

    /// Where the focus is: the row last gone to, or the nearest there is.
    pub(super) fn together_cursor(&self) -> (usize, usize) {
        let lens = self.together_rows().map(|c| c.len());
        let (col, row) = self.together_at;
        let col = if lens[col.min(2)] > 0 { col.min(2) } else { lens.iter().position(|&n| n > 0).unwrap_or(0) };
        (col, row.min(lens[col].saturating_sub(1)))
    }

    /// A direction in the lists. Left and right pass over an empty one.
    pub(super) fn together_move(&mut self, nav: Nav) {
        let lens = self.together_rows().map(|c| c.len());
        let (mut col, mut row) = self.together_cursor();
        match nav {
            Nav::Up => row = row.saturating_sub(1),
            Nav::Down => row = (row + 1).min(lens[col].saturating_sub(1)),
            Nav::Left => col = (0..col).rev().find(|&c| lens[c] > 0).unwrap_or(col),
            Nav::Right => col = (col + 1..3).find(|&c| lens[c] > 0).unwrap_or(col),
            _ => return,
        }
        self.together_at = (col, row.min(lens[col].saturating_sub(1)));
    }

    /// Choose the row `at`: a join, a game's panel, or the Players screen.
    pub(super) fn together_choose(&mut self, at: (usize, usize), view: &View, actions: &mut Vec<Action>) {
        let Some(&(target, ..)) = self.together_rows().get(at.0).and_then(|c| c.get(at.1)) else { return };
        self.together_at = at;
        match target {
            Target::Join(i) => self.join_found(i, actions),
            Target::Host(card) | Target::Split(card) => {
                self.select(card);
                self.filter_gives_way();
                self.open_page(page::Level::Together, false);
                let row = if matches!(target, Target::Host(_)) { "host" } else { "players2" };
                if let Some(page) = &mut self.page {
                    page.want(page::Level::Together, row);
                }
            }
            Target::Cabinet(card) => {
                self.select(card);
                self.filter_gives_way();
                self.apply(Click::Players, view, actions);
            }
        }
    }

    pub(super) fn together_data(&self) -> Together {
        let mut rows = self.together_rows().into_iter().map(|c| c.into_iter().map(|(_, a, b)| (a, b)).collect());
        let mut column = |title, empty: &[&'static str]| Column {
            title,
            rows: rows.next().unwrap_or_default(),
            empty: empty.to_vec(),
        };
        Together {
            columns: [
                column("Join a game", &["Nobody is hosting on your network yet.", "Host one from the next list."]),
                column("Host a game", &["None of your games link over a network."]),
                column("Two on this screen", &["None of your games take two here."]),
            ],
            at: self.together_cursor(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{games, Rig};
    use super::*;

    #[test]
    fn together_lists_what_can_be_played_and_choosing_opens_it() {
        let mut r = Rig::new(&[], &[]);
        r.l.set_style(Style::Channels);
        r.l.set_games(&games(&["daytona", "vf2"]), &[]);
        r.l.open_together();
        r.press(1, Nav::Down);
        let data = r.l.together_data();
        let names = |c: usize| data.columns[c].rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>();
        assert!(names(0).is_empty(), "nobody hosts in a test");
        assert_eq!(names(1).len(), 1, "Daytona links");
        assert_eq!(names(2).len(), 2, "Daytona split, Virtua Fighter 2 on one cabinet");
        assert_eq!(data.at.0, 1, "the focus passes over the empty list");
        r.press(1, Nav::Accept);
        assert_eq!(r.l.page.as_ref().map(|p| p.level), Some(page::Level::Together), "host: the game's panel");
        r.press(1, Nav::Back).press(1, Nav::Back);
        assert!(r.l.page.is_none());
        assert_eq!(r.l.section(), Section::Together);
        r.press(1, Nav::Right).press(1, Nav::Down).press(1, Nav::Accept);
        assert!(
            r.actions.iter().any(|a| matches!(a, Action::Players { set, link: None } if set == "vf2")),
            "one cabinet: the Players screen"
        );
    }
}
