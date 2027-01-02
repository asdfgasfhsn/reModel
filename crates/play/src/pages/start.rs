//! The screens for choosing games: the start page when there are none, the
//! folder chooser (also System's folder rows) and the scan's progress. They
//! take the whole window and the input while they are up.

use super::esc;
use crate::folders::{self, allow, shown, Count, Found, Job, Listing, Place, Scan};
use crate::kit::spec::*;
use crate::kit::{Event, Input, Kit, Press, Source, Value};
use crate::launcher::Nav;
use crate::menu::{expand, Folder};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A scan shorter than this shows no page, so a cached start does not flash.
pub const QUIET: Duration = Duration::from_millis(300);
/// The logo's picture in the kit.
const LOGO: u64 = 1000;
const FAILED: &str = "folder-failed";
const UNREADABLE: &str = "that folder can't be read";

/// What the player asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// This folder from now on (None: the default again). The ROM folder is
    /// scanned, also when it is the one in use.
    Use(Folder, Option<PathBuf>),
    /// Turn System settings' "Show experimental games" on: the folder
    /// holds only games listed with it.
    ShowExperimental,
    Quit,
}

/// What the screens say besides their own state.
pub struct Facts<'a> {
    /// The ROM folder.
    pub rom: &'a Path,
    /// It is the one the player never chose.
    pub default_rom: bool,
    /// There are no games: the launcher's horizon is behind, and nothing else.
    pub open: bool,
    /// The launcher's logo.
    pub logo: Option<&'a egui::TextureHandle>,
    /// Games found that are listed only with "Show experimental games" on
    /// (`library::shown`): with nothing else, they are why there is no game.
    pub hidden: usize,
}

enum ListMsg {
    Listing(Listing),
    Count(PathBuf, Count),
}

struct Chooser {
    purpose: Folder,
    dir: PathBuf,
    listing: Option<Listing>,
    job: Job<ListMsg>,
    /// The listing's thread has said all it will.
    listed: bool,
    places: Vec<Place>,
    places_job: Option<Job<Vec<Place>>>,
    counts: HashMap<PathBuf, Count>,
    /// A path is being typed; whether the field has opened.
    typing: Option<bool>,
    /// The folder to come back to, once it is listed.
    from: Option<PathBuf>,
    /// The row with focus, which names what "Use" takes.
    focused: Option<String>,
}

/// List `dir`, then count its folders (for the ROM folder). `from`, the
/// folder come back from, is listed even past the most that are.
fn listing(dir: PathBuf, purpose: Folder, from: Option<PathBuf>) -> Job<ListMsg> {
    Job::start(move |tx, stop| {
        let mut l = folders::list(&dir, stop);
        if let Some(f) = from.filter(|f| l.more && f.parent() == Some(&dir) && !l.dirs.iter().any(|d| d.1 == *f)) {
            let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
            l.dirs.push((name, f));
        }
        let dirs = l.dirs.clone();
        if tx.send(ListMsg::Listing(l)).is_err() || purpose != Folder::Roms {
            return;
        }
        let count_of = folders::counted_in(&dir, stop);
        for (_, path) in dirs {
            let count = count_of(&path);
            if tx.send(ListMsg::Count(path, count)).is_err() {
                return;
            }
        }
    })
}

/// "3 files", "500+ folders".
fn counted(n: usize, more: bool, one: &str) -> String {
    format!("{n}{} {one}{}", if more { "+" } else { "" }, if n == 1 { "" } else { "s" })
}

/// A row's value: what the folder looks to hold.
fn value(c: &Count) -> String {
    match () {
        () if !c.readable => "can't be read".into(),
        () if !c.games.is_empty() => format!("looks like {}", counted(c.games.len(), c.more, "game")),
        () if c.folders > 0 => counted(c.folders, c.more, "folder"),
        () if c.files > 0 => counted(c.files, c.more, "file"),
        () => String::new(),
    }
}

