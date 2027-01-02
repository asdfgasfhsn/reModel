//! Photo mode over a Model 3 set (docs/photo-mode.md, "Model 3"): the
//! Model 2 player's own (`crate::photo`: its `Mode`, the dock, the keys,
//! the pad and the mouse, `--photo`'s scripts, the files and their names)
//! over this board's picture. What is this board's, behind three calls:
//!
//! - the frame shown comes from the history of the pictures the lister
//!   took (`model3::photo::History`, kept while playing), which is also
//!   what the time scrub runs through ([`Session::photo_go`]);
//! - the free camera lists that scene again from another eye
//!   (`model3::draw::list_seen`, [`moved`]): every placing the game's
//!   camera made is placed again by the photo's, so its own culling and
//!   lighting work for the new view ([`Session::photo_list`]);
//! - the Model 3 renderer (`gpu::m3`) draws the list at the photo's size,
//!   and the Model 2 player's passes (`gpu::PhotoPasses`) lay depth of
//!   field, the look, the HUD and the finish over it as over a Model 2
//!   photo ([`Session::photo_paint`]); with motion blur, the pictures held
//!   before it ([`Session::photo_moments`]), listed from the same camera,
//!   are drawn too and averaged with it by the same passes.
//!
//! The board model waits while photo mode is open, as it does for the
//! menu; nothing of the machine is read or changed.

use super::{keep_sheets, shown, Session};
use crate::photo::{self as p2, Action, Caps, Mode, Res};
use model2::photo::Camera;
use model3::draw::{self, List, Moved};
use model3::photo::Recalled;
use model3::scene::Placing;
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

/// The history's bound in bytes, whatever the seconds: past it, the
/// oldest pictures go.
pub(super) const HISTORY_BYTES: usize = 256 << 20;
/// The most pixels a photo's picture is drawn with before the finish
/// brings it down to the photo's size (the board's lines times a whole
/// number, about twice the photo's lines where that fits).
const MOST_PIXELS: u64 = 32_000_000;
/// The edge smoothing (`gpu::m3::Styles::samples`) a photo's picture of
/// `size` pixels is drawn with, of the window's `samples`: none where it
/// is `supersampled` (drawn at twice the photo's lines or more: that
/// smooths better, as a Model 2 photo's multisampling goes where it is not
/// supersampled), and less, or none, where the window's would draw it
/// past `MOST_PIXELS` (edge smoothing draws it 2 or 3 times as large each
/// way).
fn photo_samples(samples: u32, size: (u32, u32), supersampled: bool) -> u32 {
    if samples <= 1 {
        return samples;
    }
    if supersampled {
        return 1;
    }
    let pixels = size.0 as u64 * size.1 as u64;
    let fits = |s: u32| {
        let f = u64::from(gpu::m3::Styles { samples: s, ..Default::default() }.factor());
        pixels * f * f <= MOST_PIXELS
    };
    [samples, 4].into_iter().filter(|s| *s <= samples).find(|s| fits(*s)).unwrap_or(1)
}

/// The most bytes motion blur's pictures held for a photo may take (their
/// scenes and texture sheets), as `MOST_PIXELS` bounds the picture drawn:
/// a high `blur=` (64 images at most, from a script) on a set of large
/// scenes would otherwise hold a gigabyte while photo mode is open.
const MOST_HELD_BYTES: usize = 512 << 20;

/// How many of motion blur's pictures a photo averages at most (the shown
/// one counted) where a scene is `scene` bytes unpacked: as many as
/// `MOST_HELD_BYTES` holds, each with texture sheets of its own (the most
/// it can have), and at least 2. Fewer than the shutter takes are spread
/// over the same frames, as the window's preview's are.
fn most_held(scene: usize) -> usize {
    let sheets = std::mem::size_of::<u16>() * model3::pci13::level_from(model3::pci13::LEVELS);
    (MOST_HELD_BYTES / (scene + sheets)).max(2)
}

/// The window's preview averages at most this many of motion blur's
/// pictures (spread over the same frames), as the Model 2 player's
/// preview does; the photo all of them.
const PREVIEW_IMAGES: usize = 8;

/// A photo's place in a window: its origin, its size, and the scale its
/// picture is drawn at there.
type Place = ((u32, u32), (u32, u32), u32);

/// Photo mode while it is open.
pub(super) struct Photo {
    m: Mode,
    /// The scene shown, from the history.
    scene: Recalled,
    /// The GPU has the sheets of a picture before the live one: the live
    /// ones go back on leaving.
    past_sheets: bool,
    keys: HashSet<KeyCode>,
    mouse: Option<(f64, f64)>,
    still: Option<Still>,
    /// The list for the camera as it is, its layers, and what it was made
    /// for.
    listed: Option<Listed>,
    /// Motion blur's pictures before the one shown, oldest first, and the
    /// frames they were taken for (the frame shown, the pictures', the
    /// most averaged); the shown picture's sheets, if one of theirs differ.
    moments: Option<((u64, u32, usize), Vec<Moment>)>,
    shown_sheets: Option<Arc<Vec<u16>>>,
    /// What the window's photo was last drawn from, where (origin and
    /// size in the window) and at what scale.
    drawn: Option<DrawKey>,
    shown_at: ((u32, u32), (u32, u32), u32),
    since: Instant,
}

/// The frame, the camera, the near plane and how much wider the list is.
type ListKey = (u64, [f32; 7], u32, usize);

/// A list for the camera as it is without the HUD's 3D parts, its 2D
/// layers, and what it was made for.
type Listed = (ListKey, List, [Vec<u8>; 2]);

/// The picture shown as the game's own camera has it, and the frame and
/// the width it was made for: its HUD's 3D parts are taken from it, so
/// that they stay where they are as the photo's camera moves.
struct Still {
    key: (u64, usize),
    list: List,
    layers: [Vec<u8>; 2],
    /// The set's HUD, when this picture has its 3D parts.
    hud: Option<model3::hud_edges::Hud3d>,
}

/// One of motion blur's pictures held before the one shown: its scene,
/// its sheets where they differ from the shown one's (shared by those
/// alike), and its list for the camera as it is.
struct Moment {
    scene: Recalled,
    sheets: Option<Arc<Vec<u16>>>,
    listed: Option<Listed>,
}

#[derive(Clone, PartialEq)]
struct DrawKey {
    list: ListKey,
    look: gpu::PhotoLook,
    opts: p2::Options,
    k: u32,
    origin: (u32, u32),
    out: (u32, u32),
    format: wgpu::TextureFormat,
}

