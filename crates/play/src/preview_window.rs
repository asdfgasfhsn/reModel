//! The preview window while its preview is on its way: the poster under an
//! effect that ripples while the game loads and opens onto the picture when it
//! arrives. The clocks, the textures, the title over the effect and the repaint
//! rule are the same for every look; a look brings one function of
//! `preview_window.wgsl` and its colours ([`Drawing`]).

use crate::look::Look;
use romset::Kind;

/// The ripple: none until this long into the loading, whole by the next, and
/// down to `1 - EASED` between the last two (seconds).
const RIPPLE_FROM: f32 = 0.25;
const RIPPLE_FULL: f32 = 0.9;
const RIPPLE_EASING: (f32, f32) = (2.5, 4.5);
const EASED: f32 = 0.45;
/// The picture takes this long to arrive; a ripple with nothing coming this
/// long to die.
const ARRIVAL: f64 = 0.45;
const GIVING_UP: f32 = 0.5;
/// The title goes when this much of the arrival has passed.
const TITLE_UNTIL: f32 = 0.3;

/// What to draw now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    /// Seconds of loading.
    pub t: f32,
    /// The ripple's strength, 0 to 1.
    pub amp: f32,
    /// How far the picture has arrived, 0 to 1.
    pub arrival: f32,
}

impl State {
    pub fn titled(&self) -> bool {
        self.arrival < TITLE_UNTIL
    }
}

/// The window's clocks, for one game at a time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    set: Option<&'static str>,
    began: f64,
    arrived: Option<f64>,
    failed: Option<f64>,
    moving: bool,
}

