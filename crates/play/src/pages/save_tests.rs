//! "Save for…", Remove, Undo and the search, on real files: for every row and
//! every place, what is written and that Undo puts it back to the byte.

use super::tests::{inherit_of, with_view, From, Scene};
use super::*;
use crate::settings::{KEYS, PICTURE_KEYS};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const SEED: [(&str, &str); 4] = [
    ("play-settings.txt", "rom = x\ngamma = 1.10\n"),
    (
        "daytona/settings.txt",
        "# mine\naa = 0\nsfx_db = 3\nbrightness = 1\ngamma = 1.20\nmusic_db = 4\nsmooth = false\nrun_ahead = 1\n",
    ),
    ("scopes/kind-driving.txt", "pedal_dead = 5\ngear_lever = gate\nblack_level = 32\ngamma = 1.05\nsmooth = true\n"),
    ("scopes/board-model2.txt", "music_db = 2\n"),
];

fn seed(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    for (file, text) in SEED {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
}

fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch").join(name)
}

/// Every settings file and what it holds.
fn files(dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (sub, _) in [("", 0), ("daytona", 0), ("scopes", 0)] {
        for e in std::fs::read_dir(dir.join(sub)).into_iter().flatten().flatten() {
            if let Ok(t) = std::fs::read_to_string(e.path()) {
                out.insert(e.path().strip_prefix(dir).unwrap().display().to_string().replace('\\', "/"), t);
            }
        }
    }
    out
}

/// The keys two versions of a file say differently.
fn differing(a: &str, b: &str) -> BTreeSet<String> {
    let read = |t: &str| {
        let pairs = t.lines().filter_map(|l| l.split_once(" = "));
        pairs.map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>()
    };
    let (a, b) = (read(a), read(b));
    a.keys().chain(b.keys()).filter(|k| a.get(*k) != b.get(*k)).cloned().collect()
}

/// The screen as the player runs it, over files.
struct Player {
    ctx: egui::Context,
    pages: Pages,
    s: Settings,
    joy: Joy,
    from: From,
    time: f64,
    /// The text drawn in the last frame.
    texts: Vec<String>,
}

impl Player {
    fn new(dir: &Path, from: From) -> Player {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut joy = Joy::load(dir.join("no-devices"));
        joy.no_write = true;
        Player { ctx, pages: Pages::default(), s: Settings::for_test_in(dir), joy, from, time: 1.0, texts: Vec::new() }
    }

