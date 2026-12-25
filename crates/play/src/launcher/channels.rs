//! The Channels launcher: one game's preview over the whole window, and the
//! Wall of every game ([`super::wall`]). The focus is the selected game, so
//! no filter, view or return from a game can lose it. The kit draws both
//! views (`kit::front`).

use super::covers::Want;
use super::*;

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
}