/// The detail panel's words about a folder.
fn about(c: Option<&Count>) -> String {
    let Some(c) = c else { return "Looking…".into() };
    if c.unopened {
        return "Open it to see what it holds.".into();
    }
    if !c.readable {
        return format!("This folder can't be read.{}", allow(c.denied));
    }
    if c.games.is_empty() {
        return match (c.files, c.folders) {
            (0, 0) => "It is empty.".into(),
            _ => "No file or folder here is named as a game.".into(),
        };
    }
    let titles: Vec<&str> =
        c.games.iter().take(5).filter_map(|id| romset::games::find(id).ok()).map(|g| g.title).collect();
    let rest = c.games.len() - titles.len();
    let rest = if rest > 0 { format!(" and {rest} more") } else { String::new() };
    format!("Looks like {}: {}{rest}.", counted(c.games.len(), c.more, "game"), titles.join(", "))
}

/// The row a folder's page opens on.
fn first_row(dir: &Path) -> &'static str {
    match dir.parent() {
        Some(_) => "up",
        None => "here",
    }
}

impl Chooser {
    fn new(purpose: Folder, dir: PathBuf, from: Option<PathBuf>) -> Chooser {
        Chooser {
            purpose,
            job: listing(dir.clone(), purpose, from.clone()),
            dir,
            listing: None,
            listed: false,
            places: Vec::new(),
            places_job: Some(Job::start(|tx, _| {
                let _ = tx.send(folders::places());
            })),
            counts: HashMap::new(),
            typing: None,
            from,
            focused: None,
        }
    }

    /// Show `dir`, coming from `from`.
    fn go(&mut self, kit: &mut Kit, dir: PathBuf, from: Option<PathBuf>) {
        self.job = listing(dir.clone(), self.purpose, from.clone());
        (self.dir, self.listing, self.listed, self.from) = (dir, None, false, from);
        kit.focus(first_row(&self.dir));
    }

    /// Take what the threads have sent.
    fn poll(&mut self, kit: &mut Kit) {
        if let Some(Ok(Some(p))) = self.places_job.as_ref().map(Job::poll) {
            self.places = p;
            self.places_job = None;
        }
        loop {
            let msg = match self.job.poll() {
                Ok(Some(msg)) => msg,
                Ok(None) => break,
                Err(()) => {
                    self.listed = true;
                    break;
                }
            };
            match msg {
                // (What is known of a folder that was opened stays.)
                ListMsg::Count(path, count) if count.unopened => {
                    self.counts.entry(path).or_insert(count);
                }
                ListMsg::Count(path, count) => {
                    self.counts.insert(path, count);
                }
                ListMsg::Listing(l) => {
                    let from = self.from.take();
                    if let Some(i) = from.and_then(|f| l.dirs.iter().position(|d| d.1 == f)) {
                        kit.focus(&format!("d{i}"));
                    }
                    self.counts.insert(self.dir.clone(), l.here.clone());
                    self.listing = Some(l);
                }
            }
        }
    }

    /// The folder the row `id` stands for.
    fn folder_of(&self, id: &str) -> Option<&Path> {
        let at = |i: &str| i.parse::<usize>().ok();
        match id.split_at_checked(1)? {
            ("d", i) => self.listing.as_ref()?.dirs.get(at(i)?).map(|d| d.1.as_path()),
            ("p", i) => self.places.get(at(i)?).map(|p| p.path.as_path()),
            _ => None,
        }
    }

    /// Whether a thread's word is still awaited.
    fn waiting(&self) -> bool {
        !self.listed || self.places_job.is_some()
    }

