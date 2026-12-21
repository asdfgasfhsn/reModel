//! Drawing a redraw: the game's frame and the overlay (egui) into the
//! window's surface, and presenting it.
//!
//! What the renderer reads from the machine is copied out first
//! ([`gpu::BoardFrame`], in [`Core::frame`]), so the drawing can run on
//! the draw thread while the main thread emulates the next frame and its
//! run-ahead ([`Drawer`]; docs/play.md, "The frame loop"). With
//! `--no-overlap` the same job runs on the main thread, as it is
//! submitted.

use crate::backdrop;
use crate::perf::spans;
use crate::watch;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// The GPU side of the window: what a draw uses, on the draw thread while
/// one is in flight.
pub struct Core {
    pub surface: wgpu::Surface<'static>,
    pub renderer: gpu::Renderer,
    /// egui's renderer (the overlay's context and input stay on the main
    /// thread).
    pub egui: egui_wgpu::Renderer,
    pub backdrop: backdrop::Backdrop,
    /// The surround pass (`surround_gpu`): spill, streaks, the frame's art, lamps.
    pub surround: crate::surround_gpu::Surround,
    /// The frame being drawn, copied from the machine shown.
    pub frame: gpu::BoardFrame,
    /// Photo mode: the geometry of its last picture, kept while the
    /// camera stays put (`photo::draw`).
    pub photo_shots: Option<(crate::photo::ShotKey, crate::photo::Shots)>,
    /// What the photo last drawn was drawn from (`photo::draw` draws it
    /// again rather than anew while it is the same).
    pub photo_drawn: Option<crate::photo::DrawKey>,
    /// `--perf-log`: report where draws spend their host time and what
    /// the renderer holds on the GPU ([`Core::log_perf`]).
    pub log: Option<PerfLog>,
    /// `--perf-log`, where the adapter has timestamp queries: the GPU's
    /// time per frame (`gputime`).
    pub gpu_timer: Option<crate::gputime::GpuTimer>,
    /// When the surface was last configured again after a miss
    /// ([`recover_surface`]).
    pub recovered: Option<Instant>,
    /// Link play: the renderers and frames of the machines beyond the
    /// first, which `renderer` and `frame` draw, each on the same device
    /// (`Core::ensure_views`).
    pub views: Vec<ViewCore>,
}

/// One more machine's picture in link play.
pub struct ViewCore {
    pub renderer: gpu::Renderer,
    pub frame: gpu::BoardFrame,
}

impl Core {
    /// Renderers and frames for `n` machines in all (the first is
    /// `renderer`'s): the others made on the same device and queue, with the
    /// GPU's limits `renderer` knows of.
    pub fn ensure_views(&mut self, n: usize, max_anisotropy: u8, temporal: bool) {
        while self.views.len() + 1 < n {
            let r = &self.renderer;
            let mut v = gpu::Renderer::from_device(r.device().clone(), r.queue().clone(), r.adapter().to_string());
            v.set_max_msaa(r.max_msaa());
            v.set_max_anisotropy(max_anisotropy);
            v.set_temporal_supported(temporal);
            v.set_keep_target(true);
            self.views.push(ViewCore { renderer: v, frame: gpu::BoardFrame::default() });
        }
        self.views.truncate(n.saturating_sub(1));
    }
}

/// How often at most a surface that times out is configured again.
const RECOVER_EVERY: Duration = Duration::from_secs(15);

/// The surface gave no texture (`outcome`): put it right, so a later draw
/// can go on.
///
/// A timeout or an occluded window is not a broken surface: a window the
/// compositor isn't showing (another workspace, minimised) is not given its
/// swapchain's images back under a vsynced mode, so every acquire times
/// out. Configuring the surface again on each miss (this used to) made a
/// new swapchain each time, which got a few more frames through, and left
/// the old one behind with its images still held by the compositor: with
/// the NVIDIA driver about 100 MB a second in shared memory until the
/// player was killed (once the kernel's out-of-memory killer took a whole
/// desktop session with it). So those wait: the window isn't being looked
/// at, and the game goes on at the rate the compositor gives redraws (about
/// one a second) until it is; a surface that stays stuck anyway is
/// configured again once every `RECOVER_EVERY`. Lost and outdated surfaces
/// are configured again at once.
pub fn recover_surface(core: &mut Core, config: &wgpu::SurfaceConfiguration, outcome: &wgpu::CurrentSurfaceTexture) {
    use wgpu::CurrentSurfaceTexture as T;
    if matches!(outcome, T::Timeout | T::Occluded) && core.recovered.is_some_and(|t| t.elapsed() < RECOVER_EVERY) {
        return;
    }
    core.recovered = Some(Instant::now());
    core.surface.configure(core.renderer.device(), config);
}

/// What [`Core::log_perf`] keeps between draws.
#[derive(Default)]
pub struct PerfLog {
    draws: u32,
    memory: Option<MemoryKey>,
    draw_time: Duration,
    acc: gpu::Phases,
    /// GPU milliseconds of the frames measured since the last `draw phases`
    /// line: their number, sum and longest.
    gpu_n: u32,
    gpu_sum: f64,
    gpu_max: f32,
}