/// The photo's camera as this board's lister takes it: the Model 2
/// camera (`model2::photo::Camera`, in the game camera's view space with
/// z ahead) turned into a placing from the game eye's axes (`-z` ahead)
/// to its own; None for the game's own view.
pub(super) fn moved(c: &Camera, near: f32) -> Option<Moved> {
    if c.is_identity() {
        return None;
    }
    // Columns of the camera's axes; their transpose takes a point into
    // the camera's view, and `s` turns z round between the two boards'.
    let a = c.axes();
    let s = [1.0f32, 1.0, -1.0];
    let r = std::array::from_fn(|i| std::array::from_fn(|j| a[i][j] * s[i] * s[j]));
    let t = std::array::from_fn(|i| -s[i] * (0..3).map(|k| a[i][k] * c.eye[k]).sum::<f32>());
    Some(Moved { eye: Placing { r, t, textures: [0; 2] }, zoom: c.zoom, near })
}

impl Photo {
    /// The near plane with the camera moved (0: the game's).
    fn near(&self) -> f32 {
        if self.m.camera.is_identity() {
            0.0
        } else {
            self.m.near * self.m.scale
        }
    }

    fn list_key(&self, more: usize) -> ListKey {
        self.list_key_of(self.scene.frame, more)
    }

    fn list_key_of(&self, frame: u64, more: usize) -> ListKey {
        let c = &self.m.camera;
        let cam = [c.eye[0], c.eye[1], c.eye[2], c.yaw, c.pitch, c.roll, c.zoom];
        (frame, cam, self.near().to_bits(), more)
    }
}

/// Of `frames` (oldest first, the last the one shown), at most `most`,
/// spread evenly over them, the first and the last kept.
fn spread(frames: &[u64], most: usize) -> Vec<u64> {
    let n = frames.len();
    if n <= most || most < 2 {
        return frames[n.saturating_sub(most.max(1))..].to_vec();
    }
    let mut out: Vec<u64> = (0..most).map(|j| frames[(j * (n - 1) + (most - 1) / 2) / (most - 1)]).collect();
    out.dedup();
    out
}

/// Have the GPU hold `want`'s sheets (None: `shown`'s), `sent` those it
/// holds.
fn send_sheets(
    renderer: &mut gpu::m3::Renderer,
    sent: &mut Option<*const Vec<u16>>,
    want: Option<&Arc<Vec<u16>>>,
    shown: Option<&Arc<Vec<u16>>>,
) {
    let want_ptr = want.map(Arc::as_ptr);
    if *sent != want_ptr {
        if let Some(s) = want.or(shown) {
            renderer.send_sheets(s);
        }
        *sent = want_ptr;
    }
}

/// `scene` listed from the photo's camera (`moved`) without the 3D parts
/// of `hud`, with its 2D `layers`.
fn list_of(
    kept: &mut draw::Kept,
    scene: &Recalled,
    (rom, layout): (Option<&[u32]>, model3::scene::Layout),
    moved: Option<&Moved>,
    hud: Option<&model3::hud_edges::Hud3d>,
    layers: [Vec<u8>; 2],
    key: ListKey,
) -> Listed {
    let mut list = draw::list_seen(kept, &scene.device, rom, layout, None, key.3, moved);
    if let Some(h) = hud {
        model3::hud_edges::take_out(&mut list, h);
    }
    (key, list, layers)
}

impl Session {
    /// F8, Select+Y, the menu's Photo mode: open photo mode on the frame
    /// shown, or say why not.
    pub(super) fn photo_open(&mut self) {
        if self.photo.is_some() {
            return;
        }
        if self.menu.open {
            self.set_menu(false);
        }
        if let Err(e) = self.enter_photo() {
            self.menu.error(format!("Photo mode: {e}"));
        }
    }

    /// Nothing of photo mode's is dragged any more.
    pub(super) fn photo_drag_ends(&mut self) {
        if let Some(p) = &mut self.photo {
            p.m.drag = None;
        }
    }

    /// Photo mode, if it opened, came from the menu, worked by a `pad` or
    /// not.
    pub(super) fn photo_from_menu(&mut self, pad: bool) {
        if let Some(p) = &mut self.photo {
            (p.m.pad_used, p.m.from_menu) = (pad, true);
        }
    }

    /// Nothing held: the game is given nothing while photo mode is open,
    /// and the pad's buttons held now stay away from it until let go (as
    /// the menu does).
    pub(super) fn let_go(&mut self) {
        for (k, c) in self.controls.iter().enumerate() {
            if !c.name.starts_with("gear") {
                self.by_key[k] = 0.0;
            }
            self.by_pad[k] = 0.0;
            self.by_analog[k] = Default::default();
        }
        self.forget_taps();
        self.hold();
        self.navs.clear();
        self.pad_nav = Default::default();
        self.each_gate(|g| g.menu_changed());
    }

    /// Open photo mode on the frame shown: the board model waits, the
    /// scene comes from the history.
    fn enter_photo(&mut self) -> Result<(), String> {
        // Not in link play or a network game, as Model 2's (`photo::refused`).
        if let Some(why) = crate::photo::refused(!self.views.is_empty(), self.net) {
            return Err(why.into());
        }
        let history = self.shared.history.clone().ok_or("no history to take the scene from (--photo-history 0)")?;
        let live = self.frame.as_ref().map(|f| f.frame).ok_or("no picture yet")?;
        self.shared.paused.store(true, Ordering::Relaxed);
        let opened = (|| {
            history.settle();
            let (scene, sheets, changed) = history.recall(live)?;
            let g = self.gpu.as_mut().ok_or("no window")?;
            if changed {
                g.renderer.send_sheets(&sheets);
            }
            Ok::<_, String>((scene, changed))
        })();
        let (scene, past_sheets) = match opened {
            Ok(o) => o,
            Err(e) => {
                if !self.menu.open {
                    self.shared.paused.store(false, Ordering::Relaxed);
                }
                return Err(e);
            }
        };
        self.let_go();
        let opts = p2::Options {
            hud: false,
            hide_base: false,
            shading: None,
            bloom: 0,
            depth: false,
            blur: 1,
            shutter: 0.5,
            res: Res::H(2160),
        };
        let mut m = Mode::new(opts);
        m.caps = Caps { blur: true, held: true, picture: false };
        m.fps = super::FPS;
        m.free = true;
        // Live is the picture held for the frame shown (the one before it,
        // if the history passed that one by).
        m.live = scene.frame;
        m.frame = scene.frame;
        m.range = history.range().map(|(a, _)| (a.min(m.live), m.live));
        let scale = model3::photo::scale(&scene.device, self.scene_layout);
        m.scale = if scale > 0.0 { scale } else { 1.0 };
        m.look.focus = m.scale;
        self.photo = Some(Photo {
            m,
            scene,
            past_sheets,
            keys: HashSet::new(),
            mouse: None,
            still: None,
            listed: None,
            moments: None,
            shown_sheets: None,
            drawn: None,
            shown_at: ((0, 0), (1, 1), 1),
            since: Instant::now(),
        });
        if let Err(e) = self.autofocus() {
            // The first photo draw builds the photo pipelines: a GPU that
            // cannot is a message, not the end of the player.
            eprintln!("photo         failed to open: {e}");
            self.leave_photo();
            return Err(format!("failed: {e}"));
        }
        if let Some(g) = &self.gpu {
            g.window.request_redraw();
        }
        Ok(())
    }

