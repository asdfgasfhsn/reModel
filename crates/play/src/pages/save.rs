//! A game's row handed back to what it follows, and Undo.
//!
//! The screen has no files: what the player chose is left in [`Todo`] for
//! [`Pages::commit`], which the caller runs after [`Pages::show`].

use super::Pages;
use crate::kit::spec::{Control, Row};
use crate::kit::Toast;
use crate::settings::scoped::Saved;
use crate::settings::{GameSettings, Settings};
use romset::scopes::Scope;

/// The toast that carries the Undo button.
pub(super) const UNDO: &str = "undo";

/// What waits for [`Pages::commit`].
pub(super) enum Todo {
    /// Take these keys out of `scope` (None: the game's own file).
    Remove {
        scope: Option<Scope>,
        keys: Vec<&'static str>,
        what: String,
    },
    /// Keep these values as the game's own.
    Own {
        values: Box<GameSettings>,
        keys: Vec<&'static str>,
    },
    /// One value of the comic look taken back: `values` has the look without
    /// it; `empty`: nothing but what is inherited is left.
    Look {
        values: Box<GameSettings>,
        empty: bool,
    },
    Undo,
}

/// A row's value as it reads.
pub(super) fn value_of(row: &Row) -> String {
    match &row.control {
        Control::Stepper { choices, at } | Control::List { choices, at } => {
            choices.get(*at).cloned().unwrap_or_default()
        }
        Control::Switch { names, at } => names[(*at).min(1)].clone(),
        Control::Presets { cards, at } => cards.get(*at).map(|c| c.title.clone()).unwrap_or_default(),
        Control::Slider(s) => match &s.named_stop {
            Some(n) if s.value <= s.min => n.clone(),
            _ if s.unit.is_empty() => format!("{:.*}", s.decimals, s.value),
            _ if s.unit == "%" => format!("{:.*}%", s.decimals, s.value),
            _ => format!("{:.*} {}", s.decimals, s.value, s.unit),
        },
        Control::Link { value, .. }
        | Control::Info { value }
        | Control::Text { value }
        | Control::Strip { value, .. } => value.clone(),
        Control::Binding { input, .. } => input.clone(),
        Control::Nothing => String::new(),
    }
}

impl Pages {
    /// The screen's own toast, with Undo where there is something to undo.
    fn say(&mut self, word: &str, text: String) {
        let button = (!self.undo.is_empty()).then(|| crate::kit::hints::UNDO.to_string());
        self.undo_of = if word == "Saved" { "the save" } else { "the removal" };
        self.toasts.retain(|t| t.id != UNDO);
        self.toasts.push(Toast { id: UNDO.into(), word: word.into(), text, button });
    }

    /// Settings were taken out: say so, with Undo.
    fn removed(&mut self, saved: Vec<Saved>, what: Option<String>) {
        let what = what.or_else(|| self.removed_text.take()).unwrap_or_else(|| "this game's own setting".into());
        self.undo = saved;
        self.say("Removed", what);
    }

    /// Something else was changed: what was saved before can't be undone.
    pub fn forget_undo(&mut self) {
        self.undo.clear();
        self.toasts.retain(|t| t.id != UNDO);
        self.kit.dismiss(UNDO);
    }

    /// Look up and write what the screen is waiting for, in `settings`, for
    /// the game `set` (None: every game). True if any setting was written:
    /// the caller reads its values again.
    pub fn commit(&mut self, settings: &mut Settings, set: Option<&str>) -> bool {
        // What Controls took out, each where it was set.
        if !self.dropped.is_empty() {
            let (mut done, mut failed) = (Vec::new(), None);
            for (scope, key) in std::mem::take(&mut self.dropped) {
                match settings.inherit_at(set, scope, &[key]) {
                    Ok(saved) => {
                        println!("settings      {}: {key} removed", scope.name());
                        done.push(saved);
                    }
                    Err(e) => failed = Some(e),
                }
            }
            match failed {
                // (Undo takes back what did go, never an earlier save.)
                Some(e) => {
                    self.undo = done;
                    self.say("Failed:", format!("settings not saved: {e}"));
                }
                None if !done.is_empty() => self.removed(done, None),
                None => {}
            }
            self.stale = true;
            return true;
        }
        let Some(todo) = self.todo.take() else { return false };
        match todo {
            Todo::Remove { scope, keys, what } => {
                let Some(scope) = scope.or_else(|| set.and_then(own)) else { return false };
                match settings.inherit_at(set, scope, &keys) {
                    Ok(saved) => {
                        println!("settings      {}: {} removed", scope.name(), saved.written.join(", "));
                        self.removed(vec![saved], Some(what));
                    }
                    Err(e) => {
                        self.undo.clear();
                        self.say("Failed:", format!("settings not saved: {e}"));
                    }
                }
            }
            Todo::Own { values, keys } => {
                let Some(scope) = set.and_then(own) else { return false };
                match settings.save_at(set, scope, &keys, &values, false) {
                    Ok(saved) => {
                        println!("settings      {}: {} (Settings' value)", scope.name(), saved.written.join(", "));
                        self.undo = vec![saved];
                        self.say("Saved", "Settings' value, for this game only".into());
                    }
                    Err(e) => {
                        self.undo.clear();
                        self.say("Failed:", format!("settings not saved: {e}"));
                    }
                }
            }
            Todo::Look { values, empty } => {
                let Some(scope) = set.and_then(own) else { return false };
                let done = if empty {
                    settings.inherit_at(set, scope, &["look_tuning"])
                } else {
                    settings.save_at(set, scope, &["look_tuning"], &values, false)
                };
                match done {
                    Ok(saved) => self.removed(vec![saved], Some("this game's own setting".into())),
                    Err(e) => {
                        self.undo.clear();
                        self.say("Failed:", format!("settings not saved: {e}"));
                    }
                }
            }
            Todo::Undo => {
                let saved = std::mem::take(&mut self.undo);
                let mut left = 0;
                for (i, s) in saved.iter().enumerate().rev() {
                    match settings.undo(s) {
                        Ok(kept) => left += kept.len(),
                        Err(e) => {
                            // What is not undone yet can be tried again.
                            self.undo = saved[..=i].to_vec();
                            self.say("Failed:", format!("not undone: {e}"));
                            self.stale = true;
                            return true;
                        }
                    }
                }
                match left {
                    0 => self.say("Undone", "The settings are as they were.".into()),
                    _ => self.say("Failed:", "not all undone: some were changed since".into()),
                }
            }
        }
        self.stale = true;
        true
    }
}

/// The game's own scope.
fn own(set: &str) -> Option<Scope> {
    romset::games::find(set).ok().map(|g| Scope::Game(g.id))
}
