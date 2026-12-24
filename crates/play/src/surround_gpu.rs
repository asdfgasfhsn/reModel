//! The surround pass on the GPU (`surround.wgsl`; docs/bezels-reference.md, "What is drawn"):
//! after the game's picture is composed into the target and before the menu,
//! a copy of the picture is reduced to a small eased, change-capped one, and
//! the border pass draws round the picture (scissored to the area outside it
//! and a thin band inside, so the picture's middle costs nothing): the spill,
//! speed streaks, the frame's art and the lamps.
//!
//! The target needs `COPY_SRC` (the window's surface asks for it where it
//! can): the picture is copied out of it, since a surface cannot be sampled.
//! The copy and the small eased one are made every second draw (the ease is
//! 0.12 s; the elapsed time is summed), and what the pass holds is freed when
//! no draw has needed it for a while ([`Surround::release`]).

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::bezel_frame::{Draw, Image, Lighting, Tex, TexFormat, FRAME_F32};
use crate::bezel_light;
use crate::surround::{self, Binder, Mode, Signals, Spec, SpillStyle, MAX_IMAGES, MAX_LAMPS};

/// The small copy's size.
pub const CELLS: (u32, u32) = (64, 48);

/// The shader's `Params` block (surround.wgsl), as float offsets: each is where a field starts, in
/// the struct's order. `params_layout_matches_wgsl` checks them against the WGSL source.
const P_LAMP_RECT: usize = 16;
const P_LAMP_COL: usize = P_LAMP_RECT + MAX_LAMPS * 4;
/// Lighting: lit, lit2 (wall strength in `.y`), the strips' rectangle, then strip2 (shift, image count).
const P_LIT: usize = P_LAMP_COL + MAX_LAMPS * 4;
const P_LIT2: usize = P_LIT + 4;
const P_STRIP: usize = P_LIT + 8;
const P_STRIP2: usize = P_LIT + 12;
const P_IMG_RECT: usize = P_STRIP2 + 4;
const P_IMG_SRC: usize = P_IMG_RECT + MAX_IMAGES * 4;
/// One float per image, packed four to a vec4.
const P_IMG_VAL: usize = P_IMG_SRC + MAX_IMAGES * 4;
const P_IMG_MAP: usize = P_IMG_VAL + MAX_IMAGES;
const P_IMG_SIDE: usize = P_IMG_MAP + MAX_IMAGES * 4;
/// Each lamp's column clip (two floats used of four).
const P_LAMP_CLIP: usize = P_IMG_SIDE + MAX_IMAGES;
/// Four rectangles for each image.
const P_IMG_BAKE: usize = P_LAMP_CLIP + MAX_LAMPS * 4;
/// The screen filter's curve and corner (two floats used of four).
const P_TUBE: usize = P_IMG_BAKE + MAX_IMAGES * 16;
/// Floats in the block (3600 bytes).
const PARAMS_F32: usize = P_TUBE + 4;

