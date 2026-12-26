//! The cover of one game, chosen: a page over the game's page (its Extras),
//! the kit's settings page with the cover as it will be at the side. It
//! lives there, not in Game settings: those are how a game plays and follows
//! Settings, and this is how the launcher shows it.

use crate::kit::spec::{Entry, Group, Layout, Page, Preview, Row, Screen, Slot};
use crate::kit::{Event, Input, Kit, Source as Hands, Value};
use crate::launcher::Nav;
use crate::own_cover::{self, Choice, Source};
use egui::{vec2, ColorImage, TextureHandle, TextureOptions};
use romset::Game;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// The newest pictures a list shows.
const MOST: usize = 60;
/// A list's picture, 4:3.
const THUMB: [usize; 2] = [192, 144];
/// The kit's handles: the cover at the side, then the list's pictures.
const SIDE: u64 = 1;
const THUMBS: u64 = 200;

/// Which list is up.
#[derive(Clone, Copy, Debug, PartialEq)]
enum From {
    Folder,
    Photos,
}

struct Listed {
    path: PathBuf,
    name: String,
    /// Its size once read, or that it can't be.
    line: String,
    thumb: Option<TextureHandle>,
}

/// A list's picture as read: the file's size and it, small.
type Read = Result<([usize; 2], ColorImage), String>;

struct Picker {
    from: From,
    entries: Vec<Listed>,
    coming: mpsc::Receiver<(usize, Read)>,
}

/// The cover as it would be under a choice, and what is wrong with its
/// picture.
type Made = (Option<ColorImage>, Option<&'static str>);

pub(super) struct CoverPage {
    /// The version the page is on, and the covers folder.
    game: &'static Game,
    dir: PathBuf,
    /// Where photo mode keeps this title's pictures, and this version's.
    photos: Vec<PathBuf>,
    photo_home: PathBuf,
    pub(super) kit: Kit,
    choice: Choice,
    picker: Option<Picker>,
    /// The cover at the side: the choice it is made for (the one kept, or the
    /// list's lit picture as it would be), being made, and made.
    made_for: Option<Choice>,
    coming: Option<mpsc::Receiver<Made>>,
    side: Option<TextureHandle>,
    /// What is wrong with the kept choice's picture.
    problem: Option<&'static str>,
    failed: Option<String>,
    /// Opens a folder in the file manager.
    opener: fn(&Path) -> std::io::Result<()>,
}

/// What a frame of it asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Done {
    pub close: bool,
    /// The cover changed: the launcher's are to be read again.
    pub changed: bool,
}

/// What the game's page says of its cover.
pub(super) fn word(game: &Game, dir: &Path) -> &'static str {
    let choice = own_cover::choice(game, dir);
    match own_cover::problem(game, dir, &choice) {
        Some(_) => "Missing",
        None if own_cover::meant(game, dir, &choice).is_some() => "Your picture",
        None => "Ours",
    }
}

/// The folders photo mode writes this title's pictures to.
pub(super) fn photo_dirs(game: &Game, over: Option<&Path>) -> Vec<PathBuf> {
    let title = own_cover::key(game);
    let versions = romset::variants::all().iter().filter(|v| v.parent == title).map(|v| v.id);
    let mut out: Vec<PathBuf> =
        [title, game.id].into_iter().chain(versions).map(|s| crate::photo::dir(s, over)).collect();
    out.sort();
    out.dedup();
    out
}

/// The pictures in `dirs`, the newest first.
fn pictures(dirs: &[PathBuf]) -> Vec<(PathBuf, std::time::SystemTime)> {
    let ours = |p: &Path| {
        let ending = p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        ending.is_some_and(|e| own_cover::ENDINGS.contains(&e.as_str()))
    };
    let mut out: Vec<_> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| ours(p) && p.is_file())
        .map(|p| {
            let when = std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            (p, when)
        })
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out.truncate(MOST);
    out
}

