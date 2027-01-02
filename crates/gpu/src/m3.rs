//! Model 3's picture on the GPU: the polygons of `model3::draw::List`
//! filled as the software picture fills them (`model3::draw::picture`),
//! with the 2D device's layers behind and in front. A stand-in like
//! that picture, not the hardware's renderer: it draws the same list by
//! the same rules, at any whole number of pixels a point.
//!
//! Where it differs from the software picture: a point on the edge two
//! triangles share is filled once, not twice (which shows where a
//! polygon that is mixed with what is behind it is made of several,
//! as does a place where such a polygon lies over itself), and the
//! texture's place is worked out in floating point by the GPU, so a
//! colour can be one level off and a point at a texel's edge can take
//! its neighbour.
//!
//! A polygon that is not solid is mixed with what is behind it by the
//! shader, in whole numbers as the software picture mixes it, not by
//! the GPU's own mixing: that rounds where the software drops what is
//! over a level, and an NVIDIA card rounds the polygon's share to a
//! level before it adds what is behind, so each mix could be a level
//! off either way and `srally2`'s spray, some hundreds deep, came out
//! two and three levels off over a tenth of the screen. The shader
//! reads what is behind from a copy of the picture, which a pass
//! cannot bring up to date while it draws: so these polygons are drawn
//! in turns, a pass a turn, the copy brought up to date between them
//! (`Waiting`). Most pictures take a few turns. That spray would take some
//! 300, and `oceanhuna`'s dive some 600 (43 ms a picture at four pixels a
//! point on an RTX 2080 Super, so that two pictures in three were lost), so
//! past [`TURNS`] the GPU mixes the rest in one pass after all, with its
//! rounding allowed for (`fs_blended`): 8 ms. *Measured* against the
//! software picture of two of its frames (2027-01-02): 0.16 and 0.24% more
//! of the points are over one level off, none more over 16.

use model3::draw::{Item, List};
use model3::pci13::{level_from, SheetsSent, LEVELS, SHEETS, SHEET_HEIGHT, SHEET_WIDTH};
use model3::scene::Points;
use model3::tiles;
use std::sync::Arc;

/// The picture's format: red, green, blue and 255, as they are.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The same with a number a pixel beside it, where the device has it
/// (`features`): the `Item::once` of what last went over the pixel.
const DEPTH_ONCE: wgpu::TextureFormat = wgpu::TextureFormat::Depth32FloatStencil8;

/// Device features to ask for, where the adapter has them: without,
/// see-through polygons that should go over a point once
/// (`model3::draw::Item::once`) go over it each time.
pub fn features(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wgpu::Features::DEPTH32FLOAT_STENCIL8
}
/// The Model 2 player's picture styles as a Model 3 picture has them
/// (docs/play.md, "Picture styles"), set with [`Renderer::set_styles`]:
/// edge smoothing, glow and the Comic look. The default draws the picture
/// as it always was, with nothing more done.
#[derive(Clone, Debug, Default)]
pub struct Styles {
    /// Edge smoothing: samples a pixel, 1 (off), 4 or 8. Not the GPU's
    /// multisampling: a polygon that is not solid is mixed by the shader
    /// with a copy of what is behind it, which a multisampled picture would
    /// need a sample at a time. The picture is drawn 2 (for 4) or 3 (for 8:
    /// 9 samples) times as large each way and each pixel is the mean of
    /// its points, so every sample is mixed as the software picture mixes.
    pub samples: u32,
    /// Glow (bloom) strength in percent, 0 (off) to 100: the Model 2
    /// renderer's chain (`crate::bloom`) over the picture before the 2D
    /// layer in front, which stays sharp. The 2D layer behind is in the
    /// picture the polygons are mixed with, so its bright parts glow too.
    pub bloom: u8,
    /// More of the glow's levels (halvings), for a picture drawn larger
    /// than the window's so the glow spreads as far over it (a photo:
    /// as Model 2's `PhotoRequest::bloom_levels`). 0 in the window.
    pub bloom_levels: u32,
    /// The Comic look (`model2::look`): the lit polygons' light in bands
    /// with halftone dots in the darkest, and the ink pass's outlines
    /// (`crate::look::Ink`) from an ID pass of the polygons.
    pub look: Option<Arc<model2::look::Look>>,
}

impl Styles {
    /// How many times as large each way the picture is drawn.
    pub fn factor(&self) -> u32 {
        match self.samples {
            0 | 1 => 1,
            2..=4 => 2,
            _ => 3,
        }
    }

    /// The look, if it draws anything.
    fn look(&self) -> Option<&model2::look::Look> {
        self.look.as_deref().filter(|l| l.active())
    }

    /// Whether anything is done beyond the plain picture.
    pub fn any(&self) -> bool {
        self.factor() > 1 || self.bloom > 0 || self.look().is_some()
    }
}

/// The styles' passes and pictures (`Renderer::finish`), made when a
/// style is first on.
struct Post {
    finish: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    bloom: crate::bloom::Bloom,
    ink: crate::look::Ink,
    /// The glow's stand-in when there is none.
    none: wgpu::TextureView,
    /// The frame (`m3_layer.wgsl`) the 2D layer in front is drawn over
    /// the finished picture with.
    frame: wgpu::Buffer,
    /// The finished picture, the inked one, and the ID pass's IDs and 1/z,
    /// each at the size last drawn.
    out: Option<wgpu::Texture>,
    inked: Option<wgpu::Texture>,
    ids: Option<(wgpu::Texture, wgpu::Texture)>,
    /// The scene's typical distance, steadied over pictures (the ink's
    /// fade, as the Model 2 look's).
    typical: Option<f32>,
}