    /// The game whose settings the screen is about.
    fn set(&self) -> Option<&'static str> {
        (self.from != From::Launcher).then_some("daytona")
    }

    fn scene(&mut self) -> Scene {
        let game = romset::games::playable("daytona").unwrap();
        let (s, inherit) = match self.set() {
            Some(set) => (self.s.resolve(set).0, Some(inherit_of(&mut self.s))),
            None => {
                let mut s = self.s.system_for("");
                controls::lend(&self.s.kind_values(controls::STAND_IN), &mut s);
                (s, None)
            }
        };
        let own = inherit.as_ref().map_or([false; KEYS.len()], |i| i.own);
        Scene { from: self.from, game, s, own, inherit }
    }

    /// One frame with `key` pressed, and what the player does after it.
    fn frame(&mut self, key: Option<egui::Key>, modifiers: egui::Modifiers) {
        let set = self.set();
        self.pages.refresh(&mut self.s, set);
        let scene = self.scene();
        self.time += 0.05;
        let events = key.into_iter().flat_map(|key| {
            [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers })
        });
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
            time: Some(self.time),
            events: events.collect(),
            ..Default::default()
        };
        let (mut values, mut fullscreen, mut picture) = (scene.s.clone(), false, PictureState::default());
        let (pages, joy, ctx) = (&mut self.pages, &mut self.joy, &self.ctx);
        let mut actions = Vec::new();
        let mut out = ctx.run_ui(raw, |ui| {
            let mut prefs = Prefs { fullscreen: &mut fullscreen, overlay: None, vrr: None };
            with_view(&scene, |view| {
                let devices = Devices { joy: &mut *joy, bindings: None };
                let ctx = ui.ctx();
                pages.show(ctx, &mut values, &mut prefs, view, Some(devices), &mut actions, &mut picture);
            });
        });
        out.textures_delta.clear();
        self.texts = crate::kit::texts(&out.shapes);
        // (As the player keeps them: a save or removal is in the files, and
        // the values are read again.)
        if !self.pages.commit(&mut self.s, set) && values != scene.s {
            if let Some(set) = set {
                self.s.edit(set, &values);
            }
        }
    }

    fn idle(&mut self) {
        self.frame(None, Default::default());
    }

    fn send(&mut self, event: Event) {
        self.pages.replay = Some(event);
        self.idle();
    }

    /// Show the row `at`, with the focus on it.
    fn go(&mut self, at: &Found) {
        (self.pages.section, self.pages.fine) = (at.section, at.fine);
        if let Some(c) = at.controls {
            self.pages.controls.go(c);
        }
        self.pages.stale = true;
        self.idle();
        self.pages.kit.focus(&at.id);
        self.idle();
        self.idle();
        assert_eq!(self.pages.focused.as_deref(), Some(at.id.as_str()), "{at:?}");
    }

    /// Every row of every section, as the search has them.
    fn rows(&mut self) -> Vec<Found> {
        // (The pages' own rows: the dock's are searched in their own tests.)
        self.pages.pages_only = true;
        self.idle();
        self.idle();
        self.send(Event::Find);
        let rows = self.pages.find.take().expect("the search opened").rows;
        self.idle();
        rows
    }

    /// Open "Save for…" on the focused row; its lines.
    fn save_for(&mut self) -> Option<(crate::kit::spec::List, Vec<Line>)> {
        self.frame(Some(egui::Key::S), Default::default());
        self.idle();
        self.idle();
        self.pages.save.as_ref().and_then(SaveList::list)
    }

    fn place_of(&self, line: &Line) -> Option<save::Place> {
        let Line::Place(i) = line else { return None };
        self.pages.save.as_ref()?.places.as_ref()?.get(*i).cloned()
    }
}

/// The settings of the rows there are, one of each.
fn saved_rows(p: &mut Player) -> Vec<(Found, Vec<&'static str>)> {
    let mut out = Vec::new();
    for row in p.rows() {
        p.go(&row);
        if p.save_for().is_some() {
            let keys = p.pages.save.as_ref().unwrap().keys.clone();
            out.push((row, keys));
        }
        p.send(Event::Close);
    }
    out
}

