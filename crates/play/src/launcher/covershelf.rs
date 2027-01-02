//! The game page's Cover tab: ours, the pictures in the covers folder and
//! the player's photos of the game, as covers in a row (the kit's shelf), and
//! the choice among them. Title and fit are on the Cover page
//! ([`super::coverpage`]). Folders and pictures are read off the drawing
//! thread, one picture at a time, and only those near the view are kept.

use super::coverpage::{file_name, photo_dirs, pictures};
use crate::kit::spec::{Entry, Shelf, Slot};
use crate::kit::Kit;
use crate::own_cover::{self, Choice, Source};
use egui::{ColorImage, TextureHandle, TextureOptions};
use romset::catalogue::Entry as Set;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// The kit's handles for the cards' pictures start here.
const PICTURES: u64 = 1000;
/// The tile after the covers.
pub(super) use crate::kit::game::MORE;

#[derive(Default)]
enum Thumb {
    /// Not read, or let go of.
    #[default]
    Unread,
    Small(TextureHandle),
    Broken,
}

struct Card {
    /// None: ours.
    path: Option<PathBuf>,
    photo: bool,
    thumb: Thumb,
}

pub(super) struct CoverShelf {
    pub(super) game: Set,
    dir: PathBuf,
    /// The folders as read: each picture, and whether it is a photo.
    listing: Option<mpsc::Receiver<Vec<(PathBuf, bool)>>>,
    /// Ours first.
    cards: Vec<Card>,
    choice: Choice,
    coming: Option<(usize, mpsc::Receiver<Result<ColorImage, String>>)>,
    /// A choice that could not be written.
    failed: Option<String>,
    /// Handles given to a kit, to be taken back when their pictures go.
    given: Vec<u64>,
}

impl CoverShelf {
    pub(super) fn new(game: Set, dir: PathBuf, photo_dir: Option<&Path>) -> CoverShelf {
        let choice = own_cover::choice(&game, &dir);
        let photos = photo_dirs(&game, photo_dir);
        let (tx, rx) = mpsc::channel();
        let (folder, chosen) = (dir.clone(), own_cover::meant(&game, &dir, &choice));
        let _ = std::thread::Builder::new().name("cover shelf".into()).spawn(move || {
            let found = |dirs: &[PathBuf], photo| pictures(dirs, usize::MAX).into_iter().map(move |f| (f.0, photo));
            let mut all: Vec<(PathBuf, bool)> = found(std::slice::from_ref(&folder), false).collect();
            all.extend(found(&photos, true));
            // (A picture chosen by hand from somewhere else.)
            if let Some(path) = chosen.filter(|p| p.is_file() && all.iter().all(|c| &c.0 != p)) {
                all.push((path, false));
            }
            let _ = tx.send(all);
        });
        let cards = vec![Card { path: None, photo: false, thumb: Thumb::Unread }];
        CoverShelf { game, dir, listing: Some(rx), cards, choice, coming: None, failed: None, given: Vec::new() }
    }

    /// The folders have been read.
    pub(super) fn listed(&self) -> bool {
        self.listing.is_none()
    }

    /// The card of the picture the choice means to show, if it is listed.
    fn meant(&self) -> Option<usize> {
        let meant = own_cover::meant(&self.game, &self.dir, &self.choice)?;
        self.cards.iter().position(|c| c.path.as_ref() == Some(&meant))
    }

    /// The card whose picture is the game's cover now: ours where the chosen
    /// one can't be shown.
    fn in_use(&self) -> usize {
        match own_cover::problem(&self.game, &self.dir, &self.choice) {
            Some(_) => 0,
            None => self.meant().unwrap_or(0),
        }
    }

    /// That card's id, for the focus.
    pub(super) fn in_use_id(&self) -> String {
        format!("cover{}", self.in_use())
    }

    /// The next picture to read: the chosen one, so that it is known whether
    /// it can be, then those near the view.
    fn next(&self, near: &Range<usize>) -> Option<usize> {
        let unread = |i: &usize| matches!(self.cards.get(*i), Some(Card { thumb: Thumb::Unread, .. }));
        self.meant().filter(unread).or_else(|| near.clone().find(unread))
    }

    /// Whether anything is still being read.
    #[cfg(test)]
    pub(super) fn waiting(&self, near: Range<usize>) -> bool {
        self.listing.is_some() || self.coming.is_some() || self.next(&near).is_some()
    }

    /// Take what has been read, ask for the next and let go of what is far
    /// from `near`.
    pub(super) fn frame(&mut self, ctx: &egui::Context, near: Range<usize>) {
        if let Some(found) = self.listing.as_ref().and_then(|rx| rx.try_recv().ok()) {
            let card = |(path, photo)| Card { path: Some(path), photo, thumb: Thumb::Unread };
            self.cards.extend(found.into_iter().map(card));
            self.listing = None;
        }
        if let Some((i, read)) = self.coming.as_ref().and_then(|(i, rx)| Some((*i, rx.try_recv().ok()?))) {
            self.cards[i].thumb = match read {
                Ok(image) => Thumb::Small(ctx.load_texture(format!("cover card {i}"), image, TextureOptions::LINEAR)),
                Err(_) => Thumb::Broken,
            };
            self.coming = None;
        }
        let chosen = self.meant();
        let near = near.start..near.end.max(1);
        for (i, card) in self.cards.iter_mut().enumerate() {
            if Some(i) != chosen && !near.contains(&i) && matches!(card.thumb, Thumb::Small(_)) {
                card.thumb = Thumb::Unread;
            }
        }
        if let Some(i) = self.next(&near).filter(|_| self.coming.is_none()) {
            let (tx, rx) = mpsc::channel();
            let (game, path, choice) = (self.game, self.cards[i].path.clone(), self.choice.clone());
            let _ = std::thread::Builder::new().name("cover card".into()).spawn(move || {
                let _ = tx.send(own_cover::card(&game, path.as_deref(), choice.title, choice.whole));
            });
            self.coming = Some((i, rx));
        }
        if self.listing.is_some() || self.coming.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }

