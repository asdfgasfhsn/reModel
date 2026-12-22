//! Sound: the two boards' levels, and what a link game plays.

use super::{Cx, Did, Out};
use crate::kit::spec::{Control, Row, Slider};
use crate::kit::Value;
use crate::settings::GameSettings;

fn level(id: &str, name: &str, value: f32, range: (f32, f32), help: &str) -> Row {
    let slider = Slider { min: range.0, max: range.1, step: 1.0, value, unit: "dB".into(), ..Slider::default() };
    Row::new(id, name, Control::Slider(slider)).help(help)
}

fn db(out: &mut Out, row: Row, set: fn(&mut GameSettings, f32)) -> crate::kit::spec::Entry {
    out.row(row, move |t, did| {
        if let Did::Set(Value::Number(v)) = did {
            set(t.s, *v);
        }
    })
}

pub(super) fn build(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    // A game without a music board plays everything at one level; with no
    // game, both rows are there for the games that have two.
    let one = view.game.is_some_and(|g| !g.has_music_board());
    let mut rows = Vec::new();
    if one {
        let help = "This game plays its music and effects on one sound chip, so they share a level.";
        rows.push(db(out, level("sfx_db", "Volume", s.sfx_db, (-20.0, 20.0), help), |s, v| s.sfx_db = v));
    } else {
        let help = "The level of the sound board: effects and announcer.";
        rows.push(db(out, level("sfx_db", "Effects", s.sfx_db, (-20.0, 20.0), help), |s, v| s.sfx_db = v));
        let help = "The level of the music board.";
        rows.push(db(out, level("music_db", "Music", s.music_db, (-30.0, 10.0), help), |s, v| s.music_db = v));
    }
    out.group("Volume", rows);
}
