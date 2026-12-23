//! The screens for choosing games: the start page when there are none, the
//! folder chooser (also System's folder rows) and the scan's progress. They
//! take the whole window and the input while they are up.

use super::esc;
use crate::folders::{self, shown, Count, Found, Job, Listing, Place, Scan};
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

/// What the player asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// This folder from now on (None: the default again).
    Use(Folder, Option<PathBuf>),
    /// Scan the ROM folder again.
    Rescan,
    Quit,
}

/// What the screens say besides their own state.
pub struct Facts<'a> {
    /// The ROM folder.
    pub rom: &'a Path,
    /// It is the one the player never chose.
    pub default_rom: bool,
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
    /// The highlighted folder's count, asked for ahead of its turn.
    single: Option<(PathBuf, Job<Count>)>,
    /// A path is being typed; whether the field has opened.
    typing: Option<bool>,
    /// The folder to come back to, once it is listed.
    from: Option<PathBuf>,
}

/// List `dir`, then count its folders (for the ROM folder).
fn listing(dir: PathBuf, purpose: Folder) -> Job<ListMsg> {
    Job::start(move |tx, stop| {
        let l = folders::list(&dir, stop);
        let dirs = l.dirs.clone();
        if tx.send(ListMsg::Listing(l)).is_err() || purpose != Folder::Roms {
            return;
        }
        for (_, path) in dirs {
            let count = folders::count(&path, stop);
            if tx.send(ListMsg::Count(path, count)).is_err() {
                return;
            }
        }
    })
}

/// A row's value: what the folder looks to hold.
fn value(c: &Count) -> String {
    let n =
        |n: usize, one: &str| format!("{n}{} {one}{}", if c.more { "+" } else { "" }, if n == 1 { "" } else { "s" });
    match () {
        () if !c.readable => "can't be read".into(),
        () if !c.games.is_empty() => format!("looks like {}", n(c.games.len(), "game")),
        () if c.folders > 0 => n(c.folders, "folder"),
        () if c.files > 0 => n(c.files, "file"),
        () => String::new(),
    }
}

