//! The screen filters and the picture menu's before/after wipe, both drawn
//! over a finished frame (docs/enhancements.md, "Screen filters").
//!
//! A filter takes the composed frame from a kept texture (the compose pass
//! draws into it instead of the target when [`crate::Quality::filter`] is
//! not Off) and writes it to the target (`screen.wgsl`; the filters' values
//! are in `filter.rs`). The wipe copies part of a kept picture over the
//! target (`Renderer::wipe`): the player draws the paused frame once as the
//! arcade original into that picture, once as chosen into the target, and
//! shows the first on one side of a divider.

use crate::filter::{ScreenFilter, CORNER_PER_CURVE};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// A kept picture: its texture, for a size and format, and its view.
struct Kept {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// The CRT filters' line colours: one row for each of the game's lines.
const LINES_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
/// The smaller copies for the glow, in linear light.
const GLOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The game's lines.
const LINES: u32 = 384;
/// The bytes of the shader's `Params`.
const PARAMS: usize = 80;

/// The game's pixel grid in the picture (`model2::video::View`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grid {
    /// Output pixels to a game pixel.
    pub sx: f32,
    pub sy: f32,
    /// Game pixels a wide view adds at each side.
    pub pad: f32,
}

/// The filter's own time on the GPU: a ring of timestamp pairs around its
/// passes, read a few frames later without waiting.
struct Timing {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    state: Time,
}

enum Time {
    Free,
    /// Written into a frame's commands, which are submitted before the next
    /// frame is encoded.
    Recorded,
    Mapping(Arc<AtomicBool>),
}

/// Frames that can be waiting for their time.
const TIMINGS: usize = 4;

struct Timer {
    queue: wgpu::Queue,
    slots: Vec<Timing>,
    /// The times read and not taken yet, in milliseconds.
    done: Vec<f32>,
}

impl Timer {
    /// None where the device has no timestamps inside encoders.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Timer> {
        let want = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !device.features().contains(want) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("screen filter time"),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        let slots = (0..TIMINGS)
            .map(|_| Timing {
                set: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("screen filter time"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 2,
                }),
                resolve: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                read: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
                state: Time::Free,
            })
            .collect();
        Some(Timer { queue: queue.clone(), slots, done: Vec::new() })
    }

    /// Read what is ready, and give the slot for this frame's passes.
    fn next(&mut self, device: &wgpu::Device) -> Option<usize> {
        for s in &mut self.slots {
            if matches!(s.state, Time::Recorded) {
                let ready = Arc::new(AtomicBool::new(false));
                let flag = ready.clone();
                s.read.slice(..).map_async(wgpu::MapMode::Read, move |r| flag.store(r.is_ok(), Ordering::Release));
                s.state = Time::Mapping(ready);
            }
        }
        let _ = device.poll(wgpu::PollType::Poll);
        let period = self.queue.get_timestamp_period() as f64 / 1e6;
        for s in &mut self.slots {
            if !matches!(&s.state, Time::Mapping(ready) if ready.load(Ordering::Acquire)) {
                continue;
            }
            if let Ok(v) = s.read.slice(..).get_mapped_range() {
                let at = |i: usize| u64::from_le_bytes(v[i * 8..i * 8 + 8].try_into().expect("eight bytes"));
                self.done.push((at(1).saturating_sub(at(0)) as f64 * period) as f32);
            }
            s.read.unmap();
            s.state = Time::Free;
        }
        // (Nobody takes them: keep the last few.)
        let over = self.done.len().saturating_sub(16);
        self.done.drain(..over);
        self.slots.iter().position(|s| matches!(s.state, Time::Free))
    }
}

/// Where a pass draws.
struct Into<'a> {
    label: &'static str,
    view: &'a wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    /// Part of the target only: x, y, width, height.
    viewport: Option<(u32, u32, u32, u32)>,
    scissor: Option<(u32, u32, u32, u32)>,
}

/// All of `view`, cleared.
fn whole(view: &wgpu::TextureView) -> Into<'_> {
    let load = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
    Into { label: "screen filter", view, load, viewport: None, scissor: None }
}

