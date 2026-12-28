//! The small copy of the Channels preview that its light is drawn from
//! (`kit::channel`): 16 x 12 cells, eased and change-capped as the
//! surround's copy is (`surround::ease_params`, the flash limit), in two
//! textures written in turn. egui samples the one just written.

use std::time::Instant;

use crate::surround;

const CELLS: [u32; 2] = [16, 12];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub struct Glow {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    views: [wgpu::TextureView; 2],
    ids: [egui::TextureId; 2],
    /// The one written last.
    at: usize,
    /// What is in it, and since when.
    last: Option<(&'static str, Instant)>,
}

impl Glow {
    pub fn new(device: &wgpu::Device, egui: &mut egui_wgpu::Renderer) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glow"),
            source: wgpu::ShaderSource::Wgsl(include_str!("glow.wgsl").into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glow"),
            entries: &[
                entry(0, uniform),
                entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(2, texture),
                entry(3, texture),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glow"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("glow"),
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
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("glow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glow"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let views = std::array::from_fn(|_| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("glow"),
                    size: wgpu::Extent3d { width: CELLS[0], height: CELLS[1], depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        });
        let views: [wgpu::TextureView; 2] = views;
        let ids = std::array::from_fn(|i| egui.register_native_texture(device, &views[i], wgpu::FilterMode::Linear));
        Glow { pipeline, layout, sampler, uniforms, views, ids, at: 0, last: None }
    }

    /// Take in the picture of `set` just drawn into `picture` (`pic`: where
    /// it is in that texture, as fractions); the copy to sample.
    pub fn take(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        set: &'static str,
        picture: &wgpu::TextureView,
        pic: [f32; 4],
    ) -> egui::TextureId {
        let now = Instant::now();
        // Another game's, or a long gap: at once (nothing shows it yet).
        let dt = self.last.filter(|l| l.0 == set).map(|l| (now - l.1).as_secs_f32()).filter(|d| *d < 0.5);
        let (ease, cap) = surround::ease_params(dt.unwrap_or(0.0));
        let snap = if dt.is_some() { 0.0 } else { 1.0 };
        let params = [pic[0], pic[1], pic[2], pic[3], ease, cap, snap, 0.0];
        let bytes: Vec<u8> = params.iter().flat_map(|f| f.to_le_bytes()).collect();
        queue.write_buffer(&self.uniforms, 0, &bytes);
        let (from, to) = (self.at, 1 - self.at);
        let view = |v| wgpu::BindingResource::TextureView(v);
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glow"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: view(picture) },
                wgpu::BindGroupEntry { binding: 3, resource: view(&self.views[from]) },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("glow") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glow"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.views[to],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        self.at = to;
        self.last = Some((set, now));
        self.ids[to]
    }

    /// The copy of `set`'s picture, if it has one.
    pub fn of(&self, set: &str) -> Option<egui::TextureId> {
        self.last.filter(|l| l.0 == set).map(|_| self.ids[self.at])
    }
}