/// What a logged `gpu memory` line showed, to tell when the next one
/// would say something new.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryKey {
    allocated: u64,
    /// The named buffers of 4 MB or more, less those that come and go on
    /// their own (egui's textures, wgpu's staging).
    labels: std::collections::BTreeSet<String>,
}

impl MemoryKey {
    pub fn of(m: &gpu::MemoryReport) -> Self {
        let labels = m
            .by_label
            .iter()
            .filter(|(l, bytes, _)| {
                *bytes >= 4 << 20 && !l.starts_with("egui_texid") && !l.starts_with("(wgpu internal)")
            })
            .map(|(l, _, _)| l.clone())
            .collect();
        MemoryKey { allocated: m.allocated, labels }
    }

    /// Worth a new line after `last`: the allocations moved by 16 MB, or by
    /// 5% if that is 8 MB or more (staging buffers alone swing a few MB),
    /// or the set of named buffers changed.
    pub fn differs(&self, last: &MemoryKey) -> bool {
        let moved = self.allocated.abs_diff(last.allocated);
        moved >= 16 << 20
            || (moved >= 8 << 20 && moved as f64 >= last.allocated as f64 * 0.05)
            || self.labels != last.labels
    }
}

/// A draw's phases, for the `long draw` line.
fn long_draw_line(draw: Duration, p: &gpu::Phases) -> String {
    let m = |d: Duration| d.as_secs_f64() * 1e3;
    format!(
        "long draw     {:.1} ms (phases, ms): shade {:.1} build {:.1} place {:.1} layers {:.1} prep3d {:.1} res3d {:.1} (look_id {:.1}) pass3d {:.1} rest {:.1} submit {:.1}",
        m(draw), m(p.shade), m(p.build), m(p.place), m(p.layers), m(p.prep3d), m(p.resources3d), m(p.look_id), m(p.pass3d), m(p.rest), m(p.submit)
    )
}

impl Core {
    /// `--perf-log`, before a draw: forget the phases the renderer timed
    /// since the last one. Draws made off the draw path (a thumbnail, the
    /// launcher's preview, link play's views) are timed too and would show
    /// in the next `long draw` line.
    fn log_perf_begin(&mut self) {
        if self.log.is_some() {
            self.renderer.take_phases();
        }
    }

    /// `--perf-log`: every 300 draws a `draw phases` line (the renderer's
    /// phases, mean per draw), and a `gpu memory` line when the renderer's
    /// allocations moved by 16 MB (5% from 8 MB), or its named buffers changed
    /// (checked every 30 draws), so one shows at the start and after a
    /// settings change. A draw over 8 ms gets a `long draw` line only if it
    /// took longer than a refresh, or if a redraw came late while it ran
    /// (`perf::PerfLog::submitted` prints it after the gap).
    fn log_perf(&mut self, draw: Duration, gpu: &[f32]) {
        let Some(log) = self.log.as_mut() else { return };
        log.draws += 1;
        for &ms in gpu {
            log.gpu_n += 1;
            log.gpu_sum += ms as f64;
            log.gpu_max = log.gpu_max.max(ms);
        }
        log.draw_time += draw;
        if log.draws % 30 == 1 {
            if let Some(m) = self.renderer.memory() {
                let key = MemoryKey::of(&m);
                if log.memory.as_ref().is_none_or(|last| key.differs(last)) {
                    log.memory = Some(key);
                    crate::perf::emit(&format!("{}gpu memory    {}", crate::perf::stamp(), m.line()));
                }
            }
        }
        {
            let p = self.renderer.take_phases();
            if draw > Duration::from_millis(8) {
                let line = long_draw_line(draw, &p);
                if draw > spans::refresh().unwrap_or(Duration::from_secs_f64(1.0 / model2::pacing::FPS)) {
                    crate::perf::emit(&format!("{}{line}", crate::perf::stamp()));
                } else {
                    spans::note_long(line);
                }
            }
            let a = &mut log.acc;
            a.draws += p.draws;
            a.shade += p.shade;
            a.build += p.build;
            a.place += p.place;
            a.layers += p.layers;
            a.layers_reused += p.layers_reused;
            a.reused3d += p.reused3d;
            a.prep3d += p.prep3d;
            a.resources3d += p.resources3d;
            a.pass3d += p.pass3d;
            a.rest += p.rest;
            a.submit += p.submit;
        }
        if log.draws % 300 == 0 {
            let p = std::mem::take(&mut log.acc);
            let n = p.draws.max(1) as f64;
            let ms = |d: Duration| d.as_secs_f64() * 1e3 / n;
            crate::perf::emit(&format!(
                "{}draw phases   {} draws, ms each: draw {:.2} (shading {:.2}, build {:.2}, place {:.2}, layers {:.2}, \
                 3d prep {:.2}, 3d buffers {:.2}, 3d pass {:.2}, rest of the frame {:.2}, submit {:.2}); \
                 2D layers reused in {}, the 3D layer in {}{}",
                crate::perf::stamp(),
                p.draws,
                log.draw_time.as_secs_f64() * 1e3 / 300.0,
                ms(p.shade),
                ms(p.build),
                ms(p.place),
                ms(p.layers),
                ms(p.prep3d),
                ms(p.resources3d),
                ms(p.pass3d),
                ms(p.rest),
                ms(p.submit),
                p.layers_reused,
                p.reused3d,
                if log.gpu_n > 0 {
                    format!(
                        "; GPU time per frame (first pass to last, {} measured): mean {:.2} ms, max {:.2} ms",
                        log.gpu_n,
                        log.gpu_sum / log.gpu_n as f64,
                        log.gpu_max
                    )
                } else if self.gpu_timer.is_some() {
                    "; GPU time: no frame measured".to_string()
                } else {
                    String::new()
                },
            ));
            log.draw_time = Duration::ZERO;
            (log.gpu_n, log.gpu_sum, log.gpu_max) = (0, 0.0, 0.0);
        }
    }
}

