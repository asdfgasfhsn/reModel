//! The player's own bezel artwork (docs/bezels-reference.md, "Which frame is used" and "Frame files"): a PNG or WebP
//! frame with a see-through window, found in `<data>/bezels/` by set, kind,
//! board or as the default, and drawn round the game picture at any picture
//! shape. The window is found from the art's alpha (or a sidecar's `window`).
//!
//! It is drawn by the surround pass (`surround_gpu`, after the game's picture
//! and before the menu) from the art's own pictures, uploaded once as they were
//! loaded (premultiplied): this module lays the frame out for the
//! window's size (`Frame::draw`: the slice edges, the picture, the fills, the
//! wings and marquee) and the shader (`surround_frame.wgsl`) finds each pixel's
//! texel from that. Nothing is composed or waited for: a resized window's next
//! frame is laid out for its new size, and a still (`--shot`) is drawn the same
//! way. Emulation, the HUD and the light guns see only the picture rectangle
//! `picture` gives the player; the frame is off the screen.

use std::path::{Path, PathBuf};

#[cfg(test)]
pub use bezel::frame::MAX_SIDE;
pub use bezel::frame::{files, load_art, resample, Art};
#[cfg(test)]
pub use bezel::frame::{find_window, from_pixels, stems};
pub use bezel::frame::{MARQUEE_SHAPE, MIN_SIDE, WING_SHAPE};
pub use bezel::layout::{keep_shape, layout_top, outside, picture_top, Fit, Layout, Wide, PARKED};
#[cfg(test)]
pub use bezel::sidecar::MAX_KEEP;
pub use bezel::sidecar::{plain_name, Fill, Lighting, Sidecar};

/// Wakes the window's event loop (a redraw), from the thread that finished
/// a lookup.
pub type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;

/// A frame in use.
pub struct Frame {
    /// The file's name, as the menu lists it.
    pub name: String,
    /// The art's layout facts (its pixels live in `sources`, as the GPU reads them).
    pub art: std::sync::Arc<Art>,
    pub sidecar: Sidecar,
    /// The art, gloss mask, wings and marquee, uploaded once by the surround pass.
    sources: std::sync::Arc<Sources>,
}

/// One thread that decodes the frames the window asks for, keeping only
/// the latest request: a pick changed again before the thread gets to the
/// earlier one drops it, so decodes never pile up (one runs, one waits).
#[derive(Default)]
pub struct Lookups {
    shared: std::sync::Arc<(std::sync::Mutex<LookupSlot>, std::sync::Condvar)>,
    started: bool,
}

#[derive(Default)]
struct LookupSlot {
    next: Option<LookupRequest>,
    closed: bool,
}

struct LookupRequest {
    game: romset::scopes::GameKey,
    pick: String,
    tx: std::sync::mpsc::Sender<Option<Frame>>,
    wake: Option<Wake>,
}

impl Lookups {
    /// Ask for `game`'s frame for `pick` in the bezel folder: the receiver
    /// gets it (or a disconnect if a later request replaced this one).
    /// Err: the thread could not be started.
    pub fn ask(
        &mut self,
        game: &romset::scopes::GameKey,
        pick: &str,
        wake: Option<Wake>,
    ) -> Result<std::sync::mpsc::Receiver<Option<Frame>>, ()> {
        let (tx, rx) = std::sync::mpsc::channel();
        if !self.started {
            let shared = self.shared.clone();
            std::thread::Builder::new()
                .name("bezel lookup".into())
                .spawn(move || Self::work(&shared))
                .map_err(|e| eprintln!("bezel: cannot start the lookup thread: {e}"))?;
            self.started = true;
        }
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap_or_else(|e| e.into_inner()).next =
            Some(LookupRequest { game: *game, pick: pick.into(), tx, wake });
        cv.notify_one();
        Ok(rx)
    }

    fn work(shared: &(std::sync::Mutex<LookupSlot>, std::sync::Condvar)) {
        let (lock, cv) = shared;
        loop {
            let req = {
                let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if let Some(r) = slot.next.take() {
                        break r;
                    }
                    if slot.closed {
                        return;
                    }
                    slot = cv.wait(slot).unwrap_or_else(|e| e.into_inner());
                }
            };
            let _ = req.tx.send(lookup(&dir(), &req.game, &req.pick));
            if let Some(wake) = req.wake {
                wake();
            }
        }
    }
}

impl Drop for Lookups {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        cv.notify_one();
    }
}

/// The side panels and the marquee, loaded beside the frame.
#[derive(Default)]
struct Extras {
    /// Left, right, with the file's edge that meets the frame, and whether it continues the art.
    wings: [Option<(Tex, bool, bool)>; 2],
    marquee: Option<Tex>,
    images: Option<Atlas>,
}

/// The sidecar's `image` pictures packed into one texture, so the pass reads
/// them through one binding: `rects` are where each is in it (x, y, w, h in
/// texels), in the spec's order; a picture that could not be read has the
/// rectangle 0,0,0,0 and is not drawn.
#[derive(PartialEq)]
pub struct Atlas {
    /// The names of the spec's images it was made for, in its order.
    pub names: Vec<String>,
    pub tex: Tex,
    pub rects: Vec<[f32; 4]>,
}

/// Widest the atlas is made: 16 pictures of 1024 a side fit in 4 x 4 of them.
const ATLAS_WIDTH: usize = 4096;

impl Atlas {
    /// Pack `pics` (straight RGBA; None for one that is not there) in rows,
    /// tallest first. None when there is no picture at all.
    pub fn pack(names: Vec<String>, pics: &[Option<bezel::art::Picture>]) -> Option<Atlas> {
        let mut order: Vec<usize> = (0..pics.len()).filter(|&i| pics[i].is_some()).collect();
        if order.is_empty() {
            return None;
        }
        order.sort_by_key(|&i| std::cmp::Reverse(pics[i].as_ref().map_or(0, |p| p.size[1])));
        let mut rects = vec![[0.0f32; 4]; pics.len()];
        let (mut x, mut y, mut row_h, mut width) = (0usize, 0usize, 0usize, 0usize);
        for &i in &order {
            let [w, h] = pics[i].as_ref().expect("filtered").size;
            if x + w > ATLAS_WIDTH {
                (x, y, row_h) = (0, y + row_h, 0);
            }
            rects[i] = [x as f32, y as f32, w as f32, h as f32];
            x += w;
            row_h = row_h.max(h);
            width = width.max(x);
        }
        let height = y + row_h;
        let mut rgba = vec![0u8; width * height * 4];
        for (i, r) in rects.iter().enumerate() {
            let Some(p) = &pics[i] else { continue };
            let (x0, y0, w) = (r[0] as usize, r[1] as usize, p.size[0]);
            for row in 0..p.size[1] {
                let at = ((y0 + row) * width + x0) * 4;
                rgba[at..at + w * 4].copy_from_slice(&p.rgba[row * w * 4..(row + 1) * w * 4]);
            }
        }
        Some(Atlas { names, tex: Tex::from_rgba([width, height], &rgba), rects })
    }
}

/// Where the pictures a sidecar names are: in the frame's folder, or built into the player.
#[derive(Clone, Copy)]
enum Beside<'a> {
    Dir(&'a Path),
    BuiltIn,
}

/// A wing or marquee picture from `dir` (`bezel::frame::load_extra`), as a texture.
fn load_pic(from: Beside, name: &str, shape: [f32; 2]) -> Option<Tex> {
    let pic = match from {
        Beside::Dir(dir) => bezel::frame::load_extra(dir, name, shape),
        Beside::BuiltIn => built_in_picture(name).and_then(|b| bezel::frame::load_extra_bytes(name, b, shape)),
    };
    let (pic, decoded) = pic.map_err(|e| eprintln!("bezel: {e}")).ok()?;
    let mut t = Tex::from_rgba(pic.size, &pic.rgba);
    if pic.size != [decoded[0] as usize, decoded[1] as usize] {
        t.decoded = decoded;
    }
    Some(t)
}

impl Extras {
    /// Whatever the sidecar's `wing` and `marquee` lines name, whatever its
    /// `wide` says (the player's Side fill may ask for Wings; `wide` only sets
    /// the Auto default). Each is scaled down once to a small size. A wing or
    /// marquee that cannot be read is logged and left out.
    fn load(from: Beside, side: &Sidecar) -> Extras {
        let wings = [0, 1].map(|i| {
            side.wings[i].as_ref().and_then(|w| Some((load_pic(from, &w.file, WING_SHAPE)?, w.inner_left, w.seamless)))
        });
        Extras {
            wings,
            marquee: side.marquee.as_deref().and_then(|m| load_pic(from, m, MARQUEE_SHAPE)),
            images: Extras::load_images(from, side),
        }
    }

    /// The sidecar's `image` files, each scaled down once to `IMAGE_SIDE`
    /// (alpha kept) and packed; one that cannot be read is logged and not
    /// drawn.
    fn load_images(from: Beside, side: &Sidecar) -> Option<Atlas> {
        let pics: Vec<_> = side
            .spec
            .images
            .iter()
            .map(|im| {
                let pic = match from {
                    Beside::Dir(dir) => bezel::frame::load_image(&dir.join(&im.file)),
                    Beside::BuiltIn => built_in_picture(&im.file).and_then(bezel::frame::load_image_bytes),
                };
                pic.map_err(|e| eprintln!("bezel: image {} ({}): {e}", im.name, im.file)).ok()
            })
            .collect();
        Atlas::pack(side.spec.images.iter().map(|i| i.name.clone()).collect(), &pics)
    }
}

/// How a frame is drawn in a window: the fit, and the picture's aspect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub fit: Fit,
    pub aspect: f32,
    /// What fills the space beside the frame.
    pub fill: Fill,
    /// What does when `fill` is wings but the frame is below its limit.
    pub base: Fill,
    /// The picture was held short of the shape asked for (the display is wider).
    pub capped: bool,
    /// The picture is asked to fill the window: a marquee takes nothing from it.
    pub fills: bool,
}

#[cfg(test)]
pub use bezel::layout::{layout, MARQUEE_ROOM, WING_ROOM};

/// How a source picture's texels are laid out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TexFormat {
    /// Premultiplied RGBA.
    Rgba,
    /// Two channels: the gloss mask's luma times the art's alpha, and that alpha.
    Rg,
}

impl TexFormat {
    pub fn channels(self) -> usize {
        match self {
            TexFormat::Rgba => 4,
            TexFormat::Rg => 2,
        }
    }
}

/// One source picture for the GPU: premultiplied, at the size it was loaded
/// (the shader averages what it needs from it: `surround_frame.wgsl`).
#[derive(PartialEq)]
pub struct Tex {
    pub size: [u32; 2],
    pub format: TexFormat,
    pub levels: Vec<Vec<u8>>,
    /// The picture's size in the file, before it was scaled down on loading
    /// (a sidecar box `on left|right` is in these pixels).
    pub decoded: [u32; 2],
}

impl Tex {
    /// `rgba` (straight, `size` pixels) premultiplied.
    pub fn from_rgba(size: [usize; 2], rgba: &[u8]) -> Tex {
        let mut l0 = Vec::with_capacity(rgba.len());
        for p in rgba.as_chunks::<4>().0 {
            let a = p[3] as u32;
            l0.extend_from_slice(&[0, 1, 2].map(|i| ((p[i] as u32 * a + 127) / 255) as u8));
            l0.push(p[3]);
        }
        Tex::chain(size, TexFormat::Rgba, l0)
    }

    /// The gloss mask `mask` (straight RGBA the art's size: luma in the
    /// colour, the art's alpha) as luma times alpha, and alpha.
    pub fn from_gloss(size: [usize; 2], mask: &[u8]) -> Tex {
        let mut l0 = Vec::with_capacity(mask.len() / 2);
        for p in mask.as_chunks::<4>().0 {
            l0.extend_from_slice(&[((p[0] as u32 * p[3] as u32 + 127) / 255) as u8, p[3]]);
        }
        Tex::chain(size, TexFormat::Rg, l0)
    }

    pub fn chain(size: [usize; 2], format: TexFormat, l0: Vec<u8>) -> Tex {
        let size = [size[0].max(1) as u32, size[1].max(1) as u32];
        Tex { size, format, levels: vec![l0], decoded: size }
    }
}

/// Everything a frame draws from, as the GPU reads it: uploaded once (by
/// `id`), at the sizes it was loaded at.
pub struct Sources {
    pub id: u64,
    pub art: Option<Tex>,
    pub gloss: Option<Tex>,
    /// Left, right, whether the file's left edge is the one at the frame, and whether it
    /// continues the frame's art (`seamless`).
    pub wings: [Option<(Tex, bool, bool)>; 2],
    pub marquee: Option<Tex>,
    /// The sidecar's `image` pictures.
    pub images: Option<Atlas>,
    /// The sidecar's file name (for what is logged about it); empty when unknown.
    pub sidecar: String,
    /// How deep inside the window (art pixels from its nearest edge) the art
    /// has anything: the deepest pixel with alpha. The picture's middle is
    /// clear when this is under the glass's band.
    pub depth: f32,
}

static SOURCE_IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Frame {
    /// Which upload its pictures are (`Sources::id`).
    #[cfg(test)]
    pub fn upload_id(&self) -> u64 {
        self.sources.id
    }

    /// The same frame read again: nothing to draw would differ.
    pub fn same_as(&self, other: &Frame) -> bool {
        let (a, b) = (&*self.sources, &*other.sources);
        self.name == other.name
            && self.sidecar == other.sidecar
            && (&a.art, &a.gloss, &a.wings, &a.marquee, &a.images)
                == (&b.art, &b.gloss, &b.wings, &b.marquee, &b.images)
    }
}

impl Sources {
    fn new(art: &Art, extras: Extras, gloss: Option<Tex>) -> Sources {
        let [aw, ah] = art.size;
        let win = art.win;
        let (x0, y0) = (win.x0.max(0.0) as usize, win.y0.max(0.0) as usize);
        let (x1, y1) = ((win.x1.max(0.0) as usize).min(aw), (win.y1.max(0.0) as usize).min(ah));
        let mut depth = 0usize;
        for y in y0..y1 {
            let dy = (y - y0).min(y1 - 1 - y);
            if dy < depth {
                continue;
            }
            for x in x0..x1 {
                if art.rgba[(y * aw + x) * 4 + 3] > 0 {
                    depth = depth.max((x - x0).min(x1 - 1 - x).min(dy) + 1);
                }
            }
        }
        Sources {
            id: SOURCE_IDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            art: Some(Tex::from_rgba(art.size, &art.rgba)),
            gloss,
            wings: extras.wings,
            marquee: extras.marquee,
            images: extras.images,
            sidecar: String::new(),
            depth: depth as f32,
        }
    }
}

/// What the surround pass needs to draw a frame in a window: the sources
/// (uploaded once) and the layout for this window's size, as the floats of
/// `FrameP` in `surround_frame.wgsl`.
#[derive(Clone)]
pub struct Draw {
    pub sources: std::sync::Arc<Sources>,
    pub params: std::sync::Arc<[f32; FRAME_F32]>,
    /// The art has something in the picture's middle beyond the glass's band:
    /// the surround pass then draws the whole window.
    pub middle: bool,
    /// Each side's space in pixels when the fill beside the frame is dark (the
    /// wall the screen lights), else 0.
    pub side: f32,
    /// The gloss mask is drawn with the frame.
    pub gloss: bool,
    /// The sidecar's images in this window, in the spec's order; empty for a
    /// plain generated frame.
    pub images: Vec<Place>,
    /// Each lamp's window columns it may light (x from, x to): the whole
    /// window, or the visible part of its wing.
    pub lamp_clips: Vec<[f32; 2]>,
}

/// Where a lamp's or image's box is in a window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    /// What is drawn: x, y, width, height in pixels (zero size: nothing, as
    /// for a box on a wing that is not drawn).
    pub rect: [f32; 4],
    /// The whole box in the window (a wing's box is cut to the wing's visible
    /// part in `rect`): the picture is scaled to this.
    pub full: [f32; 4],
    /// The picture is drawn flipped across (a mirrored wing).
    pub flip: bool,
    /// 0: the frame's art; 1, 2: the left, right wing (its outer part fades).
    pub on_wing: u8,
    /// The columns it may draw in.
    pub clip: [f32; 2],
}

