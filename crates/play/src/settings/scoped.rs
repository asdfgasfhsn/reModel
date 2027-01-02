//! Settings kept at a chosen scope: where a value comes from, saving it for
//! this game, a kind of cabinet, a board or every game, and going back to
//! what is inherited.
//!
//! [`Settings::chain`] and [`Settings::places`] go through every game: they
//! are for opening a list, not for every frame.
#![cfg_attr(not(test), allow(dead_code))]

use super::{key_class, scope_takes, GameSettings, Layer, Preset, Settings, Source, KEYS, PICTURE_KEYS, PRESET_KEYS};
use crate::joy::devices::{remove_whole, write_whole};
use romset::scopes::{self, Scope};
use romset::{Board, Game};
use std::path::PathBuf;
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

/// A key that a save was about, in one file.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub scope: Scope,
    pub key: &'static str,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// Why a value saved is not what the game plays with.
#[derive(Clone, Debug, PartialEq)]
pub struct Hidden {
    pub key: &'static str,
    /// The more specific place that says otherwise.
    pub by: Source,
    /// It says so by this picture style, not by a line of the key's own.
    pub style: Option<Preset>,
}

/// What a save did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub written: Vec<&'static str>,
    /// Asked for, and not a key this scope takes.
    pub refused: Vec<&'static str>,
    /// Saved, but the game plays with something else: which keys (a picture
    /// style's rows too), and what sets them. None where that is the same.
    pub hidden: Vec<Hidden>,
    /// It was saved, and the game's own lines could not be cleared: why.
    pub not_cleared: Option<String>,
    /// The keys it was about in each file it wrote, also those whose value
    /// stayed the same. (With a picture style, all of its rows.)
    pub changes: Vec<Change>,
    set: String,
    /// The command line's values this ended, and what the game plays with since.
    cli: Vec<(String, String, String)>,
    /// The variant whose file this made, and what it read from its parent's.
    made: Option<(&'static str, Layer)>,
    /// Each file it may have written, as it was and as it left it.
    files: Vec<(Scope, Option<String>, Option<String>)>,
    /// The places in between that the game's own lines were kept against.
    pub kept_for: Vec<Scope>,
    /// The parent whose file a version goes on reading.
    pub follows: Option<String>,
    /// Games whose In-between frames or Run-ahead a style saved wider
    /// changed.
    pub speed_changed: usize,
}

fn every_game() -> &'static [&'static Game] {
    static ALL: OnceLock<Vec<&'static Game>> = OnceLock::new();
    ALL.get_or_init(|| {
        let ids = romset::games::ALL.iter().map(|g| g.id).chain(romset::variants::all().iter().map(|v| v.id));
        ids.filter_map(|id| romset::games::find(id).ok()).collect()
    })
}

/// A set the settings are about, either board's.
#[derive(Clone, Copy)]
struct Who {
    /// Its place in them: a Model 2 game's set, or `model3/SET`.
    id: &'static str,
    /// Its game on a Model 2 board: a style's rows can differ with it.
    game: Option<&'static Game>,
}