const SMALL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The baked frame (premultiplied, like the CPU's image was), and its gloss.
const BAKE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BAKE_GLOSS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// What one redraw's surround is made of (decided on the main thread).
#[derive(Clone)]
pub struct Job {
    /// Never `Off`.
    pub mode: Mode,
    /// The spill is drawn as rows when the spec names no spill layer (Edge
    /// glow On, or a sidecar's `wide = spill` beside the frame); else only
    /// the layers the spec declares are.
    pub rows: bool,
    /// The picture in the target: x, y, width, height.
    pub pic: [u32; 4],
    /// The screen filter's curve and corner (`ScreenFilter::curve_and_corner`):
    /// the light is taken from inside them. Curve 0: the whole rectangle.
    pub tube: (f32, f32),
    pub spec: Arc<Spec>,
    /// The game: a different one starts the surround afresh.
    pub game: &'static str,
    /// The frame, laid out for this window (None: no art is drawn): the pass
    /// draws it from its sources.
    pub frame: Option<Draw>,
    /// The spec's lamps in window pixels (with `frame`).
    pub lamps: Vec<[f32; 4]>,
    pub signals: Signals,
    /// How the frame is lit by the picture (`bezel_light`); Off draws none.
    pub light: Lighting,
    /// The built-in strips' art and where it goes (x, y, width, height in
    /// pixels): drawn by the pass, in place of egui, so the strips are lit
    /// too. Never with `frame`.
    pub strip: Option<(Image, [f32; 4])>,
    /// Take the picture at once rather than easing: a still (`--shot`).
    pub snap: bool,
    /// The time since the last draw, when it is the game's and not the
    /// clock's (`--shot-frames`: one game frame per draw). None: the clock.
    pub dt: Option<f32>,
    /// The game is paused (the menu is open, photo mode): the streaks and
    /// the bound values stand still.
    pub paused: bool,
    /// The width in pixels of the dark fill on each side of the frame (0:
    /// the sides are not a dark fill): lit as a wall by the screen.
    pub wall: f32,
}

/// The border pass reaches this far inside the picture's edge: the glass's
/// band (0.035 of the picture's height) and 2 pixels.
pub(crate) fn band(pic_h: u32) -> u32 {
    (0.035 * pic_h as f32).ceil() as u32 + 2
}

/// The rectangles (x, y, width, height) the border pass draws in: the target
/// but for the picture's middle, which is `band` pixels in from its edge.
/// `full`: just the target (art over the picture's middle, or a picture too
/// small for a middle).
fn regions(target: [u32; 2], pic: [u32; 4], band: u32, full: bool) -> Vec<[u32; 4]> {
    let [tw, th] = target;
    let (x0, y0) = (pic[0].saturating_add(band), pic[1].saturating_add(band));
    let x1 = pic[0].saturating_add(pic[2]).saturating_sub(band);
    let y1 = pic[1].saturating_add(pic[3]).saturating_sub(band);
    if full || x1 <= x0 || y1 <= y0 || x0 >= tw || y0 >= th {
        return vec![[0, 0, tw, th]];
    }
    let (x1, y1) = (x1.min(tw), y1.min(th));
    [[0, 0, tw, y0], [0, y1, tw, th - y1], [0, y0, x0, y1 - y0], [x1, y0, tw - x1, y1 - y0]]
        .into_iter()
        .filter(|r| r[2] > 0 && r[3] > 0)
        .collect()
}

impl Job {
    /// The streaks are drawn (they take their colour from the picture).
    pub fn streaks(&self) -> bool {
        self.mode.spill() && self.spec.streaks()
    }

    /// The spill this job draws, if any.
    pub fn spill_style(&self) -> Option<SpillStyle> {
        if !self.mode.spill() {
            return None;
        }
        self.spec.spill().or(self.rows.then_some(SpillStyle::Rows))
    }

    /// This job reads the picture back out of the target (the spill or the
    /// lighting) when the picture does not fill the window.
    pub fn wants_copy(&self, target: [u32; 2]) -> bool {
        ((self.spill_style().is_some() || self.streaks()) || self.light != Lighting::Off) && !fills(self.pic, target)
    }
}

/// The frame's images, its atlas and the spec are one load's: the same names in
/// the same order.
fn images_agree(spec: &Spec, d: &Draw, atlas: &crate::bezel_frame::Atlas) -> bool {
    d.images.len() == spec.images.len()
        && atlas.rects.len() == spec.images.len()
        && atlas.names.iter().eq(spec.images.iter().map(|i| &i.name))
}

/// The picture is none, or fills the target.
fn fills(pic: [u32; 4], target: [u32; 2]) -> bool {
    pic[2] == 0 || pic[3] == 0 || (pic[0] == 0 && pic[1] == 0 && pic[2] >= target[0] && pic[3] >= target[1])
}

/// How long the pass holds its textures with no draw that needs them.
const IDLE_RELEASE: Duration = Duration::from_secs(2);

pub struct Surround {
    down: wgpu::RenderPipeline,
    main: wgpu::RenderPipeline,
    /// The frame's bake for a window size, and its gloss mask's.
    bake: wgpu::RenderPipeline,
    bake_gloss: wgpu::RenderPipeline,
    bake_images: wgpu::RenderPipeline,
    /// The most a texture may be on a side on this device.
    max_dim: u32,
    /// Images left out of the bake that have been said (by frame load and image).
    said: std::collections::HashSet<(u64, usize)>,
    layout: wgpu::BindGroupLayout,
    uniforms: wgpu::Buffer,
    sampler: wgpu::Sampler,
    _small: [wgpu::Texture; 2],
    /// Which of `small` holds the latest copy.
    cur: usize,
    small_views: [wgpu::TextureView; 2],
    /// The picture's copy, its size and format, its view.
    copy: Option<(wgpu::Texture, [u32; 2], wgpu::TextureFormat, wgpu::TextureView)>,
    /// The built-in strips' art: its image id, texture and view.
    art: Option<(u64, wgpu::Texture, wgpu::TextureView)>,
    /// The player's frame's sources, uploaded once (by `Sources::id`).
    frame_tex: Option<FrameTex>,
    /// The frame's layout for this window (`FrameP`).
    frame_buf: wgpu::Buffer,
    /// The frame baked for this window's size and layout.
    baked: Option<Baked>,
    bakes: u64,
    /// What a binding with nothing to bind is given.
    none_view: wgpu::TextureView,
    /// Bind groups kept while what they bind is: the small copy's by `cur`
    /// (until the picture copy is remade), the pass's by `cur` and art id.
    down_binds: [Option<wgpu::BindGroup>; 2],
    main_binds: [Option<((u64, u64), wgpu::BindGroup)>; 2],
    /// What the state below was made for.
    seen: Option<(&'static str, Arc<Spec>)>,
    binder: Binder,
    /// The streaks' phase: the seconds drawn so far, each counted at the streak rate of its draw.
    clock: f32,
    last: Option<Instant>,
    /// The small copy has been made at least once.
    primed: bool,
    /// Draws since the small copy was made, and the seconds they took.
    skipped: u32,
    copy_dt: f32,
    /// The last draw that used the pass's textures.
    last_used: Instant,
}

/// The frame as laid out and filtered for one window size, on the GPU: made
/// by a pass over the window from the sources whenever the size or the layout
/// changes (milliseconds, no CPU work), read once a pixel each frame.
struct Baked {
    /// A new number whenever the textures are made again.
    id: u64,
    /// What it was made from: the sources, the window and the layout.
    key: (u64, [u32; 2], Vec<f32>),
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    gloss: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// The sidecar's images at their window sizes, packed in one texture
    /// (`image_layout`), and its size (0 x 0: none).
    images: Option<(wgpu::Texture, wgpu::TextureView)>,
    images_size: [u32; 2],
}

/// One image's part in the window outside the game's picture, as four strips (above the
/// picture, below it, and left and right of it in its rows): each as whole pixels
/// (x, y, w, h) from the first pixel its rectangle starts in; zero width where the image
/// has nothing. The picture's inside is never drawn, so it is not baked. (`strip_org` in
/// surround_frame.wgsl is the same, step for step.)
fn image_strips(r: [f32; 4], pic: [u32; 4], target: [u32; 2]) -> [[f32; 4]; 4] {
    let (px0, py0) = (pic[0] as f32, pic[1] as f32);
    let (px1, py1) = (px0 + pic[2] as f32, py0 + pic[3] as f32);
    let mut out = [[0.0; 4]; 4];
    for (k, o) in out.iter_mut().enumerate() {
        let (mut x0, mut x1) = (r[0].max(0.0), (r[0] + r[2]).min(target[0] as f32));
        let (mut y0, mut y1) = (r[1].max(0.0), (r[1] + r[3]).min(target[1] as f32));
        match k {
            0 => y1 = y1.min(py0),
            1 => y0 = y0.max(py1),
            _ => {
                y0 = y0.max(py0);
                y1 = y1.min(py1);
                if k == 2 {
                    x1 = x1.min(px0);
                } else {
                    x0 = x0.max(px1);
                }
            }
        }
        if x1 > x0 && y1 > y0 {
            let (ox, oy) = (x0.floor(), y0.floor());
            *o = [ox, oy, x1.ceil() - ox, y1.ceil() - oy];
        }
    }
    out
}

/// The most a side of the images' bake is, whatever the device holds.
const BAKE_MAX_SIDE: u32 = 8192;

/// The bake's area in all, as a multiple of the window's: more images than that
/// are left out (the bake costs a pass over its area when the frame is made).
const BAKE_AREA_WINDOWS: u64 = 2;

/// What the images' bake holds: per image and strip its rectangle in the bake (x, y, w, h;
/// zero width: none), the bake's size, and the images left out because their strips do not
/// all fit in `limit` (the device's largest texture, and never over `BAKE_MAX_SIDE`) a
/// side, or take the bake over `BAKE_AREA_WINDOWS` windows' area in all. The strips are
/// shelf-packed image by image.
fn image_layout(
    rects: &[[f32; 4]],
    pic: [u32; 4],
    target: [u32; 2],
    limit: u32,
) -> (Vec<[[f32; 4]; 4]>, [u32; 2], Vec<usize>) {
    let limit = limit.clamp(1, BAKE_MAX_SIDE);
    let max_area = BAKE_AREA_WINDOWS * target[0] as u64 * target[1] as u64;
    let mut area = 0u64;
    let mut out = vec![[[0.0f32; 4]; 4]; rects.len()];
    let mut left_out = Vec::new();
    let (mut x, mut y, mut row, mut width) = (0u32, 0u32, 0u32, 0u32);
    for (i, r) in rects.iter().enumerate() {
        let strips = image_strips(*r, pic, target);
        // Try the image's strips on a copy of the shelf; keep them only if all fit.
        let (mut tx, mut ty, mut trow, mut twidth) = (x, y, row, width);
        let mut placed = [[0.0f32; 4]; 4];
        let mut fits = true;
        let mut tarea = area;
        for (k, st) in strips.iter().enumerate() {
            if st[2] <= 0.0 {
                continue;
            }
            let (w, h) = (st[2] as u32, st[3] as u32);
            if w > limit || h > limit {
                fits = false;
                break;
            }
            if tx + w > limit {
                (tx, ty, trow) = (0, ty + trow, 0);
            }
            tarea += w as u64 * h as u64;
            if ty + h > limit || tarea > max_area {
                fits = false;
                break;
            }
            placed[k] = [tx as f32, ty as f32, w as f32, h as f32];
            tx += w;
            trow = trow.max(h);
            twidth = twidth.max(tx);
        }
        if !fits {
            left_out.push(i);
        } else if placed.iter().any(|b| b[2] > 0.0) {
            (x, y, row, width) = (tx, ty, trow, twidth);
            area = tarea;
            out[i] = placed;
        }
    }
    let height = out.iter().flatten().map(|r| (r[1] + r[3]) as u32).max().unwrap_or(0);
    (out, [width, height], left_out)
}

/// What the images' bake holds for one frame of the window (`image_layout`).
#[derive(Default)]
struct ImageBake {
    lay: Vec<[[f32; 4]; 4]>,
    size: [u32; 2],
}

/// The side of the largest of a frame's sources, and which one it is.
fn largest_source(s: &crate::bezel_frame::Sources) -> (u32, &'static str) {
    let all = [
        ("art", s.art.as_ref()),
        ("gloss", s.gloss.as_ref()),
        ("left wing", s.wings[0].as_ref().map(|w| &w.0)),
        ("right wing", s.wings[1].as_ref().map(|w| &w.0)),
        ("marquee", s.marquee.as_ref()),
        ("images", s.images.as_ref().map(|a| &a.tex)),
    ];
    all.into_iter()
        .filter_map(|(n, t)| t.map(|t| (t.size[0].max(t.size[1]), n)))
        .max_by_key(|(side, _)| *side)
        .unwrap_or((0, ""))
}

/// A frame's sources on the GPU: the art, gloss mask, wings and marquee.
struct FrameTex {
    id: u64,
    _textures: Vec<wgpu::Texture>,
    views: [Option<wgpu::TextureView>; 6],
}

fn texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&Default::default())
}

