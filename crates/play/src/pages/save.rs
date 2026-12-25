//! "Save for…" and Undo. The list's places and what each holds come from
//! [`crate::settings::scoped`], which also does the saving; the rows show the
//! values as their own page words them.
//!
//! The screen has no files: what the player chose is left in [`Todo`] for
//! [`Pages::commit`], which the caller runs after [`Pages::show`].

use super::Pages;
use crate::kit::spec::{Control, List, ListItem, OverRow, Row};
use crate::kit::Toast;
use crate::settings::scoped::Saved;
use crate::settings::{GameSettings, Preset, Settings};
use romset::scopes::Scope;
use romset::Cabinet;

/// The toast that carries the Undo button.
pub(super) const UNDO: &str = "undo";
/// The list's "All changed rows" switch.
pub(super) const ALL: &str = "save-all";

/// A place of the list: what it is called, what it holds and who keeps their
/// own.
#[derive(Clone, Debug)]
pub(super) struct Place {
    pub scope: Scope,
    /// In the list ("Driving games (6)").
    pub name: String,
    /// In a sentence ("Driving games (6)", "this game").
    said: String,
    /// What it says of the row's keys, as the files write it.
    holds: Vec<(&'static str, String)>,
    /// How many games under it keep their own, of the row and of every
    /// changed row.
    own: usize,
    own_all: usize,
    wins: bool,
}

/// What a line of the list does.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Line {
    Switch,
    Place(usize),
    Rule,
    Remove,
}

/// The "Save for…" list, open on a row.
pub(super) struct SaveList {
    pub row: String,
    pub name: String,
    pub keys: Vec<&'static str>,
    /// The keys of every row of the page that is marked, and how many rows.
    pub changed: (Vec<&'static str>, usize),
    pub all: bool,
    /// From the live dock: "all" is what was changed in this visit, by name.
    pub visit: Vec<String>,
    /// Where the row is marked, if it is: what "Remove" takes away.
    pub marked: Option<String>,
    /// [`Pages::commit`] looks them up.
    pub places: Option<Vec<Place>>,
    /// Each place's value in the row's words.
    pub worded: Option<Vec<String>>,
}

/// What waits for [`Pages::commit`].
pub(super) enum Todo {
    Save {
        scope: Scope,
        keys: Vec<&'static str>,
        values: Box<GameSettings>,
        /// Every changed row, not the one.
        all: bool,
    },
    /// Take these keys out of `scope` (None: the game's own file).
    Remove {
        scope: Option<Scope>,
        keys: Vec<&'static str>,
        what: String,
    },
    /// One value of the comic look taken back: `values` has the look without
    /// it; `empty`: nothing but what is inherited is left.
    Look {
        values: Box<GameSettings>,
        empty: bool,
    },
    Undo,
}

/// How many games `sets` are: a title's versions count once.
fn titles<'a>(sets: impl Iterator<Item = &'a &'static str>, but: Option<&str>) -> usize {
    let title = |s: &str| romset::games::find(s).ok().map(|g| g.parent.unwrap_or(g.id));
    let but = but.and_then(title);
    let mut all: Vec<&str> = sets.filter_map(|s| title(s)).filter(|t| Some(*t) != but).collect();
    all.sort_unstable();
    all.dedup();
    all.len()
}

