//! Every render pipeline the renderer builds goes through [`build`], which
//! notes what it cost. A backend compiles the shader there and then, on the
//! thread that asks (tens of milliseconds and more with a cold driver
//! cache), so a pipeline first needed in the middle of a game is a hitch:
//! the player's report of late frames ([`since`]) and `--perf-log` say when
//! that happened.

use crate::{lit_entry, look, temporal, Mode, Variant, DEPTH_FORMAT, FORMAT, VERTEX_BYTES, VERTEX_BYTES_T};
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

/// Other than 0: shaders made from now on differ from any made before by
/// this number (the drivers' caches don't know them), and draw the same.
/// Only for measuring cold builds (`cost`).
pub static NONCE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// One pipeline built.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug)]
pub struct Built {
    /// When it was done.
    pub at: Instant,
    pub took: Duration,
    /// The descriptor's label.
    pub what: &'static str,
    /// Built ahead of need, off the drawing thread.
    pub ahead: bool,
}

/// The last pipelines built (bounded).
#[cfg(not(target_arch = "wasm32"))]
static LOG: Mutex<VecDeque<Built>> = Mutex::new(VecDeque::new());
#[cfg(not(target_arch = "wasm32"))]
const KEEP: usize = 128;
#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// This is the thread that builds ahead.
    static AHEAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `device.create_render_pipeline`, noted.
pub fn build(device: &wgpu::Device, what: &'static str, desc: &wgpu::RenderPipelineDescriptor) -> wgpu::RenderPipeline {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let t = Instant::now();
        let p = device.create_render_pipeline(desc);
        let b = Built { at: Instant::now(), took: t.elapsed(), what, ahead: AHEAD.get() };
        let mut l = LOG.lock().unwrap();
        if l.len() >= KEEP {
            l.pop_front();
        }
        l.push_back(b);
        p
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = what;
        device.create_render_pipeline(desc)
    }
}

/// Run `build` on a thread of its own, its pipelines noted as built ahead.
/// Without the thread, the frame that needs one builds it.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn ahead_thread(build: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name("pipelines".into()).spawn(move || {
        AHEAD.set(true);
        build();
    });
}

/// The pipelines built since `from`.
#[cfg(not(target_arch = "wasm32"))]
pub fn since(from: Instant) -> Vec<Built> {
    LOG.lock().unwrap().iter().filter(|b| b.at >= from).copied().collect()
}

/// Which raster pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    /// The 3D pass: `samples` a pixel, the mode, the variant, `temporal`
    /// (the `_t` entry points, two targets) and `lit` (the smooth-shading
    /// `_l` entry points, for frames with a smooth-shaded polygon).
    Raster { samples: u32, mode: Mode, variant: Variant, temporal: bool, lit: bool },
    /// The look's ID pass.
    Id { mode: Mode, variant: Variant },
}

/// A pipeline made once: whoever asks first builds it, another thread that
/// asks meanwhile waits for that one rather than building a second.
type Cell = Arc<OnceLock<wgpu::RenderPipeline>>;

/// The raster pipelines, with all that building one needs: shared with the
/// thread that builds ahead ([`Raster::ahead`]).
#[derive(Clone)]
pub(crate) struct Raster {
    pub device: wgpu::Device,
    pub shader: wgpu::ShaderModule,
    /// By variant ([`Variant::index`]), plain and temporal.
    pub layouts: [wgpu::PipelineLayout; 5],
    pub layouts_t: [wgpu::PipelineLayout; 5],
    made: Arc<Mutex<HashMap<Key, Cell>>>,
}

impl Raster {
    pub fn new(
        device: wgpu::Device,
        shader: wgpu::ShaderModule,
        layouts: [wgpu::PipelineLayout; 5],
        layouts_t: [wgpu::PipelineLayout; 5],
    ) -> Self {
        Raster { device, shader, layouts, layouts_t, made: Default::default() }
    }

    fn cell(&self, key: Key) -> Cell {
        self.made.lock().unwrap().entry(key).or_default().clone()
    }

    /// The pipeline, built now if it isn't there.
    pub fn get(&self, key: Key) -> wgpu::RenderPipeline {
        // The material entry points are the same lit or not.
        let key = match key {
            Key::Raster { samples, mode, variant, temporal, lit } => {
                Key::Raster { samples, mode, variant, temporal, lit: lit && !variant.material() }
            }
            id => id,
        };
        self.cell(key).get_or_init(|| self.make(key)).clone()
    }

