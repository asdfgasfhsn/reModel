//! A game's Cabinet and Players chapters, and the rows for testing reModel.

use super::{seated, Cx, Did, Out, PLAYERS, PLAYERS_HELP};
use crate::kit::spec::{Entry, Row};
use crate::menu::{Action, View};

/// Its free play setting is one reModel knows.
fn coins(view: &View) -> bool {
    view.game.and_then(|g| crate::link::play_for(g.id)).is_some_and(|p| p.free_play.is_some())
}

/// The Cabinet chapter has a row.
pub(super) fn has_cabinet(view: &View) -> bool {
    view.game.is_some() && !view.running || coins(view)
}

/// The Players chapter has a row.
pub(super) fn has_players(view: &View) -> bool {
    view.game.and_then(|g| crate::link::play_for(g.id)).is_some() || seated(view)
}

/// The rows of the game's own record (`cabset`): none where the game is
/// linked, or its layout is not measured.
fn own_record(cx: &Cx, out: &mut Out, rows: &mut Vec<Entry>) {
    let view = cx.view;
    let Some(game) = view.game.filter(|_| cx.game() && !view.running && view.link.is_none()) else { return };
    let Some(list) = cx.cabinet.rows().filter(|_| cx.cabinet.set() == Some(game.id)) else { return };
    if view.playing.is_some() && cx.cabinet.waits() {
        let help = "Uses the changes now. It ends the game in progress.";
        let row = Row::action("cab-restart", "Restart the game now", "", true).help(help);
        rows.push(out.row(cx, row, &[], |t, did| {
            if matches!(did, Did::Activate) {
                t.actions.push(Action::Reset);
            }
        }));
    }
    if list.is_empty() {
        let help = "The game writes its settings the first time it runs; then they can be changed here.";
        let row = Row::info("cab-none", "Cabinet settings", "After the first run").help(help);
        rows.push(out.row(cx, row, &[], |_, _| {}));
    }
    for (setting, at) in list {
        let id = setting.id;
        let choices = setting.choices().into_iter().map(|c| c.0).enumerate().collect();
        let help = match setting.help {
            "" => romset::games::opsettings::says(game.id, id),
            help => help,
        };
        rows.push(out.pick(cx, (id, setting.name), &[], choices, &at, help, move |t, n| t.cab = Some((id, n))));
    }
}

/// What the cabinet's operator would set.
pub(super) fn cabinet(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let playing = view.playing.is_some();
    let alone = !view.running && view.link.is_none();
    let mut rows = Vec::new();
    own_record(cx, out, &mut rows);
    if coins(view) {
        let list = crate::link::FreePlay::ALL.iter().map(|f| (*f, f.label().to_string())).collect();
        let help = "Free play starts without coins, from the next start. In a network game the host's counts.";
        rows.push(
            out.pick(cx, ("free_play", "Free play"), &["free_play"], list, &s.free_play, help, |t, v| {
                t.s.free_play = v
            }),
        );
    }
    if !view.running {
        let (id, help) = (("operator", "Test menu"), "The arcade's own test menu. It ends the game in progress.");
        rows.push(match () {
            _ if !playing => out.unavailable(cx, id, &[], "Start the game first", help),
            _ if !alone => out.unavailable(cx, id, &[], "Not in link play", help),
            _ => out.row(cx, Row::action(id.0, id.1, "", true).help(help), &[], |t, did| {
                if matches!(did, Did::Activate) {
                    t.actions.push(Action::Operator);
                }
            }),
        });
        let (id, help) = (
            ("factory", "Factory settings"),
            "Erases this game's records, settings and your place in it, and starts it again.",
        );
        rows.push(if !playing {
            out.unavailable(cx, id, &[], "Start the game first", help)
        } else {
            out.row(cx, Row::action(id.0, id.1, "", false).help(help), &[], |t, did| {
                t.ask_factory |= matches!(did, Did::Activate);
            })
        });
        if playing {
            let help = "Starts it again from power on. Its records, settings and save slots are kept.";
            rows.push(out.row(cx, Row::action("reset", "Start the game over", "", true).help(help), &[], |t, did| {
                if matches!(did, Did::Activate) {
                    t.actions.push(Action::Reset);
                }
            }));
        }
    }
    out.group("", rows);
}

/// Who plays, and what a game for two or more machines takes.
pub(super) fn players(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    if seated(view) {
        let alone = view.link.is_none() && view.game.is_some_and(|g| crate::cabinet::cabinet_players(&g.controls) == 1);
        let row = match alone {
            true => {
                Row::link(PLAYERS, "Rumble controller", "").help("Which controller gets the rumble. Every one plays.")
            }
            false => Row::link(PLAYERS, "Players", "").help(PLAYERS_HELP),
        };
        let row = out.row(cx, row, &[], |_, _| {});
        out.group("This cabinet", vec![row]);
    }
    if view.game.and_then(|g| crate::link::play_for(g.id)).is_none() {
        return;
    }
    let mut here = Vec::new();
    // Two machines share a window: over a game, only when two are linked.
    if cx.can_link() && (view.playing.is_none() || view.link == Some(2)) {
        let (id, help) = (("link_layout", "Layout for two"), "How two players share the window.");
        let list = crate::link::Layout::ALL.iter().map(|l| (*l, l.label().to_string())).collect();
        here.push(out.pick(cx, id, &["link_layout"], list, &s.link_layout, help, |t, v| t.s.link_layout = v));
    }
    if cx.can_link() && !cx.playing_alone() {
        let (id, help) = (("link_audio", "Sound in link play"), "Which of the linked machines you hear.");
        let list = crate::link::Audio::ALL.iter().map(|a| (*a, a.label().to_string())).collect();
        here.push(out.pick(cx, id, &["link_audio"], list, &s.link_audio, help, |t, v| t.s.link_audio = v));
        let (id, help) = (
            ("link_pack", "Texture pack in link play"),
            "Which of the split screen's views draw the pack. The game is the same either way.",
        );
        here.push(if !s.pack {
            out.unavailable(cx, id, &["link_pack"], "Texture pack is off", help)
        } else {
            let mut list = crate::link::PackViews::choices(view.link.unwrap_or(4));
            if !list.iter().any(|o| o.0 == s.link_pack) {
                list.push((s.link_pack, format!("Views {}", s.link_pack.name())));
            }
            out.pick(cx, id, &["link_pack"], list, &s.link_pack, help, |t, v| t.s.link_pack = v)
        });
    }
    out.group("On this screen", here);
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
    let delay = out.pick(cx, id, &["net_delay"], list, &(s.net_delay as u32), help, |t, v| t.s.net_delay = v as _);
    out.group("Over a network", vec![delay]);
}

/// The rows for testing reModel, at the foot of System.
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
