//! The Model 3 player's finishing of its picture: the Model 2 player's
//! Screen rows (brightness, gamma, black level: `gpu::Quality`'s screen
//! adjustment, the formula of `compose.wgsl`'s `adjust`) and its screen
//! filter (`gpu::screen`, the same pass), drawn as the picture is put in the
//! window. With all of them at their defaults the window shows the
//! picture as it always has (`paint_picture`'s plain pass), so nothing
//! costs anything until one is set. Neither changes what the board model
//! does: they are only the window's. (F8 is photo mode: `super::photo`.)
//!
//! The rest of the Model 2 player's picture styles that this board's
//! renderer has, edge smoothing, glow and the Comic look, are drawn with
//! the picture itself (`gpu::m3::Styles`, set from the settings by
//! [`Styling`]); Compare's "before" picture is drawn without them
//! (`super::paint_window`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use super::Session;
use crate::settings::GameSettings;

/// What the picture is finished with, from the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub filter: gpu::ScreenFilter,
    pub brightness: i8,
    pub gamma: u8,
    pub black_level: u8,
}

impl Look {
    pub fn of(s: &GameSettings) -> Look {
        Look { filter: s.screen_filter(), brightness: s.brightness, gamma: s.gamma, black_level: s.black_level }
    }

    /// [`Look::of`] for `set`: a light-gun cabinet's screen filter held
    /// flat ([`Session::look`]).
    pub fn for_set(s: &GameSettings, set: &str) -> Look {
        let mut look = Look::of(s);
        if romset::catalogue::model3(set).is_some_and(|e| e.cabinet == romset::Cabinet::Gun) {
            look.filter.curve = 0;
        }
        look
    }

    /// Without a screen filter turned off for this run as too slow.
    pub fn without_slow(mut self, pages: &crate::pages::Pages) -> Look {
        if pages.is_slow(self.filter.filter) {
            self.filter = gpu::ScreenFilter::OFF;
        }
        self
    }

    fn quality(self) -> gpu::Quality {
        gpu::Quality {
            filter: self.filter,
            brightness: self.brightness,
            gamma: self.gamma,
            black_level: self.black_level,
            ..Default::default()
        }
    }

    /// Whether anything is to be done (else the plain pass).
    pub fn active(self) -> bool {
        !self.filter.is_off() || self.quality().screen_active()
    }
}

/// The picture styles the renderer draws with (`gpu::m3::Styles`), from
/// the settings: edge smoothing (`aa`), glow (`bloom`) and the Comic look
/// (`look`: a `look.txt` in the set's folder, read again within half a
/// second of an edit as the Model 2 player's, else the built-in Comic
/// look, with the player's `look_tuning` over it).
#[derive(Default)]
pub struct Styling {
    /// The look's file and when it was changed, as last read, and when it
    /// was last looked for.
    file: Option<(PathBuf, Option<SystemTime>)>,
    checked: Option<Instant>,
    /// The look the file (or nothing) gives, and that with the tuning.
    base: Option<Arc<model2::look::Look>>,
    built: Option<(BTreeMap<String, String>, Arc<model2::look::Look>)>,
    /// What the renderer was last given: samples, glow, the look's place.
    given: Option<(u32, u8, usize)>,
}

impl Styling {
    /// The look drawn now (None with it off), for the Picture page's rows.
    pub fn look(&self) -> Option<&model2::look::Look> {
        self.given.filter(|g| g.2 != 0).and(self.built.as_ref()).map(|b| &*b.1)
    }

    /// The styles `s` asks for, the look's file looked for in `home`:
    /// Some when they are not what was last given.
    pub fn update(&mut self, s: &GameSettings, home: Option<&Path>) -> Option<gpu::m3::Styles> {
        let look = s.look.then(|| self.look_for(s, home));
        let given = (s.aa.max(1), s.bloom, look.as_ref().map_or(0, |l| Arc::as_ptr(l) as usize));
        if self.given == Some(given) {
            return None;
        }
        self.given = Some(given);
        Some(gpu::m3::Styles { samples: given.0, bloom: given.1, bloom_levels: 0, look })
    }

