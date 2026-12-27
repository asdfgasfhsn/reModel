//! Channels' art: a small copy of every title's cover for the Wall, the
//! full cover only for the channel on screen and the ones beside it, and
//! that channel's cabinet drawing and last save's picture. All of it is decoded on one thread, the channel on
//! screen first; a newer request replaces whatever is still waiting, so
//! flicking leaves no queue behind.

use crate::art;
use crate::drawing::Drawing;
use crate::look::Look;
use crate::own_cover;
use egui::{ColorImage, TextureHandle, TextureOptions};
use romset::Game;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::Duration;

/// A tile copy's width in pixels: larger where there are few games, whose
/// tiles are drawn large.
const TILE_W: usize = 200;
const TILE_W_FEW: usize = 400;
const FEW: usize = 24;
/// Uploaded in one frame at most.
const PER_FRAME: usize = 16;

/// One picture to decode.
#[derive(Clone)]
enum Job {
    /// A card's small copy, this wide.
    Tile(&'static Game, usize),
    Full(&'static Game),
    /// The cabinet's drawing, from the player's folder.
    Drawing(&'static Game),
    /// A save's picture.
    Picture(PathBuf),
    /// The poster of every game that has none, this wide.
    Placeholder(usize),
}

/// A decoded picture. None: the game has none of its own.
enum Done {
    /// A tile, and it with the title on (none: the player's own).
    Tile(&'static str, Option<(ColorImage, Option<ColorImage>)>),
    /// The cover, and it with the title on (none: the player's own).
    Full(&'static str, Option<(ColorImage, Option<ColorImage>)>),
    Drawing(&'static str, Option<Drawing>),
    Picture(PathBuf, Option<ColorImage>),
    Placeholder(Option<ColorImage>),
}

/// `image` (2:3) at `w` pixels wide, if it is wider.
pub(crate) fn shrink(image: ColorImage, w: usize) -> ColorImage {
    let [from_w, from_h] = image.size;
    if from_w <= w {
        return image;
    }
    let to = [w, (from_h * w).div_ceil(from_w)];
    let px = crate::bezel_frame::resample(image.as_raw(), image.size, to);
    ColorImage::from_rgba_unmultiplied(to, &px)
}

fn decode(job: Job, dir: &Path, cabinets: &Path) -> Done {
    match job {
        Job::Tile(g, w) => Done::Tile(
            g.id,
            own_cover::load(g, dir).map(|(i, letter)| {
                let i = shrink(i, w);
                let titled = own_cover::lettered(&i, g, letter);
                (i, titled)
            }),
        ),
        Job::Full(g) => Done::Full(
            g.id,
            own_cover::load(g, dir).map(|(i, letter)| {
                let titled = own_cover::lettered(&i, g, letter);
                (i, titled)
            }),
        ),
        Job::Placeholder(w) => Done::Placeholder(art::placeholder().and_then(art::decode).map(|i| shrink(i, w))),
        Job::Drawing(g) => Done::Drawing(g.id, crate::drawing::find(g, cabinets)),
        Job::Picture(path) => {
            let image =
                crate::saves::read_thumb(&path).map(|(size, rgba)| ColorImage::from_rgba_unmultiplied(size, &rgba));
            Done::Picture(path, image)
        }
    }
}

/// Do the jobs of the latest list sent, in its order, until the sender goes.
fn work(jobs: mpsc::Receiver<Vec<Job>>, done: mpsc::Sender<Done>, dir: PathBuf, cabinets: PathBuf) {
    let mut todo = std::collections::VecDeque::new();
    loop {
        if todo.is_empty() {
            let Ok(list) = jobs.recv() else { return };
            todo = list.into();
        }
        while let Ok(list) = jobs.try_recv() {
            todo = list.into();
        }
        if let Some(job) = todo.pop_front() {
            if done.send(decode(job, &dir, &cabinets)).is_err() {
                return;
            }
        }
    }
}

/// What the launcher wants on screen.
pub struct Want<'a> {
    /// The channel's version first, then the neighbours'.
    pub full: &'a [&'static Game],
    /// Every card, the nearest to the channel first.
    pub cards: &'a [&'static Game],
    /// The picture of the channel's last save.
    pub picture: Option<&'a Path>,
}

#[derive(Default)]
pub struct Covers {
    link: Option<(mpsc::Sender<Vec<Job>>, mpsc::Receiver<Done>)>,
    /// Each card's small copy; None: it has no art of its own.
    tiles: HashMap<&'static str, Option<TextureHandle>>,
    /// Cards whose copy is to be read again (a cover may have changed).
    stale: HashSet<&'static str>,
    /// Full covers to be read again, shown as they are until then, and the
    /// change of the games they were listed for.
    stale_full: (HashSet<String>, usize),
    /// Sets known to have no art of their own.
    bare: HashSet<&'static str>,
    placeholder: Option<TextureHandle>,
    /// The tiles with their titles on, by set.
    lettered: HashMap<&'static str, TextureHandle>,
    /// The full covers with their titles on, by set.
    titled: HashMap<&'static str, TextureHandle>,
    /// The drawings read so far; None: the game has none.
    drawings: HashMap<&'static str, Option<Arc<Drawing>>>,
    /// The last save's picture, by its file.
    picture: Option<(PathBuf, Option<TextureHandle>)>,
    /// It is to be read again, and shown as it was until then.
    old_picture: bool,
    /// What the last list sent was for.
    asked: (Vec<&'static str>, usize, Option<PathBuf>),
    /// Counts the changes of the games.
    games: usize,
    /// Where the player's covers are (tests name their own).
    pub dir: Option<PathBuf>,
    /// Whose posters are read.
    look: Look,
}

impl Covers {
    /// The games changed: keep what is shown, and read it all again.
    pub fn reset(&mut self) {
        self.games += 1;
        self.stale = self.tiles.keys().copied().collect();
        self.bare.clear();
        self.drawings.clear();
        self.picture = None;
    }

    /// Read the last save's picture again (the file may have been written
    /// over), and nothing else.
    pub fn reread_picture(&mut self) {
        self.old_picture = self.picture.is_some();
        self.asked.2 = None;
    }

    /// How often the games have changed.
    #[cfg(test)]
    pub fn changes(&self) -> usize {
        self.games
    }

    #[cfg(test)]
    pub fn untitle(&mut self, set: &str) {
        self.titled.remove(set);
    }

    pub fn look(&self) -> Look {
        self.look
    }

    /// Read `look`'s posters from here on.
    pub fn set_look(&mut self, look: Look) {
        *self = Covers { dir: self.dir.take(), look, ..Covers::default() };
    }

    /// The card's small copy with its title on (a player's own cover: as it
    /// is), if it has art.
    pub fn tile_titled(&self, card: &str) -> Option<&TextureHandle> {
        self.lettered.get(card).or_else(|| self.tile(card).flatten())
    }

    /// `card`'s tile without a title (`Some(None)`: it has no cover).
    pub fn tile(&self, card: &str) -> Option<Option<&TextureHandle>> {
        self.tiles.get(card).map(|t| t.as_ref())
    }

    /// The poster shown for a game without art.
    pub fn placeholder(&self) -> Option<&TextureHandle> {
        self.placeholder.as_ref()
    }

    /// Whether `set` is known to have no art of its own.
    pub fn bare(&self, set: &str) -> bool {
        self.bare.contains(set)
    }

    #[cfg(test)]
    pub fn say_bare(&mut self, set: &'static str) {
        self.bare.insert(set);
    }

    /// `set`'s full cover with its title on, once it is read (none for a
    /// cover of the player's own).
    pub fn titled(&self, set: &str) -> Option<&TextureHandle> {
        self.titled.get(set)
    }

    /// `set`'s cabinet drawing, once it is read.
    pub fn drawing(&self, set: &str) -> Option<Arc<Drawing>> {
        self.drawings.get(set).cloned().flatten()
    }

    /// The save's picture at `path`, once it is read.
    pub fn picture(&self, path: &Path) -> Option<&TextureHandle> {
        self.picture.as_ref().filter(|p| p.0 == path).and_then(|p| p.1.as_ref())
    }

    /// Take what has been decoded into `posters` and `blurs`, drop the full
    /// covers no longer wanted, and ask for what is missing.
    pub fn frame(
        &mut self,
        ctx: &egui::Context,
        want: Want,
        posters: &mut HashMap<String, TextureHandle>,
        blurs: &mut HashMap<String, TextureHandle>,
    ) {
        let (tx, rx) = self.link.get_or_insert_with(|| {
            let (tx, jobs) = mpsc::channel();
            let (done, rx) = mpsc::channel();
            let dir = self.dir.clone().unwrap_or_else(|| crate::settings::data_dir().join("covers"));
            let cabinets = crate::settings::data_dir().join("cabinets");
            let _ = std::thread::Builder::new().name("art".into()).spawn(move || work(jobs, done, dir, cabinets));
            (tx, rx)
        });
        posters.retain(|set, _| want.full.iter().any(|g| g.id == set.as_str()));
        self.titled.retain(|set, _| want.full.iter().any(|g| g.id == *set));
        if self.stale_full.1 != self.games {
            self.stale_full = (posters.keys().cloned().collect(), self.games);
        }
        let load = |name: String, image: ColorImage| ctx.load_texture(name, image, TextureOptions::LINEAR);
        let blur = |set: &str, image: &ColorImage| load(format!("blur {set}"), super::blur_image(image));
        let mut taken = 0;
        while taken < PER_FRAME {
            let Ok(done) = rx.try_recv() else { break };
            taken += 1;
            match done {
                Done::Tile(set, image) => {
                    self.stale.remove(set);
                    let tile = image.map(|(i, titled)| {
                        blurs.insert(set.to_string(), blur(set, &i));
                        match titled {
                            Some(t) => self.lettered.insert(set, load(format!("titled tile {set}"), t)),
                            None => self.lettered.remove(set),
                        };
                        load(format!("tile {set}"), i)
                    });
                    if tile.is_none() {
                        self.lettered.remove(set);
                        self.bare.insert(set);
                    }
                    self.tiles.insert(set, tile);
                }
                // (One flicked past while it was decoding is not uploaded.)
                Done::Full(set, image) if want.full.iter().any(|g| g.id == set) => match image {
                    Some((i, titled)) => {
                        self.stale_full.0.remove(set);
                        match titled {
                            Some(t) => self.titled.insert(set, load(format!("titled {set}"), t)),
                            None => self.titled.remove(set),
                        };
                        blurs.insert(set.to_string(), blur(set, &i));
                        posters.insert(set.to_string(), load(format!("poster {set}"), i));
                    }
                    None => {
                        self.stale_full.0.remove(set);
                        posters.remove(set);
                        self.titled.remove(set);
                        self.bare.insert(set);
                    }
                },
                Done::Full(..) => {}
                Done::Placeholder(image) => {
                    self.placeholder = image.map(|i| load("tile placeholder".to_string(), i));
                }
                Done::Drawing(set, drawing) => {
                    self.drawings.insert(set, drawing.map(Arc::new));
                }
                Done::Picture(path, image) => {
                    self.old_picture = false;
                    self.picture = Some((path, image.map(|i| load("left off".to_string(), i))));
                }
            }
        }
        let picture = want.picture.map(Path::to_path_buf);
        let key = (want.full.iter().map(|g| g.id).collect::<Vec<_>>(), self.games, picture);
        if key != self.asked {
            self.asked = key;
            let width = if want.cards.len() > FEW { TILE_W } else { TILE_W_FEW };
            let full = |g: &&'static Game| {
                let missing = !posters.contains_key(g.id) && !self.bare.contains(g.id);
                (missing || self.stale_full.0.contains(g.id)).then_some(Job::Full(g))
            };
            let mut jobs: Vec<Job> = want.full.iter().take(1).filter_map(full).collect();
            if self.placeholder.is_none() {
                jobs.push(Job::Placeholder(width));
            }
            if let Some(&g) = want.full.first() {
                if !self.drawings.contains_key(g.id) {
                    jobs.push(Job::Drawing(g));
                }
            }
            // (Read again with the channel: a later save is in the same file.)
            jobs.extend(want.picture.map(|p| Job::Picture(p.to_path_buf())));
            jobs.extend(want.full.iter().skip(1).filter_map(full));
            let missing = |g: &&&Game| !self.tiles.contains_key(g.id) || self.stale.contains(g.id);
            jobs.extend(want.cards.iter().filter(missing).map(|g| Job::Tile(g, width)));
            let _ = tx.send(jobs);
        }
        if self.waiting(want, posters) {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    /// Whether something wanted is not here yet.
    pub fn waiting(&self, want: Want, posters: &HashMap<String, TextureHandle>) -> bool {
        // The channel's last save and its cabinet drawing are read once too.
        want.picture.is_some_and(|p| self.old_picture || self.picture.as_ref().is_none_or(|x| x.0 != p))
            || want.full.first().is_some_and(|g| !self.drawings.contains_key(g.id))
            || want.cards.iter().any(|g| !self.tiles.contains_key(g.id) || self.stale.contains(g.id))
            || want
                .full
                .iter()
                .any(|g| !posters.contains_key(g.id) && !self.bare.contains(g.id) || self.stale_full.0.contains(g.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn games(ids: &[&str]) -> Vec<&'static Game> {
        ids.iter().map(|id| romset::games::find(id).unwrap()).collect()
    }

    /// Frames until nothing is waited for.
    fn settle(
        ctx: &egui::Context,
        c: &mut Covers,
        full: &[&'static Game],
        cards: &[&'static Game],
        posters: &mut HashMap<String, TextureHandle>,
    ) {
        let mut blurs = HashMap::new();
        for _ in 0..12000 {
            c.frame(ctx, Want { full, cards, picture: None }, posters, &mut blurs);
            if !c.waiting(Want { full, cards, picture: None }, posters) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the covers never came");
    }

    /// Bytes of the textures alive in `ctx`.
    fn bytes(ctx: &egui::Context) -> usize {
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        ctx.tex_manager().read().allocated().map(|(_, t)| t.bytes_used()).sum()
    }

    #[test]
    fn every_card_has_a_small_copy_and_only_the_channel_a_full_cover() {
        let ctx = egui::Context::default();
        let mut c = Covers { dir: Some(PathBuf::from("no-such-folder")), ..Covers::default() };
        let cards: Vec<&Game> = romset::games::ALL.to_vec();
        let mut posters = HashMap::new();
        settle(&ctx, &mut c, &cards[..3], &cards, &mut posters);
        assert_eq!(posters.len(), 3);
        for g in &cards {
            match c.tile(g.id).expect("asked for") {
                Some(t) => assert_eq!(t.size(), [TILE_W, TILE_W * 3 / 2], "{}", g.id),
                None => assert!(c.bare(g.id), "{}", g.id),
            }
        }
        assert!(c.placeholder().is_some());
        // Moving on drops the covers left behind.
        settle(&ctx, &mut c, &cards[3..6], &cards, &mut posters);
        assert_eq!(posters.len(), 3);
        assert!(posters.contains_key(cards[4].id) && !posters.contains_key(cards[0].id));
        // What a library this size holds: the copies, three covers, one save picture.
        let used = bytes(&ctx);
        let each = TILE_W * TILE_W * 3 / 2 * 4;
        let most = (2 * cards.len() + 1) * each + 6 * 600 * 900 * 4 + 640 * 480 * 4 + (4 << 20);
        println!("covers: {} cards, {:.1} MB of textures", cards.len(), used as f64 / 1e6);
        assert!(used < most, "{used} of at most {most}");
    }

    #[test]
    fn few_games_get_larger_copies() {
        let ctx = egui::Context::default();
        let mut c = Covers { dir: Some(PathBuf::from("no-such-folder")), ..Covers::default() };
        let cards = games(&["daytona", "hotd"]);
        let mut posters = HashMap::new();
        settle(&ctx, &mut c, &cards[..1], &cards, &mut posters);
        assert_eq!(c.tile("daytona").flatten().unwrap().size(), [TILE_W_FEW, TILE_W_FEW * 3 / 2]);
    }

    /// Frames go on until the save's picture and the drawing are read, or
    /// they would wait for the next press to show.
    #[test]
    fn the_save_picture_and_the_drawing_are_waited_for() {
        let ctx = egui::Context::default();
        let mut c = Covers { dir: Some(PathBuf::from("no-such-folder")), ..Covers::default() };
        let cards = games(&["daytona"]);
        let mut posters = HashMap::new();
        settle(&ctx, &mut c, &cards, &cards, &mut posters);
        assert!(c.drawings.contains_key("daytona"));
        let save = PathBuf::from("no-such-save.png");
        let want = || Want { full: &cards, cards: &cards, picture: Some(&save) };
        assert!(c.waiting(want(), &posters));
        let mut blurs = HashMap::new();
        for _ in 0..1000 {
            c.frame(&ctx, want(), &mut posters, &mut blurs);
            if !c.waiting(want(), &posters) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!c.waiting(want(), &posters));
        c.drawings.clear();
        assert!(c.waiting(want(), &posters));
    }

    /// Coming back from a game reads the save's picture again and no cover.
    #[test]
    fn a_return_reads_only_the_save_picture_again() {
        let ctx = egui::Context::default();
        let mut c = Covers { dir: Some(PathBuf::from("no-such-folder")), ..Covers::default() };
        let cards = games(&["daytona", "hotd"]);
        let mut posters = HashMap::new();
        settle(&ctx, &mut c, &cards[..1], &cards, &mut posters);
        c.reread_picture();
        assert!(c.stale.is_empty() && c.stale_full.0.is_empty(), "no tile and no cover");
        assert_eq!(c.games, 0);
    }

    /// A rescan reads the covers on screen again, the old ones shown until
    /// the new are here.
    #[test]
    fn a_changed_cover_shows_after_a_rescan() {
        let dir = std::env::temp_dir().join(format!("remodel-covers-changed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let write = |w: usize| {
            let png = png::encode_rgb(w, w * 3 / 2, &vec![128; w * (w * 3 / 2) * 3]);
            std::fs::write(dir.join("daytona.png"), png).unwrap();
        };
        write(200);
        let ctx = egui::Context::default();
        let mut c = Covers { dir: Some(dir.clone()), ..Covers::default() };
        let cards = games(&["daytona", "hotd"]);
        let mut posters = HashMap::new();
        settle(&ctx, &mut c, &cards, &cards, &mut posters);
        assert_eq!(posters["daytona"].size(), [200, 300]);
        write(400);
        c.reset();
        settle(&ctx, &mut c, &cards, &cards, &mut posters);
        assert_eq!(posters["daytona"].size(), [400, 600]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod chosen_tests {
    use super::super::coverpage::drawn;
    use super::*;
    use crate::own_cover::{Choice, Source};

    /// The channel's cover and the Wall's tile are the chosen picture, with a
    /// title only where asked.
    #[test]
    fn the_chosen_cover_is_the_one_read_everywhere() {
        let (dir, _) = drawn::folders("read");
        let game = romset::games::find("daytona").unwrap();
        let chosen = Choice { source: Source::File("tall-flyer.png".into()), ..Choice::default() };
        crate::own_cover::set(game, &dir, chosen.clone()).unwrap();
        for title in [false, true] {
            crate::own_cover::set(game, &dir, Choice { title, ..chosen.clone() }).unwrap();
            let ctx = egui::Context::default();
            let mut c = Covers { dir: Some(dir.clone()), ..Covers::default() };
            let cards = [game];
            let (mut posters, mut blurs) = (HashMap::new(), HashMap::new());
            for _ in 0..4000 {
                let want = Want { full: &cards, cards: &cards, picture: None };
                c.frame(&ctx, want, &mut posters, &mut blurs);
                if !c.waiting(Want { full: &cards, cards: &cards, picture: None }, &posters) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(posters.contains_key("daytona"));
            assert_eq!(c.titled("daytona").is_some(), title);
            assert!(c.tile_titled("daytona").is_some());
            assert_eq!(c.lettered.contains_key("daytona"), title);
        }
    }
}