impl Core {
    /// Forget what the renderer kept of the last frame (its frame copy, RAM
    /// versions and temporal history): the next one is drawn from scratch.
    pub fn forget_frame(&mut self) {
        self.frame.forget();
        self.renderer.forget_ram();
        self.renderer.reset_history();
    }
}

/// How to draw the game's frame in [`Core::frame`]: decided on the main
/// thread when it was captured.
pub struct GameJob {
    /// The frame is another machine's (run-ahead's, or the game's after
    /// it), or a new game's: upload video RAM whole.
    pub forget_ram: bool,
    /// Start temporal anti-aliasing's accumulation again.
    pub reset_history: bool,
    pub quality: gpu::Quality,
    /// The look (ink outlines, toon lighting; `gpu::Renderer::set_look`).
    pub look: Option<std::sync::Arc<model2::look::Look>>,
    /// Smooth shading's rules and HUD windows (`set_light_rules`).
    pub rules: (&'static romset::Shading, u64),
    /// Smooth motion's in-betweens, when they're drawn: when the newest
    /// game frame was due, and the game's frame period in seconds (the
    /// in-between's place is the time since, over it).
    pub smooth: Option<(Instant, f64)>,
    /// In-betweens get their own lighting side channel (smooth shading or
    /// material maps, with the geometrizer recording it).
    pub lit: bool,
    /// The picture menu's Compare: the frame drawn as the arcade original
    /// on one side of a divider.
    pub compare: Option<Compare>,
    /// Link play: each machine's view and its top-left corner in the target,
    /// machine 0's first (drawn from `Core::frame`, the others from
    /// `Core::views`); `view` and `origin` of the job are not used.
    pub link: Option<Vec<(model2::video::View, (u32, u32))>>,
}

/// A before/after comparison of the paused game's picture
/// (docs/play.md, "Picture styles"): the frame is drawn twice, as the
/// arcade original (`before`) into a kept picture and as chosen into the
/// window, and the part of the first left of the divider is copied over the
/// second. The game is paused, so the second drawing costs nothing that
/// matters; neither changes emulation.
#[derive(Clone, Copy)]
pub struct Compare {
    /// The picture settings of the "before" side.
    pub before: gpu::Quality,
    /// The part of the window to show it in, left of the divider: x, y,
    /// width and height in pixels.
    pub rect: (u32, u32, u32, u32),
    /// The window's size in pixels.
    pub size: (u32, u32),
}

/// What drawing the game's frame did.
#[derive(Clone, Copy, Default)]
pub struct GameReport {
    /// An in-between was drawn, in this host time (its geometrizer replay).
    pub smooth: Option<Duration>,
    /// Smooth shading's counts and the level drawn.
    pub shading: Option<(model2::light::Stats, gpu::Shading)>,
    pub pack: gpu::PackStats,
}

/// Draw the game's frame in `core.frame` into `target` as `view` at
/// `origin`: its own polygons, or with smooth motion an in-between; the
/// geometrizer's previous frame's if it was captured late. With temporal
/// anti-aliasing each image is tagged (`gpu::FrameTag`): the game's frame
/// N as (N, 1) by `present_board` itself (drawn again: a repeat), an
/// in-between at t as (N, t), a late frame as the frame its polygons are.
pub fn draw_game(
    core: &mut Core,
    job: &GameJob,
    target: &wgpu::TextureView,
    view: &model2::video::View,
    origin: (u32, u32),
    format: wgpu::TextureFormat,
) -> GameReport {
    core.renderer.set_keep_target(false);
    draw_game_on(&mut core.renderer, &core.frame, job, target, view, origin, format)
}

/// Link play: the target cleared, then each machine's frame drawn into its
/// own view (one device, a renderer each). Machine 0's report is returned.
pub fn draw_link(
    core: &mut Core,
    job: &GameJob,
    views: &[(model2::video::View, (u32, u32))],
    target: &wgpu::TextureView,
    format: wgpu::TextureFormat,
) -> GameReport {
    core.renderer.clear(target);
    core.renderer.set_keep_target(true);
    let (v0, o0) = views[0];
    // The views' own work (building the polygons, the layers, the encoding) is
    // on the CPU and each renderer is its own, so a thread each draws them
    // into their parts of the target (the device and queue are shared; the
    // clear above was submitted first).
    std::thread::scope(|sc| {
        let handles: Vec<_> = core
            .views
            .iter_mut()
            .zip(&views[1..])
            .enumerate()
            .map(|(i, (v, &(view, origin)))| {
                std::thread::Builder::new()
                    .name(format!("draw view {}", i + 2))
                    .spawn_scoped(sc, move || {
                        draw_game_on(&mut v.renderer, &v.frame, job, target, &view, origin, format);
                    })
                    .expect("draw view thread")
            })
            .collect();
        let report = draw_game_on(&mut core.renderer, &core.frame, job, target, &v0, o0, format);
        for h in handles {
            if let Err(e) = h.join() {
                std::panic::resume_unwind(e);
            }
        }
        report
    })
}

fn draw_game_on(
    r: &mut gpu::Renderer,
    f: &gpu::BoardFrame,
    job: &GameJob,
    target: &wgpu::TextureView,
    view: &model2::video::View,
    origin: (u32, u32),
    format: wgpu::TextureFormat,
) -> GameReport {
    let mut report = GameReport::default();
    if job.forget_ram {
        r.forget_ram();
    }
    if job.reset_history {
        r.reset_history();
    }
    r.set_light_rules(job.rules.0, job.rules.1);
    let temporal = r.set_quality(job.quality).temporal > 0;
    r.set_look(job.look.clone());
    r.warm();
    // Compare: the original's picture first, so what the renderer keeps of
    // the last frame drawn (shading and texture pack counts) is the chosen
    // one's.
    let compare = job.compare.filter(|_| !f.is_empty());
    if let Some(c) = &compare {
        let before = r.wipe_source(c.size.0, c.size.1, format);
        r.with_quality(c.before, |r| r.present_board(f, None, None, view, &before, format, origin));
    }
    if f.is_empty() {
        // Nothing captured yet: the black frame present_board would draw
        // of empty memory.
    } else if f.late() {
        r.present_board(f, None, None, view, target, format, origin);
    } else {
        // Smooth motion: the polygons part way from the frame before to
        // this one, by the time since this one was due.
        let t_smooth = Instant::now();
        let between = job.smooth.and_then(|(at, period)| {
            let sf = f.smooth()?;
            let t = (t_smooth.saturating_duration_since(at).as_secs_f64() / period) as f32;
            if job.lit {
                sf.render_lit(t).map(|(stream, side)| (stream, Some(std::sync::Arc::new(side)), sf, t))
            } else {
                sf.render(t).map(|stream| (stream, None, sf, t))
            }
        });
        if let Some((_, side, _, _)) = &between {
            r.set_light_frame(side.clone());
        }
        match &between {
            Some((stream, _, sf, t)) if temporal => {
                // Tagged (N, t): the renderer works out the motion since
                // the image before. t = 0 is the frame before's pose, which
                // follows that frame's own image (N-1, 1) as a step
                // forward, not a repeat.
                let tag = gpu::FrameTag { frame: sf.frame, t: t.max(1e-4) };
                let m = gpu::BusMotion::of(sf, tag, None);
                r.present_board(f, Some((stream, &sf.points)), Some(&m), view, target, format, origin);
                report.smooth = Some(t_smooth.elapsed());
            }
            Some((stream, _, sf, _)) => {
                report.smooth = Some(t_smooth.elapsed());
                r.present_board(f, Some((stream, &sf.points)), None, view, target, format, origin);
            }
            None => r.present_board(f, None, None, view, target, format, origin),
        }
    }
    if let Some(c) = &compare {
        r.wipe(target, format, c.rect);
    }
    // Smooth shading: what the frame was drawn as, and its cost (a repeat
    // of a frame costs nothing: the renderer keeps its shading).
    if let (Some(st), Some(eff)) = (r.light_stats(), r.light_effective()) {
        report.shading = Some((st, eff));
    }
    report.pack = r.pack_stats();
    report
}

/// The overlay's egui output for one redraw, laid out and tessellated on
/// the main thread, painted by [`paint_overlay`].
pub struct OverlayPaint {
    pub jobs: Vec<egui::ClippedPrimitive>,
    pub textures: egui::TexturesDelta,
    pub screen: egui_wgpu::ScreenDescriptor,
    /// Clear `target` first (nothing drawn under it).
    pub clear: bool,
}

/// A paint dropped unpainted (a job still queued when the player exits)
/// would trip egui's "Dropped TexturesDelta" panic in debug builds; the
/// renderer is going away with it, so the deltas are cleared on purpose.
impl Drop for OverlayPaint {
    fn drop(&mut self) {
        self.textures.clear();
    }
}

/// Apply `o`'s texture changes without painting it: for a redraw that
/// draws nothing (the surface gave no texture). egui sends each change
/// once, so a dropped one would leave a later update to a texture that
/// was never made (egui-wgpu panics: "not been allocated yet").
pub fn apply_overlay_textures(core: &mut Core, o: &OverlayPaint) {
    set_overlay_textures(core, o);
    for id in &o.textures.free {
        core.egui.free_texture(id);
    }
}

fn set_overlay_textures(core: &mut Core, o: &OverlayPaint) {
    let (device, queue) = (core.renderer.device(), core.renderer.queue());
    for (id, deltas) in &o.textures.set {
        for delta in deltas {
            core.egui.update_texture(device, queue, *id, delta);
        }
    }
}

/// Paint `o` over `target` and submit.
pub fn paint_overlay(core: &mut Core, o: &OverlayPaint, target: &wgpu::TextureView) {
    paint_overlay_after(core, o, target, None);
}

/// [`paint_overlay`], with the surround pass for `surround` (its job and the
/// target's texture) encoded first into the same command buffer: one submit
/// for both.
pub fn paint_overlay_after(
    core: &mut Core,
    o: &OverlayPaint,
    target: &wgpu::TextureView,
    surround: Option<(&crate::surround_gpu::Job, &wgpu::Texture)>,
) {
    set_overlay_textures(core, o);
    let (device, queue) = (core.renderer.device(), core.renderer.queue());
    let mut enc = device.create_command_encoder(&Default::default());
    if let Some((job, texture)) = surround {
        let slot = cost_dump::begin(device, queue, &mut enc);
        core.surround.encode(device, queue, &mut enc, texture, job);
        cost_dump::end(&mut enc, slot);
    }
    let extra = core.egui.update_buffers(device, queue, &mut enc, &o.jobs, &o.screen);
    {
        let load = if o.clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
        let mut pass = enc
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("menu"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        core.egui.render(&mut pass, &o.jobs, &o.screen);
    }
    queue.submit(extra.into_iter().chain([enc.finish()]));
    cost_dump::after_submit(device);
    for id in &o.textures.free {
        core.egui.free_texture(id);
    }
}

/// One redraw of the window: the game's frame (None: no game) and the
/// overlay (None: not shown), into the surface, presented.
pub struct Job {
    pub game: Option<GameJob>,
    /// Photo mode: the frame drawn as a photo instead (`photo::draw`).
    pub photo: Option<crate::photo::Job>,
    pub view: model2::video::View,
    pub origin: (u32, u32),
    /// The surface's configuration (its format; to configure it again if
    /// it was lost).
    pub config: wgpu::SurfaceConfiguration,
    pub overlay: Option<OverlayPaint>,
    /// What is drawn round the picture, after it and before the overlay.
    pub surround: Option<crate::surround_gpu::Job>,
    /// `--frame-log`: hash the picture presented (read back; slow).
    pub hash: bool,
    /// Take the GPU's time for this frame (`--perf-log`, or the performance
    /// overlay on): the timer's extra submissions are skipped otherwise.
    pub time_gpu: bool,
}

/// What a [`Job`] did.
#[derive(Clone)]
pub struct Report {
    /// The surface gave no texture (lost, outdated, hidden): nothing was
    /// drawn, the surface was configured again.
    pub missed: bool,
    /// Host time drawing: after the surface gave its texture (which can
    /// wait for vsync), until `present` (likewise).
    pub draw: Duration,
    pub game: Option<GameReport>,
    /// The picture's hash (`Job::hash`).
    pub hash: Option<u64>,
    /// How long the surface took to give its texture (the wait for the
    /// compositor under vsync).
    pub acquire: Duration,
    /// `--perf-log`: GPU milliseconds of the frames whose timestamps were
    /// read during this draw (a few frames old).
    pub gpu: Vec<f32>,
    /// The draw panicked (its message): nothing was presented, and the
    /// core came back for the next one (`run_guarded`).
    pub failed: Option<String>,
}

/// Run `job` on `core`; `started` once the surface has given its texture
/// (after any wait for vsync), as drawing starts.
pub fn run(core: &mut Core, job: Job, started: &dyn Fn()) -> Report {
    watch::test_hang(&watch::DRAW);
    watch::run!(watch::DRAW, "surface acquire");
    let span = spans::begin();
    let t_acquire = Instant::now();
    let texture = core.surface.get_current_texture();
    let acquire = t_acquire.elapsed();
    spans::end(spans::Kind::Surface, span);
    watch::run!(watch::DRAW, "draw");
    let frame = match texture {
        wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
        // Lost, outdated, hidden or timed out: skip a draw (but keep the
        // overlay's textures up to date), and put the surface right.
        outcome => {
            if let Some(o) = &job.overlay {
                apply_overlay_textures(core, o);
            }
            recover_surface(core, &job.config, &outcome);
            return Report {
                missed: true,
                draw: Duration::ZERO,
                game: None,
                hash: None,
                acquire,
                gpu: Vec::new(),
                failed: None,
            };
        }
    };
    let t = Instant::now();
    started();
    core.log_perf_begin();
    let time_gpu = job.time_gpu;
    if let Some(t) = core.gpu_timer.as_mut().filter(|_| time_gpu) {
        t.begin();
    }
    let target = frame.texture.create_view(&Default::default());
    let game = job.game.as_ref().map(|g| match &g.link {
        Some(views) => draw_link(core, g, views, &target, job.config.format),
        None => draw_game(core, g, &target, &job.view, job.origin, job.config.format),
    });
    if let Some(p) = &job.photo {
        crate::photo::draw(core, p, &target, &job.view, job.origin, job.config.format);
    }
    let sj = job.surround.as_ref().filter(|_| job.photo.is_none());
    match (&job.overlay, sj) {
        // The surround pass shares the overlay's command buffer.
        (Some(o), sj) => paint_overlay_after(core, o, &target, sj.map(|j| (j, &frame.texture))),
        (None, Some(sj)) => core.surround.draw(core.renderer.device(), core.renderer.queue(), &frame.texture, sj),
        (None, None) => {}
    }
    if sj.is_none() {
        core.surround.idle();
    }
    let draw = t.elapsed();
    let gpu = match &mut core.gpu_timer {
        // Still collects the frames in flight when timing has been turned off.
        Some(t) if time_gpu => {
            t.end();
            t.collect()
        }
        Some(t) => t.collect_idle(),
        None => Vec::new(),
    };
    cost_dump::whole(core.renderer.device(), &gpu);
    core.log_perf(draw, &gpu);
    let hash = job.hash.then(|| {
        let (w, h) = (frame.texture.width(), frame.texture.height());
        fnv(&core.renderer.read_texture(&frame.texture, w, h))
    });
    watch::run!(watch::DRAW, "present");
    let span = spans::begin();
    core.renderer.queue().present(frame);
    crate::gpustart::presented();
    spans::end(spans::Kind::Present, span);
    Report { missed: false, draw, game, hash, acquire, gpu, failed: None }
}

/// [`run`], with a panic in it (wgpu, egui-wgpu, the renderer) caught: the
/// draw is lost, not the player (a panicking draw thread used to take the
/// main thread down with it at its next hand-over, aborting in `Drop`).
pub fn run_guarded(core: &mut Core, job: Job, started: &dyn Fn()) -> Report {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(core, job, started))) {
        Ok(report) => report,
        Err(e) => {
            let msg = e
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| e.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic".into());
            Report {
                missed: false,
                draw: Duration::ZERO,
                game: None,
                hash: None,
                acquire: Duration::ZERO,
                gpu: Vec::new(),
                failed: Some(msg),
            }
        }
    }
}