    /// Give `kit` the pictures the cards have, and take back the others.
    pub(super) fn give(&mut self, kits: [&mut Kit; 2]) {
        let mut given = Vec::new();
        let [a, b] = kits;
        for (i, card) in self.cards.iter().enumerate() {
            if let Thumb::Small(t) = &card.thumb {
                let id = PICTURES + i as u64;
                a.set_picture(id, t.id());
                b.set_picture(id, t.id());
                given.push(id);
            }
        }
        for id in std::mem::replace(&mut self.given, given) {
            if !self.given.contains(&id) {
                a.clear_picture(id);
                b.clear_picture(id);
            }
        }
    }

    /// The row, and the line for what is missing or to be said.
    pub(super) fn shelf(&self) -> Shelf {
        let in_use = self.in_use();
        let problem = own_cover::problem(&self.game, &self.dir, &self.choice);
        let meant = own_cover::meant(&self.game, &self.dir, &self.choice);
        let note = match (&self.failed, problem, &meant) {
            (Some(e), ..) => format!("That could not be kept: {e}."),
            // (Every game shows as unchosen then: say why.)
            _ if own_cover::trouble(&self.dir).is_some() => own_cover::trouble(&self.dir).unwrap_or_default(),
            (None, Some(problem), Some(path)) => format!("{problem}: {}", file_name(path)),
            _ => String::new(),
        };
        let mut entries: Vec<Entry> = self
            .cards
            .iter()
            .enumerate()
            .map(|(i, card)| {
                let (name, from) = match (&card.path, card.photo) {
                    (None, _) => ("Ours", "reModel"),
                    (Some(_), false) => ("Yours", "Covers folder"),
                    (Some(_), true) => ("Photo", "Your photos"),
                };
                let line = if i == in_use { "In use" } else { from };
                let broken = matches!(card.thumb, Thumb::Broken);
                Entry::Slot(Slot {
                    id: format!("cover{i}"),
                    name: name.into(),
                    saved: Some([line.into(), if broken { "Can't be\nread".into() } else { String::new() }]),
                    picture: matches!(card.thumb, Thumb::Small(_)).then_some(PICTURES + i as u64),
                    accept: Some(if broken { "" } else { "Use this cover" }),
                })
            })
            .collect();
        entries.push(Entry::Slot(Slot {
            id: MORE.into(),
            name: "More, title and fit".into(),
            saved: None,
            picture: None,
            accept: Some("More, title and fit"),
        }));
        let lead = if self.listing.is_some() {
            "Reading your pictures…".to_string()
        } else if self.cards.len() == 1 {
            let at = self.dir.display();
            format!("To use your own, put pictures in {at}, or take one with photo mode.")
        } else {
            String::new()
        };
        Shelf { entries, tall: true, note, lead, ..Shelf::default() }
    }

    /// A on the card `id`: its picture is the cover from now, everywhere.
    /// Whether the choice changed.
    pub(super) fn take(&mut self, id: &str) -> bool {
        let at = id.strip_prefix("cover").and_then(|i| i.parse::<usize>().ok());
        let Some(card) = at.and_then(|i| self.cards.get(i)) else { return false };
        if matches!(card.thumb, Thumb::Broken) {
            return false;
        }
        let source = match &card.path {
            // (A picture named after the game would be taken again.)
            None => match own_cover::meant(&self.game, &self.dir, &Choice::default()) {
                Some(_) => Source::Ours,
                None => Source::Named,
            },
            // (A name in the covers folder stays right if the folder moves.)
            Some(path) => Source::File(path.strip_prefix(&self.dir).unwrap_or(path).to_path_buf()),
        };
        let choice = Choice { source, ..self.choice.clone() };
        if choice == self.choice {
            return false;
        }
        match own_cover::set(&self.game, &self.dir, choice.clone()) {
            Ok(()) => {
                (self.choice, self.failed) = (choice, None);
                true
            }
            Err(e) => {
                eprintln!("cover choice: {e}");
                self.failed = Some(e);
                false
            }
        }
    }
}

#[cfg(test)]
impl CoverShelf {
    /// Read the folders and the first `near` cards, as frames would.
    pub(super) fn settle(&mut self, ctx: &egui::Context, near: Range<usize>) {
        while self.waiting(near.clone()) {
            self.frame(ctx, near.clone());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// The pictures of the cards read, by their handles, for the gallery.
    pub(super) fn art(&self) -> Vec<(u64, std::sync::Arc<ColorImage>, f32)> {
        let read = self.cards.iter().enumerate().filter(|(_, c)| matches!(c.thumb, Thumb::Small(_)));
        read.filter_map(|(i, c)| {
            let image = own_cover::card(&self.game, c.path.as_deref(), self.choice.title, self.choice.whole).ok()?;
            Some((PICTURES + i as u64, std::sync::Arc::new(image), 2.0 / 3.0))
        })
        .collect()
    }
}