/// All of `path` in a list's picture, on black.
fn thumb(path: &Path) -> Result<([usize; 2], ColorImage), String> {
    let p = crate::art::decode_file(&std::fs::read(path).map_err(|e| e.to_string())?)?;
    crate::art::big_enough(&p)?;
    let [w, h] = p.size;
    let [tw, th] = THUMB;
    let (fw, fh) = if w * th > h * tw { (tw, (h * tw).div_ceil(w)) } else { ((w * th).div_ceil(h), th) };
    let (fw, fh) = (fw.clamp(1, tw), fh.clamp(1, th));
    let small = crate::bezel_frame::resample(&p.rgba, p.size, [fw, fh]);
    let small = ColorImage::from_rgba_unmultiplied([fw, fh], &small);
    let mut out = ColorImage::filled(THUMB, crate::kit::PICTURE_GROUND);
    for y in 0..fh {
        let at = (y + (th - fh) / 2) * tw + (tw - fw) / 2;
        out.pixels[at..at + fw].copy_from_slice(&small.pixels[y * fw..(y + 1) * fw]);
    }
    Ok((p.size, out))
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

impl CoverPage {
    pub(super) fn new(game: &'static Game, dir: PathBuf, photo_dir: Option<&Path>) -> CoverPage {
        let mut page = CoverPage {
            game,
            photos: photo_dirs(game, photo_dir),
            photo_home: crate::photo::dir(game.id, photo_dir),
            choice: own_cover::choice(game, &dir),
            dir,
            kit: Kit::default(),
            picker: None,
            made_for: None,
            coming: None,
            side: None,
            problem: None,
            failed: None,
            opener: crate::report::open_folder,
        };
        page.kit.focus("folder");
        page.problem = own_cover::problem(game, &page.dir, &page.choice);
        page.make_side();
        page
    }

    /// The choice whose cover is to be at the side: the one kept, or with a
    /// list up, the lit picture's.
    fn wanted(&self) -> Choice {
        let Some(p) = &self.picker else { return self.choice.clone() };
        let screen = self.screen();
        let lit = self.kit.focused_slot(&screen);
        let lit = lit.and_then(|id| id.strip_prefix("pick")?.parse::<usize>().ok());
        match lit.and_then(|i| p.entries.get(i)) {
            Some(e) => Choice { source: Source::File(e.path.clone()), ..self.choice.clone() },
            None => self.choice.clone(),
        }
    }

    /// Make the wanted cover, off the drawing thread: one at a time, so a
    /// list run down makes only those it stops on for long enough.
    fn make_side(&mut self) {
        let choice = self.wanted();
        if self.coming.is_some() || self.made_for.as_ref() == Some(&choice) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (game, dir) = (self.game, self.dir.clone());
        self.made_for = Some(choice.clone());
        let _ = std::thread::Builder::new().name("cover".into()).spawn(move || {
            let image = own_cover::load_as(game, &dir, &choice).map(|(image, letter)| {
                let image = super::covers::shrink(image, 512);
                own_cover::lettered(&image, game, letter).unwrap_or(image)
            });
            let _ = tx.send((image, own_cover::problem(game, &dir, &choice)));
        });
        self.coming = Some(rx);
    }

    /// Whether a picture is still being read.
    pub(super) fn waiting(&self) -> bool {
        let thumbs = self.picker.as_ref().is_some_and(|p| p.entries.iter().any(|e| e.line.is_empty()));
        self.coming.is_some() || thumbs || self.made_for.as_ref() != Some(&self.wanted())
    }

    fn take(&mut self, ctx: &egui::Context) {
        if let Some((image, problem)) = self.coming.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.side = image.map(|i| ctx.load_texture("cover chosen", i, TextureOptions::LINEAR));
            self.coming = None;
            // (The kept picture found unreadable is known only now.)
            if self.made_for.as_ref() == Some(&self.choice) {
                self.problem = problem;
            }
        }
        if let Some(p) = &mut self.picker {
            while let Ok((i, read)) = p.coming.try_recv() {
                let e = &mut p.entries[i];
                match read {
                    Ok(([w, h], image)) => {
                        e.line = format!("{w} × {h}");
                        let thumb = ctx.load_texture(format!("cover list {i}"), image, TextureOptions::LINEAR);
                        self.kit.set_picture(THUMBS + i as u64, thumb.id());
                        e.thumb = Some(thumb);
                    }
                    Err(_) => e.line = "Can't be read".into(),
                }
            }
        }
        // (Held at a cover's shape from the first, so nothing moves when it
        // comes.)
        let side = self.side.get_or_insert_with(|| {
            let blank = ColorImage::filled([2, 3], crate::kit::PICTURE_GROUND);
            ctx.load_texture("cover coming", blank, TextureOptions::LINEAR)
        });
        let all = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1.0, 1.0));
        self.kit.set_picture_part(SIDE, side.id(), all, 2.0 / 3.0);
        if self.waiting() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }

    /// The picture showing, if it is the player's.
    fn theirs(&self) -> Option<PathBuf> {
        own_cover::meant(self.game, &self.dir, &self.choice).filter(|_| self.problem.is_none())
    }

    fn screen(&self) -> Screen {
        let who = romset::games::find(own_cover::key(self.game)).map_or(self.game.title, |g| g.title).to_string();
        let mut page = Page { heading: "Cover".into(), who, ..Page::default() };
        match &self.picker {
            Some(p) => {
                page.sub_page = Some(match p.from {
                    From::Folder => "Covers folder".into(),
                    From::Photos => "Your photos".into(),
                });
                let entries: Vec<Entry> = p
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, e)| {
                        Entry::Slot(Slot {
                            id: format!("pick{i}"),
                            name: e.name.clone(),
                            saved: Some([e.line.clone(), String::new()]),
                            picture: e.thumb.as_ref().map(|_| THUMBS + i as u64),
                            accept: Some("Use this picture"),
                        })
                    })
                    .collect();
                let at = self.home(p.from).display().to_string();
                // With nothing to list, the heading says so and the one row
                // says where to put something.
                let (title, help) = match (p.entries.is_empty(), p.from) {
                    (false, _) => ("", at),
                    (true, From::Folder) => {
                        ("No pictures there yet", format!("Put PNG, JPEG or WebP pictures in {at}."))
                    }
                    (true, From::Photos) => (
                        "No photos of this game yet",
                        format!("Take some with photo mode, from the pause menu. They are kept in {at}."),
                    ),
                };
                let mut entries = entries;
                entries.push(Entry::Row(Row::action("open", "Open the folder", "", false).help(&help)));
                page.groups = vec![Group::new(title, entries)];
                let lit = self.made_for.as_ref().filter(|_| !p.entries.is_empty()).and_then(|c| match &c.source {
                    Source::File(f) => Some(file_name(f)),
                    _ => None,
                });
                let caption = lit.unwrap_or_default();
                page.preview = Some(Preview { picture: Some(SIDE), caption });
            }
            None => {
                let theirs = self.theirs();
                let showing = match &theirs {
                    Some(p) if self.photos.iter().any(|d| p.starts_with(d)) => "Your photo".to_string(),
                    Some(p) => file_name(p),
                    None => "Our poster".to_string(),
                };
                // Under the cover: whose it is, and what is wrong.
                let kept = own_cover::meant(self.game, &self.dir, &self.choice);
                let caption = match (&self.failed, self.problem, &kept) {
                    (Some(e), ..) => format!("That could not be kept: {e}."),
                    (None, Some(problem), Some(p)) => format!("{problem}: {}", file_name(p)),
                    _ => showing,
                };
                let mut now = Vec::new();
                now.push(Entry::Row(Row::link("folder", "Choose from the covers folder", "").help(
                    "Any picture put in the covers folder. It needs no special name: the choice is kept with the game.",
                )));
                now.push(Entry::Row(
                    Row::link("photos", "Choose from your photos", "")
                        .help("The pictures you took of this game in photo mode."),
                ));
                // (With ours already showing for want of theirs, the row
                // drops the choice and says so.)
                if kept.is_some() {
                    let (name, help) = match self.problem {
                        None => ("Back to ours", "Shows our poster again. Your picture stays where it is."),
                        Some(_) => ("Forget it", "Stops looking for your picture."),
                    };
                    now.push(Entry::Row(Row::action("ours", name, "", false).help(help)));
                }
                let needs = |row: Row| match &theirs {
                    Some(_) => row,
                    None => row.unavailable("Needs a picture of yours"),
                };
                let title = Row::switch("title", "Title", ["Off", "On"], usize::from(self.choice.title))
                    .help("Sets the game's name over your picture. Off suits a picture with lettering of its own.");
                let fit = Row::switch("fit", "Fit", ["Fill", "Show whole"], usize::from(self.choice.whole))
                    .help("Fill cuts the picture to the cover's shape, from the middle. Show whole keeps all of it.");
                let how = vec![Entry::Row(needs(title)), Entry::Row(needs(fit))];
                page.groups = vec![Group::new("Cover", now), Group::new("How it is shown", how)];
                page.preview = Some(Preview { picture: Some(SIDE), caption });
            }
        }
        Screen { layout: Layout::Page(page), over: None }
    }

    /// The folder a list shows.
    fn home(&self, from: From) -> PathBuf {
        match from {
            From::Folder => self.dir.clone(),
            From::Photos => self.photo_home.clone(),
        }
    }

    fn keep(&mut self, choice: Choice) -> bool {
        match own_cover::set(self.game, &self.dir, choice.clone()) {
            Ok(()) => {
                (self.choice, self.failed, self.made_for) = (choice, None, None);
                self.problem = own_cover::problem(self.game, &self.dir, &self.choice);
                true
            }
            Err(e) => {
                eprintln!("cover choice: {e}");
                self.failed = Some(e);
                false
            }
        }
    }

    fn open(&mut self, from: From) {
        // (Made, so that there is a folder to open.)
        let _ = std::fs::create_dir_all(self.home(from));
        let dirs = match from {
            From::Folder => vec![self.dir.clone()],
            From::Photos => self.photos.clone(),
        };
        let found = pictures(&dirs);
        let entries: Vec<Listed> = found
            .iter()
            .map(|(path, when)| {
                let name = match from {
                    From::Folder => file_name(path),
                    From::Photos => crate::saves::day_and_time(*when),
                };
                Listed { path: path.clone(), name, line: String::new(), thumb: None }
            })
            .collect();
        let (tx, rx) = mpsc::channel();
        let paths: Vec<PathBuf> = found.into_iter().map(|f| f.0).collect();
        let _ = std::thread::Builder::new().name("cover list".into()).spawn(move || {
            for (i, path) in paths.iter().enumerate() {
                // (The list closed: nothing left to do.)
                if tx.send((i, thumb(path))).is_err() {
                    return;
                }
            }
        });
        let chosen = own_cover::meant(self.game, &self.dir, &self.choice);
        let at = entries.iter().position(|e| Some(&e.path) == chosen.as_ref()).unwrap_or(0);
        self.kit.focus(&match entries.is_empty() {
            true => "open".to_string(),
            false => format!("pick{at}"),
        });
        self.picker = Some(Picker { from, entries, coming: rx });
    }

    fn close_list(&mut self) {
        if let Some(p) = self.picker.take() {
            self.kit.focus(match p.from {
                From::Folder => "folder",
                From::Photos => "photos",
            });
        }
    }

    fn apply(&mut self, event: Event, done: &mut Done) {
        match event {
            Event::Back | Event::Close if self.picker.is_some() => self.close_list(),
            Event::Back | Event::Close => done.close = true,
            Event::Activate(id) => match id.as_str() {
                "folder" => self.open(From::Folder),
                "photos" => self.open(From::Photos),
                "open" => {
                    let Some(from) = self.picker.as_ref().map(|p| p.from) else { return };
                    if let Err(e) = (self.opener)(&self.home(from)) {
                        eprintln!("open {}: {e}", self.home(from).display());
                    }
                }
                "ours" => {
                    // (A picture named after the game would be taken again.)
                    let mut choice = Choice { source: Source::Named, ..self.choice.clone() };
                    if own_cover::meant(self.game, &self.dir, &choice).is_some() {
                        choice.source = Source::Ours;
                    }
                    done.changed |= self.keep(choice);
                    self.kit.focus("folder");
                }
                _ => {}
            },
            Event::Set(id, Value::Index(i)) => {
                let mut choice = self.choice.clone();
                match id.as_str() {
                    "title" => choice.title = i == 1,
                    "fit" => choice.whole = i == 1,
                    _ => return,
                }
                done.changed |= self.keep(choice);
            }
            Event::Slot(id) => {
                let Some(p) = &self.picker else { return };
                let picked =
                    id.strip_prefix("pick").and_then(|i| i.parse::<usize>().ok()).and_then(|i| p.entries.get(i));
                let Some(entry) = picked.filter(|e| e.thumb.is_some()) else { return };
                // (A name in the covers folder stays right if the folder moves.)
                let path = entry.path.strip_prefix(&self.dir).unwrap_or(&entry.path).to_path_buf();
                let choice = Choice { source: Source::File(path), ..self.choice.clone() };
                done.changed |= self.keep(choice);
                self.close_list();
            }
            _ => {}
        }
    }

    pub(super) fn frame(
        &mut self,
        ctx: &egui::Context,
        pad: &[(Nav, bool)],
        from_keys: bool,
        deaf: bool,
        hands: Hands,
    ) -> Done {
        self.take(ctx);
        self.kit.set_source(hands);
        let screen = self.screen();
        let input = Input { pad, from_keys, deaf, ..Input::default() };
        let events = self.kit.show(ctx, &screen, &input).events;
        let mut done = Done::default();
        for event in events.into_iter().filter(|_| !deaf) {
            self.apply(event, &mut done);
        }
        self.make_side();
        done
    }
}