    /// Close photo mode: the game goes on where it was.
    pub(super) fn leave_photo(&mut self) {
        let Some(mut p) = self.photo.take() else { return };
        for line in p2::reap(&mut p.m.saving, true) {
            println!("photo         {line}");
        }
        if let Some(g) = &mut self.gpu {
            // The live picture's sheets back, and the picture drawn again
            // (the renderer's held the photo's).
            if p.past_sheets && !self.sheets.is_empty() {
                g.renderer.send_sheets(&self.sheets);
            }
            g.drawn = None;
            if let Some(passes) = &mut g.passes {
                passes.release();
            }
            g.window.request_redraw();
        }
        // Not the board model's time (the end's report).
        self.menu_time += p.since.elapsed();
        self.let_go();
        // (Unless a lost controller's box goes up now, as over a Model 2 game.)
        self.resume_board();
    }

    /// Show the picture held for `target` (of the scrub's range): the
    /// nearest held, the way the scrub moved.
    fn photo_go(&mut self, target: u64) -> Result<(), String> {
        let Some(history) = self.shared.history.clone() else { return Ok(()) };
        let Some(p) = &mut self.photo else { return Ok(()) };
        let target = target.min(p.m.live);
        let frames = history.frames();
        let later = (target > p.m.frame).then(|| frames.iter().copied().find(|f| *f >= target && *f <= p.m.live));
        let pick = later
            .flatten()
            .or_else(|| frames.iter().copied().rev().find(|f| *f <= target))
            .ok_or("no picture held that far back")?;
        let (scene, sheets, changed) = history.recall(pick)?;
        if let Some(g) = &mut self.gpu {
            if changed || p.past_sheets {
                g.renderer.send_sheets(&sheets);
            }
        }
        p.past_sheets = changed;
        p.m.frame = scene.frame;
        p.scene = scene;
        Ok(())
    }

    /// The list for the camera as it is (made again when the frame, the
    /// camera or the picture's width changed).
    fn photo_list(&mut self) {
        let more = self.shared.more.load(Ordering::Relaxed);
        let Some(p) = &mut self.photo else { return };
        let key = p.list_key(more);
        if p.listed.as_ref().is_some_and(|l| l.0 == key) {
            return;
        }
        let moved = moved(&p.m.camera, p.near());
        let rom = self.models.as_deref().map(Vec::as_slice);
        let (kept, layout) = (&mut self.photo_kept, self.scene_layout);
        if p.still.as_ref().is_none_or(|s| s.key != (p.scene.frame, more)) {
            let mut list = draw::list_seen(kept, &p.scene.device, rom, layout, None, more, None);
            let has = |h: &model3::hud_edges::Hud3d| model3::hud_edges::has_hud(&list, h);
            let parts = model3::hud_edges::hud_3d(&self.args.names[0]).filter(has);
            // The HUD at the edges as the game's picture had it (a picture
            // alone: no race held on from those before, `hud_edges::Race`).
            let wide = self.shared.wide_hud.filter(|_| self.shared.hud_edges.load(Ordering::Relaxed));
            let race = &mut model3::hud_edges::Race::default();
            let (layers, _) = model3::hud_edges::place(&p.scene.tiles, &mut list, wide.as_ref(), race);
            p.still = Some(Still { key: (p.scene.frame, more), list, layers, hud: parts });
        }
        let Some(still) = &p.still else { return };
        let layers = still.layers.clone();
        p.listed = Some(list_of(kept, &p.scene, (rom, layout), moved.as_ref(), still.hud.as_ref(), layers, key));
    }

    /// Motion blur's pictures before the one shown (`Caps::held`): the
    /// held ones of the frames its shutter takes, at most `most` with the
    /// shown one (and as many as `MOST_HELD_BYTES` holds: `most_held`),
    /// spread over those frames; recalled from the history when the frame
    /// or the settings change, and listed for the camera as it is. None
    /// with motion blur off.
    fn photo_moments(&mut self, most: usize) -> Result<(), String> {
        let Some(p) = &mut self.photo else { return Ok(()) };
        let count = p2::held_pictures(p.m.opts.blur, p.m.opts.shutter);
        if count <= 1 {
            p.moments = None;
            p.shown_sheets = None;
            return Ok(());
        }
        let history = self.shared.history.clone().ok_or("no history")?;
        let most = most.min(most_held(history.stats().raw));
        let key = (p.scene.frame, count, most);
        if p.moments.as_ref().is_none_or(|m| m.0 != key) {
            let frames: Vec<u64> = history.frames().into_iter().filter(|f| *f <= p.scene.frame).collect();
            let taken = &frames[frames.len().saturating_sub(count as usize)..];
            let mut wanted = spread(taken, most);
            wanted.retain(|f| *f != p.scene.frame);
            // Those already recalled for this frame are kept (their sheets
            // are told from this frame's).
            let mut old = match p.moments.take() {
                Some((k, m)) if k.0 == key.0 => m,
                _ => {
                    p.shown_sheets = None;
                    Vec::new()
                }
            };
            let (mut moments, mut shown) = (Vec::new(), None::<Vec<u16>>);
            for f in wanted {
                if let Some(i) = old.iter().position(|m| m.scene.frame == f) {
                    moments.push(old.swap_remove(i));
                    continue;
                }
                let (scene, sheets, _) = history.recall(f)?;
                if shown.is_none() {
                    shown = Some(history.recall(p.scene.frame)?.1);
                }
                let own = (Some(&sheets) != shown.as_ref()).then_some(sheets);
                moments.push(Moment { scene, sheets: own.map(Arc::new), listed: None });
            }
            // Pictures with the same sheets share them.
            for i in 1..moments.len() {
                let (a, b) = moments.split_at_mut(i);
                if let (Some(x), Some(y)) = (&a[i - 1].sheets, &b[0].sheets) {
                    if Arc::ptr_eq(x, y) || **x == **y {
                        b[0].sheets = Some(x.clone());
                    }
                }
            }
            moments.sort_by_key(|m| m.scene.frame);
            let differ = moments.iter().any(|m| m.sheets.is_some());
            p.shown_sheets = match (differ, shown, p.shown_sheets.take()) {
                (false, ..) => None,
                (true, Some(s), _) => Some(Arc::new(s)),
                (true, None, Some(kept)) => Some(kept),
                (true, None, None) => Some(Arc::new(history.recall(p.scene.frame)?.1)),
            };
            p.moments = Some((key, moments));
        }
        let more = self.shared.more.load(Ordering::Relaxed);
        let moved = moved(&p.m.camera, p.near());
        let rom = self.models.as_deref().map(Vec::as_slice);
        let (kept, layout) = (&mut self.photo_kept, self.scene_layout);
        let hud = p.still.as_ref().and_then(|s| s.hud);
        let keys: Vec<ListKey> =
            p.moments.iter().flat_map(|m| &m.1).map(|m| p.list_key_of(m.scene.frame, more)).collect();
        for (m, key) in p.moments.iter_mut().flat_map(|m| &mut m.1).zip(keys) {
            if m.listed.as_ref().is_none_or(|l| l.0 != key) {
                let layers = m.scene.tiles.layers_widened(more);
                m.listed = Some(list_of(kept, &m.scene, (rom, layout), moved.as_ref(), hud.as_ref(), layers, key));
            }
        }
        Ok(())
    }