fn fnv(data: &[u8]) -> u64 {
    linknet::fnv(linknet::FNV_START, data)
}

/// The draw thread's side of [`Drawer`].
struct Thread {
    jobs: mpsc::Sender<(Box<Core>, Job)>,
    done: mpsc::Receiver<(Box<Core>, Report)>,
    handle: Option<std::thread::JoinHandle<()>>,
}

/// Runs [`Job`]s: on the draw thread (overlap), one at a time, while the
/// main thread goes on; or on the main thread as they're submitted. The
/// [`Core`] goes with the job and comes back with its report.
pub struct Drawer {
    core: Option<Box<Core>>,
    thread: Option<Thread>,
    /// A job is on the draw thread, submitted then; and since when it has
    /// been drawing (set by the draw thread).
    busy: Option<Instant>,
    drawing: Arc<Mutex<Option<Instant>>>,
    /// The last job's report, until taken.
    report: Option<Report>,
}

impl Drawer {
    /// A drawer for `core`: with `wake`, on a draw thread that calls it
    /// whenever a job starts drawing and when it's done (to wake the event
    /// loop); without, inline.
    pub fn new(core: Core, wake: Option<Box<dyn Fn() + Send>>) -> Self {
        let drawing = Arc::new(Mutex::new(None));
        let thread = wake.map(|wake| {
            let since = drawing.clone();
            let (jobs, rx) = mpsc::channel::<(Box<Core>, Job)>();
            let (tx, done) = mpsc::channel();
            let handle = std::thread::Builder::new()
                .name("draw".into())
                .spawn(move || {
                    watch::idle!(watch::DRAW, "waiting for a picture to draw");
                    for (mut core, job) in rx {
                        let started = || {
                            *since.lock().unwrap() = Some(Instant::now());
                            wake();
                        };
                        let report = run_guarded(&mut core, job, &started);
                        watch::idle!(watch::DRAW, "waiting for a picture to draw");
                        if tx.send((core, report)).is_err() {
                            break;
                        }
                        wake();
                    }
                })
                .expect("start the draw thread");
            Thread { jobs, done, handle: Some(handle) }
        });
        Drawer { core: Some(Box::new(core)), thread, busy: None, drawing, report: None }
    }

