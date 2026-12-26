//! The launcher's backdrop: a neon wireframe grid horizon in the logo's
//! style (`backdrop.wgsl`), drawn on the GPU under the launcher's egui
//! layer. One full-screen triangle a refresh, a few uniforms: it costs
//! next to nothing.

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

/// The colours of the flat horizon: the sky (the chosen poster's paper), the
/// floor and its bands, the lanes, the horizon line and the dots over it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ink {
    pub sky: [f32; 3],
    pub floor: [f32; 3],
    pub band: [f32; 3],
    pub lane: [f32; 3],
    pub edge: [f32; 3],
    pub dots: [f32; 3],
}

/// The grid's own colour, and Classic's always.
pub const CYAN: [f32; 3] = [0.184, 0.902, 0.937];
/// The size of `Params` in the shader.
const PARAMS: usize = 160;

impl Params {
    fn bytes(&self) -> Vec<u8> {
        let [r, g, b] = self.tint;
        let [w, h] = self.size;
        let start = [w, h, self.horizon, self.scale, self.phase, self.drift, self.level, self.offset];
        let flat = f32::from(u8::from(self.ink.is_some()));
        let ink = self.ink.unwrap_or_default();
        let colours = [ink.sky, ink.floor, ink.band, ink.lane, ink.edge, ink.dots];
        let colours = colours.into_iter().flat_map(|[r, g, b]| [r, g, b, 0.0]);
        let head = start.into_iter().chain([r, g, b, self.flash, self.marquee, flat, 0.0, 0.0]);
        head.chain(colours).flat_map(|f| f.to_le_bytes()).collect()
    }
}

pub struct Backdrop {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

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
        Backdrop { pipeline, uniforms, bind }
    }

    /// Draw it over all of `target` (clearing it) and submit.
    pub fn draw(&self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, params: &Params) {
        queue.write_buffer(&self.uniforms, 0, &params.bytes());
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("backdrop"),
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([enc.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::pal;

    /// The backdrop as drawn: RGBA rows of `size`.
    fn render(device: &wgpu::Device, queue: &wgpu::Queue, params: &Params) -> Vec<u8> {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let [w, h] = params.size.map(|v| v as u32);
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
        Backdrop::new(device, format).draw(device, queue, &texture.create_view(&Default::default()), params);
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