impl Surround {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("surround"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("surround.wgsl"),
                    include_str!("surround_frame.wgsl"),
                    include_str!("surround_light.wgsl"),
                    include_str!("../../gpu/src/curve.wgsl")
                )
                .into(),
            ),
        });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let frag_tex_entry =
            |binding| wgpu::BindGroupLayoutEntry { visibility: wgpu::ShaderStages::FRAGMENT, ..tex_entry(binding) };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("surround"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex_entry(2),
                tex_entry(3),
                frag_tex_entry(5),
                frag_tex_entry(6),
                frag_tex_entry(7),
                frag_tex_entry(8),
                frag_tex_entry(9),
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                frag_tex_entry(11),
                frag_tex_entry(12),
                frag_tex_entry(13),
                frag_tex_entry(14),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("surround"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str, vs: &str, entry: &str, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let down = pipeline("surround small copy", "vs", "fs_down", SMALL_FORMAT, None);
        // Premultiplied over what the game drew.
        let over = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let main = pipeline("surround", "vs_main", "fs_main", format, Some(over));
        let bake = pipeline("surround bake", "vs", "fs_bake", BAKE_FORMAT, None);
        let bake_gloss = pipeline("surround bake gloss", "vs", "fs_bake_gloss", BAKE_GLOSS_FORMAT, None);
        let bake_images = pipeline("surround bake images", "vs", "fs_bake_images", BAKE_FORMAT, None);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("surround frame"),
            size: (FRAME_F32 * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("surround"),
            size: (PARAMS_F32 * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let small_usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let mk = |n| texture(device, n, [CELLS.0, CELLS.1], SMALL_FORMAT, small_usage);
        let none = texture(
            device,
            "surround none",
            [1, 1],
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let small = [mk("surround small a"), mk("surround small b")];
        let small_views = [view(&small[0]), view(&small[1])];
        let none_view = view(&none);
        Surround {
            down,
            main,
            bake,
            bake_gloss,
            bake_images,
            max_dim: device.limits().max_texture_dimension_2d,
            said: Default::default(),
            layout,
            uniforms,
            sampler,
            _small: small,
            small_views,
            cur: 0,
            copy: None,
            art: None,
            frame_tex: None,
            frame_buf,
            baked: None,
            bakes: 0,
            none_view,
            down_binds: [None, None],
            main_binds: [None, None],
            seen: None,
            binder: Binder::default(),
            clock: 0.0,
            last: None,
            primed: false,
            skipped: 0,
            copy_dt: 0.0,
            last_used: Instant::now(),
        }
    }

    /// Free the art, gloss and picture copy (the game ended, or nothing has
    /// been drawn for a while); the next draw makes what it needs again and
    /// takes the picture at once.
    pub fn release(&mut self) {
        self.art = None;
        self.frame_tex = None;
        self.baked = None;
        self.copy = None;
        self.down_binds = [None, None];
        self.main_binds = [None, None];
        self.seen = None;
        self.primed = false;
        self.cur = 0;
    }

    /// Nothing is drawn this redraw: frees what is held once that has been
    /// so for [`IDLE_RELEASE`].
    pub fn idle(&mut self) {
        let held = self.art.is_some() || self.frame_tex.is_some() || self.baked.is_some() || self.copy.is_some();
        if held && self.last_used.elapsed() > IDLE_RELEASE {
            self.release();
        }
    }

    /// `anim_dt`: what the clock and bindings advance by; `ease_dt`: the time
    /// the small copy's ease covers.
    fn params(
        &mut self,
        job: &Job,
        (frame, images): (Option<&Draw>, &ImageBake),
        target: [u32; 2],
        (anim_dt, ease_dt): (f32, f32),
        snap: bool,
        light: Lighting,
    ) -> [f32; PARAMS_F32] {
        let mut p = [0.0f32; PARAMS_F32];
        p[0] = target[0] as f32;
        p[1] = target[1] as f32;
        p[4..8].copy_from_slice(&job.pic.map(|v| v as f32));
        (p[P_TUBE], p[P_TUBE + 1]) = job.tube;
        let out = self.binder.step(&job.spec, &job.signals, anim_dt);
        // The streaks' phase moves by the rate of each draw (a sum, so a rate that
        // changes does not move every streak by the time so far times the change).
        self.clock = (self.clock + anim_dt * (0.1 + 1.4 * out.rate)) % 3600.0;
        let mut flags = 0u32;
        if let Some(style) = job.spill_style() {
            flags |= match style {
                SpillStyle::Rows => 1,
                SpillStyle::Ambient => 2,
            };
        }
        if job.streaks() {
            flags |= 4;
        }
        if frame.is_some() {
            flags |= 8;
        } else if job.strip.is_some() {
            flags |= 16;
        }
        if light != Lighting::Off {
            flags |= 32;
            if frame.is_some_and(|d| d.gloss) {
                flags |= 64;
            }
            let (lit, lit2) = bezel_light::strengths(light).params();
            p[P_LIT..P_LIT + 4].copy_from_slice(&lit);
            p[P_LIT2..P_LIT2 + 4].copy_from_slice(&lit2);
            p[P_LIT2 + 1] = job.wall;
        }
        if let Some((_, r)) = &job.strip {
            p[P_STRIP..P_STRIP + 4].copy_from_slice(r);
            // How far each panel of the art moves out (Aspect 16:9; bezel::shift).
            p[P_STRIP2] = crate::bezel::shift(job.pic[2] as f32, job.pic[3] as f32);
        }
        p[8] = self.clock;
        p[9] = out.rate;
        p[10] = out.spill;
        p[11] = flags as f32;
        let (a, cap) = surround::ease_params(ease_dt);
        let n = if frame.is_some() { job.lamps.len().min(job.spec.lamps.len()).min(MAX_LAMPS) } else { 0 };
        p[12] = a;
        p[13] = cap;
        p[14] = snap as u8 as f32;
        p[15] = n as f32;
        for i in 0..n {
            // A lamp of no size is a pixel (the shader divides by its size).
            let r = job.lamps[i];
            p[P_LAMP_RECT + i * 4..P_LAMP_RECT + 4 + i * 4].copy_from_slice(&[
                r[0],
                r[1],
                r[2].max(1.0),
                r[3].max(1.0),
            ]);
            let c = job.spec.lamps[i].color;
            p[P_LAMP_COL + i * 4..P_LAMP_COL + 4 + i * 4].copy_from_slice(&[c[0], c[1], c[2], out.lamps[i]]);
        }
        // The images: where each goes, where it is in the atlas and in the bake, its
        // opacity. All three lists come from one sidecar load: if the frame's lists and the
        // spec's do not agree (a spec from another load), none is drawn.
        for i in 0..MAX_LAMPS {
            p[P_LAMP_CLIP + i * 4..P_LAMP_CLIP + 2 + i * 4].copy_from_slice(&[-1.0e9, 1.0e9]);
        }
        if let Some(d) = frame {
            // A lamp on a wing lights only the wing's visible columns.
            for (i, c) in d.lamp_clips.iter().enumerate().take(n) {
                p[P_LAMP_CLIP + i * 4..P_LAMP_CLIP + 2 + i * 4].copy_from_slice(c);
            }
            if let Some(atlas) = d.sources.images.as_ref().filter(|a| images_agree(&job.spec, d, a)) {
                let n = d.images.len().min(MAX_IMAGES);
                let bake = &images.lay;
                p[P_STRIP2 + 1] = n as f32;
                for (i, pl) in d.images[..n].iter().enumerate() {
                    let (s, f) = (atlas.rects[i], pl.full);
                    // Window pixel -> atlas texel: the picture scaled to the whole box (flipped
                    // across for a mirrored wing).
                    let k = s[2] / f[2].max(1e-3);
                    let (bx, ax) = if pl.flip { (-k, s[0] + s[2] + f[0] * k) } else { (k, s[0] - f[0] * k) };
                    let by = s[3] / f[3].max(1e-3);
                    p[P_IMG_RECT + i * 4..P_IMG_RECT + 4 + i * 4].copy_from_slice(&pl.rect);
                    p[P_IMG_SRC + i * 4..P_IMG_SRC + 4 + i * 4].copy_from_slice(&s);
                    p[P_IMG_VAL + i] = out.images[i];
                    p[P_IMG_MAP + i * 4..P_IMG_MAP + 4 + i * 4].copy_from_slice(&[ax, s[1] - f[1] * by, bx, by]);
                    p[P_IMG_SIDE + i] = pl.on_wing as f32;
                    for (q, b) in bake[i].iter().enumerate() {
                        p[P_IMG_BAKE + (i * 4 + q) * 4..P_IMG_BAKE + (i * 4 + q) * 4 + 4].copy_from_slice(b);
                    }
                }
            }
        }
        p
    }

    /// Draw the surround over `target` (the picture already in it) and submit.
    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::Texture, job: &Job) {
        let mut enc = device.create_command_encoder(&Default::default());
        self.encode(device, queue, &mut enc, target, job);
        queue.submit([enc.finish()]);
    }

    /// The commands of [`draw`](Self::draw), into `enc` (one draw to an
    /// encoder: its parameters are written to the queue now).
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        job: &Job,
    ) {
        let (tw, th) = (target.width(), target.height());
        let now = Instant::now();
        let dt = job.dt.unwrap_or_else(|| self.last.map_or(0.0, |t| now.duration_since(t).as_secs_f32())).min(0.25);
        self.last = Some(now);
        // Nothing to draw round a picture that is the whole window, or none.
        if fills(job.pic, [tw, th]) {
            self.idle();
            return;
        }
        self.last_used = now;
        let frame = self.usable_frame(job);
        let images = frame.map(|d| self.image_bake(job, d, [tw, th])).unwrap_or_default();
        // The streaks' clock and the bindings stand still while paused.
        let anim_dt = surround::anim_dt(dt, job.paused);
        // A new game or sidecar starts from its own picture, not the last one's
        // (a mode change, as the surround's Art taking the spill beside a wide
        // frame, does not).
        let same = self
            .seen
            .as_ref()
            .is_some_and(|(g, sp)| *g == job.game && (Arc::ptr_eq(sp, &job.spec) || **sp == *job.spec));
        if !same {
            self.binder.reset();
            self.primed = false;
            self.cur = 0;
            self.main_binds = [None, None];
            self.seen = Some((job.game, job.spec.clone()));
        }
        // Lighting reads the picture's small copy, so it needs the target copyable.
        let copyable = target.usage().contains(wgpu::TextureUsages::COPY_SRC);
        let light = if copyable { job.light } else { Lighting::Off };
        let wants_copy = ((job.spill_style().is_some() || job.streaks()) || light != Lighting::Off) && copyable;
        // The copy and the small copy every second draw (the ease sums the time);
        // the first after a reset, and a still, take the picture at once.
        let snap = job.snap || !self.primed;
        self.copy_dt = if wants_copy { self.copy_dt + dt } else { 0.0 };
        let copy_now = copy_due(wants_copy, snap, job.dt.is_some(), self.skipped);
        let params = self.params(job, (frame, &images), [tw, th], (anim_dt, self.copy_dt), snap, light);
        let mut bytes = [0u8; PARAMS_F32 * 4];
        for (o, f) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(params.iter()) {
            o.copy_from_slice(&f.to_le_bytes());
        }
        queue.write_buffer(&self.uniforms, 0, &bytes);
        // The strips' art, uploaded when new; the frame's sources, once.
        let strip_img = job.strip.as_ref().filter(|_| frame.is_none()).map(|s| &s.0);
        let mut changed = false;
        match strip_img {
            None => changed |= self.art.take().is_some(),
            Some(img) if self.art.as_ref().is_some_and(|(id, _, _)| *id == img.id) => {}
            Some(img) => {
                let [w, h] = img.pixels.size;
                let t = texture(
                    device,
                    "surround art",
                    [w as u32, h as u32],
                    wgpu::TextureFormat::Rgba8Unorm,
                    wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                );
                queue.write_texture(
                    t.as_image_copy(),
                    img.pixels.as_raw(),
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w as u32 * 4), rows_per_image: None },
                    t.size(),
                );
                let v = view(&t);
                self.art = Some((img.id, t, v));
                changed = true;
            }
        }
        match frame {
            None => changed |= self.frame_tex.take().is_some(),
            Some(d) if self.frame_tex.as_ref().is_some_and(|f| f.id == d.sources.id) => {}
            Some(d) => {
                self.frame_tex = Some(upload_sources(device, queue, &d.sources));
                changed = true;
            }
        }
        match frame {
            Some(d) => {
                queue.write_buffer(&self.frame_buf, 0, &f32_bytes(&d.params[..]));
                changed |= self.bake_frame(device, enc, d, [tw, th], job.pic, &images);
            }
            None => changed |= self.baked.take().is_some(),
        }
        if changed {
            self.main_binds = [None, None];
        }
        let band = band(job.pic[3]);
        // Art over the picture's middle (worked out when it was loaded) draws the
        // whole window.
        let full = frame.is_some_and(|d| d.middle);
        // (A target that cannot be copied from leaves the spill black.)
        if copy_now {
            self.encode_small(device, enc, target, job.pic);
            self.skipped = 0;
            self.copy_dt = 0.0;
        } else {
            self.skipped += 1;
        }
        let ids = (
            self.art.as_ref().map_or(0, |a| a.0),
            self.frame_tex.as_ref().map_or(0, |f| f.id) ^ (self.baked.as_ref().map_or(0, |b| b.id) << 40),
        );
        if self.main_binds[self.cur].as_ref().is_none_or(|(id, _)| *id != ids) {
            let art_view = self.art.as_ref().map_or(&self.none_view, |a| &a.2);
            let bind = self.bind_group(
                device,
                "surround",
                &self.small_views[self.cur],
                art_view,
                self.frame_tex.as_ref(),
                self.baked.as_ref(),
            );
            self.main_binds[self.cur] = Some((ids, bind));
        }
        let bind = &self.main_binds[self.cur].as_ref().expect("made above").1;
        let target_view = view(target);
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("surround"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.main);
        pass.set_bind_group(0, bind, &[]);
        // Only the borders: outside the picture and the glass's band inside it.
        for r in regions([tw, th], job.pic, band, full) {
            pass.set_scissor_rect(r[0], r[1], r[2], r[3]);
            pass.draw(0..3, 0..1);
        }
    }

    /// The player's frame as this pass can draw it: None (and the frame is drawn as
    /// if there were none, the strips and the rest still are) when one of its pictures
    /// is larger on a side than the device's textures, said once for each load.
    fn usable_frame<'a>(&mut self, job: &'a Job) -> Option<&'a Draw> {
        let d = job.frame.as_ref()?;
        let (side, what) = largest_source(&d.sources);
        if side <= self.max_dim {
            return Some(d);
        }
        if self.said.insert((d.sources.id, usize::MAX)) {
            eprintln!(
                "bezel: the frame's {what} is {side} pixels on a side and this GPU's textures hold {}: the frame is not drawn",
                self.max_dim
            );
        }
        None
    }

    /// What the frame's images bake holds for this window (nothing when the frame has
    /// none, or its images are of another load). The images left out are said once for
    /// each load of a frame, not each frame drawn.
    fn image_bake(&mut self, job: &Job, d: &Draw, target: [u32; 2]) -> ImageBake {
        let Some(atlas) = d.sources.images.as_ref().filter(|a| images_agree(&job.spec, d, a)) else {
            return ImageBake::default();
        };
        let n = d.images.len().min(MAX_IMAGES);
        let rects: Vec<[f32; 4]> = d.images[..n].iter().map(|pl| pl.rect).collect();
        let (lay, size, left_out) = image_layout(&rects, job.pic, target, self.max_dim);
        for i in left_out {
            if self.said.insert((d.sources.id, i)) {
                let file = &d.sources.sidecar;
                let name = atlas.names.get(i).map_or("", |n| n.as_str());
                let pre = if file.is_empty() { String::new() } else { format!("{file}: ") };
                eprintln!(
                    "bezel: {pre}image {name} left out: its pixels outside the picture do not fit the bake (at most {} texels a side on this GPU, and {} windows' area in all)",
                    self.max_dim.min(BAKE_MAX_SIDE),
                    BAKE_AREA_WINDOWS
                );
            }
        }
        ImageBake { lay, size }
    }

    /// Bake the frame for this window's size and layout, unless it is already
    /// (the cache is made again only when they change). True when the textures
    /// are new (the pass's bindings must be made again).
    fn bake_frame(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        d: &Draw,
        target: [u32; 2],
        pic: [u32; 4],
        images: &ImageBake,
    ) -> bool {
        let isize = images.size;
        if self.baked.as_ref().is_some_and(|b| key_is(&b.key, d, target, pic)) {
            return false;
        }
        let mut key = (d.sources.id, target, d.params.to_vec());
        key.2.extend(pic.map(|v| v as f32));
        key.2.extend(d.images.iter().flat_map(|p| p.rect.into_iter().chain(p.full).chain([p.flip as u8 as f32])));
        let want_gloss = d.gloss;
        let remake = self
            .baked
            .as_ref()
            .is_none_or(|b| b.key.1 != target || b.gloss.is_some() != want_gloss || b.images_size != isize);
        if remake {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
            let tex = texture(device, "surround baked frame", target, BAKE_FORMAT, usage);
            let v = view(&tex);
            let gloss = want_gloss.then(|| {
                let g = texture(device, "surround baked gloss", target, BAKE_GLOSS_FORMAT, usage);
                let gv = view(&g);
                (g, gv)
            });
            let images = (isize[0] > 0).then(|| {
                let t = texture(device, "surround baked images", isize, BAKE_FORMAT, usage);
                let tv = view(&t);
                (t, tv)
            });
            self.bakes += 1;
            self.baked = Some(Baked { id: self.bakes, key, _tex: tex, view: v, gloss, images, images_size: isize });
        } else if let Some(b) = &mut self.baked {
            b.key = key;
        }
        // The bake reads the sources and the layout, not the cache itself.
        let bind =
            self.bind_group(device, "surround bake", &self.none_view, &self.none_view, self.frame_tex.as_ref(), None);
        let b = self.baked.as_ref().expect("made above");
        let mut run = |label, pipeline: &wgpu::RenderPipeline, v: &wgpu::TextureView| {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: v,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        };
        run("surround bake", &self.bake, &b.view);
        if let Some((_, gv)) = &b.gloss {
            run("surround bake gloss", &self.bake_gloss, gv);
        }
        if let Some((_, iv)) = &b.images {
            run("surround bake images", &self.bake_images, iv);
        }
        remake
    }

    /// The pass's bindings: `a` and `b` are the textures of bindings 2 and 3
    /// (the copy and the small copy for the downsample; the small copy and
    /// the strips' art for the border pass), `frame` the player's frame and
    /// `cache` what is baked from it for the window's size.
    fn bind_group(
        &self,
        device: &wgpu::Device,
        label: &str,
        a: &wgpu::TextureView,
        b: &wgpu::TextureView,
        frame: Option<&FrameTex>,
        cache: Option<&Baked>,
    ) -> wgpu::BindGroup {
        let src = |i: usize| frame.and_then(|f| f.views[i].as_ref()).unwrap_or(&self.none_view);
        let tex = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                tex(2, a),
                tex(3, b),
                tex(5, src(0)),
                tex(6, src(1)),
                tex(7, src(2)),
                tex(8, src(3)),
                tex(9, src(4)),
                wgpu::BindGroupEntry { binding: 10, resource: self.frame_buf.as_entire_binding() },
                tex(11, cache.map_or(&self.none_view, |c| &c.view)),
                tex(12, cache.and_then(|c| c.gloss.as_ref()).map_or(&self.none_view, |g| &g.1)),
                tex(13, src(5)),
                tex(14, cache.and_then(|c| c.images.as_ref()).map_or(&self.none_view, |g| &g.1)),
            ],
        })
    }

    /// Copy the picture out of `target` and make the next small copy of it.
    fn encode_small(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        pic: [u32; 4],
    ) {
        let (tw, th) = (target.width(), target.height());
        let x = pic[0].min(tw.saturating_sub(1));
        let y = pic[1].min(th.saturating_sub(1));
        let (w, h) = (pic[2].min(tw - x).max(1), pic[3].min(th - y).max(1));
        let format = target.format();
        if self.copy.as_ref().is_none_or(|(_, s, f, _)| *s != [w, h] || *f != format) {
            let usage = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING;
            let t = texture(device, "surround picture", [w, h], format, usage);
            let v = view(&t);
            self.copy = Some((t, [w, h], format, v));
            self.down_binds = [None, None];
        }
        let copy = &self.copy.as_ref().expect("made above").0;
        enc.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            copy.as_image_copy(),
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let next = 1 - self.cur;
        if self.down_binds[self.cur].is_none() {
            let copy_view = &self.copy.as_ref().expect("made above").3;
            self.down_binds[self.cur] = Some(self.bind_group(
                device,
                "surround small copy",
                copy_view,
                &self.small_views[self.cur],
                None,
                None,
            ));
        }
        let bind = self.down_binds[self.cur].as_ref().expect("made above");
        let small_view = &self.small_views[next];
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("surround small copy"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: small_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.down);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.cur = next;
        self.primed = true;
    }
}