impl Post {
    fn new(device: &wgpu::Device) -> Post {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("m3 finish"),
            source: wgpu::ShaderSource::Wgsl(include_str!("m3_post.wgsl").into()),
        });
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("m3 finish"),
            entries: &[
                crate::uniform(0, fragment),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fragment,
                    ty: sampled(wgpu::TextureSampleType::Float { filterable: false }),
                    count: None,
                },
                crate::filterable(2),
                crate::sampler(3),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("m3 finish"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let finish = crate::pipes::build(
            device,
            "m3 finish",
            &wgpu::RenderPipelineDescriptor {
                label: Some("m3 finish"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("m3 glow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let none = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("m3 no glow"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::temporal::AUX_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        Post {
            finish,
            layout,
            sampler,
            bloom: crate::bloom::Bloom::new(device),
            ink: crate::look::Ink::new(device),
            none,
            frame: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("m3 over frame"),
                size: 64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            out: None,
            inked: None,
            ids: None,
            typical: None,
        }
    }
}

/// `kept` if it is `w` by `h`, else a new texture to draw into and read.
fn kept(
    device: &wgpu::Device,
    kept: &mut Option<wgpu::Texture>,
    label: &str,
    (w, h): (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    match kept {
        Some(t) if t.width() == w && t.height() == h => t.clone(),
        // The old one goes first: the two at once may not fit.
        _ => {
            *kept = None;
            kept.insert(texture(device, label, w, h, format, true)).clone()
        }
    }
}

/// The scene's typical distance: where half the area of the picture's
/// solid polygons, by their mean 1/z, is further (the Model 2 look's
/// `depth_reference`, for its fade).
fn typical_distance(list: &List) -> Option<f32> {
    let mut items: Vec<(f32, f32)> = list
        .items
        .iter()
        .filter(|i| !i.mixed)
        .filter_map(|item| {
            let s = list.spots(item);
            let n = s.len();
            let area =
                (0..n).map(|i| s[i][0] * s[(i + 1) % n][1] - s[(i + 1) % n][0] * s[i][1]).sum::<f32>().abs() / 2.0;
            let iz = s.iter().map(|p| p[2]).sum::<f32>() / n.max(1) as f32;
            (area > 0.0 && iz > 0.0).then_some((iz, area))
        })
        .collect();
    let total: f32 = items.iter().map(|i| i.1).sum();
    if total <= 0.0 {
        return None;
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut acc = 0.0;
    for (iz, area) in items {
        acc += area;
        if acc >= total / 2.0 {
            return Some(1.0 / iz);
        }
    }
    None
}

/// The frame's uniform (`m3.wgsl`'s `Frame`): the picture's size in
/// points, its scale and how far it goes beyond the layers, then the
/// look's bands and dots, and whether the 2D layer behind is left out of
/// the picture's alpha.
fn frame_words(list: &List, scale: u32, beyond: i32, toon: [f32; 12], behind_apart: bool) -> [u8; 64] {
    let mut words = [
        list.width as f32,
        list.height as f32,
        scale as f32,
        beyond as f32,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    words[4..].copy_from_slice(&toon);
    words[7] = if behind_apart { 1.0 } else { 0.0 };
    let mut out = [0; 64];
    for (at, f) in words.into_iter().enumerate() {
        out[4 * at..4 * at + 4].copy_from_slice(&f.to_le_bytes());
    }
    out
}

/// A corner's words: three floats of place, four of texture, light and
/// glint, four of colour, one of shine, four of haze, and eight words of
/// texture.
const CORNER_WORDS: usize = 3 + 4 + 4 + 1 + 4 + 4 + 4;

/// Corners to draw together: whether they are a polygon that is mixed
/// with what is behind it, their view's rectangle, which they are, the
/// polygon's `Item::once` and `Item::layer`, and for a mixed polygon
/// the rectangle its corners are in (left, top, right, bottom).
type Run = (bool, [f32; 4], std::ops::Range<u32>, u32, u32, [f32; 4]);

/// The side, in points, of the squares the picture is cut into to say
/// which polygons that are not solid may lie over which (`Waiting`).
/// Small ones tell neighbours from polygons that overlap: `daytona2`'s
/// windows and smoke at a race's start take 281 turns with 2, where 16
/// made 524 of them; with 1 it is 266, and looking costs more.
const SQUARE: u32 = 2;
/// How many turns (`Waiting`) are mixed by the shader, exactly. What lies
/// over more than that is drawn in one more pass, mixed by the GPU: a level
/// or so off, under so many others, where each turn costs a pass and a copy
/// (the module's comment).
const TURNS: u32 = 16;

/// A run that waits for its turn: polygons that are not solid are
/// drawn in turns, each turn a pass of its own that reads the picture
/// as the turns before left it. A run's turn is the one after the last
/// turn of any run before it that touches a square it touches, so the
/// runs of one turn lie clear of each other, and two that meet are
/// drawn in the order they came. The turn, the view's rectangle and
/// the rectangle the run is in (in pixels), the corners, whether it is
/// mixed, and its number (`Item::once` counted round 1 to 255) or 0.
type Waiting = (u32, [u32; 4], [u32; 4], std::ops::Range<u32>, bool, u32);

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    solid: wgpu::RenderPipeline,
    mixed: wgpu::RenderPipeline,
    /// `mixed` for a pixel whose number is not the polygon's, which
    /// it then is: None where the device cannot keep the numbers.
    once: Option<wgpu::RenderPipeline>,
    /// `mixed` and `once` by the GPU's own mixing, for the polygons past
    /// the last of [`TURNS`].
    blended: wgpu::RenderPipeline,
    blended_once: Option<wgpu::RenderPipeline>,
    most_turns: u32,
    layer: wgpu::RenderPipeline,
    /// [`Renderer::layer`] for the layer in front: mixed by its alpha
    /// (`m3_layer.wgsl`), which is 1 but where `model3::tiles` fades
    /// writing sliding across out at the screen's sides.
    front: wgpu::RenderPipeline,
    polygons: wgpu::BindGroupLayout,
    layers: wgpu::BindGroupLayout,
    sheets: wgpu::Texture,
    /// The two layers' textures, behind and in front.
    layer_textures: [wgpu::Texture; 2],
    /// The picture, its depths, and the copy of the picture that
    /// polygons are mixed with (`behind`), at the size last drawn.
    target: Option<(wgpu::Texture, wgpu::Texture, wgpu::Texture)>,
    /// The picture's size and where the layers are (`frame` in the
    /// shaders), kept from one picture to the next.
    frame: wgpu::Buffer,
    /// The bind groups of the polygons and of the two layers, made again
    /// when the textures they name are.
    binds: Option<(wgpu::BindGroup, [wgpu::BindGroup; 2])>,
    /// The corners and the triangles, as large as the largest list yet,
    /// and the room the lists' words are made in.
    corners: Option<wgpu::Buffer>,
    ends: Option<wgpu::Buffer>,
    words: Vec<[u32; CORNER_WORDS]>,
    end_words: Vec<u32>,
    turns: Vec<u32>,
    /// The Comic look's ID pass (`m3.wgsl`'s `fs_id`), and the 2D layer
    /// drawn over a finished picture, with no depths.
    id: wgpu::RenderPipeline,
    over: wgpu::RenderPipeline,
    /// The picture styles, their passes, and whether the picture last
    /// drawn is theirs (`Post::out`).
    styles: Styles,
    post: Option<Post>,
    styled: bool,
}

/// The sheets' points as the bytes the GPU takes, low byte first: as
/// they are in memory on a little-endian host (11 MB in all), made so
/// elsewhere.
fn bytes_of_points(points: &[u16]) -> std::borrow::Cow<'_, [u8]> {
    #[cfg(target_endian = "little")]
    // SAFETY: a u16's two bytes, in order, each a valid u8.
    return unsafe { std::slice::from_raw_parts(points.as_ptr().cast::<u8>(), 2 * points.len()) }.into();
    #[cfg(not(target_endian = "little"))]
    return points.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<u8>>().into();
}

/// `words` as the bytes the GPU takes, low byte first.
fn bytes_of(words: &[u32]) -> std::borrow::Cow<'_, [u8]> {
    #[cfg(target_endian = "little")]
    // SAFETY: a u32's four bytes, in order, each a valid u8.
    return unsafe { std::slice::from_raw_parts(words.as_ptr().cast::<u8>(), 4 * words.len()) }.into();
    #[cfg(not(target_endian = "little"))]
    return words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>().into();
}

/// `buffer` with `bytes` (words) in it: written into, or made anew when it is
/// too small (half as large again, so a list growing is not a buffer a
/// picture).
fn fill(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buffer: &mut Option<wgpu::Buffer>,
    label: &str,
    bytes: &[u8],
    usage: wgpu::BufferUsages,
) {
    let size = (bytes.len() as u64).max(4).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT);
    if buffer.as_ref().is_none_or(|b| b.size() < size) {
        *buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size + size / 2,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    // (Words: a whole number of four bytes, as writes must be.)
    if !bytes.is_empty() {
        queue.write_buffer(buffer.as_ref().expect("made above"), 0, bytes);
    }
}

/// A texture to draw into and read back (`drawn`), or one to fill and
/// read in a shader.
fn texture(
    device: &wgpu::Device,
    label: &str,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    drawn: bool,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: if drawn {
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING
        } else {
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST
        },
        view_formats: &[],
    })
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty, count: None }
}