    /// Whether jobs run on the draw thread.
    pub fn overlaps(&self) -> bool {
        self.thread.is_some()
    }

    /// When the job on the draw thread was submitted, while it runs.
    pub fn busy_since(&self) -> Option<Instant> {
        self.busy
    }

    /// When the job on the draw thread started drawing (got the surface's
    /// texture), once it has.
    pub fn drawing_since(&self) -> Option<Instant> {
        self.busy.and(*self.drawing.lock().unwrap())
    }

    /// Whether the job on the draw thread is done (without waiting); true
    /// when there is none.
    pub fn done(&mut self) -> bool {
        if self.busy.is_none() {
            return true;
        }
        let Some(t) = &self.thread else { return true };
        match t.done.try_recv() {
            Ok((core, report)) => {
                self.back(core, report);
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(mpsc::TryRecvError::Disconnected) => panic!("the draw thread stopped"),
        }
    }

    /// Wait for the job on the draw thread, if any.
    pub fn finish(&mut self) {
        if self.busy.is_none() {
            return;
        }
        watch::run!(watch::MAIN, "waiting for the draw thread");
        let span = spans::begin();
        let (core, report) = self.thread.as_ref().unwrap().done.recv().expect("the draw thread stopped");
        spans::end(spans::Kind::Finish, span);
        watch::run!(watch::MAIN, "after the draw thread");
        self.back(core, report);
    }

    fn back(&mut self, core: Box<Core>, report: Report) {
        self.core = Some(core);
        self.report = Some(report);
        self.busy = None;
    }

    /// The core, once the job in flight (if any) is done.
    pub fn core(&mut self) -> &mut Core {
        self.finish();
        self.core.as_mut().unwrap()
    }

    /// Run `job`: on the draw thread (returns at once), or now.
    pub fn submit(&mut self, job: Job) {
        self.finish();
        let mut core = self.core.take().unwrap();
        match &self.thread {
            Some(t) => {
                *self.drawing.lock().unwrap() = None;
                t.jobs.send((core, job)).expect("the draw thread stopped");
                self.busy = Some(Instant::now());
            }
            None => {
                let report = run_guarded(&mut core, job, &|| {});
                self.back(core, report);
            }
        }
    }

    /// The report of the last job done, once.
    pub fn take_report(&mut self) -> Option<Report> {
        self.report.take()
    }
}

impl Drop for Drawer {
    fn drop(&mut self) {
        // Not `finish`: a draw thread that stopped anyway must not panic
        // here too (a panic while unwinding aborts).
        if let (Some(_), Some(t)) = (self.busy, &self.thread) {
            if let Ok((core, report)) = t.done.recv() {
                self.back(core, report);
            }
        }
        if let Some(Thread { jobs, done, handle }) = self.thread.take() {
            drop((jobs, done));
            if let Some(h) = handle {
                let _ = h.join();
            }
        }
    }
}

#[cfg(test)]
mod perf_tests {
    use super::*;