    /// Draw the photo as set, its picture `k` times the board's pixels,
    /// into `target` (`format`) at `origin`, `out` pixels; with motion
    /// blur, `most` pictures averaged at most.
    fn photo_paint(
        &mut self,
        k: u32,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        origin: (u32, u32),
        out: (u32, u32),
        most: usize,
    ) {
        // The window's picture styles come back however the draw ends, a
        // panic included (as the Model 2 renderer's photo state): the game
        // draws on after a caught panic.
        gpu::restoring(
            self,
            |s| s.gpu.as_ref().map(|g| g.renderer.styles().clone()),
            |s, window| {
                if let (Some(g), Some(window)) = (&mut s.gpu, window) {
                    let now = g.renderer.styles();
                    if (now.samples, now.bloom_levels) != (window.samples, window.bloom_levels) {
                        g.renderer.set_styles(window);
                    }
                }
            },
            |s| s.photo_draw(k, target, format, origin, out, most),
        )
    }

    fn photo_draw(
        &mut self,
        k: u32,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        origin: (u32, u32),
        out: (u32, u32),
        most: usize,
    ) {
        self.photo_list();
        if let Err(e) = self.photo_moments(most) {
            self.menu.warn(format!("Motion blur: {e}"));
        }
        let (Some(g), Some(p)) = (&mut self.gpu, &mut self.photo) else { return };
        let Some((_, list, layers)) = &p.listed else { return };
        // The scale the window draws the board's picture at (`paint_picture`).
        let window_k = super::scale_of(self.values.render).unwrap_or_else(|| {
            let (_, _, _, ph) = super::shown(g.config.width, g.config.height, list.width, list.more);
            (ph.ceil() as u32).div_ceil(list.height.max(1) as u32).clamp(1, 4)
        });
        if g.passes.is_none() {
            g.passes = Some(gpu::PhotoPasses::new(&g.device, &g.queue));
        }
        let super::Gpu { renderer, passes, device, queue, drawn, .. } = g;
        let passes = passes.as_mut().unwrap();
        // The renderer's picture is the photo's now: the window's is drawn
        // again after.
        *drawn = None;
        let (look, opts) = (p.m.look(), p.m.opts);
        let (w, h) = (list.width as u32 * k, list.height as u32 * k);
        // The window's picture styles (`gpu::m3::Styles`), with the edge
        // smoothing a photo of this size has (`photo_samples`).
        let window = renderer.styles().clone();
        let samples = photo_samples(window.samples, (w, h), h >= 2 * out.1);
        // The glow as far over the photo as over the window: a level more
        // each time it is drawn twice as large as the window's picture.
        let bloom_levels = (k / window_k.max(1)).max(1).ilog2();
        if (samples, bloom_levels) != (window.samples, window.bloom_levels) {
            renderer.set_styles(gpu::m3::Styles { samples, bloom_levels, ..window.clone() });
        }
        let nothing = [vec![0u8; layers[0].len()], vec![0u8; layers[1].len()]];
        // The 2D layer behind (else the views' backdrops alone), and the
        // one in front, which is the HUD: laid sharp over the photo where
        // the picture with it differs from the one without.
        let behind: &[u8] = if opts.hide_base { &nothing[0] } else { &layers[0] };
        let hud = opts.hud.then(|| {
            // (Its 3D parts from the game's own camera.)
            let mut whole = None;
            if let Some((s, h)) = p.still.as_ref().and_then(|s| Some((s, s.hud.as_ref()?))) {
                model3::hud_edges::put_over(whole.insert(list.clone()), &s.list, h);
            }
            let with = renderer.draw(whole.as_ref().unwrap_or(list), Some((behind, &layers[1])), k).clone();
            let kept = passes.texture("photo hud", w, h, gpu::m3::FORMAT);
            let mut enc = device.create_command_encoder(&Default::default());
            enc.copy_texture_to_texture(with.as_image_copy(), kept.as_image_copy(), with.size());
            queue.submit([enc.finish()]);
            kept.create_view(&Default::default())
        });
        // Motion blur: the pictures before this one, each with its own
        // sheets and 2D layer behind, averaged with this one (the depth,
        // the focus and the HUD are this one's).
        let moments: Vec<_> = p
            .moments
            .iter()
            .flat_map(|m| &m.1)
            .filter_map(|m| Some((m.sheets.as_ref(), m.listed.as_ref()?)))
            .filter(|(_, (_, l, _))| (l.width, l.height) == (list.width, list.height))
            .collect();
        let n = moments.len() + 1;
        let sum = (n > 1).then(|| passes.sum(w, h, true).create_view(&Default::default()));
        // The sheets on the GPU (None: the shown picture's).
        let mut sent = None;
        let shown = p.shown_sheets.as_ref();
        for (i, (sheets, (_, mlist, mlayers))) in moments.into_iter().enumerate() {
            send_sheets(renderer, &mut sent, sheets, shown);
            let back: &[u8] = if opts.hide_base { &nothing[0] } else { &mlayers[0] };
            let front = vec![0u8; mlayers[1].len()];
            let image = renderer.draw(mlist, Some((back, &front)), k).create_view(&Default::default());
            passes.accumulate(&image, sum.as_ref().unwrap(), 1.0 / n as f32, i == 0, true);
        }
        send_sheets(renderer, &mut sent, None, shown);
        let picture = renderer.draw(list, Some((behind, &nothing[1])), k).create_view(&Default::default());
        if let Some(sum) = &sum {
            passes.accumulate(&picture, sum, 1.0 / n as f32, false, true);
        }
        let iz = passes.depth(&gpu::m3::depth_triangles(list, k), w, h);
        let hud = hud.as_ref().map(|v| (v, &picture));
        passes.post(sum.as_ref().unwrap_or(&picture), iz, hud, &look, (w, h), true, target, format, origin, out);
    }

    /// Where the photo is in a window `w` by `h`: its origin and size, and
    /// the scale its picture is drawn at there.
    fn photo_place(&mut self, w: u32, h: u32) -> Option<Place> {
        self.photo_list();
        let (_, list, _) = self.photo.as_ref()?.listed.as_ref()?;
        let (left, top, pw, ph) = shown(w, h, list.width, list.more);
        let out = ((pw.round() as u32).max(1), (ph.round() as u32).max(1));
        let k = out.1.div_ceil(list.height.max(1) as u32).clamp(1, 4);
        Some(((left.round().max(0.0) as u32, top.round().max(0.0) as u32), out, k))
    }

