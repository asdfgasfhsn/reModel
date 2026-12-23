//! Game: the machine's own menus, what a link game starts with and the rows
//! for testing reModel.

use super::{Cx, Did, Out};
use crate::kit::spec::Row;
use crate::menu::{Action, View};

/// The section has more than the rows for testing, or a game to test.
pub(super) fn has_own_rows(view: &View) -> bool {
    view.playing.is_some() || view.game.and_then(|g| crate::link::play_for(g.id)).is_some()
}

pub(super) fn build(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let playing = view.playing.is_some();
    let alone = !view.running && view.link.is_none();
    let link = view.game.and_then(|g| crate::link::play_for(g.id));
    let mut rows = Vec::new();
    if playing && alone {
        let (id, help) = (("operator", "Operator menu"), "The arcade's own test menu. It ends the game in progress.");
        rows.push(out.row(cx, Row::action(id.0, id.1, "", true).help(help), &[], |t, did| {
            if matches!(did, Did::Activate) {
                t.actions.push(Action::Operator);
            }
        }));
    }
    if link.is_some_and(|p| p.free_play.is_some()) {
        let list = crate::link::FreePlay::ALL.iter().map(|f| (*f, f.label().to_string())).collect();
        let help = "Start without coins, from the next start. In a network game the host's counts.";
        rows.push(
            out.pick(cx, ("free_play", "Free play"), &["free_play"], list, &s.free_play, help, |t, v| {
                t.s.free_play = v
            }),
        );
    }
    if link.is_some() {
        let list = (0..=6u32)
            .map(|n| {
                let name = match n {
                    0 => "Automatic".to_string(),
                    1 => "1 frame".to_string(),
                    n => format!("{n} frames"),
                };
                (n, name)
            })
            .collect::<Vec<_>>();
        let help = "For games you host. More frames mean fewer holds and later controls.";
        let id = ("net_delay", "Input delay when hosting");
        rows.push(out.pick(cx, id, &["net_delay"], list, &(s.net_delay as u32), help, |t, v| t.s.net_delay = v as _));
    }
    if playing && !view.running {
        let (id, help) =
            (("factory", "Factory settings"), "Erases this game's records and settings, and starts it again.");
        rows.push(out.row(cx, Row::action(id.0, id.1, "", false).help(help), &[], |t, did| {
            t.ask_factory |= matches!(did, Did::Activate);
        }));
    }
    out.group("Machine", rows);
    testing(cx, out);
}

/// The rows for testing reModel: at the foot of Game, or of System where
/// there is no Game.
pub(super) fn testing(cx: &Cx, out: &mut Out) {
    let s = cx.s;
    let list = vec![(false, "Native".to_string()), (true, "Game's chip".to_string())];
    let help = "From the next start. Native is faster; the chip runs the game's own program.";
    let geo = out.pick(cx, ("geo", "Geometrizer"), &["geo"], list, &s.geo_chip, help, |t, v| t.s.geo_chip = v);
    let help = "From the next start. Records the art the game shows into its catalogue folder.";
    let catalogue =
        out.switch(cx, ("catalogue", "Catalogue"), &["catalogue"], s.catalogue, help, |t, v| t.s.catalogue = v);
    out.group("For testing", vec![geo, catalogue]);
}