/// Drawn test pictures and the screen on them, for the gallery and the tests.
#[cfg(test)]
pub(super) mod drawn {
    use super::*;

    /// A sky, hills, a road and a car, `w` x `h`, the car off to the right
    /// where the picture is wide.
    pub fn picture(w: usize, h: usize, sky: [u8; 3], car: [u8; 3]) -> Vec<u8> {
        let mut px = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
                let ridge = 0.5 - 0.14 * (1.0 - ((fx * 3.0).fract() - 0.5).abs() * 2.0);
                let road = ((fy - 0.6) * 0.95).max(0.0);
                let frame = x < w / 40 || y < w / 40 || x >= w - w / 40 || y >= h - w / 40;
                let c = if frame {
                    [244, 236, 214]
                } else if (fx - 0.62).abs() < 0.12 && (0.68..0.82).contains(&fy) {
                    car
                } else if fy > 0.6 && (fx - 0.5).abs() < road {
                    [62, 66, 76]
                } else if fy > 0.6 {
                    [58, 140, 80]
                } else if fy > ridge {
                    [44, 90, 66]
                } else {
                    sky
                };
                px.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        px
    }

    pub fn write(path: &Path, w: usize, h: usize, sky: [u8; 3], car: [u8; 3]) {
        std::fs::write(path, png::encode_rgba(w, h, &picture(w, h, sky, car))).unwrap();
    }