    /// The photo and the dock over it into `target`, a window `w` by `h`
    /// of `format`.
    fn photo_window(&mut self, target: &wgpu::TextureView, (w, h): (u32, u32), format: wgpu::TextureFormat) {
        self.photo_update();
        let Some((origin, out, k)) = self.photo_place(w, h) else { return };
        let more = self.shared.more.load(Ordering::Relaxed);
        let Some(p) = &mut self.photo else { return };
        let key = DrawKey { list: p.list_key(more), look: p.m.look(), opts: p.m.opts, k, origin, out, format };
        let changed = p.drawn.as_ref() != Some(&key);
        p.drawn = Some(key);
        p.shown_at = (origin, out, k);
        let again = !changed
            && self
                .gpu
                .as_mut()
                .and_then(|g| g.passes.as_mut())
                .is_some_and(|ps| ps.again(target, format, origin, out));
        if !again {
            self.photo_paint(k, target, format, origin, out, PREVIEW_IMAGES);
        }
        // What `stay=` reports: redraws, and those that drew the photo again.
        if let Some(p) = &mut self.photo {
            p.m.redraws += 1;
            p.m.renders += u64::from(!again);
        }
        let (Some(g), Some(p)) = (&mut self.gpu, &mut self.photo) else { return };
        let ppp = g.window.scale_factor() as f32;
        let picture = egui::Rect::from_min_size(
            egui::pos2(origin.0 as f32, origin.1 as f32) / ppp,
            egui::vec2(out.0 as f32, out.1 as f32) / ppp,
        );
        let line = p2::status(&p.m, out);
        let (menu, m) = (&mut self.menu, &mut p.m);
        let (paint, actions, repaint) =
            crate::draw::lay_out(&g.egui_ctx, &mut g.egui_state, &g.window, false, [w, h], ppp, false, |ctx| {
                menu.photo_notices(ctx);
                m.ui(ctx, picture, &line)
            });
        crate::draw::paint_egui(&g.device, &g.queue, &mut g.egui, &paint, target);
        // Quiet redraws in a row: photo mode then waits for input.
        let busy = changed || !p.keys.is_empty() || m.drag.is_some() || repaint.is_zero() || !m.saving.is_empty();
        m.quiet = if busy { 0 } else { m.quiet + 1 };
        for a in actions {
            self.photo_action(a);
        }
    }

