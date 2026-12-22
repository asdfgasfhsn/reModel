//! Settings kept at a chosen scope: where a value comes from, saving it for
//! this game, a kind of cabinet, a board or every game, and going back to
//! what is inherited. (No page uses it yet.)
#![allow(dead_code)]

use super::{key_class, scope_takes, GameSettings, Layer, Preset, Settings, Source, KEYS, PRESET_KEYS};
use romset::scopes::{self, Scope};
use romset::{Board, Game};
use std::sync::OnceLock;

/// A scope as plain facts. `label` is a plain wording of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub scope: Scope,
    pub label: String,
    /// The boards it is about ("Model 2A"); none if it is not a board's.
    pub boards: Vec<&'static str>,
    /// Every set it covers, variants too, whether or not its ROMs are there.
    pub games: Vec<&'static str>,
    /// Those of them whose own file sets one of the keys asked about, itself
    /// or by a picture style: what is saved here does not reach them. (A
    /// variant that still reads its parent's file goes with its parent.)
    pub own: Vec<&'static str>,
}

/// One place a key can be kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub place: Place,
    /// This key can be set here.
    pub accepts: bool,
    /// What it says here; None: nothing.
    pub value: Option<String>,
    /// It says so by this picture style, not by a line of the key's own.
    pub from_preset: Option<Preset>,
    /// The game plays with this one.
    pub wins: bool,
}

/// Everything there is to say of one key.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pub key: &'static str,
    /// The most specific first. With no game: every kind of cabinet and
    /// board, then every game.
    pub steps: Vec<Step>,
    pub built_in: String,
    pub command_line: Option<String>,
    /// What the game plays with (with no game: one that nothing else is set for).
    pub value: String,
    pub source: Source,
}

/// What a save did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub written: Vec<&'static str>,
    /// Asked for, and not a key this scope takes.
    pub refused: Vec<&'static str>,
    /// Saved, but the game still plays with what this says.
    pub hidden: Vec<(&'static str, Source)>,
    /// It was saved, and the game's own lines could not be cleared: why.
    pub not_cleared: Option<String>,
    /// What each file that was changed held for the keys that changed.
    pub before: Vec<(Scope, &'static str, Option<String>)>,
    /// The command line's values this ended.
    cli: Layer,
    /// The game had no file of its own before (a variant's).
    made: bool,
}

fn every_game() -> &'static [&'static Game] {
    static ALL: OnceLock<Vec<&'static Game>> = OnceLock::new();
    ALL.get_or_init(|| {
        let ids = romset::games::ALL.iter().map(|g| g.id).chain(romset::variants::all().iter().map(|v| v.id));
        ids.filter_map(|id| romset::games::find(id).ok()).collect()
    })
}

fn game(set: Option<&str>) -> Result<Option<&'static Game>, String> {
    set.map(|s| romset::games::find(s).map_err(|e| e.to_string())).transpose()
}

fn source(scope: Scope) -> Source {
    match scope {
        Scope::Default => Source::AllGames,
        Scope::BoardFamily(_) => Source::BoardFamily,
        Scope::BoardRevision(_) => Source::BoardRevision,
        Scope::Cabinet(_) => Source::Cabinet,
        Scope::Game(_) => Source::Game,
    }
}

fn takes(scope: Scope, key: &str) -> bool {
    scope_takes(source(scope), key)
}

/// The scopes `game` is in, or with none every one but a game's.
fn all_scopes(game: Option<&'static Game>) -> Vec<Scope> {
    if let Some(g) = game {
        return scopes::chain(g);
    }
    let mut v: Vec<Scope> = Vec::new();
    let chains: Vec<_> = every_game().iter().map(|g| scopes::chain(g)).collect();
    for kind in [
        |s: &Scope| matches!(s, Scope::Cabinet(_)),
        |s: &Scope| matches!(s, Scope::BoardRevision(_)),
        |s: &Scope| matches!(s, Scope::BoardFamily(_)),
        |s: &Scope| matches!(s, Scope::Default),
    ] {
        for s in chains.iter().flatten().filter(|s| kind(s)) {
            if !v.contains(s) {
                v.push(*s);
            }
        }
    }
    v
}