/// The picture is copied out of the target this draw: a still, a draw with
/// the game's own time (`--shot-frames`: every draw, so each shot shows the
/// current ease) and otherwise every second draw.
fn copy_due(wants_copy: bool, snap: bool, game_time: bool, skipped: u32) -> bool {
    wants_copy && (snap || game_time || skipped >= 1)
}

/// The border pass draws the whole window: the frame's art covers the
/// picture's middle (found when it was loaded).
#[cfg(test)]
fn full_window(job: &Job) -> bool {
    job.frame.as_ref().is_some_and(|d| d.middle)
}

/// Whether `key` (a bake's) is what `d` at `target` and `pic` would make, compared in
/// place so a frame already baked costs no allocation.
fn key_is(key: &(u64, [u32; 2], Vec<f32>), d: &Draw, target: [u32; 2], pic: [u32; 4]) -> bool {
    if key.0 != d.sources.id || key.1 != target {
        return false;
    }
    let want = d
        .params
        .iter()
        .copied()
        .chain(pic.map(|v| v as f32))
        .chain(d.images.iter().flat_map(|p| p.rect.into_iter().chain(p.full).chain([p.flip as u8 as f32])));
    key.2.len() == d.params.len() + 4 + d.images.len() * 9 && key.2.iter().copied().eq(want)
}