    /// A covers folder and a photos folder with drawn pictures in them.
    pub fn folders(name: &str) -> (PathBuf, PathBuf) {
        // (The gallery draws its sizes side by side: a folder each.)
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("remodel-cover-page-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (covers, photos) = (root.join("covers"), root.join("photos"));
        std::fs::create_dir_all(&covers).unwrap();
        std::fs::create_dir_all(&photos).unwrap();
        write(&covers.join("tall-flyer.png"), 600, 850, [224, 100, 60], [216, 38, 28]);
        write(&covers.join("wide-picture.png"), 960, 540, [70, 130, 224], [241, 180, 36]);
        for (i, sky) in [[59, 26, 110], [120, 183, 230], [15, 92, 102]].into_iter().enumerate() {
            write(&photos.join(format!("daytona-{i}.png")), 640, 480, sky, [43, 98, 217]);
        }
        (covers, photos)
    }
}

/// A screen's name, the screen, and its pictures by handle.
#[cfg(test)]
pub type Sample = (String, Screen, Vec<(u64, std::sync::Arc<ColorImage>, f32)>);

/// The screen's states for the gallery: a name, the screen as it says it, and
/// its pictures.
#[cfg(test)]
pub fn samples() -> Vec<Sample> {
    let game = romset::games::find("daytona").expect("in the list");
    let (covers, photos) = drawn::folders("gallery");
    let file = |name: &str| Source::File(name.into());
    let state_in = |covers: &Path, photos: &Path, name: &str, choice: Choice, list: Option<From>| {
        own_cover::set(game, covers, choice.clone()).unwrap();
        let mut page = CoverPage::new(game, covers.to_path_buf(), Some(photos));
        if let Some(from) = list {
            page.open(from);
        }
        // (Not shown yet, so nothing is lit: the list's first picture is.)
        let lit = page.picker.as_ref().and_then(|p| p.entries.first()).map(|e| e.path.clone());
        let as_lit = match &lit {
            Some(path) => Choice { source: Source::File(path.clone()), ..choice },
            None => choice,
        };
        let ctx = egui::Context::default();
        while page.coming.is_some() || page.picker.as_ref().is_some_and(|p| p.entries.iter().any(|e| e.line.is_empty()))
        {
            page.take(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut art = Vec::new();
        let loaded = own_cover::load_as(game, covers, &as_lit).map(|(i, letter)| {
            let i = super::covers::shrink(i, 512);
            own_cover::lettered(&i, game, letter).unwrap_or(i)
        });
        art.extend(loaded.map(|i| (SIDE, std::sync::Arc::new(i), 2.0 / 3.0)));
        for (i, e) in page.picker.iter().flat_map(|p| p.entries.iter()).enumerate() {
            let small = thumb(&e.path).unwrap().1;
            art.push((THUMBS + i as u64, std::sync::Arc::new(small), 4.0 / 3.0));
        }
        page.made_for = Some(as_lit);
        let mut screen = page.screen();
        if let Layout::Page(p) = &mut screen.layout {
            p.who = "Sample Racer".into();
        }
        (name.to_string(), screen, art)
    };
    let choice = |source, title, whole| Choice { source, title, whole };
    let state = |name: &str, choice: Choice, list: Option<From>| state_in(&covers, &photos, name, choice, list);
    let (bare, none) = drawn::folders("gallery-bare");
    std::fs::remove_dir_all(&bare).unwrap();
    std::fs::remove_dir_all(&none).unwrap();
    vec![
        state("cover-ours", Choice::default(), None),
        state("cover-fill", choice(file("tall-flyer.png"), false, false), None),
        state("cover-whole-title", choice(file("wide-picture.png"), true, true), None),
        state("cover-missing", choice(file("gone.png"), false, false), None),
        state("cover-folder", choice(file("wide-picture.png"), false, false), Some(From::Folder)),
        state("cover-photos", Choice::default(), Some(From::Photos)),
        state_in(&bare, &none, "cover-folder-empty", Choice::default(), Some(From::Folder)),
        state_in(&bare, &none, "cover-photos-empty", Choice::default(), Some(From::Photos)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, Rect};

    struct Rig {
        page: CoverPage,
        ctx: egui::Context,
        frames: u32,
        covers: PathBuf,
        changed: u32,
        closed: bool,
    }

    impl Rig {
        fn new(name: &str) -> Rig {
            let (covers, photos) = drawn::folders(name);
            let game = romset::games::find("daytona").unwrap();
            let page = CoverPage::new(game, covers.clone(), Some(&photos));
            let ctx = crate::kit::gallery::context(vec2(1280.0, 720.0));
            let mut r = Rig { page, ctx, frames: 0, covers, changed: 0, closed: false };
            r.settle();
            r
        }

        fn frame(&mut self, pad: &[(Nav, bool)]) {
            self.frames += 1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0))),
                time: Some(f64::from(self.frames) * 0.1),
                ..Default::default()
            };
            let page = &mut self.page;
            let mut done = Done::default();
            let mut full = self.ctx.run_ui(input, |ui| done = page.frame(ui.ctx(), pad, false, false, Hands::Pad));
            full.textures_delta.clear();
            self.changed += u32::from(done.changed);
            self.closed |= done.close;
        }

        fn settle(&mut self) {
            for _ in 0..2000 {
                self.frame(&[]);
                if !self.page.waiting() {
                    self.frame(&[]);
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("the pictures never came");
        }

        fn press(&mut self, nav: Nav) {
            self.frame(&[(nav, false)]);
            self.settle();
        }

        fn painted(&self, text: &str) -> bool {
            self.page.kit.painted(text)
        }

        fn choice(&self) -> Choice {
            own_cover::choice(self.page.game, &self.covers)
        }
    }

    #[test]
    fn a_picture_is_chosen_from_the_folder_titled_shown_whole_and_given_up() {
        let mut r = Rig::new("folder");
        assert!(r.painted("Our poster") && !r.painted("Back to ours"));
        assert!(r.painted("Needs a picture of yours"));
        // The folder's row has the focus: A opens the list, the newest first.
        r.press(Nav::Accept);
        assert!(r.painted("tall-flyer.png") && r.painted("wide-picture.png") && r.painted("600 × 850"));
        r.press(Nav::Accept);
        let chosen = r.choice();
        let Source::File(name) = &chosen.source else { panic!("{chosen:?}") };
        assert_eq!(name.parent(), Some(Path::new("")), "a name in the folder");
        assert_eq!(r.changed, 1);
        assert!(r.painted("Back to ours") && !r.painted("Needs a picture of yours"));
        assert_eq!(own_cover::load(r.page.game, &r.covers).unwrap().1, own_cover::Letter::None);
        assert_eq!(word(r.page.game, &r.covers), "Your picture");
        // Back to ours, past the two ways to choose.
        r.press(Nav::Down);
        r.press(Nav::Down);
        r.press(Nav::Down);
        r.press(Nav::Right);
        assert!(r.choice().title, "Title is the next row but one");
        r.press(Nav::Down);
        r.press(Nav::Right);
        assert!(r.choice().whole);
        assert_eq!(own_cover::load(r.page.game, &r.covers).unwrap().1, own_cover::Letter::Scrim);
        r.press(Nav::Up);
        r.press(Nav::Up);
        r.press(Nav::Accept);
        assert_eq!(r.choice().source, Source::Named);
        assert!(r.painted("Our poster"));
        assert!(!r.closed);
        r.press(Nav::Back);
        assert!(r.closed);
    }

    #[test]
    fn a_photo_is_chosen_and_back_leaves_the_list_first() {
        let mut r = Rig::new("photos");
        r.press(Nav::Down);
        r.press(Nav::Accept);
        assert!(r.painted("Your photos") && r.painted("640 × 480"));
        r.press(Nav::Back);
        assert!(!r.closed && r.painted("Choose from your photos"));
        r.press(Nav::Accept);
        r.press(Nav::Accept);
        let Source::File(path) = r.choice().source else { panic!() };
        assert!(path.is_absolute() && path.is_file(), "{path:?}");
        assert!(r.painted("Your photo"));
    }

    #[test]
    fn a_missing_picture_is_said_and_a_named_one_can_be_put_aside() {
        let (covers, _) = drawn::folders("missing");
        let game = romset::games::find("daytona").unwrap();
        let gone = Choice { source: Source::File("gone.png".into()), ..Choice::default() };
        own_cover::set(game, &covers, gone).unwrap();
        assert_eq!(word(game, &covers), "Missing");
        let mut r = Rig::new("missing-page");
        own_cover::set(game, &r.covers, Choice { source: Source::File("gone.png".into()), ..Choice::default() })
            .unwrap();
        r.page = CoverPage::new(game, r.covers.clone(), None);
        r.settle();
        assert!(r.painted("Your picture is missing: gone.png") && r.painted("Forget it"));
        // A picture named after the game is theirs without choosing: Back to
        // ours has to say so.
        // Forgetting it drops the choice.
        r.press(Nav::Down);
        r.press(Nav::Down);
        r.press(Nav::Accept);
        assert_eq!(r.choice(), Choice::default());
        assert!(!r.painted("Forget it") && r.painted("Our poster"));
        drawn::write(&r.covers.join("daytona.png"), 200, 300, [1, 2, 3], [4, 5, 6]);
        own_cover::set(game, &r.covers, Choice::default()).unwrap();
        r.page = CoverPage::new(game, r.covers.clone(), None);
        r.settle();
        assert!(r.painted("daytona.png"));
        for _ in 0..2 {
            r.press(Nav::Down);
        }
        r.press(Nav::Accept);
        assert_eq!(r.choice().source, Source::Ours);
        assert!(r.painted("Our poster"));
    }

    #[test]
    fn empty_lists_say_where_the_folder_is_and_open_it() {
        static OPENED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
        let mut r = Rig::new("empty");
        r.page.opener = |dir| {
            OPENED.lock().unwrap().push(dir.to_path_buf());
            Ok(())
        };
        let _ = std::fs::remove_dir_all(&r.covers);
        r.page.photo_home = r.covers.join("none");
        r.page.photos = vec![r.page.photo_home.clone()];
        r.press(Nav::Accept);
        assert!(r.painted("NO PICTURES THERE YET") && r.covers.is_dir(), "the folder is made");
        let at = r.covers.display().to_string();
        assert!(r.page.kit.painted_part(&at), "where it is");
        r.press(Nav::Accept);
        r.press(Nav::Back);
        r.press(Nav::Down);
        r.press(Nav::Accept);
        assert!(r.painted("NO PHOTOS OF THIS GAME YET") && r.page.photo_home.is_dir());
        r.press(Nav::Accept);
        assert_eq!(*OPENED.lock().unwrap(), [r.covers.clone(), r.page.photo_home.clone()]);
    }

    /// The side shows the lit picture as the cover it would become, and the
    /// kept one again on the way out.
    #[test]
    fn the_side_follows_the_list() {
        let mut r = Rig::new("follow");
        let kept = r.page.made_for.clone();
        r.press(Nav::Accept);
        let first = r.page.made_for.clone();
        r.press(Nav::Down);
        let second = r.page.made_for.clone();
        assert!(first != kept && second != first, "{first:?} {second:?}");
        assert_eq!(r.changed, 0, "looking changes nothing");
        r.press(Nav::Back);
        assert_eq!(r.page.made_for, kept);
    }
}