    fn look_for(&mut self, s: &GameSettings, home: Option<&Path>) -> Arc<model2::look::Look> {
        let now = Instant::now();
        if self.checked.is_none_or(|t| now.duration_since(t) > Duration::from_millis(400)) {
            self.checked = Some(now);
            let path = home.map(|h| h.join(model2::look::FILE)).filter(|p| p.is_file());
            let file = path.map(|p| {
                let changed = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
                (p, changed)
            });
            if self.base.is_none() || file != self.file {
                let loaded = file.as_ref().map_or(Ok(None), |(p, _)| model2::look::Look::load(p));
                match loaded {
                    Ok(l) => {
                        if let Some((p, _)) = file.as_ref().filter(|_| l.is_some()) {
                            println!("look          {}", p.display());
                        }
                        self.base = Some(Arc::new(l.unwrap_or_else(model2::look::Look::comic)));
                        self.built = None;
                    }
                    // Keep what was drawn, and say why.
                    Err(e) => eprintln!("look: {e}"),
                }
                self.file = file;
            }
        }
        let base = self.base.get_or_insert_with(|| Arc::new(model2::look::Look::comic())).clone();
        if self.built.as_ref().is_none_or(|b| b.0 != s.look_tuning) {
            // The Model 2 player's: the tuning over the file's.
            let look = s.effective_look(&base).unwrap_or_else(|| (*base).clone());
            self.built = Some((s.look_tuning.clone(), Arc::new(look)));
        }
        self.built.as_ref().expect("made above").1.clone()
    }
}

const FINISH: &str = "
struct Params { screen: vec4<f32> }
@group(0) @binding(0) var<uniform> pr: Params;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smooth_sampler: sampler;
struct V { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) n: u32) -> V {
    let p = vec2<f32>(f32(n & 1u), f32(n >> 1u));
    return V(vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), p);
}
// gpu::Quality::screen_adjust: the black level, gamma, brightness, clamp.
fn adjust(c: vec3<f32>) -> vec3<f32> {
    if pr.screen.w == 0.0 {
        return c;
    }
    let k = pr.screen.x;
    let v = max(c - k, vec3<f32>(0.0)) / (1.0 - k);
    return clamp(pow(v, vec3<f32>(pr.screen.y)) * pr.screen.z, vec3<f32>(0.0), vec3<f32>(1.0));
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    let c = textureSample(picture, smooth_sampler, v.uv);
    return vec4<f32>(adjust(c.rgb), 1.0);
}
";

/// The finishing pass and the screen filter's passes, made when first wanted.
#[derive(Default)]
pub struct Finish {
    made: Option<Made>,
}

struct Made {
    layout: wgpu::BindGroupLayout,
    pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    shader: wgpu::ShaderModule,
    screen: gpu::screen::Screen,
}

impl Made {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Made {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("m3 finish"),
            source: wgpu::ShaderSource::Wgsl(FINISH.into()),
        });
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("m3 finish"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: fragment,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fragment,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fragment,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        Made { layout, pipelines: Vec::new(), shader, screen: gpu::screen::Screen::new(device, queue) }
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        if let Some((_, p)) = self.pipelines.iter().find(|p| p.0 == format) {
            return p.clone();
        }
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("m3 finish"),
            bind_group_layouts: &[Some(&self.layout)],
            immediate_size: 0,
        });
        let p = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("m3 finish"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.pipelines.push((format, p.clone()));
        p
    }
}

impl Finish {
    /// The screen filter's GPU milliseconds of the frames measured since the
    /// last call (`gpu::screen::Screen::take_times`).
    pub fn take_times(&mut self) -> Vec<f32> {
        self.made.as_mut().map_or_else(Vec::new, |m| m.screen.take_times())
    }

    /// Put `picture` (a view of the board's picture) into `target` (of
    /// `format`) at `rect` (left, top, width, height in pixels), the rest
    /// black, finished with `look`; the picture is `game` (columns, lines,
    /// and the columns a wide view adds at each side) of the game's pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        picture: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        rect: (f32, f32, f32, f32),
        look: Look,
        game: (f32, f32, f32),
    ) {
        let made = self.made.get_or_insert_with(|| Made::new(device, queue));
        let pipeline = made.pipeline(device, format);
        let bytes: Vec<u8> = look.quality().screen_params().iter().flat_map(|f| f.to_le_bytes()).collect();
        let params = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("m3 finish"),
                contents: &bytes,
                usage: wgpu::BufferUsages::UNIFORM,
            },
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("m3 finish"),
            layout: &made.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(picture) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        let (left, top, w, h) = rect;
        let size = ((w.round() as u32).max(1), (h.round() as u32).max(1));
        // With a screen filter the adjusted picture goes to the filter's
        // input, at its own size, and the filter puts it in the window.
        let crt_input = (!look.filter.is_off()).then(|| made.screen.input(device, size.0, size.1, format));
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("m3 finish"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: crt_input.as_ref().unwrap_or(target),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if crt_input.is_some() {
                pass.set_viewport(0.0, 0.0, size.0 as f32, size.1 as f32, 0.0, 1.0);
            } else {
                pass.set_viewport(left, top, w, h, 0.0, 1.0);
            }
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..4, 0..1);
        }
        if crt_input.is_some() {
            let origin = (left.round().max(0.0) as u32, top.round().max(0.0) as u32);
            let grid = gpu::screen::Grid {
                sx: size.0 as f32 / game.0.max(1.0),
                sy: size.1 as f32 / game.1.max(1.0),
                pad: game.2,
            };
            made.screen.encode(device, &mut enc, target, format, origin, size, look.filter, grid);
        }
        queue.submit([enc.finish()]);
    }
}