    /// A redraw in photo mode: the photo drawn into the window, the dock
    /// over it.
    pub(super) fn photo_redraw(&mut self, core: &mut crate::draw::Core) {
        let Some(g) = &mut self.gpu else { return };
        let target = match core.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            outcome => {
                // As the game's redraw: the next comes with the board
                // model's tick (`photo_tick`), not at once, which would spin.
                return crate::draw::recover_surface(core, &g.config, &outcome);
            }
        };
        let (size, format) = ((g.config.width, g.config.height), g.config.format);
        let view = target.texture.create_view(&Default::default());
        if self.photo_window_guarded(&view, size, format).is_err() {
            return;
        }
        if let Some(g) = &self.gpu {
            g.queue.present(target);
        }
        self.drawn += 1;
    }

    /// [`Self::photo_window`] with a panic in it (wgpu, egui-wgpu, the
    /// renderer) caught: in photo mode every draw is the photo's, so a
    /// fault there drops out of photo mode (the game goes on) instead of
    /// failing at every redraw, or taking the player down (as the Model 2
    /// player's `take_report`).
    fn photo_window_guarded(
        &mut self,
        target: &wgpu::TextureView,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> Result<(), String> {
        let run = std::panic::AssertUnwindSafe(|| self.photo_window(target, size, format));
        let Err(p) = std::panic::catch_unwind(run) else { return Ok(()) };
        let msg = gpu::panic_text(&*p);
        eprintln!("photo         draw failed: {msg}");
        // The renderer may hold a held picture's sheets: the live ones go
        // back with the picture.
        if let Some(p) = &mut self.photo {
            p.past_sheets = true;
        }
        self.leave_photo();
        self.menu.error(format!("Photo mode failed: {msg}"));
        Err(msg)
    }

    /// The window with photo mode as it shows (`--shot` with it open): its
    /// width, height and RGB pixels.
    fn photo_window_shot(&mut self) -> Result<(u32, u32, Vec<u8>), String> {
        let g = self.gpu.as_ref().ok_or("no window")?;
        let (w, h) = (g.config.width, g.config.height);
        let texture = super::menu::shot_texture(g, w, h);
        let view = texture.create_view(&Default::default());
        // egui places some things a pass late.
        for _ in 0..3 {
            let format = self.gpu.as_ref().ok_or("no window")?.config.format;
            if let Some(p) = &mut self.photo {
                p.drawn = None;
            }
            self.photo_window_guarded(&view, (w, h), format)?;
        }
        let g = self.gpu.as_ref().ok_or("no window")?;
        Ok((w, h, super::menu::rgb_of(g, &texture, w, h)))
    }

    /// One redraw's photo mode: the scrub runs to the frame asked for, a
    /// pick sets the focus, photos written are reported.
    fn photo_update(&mut self) {
        let Some(p) = &mut self.photo else { return };
        let saved = p2::reap(&mut p.m.saving, false);
        let wanted = p.m.wanted.take().filter(|t| *t != p.m.frame);
        let pick = p.m.pick.take();
        for line in saved {
            println!("photo         {line}");
            match p2::saved_notice(&line) {
                Some(text) => self.menu.notify(text),
                None => self.menu.warn(format!("Photo failed: {line}")),
            }
        }
        if let Some(target) = wanted {
            if let Err(e) = self.photo_go(target) {
                self.menu.warn(format!("Time scrub: {e}"));
            }
        }
        if let Some((x, y)) = pick {
            let Some(p) = &mut self.photo else { return };
            let ((ox, oy), (pw, ph), k) = p.shown_at;
            let iz = p.listed.as_ref().and_then(|(_, list, _)| {
                let (fx, fy) = ((x - ox as f64) / pw as f64, (y - oy as f64) / ph as f64);
                let inside = (0.0..1.0).contains(&fx) && (0.0..1.0).contains(&fy);
                let (w, h) = (list.width as f64 * k as f64, list.height as f64 * k as f64);
                let passes = self.gpu.as_ref()?.passes.as_ref()?;
                inside.then(|| passes.iz_at((fx * w) as u32, (fy * h) as u32)).flatten()
            });
            match iz.filter(|z| *z > 0.0) {
                Some(iz) => {
                    p.m.look.focus = 1.0 / iz;
                    p.m.dof = true;
                    let at = p.m.look.focus / p.m.scale.max(1e-6);
                    self.menu.notify(format!("Focus at {at:.2}"));
                }
                None => self.menu.warn("Nothing to focus on there"),
            }
        }
    }

    /// Focus on what is in the middle of the picture, a little below the
    /// centre (where third-person games put the player), as the Model 2
    /// player's photo mode does: a draw at the window's size, its depth
    /// read at a few points there, the nearest kept. That is also the
    /// scene's scale here, which the camera moves and orbits by (so it
    /// orbits what is in focus); with nothing there, the middle depth of
    /// what the picture shows, read on a grid of it. (The models' own
    /// distances, Model 2's scale, count scenery far out of sight as
    /// much as what is in view: `vf3a`'s came out at four times its
    /// fighters'.)
    fn autofocus(&mut self) -> Result<(), String> {
        let Some(device) = self.gpu.as_ref().map(|g| g.device.clone()) else { return Ok(()) };
        match gpu::catch(&device, || self.autofocus_draw()) {
            Ok(()) => Ok(()),
            Err(e) => {
                if let Some(ps) = self.gpu.as_mut().and_then(|g| g.passes.as_mut()) {
                    ps.release();
                }
                Err(p2::fault_text(&e))
            }
        }
    }

    fn autofocus_draw(&mut self) {
        let Some((w, h)) = self.gpu.as_ref().map(|g| (g.config.width, g.config.height)) else { return };
        let Some((_, out, k)) = self.photo_place(w, h) else { return };
        let Some(g) = &self.gpu else { return };
        let texture = g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("photo focus"),
            size: wgpu::Extent3d { width: out.0, height: out.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.photo_paint(k, &view, wgpu::TextureFormat::Rgba8Unorm, (0, 0), out, 1);
        let (Some(g), Some(p)) = (&self.gpu, &mut self.photo) else { return };
        let (Some(passes), Some((_, list, _))) = (&g.passes, &p.listed) else { return };
        let (pw, ph) = ((list.width as u32 * k) as f32, (list.height as u32 * k) as f32);
        let at = [(0.5, 0.55), (0.5, 0.65), (0.45, 0.6), (0.55, 0.6), (0.5, 0.5)];
        let nearest = at
            .iter()
            .filter_map(|&(x, y)| passes.iz_at((pw * x) as u32, (ph * y) as u32))
            .filter(|iz| *iz > 0.0)
            .fold(0.0f32, f32::max);
        if nearest > 0.0 {
            p.m.look.focus = 1.0 / nearest;
            p.m.scale = p.m.look.focus;
            p.drawn = None;
            return;
        }
        let mut far: Vec<f32> = (0..35)
            .filter_map(|n| {
                passes.iz_at((pw * (n % 7 * 2 + 1) as f32 / 14.0) as u32, (ph * (n / 7 * 2 + 1) as f32 / 10.0) as u32)
            })
            .filter(|iz| *iz > 0.0)
            .map(|iz| 1.0 / iz)
            .collect();
        far.sort_by(f32::total_cmp);
        if let Some(&middle) = far.get(far.len() / 2) {
            (p.m.scale, p.m.look.focus) = (middle, middle);
        }
        p.drawn = None;
    }

    /// Take the photo: drawn at its size, read back, written to a PNG on
    /// another thread (waited for with `wait`). Says what it did.
    fn photo_take(&mut self, name: Option<&str>, wait: bool) -> Result<String, String> {
        let g = self.gpu.as_ref().ok_or("no window")?;
        let (ww, wh) = (g.config.width, g.config.height);
        let limits = g.device.limits();
        let max_side = limits.max_texture_dimension_2d;
        let (_, window, _) = self.photo_place(ww, wh).ok_or("no picture")?;
        let p = self.photo.as_ref().ok_or("not in photo mode")?;
        let (_, list, _) = p.listed.as_ref().ok_or("no picture")?;
        let (lw, lh) = (list.width as u32, list.height.max(1) as u32);
        let (w, h) = p2::size(p.m.opts.res, window);
        if let Some(why) = p2::refusal(w, h, max_side, limits.max_buffer_size) {
            return Err(why);
        }
        let (set, frame) = (self.args.names[0].clone(), p.m.frame);
        // About twice the photo's lines, as fits; then once; then as fits.
        let fits =
            |k: u32| (lw * k) as u64 * (lh * k) as u64 <= MOST_PIXELS && lw * k <= max_side && lh * k <= max_side;
        let (once, twice) = (h.div_ceil(lh), (2 * h).div_ceil(lh));
        let mut steps: Vec<u32> = (once..=twice).rev().filter(|k| fits(*k)).take(1).collect();
        steps.extend((1..=once).rev().find(|k| fits(*k)).filter(|k| !steps.contains(k)));
        let t = Instant::now();
        let mut short = Vec::new();
        let mut done = None;
        for k in steps {
            let g = self.gpu.as_ref().ok_or("no window")?;
            let device = g.device.clone();
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("photo"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let drawn = gpu::catch(&device, || {
                self.photo_paint(k, &view, wgpu::TextureFormat::Rgba8Unorm, (0, 0), (w, h), usize::MAX);
            });
            let g = self.gpu.as_mut().ok_or("no window")?;
            let failed = match drawn {
                Ok(()) => {
                    // The photo's big textures are freed before the
                    // readback, which is caught like the draw.
                    let read = gpu::catch(&device, || {
                        if let Some(ps) = &mut g.passes {
                            ps.release();
                        }
                        g.renderer.release_target();
                        let enc = g.device.create_command_encoder(&Default::default());
                        gpu::try_read_back(&g.device, &g.queue, enc, &texture, w, h, 4)
                    });
                    match read {
                        Ok(Ok(rgba)) => {
                            done = Some((k, rgba));
                            break;
                        }
                        // The photo's size is the same at any step: a smaller
                        // draw would not help the readback.
                        Ok(Err(e)) => Some(format!("The photo could not be read back: {e}")),
                        Err(e) => Some(format!("The photo could not be read back: {}", p2::fault_text(&e))),
                    }
                }
                Err(gpu::GpuFault::OutOfMemory) => {
                    short.push(format!("{}x{}", lw * k, lh * k));
                    None
                }
                Err(gpu::GpuFault::Other(e)) => Some(format!("A draw failed: {e}")),
            };
            // What the failed draw held goes before the next is tried.
            drop((view, texture));
            if let Some(ps) = &mut g.passes {
                ps.release();
            }
            g.renderer.release_target();
            if let Some(e) = failed {
                if let Some(p) = &mut self.photo {
                    p.drawn = None;
                }
                return Err(e);
            }
        }
        // The window's photo is drawn again at its own size.
        if let Some(g) = &mut self.gpu {
            if let Some(ps) = &mut g.passes {
                ps.release();
            }
        }
        if let Some(p) = &mut self.photo {
            p.drawn = None;
        }
        let Some((k, rgba)) = done else {
            return Err(format!("The GPU ran out of memory drawing {w}x{h} (at {})", short.join(", ")));
        };
        let drawn = t.elapsed();
        let dir = p2::dir(&set, self.args.photo_dir.as_deref());
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = p2::file_name(&dir, &set, frame, name);
        let fell = match short.is_empty() {
            true => String::new(),
            false => format!(", after the GPU ran out of memory at {}", short.join(" and ")),
        };
        let images = match self.photo.as_ref().and_then(|p| p.moments.as_ref()) {
            Some((_, m)) if !m.is_empty() => {
                let first = m.first().map_or(frame, |m| m.scene.frame);
                format!(", {} pictures of frames {first} to {frame} averaged", m.len() + 1)
            }
            _ => String::new(),
        };
        // Edge smoothing as the photo had it (`photo_samples`): the size
        // it was drawn at before it came down to the picture's.
        let window = self.gpu.as_ref().map_or(0, |g| g.renderer.styles().samples);
        let samples = photo_samples(window, (lw * k, lh * k), lh * k >= 2 * h);
        let f = gpu::m3::Styles { samples, ..Default::default() }.factor();
        let smoothed = match f {
            1 => String::new(),
            f => format!(" (edge smoothing: {}x{})", lw * k * f, lh * k * f),
        };
        let what = format!(
            "{} ({w}x{h}, drawn at {}x{}{smoothed}{images} in {:.0} ms{fell}, frame {frame})",
            path.display(),
            lw * k,
            lh * k,
            drawn.as_secs_f64() * 1000.0
        );
        let writer = std::thread::Builder::new()
            .name("photo writer".into())
            .spawn(move || {
                let t = Instant::now();
                let png = ::png::encode_rgba(w as usize, h as usize, &rgba);
                std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(format!("{what}; written in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0))
            })
            .map_err(|e| format!("photo writer: {e}"))?;
        let m = &mut self.photo.as_mut().ok_or("not in photo mode")?.m;
        m.saving.push(writer);
        if wait {
            let lines = p2::reap(&mut m.saving, true);
            return lines.into_iter().next().ok_or_else(|| "no photo".into());
        }
        Ok(format!("Taking {w}x{h}..."))
    }

    /// Do what the dock, a key or a button asked.
    fn photo_action(&mut self, a: Action) {
        match a {
            Action::Leave => {
                // (Back to the menu it was opened from, as over a Model 2 game.)
                let menu = self.photo.as_ref().is_some_and(|p| p.m.from_menu);
                self.leave_photo();
                if menu {
                    self.set_menu(true);
                    self.menu.pages.return_to(crate::pages::PHOTO);
                }
            }
            Action::Take => match self.photo_take(None, false) {
                Ok(t) => self.menu.notify(t),
                Err(e) => self.menu.error(format!("Photo failed: {e}")),
            },
            Action::Save => self.photo_save_moment(),
        }
    }

    /// F5 in photo mode: at live, the game's quick save. A picture before
    /// it can't be saved here: the history keeps the scenes, not the
    /// machine.
    fn photo_save_moment(&mut self) {
        let Some(p) = &self.photo else { return };
        if p.m.frame >= p.m.live {
            self.save_slot(0);
        } else {
            self.menu.warn("Save this moment: only at live on a Model 3 set (its history keeps pictures, not states)");
        }
    }

    /// A window event in photo mode (egui has seen it): keys and the mouse
    /// work the camera and the dock.
    pub(super) fn photo_window_event(&mut self, event: &WindowEvent, held: winit::keyboard::ModifiersState) {
        let over = self.gpu.as_ref().is_some_and(|g| g.egui_ctx.egui_wants_pointer_input());
        let Some(p) = &mut self.photo else { return };
        p.m.quiet = 0;
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                p.mouse = Some((position.x, position.y));
                p.m.mouse(event, p.mouse);
            }
            WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } if !over => p.m.mouse(event, p.mouse),
            WindowEvent::KeyboardInput { event: k, .. } => {
                let PhysicalKey::Code(code) = k.physical_key else { return };
                let pressed = k.state == ElementState::Pressed;
                if pressed && !k.repeat && crate::fullscreen_key(code, held, cfg!(target_os = "macos")) {
                    return self.set_fullscreen(!self.settings.fullscreen);
                }
                if pressed {
                    p.keys.insert(code);
                } else {
                    p.keys.remove(&code);
                }
                let action = pressed.then(|| p.m.key(code, k.repeat)).flatten();
                if let Some(a) = action {
                    self.photo_action(a);
                }
            }
            _ => {}
        }
        if let Some(g) = &self.gpu {
            g.window.request_redraw();
        }
    }

    /// A gamepad's event in photo mode: its buttons work the dock and the
    /// camera (the sticks are read as they are held: `photo_steer`).
    pub(super) fn photo_pad_event(&mut self, ev: crate::pad::Event) {
        use crate::pad::Event;
        match ev {
            Event::Released(b) => self.gate.release(b, Instant::now()),
            Event::Pressed(b) => {
                self.gate.keep(b);
                let Some(p) = &mut self.photo else { return };
                p.m.quiet = 0;
                if let Some(a) = p.m.button(b) {
                    self.photo_action(a);
                }
            }
            _ => {}
        }
    }

    /// The keys held and the pad in use's sticks and triggers move the
    /// camera (read at each of the board model's ticks while it waits).
    pub(super) fn photo_steer(&mut self, pad: Option<gilrs::Gamepad>) {
        // (A stick that points a gun does not fly the camera.)
        let sticks = crate::photo::camera_sticks(self.points_right());
        let Some(p) = &mut self.photo else { return };
        let before = (p.m.camera, p.m.dock.navs.len());
        p.m.steer(Instant::now(), &p.keys, pad, sticks);
        if (p.m.camera, p.m.dock.navs.len()) != before {
            p.m.quiet = 0;
        }
    }

    /// At each of the board model's ticks: `--photo`'s session when the
    /// board model has stopped for it, `stay=`'s end, and a redraw while
    /// photo mode has something changing.
    pub(super) fn photo_tick(&mut self) {
        if self.shared.photo_due.swap(false, Ordering::Relaxed) {
            self.photo_script();
        }
        p2::script_stay_due(self);
        if let (Some(p), Some(g)) = (&self.photo, &self.gpu) {
            let busy = !p.keys.is_empty() || p.m.drag.is_some() || !p.m.saving.is_empty();
            if busy || p.m.quiet < p2::QUIET_REDRAWS {
                g.window.request_redraw();
            }
        }
    }

    /// The first of `--photo`'s sessions, for the board model to stop at.
    /// (This board's own: its board model runs on a thread of its own, so
    /// it stops itself at the frame and says so, where the Model 2
    /// player's checks the frame on its redraws.)
    pub(super) fn photo_next_script(&self) {
        if let Some(at) = p2::first_script_at(&self.args.photo) {
            self.shared.photo_at.store(at.max(1), Ordering::Relaxed);
        }
    }

    /// `--photo`'s session, the board model waiting at its frame
    /// (`p2::run_script`, the runner both boards' players share).
    fn photo_script(&mut self) {
        match p2::next_script(&mut self.args.photo, u64::MAX) {
            Some(script) => p2::run_script(self, &script),
            None => self.shared.paused.store(false, Ordering::Relaxed),
        }
    }

    /// The end of the run with photo mode open: `--shot` is the window as
    /// it shows (the photo and the dock), then photo mode closes.
    pub(super) fn photo_at_end(&mut self) {
        if self.photo.is_none() {
            return;
        }
        if let Some(file) = self.args.shot.take() {
            match self.photo_window_shot() {
                Ok((w, h, rgb)) => match std::fs::write(&file, ::png::encode_rgb(w as usize, h as usize, &rgb)) {
                    Ok(()) => println!("shot          {} (the window, in photo mode)", file.display()),
                    Err(e) => eprintln!("{}: {e}", file.display()),
                },
                Err(e) => eprintln!("--shot: {e}"),
            }
        }
        self.leave_photo();
    }

    /// The history's size and cost, for the end's report.
    pub(super) fn photo_report(&self) {
        let Some(h) = &self.shared.history else { return };
        let s = h.stats();
        if s.taken == 0 {
            return;
        }
        println!(
            "photo history {} pictures held (frames {} to {}, {:.1} s), {:.1} MB ({} whole, {:.1} MB); a scene \
             {:.2} MB unpacked; {} taken, {:.2} ms each packing on its thread, {} passed by",
            s.frames,
            s.first,
            s.last,
            s.last.saturating_sub(s.first) as f64 / super::FPS,
            s.bytes as f64 / 1e6,
            s.keys,
            s.key_bytes as f64 / 1e6,
            s.raw as f64 / 1e6,
            s.taken,
            s.packing.as_secs_f64() * 1000.0 / s.taken as f64,
            s.skipped
        );
    }
}

/// The Model 3 player's side of `--photo`'s runner (`p2::ScriptHost`).
impl p2::ScriptHost for Session {
    fn script_mode(&mut self) -> Option<&mut Mode> {
        self.photo.as_mut().map(|p| &mut p.m)
    }

    /// The board model's last scene listed and shown, and photo mode
    /// opened on it; if it can't open, the board model goes on to the next
    /// session.
    fn script_open(&mut self) -> Result<(), String> {
        let sent = self.shared.sent_frame.load(Ordering::Relaxed);
        let until = Instant::now() + Duration::from_secs(10);
        while self.shared.listed_frame.load(Ordering::Relaxed) < sent && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1));
        }
        let newest = self.shared.frame.lock().unwrap().newest();
        if let (Some(mut frame), Some(g)) = (newest, self.gpu.as_mut()) {
            if let Some(sheets) = frame.sheets.take() {
                g.renderer.send_sheets_sent(&sheets);
                keep_sheets(&mut self.sheets, sheets);
            }
            g.drawn = None;
            self.frame = Some(frame.after(self.frame.take()));
        }
        self.enter_photo().inspect_err(|_| {
            self.shared.paused.store(false, Ordering::Relaxed);
            self.photo_next_script();
        })
    }

    fn script_go(&mut self, frame: u64) -> Result<(), String> {
        self.photo_go(frame)
    }

    fn script_save_moment(&mut self) {
        self.photo_save_moment();
    }

    fn script_take(&mut self, name: Option<&str>) -> Result<String, String> {
        self.photo_take(name, true)
    }

    /// Closed: the board model goes on, to the next session's frame.
    fn script_close(&mut self) {
        self.leave_photo();
        self.photo_next_script();
    }
}