impl Place {
    /// A box in the frame's art, already in window pixels.
    #[cfg(test)]
    pub fn on_art(rect: [f32; 4]) -> Place {
        Place { rect, full: rect, flip: false, on_wing: 0, clip: WHOLE_WINDOW }
    }
}

const NOWHERE: [f32; 4] = [0.0; 4];
const WHOLE_WINDOW: [f32; 2] = [-1.0e9, 1.0e9];

/// One wing as it is drawn in a window of a given size.
#[derive(Clone, Copy, Debug)]
struct WingGeo {
    side: usize,
    /// The window column where the wing meets the frame.
    seam: f32,
    /// How many pixels of it show (its inner part), and its panel's width at the window's height.
    n: f32,
    ww: f32,
    /// Texels a pixel across.
    kx: f32,
    /// The picture's loaded size, and its size in the file.
    tex: [f32; 2],
    decoded: [f32; 2],
    inner_left: bool,
    /// Continues the frame's art: drawn at the frame's scale and rows, no join shadow.
    seamless: bool,
    /// The rows the picture spans: the window's whole height, or (seamless) the frame's.
    y0: f32,
    h: f32,
}

impl Draw {
    /// The window columns and rows where one thing meets another (slice
    /// edges, the frame's rectangle, the side columns, the marquee), for the
    /// tests, which allow filtering differences within a pixel of them.
    #[cfg(test)]
    pub fn seams(&self) -> [Vec<f32>; 2] {
        let p = &self.params;
        let mut xs = vec![p[8], p[8] + p[10], p[12], p[13], p[14], p[15], p[60], p[60] + p[62], p[4], p[4] + p[6]];
        let mut ys = vec![p[9], p[9] + p[11], p[61] + p[63], p[5], p[5] + p[7]];
        ys.extend(&p[28..32]);
        for j in 0..p[64] as usize {
            ys.extend([p[P_ROWS + j * 4], p[P_ROWS + j * 4 + 1]]);
            xs.extend((0..p[P_COUNTS + j] as usize).map(|i| p[P_EDGES + j * MAX_EDGES * 2 + i * 2]));
        }
        [xs, ys]
    }
}

/// Floats in the shader's `FrameP` block, and where its parts are.
pub const FRAME_F32: usize = P_EDGES + MAX_ROWS * MAX_EDGES * 2;
/// Most columns in a row's edges, and most rows of the art (`bezel::follow`).
pub const MAX_EDGES: usize = bezel::follow::MAX_ROW_EDGES;
pub const MAX_ROWS: usize = bezel::follow::MAX_ROWS;
/// The rows: window y0 and y1, art v0 and v1 each (p[64] says how many); how many edges each
/// has; then each row's edges, `MAX_EDGES` a row: x in the window, x in the art.
pub(crate) const P_ROWS: usize = 68;
pub(crate) const P_COUNTS: usize = P_ROWS + MAX_ROWS * 4;
pub(crate) const P_EDGES: usize = P_COUNTS + MAX_ROWS;

include!(concat!(env!("OUT_DIR"), "/frames.rs"));

/// The prefix of a built-in frame's name in the menu and in a pick: not a plain file name
/// (it has a colon), so it can never be one of the player's files.
pub const BUILT_IN: &str = "built-in: ";

/// What a pick (`bezel_frame`, `--bezel`) may be: a file name in the bezels folder
/// (`plain_name`), or `built-in: NAME` of a frame the player has.
pub fn pick_ok(pick: &str) -> bool {
    match pick.strip_prefix(BUILT_IN) {
        Some(name) => FRAMES.iter().any(|f| f.0 == name),
        None => plain_name(pick),
    }
}

/// The built-in frames that apply to `game`, in lookup order (the same scopes as the player's
/// files: its set, its parent, its kind, its board, the default). None for a game with side
/// panels, whose own border is its bezel.
fn built_in_for(game: &romset::scopes::GameKey) -> Vec<&'static str> {
    let mut out = Vec::new();
    if model2::panels::has(game.id) {
        return out;
    }
    for stem in bezel::frame::stems(game) {
        if let Some(f) = FRAMES.iter().find(|f| f.0 == stem) {
            out.push(f.0);
        }
    }
    out
}

/// The frame Auto takes in `look` for `game`, which has none of its own or of its kind. None for
/// a game with a frame, or with its own border.
pub fn stand_in(game: &romset::scopes::GameKey, look: crate::look::Look) -> Option<&'static str> {
    let name = match look {
        crate::look::Look::ThreeInks => "sunburst",
        _ => "remodel",
    };
    (!model2::panels::has(game.id) && built_in_for(game).is_empty()).then_some(name)
}

/// Whether the built-in frame `name` fits any game: its name is no scope's, so every game
/// lists it and Auto takes it only as a [`stand_in`].
fn for_any_game(name: &str) -> bool {
    bezel::names::classify(name) == bezel::names::NameKind::Unknown
}

/// The built-in frames that fit any game, as the menu lists them (after the game's own).
pub fn any_game() -> impl Iterator<Item = String> {
    FRAMES.iter().filter(|f| for_any_game(f.0)).map(|f| format!("{BUILT_IN}{}", f.0))
}

/// Whether `file`, a name in the menu's list, fits any game (Auto takes it only as a [`stand_in`]).
pub fn pick_only(file: &str) -> bool {
    file.strip_prefix(BUILT_IN).is_some_and(for_any_game)
}

/// The bytes of a picture a built-in frame's sidecar names.
fn built_in_picture(file: &str) -> Result<&'static [u8], String> {
    PICTURES.iter().find(|p| p.0 == file).map(|p| p.1).ok_or_else(|| format!("{file}: no built-in picture"))
}

/// A built-in frame loaded: its name in the menu is `built-in: NAME`.
fn load_built_in(name: &str) -> Result<Frame, String> {
    let f = FRAMES.iter().find(|f| f.0 == name).ok_or_else(|| format!("no built-in frame {name}"))?;
    let shown = format!("{BUILT_IN}{name}");
    let (art, sidecar, notes) = bezel::frame::load_art_bytes(&format!("{name}.webp"), f.1, Some(f.2))?;
    for n in notes {
        eprintln!("bezel: {shown}: {n}");
    }
    let extras = Extras::load(Beside::BuiltIn, &sidecar);
    let mask = load_light_mask(Beside::BuiltIn, &sidecar, &art);
    Ok(Frame::new(shown, art, sidecar, extras, mask))
}

/// The files `lookup` tries, in order: the pick, then the chain's, with a file
/// that is both only once (so a skipped one is logged once).
fn try_order(dir: &Path, game: &romset::scopes::GameKey, pick: &str) -> Vec<PathBuf> {
    let mut order: Vec<PathBuf> = Vec::new();
    if !pick.is_empty() && plain_name(pick) {
        let p = dir.join(pick);
        if p.is_file() {
            order.push(p);
        } else {
            eprintln!("bezel: {pick} is not in {}; using the automatic choice", dir.display());
        }
    }
    let rest: Vec<_> = files(dir, game).into_iter().filter(|p| !order.contains(p)).collect();
    order.extend(rest);
    order
}

/// The frame for `game`: the player's pick (a file name in `dir`, or a built-in
/// frame's name, "" for none), else the first usable file `files` finds in
/// `dir`, else the first built-in frame that applies to the game (same scopes), else its
/// [`stand_in`].
/// Files that cannot be frames are logged and skipped.
pub fn lookup(dir: &Path, game: &romset::scopes::GameKey, pick: &str) -> Option<Frame> {
    lookup_in(dir, game, pick, crate::look::chosen())
}

/// [`lookup`] in `look`, which decides the [`stand_in`].
fn lookup_in(dir: &Path, game: &romset::scopes::GameKey, pick: &str, look: crate::look::Look) -> Option<Frame> {
    // A pick of a built-in frame: used if it loads, else the automatic choice.
    if let Some(name) = pick.strip_prefix(BUILT_IN) {
        match load_built_in(name) {
            Ok(f) => {
                eprintln!("bezel: {} uses {}", game.id, f.name);
                return Some(f);
            }
            Err(e) => eprintln!("bezel: {pick}: {e}; using the automatic choice"),
        }
    }
    let pick = if pick.starts_with(BUILT_IN) { "" } else { pick };
    for p in try_order(dir, game, pick) {
        match load_art(&p) {
            Ok((art, sidecar)) => {
                let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                eprintln!("bezel: {} uses {name}", game.id);
                let beside = Beside::Dir(p.parent().unwrap_or(Path::new(".")));
                let extras = Extras::load(beside, &sidecar);
                let mask = load_light_mask(beside, &sidecar, &art);
                return Some(Frame::new(name, art, sidecar, extras, mask));
            }
            Err(e) => eprintln!("bezel: skipped {e}"),
        }
    }
    for name in built_in_for(game) {
        match load_built_in(name) {
            Ok(f) => {
                eprintln!("bezel: {} uses {}", game.id, f.name);
                return Some(f);
            }
            Err(e) => eprintln!("bezel: skipped built-in {name}: {e}"),
        }
    }
    match load_built_in(stand_in(game, look)?) {
        Ok(f) => {
            eprintln!("bezel: {} uses {}", game.id, f.name);
            Some(f)
        }
        Err(e) => {
            eprintln!("bezel: {e}");
            None
        }
    }
}

impl Frame {
    /// A frame from its art, sidecar and the pictures beside it; the art's pixels
    /// are made into the textures the GPU reads and not kept.
    fn new(name: String, mut art: Art, sidecar: Sidecar, extras: Extras, gloss: Option<Tex>) -> Frame {
        let mut sources = Sources::new(&art, extras, gloss);
        sources.sidecar = std::path::Path::new(&name).with_extension("txt").to_string_lossy().into_owned();
        let sources = sources.into();
        art.rgba = Vec::new();
        Frame { name, art: art.into(), sidecar, sources }
    }
}

/// The sidecar's light mask from `beside` the frame, as the texture the
/// shader reads (the mask's luma times the art's alpha, and that alpha), the
/// art's size so it follows the art's placement. Problems are logged and the
/// mask is dropped.
fn load_light_mask(beside: Beside, side: &Sidecar, art: &Art) -> Option<Tex> {
    let name = side.light_mask.as_ref()?;
    let bytes = match beside {
        Beside::Dir(dir) => std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}")),
        Beside::BuiltIn => built_in_picture(name).map(|b| b.to_vec()),
    };
    let pic = bytes.and_then(|b| crate::art::decode_file(&b).map_err(|e| format!("{name}: {e}")));
    let pic = pic.map_err(|e| eprintln!("bezel: light mask {e}")).ok()?;
    if pic.size[0] == 0 || pic.size[1] == 0 || pic.size[0] * pic.size[1] * 4 != pic.rgba.len() {
        return None;
    }
    // The art may have been scaled down once on loading: so is the mask.
    let rgba = if pic.size == art.size { pic.rgba } else { resample(&pic.rgba, pic.size, art.size) };
    let mut out = Vec::with_capacity(rgba.len());
    for (m, a) in rgba.as_chunks::<4>().0.iter().zip(art.rgba.as_chunks::<4>().0) {
        // The mask's luma where it is opaque (a see-through mask pixel takes no light).
        let l = (0.299 * m[0] as f32 + 0.587 * m[1] as f32 + 0.114 * m[2] as f32) * (m[3] as f32 / 255.0);
        let l = l.round().clamp(0.0, 255.0) as u8;
        out.extend_from_slice(&[l, l, l, a[3]]);
    }
    Some(Tex::from_gloss(art.size, &out))
}

/// Where the player's bezels live.
pub fn dir() -> PathBuf {
    crate::settings::data_dir().join("bezels")
}

/// The frames the menu lists for `game`: the player's files that apply and can
/// be frames by their type (a JPEG cannot), then the built-in frames that apply
/// (`built-in: NAME`), then those that fit any game.
pub fn listed(dir: &Path, game: &romset::scopes::GameKey) -> Vec<String> {
    files(dir, game)
        .iter()
        .filter(|p| !matches!(p.extension().and_then(|e| e.to_str()), Some("jpg" | "jpeg")))
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .chain(built_in_for(game).into_iter().map(|n| format!("{BUILT_IN}{n}")))
        .chain(any_game())
        .collect()
}

impl Frame {
    /// How the frame is drawn for a picture of aspect `pa`: as authored
    /// where the picture has the window's shape, else by `wide`; the space
    /// beyond is the fill's. None: no frame (Hide).
    #[cfg(test)]
    pub fn plan(&self, wide: Wide, pa: f32, surround: crate::surround::Mode) -> Option<Plan> {
        self.plan_fill(wide, pa, surround, None)
    }

    /// `plan` with the player's "Side fill" choice (`bezel_fill`; None is
    /// Auto: the sidecar's `wide`, else the default). The window's size is not
    /// known here, so Follow picture draws the frame as made.
    #[cfg(test)]
    pub fn plan_fill(
        &self,
        wide: Wide,
        pa: f32,
        surround: crate::surround::Mode,
        choice: Option<Fill>,
    ) -> Option<Plan> {
        self.plan_sized(wide, pa, false, (0, 0), surround, choice)
    }

    /// `plan_fill` for a `size` window: Follow picture widens the frame to the picture asked
    /// for (`pa`; with `solve`, the shape at which the frame exactly fills the window, the
    /// Aspect row's Fit) as far as the frame's spans allow.
    pub fn plan_sized(
        &self,
        wide: Wide,
        pa: f32,
        solve: bool,
        size: (u32, u32),
        surround: crate::surround::Mode,
        choice: Option<Fill>,
    ) -> Option<Plan> {
        let (fit, aspect, asked) = bezel::layout::fit_follow(&self.art, wide, pa, solve, size)?;
        let base = if surround.spill() { Fill::Spill } else { Fill::Dark };
        Some(Plan {
            fit,
            aspect,
            fill: self.fill_for(surround, choice),
            base,
            capped: bezel::layout::held_short(&self.art, aspect, asked),
            fills: bezel::layout::asks_to_fill(pa, solve, size),
        })
    }

    /// What fills the space beside the frame: the sidecar's `wide`, else
    /// spill with the surround's Spill or Both, else dark. Wings without a
    /// loaded picture count as unset.
    #[cfg(test)]
    pub fn fill(&self, surround: crate::surround::Mode) -> Fill {
        self.fill_for(surround, None)
    }

    /// A wing is loaded (the "Side fill" row offers Wings only then).
    pub fn has_wings(&self) -> bool {
        self.sources.wings.iter().any(|w| w.is_some())
    }

    /// `fill` under the player's choice, which beats the sidecar's `wide`;
    /// Wings with none loaded counts as Auto.
    pub fn fill_for(&self, surround: crate::surround::Mode, choice: Option<Fill>) -> Fill {
        Fill::resolve(choice, self.sidecar.wide, self.has_wings(), surround.spill())
    }

    /// The fill in effect in a `w` x `h` window: wings whenever the frame
    /// leaves room on its sides (at least `WING_ROOM` of the width each; a
    /// side narrower than the wing shows the wing's inner part) or the
    /// picture has been held short of the shape asked for; else the plan's base fill. The room is judged from the window alone, so the
    /// same size always gives the same answer and a resize cannot flicker
    /// between two.
    fn fill_in(&self, plan: Plan, w: u32, h: u32) -> Fill {
        if plan.fill != Fill::Wings || bezel::layout::wings_drawn(&self.art, plan.fit, w, h, plan.aspect, plan.capped) {
            plan.fill
        } else {
            plan.base
        }
    }

    /// Pixels reserved above the frame for the marquee (`bezel::layout::marquee_top`).
    fn top(&self, plan: Plan, w: u32, h: u32) -> f32 {
        let m = self.sources.marquee.as_ref().map(|m| [m.size[0] as usize, m.size[1] as usize]);
        let wings = plan.fill == Fill::Wings;
        bezel::layout::marquee_top(&self.art, plan.fit, (w, h), plan.aspect, plan.capped, plan.fills, wings, m)
    }

    #[cfg(test)]
    pub(crate) fn art_for_test(&self) -> &Art {
        &self.art
    }

    #[cfg(test)]
    pub(crate) fn sidecar_for_test(&self) -> &Sidecar {
        &self.sidecar
    }

    #[cfg(test)]
    pub(crate) fn layout_for_test(&self, plan: Plan, w: u32, h: u32) -> Layout {
        self.layout(plan, w, h)
    }