/// `f` as little-endian bytes.
fn f32_bytes(f: &[f32]) -> Vec<u8> {
    f.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// A source picture with its mips, on the GPU.
fn upload_tex(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, t: &Tex) -> (wgpu::Texture, wgpu::TextureView) {
    let format = match t.format {
        TexFormat::Rgba => wgpu::TextureFormat::Rgba8Unorm,
        TexFormat::Rg => wgpu::TextureFormat::Rg8Unorm,
    };
    let ch = t.format.channels() as u32;
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: t.size[0], height: t.size[1], depth_or_array_layers: 1 },
        mip_level_count: t.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, data) in t.levels.iter().enumerate() {
        let (w, h) = ((t.size[0] >> level).max(1), (t.size[1] >> level).max(1));
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * ch), rows_per_image: None },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
    let v = view(&tex);
    (tex, v)
}

/// The frame's sources on the GPU, once for as long as the frame is used.
fn upload_sources(device: &wgpu::Device, queue: &wgpu::Queue, s: &crate::bezel_frame::Sources) -> FrameTex {
    let mut textures = Vec::new();
    let mut views: [Option<wgpu::TextureView>; 6] = Default::default();
    let all = [
        ("surround frame art", s.art.as_ref()),
        ("surround frame gloss", s.gloss.as_ref()),
        ("surround wing left", s.wings[0].as_ref().map(|w| &w.0)),
        ("surround wing right", s.wings[1].as_ref().map(|w| &w.0)),
        ("surround marquee", s.marquee.as_ref()),
        ("surround images", s.images.as_ref().map(|a| &a.tex)),
    ];
    for (i, (label, tex)) in all.into_iter().enumerate() {
        if let Some(t) = tex {
            let (tex, v) = upload_tex(device, queue, label, t);
            textures.push(tex);
            views[i] = Some(v);
        }
    }
    FrameTex { id: s.id, _textures: textures, views }
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod frame_tests;
