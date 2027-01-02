//! Photo mode's picture (docs/photo-mode.md): a board frame drawn from
//! geometry the caller posed (`model2::photo`), as one image or the sum of
//! several (motion blur), its depth as 1/z, then depth of field and a
//! colour look over it, the HUD laid back on top if wanted, and the
//! result brought down to the output's size (supersampling) with the
//! film's touches: chromatic aberration, grain, letterbox.
//!
//! The frame itself is drawn by the renderer's own passes
//! ([`Renderer::present_board`]) into images of the photo's size, with the
//! HUD and, if asked, the 2D background left out ([`Renderer::photo`]
//! sets `photo_hide` for them). Nothing here changes how other frames are
//! drawn.

use crate::temporal::AUX_FORMAT;
use crate::{BoardFrame, Renderer, FORMAT};
use model2::raster::{Placed, Poly};
use model2::video::View;
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;

const IZ_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const Z_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Depth of field's tiles (`photo.wgsl`'s `TILE`).
const TILE: u32 = 16;

/// The look laid over the picture. The default changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Depth of field: the distance in focus (the geometrizer's view
    /// units, along the view axis) and the blur of something infinitely
    /// far, as a fraction of the picture's height (0: none); bokeh, how
    /// much bright parts stand out in the blur (0 to 1).
    pub focus: f32,
    pub aperture: f32,
    pub bokeh: f32,
    /// Exposure in stops, contrast and saturation (1: as is), warmth and
    /// tint (-1 to 1, 0: as is), vignette (0 to 1).
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    pub tint: f32,
    pub vignette: f32,
    /// Film grain (0 to 1), chromatic aberration (0 to 1), and a letterbox
    /// opening's width over height (0: none).
    pub grain: f32,
    pub aberration: f32,
    pub letterbox: f32,
    /// Seeds the grain and the blur's sampling.
    pub seed: u32,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            focus: 1.0,
            aperture: 0.0,
            bokeh: 0.5,
            exposure: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            warmth: 0.0,
            tint: 0.0,
            vignette: 0.0,
            grain: 0.0,
            aberration: 0.0,
            letterbox: 0.0,
            seed: 1,
        }
    }
}

/// One image of the photo: geometry for the frame (a raster stream and
/// its texture point RAM) and its lighting side channel, if it has one.
pub struct Shot<'a> {
    pub stream: &'a [u32],
    /// The bits of z it drops (`model2::raster::Sources::z_low`).
    pub z_low: &'a [u8],
    pub points: &'a [u16],
    pub light: Option<Arc<model2::light::Frame>>,
}

/// What [`Renderer::catch`] caught.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GpuFault {
    /// The GPU ran out of memory.
    OutOfMemory,
    /// Any other error, with its description.
    Other(String),
}

/// Run `f` with GPU out-of-memory and other errors on `device` caught
/// instead of the device's panic: what went wrong, if anything (after
/// which `Renderer::photo_release` frees what a retry needs). Errors are
/// caught for this thread's calls only.
pub fn catch<T>(device: &wgpu::Device, f: impl FnOnce() -> T) -> Result<T, GpuFault> {
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    // A panic in `f` is a fault too (its scopes are popped either way).
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    let _ = device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
    let oom = pollster::block_on(memory.pop());
    let other = pollster::block_on(validation.pop());
    match (oom, other, out) {
        (Some(_), _, _) => Err(GpuFault::OutOfMemory),
        (None, Some(e), _) => Err(GpuFault::Other(e.to_string())),
        (None, None, Err(p)) => {
            // The panic hook has already printed the panic and a backtrace:
            // say that it was handled, so a log does not read as a crash.
            let text = panic_text(&*p);
            eprintln!(
                "gpu           recovered from the panic above ({text}): the draw is abandoned, the player goes on"
            );
            Err(GpuFault::Other(text))
        }
        (None, None, Ok(out)) => Ok(out),
    }
}

/// A panic's message.
pub fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".into())
}

/// Run `f` on `t`, and put `get`'s value back with `set` however `f`
/// ends, a panic included (which then goes on).
pub fn restoring<T, S, R>(t: &mut T, get: impl Fn(&T) -> S, set: impl Fn(&mut T, S), f: impl FnOnce(&mut T) -> R) -> R {
    let saved = get(t);
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(t)));
    set(t, saved);
    match out {
        Ok(r) => r,
        Err(p) => std::panic::resume_unwind(p),
    }
}