#[cfg(test)]
mod tests {
    use super::spread;

    /// The preview's pictures: spread over the frames, the first and the
    /// shown one kept.
    #[test]
    fn spread_keeps_the_ends() {
        let frames: Vec<u64> = (100..132).collect();
        assert_eq!(spread(&frames[28..], 8), vec![128, 129, 130, 131]);
        let s = spread(&frames, 8);
        assert_eq!(s.len(), 8);
        assert_eq!((s[0], s[7]), (100, 131));
        assert!(s.windows(2).all(|w| w[1] - w[0] >= 4 && w[1] - w[0] <= 5));
        assert_eq!(spread(&frames, 1), vec![131]);
    }

    /// Motion blur holds at most `MOST_HELD_BYTES` of pictures: the
    /// menu's most (32) of `vf3a`'s scenes (4.3 MB unpacked) and their
    /// sheets fit, a script's 64 of `daytona2`'s (6.4 MB) do not, and the
    /// pictures held then, spread over the shutter's frames, stay within
    /// it.
    #[test]
    fn motion_blur_holds_its_pictures_within_the_bytes() {
        use super::{most_held, spread, MOST_HELD_BYTES};
        let sheets = 2 * model3::pci13::level_from(model3::pci13::LEVELS);
        assert!((11_000_000..12_000_000).contains(&sheets), "{sheets}");
        assert!(most_held(4_300_000) >= 32);
        let most = most_held(6_400_000);
        assert!(most < 64);
        let frames: Vec<u64> = (1000..1064).collect();
        let held = spread(&frames, most);
        assert!(held.len() <= most && (held[0], held[held.len() - 1]) == (1000, 1063), "{held:?}");
        assert!(held.len() * (6_400_000 + sheets) <= MOST_HELD_BYTES);
        // However large a scene, two: the shown picture and one before.
        assert_eq!(most_held(usize::MAX / 2), 2);
    }

