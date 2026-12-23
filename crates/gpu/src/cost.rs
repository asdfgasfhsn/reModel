//! Measuring what frames cost, with no window, for `remodel frame-cost` and
//! the player's `--perf-check`.
//!
//! [`run`]: what each frame of a scripted run costs: the game's emulation, the wait for the geometrizer, the copy for
//! the draw thread, the draw on the CPU and the GPU's own time, as the
//! player does them but one after another and as fast as they go. Says where
//! a run's worst frames are and what they were (a pipeline built, code
//! translated), how the cost differs from one part of the game to another,
//! and how often the game itself draws a new picture (docs/play.md, "What a
//! frame costs").
//!
//! [`sweep`]: the same few frames at each picture setting, and what the
//! pipelines of each take to build.

use crate::{Filter, Quality, RenderRes, ScreenFilter, Shading, TexFilter};
use model2::input::InputScript;
use model2::video::View;
use romset::RomSet;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub struct Options {
    pub frames: u64,
    /// Draw frames only from here (the ones before are only emulated).
    pub from: u64,
    /// Frames to a line of the table.
    pub block: u64,
    /// The sizes to draw (height; the view's own otherwise).
    pub quality: crate::Quality,
    pub view: View,
    pub look: Option<model2::look::Look>,
    /// Draws of each frame (more than one: the repeats a fast display adds).
    pub draws: u32,
    /// Build pipelines ahead, as the player does (`warm=off`: not).
    pub warm: bool,
    /// Hash the picture of every this many frames (0: none), to compare two
    /// builds: the hash at the end covers them all.
    pub hash: u64,
    /// Every frame's numbers, as CSV.
    pub csv: Option<PathBuf>,
}

/// The command's `key=value` arguments.
pub fn options(
    args: &[String],
    spec: &str,
    view: Option<View>,
    roms: &RomSet,
) -> Result<(InputScript, Options), String> {
    let script = InputScript::parse(spec, &roms.game.controls).map_err(|e| format!("--input: {e}"))?;
    let frames = args.get(1).and_then(|s| s.parse().ok()).ok_or("frame-cost wants a number of frames")?;
    let view = view.unwrap_or_else(|| View::new(1080, 16.0 / 9.0, model2::video::Hud::Edges));
    let mut out = Options {
        frames,
        from: 0,
        block: 600,
        quality: crate::Quality::default(),
        view: view.with_hud_windows(roms.game.hud_windows, roms.game.hud_element_windows),
        look: None,
        draws: 1,
        warm: true,
        hash: 0,
        csv: None,
    };
    for a in &args[2..] {
        let (k, v) = a.split_once('=').ok_or_else(|| format!("{a}: key=value is wanted"))?;
        let bad = || format!("bad {k}: {v}");
        let n = || v.parse::<u64>().map_err(|_| bad());
        let q = &mut out.quality;
        match k {
            "from" => out.from = n()?,
            "block" => out.block = n()?.max(1),
            "draws" => out.draws = n()?.clamp(1, 100) as u32,
            "warm" => out.warm = v == "on",
            "hash" => out.hash = n()?,
            "csv" => out.csv = Some(v.into()),
            "aa" => q.msaa = n()? as u32,
            "temporal" => q.temporal = n()?.min(100) as u8,
            "render" => q.render = crate::RenderRes::parse(v).ok_or_else(bad)?,
            "depth" => q.depth = v == "on",
            "bloom" => q.bloom = n()?.min(100) as u8,
            "shader" => q.filter = crate::ScreenFilter::of(crate::Filter::parse(v).ok_or_else(bad)?),
            "shading" => {
                q.shading = match v {
                    "flat" => crate::Shading::Flat,
                    "vertex" => crate::Shading::Vertex,
                    "pixel" => crate::Shading::Pixel,
                    _ => return Err(bad()),
                }
            }
            "look" if v == "comic" => out.look = Some(model2::look::Look::comic()),
            "tex" => q.tex_filter = crate::TexFilter::parse(v).ok_or_else(bad)?,
            _ => return Err(format!("frame-cost has no {k}=")),
        }
    }
    Ok((script, out))
}

/// One frame, in milliseconds.
#[derive(Clone, Copy, Default)]
struct Cost {
    emulate: f32,
    geo: f32,
    capture: f32,
    draw: f32,
    gpu: f32,
    /// Of all its draws together (`draws=`).
    gpu_all: f32,
    /// Polygons' words in the raster stream, and whether it is a new picture.
    words: u32,
    fresh: bool,
    /// Pipelines built in the draw and their time; i960 blocks installed.
    pipes: u32,
    pipe_ms: f32,
    blocks: u32,
    /// Render RAM changed (its 7 MB copied and uploaded again).
    ram: bool,
}

