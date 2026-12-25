//! Sound: the two boards' levels, and what a link game plays.

use super::{Cx, Did, Out};
use crate::kit::spec::{Row, Slider};
use crate::kit::Value;
use crate::menu::Action;
use crate::settings::GameSettings;

pub(super) fn build(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let mut level = |id: (&str, &str), keys, value, range: (f32, f32), help: &str, set: fn(&mut GameSettings, f32)| {
        let slider = Slider { min: range.0, max: range.1, step: 1.0, value, unit: "dB".into(), ..Slider::default() };
        out.slider(cx, id, keys, slider, help, move |t, v| set(t.s, v))
    };
    // A game without a music board plays everything at one level; with no
    // game, both rows are there for the games that have two.
    let rows = if view.game.is_some_and(|g| !g.has_music_board()) {
        let help = "This game plays its music and effects on one sound chip, so they share a level.";
        vec![level(("sfx_db", "Volume"), &["sfx_db"], s.sfx_db, (-20.0, 20.0), help, |s, v| s.sfx_db = v)]
    } else {
        let help = "The level of the sound board: effects and announcer.";
        let effects = level(("sfx_db", "Effects"), &["sfx_db"], s.sfx_db, (-20.0, 20.0), help, |s, v| s.sfx_db = v);
        let help = "The level of the music board.";
        let music = level(("music_db", "Music"), &["music_db"], s.music_db, (-30.0, 10.0), help, |s, v| s.music_db = v);
        vec![effects, music]
    };
    out.group("Volume", rows);
    if let Some(v) = &view.system {
        let at = usize::from(!v.menu_sounds);
        let row = Row::switch("menu_sounds", "Menu sounds", ["On", "Off"], at)
            .every_game()
            .help("The launcher and the menus answer presses with a short sound. Never during a game.");
        let row = out.row(cx, row, &[], |t, did| {
            if let Did::Set(Value::Index(i)) = did {
                t.actions.push(Action::MenuSounds(*i == 0));
            }
        });
        out.group("Menus", vec![row]);
    }
    if cx.can_link() && !cx.playing_alone() {
        let (id, help) = (("link_audio", "Link play sound"), "Which of the linked machines you hear.");
        let list = crate::link::Audio::ALL.iter().map(|a| (*a, a.label().to_string())).collect();
        let row = out.pick(cx, id, &["link_audio"], list, &s.link_audio, help, |t, v| t.s.link_audio = v);
        out.group("Link play", vec![row]);
    }
}
