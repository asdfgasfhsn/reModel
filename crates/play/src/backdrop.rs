//! The launcher's backdrop: a neon wireframe grid horizon in the logo's
//! style (`backdrop.wgsl`), drawn on the GPU under the launcher's egui
//! layer. One full-screen triangle and a few uniforms; its lines and hills
//! are still the dearest part of a launcher frame on a small GPU, so while it
//! stands still it is drawn once into a picture and copied from there
//! (`draw_kept`).

/// The shader's parameters (`Params` in `backdrop.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Params {
    pub size: [f32; 2],
    pub horizon: f32,
    pub scale: f32,
    pub phase: f32,
    pub drift: f32,
    pub level: f32,
    pub offset: f32,
    pub tint: [f32; 3],
    pub flash: f32,
    /// 1 under Channels and the Wall: stronger lines, on the window's ground
    /// colour. 0: Classic, on black.
    pub marquee: f32,
    /// The flat, printed horizon of a look, in place of the lit grid.
    pub ink: Option<Ink>,
}

/// The printed ground.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ink {
    /// Its colours, in `horizon::Role`'s order.
    pub colours: crate::horizon::Roles,
    /// The sun's side step on a change of game, units; it settles to 0.
    pub shift: f32,
}

/// The grid's own colour, and Classic's always.
pub const CYAN: [f32; 3] = [0.184, 0.902, 0.937];
/// The size of `Params` in the shader.
const PARAMS: usize = 160;

impl Params {
    /// What the shader is given: equal parameters draw the same picture.
    pub fn bytes(&self) -> Vec<u8> {
        // The printed ground has no lit lines or flash of a start: left out,
        // so that it is kept while they change.
        let lit = f32::from(u8::from(self.ink.is_none()));
        let [r, g, b] = self.tint.map(|c| c * lit);
        let [w, h] = self.size;
        let start = [w, h, self.horizon, self.scale, self.phase, self.drift, self.level, self.offset];
        let flat = f32::from(u8::from(self.ink.is_some()));
        let ink = self.ink.unwrap_or_default();
        let colours = ink.colours.into_iter().flat_map(|[r, g, b]| [r, g, b, 0.0]);
        let head = start.into_iter().chain([r, g, b, self.flash * lit, self.marquee * lit, flat, ink.shift, 0.0]);
        head.chain(colours).flat_map(|f| f.to_le_bytes()).collect()
    }
}

pub struct Backdrop {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
    format: wgpu::TextureFormat,
    copy: wgpu::RenderPipeline,
    copy_layout: wgpu::BindGroupLayout,
    /// The parameters last asked for by `draw_kept`.
    last: Vec<u8>,
    kept: Option<Kept>,
}

/// The standing backdrop as drawn.
struct Kept {
    of: Vec<u8>,
    bind: wgpu::BindGroup,
}

/// Each pixel of the kept picture to the same pixel of the target.
const COPY: &str = r"
@group(0) @binding(0) var kept: texture_2d<f32>;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32((i << 1u) & 2u) * 2.0 - 1.0, 1.0 - f32(i & 2u) * 2.0, 0.0, 1.0);
}
@fragment
fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return textureLoad(kept, vec2u(at.xy), 0);
}
";