impl Cost {
    fn total(&self) -> f32 {
        // The player draws beside the emulation: a frame costs the busier.
        (self.emulate + self.geo + self.capture).max(self.draw)
    }
}

/// The GPU's time for a frame, from the timestamps the renderer writes into
/// the frame's own commands ([`crate::Renderer::set_marks`]).
struct Timer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
}

impl Timer {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame cost"),
                size: 32,
                usage,
                mapped_at_creation: false,
            })
        };
        Timer {
            device: device.clone(),
            queue: queue.clone(),
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("frame cost"),
                ty: wgpu::QueryType::Timestamp,
                count: 4,
            }),
            resolve: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
        }
    }

    /// Ask for the timestamps the frame just drawn wrote.
    fn resolve(&self) {
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.resolve_query_set(&self.set, 0..4, &self.resolve, 0);
        enc.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, 32);
        self.queue.submit([enc.finish()]);
    }

    /// The frame's milliseconds on the GPU, and of them the 3D layer's and
    /// those of the passes over it (waits for the GPU).
    fn read(&self) -> [f32; 3] {
        self.read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        let ms = match self.read.slice(..).get_mapped_range() {
            Ok(v) => {
                let at = |i: usize| u64::from_le_bytes(v[i * 8..i * 8 + 8].try_into().unwrap());
                let per = self.queue.get_timestamp_period() as f64 / 1e6;
                let ms = |a: usize, b: usize| (at(b).saturating_sub(at(a)) as f64 * per) as f32;
                [ms(0, 1), ms(0, 2), ms(2, 3)]
            }
            Err(_) => [0.0; 3],
        };
        self.read.unmap();
        ms
    }
}

/// A renderer with timestamp queries if the GPU has them.
fn renderer() -> Result<(crate::Renderer, Option<Timer>), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .map_err(|e| format!("no GPU adapter: {e}"))?;
    let want = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    let timing = if adapter.features().contains(want) { want } else { wgpu::Features::empty() };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("remodel"),
        required_limits: crate::limits(&adapter),
        required_features: crate::features(&adapter) | timing,
        ..Default::default()
    }))
    .map_err(|e| e.to_string())?;
    let name = crate::adapter_name(&adapter);
    let timer = (!timing.is_empty()).then(|| Timer::new(&device, &queue));
    let mut r = crate::Renderer::from_device(device, queue, name);
    r.set_max_msaa(crate::max_msaa(&adapter));
    r.set_max_anisotropy(crate::max_anisotropy(&adapter));
    r.set_temporal_supported(crate::temporal_supported(&adapter));
    r.set_marks(timer.as_ref().map(|t| t.set.clone()));
    Ok((r, timer))
}

fn fnv(words: &[u32]) -> u64 {
    words.iter().fold(0xcbf2_9ce4_8422_2325, |h, w| (h ^ *w as u64).wrapping_mul(0x100_0000_01b3))
}

/// The hash of what `t` holds, read back.
fn picture_hash(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> u64 {
    let stride = (t.width() * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let read = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("picture"),
        size: u64::from(stride) * u64::from(t.height()),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &read,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
        },
        t.size(),
    );
    queue.submit([enc.finish()]);
    read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
    read.slice(..).get_mapped_range().map_or(0, |v| {
        let words: Vec<u32> = v.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
        fnv(&words)
    })
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1e3
}

