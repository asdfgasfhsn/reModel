//! The start page, the chooser and the scan's page, driven as the player
//! drives them, by pad.

use super::*;
use crate::kit::gallery;
use std::fs;
use std::time::Instant;

struct Rig {
    start: Start,
    ctx: egui::Context,
    rom: PathBuf,
    default_rom: bool,
    /// `Facts::hidden`: experimental games found and not listed.
    hidden: usize,
    frames: usize,
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("remodel-start-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

impl Rig {
    fn new(rom: PathBuf, default_rom: bool) -> Rig {
        let ctx = gallery::context(egui::vec2(1280.0, 720.0));
        let mut r = Rig { start: Start::default(), ctx, rom, default_rom, hidden: 0, frames: 0 };
        r.start.kit.set_source(Source::Pad);
        r.settle();
        r
    }

    fn frame(&mut self, pad: &[Nav]) -> Vec<Out> {
        self.run(pad, Vec::new())
    }

    fn run(&mut self, pad: &[Nav], events: Vec<egui::Event>) -> Vec<Out> {
        self.frames += 1;
        let pad: Vec<(Nav, bool)> = pad.iter().map(|&n| (n, false)).collect();
        let mut input = gallery::input(egui::vec2(1280.0, 720.0), self.frames);
        input.events = events;
        let (start, facts) = (
            &mut self.start,
            Facts { rom: &self.rom, default_rom: self.default_rom, open: true, logo: None, hidden: self.hidden },
        );
        let mut out = Vec::new();
        let mut drawn = self.ctx.run_ui(input, |ui| out = start.ui(ui.ctx(), &pad, &facts));
        drawn.textures_delta.clear();
        out
    }

    /// Frames until the threads have said all they will.
    fn settle(&mut self) {
        let from = Instant::now();
        for i in 0.. {
            assert!(from.elapsed() < Duration::from_secs(20), "a thread has not ended");
            self.frame(&[]);
            if i >= 3 && self.start.chooser.as_ref().is_none_or(|c| !c.waiting()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn press(&mut self, nav: Nav) -> Vec<Out> {
        let mut out = self.frame(&[nav]);
        out.extend(self.frame(&[]));
        self.settle();
        out
    }

    fn events(&mut self, events: Vec<egui::Event>) -> Vec<Out> {
        let mut out = self.run(&[], events);
        out.extend(self.frame(&[]));
        self.settle();
        out
    }

    fn key(&mut self, key: egui::Key) -> Vec<Out> {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        self.events(vec![event(true), event(false)])
    }

    fn click_at(&mut self, pos: egui::Pos2) -> Vec<Out> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut out = self.run(&[], vec![egui::Event::PointerMoved(pos), button(true)]);
        out.extend(self.run(&[], vec![button(false)]));
        // (A hint's press is acted on in the next frame.)
        out.extend(self.frame(&[]));
        out.extend(self.frame(&[]));
        self.settle();
        out
    }

    fn click(&mut self, row: &str) -> Vec<Out> {
        let at = self.start.kit.row_rect(row).expect("the row is drawn").center();
        self.click_at(at)
    }

    fn shows(&self, text: &str) -> bool {
        self.start.kit.painted(text)
    }

    /// The folder the chooser lists, and the focused row.
    fn at(&self) -> (PathBuf, String) {
        let c = self.start.chooser.as_ref().expect("the chooser is open");
        let screen = c.screen();
        (c.dir.clone(), self.start.kit.focused_row(&screen).unwrap_or_default().to_string())
    }
}

#[test]
fn the_start_page_by_pad_alone() {
    let root = tmp("page");
    let mut r = Rig::new(root.clone(), true);
    assert!(r.shows("Where are your games?"));
    // Look again is the second row.
    r.press(Nav::Down);
    assert_eq!(r.press(Nav::Accept), [Out::Use(Folder::Roms, Some(root.clone()))]);
    // Back asks first, on Stay.
    assert_eq!(r.press(Nav::Back), []);
    assert_eq!(r.press(Nav::Accept), []);
    assert!(!r.start.quitting);
    r.press(Nav::Back);
    r.press(Nav::Up);
    assert_eq!(r.press(Nav::Accept), [Out::Quit]);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_folder_with_nothing_to_play_says_where_it_looked_and_lists_what_works() {
    let root = tmp("wrong");
    let mut r = Rig::new(root.clone(), false);
    r.start.scanned(&Found {
        root: root.clone(),
        sets: Vec::new(),
        files: 14,
        readable: true,
        empty: false,
        denied: false,
    });
    r.settle();
    assert!(r.shows("No games found here"));
    assert!(r.shows("Choose another folder"));
    r.press(Nav::Down);
    r.press(Nav::Down);
    r.press(Nav::Accept);
    assert!(r.start.which && r.shows("Games that work"));
    r.press(Nav::Back);
    assert!(!r.start.which && !r.start.quitting);
    fs::remove_dir_all(&root).unwrap();
}

/// A folder of experimental Model 3 sets alone, with them hidden: the start
/// page, not an empty launcher, saying what is there and how to list it.
#[test]
fn a_folder_of_experimental_games_alone_offers_to_list_them() {
    let root = tmp("experimental");
    let mut r = Rig::new(root.clone(), false);
    r.hidden = 2;
    r.start.scanned(&Found {
        root: root.clone(),
        sets: Vec::new(),
        files: 2,
        readable: true,
        empty: false,
        denied: false,
    });
    r.settle();
    assert!(r.shows("No games found here"));
    assert!(r.start.kit.painted_part("It holds 2 experimental games, not listed yet."));
    assert_eq!(r.press(Nav::Accept), [Out::ShowExperimental], "the first row");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_choosers_moves() {
    let root = tmp("moves");
    let games = root.join("model2");
    fs::create_dir_all(&games).unwrap();
    fs::create_dir_all(root.join("arcade/a")).unwrap();
    fs::write(games.join("vf2.zip"), b"x").unwrap();
    let mut r = Rig::new(games.clone(), false);
    r.press(Nav::Accept);
    // In the folder above the one in use, on it.
    assert_eq!(r.at(), (root.clone(), "d1".into()));
    assert!(r.shows("looks like 1 game") && r.shows("1 folder"));
    assert_eq!(r.press(Nav::Saves), [Out::Use(Folder::Roms, Some(games.clone()))]);
    assert!(r.start.chooser.is_none(), "using a folder closes the chooser");
    // Open it, then go up from it and come back to where it was.
    r.press(Nav::Accept);
    r.press(Nav::Accept);
    assert_eq!(r.at(), (games.clone(), "up".into()));
    // (On Up, X takes the folder that is listed.)
    assert_eq!(r.press(Nav::Saves), [Out::Use(Folder::Roms, Some(games.clone()))]);
    r.press(Nav::Accept);
    r.press(Nav::Accept);
    r.press(Nav::Accept);
    assert_eq!(r.at(), (root.clone(), "d1".into()));
    r.press(Nav::Up);
    assert_eq!(r.at().1, "d0");
    r.press(Nav::Back);
    assert!(r.start.chooser.is_none());
    assert!(r.shows("Where are your games?") || r.shows("No games found here"));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn unreadable_and_vanished_folders() {
    let root = tmp("gone");
    fs::create_dir_all(root.join("sub")).unwrap();
    let mut r = Rig::new(root.clone(), false);
    r.start.choose(Folder::Roms, Some(&root.join("vanished/inside")), true);
    r.settle();
    assert!(r.shows("This folder can't be read"), "{:?}", r.at());
    // It can't be used, and Up still works.
    assert_eq!(r.press(Nav::Saves), []);
    assert!(r.start.chooser.is_some() && r.start.kit.has_toast(FAILED));
    r.press(Nav::Accept);
    assert_eq!(r.at().0, root);
    // A folder that goes after it was listed.
    fs::remove_dir_all(root.join("sub")).unwrap();
    r.press(Nav::Down);
    r.press(Nav::Accept);
    assert_eq!(r.at().0, root.join("sub"));
    assert!(r.shows("This folder can't be read"));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn stop_drops_the_scan_and_a_new_scan_takes_the_old_ones_place() {
    let (a, b) = (tmp("scan-a"), tmp("scan-b"));
    let mut r = Rig::new(a.clone(), false);
    r.start.scan(a.clone());
    std::thread::sleep(QUIET);
    r.frame(&[]);
    r.frame(&[]);
    assert!(r.shows("Looking for games") && r.shows("Stop"), "nobody has polled: it is still in flight");
    r.frame(&[Nav::Back]);
    assert!(!r.start.busy() && r.start.poll(&a, false).is_none(), "stopped");
    assert!(r.start.last.is_none(), "and nothing of it is kept");
    r.start.scan(a.clone());
    r.start.scan(b.clone());
    let from = Instant::now();
    let found = loop {
        if let Some(found) = r.start.poll(&a, false) {
            break found.unwrap();
        }
        assert!(from.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(2));
    };
    assert_eq!(found.root, b);
    assert!(!r.start.busy());
    fs::remove_dir_all(&a).unwrap();
    fs::remove_dir_all(&b).unwrap();
}

#[test]
fn a_short_scan_shows_no_page_and_a_folder_for_photos_counts_no_games() {
    let root = tmp("photos");
    fs::create_dir_all(root.join("shots")).unwrap();
    let mut r = Rig::new(root.clone(), false);
    r.start.scan(root.clone());
    assert!(!r.start.covers(false, true), "nothing to see in the first moment");
    r.start.scan = None;
    r.start.choose(Folder::Photos, Some(&root.join("shots")), true);
    r.settle();
    assert!(r.shows("Choose your photos folder"));
    assert!(r.start.chooser.as_ref().is_some_and(|c| c.counts.len() == 1), "only the listed folder");
    // The last row of its own group.
    r.press(Nav::Down);
    assert_eq!(r.press(Nav::Accept), [Out::Use(Folder::Photos, None)]);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn keys_and_mouse_do_what_the_pad_does() {
    let root = tmp("keys");
    fs::create_dir_all(root.join("games/inner")).unwrap();
    let mut r = Rig::new(root.join("games"), false);
    r.start.choose(Folder::Roms, Some(&root.join("games")), false);
    r.settle();
    assert_eq!(r.at(), (root.clone(), "d0".into()));
    // S uses the highlighted folder.
    assert_eq!(r.key(egui::Key::S), [Out::Use(Folder::Roms, Some(root.join("games")))]);
    // A click on a row opens it; one on the hint uses the folder then listed.
    r.start.choose(Folder::Roms, Some(&root.join("games")), false);
    r.settle();
    r.click("d0");
    assert_eq!(r.at().0, root.join("games"));
    // The hint names what it would take: the focused row's folder.
    let hint = r.start.kit.text_at("Use games").or_else(|| r.start.kit.text_at("Use inner"));
    let hint = hint.expect("the hint is shown");
    assert_eq!(r.click_at(hint.center()), [Out::Use(Folder::Roms, Some(root.join("games")))]);
    // T opens a field for a path; Enter lists it, and the field goes.
    r.start.choose(Folder::Roms, Some(&root.join("games")), false);
    r.settle();
    r.key(egui::Key::T);
    assert!(r.start.kit.holds_keys(), "the field is open");
    let typed = format!("{}inner", std::path::MAIN_SEPARATOR);
    r.events(vec![egui::Event::Text(format!("{}{typed}", std::path::MAIN_SEPARATOR))]);
    r.key(egui::Key::Enter);
    assert!(!r.start.kit.holds_keys() && !r.shows("Path"));
    assert_eq!(r.at().0, PathBuf::from(format!("{}{}{typed}", root.display(), std::path::MAIN_SEPARATOR)));
    // Esc goes back.
    r.key(egui::Key::Escape);
    assert!(r.start.chooser.is_none());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_folder_with_no_way_up_has_its_own_row_and_that_is_the_one_used() {
    let top = PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" });
    let mut r = Rig::new(top.clone(), false);
    // (A place under it, so that the chooser starts at the top, on it.)
    r.start.choose(Folder::Roms, Some(&top), true);
    r.settle();
    assert_eq!(r.at(), (top.clone(), "here".into()));
    assert!(r.shows("This folder"));
    assert_eq!(r.press(Nav::Saves), [Out::Use(Folder::Roms, Some(top))]);
}

#[test]
fn a_typed_relative_path_is_made_absolute_and_has_a_way_up() {
    let root = tmp("relative");
    let mut r = Rig::new(root.clone(), false);
    r.start.choose(Folder::Roms, Some(&root), false);
    r.settle();
    r.key(egui::Key::T);
    let all = egui::Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    r.events(vec![all, egui::Event::Text("no-such-folder".into())]);
    r.key(egui::Key::Enter);
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(r.at(), (cwd.join("no-such-folder"), "up".into()));
    // And one in use given relative (`--rom sets`).
    r.start.choose(Folder::Roms, Some(Path::new("no-such-folder")), false);
    assert_eq!(r.start.chooser.as_ref().unwrap().dir, cwd);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn nothing_pressed_before_a_scan_shows_counts() {
    let root = tmp("early");
    let mut r = Rig::new(root.clone(), false);
    r.start.scan(root.clone());
    assert!(r.start.quiet() && !r.start.covers(false, false));
    r.frame(&[Nav::Back]);
    assert!(r.start.busy(), "Stop is not offered yet, so B is not it");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_missing_game_is_said_on_the_start_page_until_a_folder_is_scanned() {
    let root = tmp("why");
    let mut r = Rig::new(root.clone(), false);
    r.start.why = Some("No daytona there.".into());
    r.frame(&[]);
    assert!(r.start.kit.painted_part("No daytona there."));
    r.start.scan(root.clone());
    assert!(r.start.why.is_none());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_folder_that_cannot_be_read_takes_nothing_s_place() {
    let root = tmp("refused");
    let gone = root.join("gone");
    let mut r = Rig::new(root.clone(), false);
    let mut scanned = |folder: &PathBuf, games: bool| {
        r.start.scan(folder.clone());
        let from = Instant::now();
        loop {
            if let Some(out) = r.start.poll(&root, games) {
                return (out, r.start.last.clone().map(|l| l.root));
            }
            assert!(from.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    // Another folder, with or without games in the one in use.
    for games in [false, true] {
        let (out, last) = scanned(&gone, games);
        assert_eq!((out, last), (Err(format!("{UNREADABLE}.")), None), "{games}");
    }
    // The one in use, gone, with games loaded; and on a start with none, when the page says it.
    fs::remove_dir_all(&root).unwrap();
    assert!(scanned(&root, true).0.is_err());
    let (out, last) = scanned(&root, false);
    assert!(out.is_ok_and(|f| !f.readable) && last == Some(root.clone()));
}

#[test]
fn look_again_says_that_it_looked() {
    let mut r = Rig::new(tmp("again"), false);
    r.press(Nav::Down);
    let out = r.press(Nav::Accept);
    assert!(matches!(out.first(), Some(Out::Use(Folder::Roms, _))));
    assert!(r.start.kit.painted_part("Still nothing, Today "));
}

#[test]
fn a_drive_goes_by_its_own_name() {
    let drive = Place { name: "Drive".into(), value: "homelab".into(), path: PathBuf::new() };
    assert_eq!(place_words(&drive), ("homelab", "Drive"));
    let home = Place { name: "Home".into(), value: String::new(), path: PathBuf::new() };
    assert_eq!(place_words(&home), ("Home", ""));
}