fn who(set: Option<&str>) -> Result<Option<Who>, String> {
    let Some(set) = set else { return Ok(None) };
    match super::own_scope(set) {
        Some(Scope::Game(id)) => Ok(Some(Who { id, game: romset::games::find(id).ok() })),
        _ => Err(romset::games::find(set).err().map_or_else(|| format!("no game {set}"), |e| e.to_string())),
    }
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

/// The scopes `who` is in, or with none every one of the Model 2 games' but
/// a game's.
fn all_scopes(who: Option<Who>) -> Vec<Scope> {
    if let Some(w) = who {
        return super::scope_chain(w.id);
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

/// Drop `keys` from a layer; `rows`: with a picture style, the rows kept
/// beside it too.
fn drop_keys(layer: &mut Layer, keys: &[&'static str], rows: bool) {
    let style = rows && keys.contains(&"preset");
    // (A filter saved or removed is no longer the old CRT line's.)
    if keys.contains(&"shader") {
        layer.remove(super::CRT_KEY);
    }
    // (The picture's rows: a style's Speed rows are the player's to keep.)
    layer.retain(|k, _| !keys.contains(&k.as_str()) && !(style && PICTURE_KEYS.contains(&k.as_str())));
}

/// The kind of cabinet `set` is played on, by its catalogue entry
/// (`romset::catalogue::Entry::cabinet`): a Model 2 game's or variant's, or
/// a Model 3 set's place (`model3/SET`). None for a set it does not know.
pub fn cabinet_of(set: &str) -> Option<romset::Cabinet> {
    match set.strip_prefix("model3/") {
        Some(m3) => romset::catalogue::model3(m3).map(|e| e.cabinet),
        None => romset::games::find(set).ok().map(|g| romset::catalogue::Entry::model2(g).cabinet),
    }
}

impl Settings {
    /// Where `key` is set for a game, and which of them it plays with. None
    /// if it is not a game setting (or there is no such game).
    pub fn chain(&mut self, set: Option<&str>, key: &str) -> Option<Chain> {
        let key = *KEYS.iter().find(|k| **k == key)?;
        let who = who(set).ok()?;
        let game = who.and_then(|w| w.game);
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
        let steps = all_scopes(who).into_iter().map(|s| step(self, s)).collect();
        let command_line = says(&self.cli, key, game).map(|v| v.0);
        let built_in = GameSettings::default().get(key);
        Some(Chain { key, steps, built_in, command_line, value: value.get(key), source: source_now })
    }

    /// The scopes that take at least one of `keys`, the most specific first.
    pub fn places(&mut self, set: Option<&str>, keys: &[&str]) -> Vec<Place> {
        let Ok(who) = who(set) else { return Vec::new() };
        let scopes = all_scopes(who).into_iter().filter(|s| keys.iter().any(|k| takes(*s, k)));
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

    /// What the games of `kind` play with that have nothing of their own, by
    /// its settings and the defaults for all games. (Not by a board's: the
    /// kind's games are on several.)
    pub fn kind_values(&mut self, kind: romset::Cabinet) -> GameSettings {
        let own = self.layer_at(Scope::Cabinet(kind));
        Self::stack(&[(&self.defaults, Source::AllGames), (&own, Source::Cabinet)], "").0
    }

    /// Where the value of `key` is set that `set` plays with, or with no game
    /// the games of `kind`; None if that is for every game, or nowhere.
    pub fn winner(&mut self, set: Option<&str>, kind: romset::Cabinet, key: &str) -> Option<Place> {
        if set.is_none() {
            let at = Scope::Cabinet(kind);
            return says(&self.layer_at(at), key, None).map(|_| place(at));
        }
        let steps = self.chain(set, key)?.steps;
        steps.into_iter().find(|s| s.wins && s.place.scope != Scope::Default).map(|s| s.place)
    }

    /// Keep `from`'s values of `keys` at `scope`, whether or not they are
    /// what is inherited there. A picture style takes the place of the rows
    /// kept beside the old one: with it only the rows that differ from it are
    /// kept (Custom: all). `clear_narrower`: this game's own lines for those
    /// keys go, so that it plays with what was saved unless a scope between
    /// says otherwise ([`Saved::hidden`]). The files are read again first. An
    /// error means nothing was saved.
    pub fn save_at(
        &mut self,
        set: Option<&str>,
        scope: Scope,
        keys: &[&str],
        from: &GameSettings,
        clear_narrower: bool,
    ) -> Result<Saved, String> {
        self.change(set, scope, keys, Some(from), clear_narrower)
    }

    /// What Controls changed (`keys`: the wheel's tuning and the like) is
    /// for every game of `set`'s kind of cabinet ([`cabinet_of`]), as its
    /// bindings are: kept in the kind's scope, the same from the launcher
    /// and in a game, on either board. A key `set` has its own line for
    /// (`from`: where each of its values comes from) stays its own and is
    /// taken out of `keys`, which are left as those meant for the kind.
    /// None: nothing to keep there (no key left, or no kind known). An
    /// error means nothing was saved.
    pub fn keep_for_kind(
        &mut self,
        set: &str,
        keys: &mut Vec<&'static str>,
        from: &[Source; KEYS.len()],
        values: &GameSettings,
    ) -> Option<Result<(), String>> {
        let own = |k: &str| KEYS.iter().position(|x| *x == k).is_some_and(|i| from[i] == Source::Game);
        keys.retain(|k| !own(k));
        let kind = cabinet_of(set).filter(|_| !keys.is_empty())?;
        let scope = Scope::Cabinet(kind);
        Some(self.save_at(Some(set), scope, keys, values, false).map(|saved| {
            println!("settings      {}: {} (saved for the kind)", scope.name(), saved.written.join(", "));
        }))
    }

    /// Say nothing of `keys` at `scope` any more: what lies under it counts,
    /// unless a more specific place says otherwise ([`Saved::hidden`]).
    pub fn inherit_at(&mut self, set: Option<&str>, scope: Scope, keys: &[&str]) -> Result<Saved, String> {
        self.change(set, scope, keys, None, false)
    }

    fn change(
        &mut self,
        set: Option<&str>,
        scope: Scope,
        keys: &[&str],
        from: Option<&GameSettings>,
        clear_narrower: bool,
    ) -> Result<Saved, String> {
        let who = who(set)?;
        let game = who.and_then(|w| w.game);
        let (keys, refused) = keys_for(who, scope, keys)?;
        let mut out = Saved { refused, set: set.unwrap_or("").to_string(), ..Saved::default() };
        if keys.is_empty() {
            return Ok(out);
        }
        self.refresh(scope).map_err(|e| e.to_string())?;
        let own_scope = who.map(|w| Scope::Game(w.id)).filter(|s| *s != scope);
        let own_read = own_scope.map_or(Ok(()), |s| self.refresh(s));
        let touched: Vec<Scope> = std::iter::once(scope).chain(own_scope.filter(|_| clear_narrower)).collect();
        let before: Vec<_> = touched.iter().map(|s| self.file_text(*s)).collect();
        let was = self.layer_at(scope);
        let mut now = was.clone();
        // (A style saved takes the old one's rows; one removed takes the
        // keys named, and leaves what else was set by hand.)
        drop_keys(&mut now, &keys, from.is_some());
        let styled = keys.contains(&"preset");
        if let Some(from) = from {
            let like = style(from.preset, game);
            for k in KEYS {
                let row = styled && PICTURE_KEYS.contains(&k);
                let differs = from.preset == Preset::Custom || from.get(k) != like.get(k);
                if if row { differs } else { keys.contains(&k) } {
                    now.insert(k.to_string(), from.get(k));
                }
            }
        }
        // What the change is about: a style's rows too.
        let mut about: Vec<&'static str> =
            KEYS.into_iter().filter(|k| keys.contains(k) || styled && PICTURE_KEYS.contains(k)).collect();
        // A style also sets Speed rows. A named one saved wider brings its
        // own, each game's, as choosing it in the launcher does: the place
        // says nothing else of them, and this game keeps the lines the player
        // set by hand. Custom is not about them: in-between frames get a line
        // where they would change, run-ahead (which differs by game) none at
        // the place.
        let wider = styled && !matches!(scope, Scope::Game(_));
        let named = wider && from.is_some_and(|f| f.preset != Preset::Custom);
        let custom = wider && from.is_some_and(|f| f.preset == Preset::Custom);
        let speed: Vec<&'static str> = PRESET_KEYS
            .into_iter()
            .filter(|k| (named || custom) && !PICTURE_KEYS.contains(k) && !about.contains(k) && takes(scope, k))
            .collect();
        let play_was = who.map(|w| {
            let own = self.game_layer(w.id).clone();
            self.values(w.id, Source::Game, &own)
        });
        if named {
            for k in &speed {
                if now.remove(*k).is_some() {
                    about.push(k);
                }
            }
        } else if custom {
            let id = out.set.clone();
            let (was, then) = (self.values(&id, source(scope), &was), self.values(&id, source(scope), &now));
            for k in speed.iter().filter(|k| **k != "run_ahead" && was.get(k) != then.get(k)) {
                now.insert(k.to_string(), was.get(k));
                about.push(k);
            }
        }
        let speed_of = |s: &mut Settings| -> Vec<(bool, u32)> {
            let games = romset::games::ALL.iter().map(|g| s.resolve(g.id).0);
            games.map(|v| (v.smooth, v.run_ahead)).collect()
        };
        let all_were = if named || custom { speed_of(self) } else { Vec::new() };
        // The wider file first: a failure between the two loses nothing.
        self.put_noted(scope, now, &about, &mut out)?;
        if let Some(s) = own_scope.filter(|_| clear_narrower) {
            let own = self.layer_at(s);
            let mut rest = self.cleared(&out.set.clone(), who, scope, &keys, &about, &own, from, &mut out);
            if let Some(was) = play_was.as_ref().filter(|_| custom && out.follows.is_none()) {
                let then = self.values(&out.set.clone(), Source::Game, &rest);
                for k in speed.iter().filter(|k| was.get(k) != then.get(k)) {
                    rest.insert(k.to_string(), was.get(k));
                    if !about.contains(k) {
                        about.push(k);
                    }
                }
            }
            let cleared = match own_read {
                Err(e) => Err(e.to_string()),
                Ok(()) if rest == own => Ok(()),
                Ok(()) => self.put_noted(s, rest, &about, &mut out),
            };
            out.not_cleared = cleared.err();
        }
        if !all_were.is_empty() {
            let now = speed_of(self);
            out.speed_changed = all_were.iter().zip(&now).filter(|(a, b)| a != b).count();
        }
        if from.is_some() {
            let cli = self.cli.clone();
            drop_keys(&mut self.cli, &keys, true);
            let ended = cli.into_iter().filter(|(k, _)| !self.cli.contains_key(k)).collect::<Vec<_>>();
            let plays = self.resolve(&out.set).0;
            out.cli = ended.into_iter().map(|(k, v)| (k.clone(), v, plays.get(&k))).collect();
        }
        if who.is_some() {
            // (A Speed row kept for the game is not a closer setting's doing.)
            let asked: Vec<&'static str> = about.iter().copied().filter(|k| !speed.contains(k)).collect();
            out.hidden = self.hidden(&out.set.clone(), scope, &asked);
        }
        out.written = keys;
        out.files = touched.iter().zip(before).map(|(s, b)| (*s, b, self.file_text(*s))).collect();
        Ok(out)
    }

    /// What `set` plays with by the places wider than `at` and `layer` there.
    fn values(&mut self, set: &str, at: Source, layer: &Layer) -> GameSettings {
        let mut layers = self.inherited_layers(set);
        layers.retain(|l| (l.1 as u8) < at as u8);
        layers.push((layer.clone(), at));
        let layers: Vec<(&Layer, Source)> = layers.iter().map(|(l, s)| (l, *s)).collect();
        Self::stack(&layers, set).0
    }

    /// The game's own lines once `keys` are saved at the wider `scope`: they
    /// go, except where the game would then play with something else than
    /// `from` has (a place in between says otherwise), and in a version that
    /// reads its parent's file, which stays as it is.
    #[allow(clippy::too_many_arguments)]
    fn cleared(
        &mut self,
        set: &str,
        who: Option<Who>,
        scope: Scope,
        keys: &[&'static str],
        about: &[&'static str],
        own: &Layer,
        from: Option<&GameSettings>,
        out: &mut Saved,
    ) -> Layer {
        let mut rest = own.clone();
        drop_keys(&mut rest, keys, true);
        if rest == *own {
            return rest;
        }
        if let Some(parent) = super::parent_of(set).filter(|_| !self.game_file(set).exists()) {
            out.follows = Some(parent);
            return own.clone();
        }
        let Some(from) = from else { return rest };
        let mut layers = self.inherited_layers(set);
        layers.push((rest.clone(), Source::Game));
        let layers: Vec<(&Layer, Source)> = layers.iter().map(|(l, s)| (l, *s)).collect();
        let (then, by) = Self::stack(&layers, set);
        let mut keep: Vec<&str> = about.iter().copied().filter(|k| then.get(k) != from.get(k)).collect();
        if keep.is_empty() {
            return rest;
        }
        let by: Vec<Source> = keep.iter().map(|k| by[KEYS.iter().position(|x| x == k).expect("one of them")]).collect();
        out.kept_for = all_scopes(who)
            .into_iter()
            .filter(|s| *s != scope && !matches!(s, Scope::Game(_)) && by.contains(&source(*s)))
            .collect();
        // A style and its rows stay together.
        let style = |k: &str| k == "preset" || PICTURE_KEYS.contains(&k);
        let styled = keys.contains(&"preset") && keep.iter().any(|k| style(k));
        if styled {
            keep.extend(keys.iter().copied().filter(|k| style(k)));
            keep.extend(PICTURE_KEYS);
        }
        let gone: Vec<&str> = keys.iter().copied().filter(|k| !keep.contains(k)).collect();
        let mut rest = own.clone();
        drop_keys(&mut rest, &gone, !styled);
        rest
    }

    /// Which of `keys` the game `set` plays with otherwise than the places up
    /// to `scope` say.
    fn hidden(&mut self, set: &str, scope: Scope, keys: &[&'static str]) -> Vec<Hidden> {
        let game = romset::games::find(set).ok();
        let mut layers = self.inherited_layers(set);
        layers.push((self.game_layer(set).clone(), Source::Game));
        layers.push((self.cli.clone(), Source::CommandLine));
        let layers: Vec<(&Layer, Source)> = layers.iter().map(|(l, s)| (l, *s)).collect();
        let upto = layers.iter().take_while(|l| l.1 as u8 <= source(scope) as u8).count();
        let (said, _) = Self::stack(&layers[..upto], set);
        let (plays, by) = Self::stack(&layers, set);
        let mut out = Vec::new();
        for key in keys {
            let by = by[KEYS.iter().position(|k| k == key).expect("one of them")];
            if by as u8 > source(scope) as u8 && plays.get(key) != said.get(key) {
                let layer = layers.iter().find(|l| l.1 == by).expect("it set the key").0;
                out.push(Hidden { key, by, style: says(layer, key, game).and_then(|v| v.1) });
            }
        }
        out
    }

    /// [`Settings::put`], noting in `out` what it did to `keys`.
    fn put_noted(&mut self, scope: Scope, now: Layer, keys: &[&'static str], out: &mut Saved) -> Result<(), String> {
        let was = self.layer_at(scope);
        let made = match scope {
            Scope::Game(id) if super::parent_of(id).is_some() && !self.game_file(id).exists() => Some(id),
            _ => None,
        };
        self.put(scope, now.clone(), keys)?;
        out.made = made.map(|id| (id, was.clone())).or(out.made.take());
        let of = |l: &Layer, k: &str| l.get(k).cloned();
        out.changes.extend(keys.iter().map(|k| Change { scope, key: k, before: of(&was, k), after: of(&now, k) }));
        Ok(())
    }

    /// Put back what a save changed, in the files as they are now. A key that
    /// was changed again since stays (a picture style and its rows as one):
    /// those are returned. The game's own lines come first, so that a failure
    /// between the two leaves the game as it was. An error can leave the wider
    /// scope as saved.
    pub fn undo(&mut self, saved: &Saved) -> Result<Vec<(Scope, &'static str)>, String> {
        let mut scopes: Vec<Scope> = Vec::new();
        for c in saved.changes.iter().rev() {
            if !scopes.contains(&c.scope) {
                scopes.push(c.scope);
            }
        }
        let plays = self.resolve(&saved.set).0;
        // Nothing wrote to the files since: they can go back to the byte.
        let untouched = !self.no_write && saved.files.iter().all(|(s, _, after)| self.file_text(*s) == *after);
        let mut kept = Vec::new();
        for scope in scopes {
            // The file it made is gone already (an undo before this one): the
            // variant reads its parent's, which is nothing to write as its own.
            let made = |(id, _): &(&'static str, Layer)| scope == Scope::Game(id) && !self.game_file(id).exists();
            if !self.no_write && saved.made.as_ref().is_some_and(made) {
                continue;
            }
            self.refresh(scope).map_err(|e| e.to_string())?;
            let mut l = self.layer_at(scope);
            let all: Vec<&Change> = saved.changes.iter().filter(|c| c.scope == scope).collect();
            let again = |c: &Change| l.get(c.key) != c.after.as_ref();
            let picture = |c: &Change| c.key == "preset" || PRESET_KEYS.contains(&c.key);
            let styled = all.iter().any(|c| c.key == "preset") && all.iter().any(|c| picture(c) && again(c));
            let (stay, back): (Vec<&Change>, Vec<&Change>) =
                all.into_iter().partition(|c| again(c) || styled && picture(c));
            let changed = |c: &&&Change| c.before != c.after && l.get(c.key) != c.before.as_ref();
            kept.extend(stay.iter().filter(changed).map(|c| (scope, c.key)));
            for c in &back {
                match &c.before {
                    Some(v) => drop(l.insert(c.key.to_string(), v.clone())),
                    None => drop(l.remove(c.key)),
                }
            }
            // A variant that had no file, and has nothing else in it now,
            // reads its parent's again.
            let made = saved.made.as_ref().filter(|(id, was)| scope == Scope::Game(id) && *was == l && !self.no_write);
            if let Some((id, _)) = made.filter(|m| self.only_ours(m.0)) {
                let file = self.game_file(id);
                std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                self.kept.forget(&file);
                self.games.remove(*id);
            } else {
                self.put(scope, l, &back.iter().map(|c| c.key).collect::<Vec<_>>())?;
            }
        }
        if untouched && kept.is_empty() {
            for (scope, before, _) in &saved.files {
                self.put_back(*scope, before.as_deref())?;
            }
        }
        for (k, v, then) in &saved.cli {
            if plays.get(k) == *then && !kept.iter().any(|s| s.1 == k) {
                self.cli.entry(k.clone()).or_insert(v.clone());
            }
        }
        Ok(kept)
    }

    fn file_of(&self, scope: Scope) -> PathBuf {
        match scope {
            Scope::Default => self.at("play-settings.txt"),
            Scope::Game(id) => self.game_file(id),
            s => self.scope_file(&s.name()),
        }
    }

    /// The scope's file as it is; None: none, or it can't be read.
    fn file_text(&self, scope: Scope) -> Option<String> {
        if self.no_write {
            return None;
        }
        super::keep::read(&self.file_of(scope)).ok().flatten()
    }

    /// Make the scope's file `text` again (None: no file). What it says is
    /// what was just put there.
    fn put_back(&mut self, scope: Scope, text: Option<&str>) -> Result<(), String> {
        let file = self.file_of(scope);
        let fail = |e: std::io::Error| format!("{}: {e}", file.display());
        if self.file_text(scope).as_deref() == text {
            return Ok(());
        }
        match text {
            Some(t) => {
                write_whole(&file, t).map_err(fail)?;
                let takes = |k: &str| match scope {
                    Scope::Default | Scope::Game(_) => true,
                    s => super::scope_takes(source(s), k),
                };
                let held = match scope {
                    // (With what the player's own file holds besides: recent, VRR...)
                    Scope::Default => self.held(t),
                    _ => super::held(t, takes),
                };
                self.kept.read(&file, held);
            }
            None => {
                remove_whole(&file).map_err(fail)?;
                self.kept.forget(&file);
            }
        }
        Ok(())
    }

    /// Whether the scope's own settings have a line for `key`.
    pub fn says_at(&mut self, scope: Scope, key: &str) -> bool {
        self.layer_at(scope).contains_key(key)
    }

    /// The set's file has nothing but settings and the player's own first line.
    fn only_ours(&self, id: &str) -> bool {
        let head = format!("# remodel-play settings for {id}");
        let ours = |l: &str| {
            l.trim().is_empty()
                || l.starts_with(&head)
                || super::lines(l).all(|(k, _)| KEYS.contains(&k)) && !l.starts_with(['#', ';', '['])
        };
        std::fs::read_to_string(self.game_file(id)).is_ok_and(|t| t.lines().all(ours))
    }

    fn layer_at(&mut self, scope: Scope) -> Layer {
        match scope {
            Scope::Default => self.defaults.clone(),
            Scope::Game(id) => self.game_layer(id).clone(),
            s => self.scope_layer(&s.name(), source(s)),
        }
    }

    /// Make `now` a scope's settings, in its file and then here; `named`: the
    /// keys written whatever the file was thought to hold.
    fn put(&mut self, scope: Scope, now: Layer, named: &[&str]) -> Result<(), String> {
        let text = |e: std::io::Error| e.to_string();
        match scope {
            Scope::Default => {
                let was = std::mem::replace(&mut self.defaults, now);
                self.try_save(named).map_err(|e| {
                    self.defaults = was;
                    text(e)
                })?;
            }
            Scope::Game(id) => {
                self.try_save_game(id, &now, named).map_err(text)?;
                let was = self.games.insert(id.to_string(), now.clone());
                self.follow(id, was.as_ref(), &now);
            }
            s => {
                let name = s.name();
                if !self.no_write {
                    let head = format!("# remodel-play settings for {name}");
                    let rows: String = now.iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
                    let whole = format!("{head} (every game in it that sets nothing of its own)\n{rows}");
                    let file = self.scope_file(&name);
                    let ours = |l: &str| l.starts_with(&head);
                    self.kept.write(&file, &now, named, &whole, ours, None).map_err(text)?;
                }
                self.scopes.insert(name, now);
            }
        }
        Ok(())
    }
}

/// `keys` as game settings: those `scope` takes, and the others.
#[allow(clippy::type_complexity)]
fn keys_for(who: Option<Who>, scope: Scope, keys: &[&str]) -> Result<(Vec<&'static str>, Vec<&'static str>), String> {
    if !all_scopes(who).contains(&scope) {
        return Err(format!("{} is not a place {} has", scope.name(), who.map_or("no game", |w| w.id)));
    }
    if let Some(k) = keys.iter().find(|k| key_class(k).is_none()) {
        return Err(format!("{k} is not a game setting"));
    }
    Ok(KEYS.iter().filter(|k| keys.contains(k)).partition(|k| takes(scope, k)))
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
        // Every game: the kind's would win over it, so this game keeps its own.
        let r = s.save_at(DAYTONA, Scope::Default, &["sfx_db"], &with(&[("sfx_db", "6")]), true).unwrap();
        assert_eq!(r.hidden, [Hidden { key: "sfx_db", by: Source::Game, style: None }]);
        assert_eq!(r.kept_for, [DRIVING]);
        assert_eq!(s.resolve("daytona").0.sfx_db, 4.0);
        s.inherit_at(DAYTONA, Scope::Game("daytona"), &["sfx_db"]).unwrap();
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
        let gone = Change { scope: DRIVING, key: "sfx_db", before: Some(built_in), after: None };
        assert_eq!(r.changes, [gone]);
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
        for (set, text) in [("daytona", "aa = 8\n"), ("srallyc", "preset = comic\n"), ("vf2", "aa = 0\n")] {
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

    /// The screen filter and its controls are saved for a place and undone
    /// together.
    #[test]
    fn a_screen_filter_is_saved_for_a_kind_and_undone() {
        let d = folder("scoped-filter");
        let mut s = kept_in(&d);
        let keys = crate::settings::filter_row_keys(gpu::Filter::ArcadeCrt);
        let v = with(&[("shader", "arcade-crt"), ("shader.arcade-crt.curve", "20")]);
        let r = s.save_at(DAYTONA, DRIVING, keys, &v, true).unwrap();
        let file = text(&d, "scopes/kind-driving.txt");
        assert!(file.contains("shader = arcade-crt") && file.contains("shader.arcade-crt.curve = 20"), "{file}");
        let got = s.resolve("srallyc").0.screen_filter();
        assert_eq!((got.filter, got.curve, got.scanlines), (gpu::Filter::ArcadeCrt, 20, 80));
        assert_eq!(s.resolve("vf2").0.shader, gpu::Filter::Off);
        s.undo(&r).unwrap();
        assert_eq!(s.resolve("srallyc").0.screen_filter(), gpu::ScreenFilter::OFF);
        assert!(!text(&d, "scopes/kind-driving.txt").contains("shader"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_picture_style_replaces_the_rows_beside_the_old_one() {
        let mut s = Settings { no_write: true, ..Settings::default() };
        let game = romset::games::find("daytona").ok();
        let mut v = GameSettings::default();
        v.apply_preset(Preset::Comic, game);
        let crt = v.clone();
        s.save_at(DAYTONA, DRIVING, &["aa"], &with(&[("aa", "8")]), true).unwrap();
        v.smooth = !v.smooth;
        let r = s.save_at(DAYTONA, DRIVING, &["preset"], &v, true).unwrap();
        let l = s.layer_at(DRIVING);
        assert_eq!(l.keys().collect::<Vec<_>>(), ["preset"], "the Speed rows are not the style's to save");
        assert_eq!((r.hidden.len(), s.resolve("daytona").0.preset), (0, Preset::Comic));
        let c = s.chain(DAYTONA, "look").unwrap();
        assert_eq!((c.steps[1].from_preset, c.steps[1].value.clone()), (Some(Preset::Comic), Some(crt.get("look"))));
        v.preset = Preset::Custom;
        s.save_at(DAYTONA, DRIVING, &["preset"], &v, true).unwrap();
        assert_eq!(s.layer_at(DRIVING).len(), 1 + PICTURE_KEYS.len(), "Custom keeps them all");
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
        let saved = concat!("rom = x\naa = 8\nwritten_by = ", env!("CARGO_PKG_VERSION"), "\n");
        assert_eq!(text(&d, "play-settings.txt"), saved);
        assert_eq!((s.resolve("daytona").0.get("aa"), r.hidden.len()), ("8".into(), 0));
        s.undo(&r).unwrap();
        assert_eq!(s.resolve("daytona"), was);
        // To the byte.
        assert_eq!(text(&d, "daytona/settings.txt"), "# mine\naa = 0\nsfx_db = 4\n");
        assert_eq!(text(&d, "play-settings.txt"), "rom = x\naa = 4\n");
        // A variant that reads its parent's file does so again.
        let set = romset::variants::all()
            .iter()
            .find(|v| super::super::parent_of(v.id).as_deref() == Some("daytona"))
            .unwrap()
            .id;
        let was = s.resolve(set);
        for scope in [Scope::Game(set), Scope::Default] {
            let r = s.save_at(Some(set), scope, &["aa"], &with(&[("aa", "8")]), true).unwrap();
            // (Saved wider, it stays its parent's.)
            if scope == Scope::Game(set) {
                assert!(text(&d, &format!("{set}/settings.txt")).contains("sfx_db = 4"), "from now its own");
            } else {
                assert!(!d.join(set).join("settings.txt").exists());
                assert_eq!(r.follows.as_deref(), Some("daytona"));
            }
            assert!(s.undo(&r).unwrap().is_empty());
            assert!(!d.join(set).join("settings.txt").exists());
            assert_eq!(s.resolve(set), was);
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A Model 3 set's settings are kept, handed back and undone as a Model 2
    /// game's, in the file its player reads.
    #[test]
    fn a_model_3_sets_settings_are_kept_and_handed_back() {
        let d = folder("scoped-model3");
        let mut s = kept_in(&d);
        let (set, own) = (Some("model3/scud"), Scope::Game("model3/scud"));
        assert_eq!(super::super::own_scope("model3/scud"), Some(own));
        s.save_at(set, own, &["sfx_db"], &with(&[("sfx_db", "4")]), false).unwrap();
        s.save_at(set, DRIVING, &["wheel_dead"], &with(&[("wheel_dead", "5")]), false).unwrap();
        assert!(text(&d, "model3/scud/settings.txt").contains("sfx_db = 4"));
        let board = Scope::BoardFamily(BoardFamily::Model3);
        let c = s.chain(set, "sfx_db").unwrap();
        let steps: Vec<_> = c.steps.iter().map(|x| (x.place.scope, x.wins)).collect();
        assert_eq!(steps, [(own, true), (DRIVING, false), (board, false), (Scope::Default, false)]);
        assert_eq!(s.winner(set, Cabinet::Driving, "sfx_db").unwrap().label, "This game");
        assert_eq!(s.winner(set, Cabinet::Driving, "wheel_dead").unwrap().scope, DRIVING);
        let r = s.inherit_at(set, own, &["sfx_db"]).unwrap();
        assert!(!text(&d, "model3/scud/settings.txt").contains("sfx_db"));
        assert!(s.undo(&r).unwrap().is_empty());
        assert_eq!(s.resolve("model3/scud").0.sfx_db, 4.0);
        // A version reads its title's until it has its own.
        assert_eq!(s.resolve("model3/scuda").0.sfx_db, 4.0);
        assert!(s.save_at(Some("model3/nope"), Scope::Default, &["sfx_db"], &with(&[]), false).is_err());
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
        assert_eq!((r.hidden[0].by, s.resolve("daytona").0.get("aa")), (Source::Game, "0".into()));
        assert!(text(&d, "play-settings.txt").contains("aa = 8"));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A file changed by hand, or by another player, while this one runs.
    #[test]
    fn a_named_save_writes_whatever_the_file_says_by_now() {
        let d = folder("scoped-stale");
        let file = d.join("scopes/kind-driving.txt");
        let write = |t: &str| std::fs::write(&file, t).unwrap();
        let mut s = kept_in(&d);
        let aa = |v: &str| with(&[("aa", v)]);
        s.save_at(DAYTONA, DRIVING, &["aa"], &aa("4"), true).unwrap();
        write("aa = 8\nsfx_db = 4\n");
        s.save_at(DAYTONA, DRIVING, &["aa"], &aa("4"), true).unwrap();
        assert_eq!(text(&d, "scopes/kind-driving.txt"), "aa = 4\nsfx_db = 4\n");
        assert_eq!(s.resolve("daytona").0.get("sfx_db"), "4", "and what it says counts");
        write("aa = 8\nsfx_db = 4\nbloom = junk\n");
        let r = s.inherit_at(DAYTONA, DRIVING, &["aa", "bloom"]).unwrap();
        assert_eq!(text(&d, "scopes/kind-driving.txt"), "sfx_db = 4\n");
        assert_eq!(r.changes.iter().find(|c| c.key == "aa").unwrap().before.as_deref(), Some("8"));
        assert!(s.undo(&r).unwrap().is_empty());
        assert!(text(&d, "scopes/kind-driving.txt").contains("aa = 8"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn an_undo_leaves_what_was_changed_since() {
        let d = folder("scoped-undo-later");
        let mut s = kept_in(&d);
        let own = Scope::Game("daytona");
        s.cli.insert("aa".into(), "2".into());
        let r = s.save_at(DAYTONA, own, &["aa", "sfx_db"], &with(&[("aa", "4"), ("sfx_db", "4")]), true).unwrap();
        s.save_at(DAYTONA, own, &["aa"], &with(&[("aa", "8")]), true).unwrap();
        assert_eq!(s.undo(&r).unwrap(), [(own, "aa")]);
        assert_eq!((s.resolve("daytona").0.get("aa"), s.layer_at(own).len()), ("8".into(), 1));
        // A style and its rows are one: no old row comes back beside a new style.
        s.save_at(DAYTONA, own, &["aa"], &with(&[("aa", "8")]), true).unwrap();
        let game = romset::games::find("daytona").ok();
        let styled = |p| style(p, game);
        let r = s.save_at(DAYTONA, own, &["preset"], &styled(Preset::Comic), true).unwrap();
        let other = Preset::ALL.into_iter().find(|p| ![Preset::Comic, Preset::Custom].contains(p)).unwrap();
        s.save_at(DAYTONA, own, &["preset"], &styled(other), true).unwrap();
        let was = s.layer_at(own);
        assert!(s.undo(&r).unwrap().contains(&(own, "preset")));
        assert_eq!(s.layer_at(own), was);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_variants_file_goes_again_only_if_the_save_made_it() {
        let d = folder("scoped-variant");
        std::fs::create_dir_all(d.join("daytona")).unwrap();
        std::fs::write(d.join("daytona/settings.txt"), "aa = 4\n").unwrap();
        let mut s = kept_in(&d);
        let set = romset::variants::all()
            .iter()
            .find(|v| super::super::parent_of(v.id).as_deref() == Some("daytona"))
            .unwrap()
            .id;
        let (own, file) = (Scope::Game(set), d.join(set).join("settings.txt"));
        // Its parent's value: no key changes, and a file is there.
        let r = s.save_at(Some(set), own, &["aa"], &with(&[("aa", "4")]), true).unwrap();
        assert!(file.exists());
        s.save_at(DAYTONA, Scope::Game("daytona"), &["aa"], &with(&[("aa", "8")]), true).unwrap();
        assert_eq!(s.resolve(set).0.get("aa"), "4", "its own");
        for _ in 0..2 {
            assert!(s.undo(&r).unwrap().is_empty());
            assert!(!file.exists(), "undone once or twice");
            assert_eq!(s.resolve(set).0.get("aa"), "8", "its parent's of now");
        }
        // With something else in it by then, it stays.
        for later in ["# mine\n", "sfx_db = 4\n"] {
            let r = s.save_at(Some(set), own, &["aa"], &with(&[("aa", "0")]), true).unwrap();
            std::fs::write(&file, text(&d, &format!("{set}/settings.txt")) + later).unwrap();
            s.undo(&r).unwrap();
            assert!(text(&d, &format!("{set}/settings.txt")).ends_with(later));
            std::fs::remove_file(&file).unwrap();
            s = kept_in(&d);
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_still_wins_over_a_save_is_told_with_its_style() {
        let mut s = Settings { no_write: true, ..Settings::default() };
        let own = Scope::Game("daytona");
        let game = romset::games::find("daytona").ok();
        let crt = style(Preset::Comic, game);
        s.save_at(DAYTONA, own, &["preset"], &crt, true).unwrap();
        // A row under a game's own style; the same value there is not worth a word.
        let off = &GameSettings::default().get("look");
        assert_ne!(crt.get("look"), *off);
        let r = s.save_at(DAYTONA, DRIVING, &["look"], &with(&[("look", off)]), false).unwrap();
        assert_eq!(r.hidden, [Hidden { key: "look", by: Source::Game, style: Some(Preset::Comic) }]);
        assert!(s.save_at(DAYTONA, DRIVING, &["look"], &crt, false).unwrap().hidden.is_empty());
        // Going back to what is inherited is hidden the same way.
        assert_eq!(s.inherit_at(DAYTONA, DRIVING, &["look"]).unwrap().hidden.len(), 1);
        // A style for every game, under one row of the kind's.
        s.inherit_at(DAYTONA, own, &["preset"]).unwrap();
        s.save_at(DAYTONA, DRIVING, &["look"], &with(&[("look", off)]), true).unwrap();
        let r = s.save_at(DAYTONA, Scope::Default, &["preset"], &crt, true).unwrap();
        assert_eq!(r.hidden, [Hidden { key: "look", by: Source::Cabinet, style: None }]);
    }

    #[test]
    fn nothing_is_written_when_nothing_may_be() {
        let d = folder("scoped-no-write");
        std::fs::create_dir_all(d.join("daytona")).unwrap();
        std::fs::write(d.join("daytona/settings.txt"), "aa = 4\n").unwrap();
        std::fs::write(d.join("play-settings.txt"), "sfx_db = 4\n").unwrap();
        let files = || {
            let list = |p: &Path| std::fs::read_dir(p).unwrap().map(|e| e.unwrap().path()).collect::<Vec<_>>();
            let mut v = [list(&d), list(&d.join("daytona"))].concat();
            v.sort();
            v.into_iter().map(|p| (std::fs::read_to_string(&p).ok(), p)).collect::<Vec<_>>()
        };
        let mut s = Settings { no_write: true, ..kept_in(&d) };
        let set = romset::variants::all()
            .iter()
            .find(|v| super::super::parent_of(v.id).as_deref() == Some("daytona"))
            .unwrap()
            .id;
        let (was, before) = (files(), (s.resolve("daytona"), s.resolve(set)));
        let mut done = Vec::new();
        for (set, scope) in [("daytona", Scope::Default), ("daytona", DRIVING), (set, Scope::Game(set)), (set, FAMILY)]
        {
            done.push(
                s.save_at(Some(set), scope, &["aa", "sfx_db"], &with(&[("aa", "8"), ("sfx_db", "6")]), true).unwrap(),
            );
            assert_eq!(s.resolve(set).0.get("aa"), "8");
        }
        done.push(s.inherit_at(DAYTONA, DRIVING, &["aa"]).unwrap());
        done.iter().rev().for_each(|r| assert!(s.undo(r).unwrap().is_empty()));
        assert_eq!((s.resolve("daytona"), s.resolve(set)), before);
        assert_eq!(files(), was);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_version_with_no_file_of_its_own_goes_on_following_its_parent() {
        let d = folder("scoped-follows");
        let mut s = kept_in(&d);
        s.save_at(DAYTONA, Scope::Game("daytona"), &["sfx_db"], &with(&[("sfx_db", "4")]), true).unwrap();
        let set = romset::variants::all()
            .iter()
            .find(|v| super::super::parent_of(v.id).as_deref() == Some("daytona"))
            .unwrap()
            .id;
        let r = s.save_at(Some(set), DRIVING, &["sfx_db"], &with(&[("sfx_db", "4")]), true).unwrap();
        assert_eq!(r.follows.as_deref(), Some("daytona"));
        assert!(!d.join(set).join("settings.txt").exists());
        assert_eq!(s.resolve(set).0.sfx_db, 4.0);
    }

    /// Every game's in-between frames and run-ahead.
    fn speeds(s: &mut Settings) -> Vec<(&'static str, bool, u32)> {
        let all = romset::games::ALL.iter().map(|g| g.id);
        all.map(|id| (id, s.resolve(id).0.smooth, s.resolve(id).0.run_ahead)).collect()
    }

    fn all_picture() -> Vec<&'static str> {
        std::iter::once("preset").chain(PICTURE_KEYS).collect()
    }

    /// A named style saved wider is as if chosen there: each game has the
    /// style's own Speed rows.
    #[test]
    fn a_named_style_saved_wider_brings_each_games_speed_rows() {
        for set in ["daytona", "sgt24h", "vf2"] {
            let d = folder("scoped-named");
            let mut s = kept_in(&d);
            let at = (Some(set), Scope::Game(set));
            let mut v = GameSettings::default();
            v.apply_preset(Preset::Enhanced, romset::games::find(set).ok());
            s.save_at(at.0, Scope::Default, &all_picture(), &v, true).unwrap();
            // What a player who chose it for every game has.
            let want: Vec<_> =
                romset::games::ALL.iter().map(|g| (g.id, true, g.run_ahead_recommended() as u32)).collect();
            assert_eq!(speeds(&mut s), want, "from {set}");
            assert!(!text(&d, "play-settings.txt").contains("smooth") || set == "none");
            assert!(!text(&d, "play-settings.txt").contains("run_ahead"));
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    /// Custom saved wider writes no run-ahead there: no game takes the saving
    /// game's, the saving game keeps its own, and the games that change are
    /// counted, whichever way.
    #[test]
    fn a_custom_style_saved_wider_gives_no_game_anothers_run_ahead() {
        for set in ["daytona", "sgt24h", "vf2"] {
            let d = folder("scoped-custom");
            let mut s = kept_in(&d);
            s.put(Scope::Default, [("preset".to_string(), "enhanced".to_string())].into(), &["preset"]).unwrap();
            let was = speeds(&mut s);
            let mut v = s.resolve(set).0;
            (v.aa, v.preset) = (if v.aa == 8 { 2 } else { 8 }, Preset::Custom);
            let r = s.save_at(Some(set), Scope::Default, &all_picture(), &v, true).unwrap();
            let now = speeds(&mut s);
            let changed = was.iter().zip(&now).filter(|(a, b)| a != b).count();
            assert_eq!(r.speed_changed, changed, "from {set}");
            for ((id, smooth, ahead), before) in now.iter().zip(&was) {
                assert!(*smooth, "{id} keeps in-between frames");
                let want = if *id == set { before.2 } else { 0 };
                assert_eq!(*ahead, want, "{id} from {set}");
            }
            assert!(r.hidden.is_empty(), "{set}: {:?}", r.hidden);
            assert!(s.undo(&r).unwrap().is_empty());
            assert_eq!(speeds(&mut s), was);
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    /// The game's own Comic, driving games with run-ahead: Comic saved for them
    /// brings theirs, and lines set by hand stay.
    #[test]
    fn a_style_saved_for_a_kind_keeps_what_was_set_by_hand() {
        let d = folder("scoped-speed-kind");
        let mut s = kept_in(&d);
        let mut v = GameSettings::default();
        v.apply_preset(Preset::Comic, None);
        s.save_at(DAYTONA, DRIVING, &["run_ahead"], &with(&[("run_ahead", "2")]), false).unwrap();
        s.save_at(DAYTONA, Scope::Game("daytona"), &["run_ahead"], &with(&[("run_ahead", "1")]), true).unwrap();
        let r = s.save_at(DAYTONA, DRIVING, &all_picture(), &v, true).unwrap();
        assert_eq!((s.resolve("daytona").0.run_ahead, s.resolve("srallyc").0.run_ahead), (1, 0));
        assert!(text(&d, "daytona/settings.txt").contains("run_ahead = 1"));
        assert!(!text(&d, "scopes/kind-driving.txt").contains("run_ahead"));
        assert!(r.speed_changed >= 1, "the other driving games: {r:?}");
        std::fs::remove_dir_all(d).unwrap();
    }
}