pub fn run(roms: &RomSet, m: &mut model2::Machine, script: &InputScript, o: &Options) -> Result<(), String> {
    let t = Instant::now();
    let (mut r, timer) = renderer()?;
    let quality = r.set_quality(o.quality);
    r.set_look(o.look.clone().map(std::sync::Arc::new));
    r.set_light_rules(&roms.game.shading, model2::light::window_mask(roms.game.hud_windows));
    println!("gpu           {} (ready in {:.0} ms)", r.adapter(), ms(t.elapsed()));
    println!(
        "view          {}x{}, {} draw{} a frame; {quality:?}",
        o.view.width,
        o.view.height,
        o.draws,
        if o.draws == 1 { "" } else { "s" }
    );
    if timer.is_none() {
        println!("gpu time      not available (no timestamp queries)");
    }
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let target = r.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("frame cost"),
        size: wgpu::Extent3d { width: o.view.width as u32, height: o.view.height as u32, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let picture = target;
    let target = picture.create_view(&Default::default());
    let mut pictures = 0xcbf2_9ce4_8422_2325u64;
    // As the player has it.
    m.bus.geo.set_keep_last(true);
    m.bus.geo.set_light(quality.shading != crate::Shading::Flat);
    m.bus.geo.set_smooth(quality.temporal > 0);
    let mut frame = crate::BoardFrame::default();
    let mut costs: Vec<(u64, Cost)> = Vec::new();
    let (mut stream, mut blocks) = (0u64, 0u64);
    script.apply(m.frames, &mut m.bus);
    while m.frames < o.frames {
        let mut c = Cost::default();
        let waited = m.bus.geo.waited;
        let versions = m.bus.video_ram_versions();
        let t = Instant::now();
        m.run_slice(u64::MAX).map_err(|s| format!("stopped: {s:?}"))?;
        let inside = m.bus.geo.waited - waited;
        c.emulate = ms(t.elapsed().saturating_sub(inside));
        let t = Instant::now();
        m.bus.geo.sync();
        c.geo = ms(t.elapsed() + inside);
        m.bus.uart_log.clear();
        let n = m.jit_stats().map_or(0, |j| j.blocks);
        c.blocks = (n - std::mem::replace(&mut blocks, n)) as u32;
        if m.frames >= o.from {
            let t = Instant::now();
            frame.capture(&mut m.bus, false);
            c.capture = ms(t.elapsed());
            c.words = frame.stream().len() as u32;
            let h = fnv(frame.stream());
            c.fresh = std::mem::replace(&mut stream, h) != h;
            c.ram = m.bus.video_ram_versions().0 != versions.0;
            for _ in 0..o.draws {
                let t = Instant::now();
                // Before every draw, as the player does.
                if o.warm {
                    r.warm();
                }
                r.present_board(&frame, None, None, &o.view, &target, format, (0, 0));
                let took = t.elapsed();
                for b in crate::pipes::since(t) {
                    c.pipes += 1;
                    c.pipe_ms += ms(b.took);
                }
                c.draw = c.draw.max(ms(took));
                match &timer {
                    Some(t) => {
                        t.resolve();
                        let v = t.read()[0];
                        c.gpu = c.gpu.max(v);
                        c.gpu_all += v;
                    }
                    None => {
                        let _ = r.device().poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
                    }
                }
            }
            if o.hash > 0 && m.frames.is_multiple_of(o.hash) {
                pictures = (pictures ^ picture_hash(r.device(), r.queue(), &picture)).wrapping_mul(0x100_0000_01b3);
            }
            costs.push((m.frames, c));
        }
        script.apply(m.frames, &mut m.bus);
    }
    report(&costs, o);
    if o.draws > 1 && !costs.is_empty() {
        let mut all: Vec<_> = costs.iter().map(|(_, c)| c.gpu_all).collect();
        all.sort_by(f32::total_cmp);
        println!(
            "repeats       the GPU's time for all {} draws of a frame: median {:.2} ms, worst {:.2}",
            o.draws,
            all[all.len() / 2],
            all[all.len() - 1]
        );
    }
    if let Some(path) = &o.csv {
        let mut s = String::from("frame,emulate,geo,capture,draw,gpu,words,new,pipelines,pipeline_ms,blocks,ram\n");
        for (f, c) in &costs {
            let _ = writeln!(
                s,
                "{f},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{:.2},{},{}",
                c.emulate,
                c.geo,
                c.capture,
                c.draw,
                c.gpu,
                c.words,
                c.fresh as u8,
                c.pipes,
                c.pipe_ms,
                c.blocks,
                c.ram as u8
            );
        }
        std::fs::write(path, s).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if o.hash > 0 {
        println!("pictures      {pictures:016x} (every {} frames)", o.hash);
    }
    println!("state hash    {:016x}", m.bus.state_hash());
    Ok(())
}

/// Median, 99th percentile and worst of `f` over `v`.
fn spread(v: &[(u64, Cost)], f: impl Fn(&Cost) -> f32) -> String {
    let mut x: Vec<f32> = v.iter().map(|(_, c)| f(c)).collect();
    x.sort_by(f32::total_cmp);
    let at = |p: f64| x[((x.len() - 1) as f64 * p).round() as usize];
    format!("{:5.2} {:5.2} {:6.2}", at(0.5), at(0.99), at(1.0))
}

fn report(costs: &[(u64, Cost)], o: &Options) {
    println!("ms: median, p99, worst of each; new: frames with new polygons; words: of the polygon list");
    println!("frames         emulate              geometrizer          draw (CPU)           GPU                   new   words");
    for block in costs.chunks(o.block.max(1) as usize).chain([costs]) {
        let Some((first, _)) = block.first() else { continue };
        let n = block.len() as f64;
        println!(
            "{first:6}-{:<6}  {}  {}  {}  {}  {:3.0}%  {:6.0}",
            block[block.len() - 1].0,
            spread(block, |c| c.emulate),
            spread(block, |c| c.geo),
            spread(block, |c| c.draw),
            spread(block, |c| c.gpu),
            block.iter().filter(|(_, c)| c.fresh).count() as f64 * 100.0 / n,
            block.iter().map(|(_, c)| c.words as f64).sum::<f64>() / n,
        );
    }
    let mut worst: Vec<&(u64, Cost)> = costs.iter().collect();
    worst.sort_by(|a, b| b.1.total().max(b.1.gpu).total_cmp(&a.1.total().max(a.1.gpu)));
    for (f, c) in worst.iter().take(12) {
        println!(
            "worst         frame {f}: emulate {:.2}, geometrizer {:.2}, capture {:.2}, draw {:.2} ({} pipelines, {:.2} ms), GPU {:.2}; {} blocks translated{}",
            c.emulate,
            c.geo,
            c.capture,
            c.draw,
            c.pipes,
            c.pipe_ms,
            c.gpu,
            c.blocks,
            if c.ram { ", video RAM changed" } else { "" }
        );
    }
    let built: Vec<_> = costs.iter().filter(|(_, c)| c.pipes > 0).collect();
    println!(
        "pipelines     {} built, {:.1} ms, in frames {:?}",
        built.iter().map(|(_, c)| c.pipes).sum::<u32>(),
        built.iter().map(|(_, c)| c.pipe_ms).sum::<f32>(),
        built.iter().map(|(f, _)| *f).collect::<Vec<_>>()
    );
}

/// The middle value.
fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// The picture settings [`sweep`] goes through: a name, the output's
/// height (16:9), and the quality.
fn sweep_settings() -> Vec<(&'static str, usize, Quality, bool)> {
    let q = Quality::default();
    let at = |render| Quality { render, ..q };
    let filtered = |q, f| Quality { filter: ScreenFilter::of(f), ..q };
    let sharp = Quality { msaa: 4, tex_filter: TexFilter::Mip, ..q };
    let modern = Quality { temporal: 100, depth: true, shading: Shading::Vertex, ..sharp };
    vec![
        ("default", 1080, q, false),
        ("default", 720, q, false),
        ("default", 1440, q, false),
        ("default", 2160, q, false),
        ("3D at 75%", 1080, at(RenderRes::Percent(75)), false),
        ("3D at 50%", 1080, at(RenderRes::Percent(50)), false),
        ("3D at board x2", 1080, at(RenderRes::Board(2)), false),
        ("3D at board x1", 1080, at(RenderRes::Board(1)), false),
        ("sharp", 1080, sharp, false),
        ("Arcade CRT", 1080, filtered(sharp, Filter::ArcadeCrt), false),
        ("Arcade CRT", 1440, filtered(sharp, Filter::ArcadeCrt), false),
        ("Studio CRT", 1080, filtered(sharp, Filter::StudioCrt), false),
        ("Lines only", 1080, filtered(sharp, Filter::Lines), false),
        ("Game pixels", 1080, filtered(sharp, Filter::Pixels), false),
        ("comic", 1080, Quality { shading: Shading::Vertex, ..sharp }, true),
        ("smooth modern", 1080, modern, false),
        ("smooth modern, 3D at 67%", 1080, Quality { temporal: 67, ..modern }, false),
    ]
}

/// The frames of a sweep, and how far apart.
const SWEEP_FRAMES: usize = 24;
const SWEEP_STEP: u64 = 25;
/// The longest one setting may take: a slow GPU draws fewer frames.
const SWEEP_LIMIT: Duration = Duration::from_secs(4);

/// The same frames of a game (from game frame `from`) drawn at each
/// setting: the GPU's time, the CPU's, and the pipelines' builds with
/// shaders no driver cache knows and again with ones it has just seen.
/// Every line goes to `out`.
pub fn sweep(
    roms: &RomSet,
    m: &mut model2::Machine,
    script: &InputScript,
    from: u64,
    out: &mut dyn FnMut(&str),
) -> Result<(), String> {
    m.bus.geo.set_keep_last(true);
    m.bus.geo.set_light(true);
    m.bus.geo.set_smooth(true);
    let mut frames = Vec::new();
    script.apply(m.frames, &mut m.bus);
    while frames.len() < SWEEP_FRAMES {
        m.run_slice(u64::MAX).map_err(|s| format!("stopped: {s:?}"))?;
        m.bus.uart_log.clear();
        if m.frames >= from && (m.frames - from).is_multiple_of(SWEEP_STEP) {
            m.bus.geo.sync();
            let mut f = crate::BoardFrame::default();
            f.capture(&mut m.bus, false);
            frames.push(f);
        }
        script.apply(m.frames, &mut m.bus);
    }
    out(&format!(
        "game          {}, {} frames from frame {from}, {SWEEP_STEP} apart; the 3D is drawn anew for each",
        roms.game.id,
        frames.len()
    ));
    // Cold and warm: shaders with a number in them no run has used.
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u32)
        | 1;
    let build = |nonce: u32, q: Quality, look: bool| -> Result<(u32, Duration, Duration), String> {
        crate::pipes::NONCE.store(nonce, std::sync::atomic::Ordering::Relaxed);
        let made = renderer();
        let (mut r, _) = made?;
        r.set_quality(q);
        r.set_look(look.then(|| std::sync::Arc::new(model2::look::Look::comic())));
        let t = Instant::now();
        for k in r.wanted() {
            r.pipes.get(k);
        }
        let built = crate::pipes::since(t);
        let longest = built.iter().map(|b| b.took).max().unwrap_or_default();
        Ok((built.len() as u32, built.iter().map(|b| b.took).sum(), longest))
    };
    let mut said = false;
    for (i, (name, height, quality, look)) in sweep_settings().into_iter().enumerate() {
        let nonce = nonce.wrapping_add(2 * i as u32);
        // One build of each kind is enough: the output's size changes no
        // pipeline.
        let pipelines = if height == 1080 && quality.render == RenderRes::Screen {
            let cold = build(nonce, quality, look)?;
            let warm = build(nonce, quality, look)?;
            crate::pipes::NONCE.store(0, std::sync::atomic::Ordering::Relaxed);
            format!(
                "; {} pipelines: new {:.0} ms (longest {:.0}), known to the driver {:.1} ms",
                cold.0,
                ms(cold.1),
                ms(cold.2),
                ms(warm.1)
            )
        } else {
            String::new()
        };
        let (mut r, timer) = renderer()?;
        if !said {
            out(&format!(
                "gpu           {}; per-pass times {}",
                r.adapter(),
                if timer.is_some() { "from timestamps" } else { "not available: whole-frame times by the clock" }
            ));
            said = true;
        }
        r.set_light_rules(&roms.game.shading, model2::light::window_mask(roms.game.hud_windows));
        r.set_quality(quality);
        r.set_look(look.then(|| std::sync::Arc::new(model2::look::Look::comic())));
        let view = View::new(height, 16.0 / 9.0, model2::video::Hud::Edges)
            .with_hud_windows(roms.game.hud_windows, roms.game.hud_element_windows);
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let target = r.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("frame cost"),
            size: wgpu::Extent3d { width: view.width as u32, height: view.height as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let target = target.create_view(&Default::default());
        let wait = |r: &crate::Renderer| {
            let _ = r.device().poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        };
        // Not counted: the pipelines, and the first uploads.
        for f in frames.iter().take(2) {
            r.present_board(f, None, None, &view, &target, format, (0, 0));
            wait(&r);
        }
        let (mut draw, mut whole, mut gpu) = (Vec::new(), Vec::new(), Vec::new());
        let began = Instant::now();
        for f in &frames {
            let t = Instant::now();
            r.present_board(f, None, None, &view, &target, format, (0, 0));
            draw.push(ms(t.elapsed()));
            let submitted = Instant::now();
            if let Some(t) = &timer {
                t.resolve();
                gpu.push(t.read());
            } else {
                wait(&r);
            }
            whole.push(ms(submitted.elapsed()));
            if began.elapsed() > SWEEP_LIMIT {
                break;
            }
        }
        let most = |v: &[f32]| v.iter().copied().fold(0.0, f32::max);
        let of = |i: usize| gpu.iter().map(|g| g[i]).collect::<Vec<f32>>();
        let gpu_text = if gpu.is_empty() {
            format!("GPU {:.2} ms (most {:.2}) by the clock", median(whole.clone()), most(&whole))
        } else {
            let rest = gpu.iter().map(|g| g[0] - g[1] - g[2]).collect();
            format!(
                "GPU {:.2} ms (most {:.2}): 3D {:.2}, over it {:.2}, the picture {:.2}",
                median(of(0)),
                most(&of(0)),
                median(of(1)),
                median(of(2)),
                median(rest)
            )
        };
        out(&format!(
            "cost          {name} at {}x{}: {gpu_text}; CPU draw {:.2} ms (most {:.2}); {} frames{pipelines}",
            view.width,
            view.height,
            median(draw.clone()),
            most(&draw),
            draw.len()
        ));
    }
    Ok(())
}