fn uniform() -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

fn sampled(sample_type: wgpu::TextureSampleType) -> wgpu::BindingType {
    wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }
}

/// The share of its colour a polygon shows, as a float's bits, if it
/// is the same at every corner (0 if not, or if the share is nothing).
/// The software picture then has exactly that share at every point (an
/// unlit polygon's is 1, and a colour times 1 is the colour), where a
/// GPU's own mixing of the corners' shares comes out a hair under or
/// over, and a level under where the colour is a whole number.
fn one_share(spots: &[[f32; 7]]) -> u32 {
    let share = |s: &[f32; 7]| (s[5] / s[2]).to_bits();
    match spots.first().map(share) {
        Some(first) if spots.iter().all(|s| share(s) == first && s[2] > 0.0) => first,
        _ => 0,
    }
}

/// The words of a corner of `item`, whose `one_share` is `share`: the
/// first seven are the corner's own, for the caller to put in.
fn corner(item: &Item, share: u32) -> [u32; CORNER_WORDS] {
    let mut out = [0; CORNER_WORDS];
    // The haze: its colour in one number (red, green and blue a byte
    // each), then the share at no depth, for each unit of depth, and
    // the most.
    let [red, green, blue] = item.haze.colour.map(|c| c.clamp(0.0, 255.0) as u32);
    let most = if item.haze.none() { 0.0 } else { item.haze.most };
    let [r, g, b] = item.colour;
    let haze = (red << 16 | green << 8 | blue) as f32;
    let floats = [r, g, b, item.level as f32, item.shine, haze, item.haze.from, item.haze.by, most];
    out[7..16].copy_from_slice(&floats.map(f32::to_bits));
    if let Some(t) = item.texture {
        let (kind, from) = match t.points {
            Points::Fives => (0, 0),
            // Bit 12: its low four bits are how solid.
            Points::Fours => (1, 0x100),
            Points::Threes => (1, 0),
            Points::Grey(from) => (2, from),
            // The same, and bit 12 with where how solid is in bits 13 on.
            Points::GreySolid(from, solid) => (2, from | 0x100 | (solid & 15) << 9),
            Points::Grey8(from) => (3, from),
        };
        let flags = 1
            | kind << 1
            | (from & 15) << 4
            | (from & 0x1f00) << 4
            | u32::from(t.mirror[0]) << 9
            | u32::from(t.mirror[1]) << 10
            | u32::from(t.cut_out) << 11;
        out[16..23].copy_from_slice(&[
            t.sheet as u32,
            t.x as u32,
            t.y as u32,
            flags,
            t.width as u32,
            t.height as u32,
            t.unit,
        ]);
    }
    out[23] = share;
    out
}

impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Renderer {
        let module = |label: &str, source: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let (shader, layer_shader) =
            (module("m3", include_str!("m3.wgsl")), module("m3 layer", include_str!("m3_layer.wgsl")));
        let group = |label: &str, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        let float = wgpu::TextureSampleType::Float { filterable: false };
        // The sheets, and the picture as it was (`behind`).
        let polygons = group(
            "m3",
            &[entry(0, uniform()), entry(1, sampled(wgpu::TextureSampleType::Uint)), entry(2, sampled(float))],
        );
        let layers = group("m3 layer", &[entry(0, uniform()), entry(1, sampled(float))]);
        let layout = |label: &str, group: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            })
        };
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x4, 5 => Float32, 6 => Float32x4, 3 => Uint32x4, 4 => Uint32x4];
        let corners = [Some(wgpu::VertexBufferLayout {
            array_stride: 4 * CORNER_WORDS as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        // What is nearer has the greater depth (one over its distance).
        let numbers = device.features().contains(wgpu::Features::DEPTH32FLOAT_STENCIL8);
        let depth_with = |write: bool, compare: wgpu::CompareFunction, once: bool| {
            let face = wgpu::StencilFaceState {
                compare: wgpu::CompareFunction::NotEqual,
                pass_op: wgpu::StencilOperation::Replace,
                ..Default::default()
            };
            Some(wgpu::DepthStencilState {
                format: if numbers { DEPTH_ONCE } else { DEPTH },
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: if once {
                    wgpu::StencilState { front: face, back: face, read_mask: !0, write_mask: !0 }
                } else {
                    Default::default()
                },
                bias: Default::default(),
            })
        };
        let depth = |write: bool, compare: wgpu::CompareFunction| depth_with(write, compare, false);
        let pipeline = |label: &str,
                        module: &wgpu::ShaderModule,
                        layout: &wgpu::PipelineLayout,
                        (vs, fs): (&str, &str),
                        buffers: &[Option<wgpu::VertexBufferLayout>],
                        depth_stencil: Option<wgpu::DepthStencilState>,
                        blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let polygon_layout = layout("m3", &polygons);
        // What is as far off as what is there goes over it, as in
        // `model3::draw` (`vs2`'s gauge is a bar on a black box, both
        // as far off).
        let greater = wgpu::CompareFunction::GreaterEqual;
        let solid =
            pipeline("m3 solid", &shader, &polygon_layout, ("vs", "fs_solid"), &corners, depth(true, greater), None);
        let mixed =
            pipeline("m3 mixed", &shader, &polygon_layout, ("vs", "fs_mixed"), &corners, depth(false, greater), None);
        let once = numbers.then(|| {
            pipeline(
                "m3 once",
                &shader,
                &polygon_layout,
                ("vs", "fs_mixed"),
                &corners,
                depth_with(false, greater, true),
                None,
            )
        });
        // What is drawn comes times its alpha (`fs_blended`).
        let part = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let blend = Some(wgpu::BlendState { color: part, alpha: part });
        let blended = |label: &str, once: bool| {
            let depth = depth_with(false, greater, once);
            pipeline(label, &shader, &polygon_layout, ("vs", "fs_blended"), &corners, depth, blend)
        };
        let blended_once = numbers.then(|| blended("m3 blended once", true));
        let blended = blended("m3 blended", false);
        let layer_layout = layout("m3 layer", &layers);
        let layer = pipeline(
            "m3 layer",
            &layer_shader,
            &layer_layout,
            ("vs_layer", "fs_layer"),
            &[],
            depth(false, wgpu::CompareFunction::Always),
            None,
        );
        // The layer in front over what is under it, by its alpha (1, the
        // point alone, but for writing faded at the screen's sides).
        let mix = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let front = pipeline(
            "m3 front",
            &layer_shader,
            &layer_layout,
            ("vs_layer", "fs_layer"),
            &[],
            depth(false, wgpu::CompareFunction::Always),
            Some(mix),
        );
        let over = pipeline("m3 over", &layer_shader, &layer_layout, ("vs_layer", "fs_layer"), &[], None, Some(mix));
        let target = |format: wgpu::TextureFormat| {
            Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })
        };
        let id = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("m3 id"),
            layout: Some(&polygon_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &corners,
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth(true, greater),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_id"),
                compilation_options: Default::default(),
                targets: &[target(crate::look::ID_FORMAT), target(crate::look::IZ_FORMAT)],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sheets = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("m3 sheets"),
            size: wgpu::Extent3d {
                width: SHEET_WIDTH as u32,
                height: (SHEETS * SHEET_HEIGHT) as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: LEVELS as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let (w, h) = (tiles::WIDTH as u32, tiles::HEIGHT as u32);
        let layer_textures =
            [texture(device, "m3 layer", w, h, FORMAT, false), texture(device, "m3 layer", w, h, FORMAT, false)];
        Renderer {
            device: device.clone(),
            queue: queue.clone(),
            solid,
            mixed,
            once,
            blended,
            blended_once,
            most_turns: TURNS,
            layer,
            polygons,
            layers,
            sheets,
            layer_textures,
            target: None,
            frame: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("m3 frame"),
                size: 64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            binds: None,
            corners: None,
            ends: None,
            words: Vec::new(),
            end_words: Vec::new(),
            turns: Vec::new(),
            id,
            front,
            over,
            styles: Styles::default(),
            post: None,
            styled: false,
        }
    }

    /// Draw the pictures from now on with `styles` ([`Styles`]); the
    /// default, as they always were. What they kept is let go when they
    /// are all off.
    pub fn set_styles(&mut self, styles: Styles) {
        if !styles.any() {
            if let Some(p) = &mut self.post {
                (p.out, p.inked, p.ids, p.typical) = (None, None, None, None);
                p.bloom.release();
            }
        } else if styles.look().is_none() {
            if let Some(p) = &mut self.post {
                (p.inked, p.ids) = (None, None);
            }
        }
        self.styles = styles;
    }

    /// Let go of the picture's textures and the styles' (a draw that
    /// failed, before one of another size is tried); the next draw makes
    /// them again.
    pub fn release_target(&mut self) {
        (self.target, self.binds) = (None, None);
        if let Some(p) = &mut self.post {
            (p.out, p.inked, p.ids) = (None, None, None);
            p.bloom.release();
        }
    }

    /// The styles the pictures are drawn with.
    pub fn styles(&self) -> &Styles {
        &self.styles
    }

    /// The textures the polygons drawn from now on have:
    /// `pci13::Device::sheets`. They are 11 MB, so this is for when they
    /// have changed, not for every picture.
    pub fn send_sheets(&mut self, sheets: &[u16]) {
        if sheets.len() != level_from(LEVELS) {
            return;
        }
        // Each size of the sheets is a size of the texture.
        for level in 0..LEVELS {
            let points = &sheets[level_from(level)..level_from(level + 1)];
            let bytes = bytes_of_points(points);
            let (width, height) = ((SHEET_WIDTH >> level) as u32, ((SHEETS * SHEET_HEIGHT) >> level) as u32);
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { mip_level: level as u32, ..self.sheets.as_image_copy() },
                &bytes,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(2 * width), rows_per_image: None },
                wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            );
        }
    }

    /// What of the sheets changed (`pci13::Device::take_sheet_parts`):
    /// all of them ([`Renderer::send_sheets`]) or the parts, each sent
    /// to its place in the texture, not the whole 11 MB.
    pub fn send_sheets_sent(&mut self, sent: &SheetsSent) {
        let parts = match sent {
            SheetsSent::Whole(sheets) => return self.send_sheets(sheets),
            SheetsSent::Parts(parts) => parts,
        };
        for p in parts.iter().filter(|p| p.level < LEVELS && p.width * p.height == p.points.len()) {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    mip_level: p.level as u32,
                    origin: wgpu::Origin3d { x: p.x as u32, y: p.y as u32, z: 0 },
                    ..self.sheets.as_image_copy()
                },
                &bytes_of_points(&p.points),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(2 * p.width as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d { width: p.width as u32, height: p.height as u32, depth_or_array_layers: 1 },
            );
        }
    }

    /// Draw `list` with the textures last sent ([`Renderer::send_sheets`]),
    /// over the 2D layers behind (`layers.0`) and under those in front
    /// (`tiles::Device::layers`: four bytes a point), `scale` pixels a
    /// point; the layers are the screen's, and then in the middle of a
    /// wider picture, or as wide as it (`layers_widened`). The picture: `list.width * scale` by `list.height * scale`
    /// of [`FORMAT`], kept until the next is drawn.
    ///
    /// With picture styles on ([`Renderer::set_styles`]) the polygons and
    /// the 2D layer behind are drawn as large as edge smoothing asks, the
    /// look's bands in the shader and its ink over them, then brought to
    /// the picture's size with the glow added, and the layer in front
    /// drawn over that ([`Renderer::finish`]).
    pub fn draw(&mut self, list: &List, layers: Option<(&[u8], &[u8])>, scale: u32) -> &wgpu::Texture {
        self.draw_with(list, layers, scale, true)
    }

    /// [`Renderer::draw`] with no styles, whatever is set: the arcade
    /// original (the picture page's Compare). What the styles keep stays.
    pub fn draw_original(&mut self, list: &List, layers: Option<(&[u8], &[u8])>, scale: u32) -> &wgpu::Texture {
        self.draw_with(list, layers, scale, false)
    }

    fn draw_with(&mut self, list: &List, layers: Option<(&[u8], &[u8])>, scale: u32, styles: bool) -> &wgpu::Texture {
        let out_scale = scale.max(1);
        let styled = styles && self.styles.any();
        let look = self.styles.look.clone().filter(|l| styled && l.active());
        // As large as edge smoothing asks, as the GPU can.
        let k = if styled {
            let most = self.device.limits().max_texture_dimension_2d;
            let widest = (list.width.max(list.height) as u32 * out_scale).max(1);
            self.styles.factor().min(most / widest).max(1)
        } else {
            1
        };
        let scale = out_scale * k;
        let (w, h) = (list.width as u32 * scale, list.height as u32 * scale);
        if self.target.as_ref().is_none_or(|t| t.0.width() != w || t.0.height() != h) {
            // The old ones go first: the two at once may not fit (a photo
            // tried again smaller after the GPU ran out of memory).
            (self.target, self.binds) = (None, None);
            self.target = Some((
                texture(&self.device, "m3 picture", w, h, FORMAT, true),
                texture(&self.device, "m3 depth", w, h, if self.once.is_some() { DEPTH_ONCE } else { DEPTH }, true),
                texture(&self.device, "m3 behind", w, h, FORMAT, false),
            ));
            self.binds = None;
        }
        // The views' backdrops go over the layers behind by their shares
        // (`List::under`), as in the software's picture.
        let made: (Vec<u8>, Vec<u8>);
        let layers = match layers {
            _ if list.backdrops.is_empty() => layers,
            Some((behind, front)) => {
                let across = behind.len() / (4 * tiles::HEIGHT);
                let mut behind = behind.to_vec();
                list.under(&mut behind, across, list.more as isize - (across as isize - tiles::WIDTH as isize) / 2);
                made = (behind, front.to_vec());
                Some((&made.0[..], &made.1[..]))
            }
            None => {
                let mut behind = vec![0; 4 * list.width * tiles::HEIGHT];
                list.under(&mut behind, list.width, 0);
                made = (behind, vec![0; 4 * list.width * tiles::HEIGHT]);
                Some((&made.0[..], &made.1[..]))
            }
        };
        // The layers are the screen's size or, made wider, the picture's.
        let across = layers.map_or(0, |(behind, _)| behind.len() / (4 * tiles::HEIGHT));
        let beyond = list.more as i32 - (across as i32 - tiles::WIDTH as i32) / 2;
        if layers.is_some() && self.layer_textures[0].width() as usize != across {
            let (w, h) = (across as u32, tiles::HEIGHT as u32);
            self.layer_textures = [(); 2].map(|()| texture(&self.device, "m3 layer", w, h, FORMAT, false));
            self.binds = None;
        }
        if let Some((behind, front)) = layers {
            for (t, rgba) in self.layer_textures.iter().zip([behind, front]) {
                self.queue.write_texture(
                    t.as_image_copy(),
                    rgba,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * t.width()), rows_per_image: None },
                    t.size(),
                );
            }
        }
        // The corners, a fan a polygon, and what to draw of them: runs
        // of solid polygons in one view, then the others one by one.
        // Each corner is sent once, and the triangles as the numbers of
        // theirs.
        let (mut words, mut ends) = (std::mem::take(&mut self.words), std::mem::take(&mut self.end_words));
        words.clear();
        ends.clear();
        let (mut count, mut runs): (u32, Vec<Run>) = (0, Vec::new());
        for item in &list.items {
            let first = count;
            let spots = list.spots(item);
            let share = one_share(spots);
            let of = words.len() as u32;
            for k in 1..(spots.len() as u32).saturating_sub(1) {
                ends.extend([of, of + k, of + k + 1]);
                count += 3;
            }
            let shared = corner(item, share);
            words.extend(spots.iter().map(|spot| {
                let mut words = shared;
                words[..7].copy_from_slice(&spot.map(f32::to_bits));
                words
            }));
            match runs.last_mut() {
                Some((false, clip, run, _, layer, _)) if !item.mixed && *clip == item.clip && *layer == item.layer => {
                    run.end = count
                }
                _ if count != first => {
                    let side = |i: usize, most: bool| {
                        let all = spots.iter().map(|s| s[i]);
                        if most {
                            all.fold(f32::NEG_INFINITY, f32::max)
                        } else {
                            all.fold(f32::INFINITY, f32::min)
                        }
                    };
                    let within = [side(0, false), side(1, false), side(0, true), side(1, true)];
                    runs.push((item.mixed, item.clip, first..count, item.once, item.layer, within))
                }
                _ => {}
            }
        }
        let toon = crate::look::toon_params(look.as_deref(), h as f32);
        self.queue.write_buffer(&self.frame, 0, &frame_words(list, scale, beyond, toon, look.is_some()));
        let (device, queue) = (&self.device, &self.queue);
        fill(
            device,
            queue,
            &mut self.corners,
            "m3 corners",
            &bytes_of(words.as_flattened()),
            wgpu::BufferUsages::VERTEX,
        );
        fill(device, queue, &mut self.ends, "m3 triangles", &bytes_of(&ends), wgpu::BufferUsages::INDEX);
        (self.words, self.end_words) = (words, ends);
        let (picture, depth, behind) = self.target.clone().expect("made above");
        let (picture, depth, behind) = (&picture, &depth, &behind);
        if self.binds.is_none() {
            let bind = |layout: &wgpu::BindGroupLayout, textures: &[&wgpu::Texture]| {
                let views: Vec<wgpu::TextureView> =
                    textures.iter().map(|t| t.create_view(&Default::default())).collect();
                let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: self.frame.as_entire_binding() }];
                for (at, view) in views.iter().enumerate() {
                    entries.push(wgpu::BindGroupEntry {
                        binding: at as u32 + 1,
                        resource: wgpu::BindingResource::TextureView(view),
                    });
                }
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("m3"),
                    layout,
                    entries: &entries,
                })
            };
            let layers = self.layer_textures.each_ref().map(|t| bind(&self.layers, &[t]));
            self.binds = Some((bind(&self.polygons, &[&self.sheets, behind]), layers));
        }
        let (polygons, layer_binds) = self.binds.as_ref().expect("made above");
        let layer_binds = layers.map(|_| layer_binds);
        let (corners, ends) = (self.corners.as_ref().expect("filled"), self.ends.as_ref().expect("filled"));
        let (view, depth_view) = (picture.create_view(&Default::default()), depth.create_view(&Default::default()));
        let mut enc = self.device.create_command_encoder(&Default::default());
        // A pass for each of the views' layers, the depths begun again:
        // a layer goes over the ones before it, however near they are.
        // The 2D layers are behind the first and in front of the last.
        let mut groups: Vec<Vec<Run>> = Vec::new();
        for run in runs {
            match groups.last_mut() {
                Some(group) if group[0].4 == run.4 => group.push(run),
                _ => groups.push(vec![run]),
            }
        }
        if groups.is_empty() {
            groups.push(Vec::new());
        }
        // A pixel's number has eight bits: the polygons' numbers, as
        // they come, are counted round 1 to 255.
        let (mut last, mut number) = (0, 0);
        let passes = groups.len();
        // A pass: the first of the picture clears it, the first of a
        // layer the depths and the numbers.
        // With the Comic look, nothing (alpha 0) where no polygon is, for
        // the ink pass.
        let clear = if look.is_some() { wgpu::Color::TRANSPARENT } else { wgpu::Color::BLACK };
        let begin = |enc: &mut wgpu::CommandEncoder, first: bool, layer_first: bool| {
            let load = if first { wgpu::LoadOp::Clear(clear) } else { wgpu::LoadOp::Load };
            let depth_load = if layer_first { wgpu::LoadOp::Clear(0.0) } else { wgpu::LoadOp::Load };
            let number_load = if layer_first { wgpu::LoadOp::Clear(0) } else { wgpu::LoadOp::Load };
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("m3"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations { load: depth_load, store: wgpu::StoreOp::Store }),
                    stencil_ops: self
                        .once
                        .as_ref()
                        .map(|_| wgpu::Operations { load: number_load, store: wgpu::StoreOp::Store }),
                }),
                ..Default::default()
            })
            .forget_lifetime()
        };
        // The part of the picture (in pixels) drawn on since the copy
        // of it that polygons are mixed with was last the same.
        let mut drawn_on: Option<[u32; 4]> = None;
        let add = |to: &mut Option<[u32; 4]>, r: [u32; 4]| {
            *to = Some(to.map_or(r, |a| [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])]));
        };
        // The last turn to touch each square of the picture.
        let square = SQUARE * scale;
        let across = w.div_ceil(square) as usize;
        let mut turns = std::mem::take(&mut self.turns);
        turns.resize(across * h.div_ceil(square) as usize, 0);
        // The runs the look's ID pass draws: its layer, view and corners.
        let mut id_runs: Vec<(usize, [u32; 4], std::ops::Range<u32>)> = Vec::new();
        for (nth, group) in groups.into_iter().enumerate() {
            let mut pass = begin(&mut enc, nth == 0, true);
            let layer = |pass: &mut wgpu::RenderPass, which: usize| {
                if let Some(binds) = &layer_binds {
                    pass.set_scissor_rect(0, 0, w, h);
                    pass.set_pipeline(if which == 1 { &self.front } else { &self.layer });
                    pass.set_bind_group(0, &binds[which], &[]);
                    pass.draw(0..3, 0..1);
                }
            };
            if nth == 0 {
                layer(&mut pass, 0);
                add(&mut drawn_on, [0, 0, w, h]);
            }
            pass.set_bind_group(0, polygons, &[]);
            pass.set_vertex_buffer(0, corners.slice(..));
            pass.set_index_buffer(ends.slice(..), wgpu::IndexFormat::Uint32);
            // The solid runs at the head of a layer are drawn as they
            // come; from the first that is mixed, each waits its turn.
            turns.fill(0);
            let mut waiting: Vec<Waiting> = Vec::new();
            for (mixed, clip, run, once, _, within) in group {
                // A point is in a view when its middle is.
                let edge = |v: f32, most: u32| ((v - 0.5).ceil().max(0.0) as u32).min(most / scale) * scale;
                let view = [edge(clip[0], w), edge(clip[1], h), edge(clip[2], w), edge(clip[3], h)];
                if view[2] <= view[0] || view[3] <= view[1] {
                    continue;
                }
                if look.is_some() {
                    id_runs.push((nth, view, run.clone()));
                }
                if !mixed && waiting.is_empty() {
                    add(&mut drawn_on, view);
                    pass.set_scissor_rect(view[0], view[1], view[2] - view[0], view[3] - view[1]);
                    pass.set_pipeline(&self.solid);
                    pass.draw_indexed(run, 0, 0..1);
                    continue;
                }
                // The pixels the run can touch, with one to spare.
                let low = |v: f32, least: u32| (v.floor().max(0.0) as u32).saturating_mul(scale).max(least);
                let high =
                    |v: f32, most: u32| (v.ceil().max(0.0) as u32).saturating_add(1).saturating_mul(scale).min(most);
                let on = if mixed {
                    [
                        low(within[0], view[0]),
                        low(within[1], view[1]),
                        high(within[2], view[2]),
                        high(within[3], view[3]),
                    ]
                } else {
                    view
                };
                if on[2] <= on[0] || on[3] <= on[1] {
                    continue;
                }
                let mut mine = 0;
                if mixed && once != 0 && self.once.is_some() {
                    if once != last {
                        (last, number) = (once, number % 255 + 1);
                    }
                    mine = number;
                }
                let squares = move || {
                    let (x, y) = (on[0] / square..=(on[2] - 1) / square, on[1] / square..=(on[3] - 1) / square);
                    y.flat_map(move |y| x.clone().map(move |x| y as usize * across + x as usize))
                };
                let turn = 1 + squares().map(|at| turns[at]).max().unwrap_or(0);
                squares().for_each(|at| turns[at] = turn);
                waiting.push((turn, view, on, run, mixed, mine));
            }
            // (The last turn has all that is left, as they come.)
            let most = self.most_turns + 1;
            waiting.iter_mut().for_each(|run| run.0 = run.0.min(most));
            waiting.sort_by_key(|run| run.0);
            let mut now = 0;
            for (turn, view, on, run, mixed, mine) in waiting {
                if turn != now {
                    // A new turn: the copy is made the same as the
                    // picture where that has been drawn on, between
                    // two passes.
                    now = turn;
                    drop(pass);
                    if let Some(all) = drawn_on.take_if(|_| turn < most) {
                        let from = wgpu::Origin3d { x: all[0], y: all[1], z: 0 };
                        enc.copy_texture_to_texture(
                            wgpu::TexelCopyTextureInfo { origin: from, ..picture.as_image_copy() },
                            wgpu::TexelCopyTextureInfo { origin: from, ..behind.as_image_copy() },
                            wgpu::Extent3d {
                                width: all[2] - all[0],
                                height: all[3] - all[1],
                                depth_or_array_layers: 1,
                            },
                        );
                    }
                    pass = begin(&mut enc, false, false);
                    pass.set_bind_group(0, polygons, &[]);
                    pass.set_vertex_buffer(0, corners.slice(..));
                    pass.set_index_buffer(ends.slice(..), wgpu::IndexFormat::Uint32);
                }
                add(&mut drawn_on, on);
                pass.set_scissor_rect(view[0], view[1], view[2] - view[0], view[3] - view[1]);
                pass.set_pipeline(&self.solid);
                pass.draw_indexed(run.clone(), 0, 0..1);
                if mixed {
                    let (once, mixed) = match turn < most {
                        true => (&self.once, &self.mixed),
                        false => (&self.blended_once, &self.blended),
                    };
                    match once.as_ref().filter(|_| mine != 0) {
                        Some(pipeline) => {
                            pass.set_pipeline(pipeline);
                            pass.set_stencil_reference(mine);
                        }
                        None => pass.set_pipeline(mixed),
                    }
                    pass.draw_indexed(run, 0, 0..1);
                }
            }
            // With styles, the layer in front goes over the finished
            // picture (`finish`).
            if nth + 1 == passes && !styled {
                layer(&mut pass, 1);
            }
        }
        self.turns = turns;
        self.styled = styled;
        if styled {
            let front = layers.is_some();
            return self.finish(enc, list, picture, depth, &id_runs, (out_scale, k, beyond), front);
        }
        self.queue.submit([enc.finish()]);
        &self.target.as_ref().expect("made above").0
    }

    /// The styles' passes after the polygons, in `enc`, which is then
    /// sent: the look's ID pass of `id_runs` and its ink over `picture`,
    /// the picture brought down `k` times each way to `out_scale` pixels a
    /// point with the glow added, and the 2D layer in front over it
    /// (`front`). The finished picture.
    #[allow(clippy::too_many_arguments)]
    fn finish(
        &mut self,
        mut enc: wgpu::CommandEncoder,
        list: &List,
        picture: &wgpu::Texture,
        depth: &wgpu::Texture,
        id_runs: &[(usize, [u32; 4], std::ops::Range<u32>)],
        (out_scale, k, beyond): (u32, u32, i32),
        front: bool,
    ) -> &wgpu::Texture {
        let device = self.device.clone();
        let post = self.post.get_or_insert_with(|| Post::new(&device));
        let (w, h) = (picture.width(), picture.height());
        let size = (w / k, h / k);
        let mut current = picture.create_view(&Default::default());
        if let Some(look) = self.styles.look.as_deref().filter(|l| l.active()) {
            let (ids, iz) = match &post.ids {
                Some((a, b)) if a.width() == w && a.height() == h => (a.clone(), b.clone()),
                _ => post
                    .ids
                    .insert((
                        texture(&device, "m3 ids", w, h, crate::look::ID_FORMAT, true),
                        texture(&device, "m3 iz", w, h, crate::look::IZ_FORMAT, true),
                    ))
                    .clone(),
            };
            let (ids, iz) = (ids.create_view(&Default::default()), iz.create_view(&Default::default()));
            let depth_view = depth.create_view(&Default::default());
            let (polygons, _) = self.binds.as_ref().expect("made by draw");
            let (corners, ends) = (self.corners.as_ref().expect("filled"), self.ends.as_ref().expect("filled"));
            fn colour(view: &wgpu::TextureView, first: bool) -> Option<wgpu::RenderPassColorAttachment<'_>> {
                let load = if first { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })
            }
            // A pass a layer of the views, the depths begun again, as the
            // picture's.
            let layers = id_runs.iter().map(|r| r.0 + 1).max().unwrap_or(1);
            for nth in 0..layers {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("m3 id"),
                    color_attachments: &[colour(&ids, nth == 0), colour(&iz, nth == 0)],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: self
                            .once
                            .as_ref()
                            .map(|_| wgpu::Operations { load: wgpu::LoadOp::Clear(0), store: wgpu::StoreOp::Store }),
                    }),
                    ..Default::default()
                });
                pass.set_pipeline(&self.id);
                pass.set_bind_group(0, polygons, &[]);
                pass.set_vertex_buffer(0, corners.slice(..));
                pass.set_index_buffer(ends.slice(..), wgpu::IndexFormat::Uint32);
                for (_, view, run) in id_runs.iter().filter(|r| r.0 == nth) {
                    pass.set_scissor_rect(view[0], view[1], view[2] - view[0], view[3] - view[1]);
                    pass.draw_indexed(run.clone(), 0, 0..1);
                }
            }
            // The scene's typical distance, steadied over pictures (a cut
            // starts it again), as the Model 2 look's.
            let now = typical_distance(list).unwrap_or(100.0);
            let typical = match post.typical {
                Some(prev) if (0.5..2.0).contains(&(now / prev)) => (prev.ln() * 0.8 + now.ln() * 0.2).exp(),
                _ => now,
            };
            post.typical = Some(typical);
            let params = crate::look::ink_params(look, w, h, typical);
            let inked = kept(&device, &mut post.inked, "m3 inked", (w, h), FORMAT).create_view(&Default::default());
            post.ink.encode(&device, &mut enc, &params, &current, &ids, &iz, &inked, FORMAT);
            current = inked;
        }
        let bloom = self.styles.bloom.min(100);
        let glow = match bloom {
            0 => post.none.clone(),
            _ => post.bloom.encode(&device, &mut enc, &current, w, h, k - 1 + self.styles.bloom_levels),
        };
        let out = kept(&device, &mut post.out, "m3 styled", size, FORMAT);
        let out_view = out.create_view(&Default::default());
        let params: Vec<u8> = [k as f32, f32::from(bloom) / 100.0, size.0 as f32, size.1 as f32]
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        let params = wgpu::util::DeviceExt::create_buffer_init(
            &device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("m3 finish"),
                contents: &params,
                usage: wgpu::BufferUsages::UNIFORM,
            },
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("m3 finish"),
            layout: &post.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&current) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&glow) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&post.sampler) },
            ],
        });
        let over = front.then(|| {
            self.queue.write_buffer(&post.frame, 0, &frame_words(list, out_scale, beyond, [0.0; 12], false));
            let layer = self.layer_textures[1].create_view(&Default::default());
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("m3 over"),
                layout: &self.layers,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: post.frame.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&layer) },
                ],
            })
        });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("m3 finish"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &out_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&post.finish);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
            if let Some(over) = &over {
                pass.set_pipeline(&self.over);
                pass.set_bind_group(0, over, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        self.queue.submit([enc.finish()]);
        self.post.as_ref().and_then(|p| p.out.as_ref()).expect("made above")
    }

    /// The picture [`Renderer::draw`] last drew, if it has drawn one.
    pub fn drawn(&self) -> Option<&wgpu::Texture> {
        match self.styled {
            true => self.post.as_ref().and_then(|p| p.out.as_ref()),
            false => self.target.as_ref().map(|t| &t.0),
        }
    }
}