    /// What "Use" takes, by name: the focused row's folder, else the one
    /// shown.
    fn target_name(&self) -> String {
        let row = self.focused.as_deref().and_then(|id| {
            let at = id.get(1..)?.parse::<usize>().ok()?;
            match id.get(..1)? {
                "d" => Some(self.listing.as_ref()?.dirs.get(at)?.0.clone()),
                "p" => self.places.get(at).map(|p| place_words(p).0.to_string()),
                _ => None,
            }
        });
        let here = || self.dir.file_name().map_or_else(|| shown(&self.dir, 18), |n| n.to_string_lossy().into_owned());
        cut(&row.unwrap_or_else(here), 18)
    }

    fn screen(&self) -> Screen {
        let roms = self.purpose == Folder::Roms;
        let folder = |id: String, name: &str, value_text: &str, help: String| {
            let mut row = Row::link(&id, &cut(name, 40), value_text);
            row.help = help;
            row.scope_line = roms.then(|| "reModel only reads the folder: nothing in it is changed.".into());
            Entry::Row(row)
        };
        let mut rows = Vec::new();
        if self.typing.is_some() {
            let path = self.dir.display().to_string();
            rows.push(Entry::Row(Row::text("path", "Path", &path).help("A folder's path, then Enter.")));
        }
        // The folder itself: the way up, or where there is none, its own row.
        let (id, name) = match self.dir.parent() {
            Some(up) => ("up", format!("Up to {}", shown(up, 32))),
            None => ("here", "This folder".into()),
        };
        let here = self.dir.file_name().map_or_else(|| shown(&self.dir, 32), |n| n.to_string_lossy().into_owned());
        let help = match roms {
            true => format!("In {} now: {}", cut(&here, 30), about(self.counts.get(&self.dir))),
            false => format!("You are in {}.", cut(&here, 30)),
        };
        if id == "up" {
            let mut up = folder(id.into(), &name, "", "Go up one folder.".into());
            if let Entry::Row(row) = &mut up {
                row.scope_line = Some(help);
            }
            rows.push(up);
        } else {
            rows.push(folder(id.into(), &name, "", help));
        }
        let info = |id: &str, name: &str| Entry::Row(Row::info(id, name, "").help(name));
        match &self.listing {
            None => rows.push(info("wait", "Reading the folder…")),
            Some(l) => {
                for (i, (name, path)) in l.dirs.iter().enumerate() {
                    let c = self.counts.get(path);
                    let help = match c {
                        _ if !roms => "A folder.".into(),
                        c => about(c),
                    };
                    rows.push(folder(format!("d{i}"), name, &c.map(value).unwrap_or_default(), help));
                }
                if !l.here.readable {
                    rows.push(info("bad", "This folder can't be read"));
                }
                if l.more {
                    rows.push(info("more", "There are more: type a path"));
                }
            }
        }
        if !roms {
            rows.push(Entry::Row(Row::link("default", "Use the default", "").help("Back to reModel's own folder.")));
        }
        let places = self.places.iter().enumerate().map(|(i, p)| {
            let (name, value) = place_words(p);
            folder(format!("p{i}"), &cut(name, 24), value, "Open it to look inside.".into())
        });
        let heading = match self.purpose {
            Folder::Roms => "Choose your games folder",
            Folder::Packs => "Choose your texture packs folder",
            Folder::Photos => "Choose your photos folder",
        };
        let page = Page {
            heading: heading.into(),
            // (The path as typed: a group's heading is set in capitals.)
            // (Home in full: "~" says nothing here.)
            who: match shown(&self.dir, 40) {
                home if home == "~" => self.dir.display().to_string(),
                path => path,
            },
            groups: vec![Group::new("In this folder", rows), Group::new("Places", places.collect())],
            actions: vec![
                (Press::SaveFor, format!("Use {}", self.target_name())),
                (Press::Extra, "Type a path".into()),
            ],
            ..Page::default()
        };
        Screen { layout: Layout::Page(page), over: None }
    }
}

fn toast(text: String) -> crate::kit::Toast {
    crate::kit::Toast { id: FAILED.into(), word: "Failed:".into(), text, button: None }
}