/// What [`Renderer::photo`] draws.
pub struct Request<'a> {
    /// The picture at the size it is drawn (supersampled: larger than the
    /// output).
    pub view: View,
    /// The images, averaged (motion blur); the last gives the depth.
    pub shots: &'a [Shot<'a>],
    /// Lay the frame's own HUD (tile HUD and HUD windows, as the game drew
    /// them, whatever the camera) over the picture.
    pub hud: bool,
    /// Leave the 2D background out (the backdrop colour instead).
    pub hide_base: bool,
    pub look: Look,
    /// Bloom's chain this many levels longer than in play (the picture is
    /// that many times twice the size), so its glow is as wide.
    pub bloom_levels: u32,
    /// The near plane for the posed geometry (view space z; 0: the game's).
    pub near: f32,
}

/// The passes' pipelines and the last picture's depth (for picking a
/// focus distance). The Model 2 renderer keeps one for its photos
/// ([`Renderer::photo`]); another board's renderer draws its picture and
/// depth its own way and hands them to the same passes
/// ([`Photo::depth`], [`Photo::post`]: `gpu::PhotoPasses`), so a photo
/// looks the same whichever board it is of.
pub struct Photo {
    device: wgpu::Device,
    queue: wgpu::Queue,
    depth: wgpu::RenderPipeline,
    depth_layout: wgpu::BindGroupLayout,
    accum: [wgpu::RenderPipeline; 2],
    accum_layout: wgpu::BindGroupLayout,
    tile: wgpu::RenderPipeline,
    tile_layout: wgpu::BindGroupLayout,
    post: [wgpu::RenderPipeline; 2],
    post_layout: wgpu::BindGroupLayout,
    finish: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    finish_layout: wgpu::BindGroupLayout,
    finish_module: wgpu::ShaderModule,
    /// The last picture's 1/z.
    pub iz: Option<wgpu::Texture>,
    /// The photo's own textures, kept between calls (the preview draws a
    /// photo every frame): one a label, made again if the size or format
    /// differs, dropped by `Renderer::photo_release`.
    kept: Vec<(&'static str, wgpu::Texture)>,
    /// The last photo's final pass (its output format, origin and size,
    /// pipeline and bindings): [`Renderer::photo_again`] draws it again.
    last: Option<LastPhoto>,
}

/// What [`Renderer::photo_again`] needs of the last photo drawn.
struct LastPhoto {
    format: wgpu::TextureFormat,
    origin: (u32, u32),
    out: (u32, u32),
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
}

/// The shader's parts: the text between lines that are `//// split`. A line
/// ending of `\r\n` (a Windows checkout) splits the same as `\n`, and the
/// parts keep their own line endings.
fn split_parts(src: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut at = 0;
    for line in src.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "//// split" {
            parts.push(&src[start..at]);
            start = at + line.len();
        }
        at += line.len();
    }
    parts.push(&src[start..]);
    parts
}

fn module(device: &wgpu::Device, part: usize) -> wgpu::ShaderModule {
    let src = include_str!("photo.wgsl");
    let parts = split_parts(src);
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("photo"),
        source: wgpu::ShaderSource::Wgsl(format!("{}{}", parts[0], parts[part]).into()),
    })
}

fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    crate::texture(binding)
}