    fn layout(&self, plan: Plan, w: u32, h: u32) -> Layout {
        layout_top(&self.art, plan.fit, w as f32, h as f32, plan.aspect, self.top(plan, w, h))
    }

    /// The width of the space on each side of the frame, in pixels.
    pub fn side_space(&self, plan: Plan, w: u32, h: u32) -> f32 {
        self.layout(plan, w, h).fr[0].max(0.0)
    }

    pub fn picture(&self, plan: Plan, w: u32, h: u32) -> [u32; 4] {
        picture_top(&self.art, plan.fit, w, h, plan.aspect, self.top(plan, w, h))
    }

    /// What the surround pass draws for a `w` x `h` window, from the frame's
    /// sources and this size's layout: the same picture `compose_in` makes,
    /// done by the shader. None for a window too small for a frame, or a
    /// layout that is not finite (a hostile sidecar). `backdrop_too`: with its
    /// dark backdrop all over (the spill replaces that otherwise).
    pub fn draw(&self, plan: Plan, w: u32, h: u32, backdrop_too: bool) -> Option<Draw> {
        if w < MIN_SIDE || h < MIN_SIDE {
            return None;
        }
        let top = self.top(plan, w, h);
        let l = layout_top(&self.art, plan.fit, w as f32, h as f32, plan.aspect, top);
        let pic = picture_top(&self.art, plan.fit, w, h, plan.aspect, top);
        self.draw_laid(plan, w, h, backdrop_too, (l, pic, top))
    }

    /// `draw` with the layout, the picture and the marquee's height given (the shader's
    /// reference pictures have a layout of their own).
    pub(crate) fn draw_laid(
        &self,
        plan: Plan,
        w: u32,
        h: u32,
        backdrop_too: bool,
        (l, pic, top): (Layout, [u32; 4], f32),
    ) -> Option<Draw> {
        let (wf, hf) = (w as f32, h as f32);
        let fill = self.fill_in(plan, w, h);
        let pic = pic.map(|v| v as f32);
        let follow = l.follow.iter().flat_map(|r| r.y.iter().chain(&r.v).chain(&r.x).chain(&r.u));
        let all = [&l.pic, &l.fr, &l.x, &l.y, &l.u, &l.v].into_iter().flatten().chain(follow).chain([&l.rad]);
        if !all.clone().all(|v| v.is_finite() && v.abs() < 1.0e7) {
            return None;
        }
        let mut p = [0.0f32; FRAME_F32];
        let src = &self.sources;
        let art = &self.art;
        let procedural = plan.fit == Fit::Procedural;
        let gloss = !procedural && src.gloss.is_some();
        // What is under the frame: the backdrop all over, or the columns beside it.
        let side_l = (l.fr[0].round().max(0.0) as usize).min(w as usize);
        let side_r = ((l.fr[0] + l.fr[2]).round().max(0.0) as usize).clamp(side_l, w as usize);
        let seam = [l.fr[0].round().max(0.0) as usize, (l.fr[0] + l.fr[2]).round().min(wf) as usize];
        let mut back = 0u32;
        if backdrop_too {
            back = 4;
        } else if fill == Fill::Dark {
            back = 3;
        }
        // (Wings with the spill drawn have no backdrop under them: the wings' see-through
        // parts show the spill and the speed lines, as the art's do. Without a spill the
        // backdrop is all over, above.)
        // The wings: for each side, the share of a panel drawn and how it is scaled.
        let mut wing_bits = 0u32;
        let shadow = (wf * 0.025).max(1.0);
        let (mut need, mut ww_of) = ([0.0f32; 2], [1.0f32; 2]);
        let mut seamless = 0u32;
        for g in self.wing_geos(fill, seam, w, h, [l.fr[1], l.fr[3]]).into_iter().flatten() {
            wing_bits |= 1 << g.side;
            seamless |= (g.seamless as u32) << g.side;
            need[g.side] = g.n;
            ww_of[g.side] = g.ww;
            let at = [44, 48][g.side];
            p[at..at + 4].copy_from_slice(&[g.tex[0], g.tex[1], g.kx, g.inner_left as u8 as f32]);
        }
        // The marquee above the frame, centred on it: at the window's top, or in a tall
        // window on the frame, which stands at the bottom.
        let mut marquee = false;
        if let (Fill::Wings, Some(m), true) = (fill, src.marquee.as_ref(), top >= 1.0) {
            let mh = top.round();
            let mw = ((m.size[0] as f32 * mh / m.size[1] as f32).round()).max(1.0);
            let my = if bezel::layout::is_tall(wf, hf) { (l.fr[1].round() - mh).max(0.0) } else { 0.0 };
            p[60..64].copy_from_slice(&[(l.fr[0] + l.fr[2] / 2.0 - mw / 2.0).round(), my, mw, mh]);
            marquee = true;
        }
        // The frame's feathered edges (with the spill behind, not the backdrop).
        let feathered = !backdrop_too;
        let sides = fill == Fill::Spill;
        let fw = (wf * 0.03).max(1.0);
        let border = [l.pic[0] - l.fr[0], l.pic[1] - l.fr[1]];
        let (x1, y1) = (l.fr[0] + l.fr[2], l.fr[1] + l.fr[3]);
        let flags = gloss as u32 | (marquee as u32) << 1 | (feathered as u32) << 2 | (sides as u32) << 3;
        p[0..4].copy_from_slice(&[if procedural { 2.0 } else { 1.0 }, back as f32, wing_bits as f32, flags as f32]);
        p[4..8].copy_from_slice(&pic);
        p[8..12].copy_from_slice(&l.fr);
        p[12..16].copy_from_slice(&[side_l as f32, side_r as f32, seam[0] as f32, seam[1] as f32]);
        let tint = art.avg.map(|c| 6.0 + c * 0.07);
        p[16..20].copy_from_slice(&[tint[0], tint[1], tint[2], l.rad]);
        let outer_r = l.rad + (pic[0] - l.fr[0]) * 0.7;
        let base = art.avg.map(|c| c * 0.55);
        p[20..24].copy_from_slice(&[base[0], base[1], base[2], outer_r]);
        p[24..28].copy_from_slice(&[l.fr[0].round(), l.fr[1].round(), l.fr[2].round(), l.fr[3].round()]);
        p[36..40].copy_from_slice(&[(border[0].max(0.0) * 0.4).min(fw), (border[1].max(0.0) * 0.4).min(fw), fw, 0.0]);
        let on = |b: bool| b as u8 as f32;
        p[40..44].copy_from_slice(&[
            on(sides && l.fr[0] > 1.0),
            on(sides && x1 < wf - 1.0),
            on(l.fr[1] > 1.0),
            on(y1 < hf - 1.0),
        ]);
        p[52..56].copy_from_slice(&[shadow, need[0], need[1], 0.0]);
        p[56..60].copy_from_slice(&[ww_of[0], ww_of[1], seamless as f32, 0.0]);
        if !procedural {
            let [aw, ah] = art.size.map(|v| v as f32);
            let at = |t: f32, size: f32| t.round().clamp(0.0, size);
            p[28..32].copy_from_slice(&l.y.map(|t| t.round()));
            p[32..36].copy_from_slice(&l.v.map(|t| at(t * ah, ah)));
            let rows = l.rows();
            if rows.len() > MAX_ROWS {
                return None;
            }
            p[64] = rows.len() as f32;
            for (j, row) in rows.iter().enumerate() {
                if row.x.len() > MAX_EDGES {
                    return None;
                }
                p[P_ROWS + j * 4..P_ROWS + j * 4 + 4].copy_from_slice(&[
                    row.y[0].round(),
                    row.y[1].round(),
                    at(row.v[0] * ah, ah),
                    at(row.v[1] * ah, ah),
                ]);
                p[P_COUNTS + j] = row.x.len() as f32;
                for (i, (x, u)) in row.x.iter().zip(&row.u).enumerate() {
                    let at_i = P_EDGES + j * MAX_EDGES * 2 + i * 2;
                    p[at_i] = x.round();
                    p[at_i + 1] = at(u * aw, aw);
                }
            }
        }
        // The art over the picture's middle: its deepest alpha against the glass's band.
        let [aw, ah] = art.size.map(|v| v.max(1) as f32);
        let win = art.win;
        // (A widened frame is as wide as the picture's shape asks, not as the art is scaled: its
        // scale is the uniform one, the height's, and its picture's width is not the art's.)
        let follow = plan.fit == Fit::Follow;
        let scale = (if follow { 0.0 } else { l.fr[2] / aw })
            .max(l.fr[3] / ah)
            .max(if follow { 0.0 } else { pic[2] / (win.x1 - win.x0).max(1.0) })
            .max(pic[3] / (win.y1 - win.y0).max(1.0));
        let middle = !procedural && src.depth * scale >= crate::surround_gpu::band(pic[3] as u32) as f32;
        let side = if matches!(fill, Fill::Dark | Fill::Wings) { l.fr[0].max(0.0) } else { 0.0 };
        let (images, lamp_clips) = if procedural {
            (Vec::new(), Vec::new())
        } else {
            let geos = self.wing_geos(fill, seam, w, h, [l.fr[1], l.fr[3]]);
            let lamps = self.sidecar.spec.lamps.iter().map(|l| (l.rect, l.wing));
            (
                self.place_all(plan, w, h, &geos, self.sidecar.spec.images.iter().map(|i| (i.rect, i.wing)), true),
                self.place_all(plan, w, h, &geos, lamps, false).iter().map(|pl| pl.clip).collect(),
            )
        };
        Some(Draw {
            sources: self.sources.clone(),
            params: std::sync::Arc::new(p),
            middle,
            side,
            gloss,
            images,
            lamp_clips,
        })
    }

    /// The wings drawn in a window, from the frame's seams (`fill` Wings and room
    /// for at least 2 pixels).
    ///
    /// `rows` is the frame's top and height: a seamless wing is scaled and placed as the
    /// frame is, so its rows meet the frame's.
    fn wing_geos(&self, fill: Fill, seam: [usize; 2], w: u32, h: u32, rows: [f32; 2]) -> [Option<WingGeo>; 2] {
        let mut out = [None; 2];
        if fill != Fill::Wings {
            return out;
        }
        for (side, wing) in self.sources.wings.iter().enumerate() {
            let Some((tex, inner_left, seamless)) = wing else { continue };
            let space = if side == 0 { seam[0] } else { (w as usize).saturating_sub(seam[1]) };
            if space < 2 {
                continue;
            }
            let (tw, th) = (tex.size[0] as f32, tex.size[1] as f32);
            let (y0, gh) = if *seamless && rows[1] >= 1.0 { (rows[0], rows[1]) } else { (0.0, h as f32) };
            let ww = ((tw * gh / th).round() as usize).max(1);
            let n = ww.min(space);
            let take = ((n as f32 * tw / ww as f32).ceil() as usize).clamp(1, tex.size[0] as usize);
            out[side] = Some(WingGeo {
                side,
                seam: seam[side] as f32,
                n: n as f32,
                ww: ww as f32,
                kx: take as f32 / n as f32,
                tex: [tw, th],
                decoded: tex.decoded.map(|v| v as f32),
                inner_left: *inner_left,
                seamless: *seamless,
                y0,
                h: gh,
            });
        }
        out
    }

    /// Where boxes (in the art's pixels, or in a wing's with `Some(side)`) are in a
    /// `w` x `h` window. A wing box is mapped exactly as the wing is drawn: scaled
    /// to the window's height, its distance from the frame as the wing has it
    /// (flipped where the wing is), cut to the inner part that shows. One on a
    /// wing that is not drawn is nowhere.
    fn place_all(
        &self,
        plan: Plan,
        w: u32,
        h: u32,
        geos: &[Option<WingGeo>; 2],
        boxes: impl Iterator<Item = ([f32; 4], Option<usize>)>,
        images: bool,
    ) -> Vec<Place> {
        let boxes: Vec<_> = boxes.collect();
        let art_boxes: Vec<[f32; 4]> = boxes.iter().filter(|b| b.1.is_none()).map(|b| b.0).collect();
        let mut art = self.place(plan, w, h, &art_boxes, images).into_iter();
        let (wf, hf) = (w as f32, h as f32);
        boxes
            .iter()
            .map(|&(b, wing)| match wing {
                None => {
                    let r = art.next().expect("one for each");
                    Place { rect: r, full: r, flip: false, on_wing: 0, clip: WHOLE_WINDOW }
                }
                Some(side) => {
                    let nowhere = Place { rect: NOWHERE, full: NOWHERE, flip: false, on_wing: 0, clip: WHOLE_WINDOW };
                    let Some(g) = geos[side] else { return nowhere };
                    let (sx, sy) = (g.tex[0] / g.decoded[0].max(1.0), g.tex[1] / g.decoded[1].max(1.0));
                    let (tx0, tx1) = (b[0] * sx, (b[0] + b[2]) * sx);
                    let j = |tx: f32| (if g.inner_left { tx } else { g.tex[0] - tx }) / g.kx;
                    let x = |tx: f32| if side == 0 { g.seam - j(tx) } else { g.seam + j(tx) };
                    let (xa, xb) = (x(tx0), x(tx1));
                    let (y0, y1) = (g.y0 + b[1] * sy * g.h / g.tex[1], g.y0 + (b[1] + b[3]) * sy * g.h / g.tex[1]);
                    let full = keep_shape([b[2], b[3]], [xa.min(xb), y0, (xb - xa).abs(), y1 - y0]);
                    let (vx0, vx1) = if side == 0 { (g.seam - g.n, g.seam) } else { (g.seam, g.seam + g.n) };
                    let (cx0, cx1) = (full[0].max(vx0).max(0.0), (full[0] + full[2]).min(vx1).min(wf));
                    let (cy0, cy1) = (full[1].max(0.0), (full[1] + full[3]).min(hf));
                    let rect = if cx1 > cx0 && cy1 > cy0 && full[2] > 0.0 && full[3] > 0.0 {
                        [cx0, cy0, cx1 - cx0, cy1 - cy0]
                    } else {
                        NOWHERE
                    };
                    Place { rect, full, flip: xb < xa, on_wing: side as u8 + 1, clip: [vx0, vx1] }
                }
            })
            .collect()
    }

    /// Where the sidecar's lamps are in a `w` x `h` window: x, y, width,
    /// height in pixels, in the spec's order (the art's pixels carried
    /// through the same slices as the art; a plain generated frame has no
    /// art, so no lamps). A lamp over the picture is cut to its largest part
    /// outside it (or put out of the window if none), so it does not light
    /// the game's own picture.
    pub fn lamp_rects(&self, plan: Plan, w: u32, h: u32) -> Vec<[f32; 4]> {
        if plan.fit == Fit::Procedural {
            return Vec::new();
        }
        let pic = self.picture(plan, w, h).map(|v| v as f32);
        let geos = self.geos_of(plan, w, h);
        let lamps = self.sidecar.spec.lamps.iter().map(|l| (l.rect, l.wing));
        let spec = &self.sidecar.spec.lamps;
        self.place_all(plan, w, h, &geos, lamps, false)
            .into_iter()
            .zip(spec)
            .map(|(pl, l)| {
                if l.wing.is_none() {
                    outside(pl.rect, pic)
                } else if pl.rect[2] > 0.0 {
                    // The whole lamp, kept in shape: the part beyond the wing is clipped by columns.
                    pl.full
                } else {
                    PARKED
                }
            })
            .collect()
    }

    /// Where the sidecar's images are in a `w` x `h` window, in the spec's
    /// order: the same mapping as a lamp's box (so an image and a lamp over
    /// the same art box coincide), not cut at the picture.
    #[cfg(test)]
    pub fn image_places(&self, plan: Plan, w: u32, h: u32) -> Vec<Place> {
        if plan.fit == Fit::Procedural {
            return Vec::new();
        }
        let geos = self.geos_of(plan, w, h);
        self.place_all(plan, w, h, &geos, self.sidecar.spec.images.iter().map(|i| (i.rect, i.wing)), true)
    }

    /// The rectangles of `image_places`.
    #[cfg(test)]
    pub fn image_rects(&self, plan: Plan, w: u32, h: u32) -> Vec<[f32; 4]> {
        self.image_places(plan, w, h).into_iter().map(|p| p.rect).collect()
    }