/// `text`, its end cut off past `max` characters.
fn cut(text: &str, max: usize) -> String {
    match text.chars().count() > max {
        true => text.chars().take(max - 1).chain(['…']).collect(),
        false => text.to_string(),
    }
}

#[derive(Default)]
pub struct Start {
    pub kit: Kit,
    chooser: Option<Chooser>,
    scan: Option<Scan>,
    /// What the last scan found.
    last: Option<Found>,
    /// Said on the start page until a folder is scanned: why a folder was
    /// not taken, or `--game`'s set that isn't there.
    pub why: Option<String>,
    /// "Which games work?" is open.
    which: bool,
    quitting: bool,
    /// When "Look again" was last pressed.
    looked: Option<std::time::SystemTime>,
}

/// What a place is called, and the small word beside it: a drive goes by its
/// own name.
fn place_words(p: &Place) -> (&str, &str) {
    if p.value.is_empty() {
        (&p.name, "")
    } else {
        (&p.value, &p.name)
    }
}

impl Start {
    /// Scan `root` on its own thread, in place of any scan in flight.
    pub fn scan(&mut self, root: PathBuf) {
        self.scan = Some(Scan::start(root));
        self.why = None;
    }

    /// A scan is in flight.
    pub fn busy(&self) -> bool {
        self.scan.is_some()
    }

    /// A scan too young to have a page: nothing shows it.
    pub fn quiet(&self) -> bool {
        self.scan.as_ref().is_some_and(|s| s.started.elapsed() < QUIET)
    }

    /// The scan that ended since the last call, `rom` being the folder in use
    /// and `games` whether it has any; Err: why nothing is to change.
    pub fn poll(&mut self, rom: &Path, games: bool) -> Option<Result<Found, String>> {
        let done = self.scan.as_mut()?.poll()?;
        self.scan = None;
        Some(match done {
            Err(()) => Err("the scan of the ROM folder stopped unexpectedly".into()),
            // A folder that can't be read takes nothing's place.
            Ok(f) if !f.readable && (games || f.root != rom) => Err(format!("{UNREADABLE}.{}", allow(f.denied))),
            Ok(f) => {
                self.scanned(&f);
                Ok(f)
            }
        })
    }

    /// What a scan found, for the words of the start page.
    pub fn scanned(&mut self, found: &Found) {
        self.last = Some(found.clone());
    }

    /// Open the chooser for `purpose`, where `now` is the folder in use
    /// (None: the default).
    pub fn choose(&mut self, purpose: Folder, now: Option<&Path>, pad: bool) {
        let home = || dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let now = now.and_then(|p| std::path::absolute(p).ok());
        let (dir, from) = match now.as_deref().and_then(Path::parent) {
            Some(up) => (up.to_path_buf(), now.clone()),
            None => (now.clone().unwrap_or_else(home), None),
        };
        self.kit.set_source(if pad { Source::Pad } else { Source::Keys });
        self.kit.focus(first_row(&dir));
        self.chooser = Some(Chooser::new(purpose, dir, from));
    }

    /// Whether these screens have the window: `no_games` to show, `menu_open`
    /// over the launcher.
    pub fn covers(&self, no_games: bool, menu_open: bool) -> bool {
        self.chooser.is_some() || (self.busy() && !self.quiet()) || (no_games && !menu_open)
    }

