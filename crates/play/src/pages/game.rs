//! Game: cheats, what a link game starts with, the machine's own menus and
//! the rows for testing reModel.

use super::{Cx, Did, Out};
use crate::kit::spec::Row;
use crate::menu::{Action, Page, Tab};

const NETWORK: &str = "Not in a network game";

pub(super) fn build(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let playing = view.playing.is_some();
    if playing && !view.cheats.is_empty() {
        let on = view.cheats.iter().filter(|c| c.on).count();
        let value = if on == 0 { "Off".to_string() } else { format!("{on} on") };
        let (id, help) = (("cheats", "Cheats"), "This game's cheats.");
        let row = if view.running {
            out.unavailable(cx, id, &[], NETWORK, help)
        } else {
            out.goto(cx, Row::link(id.0, id.1, &value).help(help), Page::Cheats, Tab::Display)
        };
        out.group("Play", vec![row]);
    }
    let mut rows = Vec::new();
    let link = view.game.and_then(|g| crate::link::play_for(g.id));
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
    out.group("Link play", rows);
    if playing {
        let (id, help) = (("operator", "Operator menu"), "The arcade's own test menu. It ends the game in progress.");
        let operator = if view.running || view.link.is_some() {
            out.unavailable(cx, id, &[], "Not in link play", help)
        } else {
            out.row(cx, Row::action(id.0, id.1, "", true).help(help), &[], |t, did| {
                if matches!(did, Did::Activate) {
                    t.actions.push(Action::Operator);
                }
            })
        };
        let (id, help) =
            (("factory", "Factory settings"), "Erases this game's records and settings, and starts it again.");
        let factory = if view.running {
            out.unavailable(cx, id, &[], NETWORK, help)
        } else {
            out.row(cx, Row::action(id.0, id.1, "", false).help(help), &[], |t, did| {
                t.ask_factory |= matches!(did, Did::Activate);
            })
        };
        out.group("Machine", vec![operator, factory]);
    }
    let list = vec![(false, "Native".to_string()), (true, "Game's chip".to_string())];
    let help = "From the next start. Native is faster; the chip runs the game's own program.";
    let geo = out.pick(cx, ("geo", "Geometrizer"), &["geo"], list, &s.geo_chip, help, |t, v| t.s.geo_chip = v);
    let help = "From the next start. Records the art the game shows into its catalogue folder.";
    let catalogue =
        out.switch(cx, ("catalogue", "Catalogue"), &["catalogue"], s.catalogue, help, |t, v| t.s.catalogue = v);
    out.group("For testing", vec![geo, catalogue]);
}