fn eased(from: f32, to: f32, v: f32) -> f32 {
    let x = ((v - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Clock {
    /// The window at `now`: it shows `set`, whose picture is there (`live`)
    /// or will never be (`failed`). None: there is nothing of its own to draw,
    /// the picture stands in it. With motion `reduced` the dots are still and
    /// the picture is swapped in.
    pub fn step(
        &mut self,
        now: f64,
        set: Option<&'static str>,
        live: bool,
        failed: bool,
        reduced: bool,
    ) -> Option<State> {
        if set != self.set {
            *self = Clock { set, began: now, ..Clock::default() };
            // (A picture already running when first looked at is simply in.)
            if live {
                self.arrived = Some(now - ARRIVAL);
            }
        } else if !live && self.arrived.is_some() {
            // The preview began again: so does the wait.
            *self = Clock { set, began: now, ..Clock::default() };
        }
        if live {
            self.arrived.get_or_insert(now);
        }
        match failed {
            true => _ = self.failed.get_or_insert(now),
            false => self.failed = None,
        }
        self.moving = false;
        set?;
        let arrival = match self.arrived {
            Some(_) if reduced => 1.0,
            Some(at) => ((now - at) / ARRIVAL).clamp(0.0, 1.0) as f32,
            None => 0.0,
        };
        if arrival >= 1.0 {
            return None;
        }
        if reduced {
            return Some(State { t: 0.0, amp: 0.0, arrival });
        }
        let t = (now - self.began) as f32;
        let given_up = self.failed.map_or(0.0, |at| eased(0.0, GIVING_UP, (now - at) as f32));
        let amp = eased(RIPPLE_FROM, RIPPLE_FULL, t)
            * (1.0 - EASED * eased(RIPPLE_EASING.0, RIPPLE_EASING.1, t))
            * (1.0 - given_up)
            * (1.0 - arrival);
        self.moving = self.arrived.is_some() || self.failed.is_none() || given_up < 1.0;
        // (Given up and still: the same picture whenever it is drawn.)
        let t = if self.moving { t } else { 0.0 };
        Some(State { t, amp, arrival })
    }

    /// Whether the next refresh differs: loading, arriving or giving up.
    pub fn moving(&self) -> bool {
        self.moving
    }
}

/// How a look draws the window, and in what.
#[derive(Clone, Copy, Debug)]
pub struct Drawing {
    /// Which function of the shader.
    look: f32,
    ground: [f32; 3],
    ink: [f32; 3],
    over_poster: [f32; 3],
    crest: [f32; 3],
}

impl Drawing {
    /// The look's, for a game of `kind`. (Call it in the page's colours.)
    pub fn of(chosen: Look, kind: Kind) -> Drawing {
        match chosen {
            Look::Default => Drawing::mesh(kind),
            Look::ThreeInks => Drawing::rings(kind, &chosen.palette()),
        }
    }

    /// A wire mesh in the game's colour.
    fn mesh(kind: Kind) -> Drawing {
        let tint = crate::horizon::tint_of(Some(kind));
        let ground = [0x05, 0x07, 0x0d].map(|v| f32::from(v as u8) / 255.0);
        Drawing { look: 0.0, ground, ink: tint, over_poster: tint, crest: tint }
    }

    /// Dots in paper on navy, the rings' crests in a second ink.
    fn rings(kind: Kind, p: &crate::look::Palette) -> Drawing {
        let [paper, navy, red, yellow] = [p.ground, p.floor, p.floor_2, p.floor_line].map(crate::look::unit3);
        let crest = match kind {
            Kind::Racing | Kind::Fighting => yellow,
            Kind::Shooting | Kind::Sports => red,
        };
        Drawing { look: 1.0, ground: navy, ink: paper, over_poster: navy, crest }
    }
}

/// The textures the pass reads.
pub struct Sources<'a> {
    pub poster: &'a wgpu::TextureView,
    /// The poster with its title on (the poster itself: no title of ours).
    pub lettered: &'a wgpu::TextureView,
    /// The preview's picture and its part of that texture, once there is one.
    pub picture: Option<(&'a wgpu::TextureView, [f32; 4])>,
}

/// The size of `Params` in the shader.
const PARAMS: u64 = 112;

fn bytes(size: [f32; 2], scale: f32, state: &State, how: &Drawing, part: [f32; 4]) -> Vec<u8> {
    let titled = f32::from(u8::from(state.titled()));
    let head = [size[0], size[1], scale, state.t, state.amp, state.arrival, how.look, titled];
    let colours = [how.ground, how.ink, how.over_poster, how.crest].into_iter().flat_map(|[r, g, b]| [r, g, b, 0.0]);
    head.into_iter().chain(part).chain(colours).flat_map(f32::to_le_bytes).collect()
}

/// The pass.
pub struct Pass {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// Bound for the picture until there is one.
    none: wgpu::TextureView,
}

impl Pass {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Pass {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("preview window"),
            source: wgpu::ShaderSource::Wgsl(include_str!("preview_window.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("preview window"),
            layout: None,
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
            label: Some("preview window"),
            size: PARAMS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("preview window"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let none = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("preview window: no picture"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Pass { pipeline, uniforms, sampler, none: none.create_view(&Default::default()) }
    }

    /// Draw the window over all of `target` (`size` pixels) and submit.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        (size, scale): ([f32; 2], f32),
        state: &State,
        how: &Drawing,
        from: &Sources,
    ) {
        let (picture, part) = from.picture.unwrap_or((&self.none, [0.0, 0.0, 1.0, 1.0]));
        queue.write_buffer(&self.uniforms, 0, &bytes(size, scale, state, how, part));
        let view = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("preview window"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                view(2, from.poster),
                view(3, from.lettered),
                view(4, picture),
            ],
        });
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("preview window"),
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
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([enc.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(clock: &mut Clock, now: f64, live: bool, failed: bool) -> Option<State> {
        clock.step(now, Some("daytona"), live, failed, false)
    }

    #[test]
    fn the_ripple_comes_after_a_quarter_second_eases_and_dies_into_the_picture() {
        let mut c = Clock::default();
        assert_eq!(at(&mut c, 0.0, false, false).unwrap().amp, 0.0);
        assert_eq!(at(&mut c, 0.25, false, false).unwrap().amp, 0.0);
        assert_eq!(at(&mut c, 0.9, false, false).unwrap().amp, 1.0);
        let long = at(&mut c, 6.0, false, false).unwrap();
        assert!((long.amp - 0.55).abs() < 1e-3 && c.moving(), "{long:?}");
        // The picture comes: the ripple goes with the arrival, the title at
        // 0.3 of it, and then there is nothing of the window's own.
        let start = at(&mut c, 7.0, true, false).unwrap();
        assert!(start.titled() && start.arrival == 0.0 && (start.amp - 0.55).abs() < 1e-3);
        let half = at(&mut c, 7.225, true, false).unwrap();
        assert!(!half.titled() && (half.arrival - 0.5).abs() < 1e-3 && (half.amp - 0.275).abs() < 1e-3);
        assert_eq!(at(&mut c, 7.45, true, false), None);
        assert!(!c.moving());
    }

    #[test]
    fn a_quick_preview_hardly_ripples() {
        let mut c = Clock::default();
        at(&mut c, 0.0, false, false);
        let landed = at(&mut c, 0.3, true, false).unwrap();
        assert!(landed.amp < 0.02, "{landed:?}");
    }

    #[test]
    fn with_no_preview_the_ripple_dies_and_the_window_rests() {
        let mut c = Clock::default();
        at(&mut c, 0.0, false, false);
        let dying = at(&mut c, 1.0, false, true).unwrap();
        assert!(dying.amp > 0.9 && c.moving());
        let dead = at(&mut c, 1.6, false, true).unwrap();
        assert!(dead.amp == 0.0 && dead.t == 0.0 && !c.moving(), "{dead:?}");
        assert_eq!(at(&mut c, 9.0, false, true), Some(dead));
    }

    #[test]
    fn reduced_motion_is_still_dots_and_a_swap() {
        let mut c = Clock::default();
        let still = c.step(0.0, Some("vf2"), false, false, true).unwrap();
        assert_eq!(c.step(2.0, Some("vf2"), false, false, true), Some(still));
        assert!(!c.moving() && still.amp == 0.0);
        assert_eq!(c.step(2.1, Some("vf2"), true, false, true), None);
    }

    #[test]
    fn a_picture_already_running_or_no_game_has_no_window() {
        let mut c = Clock::default();
        assert_eq!(at(&mut c, 5.0, true, false), None);
        assert_eq!(c.step(5.1, None, false, false, false), None);
        // Gone and loading again: the wait starts over.
        at(&mut c, 6.0, true, false);
        assert_eq!(at(&mut c, 6.1, false, false).unwrap().arrival, 0.0);
    }

    /// Each look's function draws, the arrival ends on the picture, and the
    /// title is clean over the effect.
    #[test]
    fn each_look_ends_on_the_picture_and_keeps_the_title_clean() {
        let Some((device, queue)) = crate::surround_gpu::tests::gpu(false) else { return };
        let texture = |colour: [u8; 4], w: u32, h: u32, mark: bool| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let mut pixels: Vec<u8> = colour.repeat((w * h) as usize);
            // (A "title": the poster's lower quarter in white.)
            if mark {
                let from = (h * 3 / 4 * w * 4) as usize;
                pixels[from..].fill(255);
            }
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None };
            let size = t.size();
            queue.write_texture(t.as_image_copy(), &pixels, layout, size);
            t.create_view(&Default::default())
        };
        let poster = texture([200, 40, 40, 255], 80, 120, false);
        let lettered = texture([200, 40, 40, 255], 80, 120, true);
        let live = texture([10, 200, 30, 255], 64, 48, false);
        let pass = Pass::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        for chosen in Look::ALL {
            let how = Drawing::of(chosen, Kind::Racing);
            let draw = |state: State| {
                crate::backdrop::tests::read(&device, &queue, [320, 240], |target| {
                    let from =
                        Sources { poster: &poster, lettered: &lettered, picture: Some((&live, [0.0, 0.0, 1.0, 1.0])) };
                    pass.draw(&device, &queue, target, ([320.0, 240.0], 1.0), &state, &how, &from);
                })
            };
            let pixel = |p: &[u8], x: usize, y: usize| <[u8; 3]>::try_from(&p[(y * 320 + x) * 4..][..3]).unwrap();
            let done = draw(State { t: 1.0, amp: 0.0, arrival: 1.0 });
            for (x, y) in [(2, 2), (160, 120), (317, 237), (81, 200)] {
                assert_eq!(pixel(&done, x, y), [10, 200, 30], "{} at {x},{y}", chosen.name());
            }
            let loading = draw(State { t: 1.0, amp: 1.0, arrival: 0.0 });
            // The title's band is white through and through; above it the
            // effect is drawn over the poster.
            for x in 90..230 {
                assert_eq!(pixel(&loading, x, 210), [255; 3], "{}", chosen.name());
            }
            assert!((90..230).any(|x| pixel(&loading, x, 60) != pixel(&loading, 90, 60)), "{}", chosen.name());
            assert!((0..320).all(|x| pixel(&loading, x, 60) != [10, 200, 30]));
        }
    }
}
