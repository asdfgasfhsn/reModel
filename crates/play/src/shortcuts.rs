//! The player's own keys over a game (Esc, F5 to F9, full screen), for both
//! boards: what each does, and when it does nothing. The players ask
//! [`of`] and only carry it out, so a key can't come to mean two things.
//! F10, the wheel's stop, is read before either (`Play::wheel_key`); the
//! pad's are `pad::Hotkey`.

use crate::fullscreen_key;
use winit::keyboard::{KeyCode, ModifiersState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Fullscreen,
    /// Esc with operator mode up: "Done".
    EndOperator,
    /// Opens the menu, or closes it.
    Menu,
    QuickSave,
    /// The menu, if open, closes on a load.
    QuickLoad,
    Steering,
    Overlay,
    /// The menu, if open, closes first.
    Photo,
    /// Esc where a screen over the game takes it itself (through egui), to
    /// go back a step.
    Theirs,
}

/// What is over the game.
#[derive(Clone, Copy, Debug, Default)]
pub struct Over {
    pub menu: bool,
    /// The menu shows a page that takes Esc itself (`Menu::on_pages`).
    pub pages: bool,
    pub players: bool,
    pub operator: bool,
}

/// What `code` does, pressed (not a repeat) with `held`; None: it is the
/// game's.
pub fn of(code: KeyCode, held: ModifiersState, mac: bool, over: Over) -> Option<Shortcut> {
    if fullscreen_key(code, held, mac) {
        return Some(Shortcut::Fullscreen);
    }
    Some(match code {
        KeyCode::Escape if over.players => Shortcut::Theirs,
        KeyCode::Escape if over.operator => Shortcut::EndOperator,
        KeyCode::Escape if over.pages => Shortcut::Theirs,
        KeyCode::Escape => Shortcut::Menu,
        KeyCode::F5 => Shortcut::QuickSave,
        KeyCode::F9 => Shortcut::QuickLoad,
        KeyCode::F6 if !over.menu => Shortcut::Steering,
        KeyCode::F7 if !over.menu => Shortcut::Overlay,
        crate::photo::KEY => Shortcut::Photo,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::code_name;

    const NONE: ModifiersState = ModifiersState::empty();
    const KEYS: [KeyCode; 7] =
        [KeyCode::Escape, KeyCode::F5, KeyCode::F6, KeyCode::F7, KeyCode::F8, KeyCode::F9, KeyCode::F11];

    #[test]
    fn each_key_does_its_own_thing() {
        let over = |menu, pages| Over { menu, pages, ..Over::default() };
        let with = |o: Over| KEYS.map(|k| of(k, NONE, false, o));
        use Shortcut::*;
        let game = [Menu, QuickSave, Steering, Overlay, Photo, QuickLoad, Fullscreen].map(Some);
        assert_eq!(with(over(false, false)), game);
        let menu = [Some(Menu), Some(QuickSave), None, None, Some(Photo), Some(QuickLoad), Some(Fullscreen)];
        assert_eq!(with(over(true, false)), menu);
        // A page of the menu goes back a step by itself.
        assert_eq!(with(over(true, true))[0], Some(Theirs));
        assert_eq!(of(KeyCode::Escape, NONE, false, Over { operator: true, ..Over::default() }), Some(EndOperator));
        let both = Over { operator: true, players: true, ..Over::default() };
        assert_eq!(of(KeyCode::Escape, NONE, false, both), Some(Theirs));
        // A Mac's full screen, whatever is over the game.
        let held = ModifiersState::CONTROL | ModifiersState::SUPER;
        assert_eq!(of(KeyCode::KeyF, held, true, over(true, true)), Some(Fullscreen));
        assert_eq!(of(KeyCode::KeyF, NONE, true, over(false, false)), None, "the game's");
    }

    /// No game can have a key the player takes, and none is kept from games
    /// for nothing.
    #[test]
    fn the_keys_taken_are_the_ones_kept_from_games() {
        let stop = crate::wheel_force::STOP_KEY;
        let mut keys: Vec<&str> = KEYS.iter().chain([&stop]).map(|k| code_name(*k).unwrap_or("?")).collect();
        keys.sort();
        let mut kept = romset::bindings::RESERVED_KEYS.to_vec();
        kept.sort();
        assert_eq!(keys, kept);
    }
}