#[test]
fn every_row_saves_its_value_alone_at_the_place_chosen_and_undo_puts_it_back() {
    for (from, name) in [(From::Game, "game"), (From::GamePage, "page"), (From::Launcher, "all"), (From::Link(2), "l")]
    {
        let dir = folder(&format!("save-for-{name}"));
        seed(&dir);
        let rows = saved_rows(&mut Player::new(&dir, from));
        assert_eq!(files(&dir).len(), SEED.len(), "looking writes nothing");
        assert!(rows.len() > 15, "{from:?}: {}", rows.len());
        let mut tried = 0;
        for (row, keys) in rows {
            seed(&dir);
            let mut p = Player::new(&dir, from);
            p.idle();
            p.go(&row);
            let (_, lines) = p.save_for().expect("it opened before");
            let count = lines.iter().filter(|l| matches!(l, Line::Place(_))).count();
            assert!(count >= 2, "{from:?} {}", row.id);
            for (i, line) in lines.iter().enumerate().filter(|l| matches!(l.1, Line::Place(_))) {
                seed(&dir);
                let mut p = Player::new(&dir, from);
                p.idle();
                p.go(&row);
                p.save_for().unwrap();
                let place = p.place_of(line).unwrap();
                let shown = p.scene().s;
                let before = files(&dir);
                p.send(Event::Choose(i));
                let after = files(&dir);
                let at = format!("{from:?} {} at {}", row.id, place.name);
                assert_eq!(p.pages.undo.len(), 1, "{at}");
                // Only that value, only there; this game's own copy goes.
                let allowed: BTreeSet<String> = if keys.contains(&"preset") {
                    // (A style's Speed rows too: Custom keeps in-between frames
                    // by a line, a named one takes the place's lines away.)
                    keys.iter().chain(&PICTURE_KEYS).chain(&["smooth", "run_ahead"]).map(|k| k.to_string()).collect()
                } else {
                    keys.iter().map(|k| k.to_string()).collect()
                };
                let target = match place.scope {
                    Scope::Default => "play-settings.txt".to_string(),
                    Scope::Game(id) => format!("{id}/settings.txt"),
                    s => format!("scopes/{}.txt", s.name()),
                };
                let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
                for file in names {
                    let (a, b) = (before.get(file), after.get(file));
                    let changed = differing(a.map_or("", |t| t), b.map_or("", |t| t));
                    assert!(changed.is_subset(&allowed), "{at}: {file} {changed:?}");
                    let own = p.set().map(|s| format!("{s}/settings.txt"));
                    assert!(*file == target || Some(file) == own.as_ref() || a == b, "{at}: {file} changed");
                }
                // The game plays with what it did before, wherever it went.
                if let Some(set) = p.set() {
                    let now = p.s.resolve(set).0;
                    for k in KEYS {
                        assert_eq!(now.get(k), shown.get(k), "{at}: {k} plays differently");
                    }
                    // Its own line goes where nothing in between says
                    // otherwise.
                    for k in &keys {
                        let chain = p.s.chain(Some(set), k).unwrap();
                        let between = chain
                            .steps
                            .iter()
                            .any(|x| !matches!(x.place.scope, Scope::Game(_) | Scope::Default) && x.value.is_some());
                        let mine =
                            after.get(&format!("{set}/settings.txt")).is_some_and(|t| t.contains(&format!("\n{k} = ")));
                        assert!(place.scope == Scope::Game(set) || between || !mine, "{at}: {k} kept");
                    }
                }
                // And it is what the screen showed.
                for key in &keys {
                    let chain = p.s.chain(p.set(), key).unwrap();
                    let step = chain.steps.iter().find(|x| x.place.scope == place.scope).unwrap();
                    assert_eq!(step.value.as_deref(), Some(shown.get(key).as_str()), "{at}: {key}");
                }
                p.send(Event::Undo);
                assert_eq!(files(&dir), before, "{at}: undone");
                assert!(p.pages.undo.is_empty(), "{at}");
                tried += 1;
            }
        }
        assert!(tried > 40, "{from:?}: {tried}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// The row `id` of `rows`.
fn find<'a>(rows: &'a [Found], id: &str) -> &'a Found {
    rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id}"))
}