impl Session {
    /// How the picture is finished now: [`Look::of`] the settings, with a
    /// light-gun cabinet's screen filter held flat (as the Model 2
    /// player's, `GameSettings::quality`): a curve would take the picture
    /// from under the aim.
    pub(super) fn look(&self) -> Look {
        Look::for_set(&self.values, self.set()).without_slow(&self.menu.pages)
    }

    /// The screen filter's times of the frames drawn since (`screen`, the
    /// GPU's for the whole picture), at a redraw after which the next is due
    /// every refresh (`steady`) or with each of the board's frames. One that
    /// makes frames late is turned off for the run, as the Model 2 player's
    /// (`crate::tooslow`).
    pub(super) fn watch_filter(&mut self, drawn: gpu::Filter, whole: &[f32], running: bool, steady: bool) {
        let Some(g) = self.gpu.as_mut() else { return };
        self.filter_watch.times(&g.finish.take_times());
        self.filter_watch.whole(whole);
        let frame = std::time::Duration::from_secs_f64(1.0 / super::FPS);
        let refresh = g.refresh.map_or(frame, |hz| std::time::Duration::from_secs_f64(1.0 / hz));
        let late_after = crate::perf::gap_limit(refresh, frame, !steady);
        // (On the board's clock a picture has a whole frame.)
        let refresh = if steady { refresh } else { refresh.max(frame) };
        let Some(slow) = self.filter_watch.drawn(running, drawn, refresh, late_after, Instant::now()) else { return };
        eprintln!("screen filter {}", slow.said());
        self.menu.pages.turn_off_slow(slow);
        self.menu.warn(slow.said());
    }

    /// Give the renderer the styles the settings ask for, when they
    /// changed (the picture is then drawn again).
    pub(super) fn sync_styles(&mut self) {
        let home = self.saves.parent().map(Path::to_path_buf);
        let Some(g) = self.gpu.as_mut() else { return };
        if let Some(styles) = g.styling.update(&self.values, home.as_deref()) {
            g.renderer.set_styles(styles);
            g.drawn = None;
        }
    }

    /// The picture shown now drawn `w` by `h` (as large as fits, black
    /// around it), at `scale` times the board's pixels (None: as fits) and
    /// finished with `look`: its RGB pixels. A save's thumbnail and the
    /// still the launcher shows ([`Session::small_look`]), a photo.
    pub(super) fn picture_at(
        &mut self,
        w: u32,
        h: u32,
        scale: Option<u32>,
        look: Look,
    ) -> Result<(u32, u32, Vec<u8>), String> {
        if self.frame.is_none() {
            return Err("no picture yet".into());
        }
        self.sync_styles();
        let g = self.gpu.as_mut().ok_or("no window")?;
        let texture = super::menu::shot_texture(g, w, h);
        let view = texture.create_view(&Default::default());
        // (The picture alone, as large as fits: not where a frame places it in the window.)
        super::paint_picture(g, self.frame.as_ref(), scale, (w, h), &view, look, false);
        Ok((w, h, super::menu::rgb_of(g, &texture, w, h)))
    }

    /// How a small copy of the picture is finished: with the player's
    /// screen rows (brightness, gamma, black level) but no screen filter,
    /// whose lines a copy that small would only blur.
    pub(super) fn small_look(&self) -> Look {
        Look { filter: gpu::ScreenFilter::OFF, ..self.look() }
    }

    /// The picture now as a save's thumbnail (`saves::THUMB_SIZE`, 4:3),
    /// RGBA; None with no picture yet.
    pub(super) fn thumbnail(&mut self) -> Option<(u32, u32, Vec<u8>)> {
        let (w, h) = crate::saves::THUMB_SIZE;
        let (w, h, rgb) = self.picture_at(w, h, None, self.small_look()).ok()?;
        Some((w, h, rgb.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect()))
    }

