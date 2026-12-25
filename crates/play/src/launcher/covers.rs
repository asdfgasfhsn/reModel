//! Channels' art: a small copy of every title's cover for the Wall, the
//! full cover only for the channel on screen and the ones beside it, and
//! that channel's bezel. All of it is decoded on one thread, the channel on
//! screen first; a newer request replaces whatever is still waiting, so
//! flicking leaves no queue behind.

use crate::art;
use egui::{ColorImage, TextureHandle, TextureOptions};
use romset::Game;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

/// A tile copy's width in pixels: larger where there are few games, whose
/// tiles are drawn large.
const TILE_W: usize = 200;
const TILE_W_FEW: usize = 400;
const FEW: usize = 24;
/// Uploaded in one frame at most.
const PER_FRAME: usize = 16;

/// One picture to decode.
#[derive(Clone, Copy)]
enum Job {
    /// A card's small copy, this wide.
    Tile(&'static Game, usize),
    Full(&'static Game),
    Bezel(&'static Game),
    /// The poster of every game that has none, this wide.
    Placeholder(usize),
}

/// A decoded picture. None: the game has none of its own.
enum Done {
    Tile(&'static str, Option<ColorImage>),
    Full(&'static str, Option<ColorImage>),
    Bezel(&'static str, Option<ColorImage>),
    Placeholder(Option<ColorImage>),
}

/// The player's cover in `dir`, else reModel's; None for neither.
fn own_cover(game: &Game, dir: &Path) -> Option<ColorImage> {
    art::cover(game, dir).or_else(|| art::own_poster(game).and_then(art::decode))
}

/// `image` (2:3) at `w` pixels wide, if it is wider.
fn shrink(image: ColorImage, w: usize) -> ColorImage {
    let [from_w, from_h] = image.size;
    if from_w <= w {
        return image;
    }
    let to = [w, (from_h * w).div_ceil(from_w)];
    let px = crate::bezel_frame::resample(image.as_raw(), image.size, to);
    ColorImage::from_rgba_unmultiplied(to, &px)
}

fn decode(job: Job, dir: &Path) -> Done {
    match job {
        Job::Tile(g, w) => Done::Tile(g.id, own_cover(g, dir).map(|i| shrink(i, w))),
        Job::Full(g) => Done::Full(g.id, own_cover(g, dir)),
        Job::Placeholder(w) => Done::Placeholder(art::placeholder().and_then(art::decode).map(|i| shrink(i, w))),
        Job::Bezel(g) => match crate::bezel::art_set(g) {
            Some(set) => Done::Bezel(set, crate::bezel::image(g)),
            None => Done::Bezel(g.id, None),
        },
    }
}

/// Do the jobs of the latest list sent, in its order, until the sender goes.
fn work(jobs: mpsc::Receiver<Vec<Job>>, done: mpsc::Sender<Done>, dir: PathBuf) {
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
            if done.send(decode(job, &dir)).is_err() {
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
    /// The bezel of the last channel that had one asked for, by art set.
    bezel: Option<(&'static str, Option<TextureHandle>)>,
    /// What the last list sent was for.
    asked: (Vec<&'static str>, usize),
    /// Counts the changes of the games.
    games: usize,
    /// Where the player's covers are (tests name their own).
    pub dir: Option<PathBuf>,
}

impl Covers {
    /// The games changed: keep what is shown, and read it all again.
    pub fn reset(&mut self) {
        self.games += 1;
        self.stale = self.tiles.keys().copied().collect();
        self.bare.clear();
        self.bezel = None;
    }

    /// Drop every texture (the other launcher loads its own).
    pub fn clear(&mut self) {
        *self = Covers { dir: self.dir.take(), ..Covers::default() };
    }

    /// The card's small copy; `Some(None)`: it has no art.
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

    /// The bezel art of `game`, once it is decoded.
    pub fn bezel(&self, game: &Game) -> Option<&TextureHandle> {
        let set = crate::bezel::art_set(game)?;
        self.bezel.as_ref().filter(|b| b.0 == set).and_then(|b| b.1.as_ref())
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
            let _ = std::thread::Builder::new().name("art".into()).spawn(move || work(jobs, done, dir));
            (tx, rx)
        });
        posters.retain(|set, _| want.full.iter().any(|g| g.id == set.as_str()));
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
                    let tile = image.map(|i| {
                        blurs.insert(set.to_string(), blur(set, &i));
                        load(format!("tile {set}"), i)
                    });
                    if tile.is_none() {
                        self.bare.insert(set);
                    }
                    self.tiles.insert(set, tile);
                }
                // (One flicked past while it was decoding is not uploaded.)
                Done::Full(set, image) if want.full.iter().any(|g| g.id == set) => match image {
                    Some(i) => {
                        self.stale_full.0.remove(set);
                        blurs.insert(set.to_string(), blur(set, &i));
                        posters.insert(set.to_string(), load(format!("poster {set}"), i));
                    }
                    None => {
                        self.stale_full.0.remove(set);
                        posters.remove(set);
                        self.bare.insert(set);
                    }
                },
                Done::Full(..) => {}
                Done::Placeholder(image) => {
                    self.placeholder = image.map(|i| load("tile placeholder".to_string(), i));
                }
                Done::Bezel(set, image) => {
                    self.bezel = Some((set, image.map(|i| load(format!("bezel strip {set}"), i))));
                }
            }
        }
        let key: (Vec<&'static str>, usize) = (want.full.iter().map(|g| g.id).collect(), self.games);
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
                if crate::bezel::art_set(g).is_some_and(|set| self.bezel.as_ref().is_none_or(|b| b.0 != set)) {
                    jobs.push(Job::Bezel(g));
                }
            }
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
        want.cards.iter().any(|g| !self.tiles.contains_key(g.id) || self.stale.contains(g.id))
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
            c.frame(ctx, Want { full, cards }, posters, &mut blurs);
            if !c.waiting(Want { full, cards }, posters) {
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
        // What a library this size holds: the copies, three covers, one bezel.
        let used = bytes(&ctx);
        let each = TILE_W * TILE_W * 3 / 2 * 4;
        let most = (cards.len() + 1) * each + 3 * 600 * 900 * 4 + 1992 * 1080 * 4 + (4 << 20);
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