    /// The wings drawn in a window (as `draw` lays it out).
    fn geos_of(&self, plan: Plan, w: u32, h: u32) -> [Option<WingGeo>; 2] {
        let l = layout_top(&self.art, plan.fit, w as f32, h as f32, plan.aspect, self.top(plan, w, h));
        let seam = [l.fr[0].round().max(0.0) as usize, (l.fr[0] + l.fr[2]).round().min(w as f32) as usize];
        self.wing_geos(self.fill_in(plan, w, h), seam, w, h, [l.fr[1], l.fr[3]])
    }

    /// Boxes in the art's pixels carried to a `w` x `h` window through the
    /// same slices as the art.
    fn place(&self, plan: Plan, w: u32, h: u32, boxes: &[[f32; 4]], images: bool) -> Vec<[f32; 4]> {
        let l = self.layout(plan, w, h);
        if images {
            l.place_images(self.art.size, boxes)
        } else {
            l.place(self.art.size, boxes)
        }
    }
}

/// Synthetic frames for the GPU's tests (`surround_gpu/frame_tests.rs`): art
/// made here, never a real frame.
#[cfg(test)]
pub(crate) mod testkit {
    use super::*;

    fn lerp(a: f32, b: f32, t: f32) -> f32 {
        a + (b - a) * t
    }