fn place(scope: Scope) -> Place {
    let covers = |g: &&'static Game| match scope {
        Scope::Game(id) => g.id == id,
        s => scopes::chain(g).contains(&s),
    };
    let games: Vec<&'static Game> = every_game().iter().copied().filter(covers).collect();
    let mut boards: Vec<Board> = Vec::new();
    if matches!(scope, Scope::BoardFamily(_) | Scope::BoardRevision(_)) {
        for g in &games {
            if g.board.slug().is_some() && !boards.contains(&g.board) {
                boards.push(g.board);
            }
        }
        boards.sort_by_key(|b| b.name());
    }
    let label = match scope {
        Scope::Game(_) => "This game".to_string(),
        Scope::Cabinet(c) => format!("{} games", c.name()),
        Scope::BoardRevision(Board::Model2) => "Original Model 2 games".into(),
        Scope::BoardRevision(b) => format!("{} games", b.name()),
        Scope::BoardFamily(f) => format!("All {} boards", f.name()),
        Scope::Default => "Every game".into(),
    };
    Place {
        scope,
        label,
        boards: boards.iter().map(|b| b.name()).collect(),
        games: games.iter().map(|g| g.id).collect(),
        own: Vec::new(),
    }
}

/// What picture style `p` sets.
fn style(p: Preset, game: Option<&Game>) -> GameSettings {
    let mut v = GameSettings::default();
    v.apply_preset(p, game);
    v
}

/// What a layer says of `key`: by a line of its own, or by its picture style.
fn says(layer: &Layer, key: &str, game: Option<&Game>) -> Option<(String, Option<Preset>)> {
    if let Some(v) = layer.get(key) {
        return Some((v.clone(), None));
    }
    let p = layer.get("preset").and_then(|p| Preset::parse(p)).filter(|p| *p != Preset::Custom)?;
    PRESET_KEYS.contains(&key).then(|| (style(p, game).get(key), Some(p)))
}