#[allow(clippy::too_many_arguments)]
fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    vs: &str,
    fs: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    depth: bool,
) -> wgpu::RenderPipeline {
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("photo"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![0 => Float32x3];
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: 12,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &attributes,
    })];
    crate::pipes::build(
        device,
        "photo",
        &wgpu::RenderPipelineDescriptor {
            label: Some("photo"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(vs),
                compilation_options: Default::default(),
                buffers: if depth { &buffers } else { &[] },
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth.then(|| wgpu::DepthStencilState {
                format: Z_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        },
    )
}

impl Photo {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let layout = |label: &str, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        let all = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let depth_layout = layout("photo depth", &[crate::uniform(0, all)]);
        let accum_layout = layout("photo accum", &[crate::uniform(0, all), tex_entry(1)]);
        let tile_layout = layout("photo tile", &[crate::uniform(0, all), tex_entry(2)]);
        let post_layout = layout(
            "photo post",
            &[crate::uniform(0, all), tex_entry(1), tex_entry(2), tex_entry(3), tex_entry(4), tex_entry(5)],
        );
        let finish_layout = layout("photo finish", &[crate::uniform(0, all), tex_entry(1)]);
        let (m_depth, m_accum, m_post) = (module(device, 1), module(device, 2), module(device, 3));
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let add = Some(wgpu::BlendState { color: add, alpha: add });
        let both = |f: &dyn Fn(wgpu::TextureFormat) -> wgpu::RenderPipeline| [f(AUX_FORMAT), f(FORMAT)];
        Photo {
            device: device.clone(),
            queue: queue.clone(),
            depth: pipeline(device, &depth_layout, &m_depth, "vs_depth", "fs_depth", IZ_FORMAT, None, true),
            accum: both(&|f| pipeline(device, &accum_layout, &m_accum, "vs_full", "fs_accum", f, add, false)),
            tile: pipeline(device, &tile_layout, &m_post, "vs_full", "fs_tile", IZ_FORMAT, None, false),
            post: both(&|f| pipeline(device, &post_layout, &m_post, "vs_full", "fs_post", f, None, false)),
            finish: HashMap::new(),
            finish_module: module(device, 4),
            depth_layout,
            accum_layout,
            tile_layout,
            post_layout,
            finish_layout,
            iz: None,
            kept: Vec::new(),
            last: None,
        }
    }
}

/// `placed`'s polygons (of `polys`) as triangles of (x, y, 1/z) in output
/// pixels, each clipped to its window: what the depth pass draws. See-
/// through (checkerboard) polygons and shadows have no depth of their own.
pub(crate) fn depth_triangles(polys: &[Poly], placed: &[Placed]) -> Vec<f32> {
    let mut out = Vec::new();
    for p in placed {
        let poly = &polys[p.poly];
        if poly.checker || poly.shadow || p.points.len() < 3 {
            continue;
        }
        let mut pts: Vec<[f32; 3]> = p.points.iter().map(|v| [v.x, v.y, v.iz]).collect();
        let (x0, y0, x1, y1) = p.clip;
        for (axis, edge, keep_above) in [(0, x0, true), (0, x1, false), (1, y0, true), (1, y1, false)] {
            pts = clip(&pts, axis, edge, keep_above);
            if pts.len() < 3 {
                break;
            }
        }
        for i in 1..pts.len().saturating_sub(1) {
            for v in [pts[0], pts[i], pts[i + 1]] {
                out.extend(v);
            }
        }
    }
    out
}

/// One Sutherland-Hodgman step: the part of the polygon with coordinate
/// `axis` above (or below) `edge`, 1/z interpolated linearly (it is linear
/// in screen space).
pub(crate) fn clip(pts: &[[f32; 3]], axis: usize, edge: f32, keep_above: bool) -> Vec<[f32; 3]> {
    let inside = |p: &[f32; 3]| if keep_above { p[axis] >= edge } else { p[axis] <= edge };
    let mut out = Vec::with_capacity(pts.len() + 2);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if inside(&a) {
            out.push(a);
        }
        if inside(&a) != inside(&b) {
            let t = (edge - a[axis]) / (b[axis] - a[axis]);
            out.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

fn params(values: &[[u8; 4]]) -> Vec<u8> {
    values.iter().flatten().copied().collect()
}

impl Photo {
    /// The photo pass's texture `label`: the one kept from the last call
    /// if it is this size and format, else a new one (the old is dropped).
    pub fn texture(&mut self, label: &'static str, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
        let (w, h) = (w.max(1), h.max(1));
        if let Some((_, t)) = self.kept.iter().find(|(l, _)| *l == label) {
            if t.width() == w && t.height() == h && t.format() == format {
                return t.clone();
            }
        }
        self.kept.retain(|(l, _)| *l != label);
        let usage = if label == "photo depth test" {
            wgpu::TextureUsages::RENDER_ATTACHMENT
        } else {
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
        };
        let t = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        self.kept.push((label, t.clone()));
        t
    }

    /// Let go of the photo's textures, its depth and its last picture
    /// (made again at the next photo's size).
    pub fn release(&mut self) {
        self.kept.clear();
        self.iz = None;
        self.last = None;
    }

    /// Encode the depth pass: triangles of (x, y, 1/z) in the picture's
    /// pixels (`size`), the nearest kept, into `targets` (the 1/z image
    /// and its depth test).
    pub(crate) fn encode_depth(
        &self,
        enc: &mut wgpu::CommandEncoder,
        verts: &[f32],
        targets: &(wgpu::TextureView, wgpu::TextureView),
        size: (u32, u32),
    ) {
        let uniform = params(&[size.0 as f32, size.1 as f32, 0.0, 0.0].map(f32::to_le_bytes));
        let uniform = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("photo depth params"),
            contents: &uniform,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("photo depth"),
            layout: &self.depth_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let vbuf = (!verts.is_empty()).then(|| {
            let bytes: Vec<u8> = verts.iter().flat_map(|f| f.to_le_bytes()).collect();
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("photo depth vertices"),
                contents: &bytes,
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("photo depth"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.0,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.1,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        if let Some(vbuf) = &vbuf {
            pass.set_pipeline(&self.depth);
            pass.set_bind_group(0, &bind, &[]);
            pass.set_vertex_buffer(0, vbuf.slice(..));
            pass.draw(0..(verts.len() / 3) as u32, 0..1);
        }
    }

    /// The depth of a picture `w` by `h` drawn some other way than the
    /// Model 2 renderer's: triangles of (x, y, 1/z) in its pixels (see-
    /// through polygons left out), into the photo's 1/z image, which
    /// [`Photo::post`] then takes. Submits.
    pub fn depth(&mut self, verts: &[f32], w: u32, h: u32) -> wgpu::Texture {
        let iz = self.texture("photo depth", w, h, IZ_FORMAT);
        let zbuf = self.texture("photo depth test", w, h, Z_FORMAT);
        let targets = (iz.create_view(&Default::default()), zbuf.create_view(&Default::default()));
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.encode_depth(&mut enc, verts, &targets, (w, h));
        self.queue.submit([enc.finish()]);
        iz
    }

    /// Depth of field and the look over `scene` (the picture, `w` by `h`,
    /// with `iz` its 1/z from [`Photo::depth`]); the HUD (`hud`: the
    /// picture with it and without, where they differ) laid sharp over
    /// it; then the finish into `target` (`format`) at `origin`, `out`
    /// pixels: brought down to that size, aberration, grain, letterbox.
    /// `wide`: work in 16-bit floats (else 8 bits). Submits.
    #[allow(clippy::too_many_arguments)]
    pub fn post(
        &mut self,
        scene: &wgpu::TextureView,
        iz: wgpu::Texture,
        hud: Option<(&wgpu::TextureView, &wgpu::TextureView)>,
        look: &Look,
        (w, h): (u32, u32),
        wide: bool,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        origin: (u32, u32),
        out: (u32, u32),
    ) {
        let view_of = |t: &wgpu::Texture| t.create_view(&Default::default());
        let (hdr, wide) = if wide { (0, AUX_FORMAT) } else { (1, FORMAT) };
        let tiles = self.texture("photo tiles", w.div_ceil(TILE), h.div_ceil(TILE), IZ_FORMAT);
        let post = self.texture("photo post", w, h, wide);
        let (hud_view, hudless_view) = match hud {
            Some((a, b)) => (a.clone(), b.clone()),
            None => (scene.clone(), scene.clone()),
        };
        let fl = f32::to_le_bytes;
        let ul = u32::to_le_bytes;
        let post_params = params(&[
            fl(w as f32),
            fl(h as f32),
            fl(1.0 / look.focus.max(1e-6)),
            fl(look.aperture * h as f32),
            fl((look.aperture * 2.5).min(0.06) * h as f32),
            fl(look.bokeh),
            fl(2f32.powf(look.exposure)),
            fl(look.contrast),
            fl(look.saturation),
            fl(look.warmth),
            fl(look.tint),
            fl(look.vignette),
            ul(hud.is_some() as u32),
            ul(look.seed),
            fl(0.0),
            fl(0.0),
        ]);
        let post_params = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("photo post params"),
            contents: &post_params,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let iz_view = view_of(&iz);
        let tiles_view = view_of(&tiles);
        let tile_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("photo tile"),
            layout: &self.tile_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: post_params.as_entire_binding() },
                tex(2, &iz_view),
            ],
        });
        let post_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("photo post"),
            layout: &self.post_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: post_params.as_entire_binding() },
                tex(1, scene),
                tex(2, &iz_view),
                tex(3, &tiles_view),
                tex(4, &hud_view),
                tex(5, &hudless_view),
            ],
        });
        let n_side = (w as f32 / out.0.max(1) as f32).ceil().clamp(1.0, 8.0) as u32;
        let finish_params = params(&[
            fl(w as f32),
            fl(h as f32),
            fl(out.0 as f32),
            fl(out.1 as f32),
            fl(origin.0 as f32),
            fl(origin.1 as f32),
            fl(look.letterbox),
            fl(look.grain),
            fl(look.aberration),
            ul(n_side),
            ul(look.seed),
            fl(0.0),
        ]);
        let finish_params = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("photo finish params"),
            contents: &finish_params,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let post_view = view_of(&post);
        let finish_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("photo finish"),
            layout: &self.finish_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: finish_params.as_entire_binding() },
                tex(1, &post_view),
            ],
        });
        let (device, layout, module) = (&self.device, &self.finish_layout, &self.finish_module);
        let finish = self
            .finish
            .entry(format)
            .or_insert_with(|| pipeline(device, layout, module, "vs_full", "fs_finish", format, None, false))
            .clone();
        let mut enc = self.device.create_command_encoder(&Default::default());
        let full = |enc: &mut wgpu::CommandEncoder,
                    view: &wgpu::TextureView,
                    pipe: &wgpu::RenderPipeline,
                    bind: &wgpu::BindGroup,
                    clear: bool,
                    viewport: Option<(u32, u32, u32, u32)>| {
            let load = if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("photo"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            if let Some((x, y, w, h)) = viewport {
                pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
            }
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        };
        full(&mut enc, &tiles_view, &self.tile, &tile_bind, true, None);
        full(&mut enc, &post_view, &self.post[hdr], &post_bind, true, None);
        full(&mut enc, target, &finish, &finish_bind, true, Some((origin.0, origin.1, out.0, out.1)));
        self.queue.submit([enc.finish()]);
        self.iz = Some(iz);
        self.last = Some(LastPhoto { format, origin, out, pipeline: finish, bind: finish_bind });
    }

    /// Add `image` (a picture of [`Photo::texture`]'s or a renderer's,
    /// `weight` of it) into `sum` (motion blur's average, the size of
    /// `image`, of the format [`Photo::sum`] makes); `first` clears it
    /// before. `wide`: `sum` is 16-bit floats (else 8 bits). Submits.
    pub fn accumulate(&self, image: &wgpu::TextureView, sum: &wgpu::TextureView, weight: f32, first: bool, wide: bool) {
        let u = params(&[weight, 0.0, 0.0, 0.0].map(f32::to_le_bytes));
        let u = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("photo accum params"),
            contents: &u,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("photo accum"),
            layout: &self.accum_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(image) },
            ],
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let load = if first { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("photo accum"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: sum,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.accum[if wide { 0 } else { 1 }]);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([enc.finish()]);
    }

    /// Motion blur's sum for a picture `w` by `h` ([`Photo::accumulate`]):
    /// kept as the photo's other textures are. `wide`: 16-bit floats.
    pub fn sum(&mut self, w: u32, h: u32, wide: bool) -> wgpu::Texture {
        self.texture("photo sum", w, h, if wide { AUX_FORMAT } else { FORMAT })
    }

    /// Draw the last photo into `target` again, as [`Photo::post`] last
    /// did (its final pass only, from the picture it kept): for a window
    /// that shows the same photo while only what is over it changes. False,
    /// drawing nothing, if there is none for this format, origin and size.
    pub fn again(
        &mut self,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        origin: (u32, u32),
        out: (u32, u32),
    ) -> bool {
        let Some(last) = self.last.as_ref() else { return false };
        if (last.format, last.origin, last.out) != (format, origin, out) {
            return false;
        }
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("photo again"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_viewport(origin.0 as f32, origin.1 as f32, out.0 as f32, out.1 as f32, 0.0, 1.0);
            pass.set_pipeline(&last.pipeline);
            pass.set_bind_group(0, &last.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([enc.finish()]);
        true
    }

    /// The last photo's 1/z at pixel (`x`, `y`) of its supersampled
    /// picture, if one was drawn there (0: nothing, or infinitely far).
    /// Blocks: native only.
    pub fn iz_at(&self, x: u32, y: u32) -> Option<f32> {
        // A fault (or a lost device) is no answer, not a panic.
        catch(&self.device, || self.iz_read(x, y)).ok().flatten()
    }

    fn iz_read(&self, x: u32, y: u32) -> Option<f32> {
        let iz = self.iz.as_ref()?;
        if x >= iz.width() || y >= iz.height() {
            return None;
        }
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("photo pick"),
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: iz,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: None },
            },
            wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        let data = slice.get_mapped_range().ok()?;
        Some(f32::from_le_bytes([data[0], data[1], data[2], data[3]]))
    }
}

