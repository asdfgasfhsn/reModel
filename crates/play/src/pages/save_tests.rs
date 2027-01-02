//! Remove, Undo and the search, on real files: for every row and
//! every place, what is written and that Undo puts it back to the byte.

use super::tests::{inherit_of, with_view, From, Scene};
use super::*;
use crate::settings::KEYS;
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
    game: &'static str,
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
        Player {
            ctx,
            pages: Pages::default(),
            s: Settings::for_test_in(dir),
            joy,
            from,
            game: "daytona",
            time: 1.0,
            texts: Vec::new(),
        }
    }

    /// The game whose settings the screen is about.
    fn set(&self) -> Option<&'static str> {
        (self.from != From::Launcher).then_some(self.game)
    }

    fn scene(&mut self) -> Scene {
        let game = romset::games::playable(self.game).unwrap();
        let (s, inherit) = match self.set() {
            Some(set) => (self.s.resolve(set).0, Some(inherit_of(&mut self.s, set))),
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
}

/// The row `id` of `rows`.
fn find<'a>(rows: &'a [Found], id: &str) -> &'a Found {
    rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id}"))
}

#[test]
fn del_takes_a_value_from_where_it_is_marked_and_undo_puts_it_back() {
    let dir = folder("save-for-del");
    for (id, file) in [("light", "daytona/settings.txt"), ("pedal_dead", "daytona/settings.txt")] {
        seed(&dir);
        let mut p = Player::new(&dir, From::Game);
        let rows = p.rows();
        p.go(find(&rows, id));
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

/// X in a game's settings on a value the kind of cabinet sets: this game gets
/// Settings' value as its own, and the other driving games keep theirs.
#[test]
fn del_in_a_game_leaves_the_other_games_of_the_kind_theirs() {
    let dir = folder("del-kind");
    for id in ["light", "pedal_dead"] {
        seed(&dir);
        let mut p = Player::new(&dir, From::Game);
        let kind = |p: &mut Player| (p.s.resolve("srallyc").0.tuning.pedal.dead, p.s.resolve("srallyc").0.gamma);
        let others = kind(&mut p);
        // (The game's own line goes first; then the kind's is what counts.)
        let rows = p.rows();
        p.go(find(&rows, id));
        for _ in 0..3 {
            p.frame(Some(egui::Key::Delete), Default::default());
            p.idle();
            p.go(find(&rows, id));
        }
        assert_eq!(files(&dir)["scopes/kind-driving.txt"], SEED[2].1, "{id}");
        assert_eq!(kind(&mut p), others, "{id}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn search_finds_rows_by_name_old_name_and_help_and_only_those_shown() {
    let dir = folder("save-for-find");
    seed(&dir);
    let mut p = Player::new(&dir, From::Launcher);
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
    assert_eq!((p.pages.section, p.pages.focused.as_deref()), (Section::Display, Some("smooth")));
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
    p.key(Key::Enter).keys(tune::RENDERING, Key::Tab).keys(3, Key::ArrowRight);
    let before = files(&dir);
    assert_eq!(p.own(&dir, "bloom"), None);
    p.key(Key::ArrowUp);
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
    p.keys(3, Key::ArrowUp).undo();
    assert_eq!(p.scene().s.brightness, was, "keys");
    for _ in 0..3 {
        p.pad(Nav::Up);
    }
    p.pad(Nav::View);
    assert_eq!(p.scene().s.brightness, was, "pad");
    p.key(Key::ArrowUp).key(Key::ArrowRight).key(Key::ArrowLeft);
    p.keys(2, Key::ArrowUp).undo();
    assert_eq!(p.scene().s.brightness, was + 1, "since it was come back to");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Search over a game does not turn Compare on; a CRT control is
/// found with the filter off, and leads to the filter.
#[test]
fn search_opens_the_dock_without_compare_and_finds_the_crt_controls() {
    for (query, name) in [("brightness", "Brightness"), ("curve", "Curve"), ("screen glow", "CRT glow")] {
        let dir = folder(&format!("dock-search-{}", query.replace(' ', "-")));
        seed(&dir);
        let mut p = Player::new(&dir, From::Game);
        p.picture_row(tune::OVER);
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

/// The crosshairs' settings open from every place that has their row: over a
/// game in the live dock, from the launcher as a page. What is set there is
/// this game's, and Back returns to the row.
#[test]
fn the_crosshairs_are_set_from_each_place_and_back_returns_there() {
    let dir = folder("crosshairs");
    for from in [From::Game, From::GamePage] {
        for section in [Section::Cabinet, Section::Picture, Section::Controls] {
            seed(&dir);
            let mut p = Player::new(&dir, from);
            p.game = "hotd";
            p.pages.kinds.0 = vec![romset::games::find("hotd").unwrap()];
            p.pages.section = section;
            p.pages.stale = true;
            p.idle();
            p.pages.kit.focus(sight::LINK);
            p.idle();
            p.idle();
            assert_eq!(p.pages.focused.as_deref(), Some(sight::LINK), "{from:?} {section:?}");
            p.send(Event::Activate(sight::LINK.into()));
            p.idle();
            p.idle();
            let dock = p.pages.tune.as_ref().map(|t| t.tab);
            assert_eq!(dock, (from == From::Game).then_some(tune::SIGHT), "{section:?}");
            assert_eq!(p.pages.fine, (from == From::GamePage).then_some(sight::PAGE), "{section:?}");
            assert_eq!(p.pages.focused.as_deref(), Some("crosshair"), "{from:?} {section:?}");
            p.send(Event::Set("crosshair_size".into(), Value::Number(150.0)));
            p.send(Event::Set("crosshair_2".into(), Value::Index(2)));
            if from == From::GamePage {
                // (As the page is before it is set beside the launcher's box.)
                let (scene, mut full) = (p.scene(), false);
                let prefs = Prefs { fullscreen: &mut full, overlay: None, vrr: None };
                let screen = with_view(&scene, |view| p.pages.build(&scene.s, &prefs, view).0);
                let Layout::Page(page) = screen.layout else { panic!("a page") };
                assert!(page.preview.is_some_and(|v| v.sights.is_some()), "{section:?}");
            }
            let sights = |p: &mut Player, id: &str| p.s.resolve(id).0.sights;
            let set = sights(&mut p, "hotd");
            assert_eq!((set.size, set.colours[1]), (150, crate::sight::Colour::Yellow), "{from:?} {section:?}");
            assert_eq!(sights(&mut p, "vcop"), Default::default());
            p.send(Event::Back);
            p.idle();
            p.idle();
            assert!(p.pages.tune.is_none() && p.pages.fine.is_none());
            assert_eq!((p.pages.section, p.pages.focused.as_deref()), (section, Some(sight::LINK)), "{from:?}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// A Model 3 set's own value is handed back from its settings in the launcher
/// (X on its row), and Undo puts it back, as a Model 2 game's.
#[test]
fn a_model_3_sets_own_value_is_handed_back() {
    let dir = folder("handed-back-m3");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("model3/scud")).unwrap();
    let file = dir.join("model3/scud/settings.txt");
    std::fs::write(&file, "gamma = 1.20\nsfx_db = 3\n").unwrap();
    let mut s = Settings::for_test_in(&dir);
    let set = Some("model3/scud");
    let i = crate::m3::menu::inherit(&mut s, "scud", true);
    assert!(i.is_own("gamma") && i.is_own("sfx_db") && !i.is_own("brightness"));
    let mut pages = Pages::default();
    let what = "this game's own setting".to_string();
    pages.todo = Some(Todo::Remove { scope: None, keys: vec!["gamma"], what });
    assert!(pages.commit(&mut s, set));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "sfx_db = 3\n");
    assert!(!crate::m3::menu::inherit(&mut s, "scud", true).is_own("gamma"));
    pages.todo = Some(Todo::Undo);
    assert!(pages.commit(&mut s, set));
    assert_eq!(s.resolve("model3/scud").0.get("gamma"), "1.20");
    std::fs::remove_dir_all(dir).unwrap();
}