/// The detail panel's words about a folder.
fn about(c: Option<&Count>) -> String {
    let Some(c) = c else { return "Looking…".into() };
    if !c.readable {
        return "This folder can't be read.".into();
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
    let s = if c.games.len() == 1 { "" } else { "s" };
    format!("Looks like {} game{s}: {}{rest}.", c.games.len(), titles.join(", "))
}

impl Chooser {
    fn new(purpose: Folder, dir: PathBuf, from: Option<PathBuf>) -> Chooser {
        Chooser {
            purpose,
            job: listing(dir.clone(), purpose),
            dir,
            listing: None,
            listed: false,
            places: Vec::new(),
            places_job: Some(Job::start(|tx, _| {
                let _ = tx.send(folders::places());
            })),
            counts: HashMap::new(),
            single: None,
            typing: None,
            from,
        }
    }

    /// Show `dir`, coming from `from`.
    fn go(&mut self, kit: &mut Kit, dir: PathBuf, from: Option<PathBuf>) {
        self.job = listing(dir.clone(), self.purpose);
        (self.dir, self.listing, self.listed, self.from) = (dir, None, false, from);
        kit.focus(if self.dir.parent().is_some() { "up" } else { "d0" });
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
                ListMsg::Count(path, count) => {
                    self.counts.insert(path, count);
                }
                ListMsg::Listing(l) => {
                    let back = self.from.take().and_then(|f| l.dirs.iter().position(|d| d.1 == f));
                    match back {
                        Some(i) => kit.focus(&format!("d{i}")),
                        None if self.dir.parent().is_none() => kit.focus("d0"),
                        None => {}
                    }
                    self.counts.insert(self.dir.clone(), l.here.clone());
                    self.listing = Some(l);
                }
            }
        }
        if let Some((path, job)) = &self.single {
            if let Ok(Some(c)) = job.poll() {
                self.counts.insert(path.clone(), c);
                self.single = None;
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

    /// Count the highlighted folder now, dropping the one asked for before.
    fn highlight(&mut self, path: Option<PathBuf>) {
        if self.purpose != Folder::Roms {
            return;
        }
        let wanted = path.filter(|p| !self.counts.contains_key(p));
        if self.single.as_ref().map(|s| &s.0) == wanted.as_ref() {
            return;
        }
        self.single = wanted.map(|p| {
            let at = p.clone();
            (
                p,
                Job::start(move |tx, stop| {
                    let _ = tx.send(folders::count(&at, stop));
                }),
            )
        });
    }

    /// Whether a thread's word is still awaited.
    fn waiting(&self) -> bool {
        !self.listed || self.places_job.is_some() || self.single.is_some()
    }

    fn screen(&self, pad: bool) -> Screen {
        let key = if pad { "X" } else { "S" };
        let use_it = match self.purpose {
            Folder::Roms => {
                format!("Press {key} to use this folder. reModel only reads it: nothing in it is changed.")
            }
            _ => format!("Press {key} to use this folder."),
        };
        let roms = self.purpose == Folder::Roms;
        let folder = |id: String, name: &str, value_text: &str, c: Option<&Count>| {
            let mut row = Row::link(&id, &cut(name, 40), value_text);
            row.help = if roms { about(c) } else { "A folder.".into() };
            row.scope_line = Some(use_it.clone());
            Entry::Row(row)
        };
        let mut rows = Vec::new();
        if self.typing.is_some() {
            let path = self.dir.display().to_string();
            rows.push(Entry::Row(Row::text("path", "Path", &path).help("A folder's path, then Enter.")));
        }
        if let Some(parent) = self.dir.parent().filter(|p| !p.as_os_str().is_empty()) {
            let mut row = Row::link("up", &format!("Up to {}", shown(parent, 32)), "");
            let here = self.dir.file_name().map_or_else(|| shown(&self.dir, 32), |n| n.to_string_lossy().into_owned());
            let c = self.counts.get(&self.dir);
            row.help = match roms {
                true => format!("This folder, {}: {}", cut(&here, 30), about(c)),
                false => format!("This folder is {}.", cut(&here, 30)),
            };
            row.scope_line = Some(use_it.clone());
            rows.push(Entry::Row(row));
        }
        let info = |id: &str, name: &str| Entry::Row(Row::info(id, name, "").help(name));
        match &self.listing {
            None => rows.push(info("wait", "Reading the folder…")),
            Some(l) => {
                for (i, (name, path)) in l.dirs.iter().enumerate() {
                    let c = self.counts.get(path);
                    rows.push(folder(format!("d{i}"), name, &c.map(value).unwrap_or_default(), c));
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
            let c = self.counts.get(&p.path);
            folder(format!("p{i}"), &p.name, &cut(&p.value, 24), c)
        });
        let heading = match self.purpose {
            Folder::Roms => "Choose the ROM folder",
            Folder::Packs => "Choose the texture packs folder",
            Folder::Photos => "Choose the photos folder",
        };
        let page = Page {
            heading: heading.into(),
            groups: vec![Group::new(&shown(&self.dir, 40), rows), Group::new("Places", places.collect())],
            actions: vec![(Press::SaveFor, "Use this folder".into()), (Press::Extra, "Type a path".into())],
            ..Page::default()
        };
        Screen { layout: Layout::Page(page), over: None }
    }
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
    /// The last scan's folder, file count and whether it could be read.
    last: Option<(PathBuf, usize, bool)>,
    /// "Which games work?" is open.
    which: bool,
    quitting: bool,
    logo: Option<egui::TextureHandle>,
}

impl Start {
    /// Scan `root` on its own thread, in place of any scan in flight.
    pub fn scan(&mut self, root: PathBuf) {
        self.scan = Some(Scan::start(root));
    }

    /// A scan is in flight.
    pub fn busy(&self) -> bool {
        self.scan.is_some()
    }

    /// The scan that ended since the last call.
    pub fn poll(&mut self) -> Option<Found> {
        let done = self.scan.as_mut()?.poll()?;
        self.scan = None;
        let found = done.ok()?;
        self.scanned(&found);
        Some(found)
    }

    /// What a scan found, for the words of the start page.
    pub fn scanned(&mut self, found: &Found) {
        self.last = Some((found.root.clone(), found.files, found.readable));
    }

    /// Open the chooser for `purpose`, where `now` is the folder in use
    /// (None: the default).
    pub fn choose(&mut self, purpose: Folder, now: Option<&Path>, pad: bool) {
        let home = || dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let (dir, from) = match now.and_then(|p| Some((p.parent()?, p))) {
            Some((up, p)) if !up.as_os_str().is_empty() => (up.to_path_buf(), Some(p.to_path_buf())),
            _ => (home(), None),
        };
        self.kit.set_source(if pad { Source::Pad } else { Source::Keys });
        self.kit.focus(if dir.parent().is_some() { "up" } else { "d0" });
        self.chooser = Some(Chooser::new(purpose, dir, from));
    }

    /// Whether these screens have the window: `no_games` to show, `menu_open`
    /// over the launcher.
    pub fn covers(&self, no_games: bool, menu_open: bool) -> bool {
        self.chooser.is_some()
            || self.scan.as_ref().is_some_and(|s| s.started.elapsed() >= QUIET)
            || (no_games && !menu_open)
    }

    fn start_page(&self, facts: &Facts) -> Screen {
        let mut page = StartPage { logo: Some(LOGO), ..StartPage::default() };
        if let Some(scan) = &self.scan {
            // (Nothing but the logo until it has taken a moment.)
            if scan.started.elapsed() >= QUIET {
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
        let last = self.last.as_ref().filter(|l| l.0 == facts.rom);
        // Never chosen and nothing in it: the question. Else what was there.
        let asked = last.is_none_or(|l| facts.default_rom && l.1 == 0 && l.2);
        page.lead = match last.filter(|_| !asked) {
            None => vec![(
                "reModel plays Sega Model 2 games from MAME ROM sets: .zip or .7z files, or folders. Choose the folder that holds yours."
                    .into(),
                false,
            )],
            Some(&(_, files, readable)) => {
                let rest = match files {
                    _ if !readable => ". It isn't there, or can't be read.".into(),
                    0 => ". It is empty.".into(),
                    1 => ". It holds 1 file, but it is no game that reModel plays.".into(),
                    n => format!(". It holds {n} files, but none is a game that reModel plays."),
                };
                vec![("Looked in ".into(), false), (shown(facts.rom, 48), true), (rest, false)]
            }
        };
        page.heading = if asked { "Where are your games?" } else { "No games found here" }.into();
        let choose = if asked { "Choose folder" } else { "Choose another folder" };
        let mut rows = vec![
            Row::link("choose", choose, ""),
            Row::link("again", "Look again", &shown(facts.rom, 28)),
            Row::link("quit", "Quit", ""),
        ];
        if !asked {
            rows.insert(2, Row::link("which", "Which games work?", ""));
        }
        page.rows = rows.into_iter().map(Entry::Row).collect();
        page.back = "Quit".into();
        let over = match () {
            () if self.quitting => Some(esc::quit_list("")),
            () if self.which => Some(Over::List(List {
                title: "Games that work".into(),
                items: romset::games::ALL.iter().map(|g| ListItem::choice(g.title, "", false)).collect(),
                ..List::default()
            })),
            () => None,
        };
        Screen { layout: Layout::Start(page), over }
    }

    fn logo(&mut self, ctx: &egui::Context) {
        if self.logo.is_none() {
            if let Ok(image) = png::decode(crate::splash::LOGO) {
                let image = egui::ColorImage::from_rgba_unmultiplied([image.width, image.height], &image.rgba);
                self.logo = Some(ctx.load_texture("start logo", image, egui::TextureOptions::LINEAR));
            }
        }
        if let Some(logo) = &self.logo {
            let [w, h] = logo.size();
            let all = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            self.kit.set_picture_part(LOGO, logo.id(), all, w as f32 / h as f32);
        }
    }

    /// One frame of whichever screen is up.
    pub fn ui(&mut self, ctx: &egui::Context, pad: &[(Nav, bool)], facts: &Facts) -> Vec<Out> {
        self.logo(ctx);
        // (A scan hides the chooser it was asked from, and the start page.)
        let scanning = self.scan.as_ref().is_some_and(|s| s.started.elapsed() >= QUIET);
        if let Some(c) = &mut self.chooser {
            c.poll(&mut self.kit);
        }
        let screen = match &self.chooser {
            Some(c) if !scanning => c.screen(self.kit.source() == Source::Pad),
            _ => self.start_page(facts),
        };
        let events = self.kit.show(ctx, &screen, &Input { pad, back_held: 0.0 }).events;
        let mut out = Vec::new();
        if self.scan.is_some() {
            if events.contains(&Event::Back) {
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
                    "again" => out.push(Out::Rescan),
                    "which" => self.which = true,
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
        c.highlight(highlighted.clone());
        let mut close = false;
        for event in events {
            match event {
                Event::Back => close = true,
                Event::PageAction(0) => {
                    let target = highlighted.clone().unwrap_or_else(|| c.dir.clone());
                    if c.counts.get(&target).is_some_and(|n| !n.readable) {
                        let toast = crate::kit::Toast {
                            id: FAILED.into(),
                            word: "Failed:".into(),
                            text: "that folder can't be read".into(),
                            button: None,
                        };
                        self.kit.toast(ctx, toast);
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
                    let text = expand(text.trim());
                    if !text.is_empty() {
                        c.go(&mut self.kit, PathBuf::from(text), None);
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