impl Renderer {
    /// What a photo draw sets and puts back (for tests).
    #[cfg(test)]
    pub(crate) fn photo_state(&self) -> ((bool, bool), u32, f32) {
        (self.photo_hide, self.bloom_extra, self.photo_near)
    }

    /// The photo pass's texture `label` (`Photo::texture`).
    fn photo_texture(&mut self, label: &'static str, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
        self.photo.as_mut().expect("photo state").texture(label, w, h, format)
    }

    /// Free what a big photo left on the GPU: the photo pass's textures
    /// and the renderer's kept targets (3D layer, multisampled colour and
    /// depth, temporal history, bloom levels), all made again at the next
    /// draw's size. Call after a photo or when leaving photo mode.
    pub fn photo_release(&mut self) {
        if let Some(p) = &mut self.photo {
            p.release();
        }
        self.photo_depth = None;
        (self.photo_hide, self.bloom_extra, self.photo_near) = ((false, false), 0, 0.0);
        self.textures.clear();
        self.texture_used.clear();
        self.bloom.release();
        let _ = self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
    }

    /// The photo pass's depth: called from `encode_frame` when a photo's
    /// depth is wanted (`photo_depth`), with the frame's polygons.
    pub(crate) fn encode_photo_depth(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        polys: &[Poly],
        placed: &[Placed],
        targets: &(wgpu::TextureView, wgpu::TextureView),
        size: (u32, u32),
    ) {
        let Some(photo) = &self.photo else { return };
        photo.encode_depth(enc, &depth_triangles(polys, placed), targets, size);
    }