pub(crate) struct Screen {
    /// Draw over what `target` holds instead of clearing it first (a
    /// picture in part of a shared target).
    pub keep: bool,
    /// One source picture; and the CRT's, with its lines and glow copies.
    one: wgpu::BindGroupLayout,
    crt: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    shader: wgpu::ShaderModule,
    /// The pipelines made: entry point and target format.
    pipelines: Vec<(&'static str, wgpu::TextureFormat, wgpu::RenderPipeline)>,
    /// The compose pass's output for the filter to read, and the picture
    /// the wipe draws from.
    input: Option<Kept>,
    before: Option<Kept>,
    /// The CRT filters' lines, and the glow's copies at a quarter, an
    /// eighth, a sixteenth and a thirty-second.
    lines: Option<Kept>,
    glow: [Option<Kept>; 4],
    /// A 1x1 black stand-in for the glow's copies when there is no glow.
    none: Option<Kept>,
    timer: Option<Timer>,
}

impl Screen {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("screen filter"),
            source: wgpu::ShaderSource::Wgsl(include_str!("screen.wgsl").into()),
        });
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("screen filter"), entries })
        };
        let uniform = crate::uniform(0, wgpu::ShaderStages::FRAGMENT);
        let one = layout(&[uniform, crate::filterable(1), crate::sampler(2)]);
        let crt = layout(&[
            uniform,
            crate::filterable(1),
            crate::sampler(2),
            crate::filterable(3),
            crate::filterable(4),
            crate::filterable(5),
        ]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("screen filter"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Screen {
            keep: false,
            one,
            crt,
            sampler,
            shader,
            pipelines: Vec::new(),
            input: None,
            before: None,
            lines: None,
            glow: Default::default(),
            none: None,
            timer: Timer::new(device, queue),
        }
    }

    /// Drop the kept pictures (nothing has used them for a while).
    pub fn release(&mut self) {
        (self.input, self.before, self.lines, self.none) = (None, None, None, None);
        self.glow = Default::default();
    }

    fn pipeline(
        &mut self,
        device: &wgpu::Device,
        entry: &'static str,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        if let Some(p) = self.pipelines.iter().find(|p| p.0 == entry && p.1 == format) {
            return p.2.clone();
        }
        let bind = if entry == "fs_crt" { &self.crt } else { &self.one };
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("screen filter"),
            bind_group_layouts: &[Some(bind)],
            immediate_size: 0,
        });
        let pipeline = crate::pipes::build(
            device,
            "screen filter",
            &wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            },
        );
        self.pipelines.push((entry, format, pipeline.clone()));
        pipeline
    }

    fn kept(
        slot: &mut Option<Kept>,
        device: &wgpu::Device,
        w: u32,
        h: u32,
        format: wgpu::TextureFormat,
    ) -> wgpu::TextureView {
        let same = |k: &&Kept| k.texture.width() == w && k.texture.height() == h && k.texture.format() == format;
        if let Some(k) = slot.as_ref().filter(same) {
            return k.view.clone();
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("screen filter picture"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        *slot = Some(Kept { texture, view: view.clone() });
        view
    }

    /// The picture the compose pass draws into for [`Screen::encode`] to
    /// read: `w` x `h` in `format`.
    pub fn input(&mut self, device: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::TextureView {
        Self::kept(&mut self.input, device, w, h, format)
    }

    /// The picture a wipe draws from, for the caller to draw into: `w` x
    /// `h` in `format`.
    pub fn before(&mut self, device: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::TextureView {
        Self::kept(&mut self.before, device, w, h, format)
    }

    /// A bind group of the parameters and `textures` (bindings 1, 3, 4, 5).
    fn bind(&self, device: &wgpu::Device, params: &[u8; PARAMS], textures: &[&wgpu::TextureView]) -> wgpu::BindGroup {
        let buffer = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("screen filter params"),
                contents: params,
                usage: wgpu::BufferUsages::UNIFORM,
            },
        );
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
        ];
        for (binding, view) in [1, 3, 4, 5].into_iter().zip(textures) {
            entries.push(wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) });
        }
        let layout = if textures.len() > 1 { &self.crt } else { &self.one };
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("screen filter"), layout, entries: &entries })
    }

    fn pass(enc: &mut wgpu::CommandEncoder, into: Into, pipeline: &wgpu::RenderPipeline, bind: &wgpu::BindGroup) {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(into.label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: into.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: into.load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        if let Some((x, y, w, h)) = into.viewport {
            pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
        }
        if let Some((x, y, w, h)) = into.scissor {
            pass.set_scissor_rect(x, y, w, h);
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The GPU milliseconds of the filtered frames measured since the last
    /// call: none where the device has no timestamps.
    pub fn take_times(&mut self) -> Vec<f32> {
        self.timer.as_mut().map_or_else(Vec::new, |t| std::mem::take(&mut t.done))
    }

    /// Draw the input picture into `target` (a `size` picture at `origin`;
    /// the rest of `target` goes black) through `filter`, which is not Off.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        origin: (u32, u32),
        size: (u32, u32),
        filter: ScreenFilter,
        grid: Grid,
    ) {
        let slot = self.timer.as_mut().and_then(|t| t.next(device));
        if let (Some(t), Some(i)) = (&self.timer, slot) {
            enc.write_timestamp(&t.slots[i].set, 0);
        }
        self.passes(device, enc, target, format, origin, size, filter, grid);
        if let (Some(t), Some(i)) = (&mut self.timer, slot) {
            let s = &mut t.slots[i];
            enc.write_timestamp(&s.set, 1);
            enc.resolve_query_set(&s.set, 0..2, &s.resolve, 0);
            enc.copy_buffer_to_buffer(&s.resolve, 0, &s.read, 0, 16);
            s.state = Time::Recorded;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn passes(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        origin: (u32, u32),
        size: (u32, u32),
        filter: ScreenFilter,
        grid: Grid,
    ) {
        let Some(input) = self.input.as_ref().map(|k| k.view.clone()) else { return };
        let params = params(origin, size, filter, grid);
        let load = if self.keep { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) };
        let last = Into {
            label: "screen filter",
            view: target,
            load,
            viewport: Some((origin.0, origin.1, size.0, size.1)),
            scissor: None,
        };
        if filter.filter.tube().is_none() {
            // Game pixels.
            let bind = self.bind(device, &params, &[&input]);
            let pipeline = self.pipeline(device, "fs_pixels", format);
            return Self::pass(enc, last, &pipeline, &bind);
        }
        let lines = Self::kept(&mut self.lines, device, size.0, LINES, LINES_FORMAT);
        let bind = self.bind(device, &params, &[&input]);
        let pipeline = self.pipeline(device, "fs_lines", LINES_FORMAT);
        Self::pass(enc, whole(&lines), &pipeline, &bind);
        let (small, tiny) = if filter.glow > 0 {
            let mut from = input.clone();
            let mut views = Vec::new();
            for (i, part) in [4, 8, 16, 32].into_iter().enumerate() {
                let (w, h) = ((size.0 / part).max(1), (size.1 / part).max(1));
                let to = Self::kept(&mut self.glow[i], device, w, h, GLOW_FORMAT);
                let bind = self.bind(device, &params, &[&from]);
                let pipeline = self.pipeline(device, if i == 0 { "fs_bright" } else { "fs_half" }, GLOW_FORMAT);
                Self::pass(enc, whole(&to), &pipeline, &bind);
                from = to.clone();
                views.push(to);
            }
            (views[1].clone(), views[3].clone())
        } else {
            let none = Self::kept(&mut self.none, device, 1, 1, GLOW_FORMAT);
            (none.clone(), none)
        };
        let bind = self.bind(device, &params, &[&input, &lines, &small, &tiny]);
        let pipeline = self.pipeline(device, "fs_crt", format);
        Self::pass(enc, last, &pipeline, &bind);
    }

    /// Copy the rectangle `rect` (x, y, width, height in pixels) of the
    /// `before` picture over the same place in `target`.
    pub fn wipe(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        rect: (u32, u32, u32, u32),
    ) {
        let Some((before, (w, h))) =
            self.before.as_ref().map(|k| (k.view.clone(), (k.texture.width(), k.texture.height())))
        else {
            return;
        };
        let (x, y) = (rect.0.min(w), rect.1.min(h));
        let (rw, rh) = (rect.2.min(w - x), rect.3.min(h - y));
        if rw == 0 || rh == 0 {
            return;
        }
        let bind = self.bind(device, &[0; PARAMS], &[&before]);
        let pipeline = self.pipeline(device, "fs_copy", format);
        let into = Into {
            label: "wipe",
            view: target,
            load: wgpu::LoadOp::Load,
            viewport: None,
            scissor: Some((x, y, rw, rh)),
        };
        Self::pass(enc, into, &pipeline, &bind);
    }
}

/// The shader's `Params` for a picture.
fn params(origin: (u32, u32), size: (u32, u32), f: ScreenFilter, grid: Grid) -> [u8; PARAMS] {
    let tube = f.filter.tube();
    let of = |get: fn(&crate::filter::Tube) -> f32| tube.map_or(0.0, get);
    let curve = f.curve.min(100) as f32 / 100.0;
    let floats = [
        size.0 as f32,
        size.1 as f32,
        origin.0 as f32,
        origin.1 as f32,
        grid.sx,
        grid.sy,
        grid.pad,
        f.scanlines.min(100) as f32 / 100.0,
        of(|t| t.width),
        of(|t| t.soften),
        curve,
        of(|t| t.corner) + CORNER_PER_CURVE * curve,
        of(|t| t.vignette),
        f.glow.min(100) as f32 / 100.0,
        of(|t| t.mask_strength),
    ];
    let words = [f.mask as u32, tube.map_or(1, |t| t.mask_size)];
    let mut out = [0; PARAMS];
    let all = floats.iter().map(|v| v.to_le_bytes()).chain(words.iter().map(|v| v.to_le_bytes()));
    for (to, from) in out.chunks_mut(4).zip(all) {
        to.copy_from_slice(&from);
    }
    out
}

#[cfg(test)]
#[path = "screen_tests.rs"]
mod tests;
