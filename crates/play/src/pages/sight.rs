//! The crosshair reModel draws in light-gun games: its settings, and the row
//! that opens them from each place a player looks for them. Over a game they
//! are a tab of the live dock; elsewhere a page under Picture.

use super::{Cx, Did, Entry, Out};
use crate::kit::spec::{Control, Row, Slider};
use crate::menu::View;
use crate::settings::GameSettings;
use crate::sight::{Colour, Sights, SIZES};

/// The row that opens them.
pub(super) const LINK: &str = "crosshairs";
/// Their page's place among Picture's.
pub(super) const PAGE: usize = 5;

/// Whether a player can aim a crosshair of ours in the game shown (Settings:
/// in some games).
pub(super) fn applies(view: &View) -> bool {
    view.system.is_some() || view.entry().is_some_and(|e| e.controls().stick_aims_gun())
}

/// With players set, a game that draws its own crosshairs gets no others.
fn own(view: &View) -> bool {
    view.system.is_none() && view.players_set && view.entry().is_some_and(|e| e.controls().draws_own_sight())
}

/// The crosshairs to show as a sample, if any are drawn.
pub(super) fn sample(s: &GameSettings, view: &View) -> Option<Sights> {
    Some(s.sights).filter(|s| s.on && !own(view))
}

/// The row that opens the settings, saying what they are. `own`: the game's
/// own crosshairs are used.
pub fn link(name: &str, s: &Sights, own: bool) -> Row {
    let (value, inks) = match (own, s.on) {
        (true, _) => ("The game's own".to_string(), Vec::new()),
        (_, false) => ("Off".into(), Vec::new()),
        (_, true) => (format!("{}%", s.size), s.colours.map(Colour::ink).to_vec()),
    };
    Row::link(LINK, name, &value)
        .swatches(inks)
        .help("The crosshair reModel draws: its size and each player's colour, or none at all.")
}

/// [`link`] on a section's page.
pub(super) fn row(cx: &Cx, out: &mut Out) -> Entry {
    let name = if cx.game() { "Crosshair" } else { "Crosshair in gun games" };
    let row = link(name, &cx.s.sights, own(cx.view));
    out.row(cx, row, &[], |t, did| t.sight |= matches!(did, Did::Activate))
}

/// The settings themselves.
pub(super) fn rows(cx: &Cx, out: &mut Out) -> Vec<Entry> {
    let s = cx.s.sights;
    let why = match () {
        _ if own(cx.view) => Some("The game's own are used"),
        _ if !s.on => Some("Crosshair is off"),
        _ => None,
    };
    let help = "Off suits aiming down the gun itself. A crosshair the game draws is not changed.";
    let on = ("crosshair", "Crosshair");
    let mut rows = vec![if own(cx.view) {
        out.unavailable(cx, on, &["crosshair"], "The game's own are used", help)
    } else {
        out.switch(cx, on, &["crosshair"], s.on, help, |t, v| t.s.sights.on = v)
    }];
    let (id, help) = (("crosshair_size", "Crosshair size"), "Shown here as large as it is in a game.");
    rows.push(match why {
        Some(why) => out.unavailable(cx, id, &["crosshair_size"], why, help),
        None => {
            let slider = Slider {
                min: f32::from(*SIZES.start()),
                max: f32::from(*SIZES.end()),
                step: 25.0,
                value: f32::from(s.size),
                unit: "%".into(),
                ..Slider::default()
            };
            out.slider(cx, id, &["crosshair_size"], slider, help, |t, v| t.s.sights.size = v.round() as u16)
        }
    });
    let players: [(_, super::Keys, _); 2] = [
        (("crosshair_1", "Player 1 colour"), &["crosshair_1"], "The colour of player 1's crosshair and its number."),
        (("crosshair_2", "Player 2 colour"), &["crosshair_2"], "The colour of player 2's crosshair and its number."),
    ];
    for (n, (id, keys, help)) in players.into_iter().enumerate() {
        rows.push(match why {
            Some(why) => out.unavailable(cx, id, keys, why, help),
            None => {
                let at = Colour::ALL.iter().position(|c| *c == s.colours[n]).unwrap_or(0);
                let choices = Colour::ALL.map(|c| c.label().to_string()).to_vec();
                let row = Row::new(id.0, id.1, Control::Stepper { choices, at }).help(help);
                out.row(cx, row.swatches(vec![s.colours[n].ink()]), keys, move |t, did| {
                    let Did::Set(crate::kit::Value::Index(i)) = did else { return };
                    if let Some(c) = Colour::ALL.get(*i) {
                        t.s.sights.colours[n] = *c;
                    }
                })
            }
        });
    }
    rows
}