/// Drop `keys` from a layer: a picture style with the rows kept beside it.
fn drop_keys(layer: &mut Layer, keys: &[&'static str]) {
    let style = keys.contains(&"preset");
    layer.retain(|k, _| !keys.contains(&k.as_str()) && !(style && PRESET_KEYS.contains(&k.as_str())));
}

impl Settings {
    /// Where `key` is set for a game, and which of them it plays with. None
    /// if it is not a game setting (or there is no such game).
    pub fn chain(&mut self, set: Option<&str>, key: &str) -> Option<Chain> {
        let key = *KEYS.iter().find(|k| **k == key)?;
        let game = game(set).ok()?;
        // ("" is in no scope but the default one.)
        let (value, sources) = self.resolve(set.unwrap_or(""));
        let source_now = sources[KEYS.iter().position(|k| *k == key)?];
        let step = |s: &mut Settings, scope: Scope| {
            let said = says(&s.layer_at(scope), key, game);
            Step {
                place: s.place(scope, &[key]),
                accepts: takes(scope, key),
                from_preset: said.as_ref().and_then(|v| v.1),
                value: said.map(|v| v.0),
                wins: source(scope) == source_now,
            }
        };
        let steps = all_scopes(game).into_iter().map(|s| step(self, s)).collect();
        let command_line = says(&self.cli, key, game).map(|v| v.0);
        let built_in = GameSettings::default().get(key);
        Some(Chain { key, steps, built_in, command_line, value: value.get(key), source: source_now })
    }

    /// The scopes that take at least one of `keys`, the most specific first.
    pub fn places(&mut self, set: Option<&str>, keys: &[&str]) -> Vec<Place> {
        let Ok(game) = game(set) else { return Vec::new() };
        let scopes = all_scopes(game).into_iter().filter(|s| keys.iter().any(|k| takes(*s, k)));
        scopes.map(|s| self.place(s, keys)).collect()
    }

    fn place(&mut self, scope: Scope, keys: &[&str]) -> Place {
        let mut p = place(scope);
        let reads_parents = |s: &Settings, id: &str| super::parent_of(id).is_some() && !s.game_file(id).exists();
        let sets = |s: &mut Settings, id: &str| {
            let (own, game) = (s.game_layer(id).clone(), romset::games::find(id).ok());
            keys.iter().any(|k| says(&own, k, game).is_some())
        };
        p.own = p.games.iter().copied().filter(|id| !reads_parents(self, id) && sets(self, id)).collect();
        p
    }

    /// Keep `from`'s values of `keys` at `scope`, whether or not they are
    /// what is inherited there. A picture style takes the place of the rows
    /// kept beside the old one: with it only the rows that differ from it are
    /// kept (Custom: all). `clear_narrower`: this game's own lines for those
    /// keys go, so that it plays with what was saved unless a scope between
    /// says otherwise ([`Saved::hidden`]). An error means nothing changed.
    pub fn save_at(
        &mut self,
        set: Option<&str>,
        scope: Scope,
        keys: &[&str],
        from: &GameSettings,
        clear_narrower: bool,
    ) -> Result<Saved, String> {
        let game = game(set)?;
        let (keys, refused) = keys_for(game, scope, keys)?;
        let mut out = Saved { refused, made: self.no_file(set), ..Saved::default() };
        if keys.is_empty() {
            return Ok(out);
        }
        let was = self.layer_at(scope);
        let mut now = was.clone();
        drop_keys(&mut now, &keys);
        let styled = keys.contains(&"preset");
        let like = style(from.preset, game);
        for k in KEYS {
            let row = styled && PRESET_KEYS.contains(&k);
            let differs = from.preset == Preset::Custom || from.get(k) != like.get(k);
            if if row { differs } else { keys.contains(&k) } {
                now.insert(k.to_string(), from.get(k));
            }
        }
        // The wider file first: a failure between the two loses nothing.
        self.put(scope, now.clone())?;
        note(&mut out.before, scope, &was, &now);
        if let Some(g) = game.filter(|_| clear_narrower && !matches!(scope, Scope::Game(_))) {
            let own = self.layer_at(Scope::Game(g.id));
            let mut rest = own.clone();
            drop_keys(&mut rest, &keys);
            if rest != own {
                match self.put(Scope::Game(g.id), rest.clone()) {
                    Ok(()) => note(&mut out.before, Scope::Game(g.id), &own, &rest),
                    Err(e) => out.not_cleared = Some(e),
                }
            }
        }
        out.cli = self.cli.clone();
        drop_keys(&mut self.cli, &keys);
        out.cli.retain(|k, _| !self.cli.contains_key(k));
        if let Some(g) = game {
            let sources = self.resolve(g.id).1;
            let of = |k: &'static str| (k, sources[KEYS.iter().position(|x| *x == k).expect("one of them")]);
            out.hidden = keys.iter().map(|k| of(k)).filter(|h| h.1 != source(scope)).collect();
        }
        out.written = keys;
        Ok(out)
    }

    /// Say nothing of `keys` at `scope` any more: what lies under it counts.
    pub fn inherit_at(&mut self, set: Option<&str>, scope: Scope, keys: &[&str]) -> Result<Saved, String> {
        let (keys, refused) = keys_for(game(set)?, scope, keys)?;
        let mut out = Saved { refused, made: self.no_file(set), ..Saved::default() };
        let was = self.layer_at(scope);
        let mut now = was.clone();
        drop_keys(&mut now, &keys);
        if now != was {
            self.put(scope, now.clone())?;
            note(&mut out.before, scope, &was, &now);
        }
        out.written = keys;
        Ok(out)
    }

    /// Put back what a save changed (and nothing else changed since). The
    /// game's own lines come first, so that a failure between the two leaves
    /// the game as it was. An error can leave the wider scope as saved.
    pub fn undo(&mut self, saved: &Saved) -> Result<(), String> {
        let mut scopes: Vec<Scope> = Vec::new();
        for (s, ..) in saved.before.iter().rev() {
            if !scopes.contains(s) {
                scopes.push(*s);
            }
        }
        for scope in scopes {
            let mut l = self.layer_at(scope);
            for (_, k, v) in saved.before.iter().filter(|b| b.0 == scope) {
                match v {
                    Some(v) => drop(l.insert(k.to_string(), v.clone())),
                    None => drop(l.remove(*k)),
                }
            }
            self.put(scope, l.clone())?;
            // A variant that had no file reads its parent's again.
            if let Scope::Game(id) = scope {
                let file = self.game_file(id);
                if saved.made && !self.no_write && self.parents(id).is_some_and(|p| p == l) && file.exists() {
                    std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                    self.games.remove(id);
                }
            }
        }
        self.cli.extend(saved.cli.clone());
        Ok(())
    }

    /// What the parent of variant `id` has of its own.
    fn parents(&mut self, id: &str) -> Option<Layer> {
        super::parent_of(id).map(|p| self.game_layer(p).clone())
    }

    fn no_file(&self, set: Option<&str>) -> bool {
        set.is_some_and(|s| !self.game_file(s).exists())
    }

    fn layer_at(&mut self, scope: Scope) -> Layer {
        match scope {
            Scope::Default => self.defaults.clone(),
            Scope::Game(id) => self.game_layer(id).clone(),
            s => self.scope_layer(&s.name(), source(s)),
        }
    }

    /// Make `now` a scope's settings, in its file and then here.
    fn put(&mut self, scope: Scope, now: Layer) -> Result<(), String> {
        let text = |e: std::io::Error| e.to_string();
        match scope {
            Scope::Default => {
                let was = std::mem::replace(&mut self.defaults, now);
                self.try_save().map_err(|e| {
                    self.defaults = was;
                    text(e)
                })?;
            }
            Scope::Game(id) => {
                self.try_save_game(id, &now).map_err(text)?;
                self.games.insert(id.to_string(), now);
            }
            s => {
                let name = s.name();
                if !self.no_write {
                    let head = format!("# remodel-play settings for {name}");
                    let rows: String = now.iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
                    let whole = format!("{head} (every game in it that sets nothing of its own)\n{rows}");
                    let file = self.scope_file(&name);
                    self.kept.write(&file, &now, &whole, |l| l.starts_with(&head), None).map_err(text)?;
                }
                self.scopes.insert(name, now);
            }
        }
        Ok(())
    }
}

/// `keys` as game settings: those `scope` takes, and the others.
#[allow(clippy::type_complexity)]
fn keys_for(
    game: Option<&'static Game>,
    scope: Scope,
    keys: &[&str],
) -> Result<(Vec<&'static str>, Vec<&'static str>), String> {
    if !all_scopes(game).contains(&scope) {
        return Err(format!("{} is not a place {} has", scope.name(), game.map_or("no game", |g| g.id)));
    }
    if let Some(k) = keys.iter().find(|k| key_class(k).is_none()) {
        return Err(format!("{k} is not a game setting"));
    }
    Ok(KEYS.iter().filter(|k| keys.contains(k)).partition(|k| takes(scope, k)))
}

/// What `was` held of the keys that are another in `now`.
fn note(to: &mut Vec<(Scope, &'static str, Option<String>)>, scope: Scope, was: &Layer, now: &Layer) {
    let changed = KEYS.iter().filter(|k| was.get(**k) != now.get(**k));
    to.extend(changed.map(|k| (scope, *k, was.get(*k).cloned())));
}

#[cfg(test)]
mod tests {
    use super::super::tests::{folder, kept_in};
    use super::*;
    use romset::{BoardFamily, Cabinet};
    use std::path::Path;

    const DAYTONA: Option<&str> = Some("daytona");
    const DRIVING: Scope = Scope::Cabinet(Cabinet::Driving);
    const FAMILY: Scope = Scope::BoardFamily(BoardFamily::Model2);

    fn with(pairs: &[(&str, &str)]) -> GameSettings {
        let mut v = GameSettings::default();
        pairs.iter().for_each(|(k, x)| assert!(v.set(k, x), "{k} = {x}"));
        v
    }

    fn text(d: &Path, f: &str) -> String {
        std::fs::read_to_string(d.join(f)).unwrap_or_default()
    }

    #[test]
    fn a_value_is_kept_where_it_was_saved_and_the_chain_says_which_wins() {
        let d = folder("scoped-chain");
        let mut s = kept_in(&d);
        let built_in = GameSettings::default().get("sfx_db");
        // The same as what is inherited: kept, since the place was named.
        let r = s.save_at(DAYTONA, DRIVING, &["sfx_db"], &GameSettings::default(), true).unwrap();
        assert_eq!((r.written.as_slice(), r.hidden.len()), (&["sfx_db"][..], 0));
        assert!(text(&d, "scopes/kind-driving.txt").ends_with(&format!("sfx_db = {built_in}\n")));
        s.save_at(DAYTONA, Scope::Game("daytona"), &["sfx_db"], &with(&[("sfx_db", "4")]), true).unwrap();
        // Every game: this game's own line goes, the kind's still wins.
        let r = s.save_at(DAYTONA, Scope::Default, &["sfx_db"], &with(&[("sfx_db", "6")]), true).unwrap();
        assert_eq!(r.hidden, [("sfx_db", Source::Cabinet)]);
        assert!(!d.join("daytona/settings.txt").exists());
        // The same as read from the files.
        for mut s in [s.clone(), kept_in(&d)] {
            let c = s.chain(DAYTONA, "sfx_db").unwrap();
            let steps: Vec<_> = c.steps.iter().map(|x| (x.place.scope.name(), x.value.as_deref(), x.wins)).collect();
            let want = [
                ("daytona", None, false),
                ("kind-driving", Some(built_in.as_str()), true),
                ("board-model2-original", None, false),
                ("board-model2", None, false),
                ("default", Some("6"), false),
            ];
            assert_eq!(steps, want.map(|w| (w.0.to_string(), w.1, w.2)));
            assert_eq!((c.value.as_str(), c.source), (built_in.as_str(), Source::Cabinet));
        }
        let r = s.inherit_at(DAYTONA, DRIVING, &["sfx_db"]).unwrap();
        assert_eq!(r.before, [(DRIVING, "sfx_db", Some(built_in))]);
        assert!(!d.join("scopes/kind-driving.txt").exists(), "nothing left in it");
        assert_eq!(s.resolve("daytona").0.get("sfx_db"), "6");
        assert!(s.chain(DAYTONA, "vrr").is_none() && s.chain(Some("nope"), "aa").is_none());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_board_takes_no_control_panel_key() {
        let mut s = Settings { no_write: true, ..Settings::default() };
        let keys = ["steer_lock", "sfx_db"];
        let r = s.save_at(DAYTONA, FAMILY, &keys, &with(&[("sfx_db", "4")]), true).unwrap();
        assert_eq!((r.written.as_slice(), r.refused.as_slice()), (&["sfx_db"][..], &["steer_lock"][..]));
        let c = s.chain(DAYTONA, "steer_lock").unwrap();
        assert_eq!(c.steps.iter().map(|x| x.accepts).collect::<Vec<_>>(), [true, true, false, false, true]);
        assert_eq!(s.places(DAYTONA, &["steer_lock"]).len(), 3);
        assert_eq!(s.places(DAYTONA, &keys).len(), 5);
        assert!(s.save_at(DAYTONA, Scope::Cabinet(Cabinet::Gun), &keys, &with(&[]), true).is_err(), "not its kind");
        assert!(s.save_at(DAYTONA, DRIVING, &["vrr"], &with(&[]), true).is_err());
    }

    #[test]
    fn with_no_game_every_kind_and_board_is_offered() {
        let mut s = Settings { no_write: true, ..Settings::default() };
        let v = s.places(None, &["sfx_db"]);
        assert!(!v.iter().any(|p| matches!(p.scope, Scope::Game(_))));
        assert_eq!(v.last().map(|p| (p.scope, p.label.as_str())), Some((Scope::Default, "Every game")));
        let all = v.last().unwrap().games.len();
        assert_eq!(all, romset::games::ALL.len() + romset::variants::all().len());
        let sum = |f: fn(&Scope) -> bool| v.iter().filter(|p| f(&p.scope)).map(|p| p.games.len()).sum::<usize>();
        assert_eq!(sum(|s| matches!(s, Scope::Cabinet(_))), all, "each game has one kind");
        let family = v.iter().find(|p| p.scope == FAMILY).unwrap();
        assert_eq!(family.boards, ["Model 2", "Model 2A", "Model 2B", "Model 2C"]);
        let driving = v.iter().find(|p| p.scope == DRIVING).unwrap();
        assert!(driving.games.contains(&"daytona") && !driving.games.contains(&"vf2") && driving.boards.is_empty());
        s.save_at(None, DRIVING, &["sfx_db"], &with(&[("sfx_db", "4")]), true).unwrap();
        assert_eq!(s.resolve("daytona").0.get("sfx_db"), "4");
        assert_ne!(s.resolve("vf2").0.get("sfx_db"), "4");
        let c = s.chain(None, "sfx_db").unwrap();
        assert_eq!((c.source, c.steps.iter().filter(|x| x.value.is_some()).count()), (Source::Default, 1));
        assert!(s.save_at(None, Scope::Game("daytona"), &["sfx_db"], &with(&[]), true).is_err());
    }

    #[test]
    fn a_place_says_which_of_its_games_keep_their_own() {
        let d = folder("scoped-own");
        for (set, text) in [("daytona", "aa = 8\n"), ("srallyc", "preset = crt\n"), ("vf2", "aa = 0\n")] {
            std::fs::create_dir_all(d.join(set)).unwrap();
            std::fs::write(d.join(set).join("settings.txt"), text).unwrap();
        }
        let mut s = kept_in(&d);
        let own = |s: &mut Settings, scope: Scope, keys: &[&str]| {
            let mut v = s.places(None, keys).into_iter().find(|p| p.scope == scope).unwrap().own;
            v.sort();
            v
        };
        assert_eq!(own(&mut s, DRIVING, &["aa"]), ["daytona", "srallyc"], "its style sets it too");
        assert_eq!(own(&mut s, Scope::Default, &["aa", "sfx_db"]), ["daytona", "srallyc", "vf2"]);
        assert!(own(&mut s, Scope::Default, &["sfx_db"]).is_empty());
        let r = s.save_at(DAYTONA, DRIVING, &["aa"], &with(&[("aa", "4")]), true).unwrap();
        assert!(r.hidden.is_empty());
        assert_eq!(own(&mut s, DRIVING, &["aa"]), ["srallyc"], "the others keep theirs");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_picture_style_replaces_the_rows_beside_the_old_one() {
        let mut s = Settings { no_write: true, ..Settings::default() };
        let game = romset::games::find("daytona").ok();
        let mut v = GameSettings::default();
        v.apply_preset(Preset::Crt, game);
        let crt = v.clone();
        s.save_at(DAYTONA, DRIVING, &["aa"], &with(&[("aa", "8")]), true).unwrap();
        v.smooth = !v.smooth;
        let r = s.save_at(DAYTONA, DRIVING, &["preset"], &v, true).unwrap();
        let l = s.layer_at(DRIVING);
        assert_eq!(l.keys().collect::<Vec<_>>(), ["preset", "smooth"], "only what differs from the style");
        assert_eq!((r.hidden.len(), s.resolve("daytona").0.preset), (0, Preset::Crt));
        let c = s.chain(DAYTONA, "crt").unwrap();
        assert_eq!((c.steps[1].from_preset, c.steps[1].value.clone()), (Some(Preset::Crt), Some(crt.get("crt"))));
        v.preset = Preset::Custom;
        s.save_at(DAYTONA, DRIVING, &["preset"], &v, true).unwrap();
        assert_eq!(s.layer_at(DRIVING).len(), 1 + PRESET_KEYS.len(), "Custom keeps them all");
    }

    #[test]
    fn one_undo_puts_everything_back() {
        let d = folder("scoped-undo");
        std::fs::create_dir_all(d.join("daytona")).unwrap();
        std::fs::write(d.join("daytona/settings.txt"), "# mine\naa = 0\nsfx_db = 4\n").unwrap();
        std::fs::write(d.join("play-settings.txt"), "rom = x\naa = 4\n").unwrap();
        let mut s = kept_in(&d);
        s.cli.insert("aa".into(), "4".into());
        let was = s.resolve("daytona");
        let r = s.save_at(DAYTONA, Scope::Default, &["aa"], &with(&[("aa", "8")]), true).unwrap();
        assert_eq!(text(&d, "daytona/settings.txt"), "# mine\nsfx_db = 4\n");
        assert_eq!(text(&d, "play-settings.txt"), "rom = x\naa = 8\n");
        assert_eq!((s.resolve("daytona").0.get("aa"), r.hidden.len()), ("8".into(), 0));
        s.undo(&r).unwrap();
        assert_eq!(s.resolve("daytona"), was);
        assert_eq!(text(&d, "daytona/settings.txt"), "# mine\nsfx_db = 4\naa = 0\n");
        assert_eq!(text(&d, "play-settings.txt"), "rom = x\naa = 4\n");
        // A variant that reads its parent's file does so again.
        let set = romset::variants::all().iter().find(|v| super::super::parent_of(v.id) == Some("daytona")).unwrap().id;
        let was = s.resolve(set);
        for scope in [Scope::Game(set), Scope::Default] {
            let r = s.save_at(Some(set), scope, &["aa"], &with(&[("aa", "8")]), true).unwrap();
            assert!(text(&d, &format!("{set}/settings.txt")).contains("sfx_db = 4"), "its parent's, from now its own");
            s.undo(&r).unwrap();
            assert!(!d.join(set).join("settings.txt").exists());
            assert_eq!(s.resolve(set), was);
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A folder where a file should be: it can't be read or written.
    #[test]
    fn a_failed_write_changes_nothing_or_says_what_it_did() {
        let d = folder("scoped-fail");
        let mut s = kept_in(&d);
        s.save_at(DAYTONA, Scope::Game("daytona"), &["aa"], &with(&[("aa", "0")]), true).unwrap();
        std::fs::create_dir_all(d.join("scopes/kind-driving.txt")).unwrap();
        let was = s.clone();
        assert!(s.save_at(DAYTONA, DRIVING, &["aa"], &with(&[("aa", "8")]), true).is_err());
        assert_eq!(s, was);
        assert!(text(&d, "daytona/settings.txt").contains("aa = 0"));
        // The wider one is written, the game's own can't be: saved, and still overridden.
        let own = d.join("daytona/settings.txt");
        std::fs::remove_file(&own).unwrap();
        std::fs::create_dir(&own).unwrap();
        let r = s.save_at(DAYTONA, Scope::Default, &["aa"], &with(&[("aa", "8")]), true).unwrap();
        assert!(r.not_cleared.is_some());
        assert_eq!((r.hidden, s.resolve("daytona").0.get("aa")), (vec![("aa", Source::Game)], "0".into()));
        assert!(text(&d, "play-settings.txt").contains("aa = 8"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