    fn report(allocated_mb: u64, labels: &[(&str, u64)]) -> gpu::MemoryReport {
        gpu::MemoryReport {
            allocated: allocated_mb << 20,
            reserved: allocated_mb << 20,
            by_label: labels.iter().map(|(l, mb)| (l.to_string(), mb << 20, 1)).collect(),
        }
    }

    #[test]
    fn gpu_memory_is_logged_when_it_moves_or_the_buffers_change() {
        let a = MemoryKey::of(&report(480, &[("history a", 64), ("egui_texid_Managed(0)", 8)]));
        // Small movement, and egui's textures coming and going: same.
        let b = MemoryKey::of(&report(471, &[("history a", 64), ("egui_texid_Managed(40)", 2)]));
        assert!(!b.differs(&a));
        // 16 MB or more.
        assert!(MemoryKey::of(&report(496, &[("history a", 64)])).differs(&a));
        // A named buffer appears or goes, however little the total moved.
        assert!(MemoryKey::of(&report(481, &[("history a", 64), ("3d layer", 12)])).differs(&a));
        // 5% of a small total, if that is 8 MB.
        let small = MemoryKey::of(&report(100, &[]));
        assert!(MemoryKey::of(&report(109, &[])).differs(&small));
        assert!(!MemoryKey::of(&report(106, &[])).differs(&small));
        let tiny = MemoryKey::of(&report(20, &[]));
        assert!(!MemoryKey::of(&report(23, &[])).differs(&tiny));
    }
}

/// `REMODEL_COST_DUMP=FILE` (with `--perf-log`, for the GPU timestamps; a
/// measurement, docs/play.md "Surround cost"): every frame's GPU time of the
/// surround pass alone (`surround MS`) and of the whole frame (`frame MS`),
/// appended to FILE as the results come in, for percentiles that the
/// status line's mean and maximum do not give. Nothing happens without the
/// variable.
mod cost_dump {
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};