    /// The game is left: its last picture, as the window showed it but
    /// without the screen filter ([`Session::small_look`]), kept as the
    /// thumbnail of where it was left (`resume.save`'s, beside it), as the
    /// Model 2 player keeps its. Written beside first (a reader never sees
    /// half a file).
    pub(super) fn keep_left_thumb(&mut self) {
        let Some((w, h, rgba)) = self.thumbnail() else { return };
        let file = crate::saves::thumb_path(&crate::saves::resume_in(&self.saves));
        let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        let part = file.with_extension("png.part");
        let kept = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&part, ::png::encode_rgb(w as usize, h as usize, &rgb)))
            .and_then(|()| std::fs::rename(&part, &file));
        if let Err(e) = kept {
            eprintln!("thumbnail: {}: {e}", file.display());
        }
    }

    /// F5, or a slot's Save here: the board model saves the slot between
    /// frames, and its thumbnail is the picture shown now, kept beside it
    /// as the Model 2 player keeps its (`saves::thumb_path`).
    pub(super) fn save_slot(&mut self, slot: u8) {
        super::Shared::ask(&self.shared.save, slot);
        // (A network game's board model refuses it, as Model 2's.)
        if self.net {
            return;
        }
        let thumb = crate::saves::thumb_path(&crate::saves::slot_in(&self.saves, slot));
        match self.thumbnail() {
            Some((w, h, rgba)) => {
                // (By the name the menu shows: `menu_layout`'s `playing`.)
                let title = romset::catalogue::display_name(&self.args.names[0]);
                self.menu.fresh_thumb(&title, slot, [w as usize, h as usize], rgba.clone());
                if let Some(dir) = thumb.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                crate::saves::write_thumb(thumb, w, h, rgba);
            }
            None => {
                let _ = std::fs::remove_file(thumb);
            }
        }
        self.slot_cache = None;
    }

    /// The save slots (quick save first): when and by what each was saved,
    /// its thumbnail. Read from the folder when the menu wants them, again
    /// after a save is written.
    pub(super) fn slot_infos(&mut self) -> Vec<Option<crate::saves::SlotInfo>> {
        let saves = &self.saves;
        let cache = self.slot_cache.get_or_insert_with(|| {
            (0..crate::menu::SLOTS).map(|n| crate::saves::read_info(&crate::saves::slot_in(saves, n))).collect()
        });
        cache.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The defaults finish nothing: the window's plain pass, as before.
    #[test]
    fn the_defaults_leave_the_picture_alone() {
        assert!(!Look::of(&GameSettings::default()).active());
        let s = GameSettings { shader: gpu::Filter::ArcadeCrt, ..Default::default() };
        assert!(Look::of(&s).active());
        let s = GameSettings { gamma: 110, ..Default::default() };
        assert!(Look::of(&s).active());
        let s = GameSettings { black_level: 32, ..Default::default() };
        assert!(Look::of(&s).active());
    }

    /// A screen filter turned off as too slow is not drawn, until it is
    /// chosen again; another one is.
    #[test]
    fn a_filter_that_is_too_slow_is_left_out() {
        let mut pages = crate::pages::Pages::default();
        let look = |filter| Look::of(&GameSettings { shader: filter, ..Default::default() });
        let crt = look(gpu::Filter::ArcadeCrt);
        assert!(crt.without_slow(&pages).filter == crt.filter);
        let slow = crate::tooslow::Slow { filter: gpu::Filter::ArcadeCrt, ms: 9.0, limit: 4.0 };
        assert!(slow.said().ends_with(" made frames late (9.0 ms a frame). It is off."));
        pages.turn_off_slow(slow);
        assert!(crt.without_slow(&pages).filter.is_off());
        assert!(!look(gpu::Filter::Lines).without_slow(&pages).filter.is_off());
    }

    /// A light-gun cabinet's screen filter is flat, as a Model 2 gun
    /// game's; every other keeps its curve.
    #[test]
    fn a_light_gun_set_is_flat() {
        let s = GameSettings { shader: gpu::Filter::ArcadeCrt, ..Default::default() };
        assert!(Look::for_set(&s, "vf3a").filter.curve > 0);
        assert_eq!(Look::for_set(&s, "lostwsga").filter.curve, 0);
    }
}