#[test]
fn del_takes_a_value_from_where_it_is_marked_and_undo_puts_it_back() {
    let dir = folder("save-for-del");
    for (id, file, mark) in [
        ("brightness", "daytona/settings.txt", "This game"),
        ("black_level", "scopes/kind-driving.txt", "Driving games"),
        ("pedal_dead", "scopes/kind-driving.txt", "Driving games"),
    ] {
        seed(&dir);
        let mut p = Player::new(&dir, From::Game);
        let rows = p.rows();
        p.go(find(&rows, id));
        let (list, lines) = p.save_for().unwrap();
        // The list's last line is what Del does, and it is named for the mark.
        assert_eq!(lines.last(), Some(&Line::Remove), "{id}");
        let said = format!("{:?}", list.items.last());
        assert!(said.to_lowercase().contains(&mark.to_lowercase()), "{id}: {said}");
        p.send(Event::Close);
        let before = files(&dir);
        p.frame(Some(egui::Key::Delete), Default::default());
        p.idle();
        let after = files(&dir);
        let changed: Vec<_> = before.keys().filter(|f| before.get(*f) != after.get(*f)).collect();
        assert_eq!(changed, [file], "{id}");
        assert_eq!(p.pages.undo.len(), 1, "{id}");
        p.frame(Some(egui::Key::Z), egui::Modifiers::COMMAND);
        assert_eq!(files(&dir), before, "{id}: undone");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn all_the_changed_rows_of_a_page_go_together() {
    let dir = folder("save-for-all");
    seed(&dir);
    let mut p = Player::new(&dir, From::Game);
    let rows = p.rows();
    p.go(find(&rows, "brightness"));
    let (list, lines) = p.save_for().unwrap();
    assert_eq!(lines[0], Line::Switch, "{list:?}");
    let before = files(&dir);
    p.send(Event::Set(save::ALL.into(), Value::Index(1)));
    let every = lines.iter().rposition(|l| matches!(l, Line::Place(_))).unwrap();
    p.send(Event::Choose(every));
    let defaults = std::fs::read_to_string(dir.join("play-settings.txt")).unwrap();
    assert!(defaults.contains("brightness = 1") && defaults.contains("black_level = 32"), "{defaults}");
    p.send(Event::Undo);
    assert_eq!(files(&dir), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_that_cant_be_written_is_said_and_nothing_claims_otherwise() {
    let dir = folder("save-for-fail");
    seed(&dir);
    let mut p = Player::new(&dir, From::Game);
    let rows = p.rows();
    p.go(find(&rows, "brightness"));
    let (_, lines) = p.save_for().unwrap();
    let kind = lines.iter().position(|l| p.place_of(l).is_some_and(|x| matches!(x.scope, Scope::Cabinet(_))));
    // A folder where the file should be: it can't be read or written.
    std::fs::remove_file(dir.join("scopes/kind-driving.txt")).unwrap();
    std::fs::create_dir(dir.join("scopes/kind-driving.txt")).unwrap();
    let before = files(&dir);
    p.send(Event::Choose(kind.unwrap()));
    let said = p.pages.toasts.last().expect("a toast");
    assert_eq!((said.word.as_str(), said.button.as_deref()), ("Failed:", None), "{said:?}");
    assert!(p.pages.undo.is_empty());
    p.send(Event::Undo);
    assert_eq!(files(&dir), before);
    // And an undo that can't write says so.
    std::fs::remove_dir(dir.join("scopes/kind-driving.txt")).unwrap();
    p.go(find(&rows, "brightness"));
    p.save_for().unwrap();
    p.send(Event::Choose(kind.unwrap()));
    assert_eq!(p.pages.undo.len(), 1);
    std::fs::remove_file(dir.join("scopes/kind-driving.txt")).unwrap();
    std::fs::create_dir(dir.join("scopes/kind-driving.txt")).unwrap();
    p.send(Event::Undo);
    let said = p.pages.toasts.last().expect("a toast");
    assert_eq!(said.word, "Failed:", "{said:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn undo_is_gone_once_anything_else_is_changed() {
    let dir = folder("save-for-later");
    seed(&dir);
    let mut p = Player::new(&dir, From::Game);
    let rows = p.rows();
    p.go(find(&rows, "brightness"));
    let (_, lines) = p.save_for().unwrap();
    p.send(Event::Choose(lines.iter().position(|l| matches!(l, Line::Place(_))).unwrap()));
    assert_eq!(p.pages.undo.len(), 1);
    p.send(Event::Set("brightness".into(), Value::Number(2.0)));
    assert!(p.pages.undo.is_empty());
    let before = files(&dir);
    p.send(Event::Undo);
    assert_eq!(files(&dir), before);
    // A file changed from outside: what was changed since stays.
    p.go(find(&rows, "brightness"));
    p.save_for().unwrap();
    p.send(Event::Choose(lines.iter().rposition(|l| matches!(l, Line::Place(_))).unwrap()));
    let file = dir.join("play-settings.txt");
    let text = std::fs::read_to_string(&file).unwrap().replace("brightness = 2", "brightness = 3");
    std::fs::write(&file, text).unwrap();
    p.send(Event::Undo);
    assert!(std::fs::read_to_string(&file).unwrap().contains("brightness = 3"));
    assert_eq!(p.pages.toasts.last().unwrap().word, "Failed:");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn search_finds_rows_by_name_old_name_and_help_and_only_those_shown() {
    let dir = folder("save-for-find");
    seed(&dir);
    let mut p = Player::new(&dir, From::Game);
    p.idle();
    p.idle();
    p.frame(Some(egui::Key::Slash), Default::default());
    p.idle();
    assert!(p.pages.find.is_some(), "/ opens it");
    p.send(Event::Query("smooth motion".into()));
    p.idle();
    let found: Vec<_> = p.pages.find.as_ref().unwrap().matches().iter().map(|f| f.id.clone()).collect();
    assert_eq!(found.first().map(String::as_str), Some("smooth"), "{found:?}");
    p.frame(Some(egui::Key::Enter), Default::default());
    p.idle();
    p.idle();
    assert!(p.pages.find.is_none());
    assert_eq!((p.pages.section, p.pages.focused.as_deref()), (Section::Speed, Some("smooth")));
    // Controls' rows, a tuning page's too; and Fine tuning's.
    let rows = p.rows();
    let pedal = find(&rows, "pedal_dead").name.clone();
    p.send(Event::Find);
    p.send(Event::Query(pedal.clone()));
    p.send(Event::Choose(0));
    p.idle();
    p.idle();
    assert_eq!((p.pages.section, p.pages.focused.as_deref()), (Section::Controls, Some("pedal_dead")));
    // A link game has no in-between frames row, and the search none either.
    let ids = |p: &mut Player| p.rows().into_iter().map(|r| r.id).collect::<Vec<_>>();
    assert!(ids(&mut p).contains(&"smooth".to_string()));
    assert!(!ids(&mut Player::new(&dir, From::Link(2))).contains(&"smooth".to_string()));
    // Over a game a setting the dock has is found there, by its old name too,
    // and opens the dock on its cell; B returns to the row left.
    p.pages.pages_only = false;
    for (words, id) in [("lighting", "shading"), ("glow", "bloom"), ("edge smoothing", "smoothing"), ("gamma", "gamma")]
    {
        let mut p = Player::new(&dir, From::Game);
        p.idle();
        p.idle();
        let was = (p.pages.section, p.pages.focused.clone());
        p.send(Event::Find);
        p.send(Event::Query(words.into()));
        // ("Lighting" is also the frame's own setting, so it comes too.)
        let matches = p.pages.find.as_ref().unwrap().matches();
        let at = matches.iter().position(|f| f.id == id).unwrap_or_else(|| panic!("{words}: {matches:?}"));
        let found = matches[at].clone();
        assert!(found.dock && found.place.starts_with("Over the game · "), "{words}: {found:?}");
        p.send(Event::Choose(at));
        p.idle();
        p.idle();
        assert!(p.pages.tune.is_some(), "{words}");
        assert_eq!(p.pages.focused.as_deref(), Some(id), "{words}");
        p.send(Event::Back);
        p.idle();
        assert_eq!((p.pages.section, p.pages.focused.clone()), was, "{words}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_value_saved_past_a_place_in_between_stays_this_games_too() {
    let dir = folder("save-for-between");
    seed(&dir);
    let mut p = Player::new(&dir, From::Game);
    let rows = p.rows();
    p.go(find(&rows, "gamma"));
    let (_, lines) = p.save_for().unwrap();
    let every = lines.iter().position(|l| p.place_of(l).is_some_and(|x| x.scope == Scope::Default));
    p.send(Event::Choose(every.unwrap()));
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
    assert!(read("play-settings.txt").contains("gamma = 1.20"));
    assert!(read("daytona/settings.txt").contains("gamma = 1.20"), "driving games say 1.05");
    let said = p.pages.toasts.last().or(None).map(|t| t.text.clone());
    assert!(p.pages.kit.has_toast(save::UNDO) || said.is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_place_is_chosen_by_a_press_and_the_switchs_remove_line_names_its_row() {
    let dir = folder("save-for-press");
    seed(&dir);
    let mut p = Player::new(&dir, From::Game);
    let rows = p.rows();
    p.go(find(&rows, "brightness"));
    let (_, lines) = p.save_for().unwrap();
    assert_eq!(lines[0], Line::Switch);
    p.send(Event::Set(save::ALL.into(), Value::Index(1)));
    let (list, _) = p.pages.save.as_ref().and_then(SaveList::list).unwrap();
    let said = format!("{:?}", list.items.last());
    assert!(said.contains("setting for Brightness"), "{said}");
    // The list opens on the place in use; down is the next.
    let before = files(&dir);
    p.frame(Some(egui::Key::ArrowDown), Default::default());
    p.frame(Some(egui::Key::Enter), Default::default());
    p.idle();
    assert!(p.pages.save.is_none(), "chosen");
    assert_eq!(p.pages.undo.len(), 1);
    assert_ne!(files(&dir), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_failed_undo_can_be_tried_again() {
    let dir = folder("save-for-retry");
    seed(&dir);
    let mut p = Player::new(&dir, From::Game);
    let rows = p.rows();
    p.go(find(&rows, "brightness"));
    let before = files(&dir);
    let (_, lines) = p.save_for().unwrap();
    let kind = lines.iter().position(|l| p.place_of(l).is_some_and(|x| matches!(x.scope, Scope::Cabinet(_))));
    p.send(Event::Choose(kind.unwrap()));
    let file = dir.join("scopes/kind-driving.txt");
    let saved = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    p.send(Event::Undo);
    assert_eq!(p.pages.undo.len(), 1, "still to undo");
    std::fs::remove_dir(&file).unwrap();
    std::fs::write(&file, saved).unwrap();
    p.send(Event::Undo);
    let now = files(&dir);
    for (file, text) in &before {
        assert!(differing(text, &now[file]).is_empty(), "{file}: {}", now[file]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_pads_view_undoes_only_while_the_toast_offers_it() {
    for (name, wait, undone) in [("save-for-view", 0.0, true), ("save-for-view-late", 60.0, false)] {
        let dir = folder(name);
        seed(&dir);
        let mut p = Player::new(&dir, From::Game);
        let rows = p.rows();
        p.go(find(&rows, "brightness"));
        let before = files(&dir);
        let (_, lines) = p.save_for().unwrap();
        p.send(Event::Choose(lines.iter().rposition(|l| matches!(l, Line::Place(_))).unwrap()));
        let saved = files(&dir);
        assert_ne!(saved, before);
        p.idle();
        p.time += wait;
        p.idle();
        p.idle();
        p.pages.feed(&[(Nav::View, false)]);
        p.idle();
        p.idle();
        assert_eq!(files(&dir), if undone { before } else { saved }, "after {wait} s");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn undoing_a_style_saved_for_every_game_keeps_what_else_the_file_holds() {
    let dir = folder("save-for-held");
    seed(&dir);
    let file = dir.join("play-settings.txt");
    std::fs::write(&file, "rom = x\nrecent = daytona\nvrr = true\naa = 2\ngamma = 1.10\n").unwrap();
    let mut p = Player::new(&dir, From::Game);
    let rows = p.rows();
    p.go(find(&rows, "preset"));
    let before = files(&dir);
    let (_, lines) = p.save_for().unwrap();
    let every = lines.iter().position(|l| p.place_of(l).is_some_and(|x| x.scope == Scope::Default));
    p.send(Event::Choose(every.unwrap()));
    p.send(Event::Undo);
    assert_eq!(files(&dir), before);
    p.s.vrr = false;
    p.s.save();
    assert!(!Settings::for_test_in(&dir).vrr, "{}", std::fs::read_to_string(&file).unwrap());
    std::fs::remove_dir_all(dir).unwrap();
}

/// The live dock, over files, by the keyboard.
impl Player {
    fn key(&mut self, key: egui::Key) -> &mut Player {
        self.frame(Some(key), Default::default());
        self.idle();
        self.idle();
        self
    }

    fn keys(&mut self, n: usize, key: egui::Key) -> &mut Player {
        for _ in 0..n {
            self.key(key);
        }
        self
    }

    fn undo(&mut self) -> &mut Player {
        self.frame(Some(egui::Key::Z), egui::Modifiers::COMMAND);
        self.idle();
        self.idle();
        self
    }

    /// A pad press, as the player hands it on.
    fn pad(&mut self, nav: Nav) -> &mut Player {
        self.pages.feed(&[(nav, false)]);
        self.idle();
        self.idle();
        self.idle();
        self
    }

    /// The Picture page over the game, with its row `id` focused.
    fn picture_row(&mut self, id: &str) {
        self.pages.section = Section::Picture;
        self.pages.stale = true;
        self.idle();
        self.pages.kit.focus(id);
        self.idle();
        self.idle();
    }

    /// The dock, opened from "Tune over the game".
    fn dock(dir: &Path) -> Player {
        seed(dir);
        let mut p = Player::new(dir, From::Game);
        p.picture_row(tune::OVER);
        p.key(egui::Key::Enter);
        assert!(p.pages.tune.is_some());
        p
    }

    fn own(&mut self, dir: &Path, key: &str) -> Option<String> {
        let text = std::fs::read_to_string(dir.join("daytona/settings.txt")).unwrap();
        let line = format!("{key} = ");
        text.lines().find_map(|l| l.strip_prefix(&line)).map(String::from)
    }

    /// Choose "Save for…" for the driving games.
    fn save_for_driving(&mut self) {
        self.save_for().expect("the list");
        self.save_for_driving_from_open();
    }

    fn save_for_driving_from_open(&mut self) {
        let (_, lines) = self.pages.save.as_ref().and_then(SaveList::list).expect("the list");
        let driving = |p: &Player, l: &Line| {
            p.place_of(l).is_some_and(|x| matches!(x.scope, Scope::Cabinet(romset::Cabinet::Driving)))
        };
        let i = lines.iter().position(|l| driving(self, l)).expect("driving games");
        self.send(Event::Choose(i));
        self.idle();
    }
}

fn driving(dir: &Path) -> BTreeMap<String, String> {
    let text = &files(dir)["scopes/kind-driving.txt"];
    text.lines().filter_map(|l| l.split_once(" = ")).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// A change taken back, by View, by hand or by Del, is not saved.
#[test]
fn save_for_in_the_dock_offers_only_what_still_differs() {
    use egui::Key;
    for way in ["view", "hand", "del"] {
        let dir = folder(&format!("dock-taken-back-{way}"));
        let mut p = Player::dock(&dir);
        // Screen filter and Curve.
        p.key(Key::ArrowDown).key(Key::ArrowRight).keys(3, Key::ArrowDown).key(Key::ArrowRight);
        // Brightness and Gamma.
        p.key(Key::Tab).key(Key::ArrowRight).key(Key::ArrowDown).key(Key::ArrowRight);
        assert_eq!(p.own(&dir, "gamma").as_deref(), Some("1.25"), "{way}");
        match way {
            "view" => drop(p.undo()),
            "hand" => drop(p.key(Key::ArrowLeft)),
            _ => {
                p.key(Key::ArrowLeft).key(Key::ArrowRight).key(Key::Delete);
                // (Its own 1.20 is gone with Del: put back by hand.)
                p.keys(3, Key::ArrowRight);
            }
        }
        assert_eq!(p.own(&dir, "gamma").as_deref(), Some("1.20"), "{way}");
        p.save_for_driving();
        let saved = driving(&dir);
        assert_eq!(saved["gamma"], "1.05", "{way}: {saved:?}");
        assert_eq!(saved["brightness"], "2", "{way}: {saved:?}");
        assert!(saved.contains_key("shader"), "{way}: {saved:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// A setting that was inherited is inherited again once taken back: View
/// leaves no line of the game's own, for it or for the picture style the
/// change turned Custom.
#[test]
fn a_change_taken_back_leaves_no_line_of_the_games_own() {
    use egui::Key;
    let dir = folder("dock-inherited");
    seed(&dir);
    let kind = dir.join("scopes/kind-driving.txt");
    let text = std::fs::read_to_string(&kind).unwrap() + "bloom = 50\n";
    std::fs::write(&kind, text).unwrap();
    let mut p = Player::new(&dir, From::Game);
    p.picture_row(tune::OVER);
    p.key(Key::Enter).keys(tune::RENDERING, Key::Tab).keys(3, Key::ArrowDown);
    let before = files(&dir);
    assert_eq!(p.own(&dir, "bloom"), None);
    p.key(Key::ArrowRight);
    assert!(p.own(&dir, "bloom").is_some());
    p.undo();
    assert_eq!((p.own(&dir, "bloom"), p.own(&dir, "preset")), (None, None), "{:?}", files(&dir));
    assert!(differing(&before["daytona/settings.txt"], &files(&dir)["daytona/settings.txt"]).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

/// One undo takes back all of a cell's steps, until another cell is gone to.
#[test]
fn one_undo_returns_a_cell_to_where_it_was_before_it_was_set() {
    use egui::Key;
    let dir = folder("dock-held");
    let mut p = Player::dock(&dir);
    p.key(Key::Tab);
    let was = p.scene().s.brightness;
    p.keys(3, Key::ArrowRight).undo();
    assert_eq!(p.scene().s.brightness, was, "keys");
    for _ in 0..3 {
        p.pad(Nav::Right);
    }
    p.pad(Nav::View);
    assert_eq!(p.scene().s.brightness, was, "pad");
    p.key(Key::ArrowRight).key(Key::ArrowDown).key(Key::ArrowUp);
    p.keys(2, Key::ArrowRight).undo();
    assert_eq!(p.scene().s.brightness, was + 1, "since it was come back to");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Saving one setting leaves the visit's others to be saved, and View takes
/// the save back, also once its notice has gone.
#[test]
fn after_a_save_the_dock_says_so_and_keeps_the_other_changes() {
    use egui::Key;
    let dir = folder("dock-saved-one");
    let mut p = Player::dock(&dir);
    p.key(Key::Tab).key(Key::ArrowRight).key(Key::ArrowDown).key(Key::ArrowRight);
    p.key(Key::ArrowDown).key(Key::ArrowRight);
    let (list, _) = p.save_for().unwrap();
    assert!(format!("{list:?}").contains("All 3 settings"), "{list:?}");
    p.send(Event::Set(save::ALL.into(), Value::Index(0)));
    let before = files(&dir);
    p.save_for_driving_from_open();
    assert_ne!(files(&dir), before);
    assert!(p.texts.iter().any(|t| t == "Undo the save"), "{:?}", p.texts);
    let (list, _) = p.save_for().unwrap();
    assert!(format!("{list:?}").contains("All 2 settings"), "{list:?}");
    p.send(Event::Close);
    p.time += 60.0;
    p.idle();
    p.pad(Nav::View);
    assert_eq!(files(&dir), before, "View");
    let (list, _) = p.save_for().unwrap();
    assert!(format!("{list:?}").contains("All 3 settings"), "{list:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// With the switch on, "This game" has its tick and no one row's value.
#[test]
fn all_changes_show_no_one_value_for_this_game() {
    use egui::Key;
    let dir = folder("dock-this-game");
    let mut p = Player::dock(&dir);
    p.key(Key::Tab).key(Key::ArrowRight).key(Key::ArrowDown).key(Key::ArrowRight);
    let (list, _) = p.save_for().unwrap();
    let text = format!("{list:?}");
    assert!(text.contains("name: \"This game\", value: \"\""), "{text}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Search from the Compare row does not turn Compare on; a CRT control is
/// found with the filter off, and leads to the filter.
#[test]
fn search_opens_the_dock_without_compare_and_finds_the_crt_controls() {
    for (query, name) in [("brightness", "Brightness"), ("curve", "Curve"), ("screen glow", "CRT glow")] {
        let dir = folder(&format!("dock-search-{}", query.replace(' ', "-")));
        seed(&dir);
        let mut p = Player::new(&dir, From::Game);
        p.picture_row(tune::COMPARE);
        p.send(Event::Find);
        p.send(Event::Query(query.into()));
        p.send(Event::Choose(0));
        p.idle();
        p.idle();
        let tune = p.pages.tune.as_ref().expect("the dock");
        assert!(!tune.compare, "{query}");
        if query == "brightness" {
            assert_eq!(p.pages.focused.as_deref(), Some("brightness"));
        } else {
            assert_eq!((tune.tab, p.pages.focused.as_deref()), (0, Some(picture::FILTER)), "{query}");
            let said = format!("Turn a CRT filter on first: {name} is one of its controls.");
            assert!(p.texts.iter().any(|t| t.contains(&said)), "{:?}", p.texts);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
