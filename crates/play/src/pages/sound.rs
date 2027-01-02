//! Sound: the two boards' levels, and the menus' sounds.

use super::{Cx, Did, Out};
use crate::kit::spec::{Entry, Row, Slider};
use crate::kit::Value;
use crate::menu::Action;
use crate::settings::GameSettings;

/// The boards' levels.
pub(super) fn build(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let mut level = |id: (&str, &str), keys, value, range: (f32, f32), help: &str, set: fn(&mut GameSettings, f32)| {
        let slider = Slider { min: range.0, max: range.1, step: 1.0, value, unit: "dB".into(), ..Slider::default() };
        out.slider(cx, id, keys, slider, help, move |t, v| set(t.s, v))
    };
    // One level, unless the game on screen has a music board; with no
    // game, the second stands apart under the games that have one. (A
    // Model 3 set has no manifest: it says which it is, `Offers::music`.)
    let music_board = view.offers.music.or(view.game.map(|g| g.has_music_board()));
    if music_board == Some(true) {
        let help = "The level of the sound board: effects and announcer.";
        let effects = level(("sfx_db", "Effects"), &["sfx_db"], s.sfx_db, (-20.0, 20.0), help, |s, v| s.sfx_db = v);
        let help = "The level of the music board.";
        let music = level(("music_db", "Music"), &["music_db"], s.music_db, (-30.0, 10.0), help, |s, v| s.music_db = v);
        return out.group("Volume", vec![effects, music]);
    }
    let help = match music_board {
        Some(_) => "This game plays its music and effects on one sound chip, so they share a level.",
        None => "Everything a game plays. Where a game has a music board, its effects and announcer.",
    };
    let all = level(("sfx_db", "Volume"), &["sfx_db"], s.sfx_db, (-20.0, 20.0), help, |s, v| s.sfx_db = v);
    let music = music_board.is_none().then(|| {
        let help = "The level of the music board. Other games play their music with everything else.";
        level(("music_db", "Music"), &["music_db"], s.music_db, (-30.0, 10.0), help, |s, v| s.music_db = v)
    });
    let mut rows = vec![all];
    if let Some(mut music) = music {
        // (The row says whose it is: most games have no such board.)
        if let Entry::Row(r) = &mut music {
            r.scope_line = Some(two_boards());
        }
        rows.push(music);
    }
    out.group("Volume", rows);
}

/// The titles with a music board, for their row.
fn two_boards() -> String {
    let titles = romset::games::ALL.iter().filter(|g| g.parent.is_none() && g.has_music_board());
    let titles = titles.map(|g| g.title.trim_end_matches(" Championship"));
    titles.collect::<Vec<_>>().join(", ")
}

/// Settings' Sound page: the levels and the menus' own sounds.
pub(super) fn page(cx: &Cx, out: &mut Out) {
    build(cx, out);
    let at = usize::from(cx.view.menu_sounds);
    let row = Row::switch("menu_sounds", "Menu sounds", ["Off", "On"], at)
        .every_game()
        .help("The launcher and the menus answer presses with a short sound. Never during a game.");
    let row = out.row(cx, row, &[], |t, did| {
        if let Did::Set(Value::Index(i)) = did {
            t.actions.push(Action::MenuSounds(*i == 1));
        }
    });
    out.group("Menus", vec![row]);
}