    fn make(&self, key: Key) -> wgpu::RenderPipeline {
        match key {
            Key::Raster { samples, mode, variant, temporal, lit } => self.raster(samples, mode, variant, temporal, lit),
            Key::Id { mode, variant } => self.id(mode, variant),
        }
    }

    /// Build the ones of `keys` that aren't there on a thread of their own,
    /// in order, so that a frame that needs one finds it (or waits for what
    /// is left of its build).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn ahead(&self, mut keys: Vec<Key>) {
        keys.retain(|k| self.cell(*k).get().is_none());
        if keys.is_empty() {
            return;
        }
        let this = self.clone();
        ahead_thread(move || {
            for k in keys {
                this.get(k);
            }
        });
    }

    /// The 3D pass's pipeline for `samples`, `mode` and `variant`, and
    /// `temporal`: the `_t` entry points, with the aux target; `lit`: the
    /// smooth-shading (`_l`) fragment entry points.
    fn raster(&self, samples: u32, mode: Mode, variant: Variant, temporal: bool, lit: bool) -> wgpu::RenderPipeline {
        // The test is in favour of the game's order (raster::depth_test_value).
        let mut constants = Vec::new();
        if mode == Mode::Test {
            constants.push(("DEPTH_FACTOR", f64::from(1.0 + model2::raster::DEPTH_TOLERANCE)));
        }
        if temporal {
            return self.raster_t(mode, variant, &constants, lit);
        }
        let (vs, fs) = match (mode, variant) {
            (Mode::Clear, _) => ("vs_clear", "fs_clear"),
            (Mode::Test | Mode::DepthWrite, Variant::Original) => ("vs", "fs_depth"),
            (_, Variant::Original) => ("vs", "fs"),
            (Mode::Test | Mode::DepthWrite, Variant::Pack) => ("vs", "fs_pack_depth"),
            (_, Variant::Pack) => ("vs", "fs_pack"),
            (Mode::Test | Mode::DepthWrite, Variant::PackFiltered) => ("vs_pack", "fs_packf_depth"),
            (_, Variant::PackFiltered) => ("vs_pack", "fs_packf"),
            (Mode::Test | Mode::DepthWrite, Variant::Mat) => ("vs", "fs_mat_depth"),
            (_, Variant::Mat) => ("vs", "fs_mat"),
            (Mode::Test | Mode::DepthWrite, Variant::MatFiltered) => ("vs_pack", "fs_matf_depth"),
            (_, Variant::MatFiltered) => ("vs_pack", "fs_matf"),
        };
        // The material entry points light lit polygons themselves.
        let fs = lit_entry(fs, lit && mode != Mode::Clear && !variant.material());
        let layout = &self.layouts[variant.index()];
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3, 2 => Uint32];
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: VERTEX_BYTES,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        let depth_stencil = (mode != Mode::Plain).then(|| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(matches!(mode, Mode::DepthWrite | Mode::Clear)),
            depth_compare: Some(if matches!(mode, Mode::Test | Mode::DepthWrite) {
                wgpu::CompareFunction::GreaterEqual
            } else {
                wgpu::CompareFunction::Always
            }),
            stencil: Default::default(),
            bias: Default::default(),
        });
        let fs_options = wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
        build(
            &self.device,
            "raster",
            &wgpu::RenderPipelineDescriptor {
                label: Some("raster"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: if mode == Mode::Clear { &[] } else { &buffers },
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil,
                multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(&fs),
                    compilation_options: fs_options,
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend: None,
                        write_mask: if matches!(mode, Mode::Clear | Mode::DepthWrite) {
                            wgpu::ColorWrites::empty()
                        } else {
                            wgpu::ColorWrites::ALL
                        },
                    })],
                }),
                multiview_mask: None,
                cache: None,
            },
        )
    }

    /// The look's ID pass pipeline for `mode` (Test, DepthWrite or Clear)
    /// and `variant` (Original, Pack or PackFiltered): the `fs_id*` entry
    /// points into the ID target and the 1/z target, with the depth rules
    /// of the 3D pass.
    fn id(&self, mode: Mode, variant: Variant) -> wgpu::RenderPipeline {
        let mut constants = Vec::new();
        if mode == Mode::Test {
            constants.push(("DEPTH_FACTOR", f64::from(1.0 + model2::raster::DEPTH_TOLERANCE)));
        }
        let (vs, fs) = match (mode, variant) {
            (Mode::Clear, _) => ("vs_clear", "fs_id_clear"),
            (_, Variant::Original) => ("vs", "fs_id"),
            (_, Variant::Pack) => ("vs", "fs_id_pack"),
            (_, Variant::PackFiltered) => ("vs_pack", "fs_id_packf"),
            _ => unreachable!("the ID pass has no materials"),
        };
        let layout = &self.layouts[variant.index()];
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3, 2 => Uint32];
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: VERTEX_BYTES,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        let depth_stencil = Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(matches!(mode, Mode::DepthWrite | Mode::Clear)),
            depth_compare: Some(if matches!(mode, Mode::Test | Mode::DepthWrite) {
                wgpu::CompareFunction::GreaterEqual
            } else {
                wgpu::CompareFunction::Always
            }),
            stencil: Default::default(),
            bias: Default::default(),
        });
        let writes = if matches!(mode, Mode::Clear | Mode::DepthWrite) {
            wgpu::ColorWrites::empty()
        } else {
            wgpu::ColorWrites::ALL
        };
        let targets = [look::ID_FORMAT, look::IZ_FORMAT]
            .map(|format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: writes }));
        build(
            &self.device,
            "raster id",
            &wgpu::RenderPipelineDescriptor {
                label: Some("raster id"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: if mode == Mode::Clear { &[] } else { &buffers },
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(fs),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            },
        )
    }

    /// A temporal raster pipeline (one sample): `vs_t` and the `_t`
    /// fragment entry points, 36-byte vertices, the colour target with
    /// premultiplied blending (for blended stipple) and the aux target.
    fn raster_t(&self, mode: Mode, variant: Variant, constants: &[(&str, f64)], lit: bool) -> wgpu::RenderPipeline {
        let depth = matches!(mode, Mode::Test | Mode::DepthWrite);
        let (vs, fs) = match (mode, variant) {
            (Mode::Clear, _) => ("vs_clear", "fs_clear"),
            (_, Variant::Original) => ("vs_t", if depth { "fs_depth_t" } else { "fs_t" }),
            (_, Variant::Pack) => ("vs_t", if depth { "fs_pack_depth_t" } else { "fs_pack_t" }),
            (_, Variant::PackFiltered) => ("vs_t", if depth { "fs_packf_depth_t" } else { "fs_packf_t" }),
            (_, Variant::Mat) => ("vs_t", if depth { "fs_mat_depth_t" } else { "fs_mat_t" }),
            (_, Variant::MatFiltered) => ("vs_t", if depth { "fs_matf_depth_t" } else { "fs_matf_t" }),
        };
        let fs = lit_entry(fs, lit && mode != Mode::Clear && !variant.material());
        let layout = &self.layouts_t[variant.index()];
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3, 2 => Uint32, 3 => Float32x3];
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: VERTEX_BYTES_T,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        let depth_stencil = (mode != Mode::Plain).then(|| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(matches!(mode, Mode::DepthWrite | Mode::Clear)),
            depth_compare: Some(if depth {
                wgpu::CompareFunction::GreaterEqual
            } else {
                wgpu::CompareFunction::Always
            }),
            stencil: Default::default(),
            bias: Default::default(),
        });
        let fs_options = wgpu::PipelineCompilationOptions { constants, ..Default::default() };
        let writes = if matches!(mode, Mode::Clear | Mode::DepthWrite) {
            wgpu::ColorWrites::empty()
        } else {
            wgpu::ColorWrites::ALL
        };
        let targets = [
            Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: writes,
            }),
            Some(wgpu::ColorTargetState { format: temporal::AUX_FORMAT, blend: None, write_mask: writes }),
        ];
        build(
            &self.device,
            "raster t",
            &wgpu::RenderPipelineDescriptor {
                label: Some("raster t"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: if mode == Mode::Clear { &[] } else { &buffers },
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(&fs),
                    compilation_options: fs_options,
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            },
        )
    }
}