    struct Slot {
        qs: wgpu::QuerySet,
        resolve: wgpu::Buffer,
        read: wgpu::Buffer,
        ready: Option<Arc<AtomicBool>>,
        /// The sub-step marks written so far (names; timestamp i+1 follows mark i).
        names: Vec<&'static str>,
    }
    struct State {
        out: std::fs::File,
        slots: Vec<Slot>,
        next: usize,
        open: Option<usize>,
    }
    static STATE: OnceLock<Option<Mutex<State>>> = OnceLock::new();

    fn state(device: &wgpu::Device) -> Option<&'static Mutex<State>> {
        STATE
            .get_or_init(|| {
                let path = std::env::var("REMODEL_COST_DUMP").ok()?;
                if !device.features().contains(crate::gputime::features()) {
                    return None;
                }
                let out = std::fs::OpenOptions::new().create(true).append(true).open(path).ok()?;
                let slots = (0..8)
                    .map(|_| Slot {
                        qs: device.create_query_set(&wgpu::QuerySetDescriptor {
                            label: Some("cost"),
                            ty: wgpu::QueryType::Timestamp,
                            count: 16,
                        }),
                        resolve: device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some("cost"),
                            size: 128,
                            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                            mapped_at_creation: false,
                        }),
                        read: device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some("cost"),
                            size: 128,
                            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                            mapped_at_creation: false,
                        }),
                        ready: None,
                        names: Vec::new(),
                    })
                    .collect();
                Some(Mutex::new(State { out, slots, next: 0, open: None }))
            })
            .as_ref()
    }

    pub fn begin(device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder) -> Option<usize> {
        let mut st = state(device)?.lock().unwrap();
        PERIOD.get_or_init(|| queue.get_timestamp_period());
        let i = st.next;
        if st.slots[i].ready.is_some() {
            return None;
        }
        st.next = (i + 1) % st.slots.len();
        enc.write_timestamp(&st.slots[i].qs, 0);
        st.slots[i].names.clear();
        st.open = Some(i);
        Some(i)
    }

    pub fn end(enc: &mut wgpu::CommandEncoder, slot: Option<usize>) {
        let (Some(i), Some(Some(m))) = (slot, STATE.get()) else { return };
        let st = m.lock().unwrap();
        let s = &st.slots[i];
        let n = s.names.len() as u32 + 1;
        enc.write_timestamp(&s.qs, n);
        enc.resolve_query_set(&s.qs, 0..n + 1, &s.resolve, 0);
        enc.copy_buffer_to_buffer(&s.resolve, 0, &s.read, 0, 8 * (n as u64 + 1));
    }

    /// A sub-step boundary inside the surround pass: the time since the last
    /// mark is `name`'s (the last interval, to `end`, is `main`). Outside a
    /// render pass only.
    pub fn mark(enc: &mut wgpu::CommandEncoder, name: &'static str) {
        let Some(Some(m)) = STATE.get() else { return };
        let mut st = m.lock().unwrap();
        let Some(i) = st.open else { return };
        let s = &mut st.slots[i];
        if s.names.len() >= 12 {
            return;
        }
        let n = s.names.len() as u32 + 1;
        enc.write_timestamp(&s.qs, n);
        s.names.push(name);
    }

    /// After the submit: ask for the result, read the ones that are in.
    pub fn after_submit(device: &wgpu::Device) {
        let Some(Some(m)) = STATE.get() else { return };
        let mut st = m.lock().unwrap();
        if let Some(i) = st.open.take() {
            let flag = Arc::new(AtomicBool::new(false));
            let f = flag.clone();
            st.slots[i].read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                if r.is_ok() {
                    f.store(true, Ordering::Release);
                }
            });
            st.slots[i].ready = Some(flag);
        }
        let _ = device.poll(wgpu::PollType::Poll);
        let st = &mut *st;
        for s in &mut st.slots {
            let Some(flag) = &s.ready else { continue };
            if !flag.load(Ordering::Acquire) {
                continue;
            }
            let ticks = {
                let v = s.read.slice(..).get_mapped_range().expect("mapped");
                let n = s.names.len() + 1;
                let t = |k: usize| u64::from_le_bytes(v[8 * k..8 * k + 8].try_into().unwrap());
                let mut parts: Vec<(&'static str, u64)> =
                    (0..n).map(|k| (s.names.get(k).copied().unwrap_or("main"), t(k + 1).saturating_sub(t(k)))).collect();
                parts.push(("surround", t(n).saturating_sub(t(0))));
                parts
            };
            s.read.unmap();
            s.ready = None;
            PENDING.lock().unwrap().push(ticks);
        }
    }
    static PENDING: Mutex<Vec<Vec<(&'static str, u64)>>> = Mutex::new(Vec::new());

    /// The whole frames' results (GPU ms) and the surround ticks that came in.
    pub fn whole(device: &wgpu::Device, gpu: &[f32]) {
        let Some(m) = state(device) else { return };
        let mut st = m.lock().unwrap();
        let period = *PERIOD.get().unwrap_or(&1.0);
        for parts in PENDING.lock().unwrap().drain(..) {
            for (name, t) in parts {
                let key = if name == "surround" { "surround".to_string() } else { format!("s.{name}") };
                let _ = writeln!(st.out, "{key} {:.4}", t as f64 * period as f64 / 1e6);
            }
        }
        for ms in gpu {
            let _ = writeln!(st.out, "frame {ms:.4}");
        }
    }
    pub static PERIOD: OnceLock<f32> = OnceLock::new();
}

/// A sub-step mark of the surround pass for the cost dump (measurement).
pub fn cost_mark(enc: &mut wgpu::CommandEncoder, name: &'static str) {
    cost_dump::mark(enc, name);
}
