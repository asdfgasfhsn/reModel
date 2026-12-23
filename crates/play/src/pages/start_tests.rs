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
        let mut r = Rig { start: Start::default(), ctx, rom, default_rom, frames: 0 };
        r.start.kit.set_source(Source::Pad);
        r.settle();
        r
    }

    fn frame(&mut self, pad: &[Nav]) -> Vec<Out> {
        self.frames += 1;
        let pad: Vec<(Nav, bool)> = pad.iter().map(|&n| (n, false)).collect();
        let input = gallery::input(egui::vec2(1280.0, 720.0), self.frames);
        let (start, facts) = (&mut self.start, Facts { rom: &self.rom, default_rom: self.default_rom });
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

    fn shows(&self, text: &str) -> bool {
        self.start.kit.painted(text)
    }

    /// The folder the chooser lists, and the focused row.
    fn at(&self) -> (PathBuf, String) {
        let c = self.start.chooser.as_ref().expect("the chooser is open");
        let screen = c.screen(true);
        (c.dir.clone(), self.start.kit.focused_row(&screen).unwrap_or_default().to_string())
    }
}

#[test]
fn the_start_page_by_pad_alone() {
    let root = tmp("page");
    let mut r = Rig::new(root.clone(), true);
    assert!(r.shows("WHERE ARE YOUR GAMES?"));
    // Look again is the second row.
    r.press(Nav::Down);
    assert_eq!(r.press(Nav::Accept), [Out::Rescan]);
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
    r.start.scanned(&Found { root: root.clone(), sets: Vec::new(), files: 14, readable: true });
    r.settle();
    assert!(r.shows("NO GAMES FOUND HERE"));
    assert!(r.shows("Choose another folder"));
    r.press(Nav::Down);
    r.press(Nav::Down);
    r.press(Nav::Accept);
    assert!(r.start.which && r.shows("Games that work"));
    r.press(Nav::Back);
    assert!(!r.start.which && !r.start.quitting);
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
    assert!(r.shows("WHERE ARE YOUR GAMES?") || r.shows("NO GAMES FOUND HERE"));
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
    assert!(r.shows("LOOKING FOR GAMES") && r.shows("Stop"), "nobody has polled: it is still in flight");
    r.frame(&[Nav::Back]);
    assert!(!r.start.busy() && r.start.poll().is_none(), "stopped");
    assert!(r.start.last.is_none(), "and nothing of it is kept");
    r.start.scan(a.clone());
    r.start.scan(b.clone());
    let from = Instant::now();
    let found = loop {
        if let Some(found) = r.start.poll() {
            break found;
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
    assert!(r.shows("CHOOSE THE PHOTOS FOLDER"));
    assert!(r.start.chooser.as_ref().is_some_and(|c| c.counts.len() == 1), "only the listed folder");
    // The last row of its own group.
    r.press(Nav::Down);
    assert_eq!(r.press(Nav::Accept), [Out::Use(Folder::Photos, None)]);
    fs::remove_dir_all(&root).unwrap();
}
