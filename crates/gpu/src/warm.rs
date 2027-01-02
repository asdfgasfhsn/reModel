//! Work for the GPU that nobody sees, to keep its clocks up while a game
//! gives it too little to do (docs/play.md, "Keeping the GPU awake"): a
//! small picture of its own, drawn and thrown away.

/// The side of the picture drawn, in points.
const SIDE: u32 = 512;

const SHADER: &str = "
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    var v = at.xyxy * 0.001;
    for (var i = 0; i < 64; i++) { v = fract(v * 1.37 + v.yzwx * v.zwxy + 0.11); }
    return v * 0.01;
}";

/// How many times over the picture is drawn for a game frame: some 20 W
/// on an RTX 2080 Super, whose clocks then no longer drop as a fight
/// starts. Much more (150) brought stops of 100 ms as it ended.
pub const TIMES: u32 = 25;

/// The times over for a card of `kind`: [`TIMES`] for one of its own
/// memory and power, none for one in the processor, which shares both;
/// `asked`, `REMODEL_GPU_WARM`'s number, over either (0 for none).
pub fn times(kind: wgpu::DeviceType, asked: Option<&str>) -> u32 {
    let own = if kind == wgpu::DeviceType::DiscreteGpu { TIMES } else { 0 };
    asked.and_then(|n| n.parse().ok()).unwrap_or(own)
}

pub struct Warm {
    pipeline: wgpu::RenderPipeline,
    view: wgpu::TextureView,
}

impl Warm {
    /// For a player's window on `device`, with the times over a game frame
    /// gets; `None` where the card is given none ([`times`]).
    pub fn for_game(device: &wgpu::Device) -> Option<(Warm, u32)> {
        let asked = std::env::var("REMODEL_GPU_WARM").ok();
        let times = times(device.adapter_info().device_type, asked.as_deref());
        (times > 0).then(|| (Warm::new(device), times))
    }

    pub fn new(device: &wgpu::Device) -> Warm {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("warm"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("warm"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                // Each pass over the one before, so none can be skipped.
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("warm"),
                size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        Warm { pipeline, view }
    }

    /// Draw the picture `times` over, and throw it away.
    pub fn work(&self, device: &wgpu::Device, queue: &wgpu::Queue, times: u32) {
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("warm") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("warm"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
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
            pass.draw(0..3, 0..times);
        }
        queue.submit([enc.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_card_of_its_own_is_kept_awake_unless_asked() {
        use wgpu::DeviceType::*;
        assert_eq!([DiscreteGpu, IntegratedGpu, Cpu, Other].map(|k| times(k, None)), [TIMES, 0, 0, 0]);
        assert_eq!((times(DiscreteGpu, Some("0")), times(IntegratedGpu, Some("40"))), (0, 40));
        assert_eq!(times(DiscreteGpu, Some("lots")), TIMES);
    }

    #[test]
    fn its_shader_is_valid() {
        let module = naga::front::wgsl::parse_str(SHADER).unwrap();
        let caps = naga::valid::Capabilities::empty();
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), caps).validate(&module).unwrap();
    }
}