impl Backdrop {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop"),
            source: wgpu::ShaderSource::Wgsl(include_str!("backdrop.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("backdrop"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("backdrop"),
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
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("backdrop"),
            size: PARAMS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("backdrop"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop copy"),
            source: wgpu::ShaderSource::Wgsl(COPY.into()),
        });
        let copy_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop copy"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("backdrop copy"),
            bind_group_layouts: &[Some(&copy_layout)],
            immediate_size: 0,
        });
        let copy = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("backdrop copy"),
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
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Backdrop { pipeline, uniforms, bind, format, copy, copy_layout, last: Vec::new(), kept: None }
    }

    /// `draw`, for a caller that asks frame after frame: parameters that are
    /// the frame before's are drawn once, kept and copied from then on.
    /// While they change it is drawn straight to `target`.
    pub fn draw_kept(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        params: &Params,
    ) {
        let now = params.bytes();
        if self.last != now {
            self.last = now;
            self.kept = None;
            return self.draw(device, queue, target, params);
        }
        if self.kept.as_ref().is_none_or(|k| k.of != now) {
            let [width, height] = params.size.map(|v| (v as u32).max(1));
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("backdrop kept"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("backdrop kept"),
                layout: &self.copy_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
            });
            self.draw(device, queue, &view, params);
            self.kept = Some(Kept { of: now, bind });
        }
        let kept = self.kept.as_ref().unwrap();
        pass(device, queue, target, &self.copy, &kept.bind);
    }

    /// Give the kept picture's memory back (a game is running).
    pub fn release(&mut self) {
        (self.last, self.kept) = (Vec::new(), None);
    }

    /// Draw it over all of `target` (clearing it) and submit.
    pub fn draw(&self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, params: &Params) {
        queue.write_buffer(&self.uniforms, 0, &params.bytes());
        pass(device, queue, target, &self.pipeline, &self.bind);
    }
}