    fn start_page(&self, facts: &Facts) -> Screen {
        let mut page = StartPage { logo: Some(LOGO), open: facts.open, ..StartPage::default() };
        if let Some(scan) = &self.scan {
            // (Nothing but the logo until it has taken a moment.)
            if !self.quiet() {
                page.heading = "Looking for games".into();
                page.lead = vec![("In ".into(), false), (shown(&scan.root, 48), true)];
                let (done, total) = (scan.done, scan.total);
                let (count, note, fraction) = match () {
                    () if total == 0 => ("Looking through the folders".into(), scan.file.clone(), 0.0),
                    () if done >= total => (format!("{total} files read"), "Checking the games".into(), 1.0),
                    () => (
                        format!("File {} of {total}", done + 1),
                        format!("Reading {}", scan.file),
                        done as f32 / total as f32,
                    ),
                };
                page.progress = Some(Progress { fraction, count, note: cut(&note, 60) });
                page.back = "Stop".into();
            }
            return Screen { layout: Layout::Start(page), over: None };
        }
        let last = self.last.as_ref().filter(|l| l.root == facts.rom);
        // Never chosen and nothing in it: the question. Else what was there.
        let asked = last.is_none_or(|l| facts.default_rom && l.files == 0 && l.readable);
        page.lead = match last.filter(|_| !asked) {
            None => vec![(
                "reModel plays Sega Model 2 games from MAME ROM sets: .zip or .7z files, or folders. Choose the folder that holds yours."
                    .into(),
                false,
            )],
            Some(l) => {
                let rest = match l.files {
                    // (Experimental sets are games: "none is a game" would be wrong.)
                    _ if facts.hidden == 1 => ". It holds 1 experimental game, not listed yet.".into(),
                    _ if facts.hidden > 1 => format!(". It holds {} experimental games, not listed yet.", facts.hidden),
                    _ if !l.readable => format!(". It isn't there, or can't be read.{}", allow(l.denied)),
                    _ if l.empty => ". It is empty.".into(),
                    0 => ". There is no game in it.".into(),
                    1 => ". It holds 1 file, but it is no game that reModel plays.".into(),
                    n => format!(". It holds {n} files, but none is a game that reModel plays."),
                };
                vec![("Looked in ".into(), false), (shown(facts.rom, 48), true), (rest, false)]
            }
        };
        if let Some(why) = &self.why {
            page.lead.push((format!(" {why}"), false));
        }
        page.heading = if asked { "Where are your games?" } else { "No games found here" }.into();
        let choose = if asked { "Choose a folder" } else { "Choose another folder" };
        let mut rows = vec![
            Row::link("choose", choose, ""),
            match self.looked {
                // (That it did look, where it would else seem to do nothing.)
                Some(at) => {
                    let said = format!("Still nothing, {}", crate::saves::day_and_time(at));
                    Row::action("again", "Look again", &said, false)
                }
                None => Row::action("again", "Look again", &shown(facts.rom, 28), false),
            },
            Row::action("quit", "Quit", "", false),
        ];
        if !asked {
            rows.insert(2, Row::link("which", "Which games work?", ""));
        }
        if facts.hidden > 0 {
            rows.insert(0, Row::action("experimental", "Show experimental games", "Lists them", false));
        }
        page.rows = rows.into_iter().map(Entry::Row).collect();
        page.back = "Quit".into();
        let over = match () {
            () if self.quitting => Some(esc::quit_list()),
            () if self.which => Some(Over::List(List {
                title: "Games that work".into(),
                items: romset::games::ALL.iter().map(|g| ListItem::choice(g.title, "", false)).collect(),
                ..List::default()
            })),
            () => None,
        };
        Screen { layout: Layout::Start(page), over }
    }