    /// Draw a photo of `f` (a board frame, with `req`'s geometry in place
    /// of its own) into `target` (`format`) at `origin`, `out` pixels:
    /// the images at `req.view`'s size, their depth, depth of field, the
    /// look and the HUD there, then brought down to `out`. Submits.
    pub fn photo(
        &mut self,
        f: &BoardFrame,
        req: &Request,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        origin: (u32, u32),
        out: (u32, u32),
    ) {
        // What the draw sets in the renderer (the HUD hidden, bloom's extra
        // levels, the near plane) comes back even if it panics: the game
        // draws on after a caught panic.
        restoring(
            self,
            |r| (r.photo_hide, r.bloom_extra, r.photo_near),
            |r, (h, b, n)| (r.photo_hide, r.bloom_extra, r.photo_near) = (h, b, n),
            |r| r.photo_draw(f, req, target, format, origin, out),
        )
    }

    fn photo_draw(
        &mut self,
        f: &BoardFrame,
        req: &Request,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        origin: (u32, u32),
        out: (u32, u32),
    ) {
        if req.shots.is_empty() {
            return;
        }
        let (w, h) = (req.view.width as u32, req.view.height as u32);
        if self.photo.is_none() {
            self.photo = Some(Box::new(Photo::new(&self.device, &self.queue)));
        }
        // Photos are drawn without the temporal pass: its history and
        // targets, at the window's size, would only sit there (they are
        // made again, from nothing, when the game draws again).
        self.textures.retain(|(l, _)| {
            !matches!(*l, "3d layer t" | "3d depth t" | "3d aux a" | "3d aux b" | "history a" | "history b")
        });
        // Without 16-bit float targets, 8 bits.
        let (hdr, wide) = if self.temporal.supported { (0, AUX_FORMAT) } else { (1, FORMAT) };
        let view_of = |t: &wgpu::Texture| t.create_view(&Default::default());
        let image = self.photo_texture("photo image", w, h, FORMAT);
        let iz = self.photo_texture("photo depth", w, h, IZ_FORMAT);
        let zbuf = self.photo_texture("photo depth test", w, h, Z_FORMAT);
        let sum = (req.shots.len() > 1).then(|| self.photo_texture("photo sum", w, h, wide));
        let saved = (self.photo_hide, self.bloom_extra);
        self.photo_hide = (true, req.hide_base);
        self.bloom_extra = req.bloom_levels;
        self.photo_near = req.near;
        let image_view = view_of(&image);
        let n = req.shots.len();
        for (i, shot) in req.shots.iter().enumerate() {
            self.set_light_frame(shot.light.clone());
            self.set_z_low(shot.z_low.to_vec());
            if i + 1 == n {
                self.photo_depth = Some((view_of(&iz), view_of(&zbuf)));
            }
            self.present_board(f, Some((shot.stream, shot.points)), None, &req.view, &image_view, FORMAT, (0, 0));
            if let Some(sum) = &sum {
                let photo = self.photo.as_ref().unwrap();
                photo.accumulate(&image_view, &view_of(sum), 1.0 / n as f32, i == 0, hdr == 0);
            }
        }
        self.photo_near = 0.0;
        // The HUD as the game drew it: where its picture with the HUD
        // differs from the one without.
        let hud = req.hud.then(|| {
            let with = self.photo_texture("photo hud", w, h, FORMAT);
            let without = self.photo_texture("photo hudless", w, h, FORMAT);
            for (t, hide) in [(&with, false), (&without, true)] {
                self.photo_hide = (hide, req.hide_base);
                self.present_board(f, None, None, &req.view, &view_of(t), FORMAT, (0, 0));
            }
            (with, without)
        });
        (self.photo_hide, self.bloom_extra) = saved;
        let scene = sum.as_ref().map_or_else(|| image_view.clone(), view_of);
        let hud = hud.as_ref().map(|(a, b)| (view_of(a), view_of(b)));
        let wide = self.temporal.supported;
        self.photo.as_mut().unwrap().post(
            &scene,
            iz,
            hud.as_ref().map(|(a, b)| (a, b)),
            &req.look,
            (w, h),
            wide,
            target,
            format,
            origin,
            out,
        );
    }