    /// Signed distance to a rounded rectangle (centre c, half size hs, radius r).
    fn sd_round(px: f32, py: f32, c: (f32, f32), hs: (f32, f32), r: f32) -> f32 {
        let (qx, qy) = ((px - c.0).abs() - hs.0 + r, (py - c.1).abs() - hs.1 + r);
        (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - r
    }

    /// Straight RGBA of a synthetic frame `w` x `h`: smooth gradients, fine
    /// stripes in the top band (a deck to keep), bolts with hard edges, a
    /// half-clear outer rim, and a rounded see-through window (anti-aliased,
    /// carrying colour at alpha 0 as a real frame's cut-out does).
    pub fn art_pixels(w: usize, h: usize) -> Vec<u8> {
        let (fw, fh) = (w as f32, h as f32);
        let win = [0.14 * fw, 0.13 * fh, 0.86 * fw, 0.86 * fh];
        let r = 0.05 * fh;
        let mut px = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let mut c =
                    [lerp(40.0, 220.0, fx / fw), lerp(210.0, 60.0, fy / fh), 90.0 + 50.0 * (fy / fh * 6.0).sin()];
                if fy < win[1] * 0.8 && ((x / 4 + y / 4) % 2 == 0) {
                    c = c.map(|v| v * 0.5);
                }
                for (bx, by) in [(0.05, 0.06), (0.95, 0.06), (0.05, 0.94), (0.95, 0.94), (0.5, 0.95)] {
                    if ((fx - bx * fw).powi(2) + (fy - by * fh).powi(2)).sqrt() < 0.025 * fh {
                        c = [240.0, 240.0, 200.0];
                    }
                }
                let rim = fx.min(fy).min(fw - fx).min(fh - fy);
                let mut a = (rim / 5.0).clamp(0.0, 1.0);
                let (cx, cy) = ((win[0] + win[2]) / 2.0, (win[1] + win[3]) / 2.0);
                let (hx, hy) = ((win[2] - win[0]) / 2.0, (win[3] - win[1]) / 2.0);
                let sd = sd_round(fx, fy, (cx, cy), (hx, hy), r);
                a *= (0.5 + sd).clamp(0.0, 1.0);
                if a == 0.0 {
                    c = [30.0, 200.0, 40.0];
                }
                px.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, (a * 255.0).round() as u8]);
            }
        }
        px
    }

    pub fn art(w: usize, h: usize) -> Art {
        from_pixels("synthetic", [w, h], art_pixels(w, h), None).expect("a window")
    }

    /// A wing or marquee picture: a gradient with a bright edge at its left.
    fn pic(w: usize, h: usize) -> Tex {
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
                let edge = if x < 3 { 255.0 } else { 0.0 };
                let stripe = if (y / 4) % 2 == 0 { 30.0 } else { 0.0 };
                rgba.extend_from_slice(&[
                    (edge + 200.0 * u + stripe).min(255.0) as u8,
                    (60.0 + 150.0 * v) as u8,
                    (230.0 - 150.0 * u) as u8,
                    if y < 2 { 160 } else { 255 },
                ]);
            }
        }
        Tex::from_rgba([w, h], &rgba)
    }

    /// A frame of synthetic art `size`, its `sidecar` lines, with wings and a
    /// marquee when the sidecar names them (file names are ignored; the
    /// pictures are made here) and a gloss mask when it names one.
    pub fn frame(size: [usize; 2], sidecar: &str) -> Frame {
        let (sidecar, bad) = Sidecar::parse(sidecar);
        assert!(bad.is_empty(), "{bad:?}");
        let mut art = art(size[0], size[1]);
        art.extend = sidecar.extend.clone();
        art.extend_max = sidecar.extend_max;
        let extras = Extras {
            wings: [0, 1].map(|i| sidecar.wings[i].as_ref().map(|w| (pic(60, 360), w.inner_left, w.seamless))),
            marquee: sidecar.marquee.as_ref().map(|_| pic(600, 50)),
            images: None,
        };
        let gloss = sidecar.light_mask.as_ref().map(|_| {
            let mut rgba = Vec::with_capacity(art.rgba.len());
            for (i, a) in art.rgba.as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (i % art.size[0], i / art.size[0]);
                let l = (x * 255 / art.size[0]) as u8 / 2 + if (y / 40) % 2 == 0 { 120 } else { 0 };
                rgba.extend_from_slice(&[l, l, l, a[3]]);
            }
            Tex::from_gloss(art.size, &rgba)
        });
        Frame::new("synthetic.png".into(), art, sidecar, extras, gloss)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surround::Mode;

    fn frame(w: usize, h: usize, win: (usize, usize, usize, usize)) -> Vec<u8> {
        let mut px = vec![255u8; w * h * 4];
        for y in win.1..win.3 {
            for x in win.0..win.2 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        px
    }

    fn art(w: usize, h: usize, win: (usize, usize, usize, usize)) -> Art {
        let px = frame(w, h, win);
        let win = find_window(w, h, &px).unwrap();
        Art { size: [w, h], rgba: px, win, avg: [50.0; 3], extend: Vec::new(), extend_max: None, trim: 0.0 }
    }

    /// A `window` line cuts the corners square, over art whose opening is round.
    #[test]
    fn the_cabinets_for_any_game_keep_their_round_corners() {
        for name in ["remodel", "summit", "sunburst", "zap"] {
            let f = load_built_in(name).unwrap();
            assert!(f.art.win.r > 20.0, "{name}: {}", f.art.win.r);
        }
    }

    /// The look decides the frame of a game that has none, and no other.
    #[test]
    fn each_look_has_its_default_frame() {
        let none = std::path::Path::new("no-bezels-here");
        let name = |id: &str, look| {
            let key = romset::scopes::GameKey::of(romset::games::find(id).unwrap());
            lookup_in(none, &key, "", look).map(|f| f.name)
        };
        use crate::look::Look;
        assert_eq!(name("waverunr", Look::Default).unwrap(), "built-in: remodel");
        assert_eq!(name("waverunr", Look::ThreeInks).unwrap(), "built-in: sunburst");
        for id in ["daytona", "topskatr", "bel"] {
            assert_eq!(name(id, Look::ThreeInks), name(id, Look::Default), "{id}");
        }
    }

    #[test]
    fn finds_the_largest_window() {
        let mut px = frame(400, 200, (60, 40, 340, 160));
        // A small see-through speck elsewhere is ignored.
        for y in 10..16 {
            for x in 10..16 {
                px[(y * 400 + x) * 4 + 3] = 0;
            }
        }
        let w = find_window(400, 200, &px).unwrap();
        assert_eq!((w.x0, w.y0, w.x1, w.y1), (60.0, 40.0, 340.0, 160.0));
        assert!(find_window(8, 8, &[255; 8 * 8 * 4]).is_none());
    }

    /// The nine slices at 4:3, 16:9 and 21:9: the picture has the asked
    /// shape, the corners keep their size, nothing leaves the window.
    #[test]
    fn a_window_in_the_last_rows_does_not_panic() {
        for h in [20usize, 21] {
            let mut px = vec![255u8; 40 * h * 4];
            for y in h - 2..h {
                for x in 4..36 {
                    px[(y * 40 + x) * 4 + 3] = 0;
                }
            }
            let _ = find_window(40, h, &px);
        }
        // Only the last half-res row of an even height.
        let mut px = vec![255u8; 40 * 20 * 4];
        for x in 4..36 {
            px[(18 * 40 + x) * 4 + 3] = 0;
        }
        assert!(find_window(40, 20, &px).is_some());
    }

    #[test]
    fn a_curved_window_keeps_its_slices_in_order() {
        // A window as round as it is tall: a pill.
        let (w, h) = (400usize, 200usize);
        let mut px = vec![255u8; w * h * 4];
        for y in 60..140usize {
            for x in 60..340usize {
                let (cx, cy) = (
                    x as f32
                        - if x < 100 {
                            100.0
                        } else if x > 300 {
                            300.0
                        } else {
                            x as f32
                        },
                    y as f32 - 100.0,
                );
                if cx * cx + cy * cy < 40.0 * 40.0 {
                    px[(y * w + x) * 4 + 3] = 0;
                }
            }
        }
        let win = find_window(w, h, &px).unwrap();
        assert!(win.r <= (win.y1 - win.y0) / 2.0, "{win:?}");
        let a = Art { size: [w, h], rgba: px, win, avg: [50.0; 3], extend: Vec::new(), extend_max: None, trim: 0.0 };
        for (ww, hh, pa) in [(1920.0, 1080.0, 2.0), (1920.0, 1080.0, 21.0 / 9.0)] {
            let l = layout(&a, Fit::Made, ww, hh, pa);
            assert!(l.u[1] <= l.u[2] && l.v[1] <= l.v[2] && l.x[1] <= l.x[2] && l.y[1] <= l.y[2], "{l:?}");
        }
        // A radius larger than the window is held to half of it.
        let mut b = art(400, 200, (100, 50, 300, 150));
        b.win.r = 500.0;
        let l = layout(&b, Fit::Made, 800.0, 400.0, 2.0);
        assert!(l.u[1] <= l.u[2] && l.v[1] <= l.v[2] && l.x[1] <= l.x[2] && l.y[1] <= l.y[2], "{l:?}");
    }

    #[test]
    fn transparent_padding_around_a_frame_is_not_its_window() {
        // 100 px of see-through padding all round, then a frame with a smaller window.
        let (w, h) = (600usize, 400usize);
        let mut px = vec![0u8; w * h * 4];
        for y in 100..300 {
            for x in 100..500 {
                px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        for y in 150..250 {
            for x in 150..450 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        let win = find_window(w, h, &px).unwrap();
        assert_eq!((win.x0, win.y0, win.x1, win.y1), (150.0, 150.0, 450.0, 250.0));
    }

    #[test]
    fn keep_spans_still_read() {
        let (sc, bad) =
            Sidecar::parse("keep = bottom 470-1100, 1150-1230\nkeep = top 5-9\nkeep = middle 1-2\nkeep = bottom 9-3\n");
        assert_eq!(sc.keep, [vec![[5.0, 9.0]], vec![[470.0, 1100.0], [1150.0, 1230.0]]]);
        assert_eq!(bad.len(), 2, "{bad:?}");
    }

    #[test]
    fn the_made_fit_contains_the_picture() {
        let a = art(1600, 900, (200, 100, 1400, 800));
        // The made fit keeps the art's shape and contains the picture in its window.
        let m = layout(&a, Fit::Made, 1920.0, 1080.0, 4.0 / 3.0);
        assert!((m.fr[2] / m.fr[3] - 1600.0 / 900.0).abs() < 0.01);
        assert!(m.pic[0] >= m.x[0] && m.pic[0] + m.pic[2] <= m.x[3]);
    }

    #[test]
    fn plan_follows_the_picture_shape_the_setting_and_the_sidecar() {
        let win = 1200.0 / 700.0;
        let a = art(1600, 900, (200, 100, 1400, 800));
        let f = Frame::new("f.png".into(), a, Sidecar::default(), Extras::default(), None);
        assert_eq!(f.plan(Wide::AsMade, win, Mode::Art).unwrap().fit, Fit::Made);
        assert_eq!(f.plan(Wide::Hide, win, Mode::Art).unwrap().fit, Fit::Made, "a picture of its shape is as made");
        assert_eq!(f.plan(Wide::AsMade, 21.0 / 9.0, Mode::Art).unwrap().fit, Fit::Made);
        assert_eq!(f.plan(Wide::Frame, 21.0 / 9.0, Mode::Art).unwrap().fit, Fit::Procedural);
        assert_eq!(f.plan(Wide::Hide, 21.0 / 9.0, Mode::Art), None);
    }

    fn wide_frame(sidecar: &str) -> Frame {
        let pic = |w: usize, h: usize| Tex::from_rgba([w, h], &vec![200; w * h * 4]);
        let (sidecar, bad) = Sidecar::parse(sidecar);
        assert!(bad.is_empty(), "{bad:?}");
        let extras = Extras {
            wings: [0, 1].map(|i| sidecar.wings[i].as_ref().map(|w| (pic(40, 100), w.inner_left, w.seamless))),
            marquee: sidecar.marquee.as_ref().map(|_| pic(120, 20)),
            images: None,
        };
        // A frame with a 4:3 window (1200 x 900 inside 1600 x 1100).
        let mut a = art(1600, 1100, (200, 100, 1400, 1000));
        a.extend = sidecar.extend.clone();
        Frame::new("f.png".into(), a, sidecar, extras, None)
    }

    /// The player's Side fill beats the sidecar's `wide`; Auto (None) leaves
    /// it; Wings with no wing loaded counts as Auto; the plan, and so the
    /// layout, follows it.
    #[test]
    fn the_players_wide_fill_beats_the_sidecar_and_wings_need_a_wing() {
        let f = wide_frame("wide = spill\n");
        let win = 32.0 / 9.0;
        let plan = |f: &Frame, c| f.plan_fill(Wide::AsMade, win, Mode::Art, c).unwrap();
        assert_eq!(plan(&f, None).fill, Fill::Spill, "Auto: the frame's own");
        assert_eq!(plan(&f, Some(Fill::Dark)).fill, Fill::Dark);
        // Wings with none loaded: as Auto, here the sidecar's spill.
        assert!(!f.has_wings());
        assert_eq!(plan(&f, Some(Fill::Wings)).fill, Fill::Spill);
        assert_eq!(wide_frame("").fill_for(Mode::Both, Some(Fill::Wings)), Fill::Spill);
        assert_eq!(wide_frame("").fill_for(Mode::Art, Some(Fill::Wings)), Fill::Dark);
        // With a wing the choice is honoured, and beats a sidecar `dark`.
        let w = wide_frame("wide = dark\nwing = both Wing.png\n");
        assert!(w.has_wings());
        assert_eq!(plan(&w, None).fill, Fill::Dark);
        assert_eq!(plan(&w, Some(Fill::Wings)).fill, Fill::Wings);
        // `plan` is Auto.
        assert_eq!(f.plan(Wide::AsMade, win, Mode::Art), Some(plan(&f, None)));
        // The layout changes with the choice.
        let (pw, ph) = (3840, 1080);
        let key = |c| f.draw(plan(&f, c), pw, ph, true).unwrap().params.to_vec();
        assert_ne!(key(None), key(Some(Fill::Dark)));
        assert_ne!(key(Some(Fill::Dark)), key(Some(Fill::Spill)));
        assert_eq!(key(None), key(Some(Fill::Wings)), "Wings without a wing is Auto");
        assert_eq!(key(Some(Fill::Dark)), key(Some(Fill::Dark)));
    }

    #[test]
    fn wings_and_the_marquee_come_with_side_room() {
        let f = wide_frame("wide = wings\nwing = both Wing.png\nmarquee = Sign.png\n");
        // A frame that follows the picture to 16:9 and is as wide as the window:
        // no room at the sides, no wings, no marquee.
        let text = "wide = wings\nwing = both Wing.png\nmarquee = Sign.png\n";
        let spans = wide_frame(&format!("{text}extend = top 500-1100\nextend = bottom 500-1100\n"));
        let plan = spans.plan_sized(Wide::Follow, 16.0 / 9.0, true, (1920, 1080), Mode::Art, None).unwrap();
        assert_eq!(plan.fit, Fit::Follow);
        assert!(!plan.capped);
        assert_eq!(spans.fill_in(plan, 1920, 1080), Fill::Dark);
        assert_eq!(spans.top(plan, 1920, 1080), 0.0);
        // A plain 16:9 frame on a 2:1 display is below the
        // cap, but leaves 5.5% each side: the wings are drawn there, the
        // marquee (which would shrink the picture) is not.
        let (sc, _) = Sidecar::parse("wide = wings\nwing = both Wing.png\nmarquee = Sign.png\n");
        let pic = |w: usize, h: usize| Tex::from_rgba([w, h], &vec![200; w * h * 4]);
        let extras = Extras {
            wings: [0, 1].map(|i| sc.wings[i].as_ref().map(|w| (pic(40, 100), w.inner_left, w.seamless))),
            marquee: Some(pic(120, 20)),
            images: None,
        };
        let g = Frame::new("g.png".into(), art(1600, 900, (0, 0, 1600, 900)), sc, extras, None);
        // The art as authored (Made), centred, leaves the rest of a wider window.
        let made = Plan {
            fit: Fit::Made,
            aspect: 16.0 / 9.0,
            fill: Fill::Wings,
            base: Fill::Dark,
            capped: false,
            fills: false,
        };
        let room = g.side_space(made, 3680, 1600);
        assert!(room > 3680.0 * WING_ROOM && room < 3680.0 * MARQUEE_ROOM, "{room}");
        assert_eq!(g.fill_in(made, 3680, 1600), Fill::Wings);
        assert_eq!(g.top(made, 3680, 1600), 0.0, "no marquee below a fifth of room");
        // No room: no wings.
        assert_eq!(g.fill_in(made, 1920, 1080), Fill::Dark);
        // A sliver (under 5% each side, here about 3%) is not enough for wings.
        let room = g.side_space(made, 3000, 1600);
        assert!(room > 0.0 && room < 3000.0 * WING_ROOM, "{room}");
        assert_eq!(g.fill_in(made, 3000, 1600), Fill::Dark);
        // Past it they are in effect, and with the spill the base is spill.
        let plan = f.plan(Wide::AsMade, 32.0 / 9.0, Mode::Both).unwrap();
        assert!(plan.capped);
        assert_eq!(f.fill_in(plan, 3840, 1080), Fill::Wings);
        let low = spans.plan_sized(Wide::Follow, 16.0 / 9.0, true, (1920, 1080), Mode::Both, None).unwrap();
        assert_eq!(spans.fill_in(low, 1920, 1080), Fill::Spill);
    }

    /// Fill the screen (`solve`): a marquee takes nothing from the picture, as the player draws it.
    #[test]
    fn a_marquee_does_not_shrink_a_picture_that_fills_the_screen() {
        let text = "wide = wings\nwing = both Wing.png\n";
        let (plain, sign) = (wide_frame(text), wide_frame(&format!("{text}marquee = Sign.png\n")));
        for (w, h) in [(1920u32, 1080u32), (2560, 1080), (3840, 1080)] {
            let pa = w as f32 / h as f32;
            let plan = |f: &Frame, pa, solve| f.plan_sized(Wide::Follow, pa, solve, (w, h), Mode::Art, None).unwrap();
            let p = plan(&sign, pa, true);
            assert!(p.capped && p.fill == Fill::Wings, "{w}x{h}: held short, with wings");
            assert_eq!(sign.top(p, w, h), 0.0, "{w}x{h}");
            assert_eq!(sign.picture(p, w, h), plain.picture(plan(&plain, pa, true), w, h), "{w}x{h}");
            assert_eq!(sign.draw(p, w, h, true).unwrap().params[3] as u32 & 2, 0, "{w}x{h}: no sign");
        }
        // 16:9 on a 32:9 display is not asked to fill it: the sign is drawn.
        let p = sign.plan_sized(Wide::Follow, 16.0 / 9.0, false, (3840, 1080), Mode::Art, None).unwrap();
        assert!(sign.top(p, 3840, 1080) > 0.0);
    }

    /// `wide = mirror` (removed) is said, and leaves the default fill.
    #[test]
    fn a_sidecar_wide_mirror_is_said_and_falls_back() {
        let (s, bad) = Sidecar::parse("wide = mirror\nstretch = no\n");
        assert_eq!(s.wide, None);
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].contains("mirror") && bad[0].contains("removed"), "{bad:?}");
    }

    #[test]
    fn the_wide_and_wing_keys_read_and_keep_file_case() {
        let (s, bad) = Sidecar::parse("wide = Wings\nwing = both Side.PNG\nmarquee = Top Sign.webp\n");
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(s.wide, Some(Fill::Wings));
        let w = |i: usize| s.wings[i].clone().unwrap();
        assert_eq!((w(0).file.as_str(), w(0).inner_left, w(1).inner_left), ("Side.PNG", true, true));
        assert_eq!(s.marquee.as_deref(), Some("Top Sign.webp"));
        // `seamless` and `mirror` read in either order, and only as the line's last words.
        let (s, bad) = Sidecar::parse("wing = left a.png seamless\nwing = right b c.png mirror seamless\n");
        assert!(bad.is_empty(), "{bad:?}");
        let w = |i: usize| s.wings[i].clone().unwrap();
        assert_eq!((w(0).file.as_str(), w(0).seamless, w(0).inner_left), ("a.png", true, false));
        assert_eq!((w(1).file.as_str(), w(1).seamless, w(1).inner_left), ("b c.png", true, false));
        let (s, _) = Sidecar::parse("wing = both a.png\n");
        assert!(!s.wings[0].as_ref().unwrap().seamless, "a panel keeps its shadow unless it says so");
        let (s, _) = Sidecar::parse("wing = left a.png\nwing = right b.png mirror\n");
        let w = |i: usize| s.wings[i].clone().unwrap();
        assert_eq!((w(0).file.as_str(), w(0).inner_left), ("a.png", false));
        assert_eq!((w(1).file.as_str(), w(1).inner_left), ("b.png", false));
        let (s, bad) =
            Sidecar::parse("wide = tiled\nwing = up a.png\nwing = left ../a.png\nwing = left\nmarquee = a/b.png\n");
        assert_eq!(bad.len(), 5, "{bad:?}");
        assert_eq!((s.wide, s.wings, s.marquee), (None, [None, None], None));
    }

    #[test]
    fn comments_are_not_colours_and_unknown_bind_targets_are_said() {
        let (s, bad) = Sidecar::parse(
            "lamp = go 1,2,3,4 #cafe01 # kept\nlamp = b 1,2,3,4 #f80 #bad\n#cafe01\nbind = go input.start # #bad\n",
        );
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(s.spec.lamps.len(), 2);
        assert_eq!(s.spec.lamps[1].color, [1.0, 136.0 / 255.0, 0.0]);
        let (_, bad) = Sidecar::parse("lamp = go 1,2,3,4 #fff\nbind = gone input.start\n");
        assert!(bad.iter().any(|m| m.contains("gone")), "{bad:?}");
        // A hex word where the colour is not: a comment, so the lamp lacks its colour.
        let (s, bad) = Sidecar::parse("lamp = go 1,2,3,4 #bad\nlamp = x 1,2,3,4 #bad1\n");
        assert_eq!(s.spec.lamps.len(), 1);
        assert_eq!(bad.len(), 1, "{bad:?}");
    }

    #[test]
    fn sidecar_reads_its_keys() {
        let (s, bad) = Sidecar::parse("# a frame\nstretch = no\nwindow = 10, 20, 300,200\nLighting = Cabinet\n");
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!((s.window, s.lighting), (Some([10.0, 20.0, 300.0, 200.0]), Some(Lighting::Cabinet)));
        let (d, _) = Sidecar::parse("");
        assert_eq!(d, Sidecar::default());
        assert!(d.window.is_none() && d.lighting.is_none());
        let (s, bad) = Sidecar::parse("stretch = maybe\nwindow = 1,2,3\nlighting = off\nsurprise = 1\njunk\n");
        assert_eq!(bad.len(), 4, "{bad:?}");
        assert_eq!((s.window, s.lighting), (None, Some(Lighting::Off)));
    }

    #[test]
    fn a_window_override_replaces_the_alpha() {
        // Opaque all over: no window by alpha, one by the override.
        let px = vec![255u8; 100 * 60 * 4];
        assert!(from_pixels("f.png", [100, 60], px.clone(), None).is_err());
        let a = from_pixels("f.png", [100, 60], px, Some([10.0, 8.0, 80.0, 44.0])).unwrap();
        assert_eq!((a.win.x0, a.win.y0, a.win.x1, a.win.y1), (10.0, 8.0, 90.0, 52.0));
        assert_eq!(a.rgba[(30 * 100 + 50) * 4 + 3], 0, "cut out");
        assert_eq!(a.rgba[3], 255);
    }

    #[test]
    fn big_frames_are_scaled_down_once() {
        let (w, h) = (MAX_SIDE * 2, 400);
        let px = frame(w, h, (1000, 80, w - 1000, 320));
        let a = from_pixels("big.png", [w, h], px, None).unwrap();
        assert_eq!(a.size[0], MAX_SIDE);
        assert!((a.win.x0 - 500.0).abs() <= 2.0, "{:?}", a.win);
    }

    #[test]
    fn resampling_averages_down_and_keeps_alpha() {
        // A 4x4 checker of black and white averages to grey; transparent stays so.
        let mut px = Vec::new();
        for y in 0..4 {
            for x in 0..4 {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                px.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let r = resample(&px, [4, 4], [2, 2]);
        assert!(r.as_chunks::<4>().0.iter().all(|p| (p[0] as i32 - 128).abs() <= 1 && p[3] == 255), "{r:?}");
        let clear = vec![0u8; 16 * 16 * 4];
        assert!(resample(&clear, [16, 16], [5, 5]).iter().all(|&b| b == 0));
        // Going up keeps the colour of a flat area.
        let flat: Vec<u8> = (0..2 * 2).flat_map(|_| [10u8, 20, 30, 255]).collect();
        assert!(resample(&flat, [2, 2], [7, 5]).as_chunks::<4>().0.iter().all(|p| *p == [10, 20, 30, 255]));
    }

    // Composition off the main thread, settling, stills and guards.

    fn plan_of(f: &Frame, w: u32, h: u32) -> Plan {
        f.plan(Wide::AsMade, w as f32 / h as f32, Mode::Both).unwrap()
    }

    #[test]
    fn lamps_are_finite_sane_and_a_summary_says_what_was_dropped() {
        let ok = "lamp = a 10,20,30,40 #ff0000\n";
        assert_eq!(Sidecar::parse(ok).0.spec.lamps.len(), 1);
        for bad in [
            "lamp = a nan,0,10,10 #fff",
            "lamp = a 0,nan,10,10 #fff",
            "lamp = a 0,0,nan,10 #fff",
            "lamp = a 0,0,10,nan #fff",
            "lamp = a inf,0,10,10 #fff",
            "lamp = a 0,0,inf,10 #fff",
            "lamp = a 0,0,10,-inf #fff",
            "lamp = a 0,0,0,10 #fff",
            "lamp = a 1e30,0,10,10 #fff",
            "lamp = a 0,0,1e30,10 #fff",
        ] {
            let (s, notes) = Sidecar::parse(bad);
            assert!(s.spec.lamps.is_empty(), "{bad}");
            assert_eq!(notes.len(), 1, "{bad}: {notes:?}");
        }
        // Past the limits: one summary line, not one per entry; the limits hold.
        let mut text = String::new();
        for i in 0..40 {
            text += &format!("lamp = l{i} 1,1,5,5 #fff\n");
        }
        for _ in 0..140 {
            text += "bind = streaks lamp.start\n";
        }
        for _ in 0..30 {
            text += "layer = streaks\n";
        }
        for i in 0..40 {
            text += &format!("keep = top {}-{}\n", i * 10, i * 10 + 5);
        }
        let (s, notes) = Sidecar::parse(&text);
        assert_eq!(s.spec.lamps.len(), crate::surround::MAX_LAMPS);
        assert_eq!(s.spec.binds.len(), crate::surround::MAX_BINDS);
        assert_eq!(s.spec.layers.len(), crate::surround::MAX_LAYERS);
        assert_eq!(s.keep[0].len(), MAX_KEEP);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("over the limits"), "{notes:?}");
        // A long `keep` line is capped too.
        let line = (0..50).map(|i| format!("{}-{}", i * 10, i * 10 + 5)).collect::<Vec<_>>().join(", ");
        let (s, notes) = Sidecar::parse(&format!("keep = bottom {line}\n"));
        assert_eq!(s.keep[1].len(), MAX_KEEP);
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn lamps_scale_with_a_frame_that_was_scaled_down_on_load() {
        let d = dir("lampscale");
        let (w, h) = (4600usize, 1000usize);
        let mut px = vec![255u8; w * h * 4];
        for y in 100..900 {
            for x in 300..4300 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        std::fs::write(d.join("f.png"), png::encode_rgba(w, h, &px)).unwrap();
        std::fs::write(d.join("f.txt"), "lamp = a 2000,500,100,50 #ff0000\nwindow = 300,100,4000,800\n").unwrap();
        let (art, side) = load_art(&d.join("f.png")).unwrap();
        let k = art.size[0] as f32 / w as f32;
        assert!(k < 1.0);
        let r = side.spec.lamps[0].rect;
        for (got, want) in r.iter().zip([2000.0, 500.0, 100.0, 50.0]) {
            assert!((got - want * k).abs() < 1e-3, "{r:?}");
        }
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn images_parse_and_the_limits_hold() {
        let (s, notes) = Sidecar::parse("image = Board Board.PNG 10,20,30,40\n");
        assert!(notes.is_empty(), "{notes:?}");
        // The name is lower-cased as every target is; the file keeps its case.
        assert_eq!(s.spec.images.len(), 1);
        let i = &s.spec.images[0];
        assert_eq!((i.name.as_str(), i.file.as_str(), i.rect), ("board", "Board.PNG", [10.0, 20.0, 30.0, 40.0]));
        for bad in [
            "image = a",
            "image = a f.png",
            "image = a f.png 1,2,3",
            "image = a f.png 1,2,0,4",
            "image = a f.png nan,2,3,4",
            "image = a f.png 1e30,2,3,4",
            "image = a ../f.png 1,2,3,4",
            "image = a dir/f.png 1,2,3,4",
            "image = a /f.png 1,2,3,4",
            "image = a f.png 1,2,3,4 extra",
            "image = bad!name f.png 1,2,3,4",
            "image = streaks f.png 1,2,3,4",
            "image = spill f.png 1,2,3,4",
        ] {
            let (s, notes) = Sidecar::parse(bad);
            assert!(s.spec.images.is_empty(), "{bad}");
            assert_eq!(notes.len(), 1, "{bad}: {notes:?}");
        }
        // Past 16: the extras are dropped and said once, with the other limits' summary.
        let mut text = String::new();
        for i in 0..30 {
            text += &format!("image = i{i} f.png 1,1,5,5\n");
        }
        let (s, notes) = Sidecar::parse(&text);
        assert_eq!(s.spec.images.len(), crate::surround::MAX_IMAGES);
        assert_eq!(crate::surround::MAX_IMAGES, 16);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("over the limits") && notes[0].contains("16 images"), "{notes:?}");
    }

    #[test]
    fn image_names_share_the_lamp_namespace() {
        for text in [
            "lamp = a 1,1,5,5 #fff\nimage = a f.png 1,1,5,5\n",
            "image = a f.png 1,1,5,5\nlamp = a 1,1,5,5 #fff\n",
            "image = a f.png 1,1,5,5\nimage = A g.png 1,1,5,5\n",
        ] {
            let (s, notes) = Sidecar::parse(text);
            assert_eq!(notes.len(), 1, "{text}: {notes:?}");
            assert!(notes[0].contains("already there"), "{notes:?}");
            assert_eq!(s.spec.lamps.len() + s.spec.images.len(), 1, "{text}");
        }
    }

    #[test]
    fn an_image_is_a_bind_target_and_a_bind_to_nothing_is_still_said() {
        // The bind may come before the image, as for a lamp.
        let (s, notes) =
            Sidecar::parse("bind = lit input.start\nimage = lit f.png 1,1,5,5\nbind = ghost input.start\n");
        assert_eq!(s.spec.binds[0].slot, Some(crate::surround::Slot::Image(0)));
        assert_eq!(s.spec.binds[1].slot, None);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("ghost") && notes[0].contains("an image"), "{notes:?}");
    }

    /// An image is placed as a lamp over the same box is, whatever the window's
    /// shape (not Follow picture, where a lamp over a span grows and an image keeps its
    /// shape), so it is never distorted relative to a lamp.
    #[test]
    fn an_image_is_placed_where_a_lamp_with_its_box_is() {
        let text = "lamp = ta 120,10,160,40 #fff\nimage = ia a.png 120,10,160,40\n\
            lamp = tb 400,10,100,40 #fff\nimage = ib a.png 400,10,100,40\n\
            lamp = ba 500,450,200,40 #fff\nimage = ic a.png 500,450,200,40\n";
        let f = testkit::frame([800, 500], text);
        for (w, h) in [(1000u32, 500u32), (1600, 500), (2400, 600), (700, 700), (900, 1200)] {
            let plan = plan_of(&f, w, h);
            let (lamps, images) = (f.lamp_rects(plan, w, h), f.image_rects(plan, w, h));
            assert_eq!((lamps.len(), images.len()), (3, 3));
            // Lamps and images were declared in pairs over one box each.
            for (l, i) in lamps.iter().zip([images[0], images[1], images[2]]) {
                for (a, b) in l.iter().zip(i) {
                    assert!((a - b).abs() < 1e-3, "{w}x{h}: lamp {l:?} image {i:?}");
                }
            }
            let draw = f.draw(plan, w, h, true).unwrap();
            assert_eq!(draw.images.iter().map(|p| p.rect).collect::<Vec<_>>(), images);
        }
    }

    #[test]
    fn the_default_wide_picture_follows_and_a_frame_without_spans_is_as_made() {
        assert_eq!(Wide::default(), Wide::Follow);
        assert_eq!(crate::settings::GameSettings::default().bezel_wide, Wide::Follow);
        assert_eq!(Wide::parse("follow"), Some(Wide::Follow));
        assert_eq!(Wide::parse("made"), Some(Wide::AsMade));
        assert_eq!(Wide::parse("stretch"), Some(Wide::Follow), "the retired Stretch frame is read as Follow picture");
        assert_eq!(Wide::parse("frame"), Some(Wide::Frame));
        let f = wide_frame("");
        for (w, h) in [(1600u32, 1200u32), (1920, 1080), (2560, 1080), (3440, 1440), (5120, 1440)] {
            let pa = w as f32 / h as f32;
            let plan = f.plan_sized(Wide::default(), pa, true, (w, h), Mode::Art, None).unwrap();
            assert_eq!(plan.fit, Fit::Made, "{w}x{h}");
        }
    }

    /// As made: the art keeps its own shape at every window shape, centred (standing on the
    /// bottom edge in a window taller than 16:9), and the picture is held to the art window's.
    #[test]
    fn as_made_keeps_the_arts_aspect_at_every_window_shape() {
        let f = wide_frame("");
        let art_aspect = f.art.size[0] as f32 / f.art.size[1] as f32;
        let win = f.art.win.aspect();
        for (w, h) in [(1600u32, 1200u32), (1920, 1080), (2560, 1080), (3440, 1440), (5120, 1440), (1000, 1000)] {
            let plan = f.plan(Wide::AsMade, w as f32 / h as f32, Mode::Art).unwrap();
            assert_eq!(plan.fit, Fit::Made);
            assert!((plan.aspect - win).abs() < 1e-3, "{w}x{h}: the picture has the window's shape");
            let l = f.layout(plan, w, h);
            assert!((l.fr[2] / l.fr[3] - art_aspect).abs() < 1e-3, "{w}x{h}: art {:?}", l.fr);
            assert!(((l.fr[0] + l.fr[2] / 2.0) - w as f32 / 2.0).abs() < 1.0, "{w}x{h}: centred");
            if bezel::layout::is_tall(w as f32, h as f32) {
                assert!((l.fr[1] + l.fr[3] - h as f32).abs() < 1.0, "{w}x{h}: on the bottom edge");
            } else {
                assert!(((l.fr[1] + l.fr[3] / 2.0) - h as f32 / 2.0).abs() < 1.0, "{w}x{h}: centred");
            }
            assert!(l.fr[2] <= w as f32 + 0.5 && l.fr[3] <= h as f32 + 0.5, "{w}x{h}: fits");
        }
    }

    #[test]
    fn wings_get_room_under_the_default_at_21_9() {
        let f = wide_frame("wide = wings\nwing = both W.png\n");
        for (w, h) in [(2560u32, 1080u32), (3440, 1440), (5120, 1440)] {
            let plan = f.plan(Wide::default(), w as f32 / h as f32, Mode::Art).unwrap();
            assert_eq!(plan.fill, Fill::Wings);
            assert!(plan.capped, "{w}x{h}: the picture is held to the art's window");
            assert!(f.draw(plan, w, h, true).is_some());
            let geos = f.geos_of(plan, w, h);
            assert!(geos[0].is_some() && geos[1].is_some(), "{w}x{h}: both wings are drawn");
        }
    }

    /// A box carried by slices that scale the two axes apart keeps its shape: the smaller
    /// factor, centred.
    #[test]
    fn a_box_keeps_its_shape_centred_where_it_was_carried() {
        let r = keep_shape([10.0, 10.0], [100.0, 0.0, 40.0, 20.0]);
        assert_eq!(r, [110.0, 0.0, 20.0, 20.0]);
    }

    #[test]
    fn on_left_and_on_right_parse_for_lamps_and_images() {
        let (s, notes) = Sidecar::parse(
            "image = a f.png 1,2,3,4 on left\nimage = b f.png 1,2,3,4 ON Right\nimage = c f.png 1,2,3,4\n\
             lamp = l 1,2,3,4 #fff on right\nlamp = m 1,2,3,4 #ff8800\nlamp = n 1,2,3,4 #fff on left\n",
        );
        assert!(notes.is_empty(), "{notes:?}");
        let img: Vec<_> = s.spec.images.iter().map(|i| i.wing).collect();
        assert_eq!(img, [Some(0), Some(1), None]);
        let lamp: Vec<_> = s.spec.lamps.iter().map(|l| l.wing).collect();
        assert_eq!(lamp, [Some(1), None, Some(0)]);
        assert_eq!(s.spec.lamps[0].color, [1.0, 1.0, 1.0]);
        for bad in [
            "image = a f.png 1,2,3,4 on",
            "image = a f.png 1,2,3,4 on up",
            "image = a f.png 1,2,3,4 at left",
            "image = a f.png 1,2,3,4 on left now",
            "lamp = l 1,2,3,4 #fff on",
            "lamp = l 1,2,3,4 #fff on top",
        ] {
            let (s, notes) = Sidecar::parse(bad);
            assert!(s.spec.images.is_empty() && s.spec.lamps.is_empty(), "{bad}");
            assert_eq!(notes.len(), 1, "{bad}: {notes:?}");
        }
        // A box on a wing is in the wing's pixels: it does not scale with the art.
        let d = dir("wingscale");
        let (w, h) = (4600usize, 1000usize);
        let mut px = vec![255u8; w * h * 4];
        for y in 100..900 {
            for x in 300..4300 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        std::fs::write(d.join("f.png"), png::encode_rgba(w, h, &px)).unwrap();
        std::fs::write(
            d.join("f.txt"),
            "image = a a.png 2000,500,100,50 on left\nimage = b a.png 2000,500,100,50\nlamp = c 2000,500,100,50 #fff on right\nwindow = 300,100,4000,800\n",
        )
        .unwrap();
        let (_, side) = load_art(&d.join("f.png")).unwrap();
        assert_eq!(side.spec.images[0].rect, [2000.0, 500.0, 100.0, 50.0]);
        assert!(side.spec.images[1].rect[0] < 2000.0);
        assert_eq!(side.spec.lamps[0].rect, [2000.0, 500.0, 100.0, 50.0]);
        std::fs::remove_dir_all(&d).ok();
    }

    /// A box on a wing maps as the wing is drawn: scaled to the window's height,
    /// its distance from the frame as the wing has it, mirrored with a mirrored
    /// wing (a `both` wing on the left too), cut to the part that shows.
    #[test]
    fn a_box_on_a_wing_follows_the_wing_at_21_9_and_32_9() {
        let text = "wide = wings\nwing = both W.png\nimage = l f.png 10,20,20,40 on left\nimage = r f.png 10,20,20,40 on right\n\
                    lamp = ll 10,20,20,40 #fff on left\nlamp = lr 10,20,20,40 #fff on right\n";
        let f = wide_frame(text);
        for (aspect, w, h) in [(21.0 / 9.0, 2560u32, 1080u32), (32.0 / 9.0, 3840, 1080)] {
            let plan = f.plan(Wide::AsMade, aspect, Mode::Art).unwrap();
            assert_eq!(plan.fill, Fill::Wings);
            let l = f.layout(plan, w, h);
            let (s0, s1) = (l.fr[0].round(), (l.fr[0] + l.fr[2]).round());
            // The wing picture is 40 x 100 texels shown 432 pixels high; across, as many texels a
            // pixel as the room allows (a narrower side shows only the inner part).
            let geos = f.geos_of(plan, w, h);
            let (gl, gr) = (geos[0].expect("left wing"), geos[1].expect("right wing"));
            assert_eq!(gl.kx, gr.kx);
            let (ww, kx) = (gl.ww, gl.kx);
            let (j0, j1) = (10.0 / kx, 30.0 / kx);
            let places = f.image_places(plan, w, h);
            let (a, b) = (places[0], places[1]);
            let near = |x: f32, y: f32| assert!((x - y).abs() < 1.5, "{aspect}: {x} vs {y}");
            // Left: the file's inner edge is at the frame, so the box is mirrored across the seam.
            near(a.full[0], s0 - j1);
            near(a.full[2], j1 - j0);
            assert!(a.flip && !b.flip, "the left of a `both` wing is mirrored");
            near(b.full[0], s1 + j0);
            near(b.full[2], j1 - j0);
            for pl in [a, b] {
                // Centred on the box's place, at the box's own 1:2 shape (the smaller factor).
                near(pl.full[1] + pl.full[3] / 2.0, 40.0 * h as f32 / 100.0);
                near(pl.full[2] * 2.0, pl.full[3]);
                // What shows is the box where the wing is shown (its inner `n` pixels).
                assert!(pl.rect[0] >= pl.full[0] - 0.01 && pl.rect[2] <= pl.full[2] + 0.01, "{pl:?} ({ww} wide)");
                if gl.n >= j1 {
                    assert_eq!(pl.rect, pl.full);
                }
            }
            assert_eq!((a.on_wing, b.on_wing), (1, 2));
            // The two sides are mirror images about the frame.
            near(s0 - a.full[0] - a.full[2], b.full[0] - s1);
            // Lamps are placed the same way (the rectangle they light).
            let lamps = f.lamp_rects(plan, w, h);
            assert_eq!(lamps[0], a.full);
            assert_eq!(lamps[1], b.full);
            let d = f.draw(plan, w, h, true).unwrap();
            assert_eq!(d.lamp_clips.len(), 2);
            near(d.lamp_clips[0][1], s0);
            near(d.lamp_clips[1][0], s1);
        }
        // `mirror` on a right wing: the box is the other way round.
        let g = wide_frame("wide = wings\nwing = right W.png mirror\nimage = r f.png 10,20,20,40 on right\n");
        let plan = g.plan(Wide::AsMade, 32.0 / 9.0, Mode::Art).unwrap();
        let (w, h) = (3840u32, 1080u32);
        let s1 = (g.layout(plan, w, h).fr[0] + g.layout(plan, w, h).fr[2]).round();
        let kx = 40.0 / (40.0 * h as f32 / 100.0);
        let pl = g.image_places(plan, w, h)[0];
        assert!(pl.flip);
        assert!((pl.full[0] - (s1 + 10.0 / kx)).abs() < 1.5, "{pl:?}");
    }

    /// Where the side is narrower than the wing only its inner part shows, and a
    /// box is cut there; one wholly beyond it is not drawn.
    #[test]
    fn a_box_on_a_narrow_wing_is_cut_and_one_past_it_is_not_drawn() {
        let f = wide_frame(
            "wide = wings\nwing = both W.png\nimage = cut f.png 10,20,30,40 on left\nimage = past f.png 36,20,4,40 on left\n\
             lamp = lp 36,20,4,40 #fff on left\n",
        );
        let (w, h) = (2200u32, 1080u32);
        let plan = f.plan(Wide::AsMade, 2200.0 / 1080.0, Mode::Art).unwrap();
        assert_eq!(f.fill_in(plan, w, h), Fill::Wings);
        let s0 = f.layout(plan, w, h).fr[0].round();
        let n = f.geos_of(plan, w, h)[0].expect("a wing").n;
        assert!((2.0..432.0).contains(&n), "the side is narrower than the wing: {n}");
        let places = f.image_places(plan, w, h);
        let cut = places[0];
        assert!(cut.full[2] > cut.rect[2] && cut.rect[2] > 0.0, "{cut:?}");
        assert!(cut.rect[0] >= s0 - n - 0.01 && cut.rect[0] + cut.rect[2] <= s0 + 0.01, "{cut:?} {s0} {n}");
        assert_eq!(places[1].rect, NOWHERE, "wholly beyond the inner part");
        assert_eq!(f.lamp_rects(plan, w, h)[0], PARKED, "a lamp there is put out");
    }

    #[test]
    fn a_box_on_a_wing_that_is_not_drawn_is_nowhere() {
        let text = "wing = both W.png\nimage = i f.png 1,2,3,4 on left\nlamp = l 1,2,3,4 #fff on right\n";
        let check = |f: &Frame, plan: Plan, w: u32, h: u32, why: &str| {
            assert_eq!(f.image_places(plan, w, h)[0].rect, NOWHERE, "{why}");
            assert_eq!(f.lamp_rects(plan, w, h)[0], PARKED, "{why}");
        };
        // Side fill dark, whatever the room.
        let f = wide_frame(&format!("wide = dark\n{text}"));
        let plan = f.plan(Wide::AsMade, 32.0 / 9.0, Mode::Art).unwrap();
        check(&f, plan, 3840, 1080, "dark fill");
        // Wings but no room (a 4:3 window).
        let f = wide_frame(&format!("wide = wings\n{text}"));
        let plan = f.plan(Wide::AsMade, 4.0 / 3.0, Mode::Art).unwrap();
        check(&f, plan, 1440, 1080, "no room");
        // Wings, but none loaded on the left.
        let f = wide_frame(
            "wide = wings\nwing = right W.png\nimage = i f.png 1,2,3,4 on left\nlamp = l 1,2,3,4 #fff on right\n",
        );
        let plan = f.plan(Wide::AsMade, 32.0 / 9.0, Mode::Art).unwrap();
        assert_eq!(f.image_places(plan, 3840, 1080)[0].rect, NOWHERE, "no wing on the left");
        assert_ne!(f.lamp_rects(plan, 3840, 1080)[0], PARKED, "but the right has one");
    }

    #[test]
    fn images_scale_with_a_frame_that_was_scaled_down_on_load() {
        let d = dir("imagescale");
        let (w, h) = (4600usize, 1000usize);
        let mut px = vec![255u8; w * h * 4];
        for y in 100..900 {
            for x in 300..4300 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        std::fs::write(d.join("f.png"), png::encode_rgba(w, h, &px)).unwrap();
        std::fs::write(d.join("f.txt"), "image = a a.png 2000,500,100,50\nwindow = 300,100,4000,800\n").unwrap();
        let (art, side) = load_art(&d.join("f.png")).unwrap();
        let k = art.size[0] as f32 / w as f32;
        assert!(k < 1.0);
        let r = side.spec.images[0].rect;
        for (got, want) in r.iter().zip([2000.0, 500.0, 100.0, 50.0]) {
            assert!((got - want * k).abs() < 1e-3, "{r:?}");
        }
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn image_files_load_scaled_down_with_alpha_and_pack_into_one_atlas() {
        let d = dir("imagepack");
        let mut big = vec![0u8; 2000 * 500 * 4];
        big.chunks_mut(4).for_each(|p| p.copy_from_slice(&[200, 100, 50, 128]));
        std::fs::write(d.join("big.png"), png::encode_rgba(2000, 500, &big)).unwrap();
        std::fs::write(d.join("small.png"), png::encode_rgba(8, 4, &[255u8; 8 * 4 * 4])).unwrap();
        std::fs::write(d.join("bad.png"), b"not a picture").unwrap();
        let (s, _) = Sidecar::parse(
            "image = a big.png 0,0,10,10\nimage = b missing.png 0,0,10,10\nimage = c small.png 0,0,10,10\nimage = d bad.png 0,0,10,10\n",
        );
        let atlas = Extras::load_images(Beside::Dir(&d), &s).expect("two pictures");
        // `big` is scaled to 1024 a side at most, its alpha kept; the unreadable ones have no rectangle.
        assert_eq!(atlas.rects[0][2..], [1024.0, 256.0]);
        assert_eq!(atlas.rects[1], [0.0; 4]);
        assert_eq!(atlas.rects[3], [0.0; 4]);
        assert_eq!(atlas.rects[2][2..], [8.0, 4.0]);
        let [aw, ah] = atlas.tex.size;
        let at = |x: usize, y: usize| &atlas.tex.levels[0][(y * aw as usize + x) * 4..][..4];
        let r = atlas.rects[0];
        let p = at(r[0] as usize + 10, r[1] as usize + 10);
        assert!(p[3] >= 126 && p[3] <= 130 && p[0] > 90 && p[0] < 110, "premultiplied by alpha: {p:?}");
        // The pictures do not overlap and lie inside the atlas.
        for (i, a) in atlas.rects.iter().enumerate().filter(|(_, a)| a[2] > 0.0) {
            assert!(a[0] + a[2] <= aw as f32 && a[1] + a[3] <= ah as f32, "{a:?}");
            for b in atlas.rects.iter().skip(i + 1).filter(|b| b[2] > 0.0) {
                assert!(a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1]);
            }
        }
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_lamp_over_the_picture_is_cut_to_outside_it() {
        let pic = [100.0, 100.0, 200.0, 100.0];
        // Clear of it: as it was.
        assert_eq!(outside([10.0, 10.0, 20.0, 20.0], pic), [10.0, 10.0, 20.0, 20.0]);
        // Half over its left edge: the part left of it.
        let r = outside([80.0, 120.0, 40.0, 20.0], pic);
        assert_eq!(r, [80.0, 120.0, 20.0, 20.0]);
        // Over a corner: the larger of the two parts, not touching the picture.
        let r = outside([280.0, 180.0, 60.0, 60.0], pic);
        assert!(r[0] >= 300.0 || r[1] >= 200.0, "{r:?}");
        // Inside: put out of the window.
        assert_eq!(outside([150.0, 120.0, 10.0, 10.0], pic), PARKED);
        // Whatever the rect, nothing returned overlaps the picture.
        for x in (0..400).step_by(37) {
            for y in (0..300).step_by(29) {
                let r = outside([x as f32, y as f32, 55.0, 45.0], pic);
                let over = r[0] < 300.0 && r[0] + r[2] > 100.0 && r[1] < 200.0 && r[1] + r[3] > 100.0;
                assert!(!over, "{x},{y}: {r:?}");
            }
        }
    }

    // The layout the shader draws from: fills, wings, the marquee, the middle
    // check and the guards.

    /// A frame with a gloss mask (the art's size) and a lamp.
    fn glossy(sidecar: &str) -> Frame {
        let (sidecar, bad) = Sidecar::parse(sidecar);
        assert!(bad.is_empty(), "{bad:?}");
        let a = art(1600, 900, (200, 100, 1400, 800));
        let mask = Tex::from_gloss(a.size, &a.rgba);
        Frame::new("g.png".into(), a, sidecar, Extras::default(), Some(mask))
    }

    #[test]
    fn the_fill_defaults_follow_the_surround() {
        let f = wide_frame("");
        assert_eq!(
            (f.fill(Mode::Art), f.fill(Mode::Spill), f.fill(Mode::Both)),
            (Fill::Dark, Fill::Spill, Fill::Spill)
        );
    }

    /// A frame that asks only for streaks (Auto) plans as Art: the default
    /// fill is Dark; its `wide = spill` and a Side fill of Glow still give
    /// the spill (which the surround turns on beside the frame).
    #[test]
    fn a_streaks_only_frame_keeps_the_dark_wall_and_its_spill_choices() {
        let f = wide_frame("layer = streaks\n");
        assert_eq!(f.plan(Wide::AsMade, 21.0 / 9.0, Mode::Art).unwrap().fill, Fill::Dark);
        let w = wide_frame("layer = streaks\nwide = spill\n");
        assert_eq!(w.plan(Wide::AsMade, 21.0 / 9.0, Mode::Art).unwrap().fill, Fill::Spill);
        assert_eq!(f.plan_fill(Wide::AsMade, 21.0 / 9.0, Mode::Art, Some(Fill::Spill)).unwrap().fill, Fill::Spill);
    }

    /// A `seamless` wing continues the frame's art: it is scaled to the frame's height and
    /// starts at the frame's top (below the marquee), so its rows meet the frame's; a plain
    /// panel is scaled to the window.
    #[test]
    fn a_seamless_wing_takes_the_frames_rows_and_a_panel_the_windows() {
        let (w, h) = (2560u32, 1080u32);
        for (line, seamless) in [("wing = both Wing.png\n", false), ("wing = both Wing.png seamless\n", true)] {
            let f = wide_frame(&format!("wide = wings\n{line}marquee = Sign.png\n"));
            let plan = f.plan(Wide::AsMade, 21.0 / 9.0, Mode::Art).unwrap();
            let l = f.layout(plan, w, h);
            assert!(l.fr[1] > 1.0, "the marquee leaves the frame below the top: {:?}", l.fr);
            let g = f.geos_of(plan, w, h)[0].expect("a wing");
            assert_eq!(g.seamless, seamless);
            let (y0, gh) = if seamless { (l.fr[1], l.fr[3]) } else { (0.0, h as f32) };
            assert_eq!((g.y0, g.h), (y0, gh));
            // Its width follows the same height (the picture is 40 x 100).
            assert_eq!(g.ww, (40.0 * gh / 100.0).round());
            let d = f.draw(plan, w, h, true).unwrap();
            assert_eq!(d.params[58], if seamless { 3.0 } else { 0.0 }, "the shader's seamless bits");
        }
    }

    #[test]
    fn wings_sit_beside_the_frame_and_a_marquee_above_it_without_touching_the_picture() {
        let f = wide_frame("wide = wings\nwing = both Wing.png\nmarquee = Sign.png\n");
        let plan = f.plan(Wide::AsMade, 21.0 / 9.0, Mode::Art).unwrap();
        assert_eq!(plan.fill, Fill::Wings);
        let (w, h) = (2560u32, 1080u32);
        let top = f.top(plan, w, h);
        assert!(top > 0.0 && top <= h as f32 * 0.12, "{top}");
        let l = f.layout(plan, w, h);
        let pic = f.picture(plan, w, h).map(|v| v as f32);
        // The frame and its picture are below the marquee's band.
        assert!(l.fr[1] >= top - 0.5 && pic[1] >= top);
        let d = f.draw(plan, w, h, true).unwrap();
        let p = &d.params;
        // Both wings are drawn, in the room beside the frame, and the marquee is a sign
        // in the band above it, inside the window and over no part of the picture.
        assert_eq!(p[2], 3.0, "wings on both sides");
        assert!(p[53] > 0.0 && p[53] <= l.fr[0].round() + 1.0 && p[54] > 0.0, "{:?}", &p[52..56]);
        assert!(p[3] as u32 & 2 != 0, "a marquee");
        let sign = &p[60..64];
        assert!(
            sign[0] >= 0.0 && sign[0] + sign[2] <= w as f32 && sign[1] == 0.0 && sign[3] == top.round(),
            "{sign:?}"
        );
        assert!(sign[3] <= pic[1]);
        assert_eq!(&p[4..8], &pic, "the picture is the picture's");
        // Without wings loaded the fill falls back.
        let g = wide_frame("wide = wings\n");
        assert_eq!(g.fill(Mode::Art), Fill::Dark);
        assert_eq!(g.fill(Mode::Both), Fill::Spill);
        assert_eq!(g.top(g.plan(Wide::AsMade, 21.0 / 9.0, Mode::Art).unwrap(), w, h), 0.0);
    }

    #[test]
    fn extreme_wing_shapes_are_refused_and_narrow_space_draws_only_what_it_shows() {
        let d = dir("wings");
        let wide = png::encode_rgba(2048, 1, &vec![255u8; 2048 * 4]);
        std::fs::write(d.join("sliver.png"), wide).unwrap();
        std::fs::write(d.join("ok.png"), png::encode_rgba(20, 100, &vec![200u8; 20 * 100 * 4])).unwrap();
        assert!(load_pic(Beside::Dir(&d), "sliver.png", WING_SHAPE).is_none());
        assert!(load_pic(Beside::Dir(&d), "sliver.png", MARQUEE_SHAPE).is_none(), "wider than 12:1 is no sign");
        std::fs::write(d.join("sign.png"), png::encode_rgba(600, 100, &vec![255u8; 600 * 100 * 4])).unwrap();
        assert!(load_pic(Beside::Dir(&d), "sign.png", MARQUEE_SHAPE).is_some());
        assert!(load_pic(Beside::Dir(&d), "ok.png", WING_SHAPE).is_some());
        assert!(load_pic(Beside::Dir(&d), "ok.png", MARQUEE_SHAPE).is_none());
        // Extras are read for whatever `wing` and `marquee` lines there are, `wide` or not.
        let (with, _) = Sidecar::parse("wide = wings\nwing = both ok.png\nmarquee = sign.png\n");
        let e = Extras::load(Beside::Dir(&d), &with);
        assert!(e.wings[0].is_some() && e.wings[1].is_some() && e.marquee.is_some());
        let (without, _) = Sidecar::parse("wide = dark\nwing = both ok.png\nmarquee = sign.png\n");
        let e = Extras::load(Beside::Dir(&d), &without);
        assert!(e.wings[0].is_some() && e.wings[1].is_some() && e.marquee.is_some());
        assert_eq!(without.wide, Some(Fill::Dark), "and `wide` still only sets the Auto default");
        let (none, _) = Sidecar::parse("wide = wings\n");
        let e = Extras::load(Beside::Dir(&d), &none);
        assert!(e.wings.iter().all(|w| w.is_none()) && e.marquee.is_none());
        let (bad, _) = Sidecar::parse("wide = wings\nwing = left sliver.png\n");
        assert!(Extras::load(Beside::Dir(&d), &bad).wings.iter().all(|w| w.is_none()));
        // A panel 8 times as tall as wide on a window with 30 pixels beside the frame draws those
        // 30 columns (its scaled width is far more), and only on the side that has one.
        let wing = Tex::from_rgba([10, 80], &vec![200; 10 * 80 * 4]);
        let ex = Extras { wings: [None, Some((wing, true, false))], marquee: None, images: None };
        let f = Frame::new("f.png".into(), art(1600, 1100, (200, 100, 1400, 1000)), Sidecar::default(), ex, None);
        // A plain frame 60 pixels narrower than the window: 30 pixels a side.
        let plan = Plan {
            fit: Fit::Procedural,
            aspect: 1.0624,
            fill: Fill::Wings,
            base: Fill::Dark,
            capped: true,
            fills: false,
        };
        let draw = f.draw(plan, 1200, 1080, true).unwrap();
        assert_eq!(draw.params[2], 2.0, "the right wing only");
        assert!((draw.params[8] - 30.0).abs() < 1.0, "{:?}", &draw.params[8..12]);
        assert_eq!((draw.params[53], draw.params[54]), (0.0, 30.0), "{:?}", &draw.params[52..56]);
        std::fs::remove_dir_all(&d).ok();
    }

    /// The layout is the same at a size whatever was drawn before it, and the
    /// sources are the same ones (uploaded once): a resize is right on its
    /// next frame.
    #[test]
    fn a_resize_is_right_on_the_next_frame_with_the_same_sources() {
        let f = glossy("");
        let sizes = [(640u32, 360u32), (800, 450), (641, 360), (1920, 1080), (640, 360)];
        let mut seen = Vec::new();
        for (w, h) in sizes {
            let d = f.draw(plan_of(&f, w, h), w, h, false).unwrap();
            let fresh = glossy("").draw(plan_of(&f, w, h), w, h, false).unwrap();
            assert_eq!(d.params[..], fresh.params[..], "{w}x{h}");
            seen.push(d);
        }
        assert!(seen.iter().all(|d| std::sync::Arc::ptr_eq(&d.sources, &seen[0].sources)));
        assert_eq!(seen[0].params[..], seen[4].params[..], "back to a size is the same layout");
        assert_ne!(seen[0].params[..], seen[1].params[..]);
        assert!(seen[0].gloss, "the gloss is laid out with the frame");
    }

    #[test]
    fn a_draw_carries_the_middle_check_the_fill_and_the_side_width() {
        let f = glossy("");
        let plan = plan_of(&f, 640, 360);
        let d = f.draw(plan, 640, 360, false).unwrap();
        assert!(!d.middle, "a frame has a hole for the picture");
        let fill = f.fill_in(plan, 640, 360);
        assert_eq!(d.side, if matches!(fill, Fill::Dark | Fill::Wings) { f.side_space(plan, 640, 360) } else { 0.0 });
        // Art over the window's middle makes the whole window drawn; art only at its edge does not.
        let mut deep = art(1600, 900, (200, 100, 1400, 800));
        let mut shallow = art(1600, 900, (200, 100, 1400, 800));
        deep.rgba[(450 * 1600 + 800) * 4 + 3] = 255;
        shallow.rgba[(102 * 1600 + 202) * 4 + 3] = 255;
        for (a, middle) in [(deep, true), (shallow, false)] {
            let f = Frame::new("a.png".into(), a, Sidecar::default(), Extras::default(), None);
            let plan = plan_of(&f, 640, 360);
            assert_eq!(f.draw(plan, 640, 360, false).unwrap().middle, middle);
        }
        let plain = f.plan(Wide::Frame, 21.0 / 9.0, Mode::Art).unwrap();
        assert_eq!(plain.fit, Fit::Procedural);
        assert!(!f.draw(plain, 640, 360, true).unwrap().middle, "a plain frame has no art over the picture");
    }

    /// Windows too small for a frame get none, and nothing the layout can be
    /// given (a tiny window, a hostile `keep`, a window that is not a number)
    /// makes it panic or hand the shader a value that is not finite.
    #[test]
    fn a_tiny_window_draws_nothing_and_nothing_hostile_reaches_the_shader() {
        let a = art(1600, 900, (200, 100, 1400, 800));
        let f = Frame::new("a.png".into(), a, Sidecar::default(), Extras::default(), None);
        for wide in [Wide::AsMade, Wide::Frame] {
            let plan = f.plan(wide, 21.0 / 9.0, Mode::Art).unwrap();
            for (w, h) in [(0u32, 0u32), (1, 1), (10, 10), (15, 400), (400, 15), (31, 31), (32, 32), (33, 40), (40, 33)]
            {
                for backdrop_too in [false, true] {
                    let d = f.draw(plan, w, h, backdrop_too);
                    assert_eq!(d.is_none(), w < MIN_SIDE || h < MIN_SIDE, "{w}x{h}");
                    assert!(d.is_none_or(|d| d.params.iter().all(|v| v.is_finite())), "{w}x{h}");
                }
            }
        }
        // A hostile sidecar: spans past the art, in a huge number, overlapping, backwards-ish.
        let (side, _) = Sidecar::parse(
            "keep = top 0-1e30, 5-6, 5-1e30\nkeep = bottom 1e9-1e30, 0-0.5, 10-20, 15-1600, 3-4, 100-110, 120-130, 140-150, 160-170, 180-190, 200-210, 220-230, 240-250, 260-270, 280-290, 300-310, 320-330, 340-350\n",
        );
        let a = art(1600, 900, (200, 100, 1400, 800));
        let f = Frame::new("a.png".into(), a, side, Extras::default(), None);
        for (w, h) in [(640u32, 360u32), (2560, 1080), (3840, 1080), (100, 3000)] {
            let plan = f.plan(Wide::AsMade, w as f32 / h as f32, Mode::Both).unwrap();
            let d = f.draw(plan, w, h, false);
            assert!(d.is_none_or(|d| d.params.iter().all(|v| v.is_finite() && v.abs() < 1e8)), "{w}x{h}");
        }
        // A window that is not a number (a sidecar's `window` cannot say it, but nothing may assume).
        let mut a = art(1600, 900, (200, 100, 1400, 800));
        a.win.x0 = f32::NAN;
        let f = Frame::new("n.png".into(), a, Sidecar::default(), Extras::default(), None);
        let plan = Plan {
            fit: Fit::Made,
            aspect: 16.0 / 9.0,
            fill: Fill::Dark,
            base: Fill::Dark,
            capped: false,
            fills: false,
        };
        assert!(f.draw(plan, 1920, 1080, false).is_none());
    }

    // The lookup.

    fn dir(name: &str) -> PathBuf {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/test-bezels").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn put(d: &Path, name: &str, with_window: bool) {
        let px = if with_window { frame(200, 120, (30, 20, 170, 100)) } else { vec![255u8; 200 * 120 * 4] };
        std::fs::write(d.join(name), png::encode_rgba(200, 120, &px)).unwrap();
    }

    #[test]
    fn lookup_goes_set_parent_kind_board_default() {
        let game = &romset::scopes::GameKey::of(romset::games::find("daytona").unwrap());
        let stems = stems(game);
        assert_eq!(stems, ["daytona", "kind-driving", "board-model2-original", "board-model2", "default"]);

        let d = dir("order");
        // No file of the player's: the built-in frame for the kind.
        assert_eq!(lookup(&d, game, "").unwrap().name, "built-in: kind-driving");
        put(&d, "default.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "default.png");
        put(&d, "board-model2.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "board-model2.png");
        // The family's file serves a game on any revision; a revision's file only its own.
        let hotd = &romset::scopes::GameKey::of(romset::games::find("hotd").unwrap());
        assert_eq!(lookup(&d, hotd, "").unwrap().name, "board-model2.png");
        put(&d, "board-model2c.png", true);
        assert_eq!(lookup(&d, hotd, "").unwrap().name, "board-model2c.png");
        assert_eq!(lookup(&d, game, "").unwrap().name, "board-model2.png");
        put(&d, "board-model2-original.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "board-model2-original.png");
        put(&d, "kind-driving.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "kind-driving.png");
        // A fighting game does not take the driving frame, but takes the default.
        let vf = &romset::scopes::GameKey::of(romset::games::find("fvipers").unwrap());
        assert_ne!(lookup(&d, vf, "").unwrap().name, "kind-driving.png");
        put(&d, "daytona.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "daytona.png");
        // The player's pick wins; a pick that is not there falls back to the lookup.
        assert_eq!(lookup(&d, game, "default.png").unwrap().name, "default.png");
        for bad in ["../default.png", "/etc/passwd", "C:x.png", "a/b.png", "..", ".", "a\\b.png"] {
            assert!(!plain_name(bad), "{bad}");
            assert_eq!(lookup(&d, game, bad).unwrap().name, "daytona.png", "{bad}");
        }
        assert!(plain_name("kind-driving.png"));
        assert_eq!(lookup(&d, game, "missing.png").unwrap().name, "daytona.png");
        assert_eq!(listed(&d, game).first().map(String::as_str), Some("daytona.png"));
        std::fs::remove_dir_all(&d).ok();
    }

    /// A picked file that is also in the chain is tried once.
    #[test]
    fn a_picked_file_in_the_chain_is_tried_once() {
        let game = &romset::scopes::GameKey::of(romset::games::find("daytona").unwrap());
        let d = dir("pick-once");
        put(&d, "default.png", true);
        std::fs::write(d.join("daytona.png"), b"not an image").unwrap();
        let order = try_order(&d, game, "daytona.png");
        assert_eq!(order, [d.join("daytona.png"), d.join("default.png")]);
        assert_eq!(lookup(&d, game, "daytona.png").unwrap().name, "default.png");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_name_tries_its_other_extensions_before_the_next_name() {
        let game = &romset::scopes::GameKey::of(romset::games::find("daytona").unwrap());
        let d = dir("extensions");
        put(&d, "default.png", true);
        // daytona.png is not an image; daytona.webp is the same frame as a PNG's bytes
        // under another name is not decodable either, so use a real second file: a PNG
        // saved with the .webp extension is read by what it starts with.
        std::fs::write(d.join("daytona.png"), b"not an image").unwrap();
        let px = frame(200, 120, (30, 20, 170, 100));
        std::fs::write(d.join("daytona.webp"), png::encode_rgba(200, 120, &px)).unwrap();
        assert_eq!(lookup(&d, game, "").unwrap().name, "daytona.webp");
        std::fs::remove_file(d.join("daytona.webp")).unwrap();
        assert_eq!(lookup(&d, game, "").unwrap().name, "default.png");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_clone_takes_its_parents_frame_and_jpegs_are_skipped() {
        let v = romset::variants::all().first().expect("a variant");
        let clone = &romset::scopes::GameKey::of(romset::variants::resolve(v).expect("resolves"));
        let d = dir("parent");
        put(&d, &format!("{}.png", v.parent), true);
        assert_eq!(lookup(&d, clone, "").unwrap().name, format!("{}.png", v.parent));
        // A JPEG named for the set has no alpha: skipped (and not listed), the next one used.
        let d = dir("jpeg");
        let game = &romset::scopes::GameKey::of(romset::games::find("srallyc").unwrap());
        let jpg = [0xFFu8, 0xD8, 0xFF, 0xE0, 0, 0];
        std::fs::write(d.join("srallyc.jpg"), jpg).unwrap();
        put(&d, "kind-driving.png", true);
        assert_eq!(lookup(&d, game, "").unwrap().name, "kind-driving.png");
        assert_eq!(
            listed(&d, game),
            [
                "kind-driving.png",
                "built-in: kind-driving",
                "built-in: candy",
                "built-in: remodel",
                "built-in: summit",
                "built-in: sunburst",
                "built-in: thunder",
                "built-in: zap"
            ]
        );
        // Without another frame of the player's the JPEG gives none, with a reason (the built-in one serves).
        std::fs::remove_file(d.join("kind-driving.png")).unwrap();
        assert_eq!(lookup(&d, game, "").unwrap().name, "built-in: kind-driving");
        let e = load_art(&d.join("srallyc.jpg"));
        assert!(e.err().is_some_and(|m| m.contains("no transparency")));
        // A PNG with no see-through window is skipped too.
        put(&d, "default.png", false);
        assert_eq!(lookup(&d, game, "").unwrap().name, "built-in: kind-driving");
        // Only this test's folders: the lookup test runs alongside in the same parent.
        for name in ["parent", "jpeg"] {
            std::fs::remove_dir_all(d.parent().unwrap().join(name)).ok();
        }
    }

    /// The built-in frames: one per set or kind, behind the player's files, listed after
    /// them, picked by name, and every one loads with a window and a sidecar that reads.
    #[test]
    fn built_in_frames_come_after_the_players_files_and_are_listed_and_picked() {
        let key = |id| romset::scopes::GameKey::of(romset::games::find(id).unwrap());
        let names: Vec<_> = FRAMES.iter().map(|f| f.0).collect();
        assert_eq!(
            names,
            [
                "candy",
                "kind-driving",
                "kind-gun",
                "rchase2",
                "remodel",
                "summit",
                "sunburst",
                "thunder",
                "topskatr",
                "vf2",
                "zap"
            ]
        );
        let d = dir("built-in");
        // The set's own beats its kind's.
        for (id, want) in [
            ("topskatr", "topskatr"),
            ("rchase2", "rchase2"),
            ("vf2", "vf2"),
            ("daytona", "kind-driving"),
            ("srallyc", "kind-driving"),
            ("vcop", "kind-gun"),
            ("hotd", "kind-gun"),
        ] {
            let f = lookup(&d, &key(id), "").unwrap_or_else(|| panic!("{id}: a built-in frame"));
            assert_eq!(f.name, format!("built-in: {want}"), "{id}");
            assert_eq!(listed(&d, &key(id)).first().map(String::as_str), Some(f.name.as_str()), "{id}");
        }
        // One with neither has the default; one with its own border none.
        for id in ["fvipers", "skytargt", "waverunr", "vstriker"] {
            assert_eq!(lookup(&d, &key(id), "").unwrap().name, "built-in: remodel", "{id}");
        }
        assert!(lookup(&d, &key("bel"), "").is_none());
        // Those that fit any game are listed last.
        let any = [
            "built-in: candy",
            "built-in: remodel",
            "built-in: summit",
            "built-in: sunburst",
            "built-in: thunder",
            "built-in: zap",
        ];
        assert_eq!(listed(&d, &key("fvipers")), any);
        assert_eq!(any_game().collect::<Vec<_>>(), any);
        assert!(any.iter().all(|f| pick_only(f)) && !pick_only("built-in: vf2") && !pick_only("candy.png"));
        for f in any {
            assert_eq!(lookup(&d, &key("fvipers"), f).unwrap().name, f);
        }
        // The player's files beat them, at any scope (the default file beats a set's built-in frame).
        put(&d, "default.png", true);
        assert_eq!(lookup(&d, &key("topskatr"), "").unwrap().name, "default.png");
        assert_eq!(
            listed(&d, &key("topskatr")),
            ["default.png", "built-in: topskatr", any[0], any[1], any[2], any[3], any[4], any[5]]
        );
        // A pick of a built-in frame wins over the player's files; one that is not there falls back.
        assert_eq!(lookup(&d, &key("topskatr"), "built-in: topskatr").unwrap().name, "built-in: topskatr");
        assert_eq!(lookup(&d, &key("topskatr"), "built-in: nothing").unwrap().name, "default.png");
        assert!(!plain_name("built-in: topskatr"), "never the name of a player's file");
        std::fs::remove_dir_all(&d).ok();
    }

    /// VF2's top folds take no odd pixel, so 16:9 comes out an art pixel short: not a limit.
    #[test]
    fn a_width_about_a_pixel_short_is_not_capped() {
        let f = load_built_in("vf2").unwrap();
        let plan = |pa| f.plan_sized(Wide::Follow, pa, false, (1920, 1080), Mode::Art, None).unwrap();
        assert!(!plan(16.0 / 9.0).capped, "{}", plan(16.0 / 9.0).aspect);
        assert!(plan(32.0 / 9.0).capped);
    }

    /// Every built-in frame passes `remodel bezel check` (no errors, none of its sidecar lines unread).
    #[test]
    fn every_built_in_frame_passes_the_check() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/bezels/frames");
        for (name, art, side) in FRAMES {
            let on_disk = std::fs::read(dir.join(format!("{name}.webp"))).unwrap();
            assert_eq!(&on_disk, art, "{name}: embedded art is the file");
            assert_eq!(std::fs::read_to_string(dir.join(format!("{name}.txt"))).unwrap(), *side);
            let r = bezel::check::check(&dir.join(format!("{name}.webp")), None);
            // (A frame for any game is told its name is never looked up: that is meant.)
            let said = usize::from(for_any_game(name));
            assert!(r.errors() == 0 && r.warnings() == said, "{name}:\n{}", r.render());
            // Every picture its sidecar names is built in too.
            let f = load_built_in(name).unwrap_or_else(|e| panic!("{name}: {e}"));
            let side = f.sidecar_for_test();
            let named = side.spec.images.iter().map(|i| &i.file).chain(side.wings.iter().flatten().map(|w| &w.file));
            for file in named.chain(&side.marquee) {
                let on_disk = std::fs::read(dir.join(file)).unwrap();
                assert_eq!(built_in_picture(file).unwrap(), on_disk, "{name}: {file}");
            }
            assert_eq!(f.has_wings(), side.wings.iter().any(|w| w.is_some()), "{name}");
        }
    }

    /// Every built-in frame, at each Frame fit and Screen shape, in windows taller than 16:9:
    /// what is drawn stands on the bottom edge, the whole picture is in the window, and no lamp
    /// is cut off by a side.
    #[test]
    fn built_in_frames_stand_on_the_bottom_of_tall_windows() {
        use bezel::layout::AspectRule;
        const SIZES: [(u32, u32); 6] =
            [(1512, 982), (1728, 1117), (1920, 1200), (1500, 1000), (1280, 960), (1000, 1400)];
        for (name, ..) in FRAMES {
            let f = load_built_in(name).unwrap();
            for (w, h) in SIZES {
                for wide in Wide::ALL {
                    for shape in [AspectRule::Fit, AspectRule::Four3, AspectRule::Wide169] {
                        let pa = shape.picture(w as f32 / h as f32, 4.0 / 3.0, 32.0 / 9.0);
                        let solve = shape == AspectRule::Fit;
                        let Some(plan) = f.plan_sized(wide, pa, solve, (w, h), Mode::Art, None) else { continue };
                        let at = format!("{name} {w}x{h} {wide:?} {shape:?}");
                        let l = f.layout(plan, w, h);
                        assert!((l.fr[1] + l.fr[3] - h as f32).abs() < 0.01, "{at}: {:?}", l.fr);
                        let [x, y, pw, ph] = f.picture(plan, w, h);
                        assert!(x + pw <= w && y + ph <= h, "{at}: {x},{y} {pw}x{ph}");
                        for (r, lamp) in f.lamp_rects(plan, w, h).into_iter().zip(&f.sidecar.spec.lamps) {
                            if r != PARKED && lamp.wing.is_none() {
                                assert!(r[0] >= 0.0 && r[0] + r[2] <= w as f32, "{at}: {} {r:?}", lamp.name);
                            }
                        }
                        assert!(f.draw(plan, w, h, true).is_some(), "{at}");
                    }
                }
            }
        }
    }

    /// The two frames with a `trim` fill a MacBook's window and a 16:10 one with no gap at all.
    #[test]
    fn the_trimmed_frames_fill_a_16_10_window() {
        for name in ["remodel", "kind-driving"] {
            let f = load_built_in(name).unwrap();
            for (w, h) in [(1512u32, 982u32), (1728, 1117), (1920, 1200), (1500, 1000)] {
                let plan = f.plan_sized(Wide::default(), 4.0 / 3.0, false, (w, h), Mode::Art, None).unwrap();
                let l = f.layout(plan, w, h);
                assert!(l.fr[1].abs() < 0.01 && (l.fr[3] - h as f32).abs() < 0.01, "{name} {w}x{h}: {:?}", l.fr);
                assert!(l.fr[0] < 0.0, "{name} {w}x{h}: the sides run off");
            }
        }
    }

    /// A marquee sits on a frame that stands on the bottom of a tall window, not at the
    /// window's top; in a 16:9 window it is at the top as before.
    #[test]
    fn a_marquee_sits_on_the_frame_in_a_tall_window() {
        let f = wide_frame("wide = wings\nwing = both Wing.png\nmarquee = Sign.png\n");
        for (w, h) in [(1000u32, 1000u32), (1000, 1400), (3840, 1080)] {
            let plan = f.plan(Wide::AsMade, 32.0 / 9.0, Mode::Both).unwrap();
            let (l, top) = (f.layout(plan, w, h), f.top(plan, w, h));
            assert!(top >= 1.0, "{w}x{h}: a held picture keeps its marquee");
            let d = f.draw(plan, w, h, true).unwrap();
            let [my, mh] = [d.params[61], d.params[63]];
            let want = if bezel::layout::is_tall(w as f32, h as f32) { l.fr[1].round() - mh } else { 0.0 };
            assert_eq!(my, want, "{w}x{h}");
            assert!(my >= 0.0 && my + mh <= l.fr[1].round().max(mh), "{w}x{h}");
        }
    }

    /// The lookup thread answers the latest request, and keeps answering.
    #[test]
    fn the_lookup_thread_answers_the_latest_request() {
        let game = &romset::scopes::GameKey::of(romset::games::find("daytona").unwrap());
        let mut l = Lookups::default();
        let _first = l.ask(game, "", None).unwrap();
        let last = l.ask(game, "", None).unwrap();
        let got = last.recv_timeout(std::time::Duration::from_secs(30)).map(|_| ());
        assert!(got.is_ok(), "the latest request is answered: {got:?}");
        let again = l.ask(game, "", None).unwrap();
        assert!(again.recv_timeout(std::time::Duration::from_secs(30)).is_ok());
    }
}