    /// One frame of whichever screen is up.
    pub fn ui(&mut self, ctx: &egui::Context, pad: &[(Nav, bool)], facts: &Facts) -> Vec<Out> {
        if let Some(logo) = facts.logo {
            let [w, h] = logo.size();
            let all = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            self.kit.set_picture_part(LOGO, logo.id(), all, w as f32 / h as f32);
        }
        // (A scan hides the chooser it was asked from, and the start page.)
        let scanning = self.busy() && !self.quiet();
        if let Some(c) = &mut self.chooser {
            c.poll(&mut self.kit);
        }
        let screen = match &self.chooser {
            Some(c) if !scanning => c.screen(),
            _ => self.start_page(facts),
        };
        let events = self.kit.show(ctx, &screen, &Input { pad, ..Input::default() }).events;
        let mut out = Vec::new();
        if self.scan.is_some() {
            // (Stop is offered once the page shows: an earlier B is not one.)
            if scanning && events.contains(&Event::Back) {
                self.scan = None;
            }
            ctx.request_repaint();
            return out;
        }
        if self.chooser.is_some() {
            self.chooser_events(ctx, &screen, events, &mut out);
            if let Some(c) = &self.chooser {
                if c.waiting() {
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
            }
            return out;
        }
        for event in events {
            match event {
                Event::Choose(0) if self.quitting => out.push(Out::Quit),
                Event::Choose(_) | Event::Close => (self.quitting, self.which) = (false, false),
                Event::Back => self.quitting = true,
                Event::Activate(id) => match id.as_str() {
                    "choose" => {
                        let pad = self.kit.source() == Source::Pad;
                        let now = (!facts.default_rom).then_some(facts.rom);
                        self.choose(Folder::Roms, now, pad);
                        ctx.request_repaint();
                    }
                    "again" => {
                        self.looked = Some(std::time::SystemTime::now());
                        out.push(Out::Use(Folder::Roms, Some(facts.rom.to_path_buf())));
                    }
                    "which" => self.which = true,
                    "experimental" => out.push(Out::ShowExperimental),
                    "quit" => self.quitting = true,
                    _ => {}
                },
                _ => {}
            }
        }
        out
    }

    fn chooser_events(&mut self, ctx: &egui::Context, screen: &Screen, events: Vec<Event>, out: &mut Vec<Out>) {
        let Some(c) = &mut self.chooser else { return };
        let focused = self.kit.focused_row(screen).map(String::from);
        let highlighted = focused.as_deref().and_then(|id| c.folder_of(id)).map(Path::to_path_buf);
        if c.focused != focused {
            c.focused = focused;
            ctx.request_repaint();
        }
        let mut close = false;
        for event in events {
            match event {
                Event::Back => close = true,
                Event::PageAction(0) => {
                    let target = highlighted.clone().unwrap_or_else(|| c.dir.clone());
                    // (Settings are saved as text.)
                    let why = match c.counts.get(&target) {
                        Some(n) if !n.readable => Some(format!("{UNREADABLE}.{}", allow(n.denied))),
                        _ if target.to_str().is_none() => Some("that folder's name can't be saved".into()),
                        _ => None,
                    };
                    if let Some(why) = why {
                        self.kit.toast(ctx, toast(why));
                    } else {
                        out.push(Out::Use(c.purpose, Some(target)));
                        close = true;
                    }
                }
                Event::PageAction(_) => {
                    c.typing = Some(false);
                    self.kit.edit("path");
                }
                Event::Set(id, Value::Text(text)) if id == "path" => {
                    c.typing = None;
                    let text = expand(&text);
                    // (A relative path has a way up once it is absolute.)
                    if let Ok(path) = std::path::absolute(text) {
                        c.go(&mut self.kit, path, None);
                    }
                }
                Event::Activate(id) if id == "up" => {
                    let from = c.dir.clone();
                    if let Some(up) = from.parent() {
                        c.go(&mut self.kit, up.to_path_buf(), Some(from.clone()));
                    }
                }
                Event::Activate(id) if id == "default" => {
                    out.push(Out::Use(c.purpose, None));
                    close = true;
                }
                Event::Activate(id) => {
                    if let Some(path) = c.folder_of(&id).map(Path::to_path_buf) {
                        c.go(&mut self.kit, path, None);
                    }
                }
                _ => {}
            }
        }
        // The path's field goes once it is closed, however it was.
        match c.typing {
            Some(false) if self.kit.holds_keys() => c.typing = Some(true),
            Some(true) if !self.kit.holds_keys() => c.typing = None,
            _ => {}
        }
        if close {
            self.chooser = None;
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