/// The list's solid polygons as triangles of (x, y, 1/z) in a picture
/// drawn `scale` pixels a point, each cut to its view's rectangle: the
/// depth photo mode's depth of field reads (`crate::PhotoPasses::depth`).
/// Polygons mixed with what is behind them have no depth of their own, as
/// a Model 2 photo's see-through ones have none.
pub fn depth_triangles(list: &List, scale: u32) -> Vec<f32> {
    let k = scale as f32;
    let mut out = Vec::new();
    for item in list.items.iter().filter(|i| !i.mixed) {
        let mut pts: Vec<[f32; 3]> = list.spots(item).iter().map(|s| [s[0] * k, s[1] * k, s[2]]).collect();
        let c = item.clip.map(|v| v * k);
        for (axis, edge, keep_above) in [(0, c[0], true), (0, c[2], false), (1, c[1], true), (1, c[3], false)] {
            if pts.len() < 3 {
                break;
            }
            pts = crate::photo::clip(&pts, axis, edge, keep_above);
        }
        for i in 1..pts.len().saturating_sub(1) {
            for v in [pts[0], pts[i], pts[i + 1]] {
                out.extend(v);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use model3::scene::{Haze, SOLID};

    /// A polygon over the rectangle `at` (left, top, right, bottom) of a
    /// picture `side` points square, `near` one over its depth, of one
    /// colour (each part of 255) and `level` solid, with no texture.
    /// Its corners are put at the end of `spots`.
    fn patch(
        spots: &mut Vec<[f32; 7]>,
        side: usize,
        at: [f32; 4],
        near: f32,
        colour: [u8; 3],
        level: u32,
        once: u32,
    ) -> Item {
        let spot = |x: f32, y: f32| [x, y, near, 0.0, 0.0, near, 0.0];
        let first = spots.len() as u32;
        spots.extend([spot(at[0], at[1]), spot(at[2], at[1]), spot(at[2], at[3]), spot(at[0], at[3])]);
        Item {
            view: 0,
            layer: 0,
            haze: Haze::default(),
            clip: [0.0, 0.0, side as f32, side as f32],
            spots: first..first + 4,
            texture: None,
            colour: colour.map(|c| f32::from(c) / 255.0),
            level,
            shine: 0.0,
            mixed: level < SOLID,
            once,
            model: 0,
            polygon: 0,
            header: [0; 7],
            faces: true,
        }
    }

    /// What the software picture makes of `patches` (whole points, each
    /// nearer than the last solid one): a solid one takes its points, and
    /// one that is not is mixed in whole numbers, what is over a level
    /// dropped, once a point for those of one `Item::once` that follow
    /// each other there (`model3::draw`'s `Canvas::triangle`).
    fn mixed_by_hand(side: usize, patches: &[([usize; 4], [u8; 3], u32, u32)]) -> Vec<[u8; 3]> {
        let (mut rgb, mut went) = (vec![[0_u8; 3]; side * side], vec![0; side * side]);
        for &(at, colour, level, once) in patches {
            let solid = 255 * level / SOLID;
            for y in at[1]..at[3] {
                for x in at[0]..at[2] {
                    let here = y * side + x;
                    if level >= SOLID {
                        rgb[here] = colour;
                    } else if once == 0 || std::mem::replace(&mut went[here], once) != once {
                        for (h, c) in rgb[here].iter_mut().zip(colour) {
                            *h = ((u32::from(c) * solid + u32::from(*h) * (255 - solid)) / 255) as u8;
                        }
                    }
                }
            }
        }
        rgb
    }

    /// Past the turns mixed exactly ([`TURNS`]) the rest is a few levels
    /// off at most, in the order it came, a point once where it should.
    #[test]
    fn a_pile_deeper_than_the_turns_is_mixed_all_the_same() {
        let Some(host) = crate::Renderer::for_test() else { return };
        let mut r = Renderer::new(host.device(), host.queue());
        const SIDE: usize = 64;
        let mut patches = vec![([0, 0, SIDE, SIDE], [30, 90, 200], SOLID, 0)];
        for k in 0..20 * TURNS as usize {
            let (x, y) = (k * 7 % 20, k * 11 % 20);
            let colour = [k * 53 % 256, k * 97 % 256, k * 31 % 256].map(|c| c as u8);
            let once = if k % 9 < 3 { 100 + k as u32 / 9 } else { 0 };
            patches.push(([x, y, x + 40, y + 40], colour, 1 + k as u32 * 5 % 20, once));
        }
        let mut spots = Vec::new();
        let items = patches.iter().enumerate().map(|(k, &(at, colour, level, once))| {
            patch(&mut spots, SIDE, at.map(|v| v as f32), 0.25 + k as f32 / 1024.0, colour, level, once)
        });
        let items = items.collect();
        let list = List { width: SIDE, more: 0, height: SIDE, items, spots, backdrops: Vec::new() };
        let rgba = host.read_texture(r.draw(&list, None, 1), SIDE as u32, SIDE as u32);
        let want = mixed_by_hand(SIDE, &patches);
        let off = rgba.as_chunks::<4>().0.iter().zip(&want);
        let most = off.flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b))).max().unwrap();
        assert!(most <= 8, "{most} levels off ({})", host.adapter());
    }

    /// A see-through polygon is mixed with what is behind it as the
    /// software picture mixes it, in whole numbers with what is over a
    /// level dropped, however many lie over each other: every colour
    /// behind with every colour over it, at several levels, and then a
    /// pile of polygons over each other, two of them to go over a point
    /// once between them. (With no end to the turns: rows side by side
    /// take one each.)
    #[test]
    fn a_mix_drops_what_is_over_a_level_as_the_software_picture_does() {
        let Some(host) = crate::Renderer::for_test() else { return };
        let mut r = Renderer::new(host.device(), host.queue());
        r.most_turns = 1000;
        const SIDE: usize = 64;
        for (level, first, once) in [(1, 0, 0), (7, 1, 0), (16, 2, 0), (22, 3, 0), (31, 0, 0), (13, 2, 65)] {
            // What is behind, a colour a column; over it, a colour a row.
            let shade =
                |k: usize, by: usize| [4 * k + first, (4 * k + first + by) % 256, 255 - 4 * k - first].map(|c| c as u8);
            let mut patches = Vec::new();
            for k in 0..SIDE {
                patches.push(([k, 0, k + 1, SIDE], shade(k, 0), SOLID, 0));
            }
            for k in 0..SIDE {
                patches.push(([0, k, SIDE, k + 1], shade(k, 101), level, once));
            }
            // A pile over them: each reads what the ones before left.
            patches.extend([
                ([0, 0, SIDE, SIDE], [250, 3, 77], 3, 0),
                ([10, 5, 50, 40], [9, 200, 130], 20, 0),
                ([0, 20, SIDE, 30], [255, 255, 255], 31, 0),
                ([30, 0, SIDE, SIDE], [0, 0, 0], 9, 70),
                ([20, 10, SIDE, 50], [0, 0, 0], 9, 70),
                ([5, 5, 60, 60], [128, 64, 191], 1, 0),
                ([0, 0, SIDE, SIDE], [31, 222, 5], 16, 0),
            ]);
            let mut spots = Vec::new();
            let items = patches.iter().enumerate().map(|(k, &(at, colour, level, once))| {
                let near = if level >= SOLID { 0.25 } else { 0.5 + k as f32 / 1024.0 };
                patch(&mut spots, SIDE, at.map(|v| v as f32), near, colour, level, once)
            });
            let items = items.collect();
            let list = List { width: SIDE, more: 0, height: SIDE, items, spots, backdrops: Vec::new() };
            let rgba = host.read_texture(r.draw(&list, None, 1), SIDE as u32, SIDE as u32);
            let want = mixed_by_hand(SIDE, &patches);
            let off: Vec<usize> = (0..SIDE * SIDE).filter(|&at| rgba.as_chunks::<4>().0[at][..3] != want[at]).collect();
            let first = off.first().map(|&at| (at % SIDE, at / SIDE, &rgba.as_chunks::<4>().0[at][..3], want[at]));
            assert!(
                off.is_empty(),
                "level {level}: {} points are not the software picture's, the first {first:?}",
                off.len()
            );
        }
    }

    /// A picture `side` points square of solid patches (`at`, `near`,
    /// colour), each nearer than the one before.
    fn solid_list(side: usize, patches: &[([f32; 4], f32, [u8; 3])]) -> List {
        let mut spots = Vec::new();
        let items =
            patches.iter().map(|&(at, near, colour)| patch(&mut spots, side, at, near, colour, SOLID, 0)).collect();
        List { width: side, more: 0, height: side, items, spots, backdrops: Vec::new() }
    }

    /// The picture styles: off, the picture as it always was; edge
    /// smoothing keeps its size and what is inside a polygon, and softens
    /// its edge; glow lights what is round a bright patch; the Comic
    /// look inks the edge of what is nearer.
    #[test]
    fn the_styles_draw_what_they_say() {
        let Some(host) = crate::Renderer::for_test() else { return };
        let mut r = Renderer::new(host.device(), host.queue());
        const SIDE: usize = 64;
        // A grey floor, and a white square nearer over its middle, its
        // edges a tenth of a point off the grid so they cut pixels drawn
        // twice as large.
        let list = solid_list(
            SIDE,
            &[([0.0, 0.0, 64.0, 64.0], 0.25, [60, 60, 60]), ([20.1, 20.1, 44.1, 44.1], 0.5, [255, 255, 255])],
        );
        let scale = 4;
        let n = SIDE as u32 * scale;
        let draw = |r: &mut Renderer, styles: Styles| {
            r.set_styles(styles);
            let none = vec![0u8; 4 * tiles::WIDTH * tiles::HEIGHT];
            let t = r.draw(&list, Some((&none, &none)), scale);
            assert_eq!((t.width(), t.height()), (n, n));
            host.read_texture(t, n, n)
        };
        let plain = draw(&mut r, Styles::default());
        let at = |p: &[u8], x: u32, y: u32| p[4 * (y * n + x) as usize];
        assert_eq!((at(&plain, 128, 128), at(&plain, 4, 4)), (255, 60));
        // Edge smoothing: the middle and the floor as they were; the
        // square's left edge (point 20.1, pixel 80) half covered.
        let smooth = draw(&mut r, Styles { samples: 4, ..Default::default() });
        assert_eq!((at(&smooth, 128, 128), at(&smooth, 4, 4)), (255, 60));
        let edge = |p: &[u8]| (0..n).map(|x| at(p, x, 128)).filter(|v| *v != 60 && *v != 255).count();
        assert_eq!(edge(&plain), 0);
        assert!(edge(&smooth) >= 2, "{}", edge(&smooth));
        // Glow: the floor beside the square brighter.
        let glow = draw(&mut r, Styles { bloom: 100, ..Default::default() });
        assert!(at(&glow, 78, 128) > at(&plain, 78, 128) + 10, "{} {}", at(&glow, 78, 128), at(&plain, 78, 128));
        // The look: ink just inside the square's edge, none in its middle.
        let look = Some(Arc::new(model2::look::Look::comic()));
        let comic = draw(&mut r, Styles { look, ..Default::default() });
        let ink = (78..88).map(|x| at(&comic, x, 128)).min().unwrap_or(255);
        assert!(ink < 128, "{ink}");
        assert_eq!(at(&comic, 128, 128), 255);
        // And off again: the picture as it was.
        assert_eq!(draw(&mut r, Styles::default()), plain);
    }

    /// The shaders are valid WGSL (no GPU needed).
    #[test]
    fn the_shaders_parse_and_validate() {
        for source in [include_str!("m3.wgsl"), include_str!("m3_layer.wgsl"), include_str!("m3_post.wgsl")] {
            let module = naga::front::wgsl::parse_str(source).expect("parses");
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
                .validate(&module)
                .expect("validates");
        }
    }
}