/// How many games of `own` keep their own, besides `set`: a title's versions
/// count once, and a version's parent counts.
fn keepers(own: &[&'static str], set: Option<&str>) -> usize {
    let variant = set.is_some_and(|s| romset::games::find(s).is_ok_and(|g| g.parent.is_some()));
    let others = own.iter().filter(|s| Some(**s) != set);
    titles(others, set.filter(|_| !variant))
}

/// The places a row of `keys` can be saved at. With no game: each kind of
/// cabinet (`only`: that one) and every game.
pub(super) fn places(s: &mut Settings, set: Option<&str>, keys: &[&'static str], only: Option<Cabinet>) -> Vec<Place> {
    let chains: Vec<_> = keys.iter().filter_map(|k| s.chain(set, k)).collect();
    let mut out = Vec::new();
    for p in s.places(set, keys) {
        let steps = || chains.iter().filter_map(|c| c.steps.iter().find(|x| x.place.scope == p.scope));
        let holds: Vec<_> = chains
            .iter()
            .filter_map(|c| {
                let step = c.steps.iter().find(|x| x.place.scope == p.scope)?;
                Some((c.key, step.value.clone()?))
            })
            .collect();
        let board = matches!(p.scope, Scope::BoardFamily(_) | Scope::BoardRevision(_));
        match p.scope {
            Scope::Cabinet(c) if set.is_none() && only.is_some_and(|o| o != c) => continue,
            // (A board is a place only once something is kept there.)
            _ if board && holds.is_empty() => continue,
            _ => {}
        }
        let games = titles(p.games.iter(), None);
        let (name, said) = match p.scope {
            Scope::Game(_) => ("This game".to_string(), "this game".to_string()),
            Scope::Default => (format!("Every game ({games})"), format!("every game ({games})")),
            Scope::Cabinet(c) => {
                let n = c.name();
                let mut upper = n.chars();
                let upper: String = upper.next().into_iter().flat_map(char::to_uppercase).chain(upper).collect();
                (format!("{upper} games ({games})"), format!("{n} games ({games})"))
            }
            _ => {
                let first = p.games.first().and_then(|g| romset::games::find(g).ok()).map_or("", |g| g.title);
                let named = format!("{first} and {} more", games.saturating_sub(1));
                let named = if named.chars().count() <= 28 { named } else { format!("Games like this ({games})") };
                (named.clone(), named)
            }
        };
        let own = if matches!(p.scope, Scope::Game(_)) { 0 } else { keepers(&p.own, set) };
        out.push(Place { scope: p.scope, name, said, holds, own, own_all: own, wins: steps().any(|x| x.wins) });
    }
    // With no game, a value for every game is what counts, and the likeliest
    // choice: it comes first.
    if set.is_none() {
        out.sort_by_key(|p| p.scope != Scope::Default);
    }
    out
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

impl SaveList {
    /// `s` with what `place` holds of the row's keys; None if it holds
    /// nothing.
    pub fn held(place: &Place, s: &GameSettings, game: Option<&romset::Game>) -> Option<GameSettings> {
        if place.holds.is_empty() {
            return None;
        }
        let mut v = s.clone();
        for (key, text) in &place.holds {
            match (*key, Preset::parse(text)) {
                ("preset", Some(p)) => v.apply_preset(p, game),
                _ => {
                    v.set(key, text);
                }
            }
        }
        Some(v)
    }

    /// The list, and what each of its lines does. None until the places are
    /// looked up and worded.
    pub fn list(&self) -> Option<(List, Vec<Line>)> {
        let (places, worded) = (self.places.as_ref()?, self.worded.as_ref()?);
        let (mut items, mut lines) = (Vec::new(), Vec::new());
        let n = self.changed.1;
        if n > 1 {
            let name = match self.visit.is_empty() {
                true => format!("All {n} changed rows here"),
                false => format!("All {n} settings changed this visit"),
            };
            items.push(ListItem::Row(OverRow::switch(ALL, &name, ["Off", "On"], self.all as usize)));
            lines.push(Line::Switch);
        }
        for (i, (p, value)) in places.iter().zip(worded).enumerate() {
            // (With the switch on, no one row's value speaks for them all.)
            let value = if self.all && matches!(p.scope, Scope::Game(_)) { "" } else { value.as_str() };
            let value = match if self.all { p.own_all } else { p.own } {
                0 => value.to_string(),
                1 => format!("{value} · 1 keeps its own"),
                n => format!("{value} · {n} keep their own"),
            };
            items.push(ListItem::choice(&p.name, &value, p.wins));
            lines.push(Line::Place(i));
        }
        if let Some(mark) = &self.marked {
            items.push(ListItem::Rule);
            lines.push(Line::Rule);
            let name = match mark.as_str() {
                "This game" => "Remove this game's own setting".to_string(),
                "Games like this" => "Remove the setting for games like this".to_string(),
                other => format!("Remove {}' setting", other.to_lowercase()),
            };
            // (With the switch on, this line is still about one row.)
            // (The dock's switch takes all it names with it.)
            let name = match (self.all, self.visit.is_empty()) {
                (false, _) => name,
                (true, true) => format!("{name} for {}", self.name),
                (true, false) => format!("Remove this game's own {n} settings"),
            };
            items.push(ListItem::choice(&name, "", false));
            lines.push(Line::Remove);
        }
        let mut note = String::new();
        if places.iter().any(|p| (if self.all { p.own_all } else { p.own }) > 0) {
            note = "A game that keeps its own setting is not changed.".into();
        }
        let named = self.visit.join(", ");
        let lead = if self.all && !named.is_empty() {
            if named.chars().count() > 52 {
                format!("{n} settings")
            } else {
                named
            }
        } else if self.keys.contains(&"look_tuning") {
            format!("{}: the whole comic look is saved", self.name)
        } else {
            self.name.clone()
        };
        // (The dock's opens on the first place, under its switch.)
        let start = (self.all && !self.visit.is_empty()).then_some(1);
        Some((List { title: "Save for…".into(), lead, query: None, items, note, start }, lines))
    }

    /// What choosing line `line` asks for, with the settings as they are.
    pub fn save(&self, line: &Line, values: &GameSettings) -> Option<Todo> {
        let Line::Place(i) = line else { return None };
        let scope = self.places.as_ref()?.get(*i)?.scope;
        let keys = if self.all { self.changed.0.clone() } else { self.keys.clone() };
        Some(Todo::Save { scope, keys, values: Box::new(values.clone()), all: self.all })
    }
}

/// What follows "Saved": "for this game." and what else there is to know.
fn saved_text(place: Option<&Place>, saved: &Saved) -> String {
    let mut text = format!("for {}.", place.map_or("this game", |p| p.said.as_str()));
    match place.map_or(0, |p| p.own) {
        0 => {}
        1 => text.push_str(" 1 game keeps its own."),
        n => text.push_str(&format!(" {n} games keep their own.")),
    }
    match saved.refused.len() {
        0 => {}
        1 => text.push_str(" 1 setting can't be kept there."),
        n => text.push_str(&format!(" {n} settings can't be kept there.")),
    }
    if let Some(parent) = saved.follows {
        let title = romset::games::find(parent).ok().map_or(parent, |g| g.title);
        text.push_str(&format!(" This version still follows {title}'s own setting."));
    }
    match saved.speed_changed {
        0 => {}
        1 => text.push_str(" In-between frames or Run-ahead changed in 1 game."),
        n => text.push_str(&format!(" In-between frames or Run-ahead changed in {n} games.")),
    }
    if saved.not_cleared.is_some() {
        text.push_str(" This game's own line could not be cleared.");
    } else if !saved.kept_for.is_empty() {
        let mut names: Vec<String> = saved.kept_for.iter().map(|s| super::place_name(*s)).collect();
        names.dedup();
        text.push_str(&format!(" {} keep their own, and so does this game.", names.join(" and ")));
    } else if !saved.hidden.is_empty() {
        text.push_str(" A closer setting still counts here.");
    }
    text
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
        if let Some(list) = self.save.as_mut().filter(|l| l.places.is_none()) {
            // (Controls with no game is about one kind.)
            let only = (self.section == super::Section::Controls).then_some(super::controls::STAND_IN);
            let mut found = places(settings, set, &list.keys, only);
            if list.changed.1 > 1 {
                let all = places(settings, set, &list.changed.0, only);
                for p in &mut found {
                    p.own_all = all.iter().find(|a| a.scope == p.scope).map_or(p.own, |a| a.own);
                }
            }
            list.places = Some(found);
        }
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
            Todo::Save { scope, keys, values, all } => {
                let place = self.picked.take();
                match settings.save_at(set, scope, &keys, &values, true) {
                    Ok(saved) => {
                        println!("settings      {}: {} (saved)", scope.name(), saved.written.join(", "));
                        let mut place = place;
                        if let Some(p) = place.as_mut().filter(|_| all) {
                            p.own = p.own_all;
                        }
                        if saved.written.is_empty() {
                            self.undo.clear();
                            self.say("Failed:", "nothing can be kept there".into());
                        } else {
                            let text = saved_text(place.as_ref(), &saved);
                            self.undo = vec![saved];
                            self.say("Saved", text);
                        }
                    }
                    Err(e) => {
                        self.undo.clear();
                        self.say("Failed:", format!("settings not saved: {e}"));
                    }
                }
            }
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

#[cfg(test)]
mod text_tests {
    use super::*;

    #[test]
    fn the_toast_names_every_place_in_between_and_a_followed_parent() {
        let mut saved = Saved::default();
        saved.kept_for = vec![Scope::Cabinet(romset::Cabinet::Driving)];
        assert_eq!(saved_text(None, &saved), "for this game. Driving games keep their own, and so does this game.");
        saved.kept_for.push(Scope::BoardRevision(romset::Board::Model2A));
        assert_eq!(
            saved_text(None, &saved),
            "for this game. Driving games and Games like this keep their own, and so does this game."
        );
        saved.kept_for.clear();
        saved.follows = Some("daytona");
        assert_eq!(saved_text(None, &saved), "for this game. This version still follows Daytona USA's own setting.");
        saved.follows = None;
        saved.speed_changed = 4;
        assert_eq!(saved_text(None, &saved), "for this game. In-between frames or Run-ahead changed in 4 games.");
    }
}