    /// A photo's edge smoothing: none where it is supersampled, and less
    /// (or none) where its own would draw more than `MOST_PIXELS`.
    #[test]
    fn a_photo_s_edge_smoothing_stays_within_the_pixels() {
        use super::{photo_samples, MOST_PIXELS};
        let drawn = |samples, size: (u32, u32)| {
            let f = u64::from(gpu::m3::Styles { samples, ..Default::default() }.factor());
            size.0 as u64 * size.1 as u64 * f * f
        };
        // Small: as the window has it.
        assert_eq!(photo_samples(8, (496 * 2, 384 * 2), false), 8);
        assert_eq!(photo_samples(4, (496 * 2, 384 * 2), false), 4);
        assert_eq!(photo_samples(0, (496 * 2, 384 * 2), false), 0);
        // Supersampled: none.
        assert_eq!(photo_samples(8, (496 * 2, 384 * 2), true), 1);
        // A wide set's 4K photo at the cap, and an 8K 4:3 one.
        for size in [(9216, 3456), (496 * 14, 384 * 14), (496 * 5, 384 * 5)] {
            for samples in [4, 8] {
                let s = photo_samples(samples, size, false);
                assert!(drawn(s, size) <= MOST_PIXELS.max(size.0 as u64 * size.1 as u64), "{size:?} {samples}: {s}");
                assert!(s <= samples);
            }
        }
        // Less where that fits.
        assert_eq!(photo_samples(8, (496 * 5, 384 * 5), false), 4);
    }
}