/// One full-screen triangle over all of `target`, and submit.
fn pass(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    bind: &wgpu::BindGroup,
) {
    let mut enc = device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("backdrop"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
    queue.submit([enc.finish()]);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::look::pal;

    /// The backdrop as drawn: RGBA rows of `size`.
    fn render(device: &wgpu::Device, queue: &wgpu::Queue, params: &Params) -> Vec<u8> {
        let backdrop = Backdrop::new(device, wgpu::TextureFormat::Rgba8Unorm);
        read(device, queue, params.size.map(|v| v as u32), |target| backdrop.draw(device, queue, target, params))
    }

    /// What `draw` leaves in a target of `params`' size.
    pub(crate) fn read(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        [w, h]: [u32; 2],
        mut draw: impl FnMut(&wgpu::TextureView),
    ) -> Vec<u8> {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        draw(&texture.create_view(&Default::default()));
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        enc.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
            size,
        );
        queue.submit([enc.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let mapped = buffer.slice(..).get_mapped_range().expect("mapped");
        mapped.chunks(row as usize).flat_map(|r| r[..w as usize * 4].to_vec()).collect()
    }

    fn luminance(rgb: [u8; 3]) -> f32 {
        let lin = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
    }

    /// Standing still the picture is kept and copied, the same to the pixel;
    /// moving, or at another size, it is drawn afresh; released, it is gone.
    #[test]
    fn a_standing_backdrop_is_kept_and_copied_to_the_pixel() {
        let Some((device, queue)) = crate::surround_gpu::tests::gpu(false) else { return };
        let still = Params {
            size: [640.0, 360.0],
            horizon: 0.5,
            scale: 1.0,
            level: 0.8,
            tint: CYAN,
            marquee: 1.0,
            ..Params::default()
        };
        let direct = render(&device, &queue, &still);
        let mut backdrop = Backdrop::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        for (frame, kept) in [false, true, true].into_iter().enumerate() {
            let got =
                read(&device, &queue, still.size.map(|v| v as u32), |t| backdrop.draw_kept(&device, &queue, t, &still));
            assert!(got == direct, "frame {frame}");
            assert_eq!(backdrop.kept.is_some(), kept, "frame {frame}");
        }
        for moved in [Params { phase: 0.4, ..still }, Params { size: [320.0, 200.0], ..still }] {
            let want = render(&device, &queue, &moved);
            for frame in 0..2 {
                let got = read(&device, &queue, moved.size.map(|v| v as u32), |t| {
                    backdrop.draw_kept(&device, &queue, t, &moved)
                });
                assert!(got == want, "{moved:?} frame {frame}");
                assert_eq!(backdrop.kept.is_some(), frame == 1);
            }
        }
        backdrop.release();
        assert!(backdrop.kept.is_none() && backdrop.last.is_empty());
    }

    /// What the kept picture is keyed on: everything the printed ground
    /// reads, and nothing of the lit floor's alone.
    #[test]
    fn the_printed_ground_is_kept_while_the_lit_lines_would_change() {
        let ink = Ink { colours: crate::horizon::Roles::default(), shift: 0.0 };
        let still = Params { size: [640.0, 360.0], horizon: 0.6, scale: 1.0, ink: Some(ink), ..Params::default() };
        let lit = Params { tint: CYAN, marquee: 1.0, flash: 0.5, ..still };
        assert_eq!(still.bytes(), lit.bytes());
        let mut colours = ink.colours;
        colours[2] = [0.8, 0.1, 0.1];
        for changed in [
            Params { phase: 0.4, ..still },
            Params { drift: 0.1, ..still },
            Params { offset: 0.45, ..still },
            Params { level: 1.0, ..still },
            Params { ink: Some(Ink { shift: 4.0, ..ink }), ..still },
            Params { ink: Some(Ink { colours, ..ink }), ..still },
            Params { ink: None, ..still },
        ] {
            assert_ne!(still.bytes(), changed.bytes(), "{changed:?}");
        }
        assert_eq!(still.bytes().len(), PARAMS);
    }

    /// The land's phase wraps at two without a jump.
    #[test]
    fn the_printed_land_is_the_same_at_both_ends_of_its_phase() {
        let Some((device, queue)) = crate::surround_gpu::tests::gpu(false) else { return };
        let ink = Ink { colours: printed_roles(romset::Kind::Racing, false), shift: 0.0 };
        let at = |phase| Params {
            size: [640.0, 360.0],
            horizon: 0.6,
            scale: 1.0,
            level: 1.0,
            phase,
            ink: Some(ink),
            ..Params::default()
        };
        let (start, end, half) = (at(0.0), at(2.0), at(0.5));
        let start = render(&device, &queue, &start);
        let differing = |other: &[u8]| start.iter().zip(other).filter(|(a, b)| a.abs_diff(**b) > 2).count();
        // (A dot's edge may fall a step either way in the arithmetic.)
        let end = differing(&render(&device, &queue, &end));
        let half = differing(&render(&device, &queue, &half));
        assert!(end * 20 < half, "{end} against {half}");
    }

    /// The dots keep their places: as the land rolls under them each only
    /// swells or shrinks, so in any 45 degree cell the ink of one frame lies
    /// within the other's.
    #[test]
    fn the_printed_dots_grow_and_shrink_where_they_stand() {
        let Some((device, queue)) = crate::surround_gpu::tests::gpu(false) else { return };
        let ink = Ink { colours: printed_roles(romset::Kind::Racing, false), shift: 0.0 };
        let (w, h, horizon) = (640usize, 720usize, 0.3);
        let at = |phase| Params {
            size: [w as f32, h as f32],
            horizon,
            scale: 1.0,
            level: 1.0,
            phase,
            ink: Some(ink),
            ..Params::default()
        };
        let ground = ink.colours[0].map(|c| (c * 255.0).round() as u8);
        let inked = |pixels: &[u8]| -> Vec<bool> {
            pixels.chunks(4).map(|p| (0..3).any(|i| p[i].abs_diff(ground[i]) > 96)).collect()
        };
        let (a, b) = (inked(&render(&device, &queue, &at(0.0))), inked(&render(&device, &queue, &at(0.12))));
        // (The cell a pixel is in, as the shader has it: a 9 px screen at 45
        // degrees.)
        let turn = std::f32::consts::FRAC_1_SQRT_2;
        let mut cells = std::collections::HashMap::<(i32, i32), [u32; 2]>::new();
        // (The floor, clear of the horizon's rule.)
        for y in (h as f32 * horizon) as usize + 20..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let cell =
                    (((turn * fx - turn * fy) / 9.0).floor() as i32, ((turn * fx + turn * fy) / 9.0).floor() as i32);
                let (a, b) = (a[y * w + x], b[y * w + x]);
                let only = cells.entry(cell).or_default();
                only[0] += u32::from(a && !b);
                only[1] += u32::from(b && !a);
            }
        }
        let changed = cells.values().filter(|c| c[0] + c[1] > 0).count();
        assert!(changed > cells.len() / 4, "the land rolled: {changed} of {}", cells.len());
        // (A rim pixel or two may fall either way.)
        let moved = cells.values().filter(|c| c[0] > 2 && c[1] > 2).count();
        assert_eq!(moved, 0, "of {}", cells.len());
    }

    fn printed_roles(kind: romset::Kind, quiet: bool) -> crate::horizon::Roles {
        let page = crate::look::Look::ThreeInks.palette();
        crate::horizon::roles(&page, Some(kind), quiet)
    }

    /// Text set straight on the quiet ground reads over the worst pixel that
    /// can move behind it: every kind, at phases, slides and drifts.
    #[test]
    fn text_on_the_quiet_printed_ground_reads_over_its_brightest_pixel() {
        let Some((device, queue)) = crate::surround_gpu::tests::gpu(false) else { return };
        let ground = crate::look::ground_of_three_inks();
        for kind in romset::Kind::ALL {
            let ink = Ink { colours: printed_roles(kind, true), shift: 0.0 };
            let mut brightest: f32 = 0.0;
            for step in 0..8 {
                let t = step as f32;
                let p = Params {
                    size: [640.0, 360.0],
                    horizon: 0.6,
                    scale: 1.0,
                    level: 1.0,
                    phase: t * 0.23,
                    offset: t * 0.45,
                    drift: t * 0.37,
                    ink: Some(ink),
                    ..Params::default()
                };
                let pixels = render(&device, &queue, &p);
                brightest = pixels.chunks(4).map(|p| luminance([p[0], p[1], p[2]])).fold(brightest, f32::max);
            }
            for text in [ground.text, ground.text_2, ground.text_dim] {
                let text = luminance([text.r(), text.g(), text.b()]);
                let contrast = (text + 0.05) / (brightest + 0.05);
                assert!(contrast >= 4.5, "{kind:?} {text}: {contrast:.2}");
            }
        }
    }

    /// The Wall's name line lies on the floor with nothing under it: its
    /// dimmest text reads there, over every tint's brightest line.
    #[test]
    fn the_walls_name_line_reads_over_the_floor() {
        let Some((device, queue)) = crate::surround_gpu::tests::gpu(false) else { return };
        let dim = pal().text_dim;
        let text = luminance([dim.r(), dim.g(), dim.b()]);
        let (horizon, level) = crate::launcher::Layout::backdrop(crate::library::ViewMode::Wall);
        for (w, h) in [(1280.0, 720.0), (1024.0, 768.0)] {
            for kind in romset::Kind::ALL {
                for offset in [0.0, 0.5] {
                    let tint = crate::horizon::tint_of(Some(kind));
                    let marquee = 1.0;
                    let p =
                        Params { size: [w, h], horizon, scale: 1.0, level, offset, tint, marquee, ..Params::default() };
                    let pixels = render(&device, &queue, &p);
                    // The line's band, above the hint bar (design points at
                    // 720 lines; the text scales with the smaller side).
                    let s = (w / 1280.0f32).min(h / 720.0).max(0.85);
                    let (top, bottom) = (h - 90.0 * s, h - 46.0 * s);
                    let rows = top as usize..bottom as usize;
                    // Under the words lies the line's shade (`kit/front.rs`).
                    let shade = crate::kit::line_shade();
                    let (ground, a) = ([shade.r(), shade.g(), shade.b()], f32::from(shade.a()) / 255.0);
                    // (The colour is premultiplied by its strength.)
                    let under = |i: usize, c: u8| (f32::from(ground[i]) + f32::from(c) * (1.0 - a)) as u8;
                    let brightest = rows
                        .flat_map(|y| {
                            let row = &pixels[y * w as usize * 4..(y + 1) * w as usize * 4];
                            row.chunks(4).map(|p| luminance([under(0, p[0]), under(1, p[1]), under(2, p[2])]))
                        })
                        .fold(0.0, f32::max);
                    let contrast = (text + 0.05) / (brightest + 0.05);
                    assert!(contrast >= 4.5, "{kind:?} {w}x{h}: {contrast:.2}");
                }
            }
        }
    }
}