    /// Draw the last photo into `target` again (`Photo::again`).
    pub fn photo_again(
        &mut self,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        origin: (u32, u32),
        out: (u32, u32),
    ) -> bool {
        self.photo.as_mut().is_some_and(|p| p.again(target, format, origin, out))
    }

    /// The last photo's 1/z at pixel (`x`, `y`) (`Photo::iz_at`).
    pub fn photo_iz_at(&self, x: u32, y: u32) -> Option<f32> {
        self.photo.as_ref()?.iz_at(x, y)
    }
}

fn tex(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipping_keeps_the_inside_with_its_depth() {
        let tri = [[0.0, 0.0, 1.0], [10.0, 0.0, 2.0], [0.0, 10.0, 3.0]];
        let c = clip(&tri, 0, 5.0, false);
        assert_eq!(c.len(), 4);
        assert!(c.iter().all(|p| p[0] <= 5.0));
        // On the cut edge from (0,0) to (10,0), 1/z halfway between.
        assert!(c.iter().any(|p| p[0] == 5.0 && p[1] == 0.0 && (p[2] - 1.5).abs() < 1e-6));
        assert!(clip(&tri, 1, 20.0, true).is_empty());
    }

    #[test]
    fn the_shader_splits_the_same_with_windows_line_endings() {
        let lf = include_str!("photo.wgsl").replace("\r\n", "\n");
        let crlf = lf.replace('\n', "\r\n");
        let (a, b) = (split_parts(&lf), split_parts(&crlf));
        assert_eq!(a.len(), 5, "the shader has four split lines");
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.replace("\r\n", "\n"), y.replace("\r\n", "\n"));
        }
        assert!(a.iter().all(|p| !p.contains("//// split")));
    }
}
