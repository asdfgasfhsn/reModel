//! Photo mode (docs/photo-mode.md): the game frozen, seen from a free
//! camera, with a look of its own, captured to a PNG larger than the
//! window.
//!
//! The game's machine is never touched: its last seconds are kept as save
//! states and inputs (`model2::photo::History`, while playing), and photo
//! mode runs them again on a machine of its own (`model2::photo::Studio`),
//! which records what the free camera needs. The picture comes from that
//! machine's frame, drawn by the renderer's photo passes
//! (`gpu::Renderer::photo`), on the draw thread while the window shows it
//! and on the main thread for a capture. Here: the controls, the draw job
//! and `--photo`'s scripted sessions; the dock along the bottom edge (egui)
//! is `dock`.

mod dock;

use crate::launcher::Nav;
use dock::{Dock, Tab};
use model2::photo::Camera;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use winit::keyboard::KeyCode;

/// The key that opens and closes photo mode.
pub const KEY: KeyCode = KeyCode::F8;

/// Photo heights offered: the window's, then 1080p to 8K (the width is
/// the window's picture's shape).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Res {
    Window,
    H(u32),
}

pub const RESOLUTIONS: [Res; 5] = [Res::Window, Res::H(1080), Res::H(1440), Res::H(2160), Res::H(4320)];

impl Res {
    pub fn name(self) -> String {
        match self {
            Res::Window => "Window".into(),
            Res::H(2160) => "4K (2160)".into(),
            Res::H(4320) => "8K (4320)".into(),
            Res::H(h) => format!("{h}p"),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "window" => Some(Res::Window),
            "4k" | "4K" => Some(Res::H(2160)),
            "8k" | "8K" => Some(Res::H(4320)),
            _ => s.trim_end_matches('p').parse().ok().filter(|h| (240..=8640).contains(h)).map(Res::H),
        }
    }
}

/// Letterbox openings offered (width over height; 0: none).
pub const LETTERBOX: [(f32, &str); 6] =
    [(0.0, "Off"), (2.39, "2.39:1"), (1.85, "1.85:1"), (16.0 / 9.0, "16:9"), (4.0 / 3.0, "4:3"), (1.0, "1:1")];

/// What the photo is drawn with beyond its look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// Lay the game's HUD over the photo.
    pub hud: bool,
    /// Leave the 2D background (tile layers behind the 3D) out.
    pub hide_base: bool,
    /// Shading (None: the game's setting).
    pub shading: Option<gpu::Shading>,
    /// Bloom strength, percent.
    pub bloom: u8,
    pub depth: bool,
    /// Motion blur: images averaged (1: none), over this share of a frame
    /// before the one shown.
    pub blur: u32,
    pub shutter: f32,
    pub res: Res,
}

/// Photo mode while it's open.
pub struct Mode {
    pub camera: Camera,
    /// How far the frame's objects are (`model2::photo::scene_scale`): the
    /// camera moves by it.
    pub scale: f32,
    pub look: gpu::PhotoLook,
    pub opts: Options,
    /// Depth of field on (the look's aperture is kept while it's off).
    pub dof: bool,
    pub aperture: f32,
    /// The frames the time scrub reaches, the one shown, and the one live
    /// when photo mode opened.
    pub range: Option<(u64, u64)>,
    pub frame: u64,
    pub live: u64,
    /// A frame asked for by the scrub, not yet run.
    pub wanted: Option<u64>,
    /// The frame has smooth motion's recording: the free camera and motion
    /// blur work (not with the chip geometrizer).
    pub free: bool,
    /// The dock is shown (else only the picture); the tab it is on; the pad
    /// or keys last moved its focus (the focus ring shows).
    pub ui: bool,
    pub tab: Tab,
    pub dock: Dock,
    pub pad_used: bool,
    /// Opened from the Esc menu, which Back returns to.
    pub from_menu: bool,
    /// A mouse drag on the picture: the button and where it was.
    pub drag: Option<(winit::event::MouseButton, (f64, f64))>,
    pub last_click: Option<Instant>,
    /// Photos being written.
    pub saving: Vec<std::thread::JoinHandle<Result<String, String>>>,
    pub last_update: Instant,
    /// Focus picking asked for at this window pixel.
    pub pick: Option<(f64, f64)>,
    /// The near plane with the camera moved, a share of the scene's scale.
    pub near: f32,
    /// `--photo`'s `stay=SECONDS`: when to take the photo (named) and
    /// close, photo mode meanwhile open as a player has it.
    pub stay: Option<(Instant, Option<String>)>,
    /// Redraws while open, and how many of them drew the photo again
    /// (`stay` prints them).
    pub redraws: u64,
    pub renders: u64,
    /// What the last redraw's photo was drawn from, and how many redraws
    /// in a row since have changed nothing (photo mode then idles).
    pub last_job: Option<JobKey>,
    pub quiet: u32,
    /// What the board's renderer offers beyond the camera, the scrub and
    /// the look (`Caps`), and its frames a second (the scrub's seconds).
    pub caps: Caps,
    pub fps: f64,
}

/// What a board's photos can do beyond what every board's can (the free
/// camera with the frame's scene, the time scrub, depth of field, the look,
/// the effects of the finish, the HUD and 2D background rows): the rows
/// that need more are left out where it can't, as a row that does nothing
/// as things are is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    /// Motion blur (the scene posed between the frame before and this:
    /// Model 2's smooth motion).
    pub blur: bool,
    /// Motion blur's images are whole pictures held, one a frame, with
    /// nothing between them (Model 3's history): the shutter is the share
    /// of the images that are frames of their own ([`held_pictures`]).
    pub held: bool,
    /// The Model 2 renderer's picture rows: shading, bloom, depth buffer.
    pub picture: bool,
}

/// The Model 2 player's: all of them.
impl Default for Caps {
    fn default() -> Self {
        Caps { blur: true, held: false, picture: true }
    }
}

/// With whole pictures for motion blur's images ([`Caps::held`]): how
/// many of the pictures before the one shown, and it, `blur` images over
/// `shutter` take (at least two; one is no blur).
pub fn held_pictures(blur: u32, shutter: f32) -> u32 {
    if blur <= 1 {
        return 1;
    }
    ((blur as f32 * shutter).round() as u32).clamp(2, blur)
}

/// What a [`Job`] draws, to tell a redraw that changes the photo.
pub type JobKey = ([f32; 7], gpu::PhotoLook, Options, gpu::Quality, u32, f32);

impl Job {
    pub fn key(&self) -> JobKey {
        let c = &self.camera;
        (
            [c.eye[0], c.eye[1], c.eye[2], c.yaw, c.pitch, c.roll, c.zoom],
            self.look,
            self.opts,
            self.quality,
            self.ss,
            self.near,
        )
    }
}

/// Photo mode, idle, reads the gamepads this often (without redrawing,
/// unless they did something).
pub const IDLE_POLL: Duration = Duration::from_millis(33);
/// Quiet redraws in a row before photo mode idles (the last change is
/// shown, and egui settles).
pub const QUIET_REDRAWS: u32 = 3;

impl Mode {
    pub fn new(opts: Options) -> Self {
        Mode {
            camera: Camera::default(),
            scale: 1.0,
            look: gpu::PhotoLook::default(),
            opts,
            dof: false,
            aperture: 0.01,
            range: None,
            frame: 0,
            live: 0,
            wanted: None,
            free: false,
            ui: true,
            tab: Tab::Camera,
            dock: Dock::default(),
            pad_used: false,
            from_menu: false,
            drag: None,
            last_click: None,
            saving: Vec::new(),
            last_update: Instant::now(),
            pick: None,
            near: 0.01,
            stay: None,
            redraws: 0,
            renders: 0,
            last_job: None,
            quiet: 0,
            caps: Caps::default(),
            fps: model2::pacing::FPS,
        }
    }

    /// The look as drawn (depth of field off: no aperture).
    pub fn look(&self) -> gpu::PhotoLook {
        gpu::PhotoLook { aperture: if self.dof { self.aperture } else { 0.0 }, ..self.look }
    }

    /// The point the camera orbits: the focus distance with depth of field,
    /// else the scene's scale.
    pub fn pivot(&self) -> f32 {
        if self.dof {
            self.look.focus
        } else {
            self.scale
        }
    }

    pub fn reset_camera(&mut self) {
        self.camera = Camera::default();
    }

    /// The tabs the dock shows: those with something to set as things are.
    pub fn tabs(&self) -> Vec<Tab> {
        dock::TABS.iter().copied().filter(|t| t.rows().iter().any(|r| self.shows(*r))).collect()
    }

    /// The next (`d` 1) or previous (-1) tab, stopping at the ends.
    pub fn step_tab(&mut self, d: i32) {
        let tabs = self.tabs();
        let at = tabs.iter().position(|t| *t == self.tab).unwrap_or(0) as i32;
        self.tab = tabs[(at + d).clamp(0, tabs.len() as i32 - 1) as usize];
    }

    /// A navigation press from the pad or keys for the dock.
    pub fn press(&mut self, nav: Nav) {
        self.dock.navs.push(nav);
    }

    /// A d-pad press that repeats while held (`repeat_held`).
    pub fn press_held(&mut self, nav: Nav) {
        self.press(nav);
        let now = Instant::now();
        self.dock.held = Some((nav, now, now));
    }

    /// Repeat the held d-pad direction: after a short wait, every 60 ms,
    /// while `down` says it is still held.
    pub fn repeat_held(&mut self, now: Instant, down: impl Fn(Nav) -> bool) {
        let Some((nav, start, last)) = self.dock.held else { return };
        if !down(nav) {
            self.dock.held = None;
        } else if now - start > Duration::from_millis(400) && now - last > Duration::from_millis(60) {
            self.press(nav);
            self.dock.held = Some((nav, start, now));
        }
    }
}

impl Mode {
    /// A key pressed: what it asks of the player, if anything.
    pub fn key(&mut self, code: KeyCode, repeat: bool) -> Option<Action> {
        // (The hints name the keyboard's keys from here.)
        self.pad_used = false;
        // The dock's keys repeat while held; the rest act once.
        let nav = match code {
            KeyCode::PageUp => Some(Nav::Up),
            KeyCode::PageDown => Some(Nav::Down),
            KeyCode::Comma => Some(Nav::Left),
            KeyCode::Period => Some(Nav::Right),
            _ => None,
        };
        if let Some(n) = nav {
            self.press(n);
            return None;
        }
        if repeat {
            return None;
        }
        match code {
            KeyCode::Escape | KEY => Some(Action::Leave),
            // (On a button of the dock it presses that.)
            KeyCode::Enter | KeyCode::Space | KeyCode::NumpadEnter if self.ui => {
                self.press(Nav::Accept);
                None
            }
            KeyCode::Enter | KeyCode::Space | KeyCode::NumpadEnter => Some(Action::Take),
            KeyCode::F5 => Some(Action::Save),
            // (T is what the dock's cap says, as in the other dock.)
            KeyCode::KeyH | KeyCode::KeyT => {
                self.ui = !self.ui;
                None
            }
            KeyCode::Tab => {
                self.opts.hud = !self.opts.hud;
                None
            }
            KeyCode::Backspace => {
                self.reset_camera();
                None
            }
            KeyCode::BracketLeft => {
                self.step_tab(-1);
                None
            }
            KeyCode::BracketRight => {
                self.step_tab(1);
                None
            }
            _ => None,
        }
    }

    /// A gamepad button pressed.
    pub fn button(&mut self, b: gilrs::Button) -> Option<Action> {
        use gilrs::Button::*;
        self.pad_used = true;
        match b {
            // With the dock hidden there is only the shutter for A.
            South if !self.ui => Some(Action::Take),
            South => {
                self.dock.navs.push(Nav::Accept);
                None
            }
            East | Start | Mode => Some(Action::Leave),
            North => {
                self.ui = !self.ui;
                None
            }
            West => {
                self.opts.hud = !self.opts.hud;
                None
            }
            Select => {
                self.reset_camera();
                None
            }
            LeftTrigger => {
                self.step_tab(-1);
                None
            }
            RightTrigger => {
                self.step_tab(1);
                None
            }
            DPadUp => {
                self.press_held(Nav::Up);
                None
            }
            DPadDown => {
                self.press_held(Nav::Down);
                None
            }
            DPadLeft => {
                self.press_held(Nav::Left);
                None
            }
            DPadRight => {
                self.press_held(Nav::Right);
                None
            }
            _ => None,
        }
    }
}

/// The settings the dock's tabs hold (`Tab::rows`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Frame,
    Zoom,
    Roll,
    Dof,
    Focus,
    Aperture,
    Bokeh,
    Exposure,
    Contrast,
    Saturation,
    Warmth,
    Tint,
    Vignette,
    Grain,
    Aberration,
    Letterbox,
    Blur,
    Shutter,
    Hud,
    Background,
    Shading,
    Bloom,
    Depth,
    Near,
    Resolution,
    Reset,
}

/// What a row asks of the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Take,
    Leave,
    /// Quick save the frame shown (F5): after a scrub back, a moment the
    /// game has passed.
    Save,
}

const SHADINGS: [Option<gpu::Shading>; 4] =
    [None, Some(gpu::Shading::Flat), Some(gpu::Shading::Vertex), Some(gpu::Shading::Pixel)];
const BLOOMS: [u8; 4] = [0, 25, 50, 100];
const BLURS: [u32; 5] = [1, 4, 8, 16, 32];
const NEARS: [f32; 7] = [0.0, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1];

fn step_in<T: PartialEq + Copy>(list: &[T], v: T, d: i32) -> T {
    let i = list.iter().position(|x| *x == v).unwrap_or(0) as i32;
    list[(i + d).clamp(0, list.len() as i32 - 1) as usize]
}

impl Mode {
    /// Whether `row` does anything as things are (else it's left out).
    pub fn shows(&self, row: Row) -> bool {
        match row {
            Row::Frame => self.range.is_some(),
            Row::Zoom | Row::Roll | Row::Reset | Row::Near => self.free,
            Row::Focus | Row::Aperture | Row::Bokeh => self.dof,
            Row::Blur => self.free && self.caps.blur,
            Row::Shutter => self.free && self.caps.blur && self.opts.blur > 1,
            Row::Shading | Row::Bloom | Row::Depth => self.caps.picture,
            _ => true,
        }
    }

    /// Step `row` by `d` (left -1, right +1; `fine` for a smaller step).
    pub fn adjust(&mut self, row: Row, d: i32) {
        let f = d as f32;
        let l = &mut self.look;
        match row {
            Row::Frame => {
                if let Some((a, b)) = self.range {
                    let at = self.wanted.unwrap_or(self.frame) as i64 + d as i64;
                    self.wanted = Some(at.clamp(a as i64, b as i64) as u64);
                }
            }
            Row::Zoom => self.camera.zoom = (self.camera.zoom * 1.1f32.powf(f)).clamp(0.2, 20.0),
            Row::Roll => self.camera.roll += f * 2f32.to_radians(),
            Row::Dof => self.dof = d > 0,
            Row::Focus => l.focus = (l.focus * 1.05f32.powf(f)).max(1e-3),
            Row::Aperture => self.aperture = (self.aperture + f * 0.002).clamp(0.001, 0.03),
            Row::Bokeh => l.bokeh = (l.bokeh + f * 0.1).clamp(0.0, 1.0),
            Row::Exposure => l.exposure = (l.exposure + f * 0.1).clamp(-3.0, 3.0),
            Row::Contrast => l.contrast = (l.contrast + f * 0.05).clamp(0.5, 1.5),
            Row::Saturation => l.saturation = (l.saturation + f * 0.05).clamp(0.0, 2.0),
            Row::Warmth => l.warmth = (l.warmth + f * 0.05).clamp(-1.0, 1.0),
            Row::Tint => l.tint = (l.tint + f * 0.05).clamp(-1.0, 1.0),
            Row::Vignette => l.vignette = (l.vignette + f * 0.05).clamp(0.0, 1.0),
            Row::Grain => l.grain = (l.grain + f * 0.05).clamp(0.0, 1.0),
            Row::Aberration => l.aberration = (l.aberration + f * 0.05).clamp(0.0, 1.0),
            Row::Letterbox => {
                let all: Vec<f32> = LETTERBOX.iter().map(|x| x.0).collect();
                l.letterbox = step_in(&all, l.letterbox, d);
            }
            Row::Blur => self.opts.blur = step_in(&BLURS, self.opts.blur, d),
            Row::Shutter => self.opts.shutter = (self.opts.shutter + f * 0.05).clamp(0.05, 1.0),
            Row::Hud => self.opts.hud = d > 0,
            Row::Background => self.opts.hide_base = d < 0,
            Row::Shading => self.opts.shading = step_in(&SHADINGS, self.opts.shading, d),
            Row::Bloom => self.opts.bloom = step_in(&BLOOMS, self.opts.bloom, d),
            Row::Depth => self.opts.depth = d > 0,
            Row::Near => self.near = step_in(&NEARS, self.near, d),
            Row::Resolution => self.opts.res = step_in(&RESOLUTIONS, self.opts.res, d),
            Row::Reset => self.reset_camera(),
        }
    }

    /// The row's name and value, as shown.
    pub fn text(&self, row: Row) -> (&'static str, String) {
        let l = &self.look;
        let pct = |v: f32| format!("{:.0}%", v * 100.0);
        let signed = |v: f32| format!("{v:+.2}");
        let on = |b: bool| if b { "On" } else { "Off" }.to_string();
        match row {
            Row::Frame => (
                "Time",
                match self.range {
                    Some((_, b)) => {
                        let at = self.wanted.unwrap_or(self.frame);
                        if at == self.live {
                            "Live".into()
                        } else {
                            format!("{:.2} s before", (b.max(self.live) - at) as f64 / self.fps)
                        }
                    }
                    None => "Live".into(),
                },
            ),
            Row::Zoom => ("Field of view", format!("{:.2}x zoom", self.camera.zoom)),
            Row::Roll => ("Roll", format!("{:.0}°", self.camera.roll.to_degrees())),
            Row::Dof => ("Depth of field", on(self.dof)),
            Row::Focus => ("Focus distance", format!("{:.2}", l.focus / self.scale.max(1e-6))),
            Row::Aperture => ("Aperture (blur)", format!("{:.1}%", self.aperture * 100.0)),
            Row::Bokeh => ("Bokeh highlights", pct(l.bokeh)),
            Row::Exposure => ("Exposure", format!("{:+.1} EV", l.exposure)),
            Row::Contrast => ("Contrast", pct(l.contrast)),
            Row::Saturation => ("Saturation", pct(l.saturation)),
            Row::Warmth => ("Warmth", signed(l.warmth)),
            Row::Tint => ("Tint", signed(l.tint)),
            Row::Vignette => ("Vignette", pct(l.vignette)),
            Row::Grain => ("Film grain", pct(l.grain)),
            Row::Aberration => ("Chromatic aberration", pct(l.aberration)),
            Row::Letterbox => {
                ("Letterbox", LETTERBOX.iter().find(|x| x.0 == l.letterbox).map_or("Off", |x| x.1).to_string())
            }
            Row::Blur => {
                ("Motion blur", if self.opts.blur > 1 { format!("{} images", self.opts.blur) } else { "Off".into() })
            }
            Row::Shutter if self.caps.held => {
                ("Shutter", format!("{} frames", held_pictures(self.opts.blur, self.opts.shutter)))
            }
            Row::Shutter => ("Shutter", format!("{:.0}% of a frame", self.opts.shutter * 100.0)),
            Row::Hud => ("HUD", if self.opts.hud { "Shown" } else { "Hidden" }.into()),
            Row::Background => ("2D background", if self.opts.hide_base { "Hidden" } else { "Shown" }.into()),
            Row::Shading => (
                "Shading",
                match self.opts.shading {
                    None => "The game's setting".into(),
                    Some(s) => s.name().to_string(),
                },
            ),
            Row::Bloom => ("Bloom", if self.opts.bloom == 0 { "Off".into() } else { format!("{}%", self.opts.bloom) }),
            Row::Depth => ("Depth buffer", on(self.opts.depth)),
            Row::Near => (
                "Near clip",
                if self.near == 0.0 { "The game's".into() } else { format!("{:.1}% of the scene", self.near * 100.0) },
            ),
            Row::Resolution => ("Photo size", self.opts.res.name()),
            Row::Reset => ("Reset camera", String::new()),
        }
    }

    /// Move the camera for `dt` seconds of held controls: `mv` along its
    /// axes (right, up, forward; -1 to 1), `look` yaw and pitch, `roll`,
    /// `zoom` (in or out), each -1 to 1.
    pub fn fly(&mut self, dt: f32, mv: [f32; 3], look: [f32; 2], roll: f32, zoom: f32) {
        if !self.free {
            return;
        }
        let speed = self.scale * 0.5 * dt;
        if mv != [0.0; 3] {
            self.camera.travel(mv.map(|v| v * speed));
        }
        self.camera.yaw += look[0] * 1.2 * dt;
        self.camera.pitch = (self.camera.pitch + look[1] * 1.2 * dt).clamp(-1.55, 1.55);
        self.camera.roll += roll * 0.8 * dt;
        if zoom != 0.0 {
            self.camera.zoom = (self.camera.zoom * (1.0 + zoom * dt)).clamp(0.2, 20.0);
        }
    }

    /// A mouse drag by (`dx`, `dy`) pixels with `button`.
    pub fn drag_by(&mut self, button: winit::event::MouseButton, dx: f32, dy: f32) {
        if !self.free {
            return;
        }
        use winit::event::MouseButton::*;
        match button {
            Left => self.camera.orbit(self.pivot(), dx * 0.005, dy * 0.005),
            Right => {
                self.camera.yaw += dx * 0.003;
                self.camera.pitch = (self.camera.pitch + dy * 0.003).clamp(-1.55, 1.55);
            }
            _ => self.camera.travel([-dx * self.scale * 0.002, dy * self.scale * 0.002, 0.0]),
        }
    }

    /// The mouse wheel by `lines` (up: in).
    pub fn wheel(&mut self, lines: f32) {
        if self.free {
            self.camera.travel([0.0, 0.0, lines * self.scale * 0.08]);
        }
    }
}

/// The photo's size: the window picture's shape at `res`'s height.
pub fn size(res: Res, window: (u32, u32)) -> (u32, u32) {
    let h = match res {
        Res::Window => window.1,
        Res::H(h) => h,
    };
    let w = (h as f64 * window.0 as f64 / window.1.max(1) as f64).round() as u32;
    (w.max(1), h.max(1))
}

/// What a photo may take on the GPU, bytes: about 1.4 GB, so that a 4K
/// photo draws with a desktop and its compositor using most of an 8 GB
/// card.
const GPU_BYTES: f64 = 1.4e9;

/// The most pixels worth drawing a photo at, whatever the memory.
const DRAW_PIXELS: f64 = 36e6;

/// What the GPU holds for each pixel the photo is drawn at, bytes
/// (measured: docs/photo-mode.md): the picture, its depth and depth test,
/// the 3D layer and its depth buffer, the look's 16-bit float picture and
/// the bloom chain, 28 in all; the HUD's two pictures and the motion
/// blur's sum take 8 more each.
fn bytes_per_pixel(o: &Options) -> f64 {
    28.0 + if o.hud { 8.0 } else { 0.0 } + if o.blur > 1 { 8.0 } else { 0.0 }
}

/// What 4x multisampling adds to a pixel: colour and depth, 4 samples each.
const MSAA_BYTES: f64 = 32.0;

/// Supersampling for a photo of `w` x `h` at `cost` bytes a pixel: as many
/// times the size a side (up to 4) as keeps the picture drawn within the
/// budget and `max_side`.
fn supersampling(w: u32, h: u32, max_side: u32, cost: f64) -> u32 {
    let px = w as f64 * h as f64;
    let mut k = (((DRAW_PIXELS).min(GPU_BYTES / cost) / px).sqrt().floor() as u32).clamp(1, 4);
    while k > 1 && (w * k > max_side || h * k > max_side) {
        k -= 1;
    }
    k
}

/// Multisampling to go with supersampling `k`: 4x only where the picture
/// is not supersampled (supersampling already antialiases, and the
/// multisampled targets would cost more than the whole picture) and fits
/// the budget.
fn multisampling(w: u32, h: u32, k: u32, cost: f64) -> u32 {
    if k == 1 && w as f64 * h as f64 * (cost + MSAA_BYTES) <= GPU_BYTES {
        4
    } else {
        1
    }
}

/// What a fault says.
pub(crate) fn fault_text(e: &gpu::GpuFault) -> String {
    match e {
        gpu::GpuFault::OutOfMemory => "out of GPU memory".into(),
        gpu::GpuFault::Other(e) => e.clone(),
    }
}

/// Why a photo of `w` x `h` cannot be taken on a GPU with textures up to
/// `max_side` a side and buffers up to `max_buffer` bytes, if it cannot: a
/// very wide window at a big size, or a size whose readback buffer is
/// over the limit.
pub(crate) fn refusal(w: u32, h: u32, max_side: u32, max_buffer: u64) -> Option<String> {
    if w > max_side || h > max_side {
        return Some(format!(
            "A {w}x{h} photo is over this GPU's largest picture ({max_side} a side): choose a smaller size, or a narrower window"
        ));
    }
    let need = gpu::Renderer::readback_bytes(w, h, 4);
    (need > max_buffer).then(|| {
        format!(
            "A {w}x{h} photo is too large for this GPU (its readback needs {} MB, the most is {} MB): choose a smaller size",
            need >> 20,
            max_buffer >> 20
        )
    })
}

/// What to try, in order, for a photo of `w` x `h` at `cost` bytes a
/// pixel: the first step is 1080p at 4x (7680x4320), 1440p at 3x, 4K at 2x,
/// then each smaller supersampling (no multisampling), then the picture at
/// its own size with 4x multisampling where the budget allows, and last
/// with none. The GPU running out of memory moves down a step.
fn ladder(w: u32, h: u32, max_side: u32, cost: f64) -> Vec<(u32, u32)> {
    let k = supersampling(w, h, max_side, cost);
    let mut steps: Vec<(u32, u32)> = (1..=k).rev().map(|k| (k, multisampling(w, h, k, cost))).collect();
    if !steps.contains(&(1, 1)) {
        steps.push((1, 1));
    }
    steps
}

/// "7680x4320 with 4x MSAA" for a photo of `w` x `h` at `k` and `msaa`.
fn describe_sampling(w: u32, h: u32, k: u32, msaa: u32) -> String {
    if msaa > 1 {
        format!("{}x{} with {msaa}x MSAA", w * k, h * k)
    } else {
        format!("{}x{}", w * k, h * k)
    }
}

/// Where photos go: `reModel/<set>/` in the user's pictures folder (the
/// XDG pictures directory on Linux, Pictures on macOS and Windows), or
/// `--photo-dir`. Without a pictures folder, `<data dir>/<set>/photos/`.
/// With a photos folder chosen in System settings, `<folder>/<set>/`.
/// Started by RecompLauncher (`RECOMPLAUNCHER_DATA`) or in portable mode:
/// `<data>/photos/<set>/`,
/// whatever was chosen (but `--photo-dir` still wins).
pub fn dir(set: &str, over: Option<&Path>) -> PathBuf {
    if let Some(d) = over {
        return d.to_path_buf();
    }
    if let Some(root) = crate::settings::photos_root() {
        return root.join(set);
    }
    // Under RecompLauncher: `<data>/photos/<set>/`, in its folder.
    if let Some(d) = crate::settings::confined_data() {
        return d.join("photos").join(set);
    }
    match dirs::picture_dir() {
        Some(p) => p.join("reModel").join(set),
        None => crate::settings::data_dir().join(set).join("photos"),
    }
}

/// A file name for a photo of `set` at `frame`, not yet taken in `dir`.
pub fn file_name(dir: &Path, set: &str, frame: u64, name: Option<&str>) -> PathBuf {
    if let Some(n) = name {
        return dir.join(format!("{n}.png"));
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    (0..)
        .map(|k| dir.join(format!("{set}-{secs}-{frame}{}.png", if k == 0 { String::new() } else { format!("-{k}") })))
        .find(|p| !p.exists())
        .unwrap()
}

/// `--photo`'s session: at game frame `at`, open photo mode, set these,
/// take a photo, close it.
#[derive(Clone, Debug, Default)]
pub struct Script {
    pub at: u64,
    pub sets: Vec<(String, String)>,
}

/// `--photo FRAME[:KEY=VALUE,...]`, sessions separated by `;`.
pub fn parse_scripts(s: &str) -> Result<Vec<Script>, String> {
    let mut out = Vec::new();
    for item in s.split(';').filter(|x| !x.is_empty()) {
        let (at, rest) = item.split_once(':').unwrap_or((item, ""));
        let at = at.trim().parse().map_err(|_| format!("--photo: bad frame {at}"))?;
        let mut sets = Vec::new();
        for kv in rest.split(',').filter(|x| !x.is_empty()) {
            let (k, v) = kv.split_once('=').ok_or_else(|| format!("--photo: {kv} wants KEY=VALUE"))?;
            if !SCRIPT_KEYS.contains(&k) {
                return Err(format!("--photo: unknown {k} (one of {})", SCRIPT_KEYS.join(", ")));
            }
            sets.push((k.to_string(), v.to_string()));
        }
        out.push(Script { at, sets });
    }
    Ok(out)
}

pub const SCRIPT_KEYS: &[&str] = &[
    "back",
    "orbit",
    "tilt",
    "yaw",
    "pitch",
    "roll",
    "x",
    "y",
    "z",
    "zoom",
    "fov",
    "focus",
    "dof",
    "bokeh",
    "exposure",
    "contrast",
    "saturation",
    "warmth",
    "tint",
    "vignette",
    "grain",
    "aberration",
    "letterbox",
    "blur",
    "shutter",
    "hud",
    "background",
    "shading",
    "bloom",
    "depth",
    "near",
    "res",
    "name",
    "save",
    "stay",
];

impl Mode {
    /// Apply one of `--photo`'s settings (all but `back`, the scrub, and
    /// `name`, which the player reads). Distances are in the scene's
    /// scale, angles in degrees.
    pub fn script(&mut self, k: &str, v: &str) -> Result<(), String> {
        let num = || v.parse::<f32>().map_err(|_| format!("--photo: {k}={v} wants a number"));
        let on = || match v {
            "on" | "1" | "true" => Ok(true),
            "off" | "0" | "false" => Ok(false),
            _ => Err(format!("--photo: {k}={v} wants on or off")),
        };
        let s = self.scale;
        // The camera's words are `model2::photo`'s, as `scene render
        // --camera` takes them.
        if self.camera.set_word(k, v, s, self.pivot()).map_err(|e| format!("--photo: {e}"))? {
            return Ok(());
        }
        match k {
            "focus" => self.look.focus = num()? * s,
            "dof" => {
                let a = num()?;
                self.dof = a > 0.0;
                if a > 0.0 {
                    self.aperture = (a / 100.0).clamp(0.001, 0.03);
                }
            }
            "bokeh" => self.look.bokeh = num()?,
            "exposure" => self.look.exposure = num()?,
            "contrast" => self.look.contrast = num()?,
            "saturation" => self.look.saturation = num()?,
            "warmth" => self.look.warmth = num()?,
            "tint" => self.look.tint = num()?,
            "vignette" => self.look.vignette = num()?,
            "grain" => self.look.grain = num()?,
            "aberration" => self.look.aberration = num()?,
            "letterbox" => {
                self.look.letterbox = match v.split_once(':') {
                    Some((a, b)) => {
                        let (a, b): (f32, f32) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(1.0));
                        a / b.max(1e-3)
                    }
                    None => num()?,
                }
            }
            "blur" => self.opts.blur = (num()? as u32).clamp(1, 64),
            "shutter" => self.opts.shutter = num()?.clamp(0.01, 1.0),
            "hud" => self.opts.hud = on()?,
            "background" => self.opts.hide_base = !on()?,
            "shading" => {
                self.opts.shading = Some(gpu::Shading::parse(v).ok_or("--photo: shading wants flat, vertex or pixel")?)
            }
            "bloom" => self.opts.bloom = num()?.clamp(0.0, 100.0) as u8,
            "depth" => self.opts.depth = on()?,
            "near" => self.near = num()?.clamp(0.0, 50.0) / 100.0,
            "res" => {
                self.opts.res = Res::parse(v).ok_or("--photo: res wants window, 1080, 1440, 4k, 8k or a height")?
            }
            _ => {}
        }
        Ok(())
    }
}

/// `--photo`'s runner, one for both boards' players: which session is
/// next (the earliest, however the sessions were given), the order its
/// steps run in (`back`, `save`, `name`, `stay` and the rest, as written),
/// `stay=` (photo mode left open as a player has it, the photo taken and
/// photo mode closed once its time is up), and its log lines. What is a
/// board's own is behind [`ScriptHost`]: how photo mode opens on the frame
/// reached, how the scrub reaches a frame, how a moment is kept and how
/// the picture is grabbed, which differ because the boards' machines and
/// renderers do (Model 2 runs its studio machine again from the history;
/// Model 3 lists the history's pictures again, the board model stopped
/// on its own thread).
pub(crate) trait ScriptHost {
    /// Photo mode while open.
    fn script_mode(&mut self) -> Option<&mut Mode>;
    /// Open photo mode on the frame reached (an error: it stays closed,
    /// and the game goes on).
    fn script_open(&mut self) -> Result<(), String>;
    /// The scrub to `frame` (`back=`).
    fn script_go(&mut self, frame: u64) -> Result<(), String>;
    /// `save=`: keep the moment shown, as F5 in photo mode does.
    fn script_save_moment(&mut self);
    /// The photo, named `name` (None: the next free name), written before
    /// it returns; its log line.
    fn script_take(&mut self, name: Option<&str>) -> Result<String, String>;
    /// Close photo mode after a session (the game goes on).
    fn script_close(&mut self);
}

/// Take the earliest of `--photo`'s sessions due by game frame `frame`
/// (sessions given out of order run in frame order).
pub fn next_script(queue: &mut std::collections::VecDeque<Script>, frame: u64) -> Option<Script> {
    let (i, _) = queue.iter().enumerate().filter(|(_, s)| s.at <= frame).min_by_key(|(_, s)| s.at)?;
    queue.remove(i)
}

/// The frame the earliest session waits for.
pub fn first_script_at(queue: &std::collections::VecDeque<Script>) -> Option<u64> {
    queue.iter().map(|s| s.at).min()
}

/// Run one of `--photo`'s sessions: open photo mode, set it up, then take
/// the photo and close, or with `stay=` leave it open until
/// [`script_stay_due`].
pub(crate) fn run_script(host: &mut impl ScriptHost, script: &Script) {
    let t = Instant::now();
    if let Err(e) = host.script_open() {
        eprintln!("--photo: {e}");
        return;
    }
    if let Some(m) = host.script_mode() {
        println!(
            "photo         opened in {:.0} ms on frame {} (the scene's scale {:.1})",
            t.elapsed().as_secs_f64() * 1000.0,
            m.live,
            m.scale
        );
    }
    let mut name = None;
    let mut stay = None;
    for (k, v) in &script.sets {
        let Some(m) = host.script_mode() else { break };
        match k.as_str() {
            "stay" => match v.parse::<f64>() {
                Ok(secs) if secs >= 0.0 => stay = Some(Duration::from_secs_f64(secs)),
                _ => eprintln!("--photo: stay={v} wants seconds"),
            },
            "back" => {
                let back: u64 = v.parse().unwrap_or(0);
                let to = m.range.map_or(m.frame, |r| m.live.saturating_sub(back).max(r.0));
                let t = Instant::now();
                match host.script_go(to) {
                    Ok(()) => {
                        println!("photo         back to frame {to} in {:.1} ms", t.elapsed().as_secs_f64() * 1000.0)
                    }
                    Err(e) => eprintln!("--photo: back={v}: {e}"),
                }
            }
            "name" => name = Some(v.clone()),
            "save" => host.script_save_moment(),
            _ => {
                if let Err(e) = m.script(k, v) {
                    eprintln!("{e}");
                }
            }
        }
    }
    if let (Some(d), Some(m)) = (stay, host.script_mode()) {
        (m.redraws, m.renders) = (0, 0);
        m.stay = Some((Instant::now() + d, name));
        return;
    }
    script_end(host, name.as_deref());
}

/// The end of a session: the photo, then close.
fn script_end(host: &mut impl ScriptHost, name: Option<&str>) {
    match host.script_take(name) {
        Ok(line) => println!("photo         {line}"),
        Err(e) => eprintln!("--photo: {e}"),
    }
    host.script_close();
}

/// `stay=`: once its time is up, what the session cost (redraws, and how
/// many drew the photo again), the photo, and close. True if it closed.
pub(crate) fn script_stay_due(host: &mut impl ScriptHost) -> bool {
    let Some(m) = host.script_mode() else { return false };
    let Some((at, _)) = &m.stay else { return false };
    if Instant::now() < *at {
        return false;
    }
    let (_, name) = m.stay.take().unwrap();
    println!("photo         stayed: {} redraws, {} drew the photo", m.redraws, m.renders);
    script_end(host, name.as_deref());
    true
}

/// The toast for a photo written, from `take_photo`'s line: "Saved
/// NAME.png (3840x2160)" (None: the line is a failure's).
pub fn saved_notice(line: &str) -> Option<String> {
    line.contains("; written in")
        .then(|| {
            let (path, rest) = line.split_once(" (")?;
            let name = Path::new(path).file_name()?.to_string_lossy();
            let size = rest.split(',').next()?;
            Some(format!("Saved {name} ({size})"))
        })
        .flatten()
}

/// Wait for photos being written; say what became of them.
pub fn reap(saving: &mut Vec<std::thread::JoinHandle<Result<String, String>>>, wait: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut keep = Vec::new();
    for h in saving.drain(..) {
        if wait || h.is_finished() {
            out.push(match h.join() {
                Ok(Ok(s)) => s,
                Ok(Err(e)) => e,
                Err(_) => "the photo's writer stopped".into(),
            });
        } else {
            keep.push(h);
        }
    }
    *saving = keep;
    out
}

/// The draw thread's job in photo mode: the camera and look to draw the
/// captured frame (`draw::Core::frame`, the studio's) with.
#[derive(Clone)]
pub struct Job {
    pub camera: Camera,
    pub look: gpu::PhotoLook,
    pub opts: Options,
    pub quality: gpu::Quality,
    pub rules: (&'static romset::Shading, u64),
    /// Times the output's size a side to draw at.
    pub ss: u32,
    /// The near plane (view space z; 0: the game's).
    pub near: f32,
}

/// The photo's images: the geometry for each (raster stream, lighting
/// side channel), kept in `cache` for the same frame, camera and blur.
pub type Shots = Vec<(model2::smooth::Drawing, Option<std::sync::Arc<model2::light::Frame>>)>;

/// What `shots` were made for.
#[derive(Clone, PartialEq)]
pub struct ShotKey {
    frame: usize,
    camera: [f32; 7],
    blur: u32,
    shutter: f32,
    lit: bool,
}

/// Everything else a photo's picture is drawn from, beyond its geometry
/// (`ShotKey`): the same key and geometry draw the same picture, so the
/// window shows the one drawn last again (`gpu::Renderer::photo_again`).
#[derive(Clone, PartialEq)]
pub struct DrawKey {
    look: gpu::PhotoLook,
    opts: Options,
    quality: gpu::Quality,
    rules: (usize, u64),
    ss: u32,
    near: f32,
    view: String,
    origin: (u32, u32),
    format: wgpu::TextureFormat,
}

impl DrawKey {
    fn new(job: &Job, view: &model2::video::View, origin: (u32, u32), format: wgpu::TextureFormat) -> Self {
        DrawKey {
            look: job.look,
            opts: job.opts,
            quality: job.quality,
            rules: (job.rules.0 as *const romset::Shading as usize, job.rules.1),
            ss: job.ss,
            near: job.near,
            view: format!("{view:?}"),
            origin,
            format,
        }
    }
}

/// Draw `job` of the frame in `core` into `target`, `view` at `origin`.
pub fn draw(
    core: &mut crate::draw::Core,
    job: &Job,
    target: &wgpu::TextureView,
    view: &model2::video::View,
    origin: (u32, u32),
    format: wgpu::TextureFormat,
) -> Duration {
    let t = Instant::now();
    let f = &core.frame;
    if f.is_empty() {
        return Duration::ZERO;
    }
    let lit = job.quality.shading != gpu::Shading::Flat || job.quality.materials;
    core.renderer.set_light_rules(job.rules.0, job.rules.1);
    core.renderer.set_quality(job.quality);
    // The geometry: the camera's, at each motion blur image's place
    // between the frame before and this one; or the frame's own.
    let c = &job.camera;
    let key = ShotKey {
        frame: f.smooth().map_or(0, |sf| std::sync::Arc::as_ptr(sf) as usize),
        camera: [c.eye[0], c.eye[1], c.eye[2], c.yaw, c.pitch, c.roll, c.zoom],
        blur: job.opts.blur,
        shutter: job.opts.shutter,
        lit,
    };
    let fresh = !matches!(&core.photo_shots, Some((k, _)) if *k == key);
    if fresh {
        let shots: Shots = match f.smooth() {
            Some(sf) => {
                let n = job.opts.blur.max(1);
                (0..n)
                    .map(|i| {
                        let t = if n == 1 { 1.0 } else { 1.0 - job.opts.shutter * (n - 1 - i) as f32 / (n - 1) as f32 };
                        let (stream, side) = model2::photo::render(sf, c, t, lit);
                        (stream, side.map(std::sync::Arc::new))
                    })
                    .collect()
            }
            None => {
                let own = model2::smooth::Drawing { stream: f.stream().to_vec(), z_low: f.z_low().to_vec() };
                vec![(own, f.light_frame().cloned())]
            }
        };
        core.photo_shots = Some((key, shots));
    }
    // The same picture as the one drawn last: its final pass again.
    let drawn = DrawKey::new(job, view, origin, format);
    let out = (view.width as u32, view.height as u32);
    if !fresh && core.photo_drawn.as_ref() == Some(&drawn) && core.renderer.photo_again(target, format, origin, out) {
        return t.elapsed();
    }
    core.photo_drawn = Some(drawn);
    let crate::draw::Core { frame, renderer, photo_shots, .. } = core;
    let shots = &photo_shots.as_ref().unwrap().1;
    let points = frame.points();
    let list: Vec<gpu::PhotoShot> = shots
        .iter()
        .map(|(s, l)| gpu::PhotoShot { stream: &s.stream, z_low: &s.z_low, points, light: l.clone() })
        .collect();
    let k = job.ss.max(1);
    let big = model2::video::View {
        width: view.width * k as usize,
        height: view.height * k as usize,
        sx: view.sx * k as f32,
        sy: view.sy * k as f32,
        ..*view
    };
    let req = gpu::PhotoRequest {
        view: big,
        shots: &list,
        hud: job.opts.hud,
        hide_base: job.opts.hide_base,
        look: job.look,
        bloom_levels: k.ilog2(),
        near: job.near,
    };
    renderer.photo(frame, &req, target, format, origin, out);
    t.elapsed()
}

/// The dock's readout: the photo's size and, with the free camera, its
/// zoom and roll; else why the camera is fixed.
pub fn status(m: &Mode, window: (u32, u32)) -> String {
    let (w, h) = size(m.opts.res, window);
    if m.free {
        format!("{w}×{h} · {:.2}x zoom · roll {:.0}°", m.camera.zoom, m.camera.roll.to_degrees())
    } else {
        format!("{w}×{h} · fixed camera (the free camera needs the native geometrizer)")
    }
}

/// Where the picture is in the window, in points: the thirds grid and the
/// readout line up with it.
pub fn picture_rect(origin: (u32, u32), view: &model2::video::View, ppp: f32) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(origin.0 as f32, origin.1 as f32) / ppp,
        egui::vec2(view.width as f32, view.height as f32) / ppp,
    )
}

impl Mode {
    /// One redraw's held controls: keys (`keys`, those held) and the pad's
    /// sticks and triggers move the camera, its d-pad repeats in the dock.
    /// `sticks`: whether the left and right sticks fly the camera
    /// ([`camera_sticks`]: not one that points a gun).
    pub fn steer(
        &mut self,
        now: Instant,
        keys: &std::collections::HashSet<KeyCode>,
        pad: Option<gilrs::Gamepad>,
        sticks: [bool; 2],
    ) {
        let [left, right] = sticks;
        let m = self;
        let dt = (now - m.last_update).as_secs_f32().min(0.1);
        m.last_update = now;
        let key = |k: KeyCode| keys.contains(&k) as i32 as f32;
        let fast = if key(KeyCode::ShiftLeft) + key(KeyCode::ShiftRight) > 0.0 {
            4.0
        } else if key(KeyCode::ControlLeft) > 0.0 {
            0.25
        } else {
            1.0
        };
        let mut mv = [
            key(KeyCode::KeyD) - key(KeyCode::KeyA),
            key(KeyCode::KeyR) - key(KeyCode::KeyF),
            key(KeyCode::KeyW) - key(KeyCode::KeyS),
        ];
        let mut look =
            [key(KeyCode::ArrowRight) - key(KeyCode::ArrowLeft), key(KeyCode::ArrowDown) - key(KeyCode::ArrowUp)];
        let mut roll = key(KeyCode::KeyE) - key(KeyCode::KeyQ);
        let mut zoom = key(KeyCode::KeyX) - key(KeyCode::KeyZ);
        if let Some(p) = pad {
            let axis = |a: gilrs::Axis| {
                let v = p.value(a);
                if v.abs() < 0.15 {
                    0.0
                } else {
                    v
                }
            };
            let button = |b: gilrs::Button| p.button_data(b).map_or(0.0, |d| d.value());
            if left {
                mv[0] += axis(gilrs::Axis::LeftStickX);
                mv[2] += axis(gilrs::Axis::LeftStickY);
            }
            if right {
                look[0] += axis(gilrs::Axis::RightStickX);
                look[1] -= axis(gilrs::Axis::RightStickY);
            }
            // LB and RB switch the dock's tabs: the stick clicks roll.
            roll += p.is_pressed(gilrs::Button::RightThumb) as i32 as f32
                - p.is_pressed(gilrs::Button::LeftThumb) as i32 as f32;
            let held = |n: Nav| match n {
                Nav::Up => p.is_pressed(gilrs::Button::DPadUp),
                Nav::Down => p.is_pressed(gilrs::Button::DPadDown),
                Nav::Left => p.is_pressed(gilrs::Button::DPadLeft),
                _ => p.is_pressed(gilrs::Button::DPadRight),
            };
            m.repeat_held(now, held);
            zoom += button(gilrs::Button::RightTrigger2) - button(gilrs::Button::LeftTrigger2);
        }
        m.fly(dt, mv.map(|v| v * fast), look, roll, zoom);
    }

    /// Mouse input in photo mode (not over the dock), the pointer `at`:
    /// drags move the camera, a double-click picks the focus, the wheel
    /// moves in and out.
    pub fn mouse(&mut self, ev: &winit::event::WindowEvent, at: Option<(f64, f64)>) {
        let m = self;
        use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
        match ev {
            WindowEvent::MouseInput { state, button, .. } => {
                if *state == ElementState::Pressed {
                    if let Some(at) = at {
                        m.drag = Some((*button, at));
                        let double = m.last_click.is_some_and(|t| t.elapsed() < Duration::from_millis(350));
                        if *button == winit::event::MouseButton::Left {
                            if double {
                                m.pick = Some(at);
                                m.last_click = None;
                            } else {
                                m.last_click = Some(Instant::now());
                            }
                        }
                    }
                } else {
                    m.drag = None;
                }
                m.pad_used = false;
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some((b, from)) = m.drag {
                    m.drag_by(b, (position.x - from.0) as f32, (position.y - from.1) as f32);
                    m.drag = Some((b, (position.x, position.y)));
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                m.wheel(lines);
            }
            _ => {}
        }
    }
}

// ---- The player's side: opening and closing, controls, captures. ----

/// Why photo mode won't open over this game, if it won't: link play draws
/// several machines (a photo is one machine's picture), and a network game
/// would hold up the other players while this machine stood still.
pub(crate) fn refused(link: bool, net: bool) -> Option<&'static str> {
    if link {
        Some("not in link play (it is one machine's picture)")
    } else if net {
        Some("not in a network game (the other players would wait)")
    } else {
        None
    }
}

impl crate::Play {
    /// A redraw in photo mode: the controls, then the photo drawn into the
    /// window with the dock over it (the game stays paused).
    pub(crate) fn photo_frame(&mut self) {
        if script_stay_due(self) {
            return;
        }
        self.photo_update();
        if self.photo.is_none() {
            return;
        }
        // `--perf-log`: the photo's redraws aren't the game's.
        if let Some(p) = self.session.as_mut().and_then(|s| s.perf.as_mut()) {
            p.pause();
        }
        let Some(g) = &mut self.gpu else { return };
        g.drawer.finish();
        self.take_report();
        if self.photo.is_none() {
            // The photo's draw failed: photo mode closed.
            return;
        }
        // The window's preview: at most 8 motion blur images, to keep it
        // moving (the photo takes them all).
        let job = self.photo_job(1, 4).map(|mut j| {
            j.opts.blur = j.opts.blur.min(8);
            j
        });
        let changed = if let Some(m) = &mut self.photo {
            let key = job.as_ref().map(Job::key);
            let changed = key != m.last_job;
            m.last_job = key;
            m.redraws += 1;
            m.renders += changed as u64;
            changed
        } else {
            false
        };
        let time_gpu = self.want_gpu_time();
        let g = self.gpu.as_mut().unwrap();
        let window = (g.view.width as u32, g.view.height as u32);
        let size = [g.config.width, g.config.height];
        let picture = picture_rect(g.origin, &g.view, g.window.scale_factor() as f32);
        let (menu, m) = (&mut self.menu, self.photo.as_mut().unwrap());
        let line = status(m, window);
        let (paint, actions) = crate::run_overlay(g, false, size, None, |ctx| {
            menu.photo_notices(ctx);
            m.ui(ctx, picture, &line)
        });
        let job = crate::draw::Job {
            game: None,
            photo: job,
            view: g.view,
            origin: g.origin,
            config: g.config.clone(),
            overlay: Some(paint),
            surround: None,
            border: None,
            hash: self.frame_log.is_some(),
            time_gpu,
            warm: false,
        };
        g.drawer.submit(job);
        if !g.drawer.overlaps() {
            self.take_report();
        }
        if self.photo.is_none() {
            return;
        }
        for a in actions {
            self.photo_action(a);
        }
        self.status();
        self.photo_idle(changed);
    }

    /// After a redraw in photo mode: with nothing changing for a few
    /// redraws (the photo, keys held, a drag, egui wanting a redraw), no
    /// next one until input (`window_event`), a gamepad event (read every
    /// `IDLE_POLL`), or egui's or `stay=`'s time.
    fn photo_idle(&mut self, changed: bool) {
        let repaint = self.gpu.as_ref().map_or(Duration::ZERO, |g| g.overlay.repaint);
        let held = !self.keys.is_empty();
        let Some(m) = &mut self.photo else {
            self.idle_wake = None;
            return;
        };
        let busy = changed || held || m.drag.is_some() || repaint.is_zero() || !m.saving.is_empty();
        m.quiet = if busy { 0 } else { m.quiet + 1 };
        let now = Instant::now();
        let idle = m.quiet >= QUIET_REDRAWS;
        self.idle_wake = idle.then(|| now + IDLE_POLL);
        let egui_at = (repaint < Duration::from_secs(3600)).then(|| now + repaint);
        let stay_at = m.stay.as_ref().map(|(t, _)| *t);
        self.idle_redraw_at = match (egui_at, stay_at) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
        .filter(|_| idle);
    }

    /// Open photo mode on the frame shown (the game pauses).
    pub(crate) fn enter_photo(&mut self) -> Result<(), String> {
        let rom = self.settings.rom.clone();
        let opts = Options {
            hud: false,
            hide_base: false,
            shading: None,
            bloom: if self.temporal_supported { self.values.bloom } else { 0 },
            depth: self.values.depth,
            blur: 1,
            shutter: 0.5,
            res: Res::H(2160),
        };
        let s = self.session.as_mut().filter(|s| !s.preview).ok_or("no game")?;
        if let Some(why) = refused(s.link.is_some(), s.net.is_some()) {
            return Err(why.into());
        }
        let mut studio = match s.studio.take() {
            Some(st) => st,
            None => {
                let roms = romset::RomSet::load(s.game, &rom, false).map_err(|e| e.to_string())?;
                model2::photo::Studio::new(&roms, &mut s.machine)
            }
        };
        // The frame shown: the game's, or run-ahead's that many on.
        let real = s.machine.frames;
        let ahead = s.run_ahead.as_ref().filter(|ra| ra.is_ahead_of(&s.machine)).map_or(0, |ra| ra.frames());
        let range = s.history.as_ref().and_then(|h| h.range()).filter(|r| r.1 == real);
        let mut m = Mode::new(opts);
        m.live = real + ahead as u64;
        let went = match (&mut s.history, range) {
            (Some(h), Some(r)) => {
                m.range = Some((r.0, m.live));
                studio.seek(h, real).and_then(|_| {
                    if ahead > 0 {
                        studio.extend(ahead, model2::photo::Inputs::of(&s.machine.bus))
                    } else {
                        Ok(())
                    }
                })
            }
            _ => {
                // No history: two frames on from the one shown.
                m.live = s.shown().frames + 2;
                studio.fork(s.shown(), 2)
            }
        };
        s.studio = Some(studio);
        went?;
        m.frame = m.live;
        self.keys.clear();
        self.photo = Some(m);
        // Photo mode paints no frame: the picture fits the window plainly.
        self.refit();
        if let Some(g) = &mut self.gpu {
            // The game's temporal history and the like sit unused while
            // photos are drawn, at the window's size or a photo's.
            g.drawer.core().renderer.photo_release();
        }
        self.photo_capture();
        if let Err(e) = self.autofocus() {
            // The first photo draw builds the photo pipelines: a GPU that
            // cannot is a message, not the end of the player.
            eprintln!("photo         failed to open: {e}");
            self.leave_photo();
            return Err(format!("failed: {e}"));
        }
        Ok(())
    }

    /// Focus on what is in the middle of the picture, a little below the
    /// centre (where third-person games put the player): a small draw of
    /// the photo, its depth read at a few points there, the nearest kept.
    fn autofocus(&mut self) -> Result<(), String> {
        let Some(job) = self.photo_job(1, 1) else { return Ok(()) };
        let (Some(g), Some(m)) = (&mut self.gpu, &mut self.photo) else { return Ok(()) };
        let view = g.view;
        let (w, h) = (view.width as u32, view.height as u32);
        let core = g.drawer.core();
        let device = core.renderer.device().clone();
        let found = gpu::catch(&device, || {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("photo focus"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            draw(core, &job, &texture.create_view(&Default::default()), &view, (0, 0), wgpu::TextureFormat::Rgba8Unorm);
            let at = [(0.5, 0.55), (0.5, 0.65), (0.45, 0.6), (0.55, 0.6), (0.5, 0.5)];
            at.iter()
                .filter_map(|&(x, y)| core.renderer.photo_iz_at((w as f32 * x) as u32, (h as f32 * y) as u32))
                .filter(|iz| *iz > 0.0)
                .fold(0.0f32, f32::max)
        });
        match found {
            Ok(nearest) => {
                if nearest > 0.0 {
                    m.look.focus = 1.0 / nearest;
                }
                Ok(())
            }
            Err(e) => {
                g.drawer.core().renderer.photo_release();
                Err(fault_text(&e))
            }
        }
    }

    /// Close photo mode: the game goes on where it was.
    pub(crate) fn leave_photo(&mut self) {
        let Some(mut m) = self.photo.take() else { return };
        for line in reap(&mut m.saving, true) {
            println!("photo         {line}");
        }
        self.keys.clear();
        self.refit();
        if let Some(g) = &mut self.gpu {
            let core = g.drawer.core();
            core.forget_frame();
            core.photo_shots = None;
            // The photo pass's targets go; the game's are made again.
            core.renderer.photo_release();
        }
        if let Some(s) = &mut self.session {
            // What the renderer holds is the studio's: start afresh.
            s.drew_ahead = !s.drew_ahead;
        }
    }

    /// Run the studio to `target` (a frame of the scrub's range).
    fn photo_go(&mut self, target: u64) -> Result<(), String> {
        let (Some(m), Some(s)) = (&mut self.photo, &mut self.session) else { return Ok(()) };
        let (Some(h), Some(st)) = (&mut s.history, &mut s.studio) else { return Ok(()) };
        let real = s.machine.frames;
        st.seek(h, target.min(real))?;
        if target > real {
            st.extend((target - real) as u32, model2::photo::Inputs::of(&s.machine.bus))?;
        }
        m.frame = target;
        self.photo_capture();
        Ok(())
    }

    /// The studio's frame into the drawer's copy, and what photo mode
    /// learns from it.
    fn photo_capture(&mut self) {
        let (Some(g), Some(s), Some(m)) = (&mut self.gpu, &mut self.session, &mut self.photo) else { return };
        let Some(st) = &mut s.studio else { return };
        let core = g.drawer.core();
        core.forget_frame();
        core.photo_shots = None;
        core.frame.capture(&mut st.machine().bus, false);
        let first = m.scale == 1.0 && m.camera.is_identity();
        match core.frame.smooth() {
            Some(sf) => {
                m.free = true;
                m.scale = model2::photo::scene_scale(sf.plan.transforms());
            }
            None => m.free = false,
        }
        if first {
            m.look.focus = m.scale;
        }
    }

    /// The renderer's quality for photos: the game's settings with the
    /// photo's picture options, no temporal (supersampling instead), `msaa`.
    fn photo_quality(&self, m: &Mode, msaa: u32) -> gpu::Quality {
        let mut q = self.values.quality(self.temporal_supported);
        q.temporal = 0;
        q.render = gpu::RenderRes::Screen;
        // Photos are the game's picture, not the monitor's.
        q.filter = gpu::ScreenFilter::OFF;
        q.msaa = msaa;
        q.depth = m.opts.depth;
        q.bloom = if self.temporal_supported { m.opts.bloom } else { 0 };
        if let Some(sh) = m.opts.shading {
            q.shading = sh;
        }
        if q.shading == gpu::Shading::Pixel {
            q.shading_fine = true;
        }
        if q.tex_filter != model2::enhance::TexFilter::Off {
            q.tex_filter = model2::enhance::TexFilter::Aniso(16);
        }
        q
    }

    /// The draw job for the photo as set (`ss` times the size a side).
    pub(crate) fn photo_job(&self, ss: u32, msaa: u32) -> Option<Job> {
        let (m, s) = (self.photo.as_ref()?, self.session.as_ref()?);
        Some(Job {
            camera: m.camera,
            look: m.look(),
            opts: m.opts,
            quality: self.photo_quality(m, msaa),
            rules: (&s.game.shading, crate::hud_mask(s.game)),
            ss,
            near: if m.camera.is_identity() { 0.0 } else { m.near * m.scale },
        })
    }

    /// Take the photo: drawn at its size, read back, written to a PNG on
    /// another thread (waited for with `wait`). Says what it did.
    pub(crate) fn take_photo(&mut self, name: Option<&str>, wait: bool) -> Result<String, String> {
        let g = self.gpu.as_ref().ok_or("no window")?;
        let window = (g.view.width as u32, g.view.height as u32);
        let hud_mode = g.view.hud;
        let (m, s) = (self.photo.as_ref().ok_or("not in photo mode")?, self.session.as_ref().ok_or("no game")?);
        let (w, h) = size(m.opts.res, window);
        let cost = bytes_per_pixel(&m.opts);
        let set = s.game.id;
        let frame = m.frame;
        let (hw, hew) = (s.game.hud_windows, s.game.hud_element_windows);
        let g = self.gpu.as_mut().unwrap();
        let device_limits = g.drawer.core().renderer.device().limits();
        let max_side = device_limits.max_texture_dimension_2d;
        if let Some(why) = refusal(w, h, max_side, device_limits.max_buffer_size) {
            return Err(why);
        }
        let steps = ladder(w, h, max_side, cost);
        let view = model2::video::View::new(h as usize, w as f32 / h as f32, hud_mode)
            .with_hud_windows(hw, hew)
            .with_sky(s.machine.sky())
            .with_panels(crate::panels_for(s.game, &self.values));
        let (w, h) = (view.width as u32, view.height as u32);
        let t = Instant::now();
        // Drawn at the first step that fits in the GPU's memory.
        let mut short = Vec::new();
        let mut done = None;
        for &(k, msaa) in &steps {
            let job = self.photo_job(k, msaa).ok_or("no game")?;
            let core = self.gpu.as_mut().unwrap().drawer.core();
            let device = core.renderer.device().clone();
            let drawn = gpu::catch(&device, || {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("photo"),
                    size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let target = texture.create_view(&Default::default());
                draw(core, &job, &target, &view, (0, 0), wgpu::TextureFormat::Rgba8Unorm);
                texture
            });
            match drawn {
                Ok(texture) => {
                    // The photo's big textures are freed before the
                    // readback, which is caught like the draw.
                    let read = gpu::catch(&device, || {
                        core.renderer.photo_release();
                        core.renderer.try_read_texture(&texture, w, h)
                    });
                    match read {
                        Ok(Ok(rgba)) => {
                            done = Some((k, msaa, rgba));
                            break;
                        }
                        Ok(Err(e)) => {
                            core.renderer.photo_release();
                            return Err(format!("The photo could not be read back: {e}"));
                        }
                        // The photo's size is the same at any step: a smaller
                        // draw would not help the readback.
                        Err(e) => {
                            core.renderer.photo_release();
                            return Err(format!("The photo could not be read back: {}", fault_text(&e)));
                        }
                    }
                }
                Err(gpu::GpuFault::OutOfMemory) => short.push(describe_sampling(w, h, k, msaa)),
                Err(e) => {
                    core.renderer.photo_release();
                    return Err(format!("A draw failed: {}", fault_text(&e)));
                }
            }
            core.renderer.photo_release();
        }
        let core = self.gpu.as_mut().unwrap().drawer.core();
        // What the picture held is the photo's: the preview starts afresh
        // at its own size.
        core.renderer.photo_release();
        let Some((k, msaa, rgba)) = done else {
            return Err(format!("The GPU ran out of memory drawing {w}x{h} ({})", short.join(", ")));
        };
        let drawn = t.elapsed();
        // The window's preview is drawn at its own size again.
        core.photo_shots = None;
        let dir = dir(set, self.opts.photo_dir.as_deref());
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = file_name(&dir, set, frame, name);
        let fell = if short.is_empty() {
            String::new()
        } else {
            format!(", after the GPU ran out of memory at {}", short.join(" and "))
        };
        let what = format!(
            "{} ({w}x{h}, drawn at {} in {:.0} ms{fell}, frame {frame})",
            path.display(),
            describe_sampling(w, h, k, msaa),
            drawn.as_secs_f64() * 1000.0
        );
        let writer = std::thread::Builder::new()
            .name("photo writer".into())
            .spawn(move || {
                let t = Instant::now();
                let png = png::encode_rgba(w as usize, h as usize, &rgba);
                std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(format!("{what}; written in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0))
            })
            .map_err(|e| format!("photo writer: {e}"))?;
        let m = self.photo.as_mut().unwrap();
        m.saving.push(writer);
        if wait {
            let lines = reap(&mut m.saving, true);
            return lines.into_iter().next().ok_or_else(|| "no photo".into());
        }
        Ok(format!("Taking {w}x{h}..."))
    }

    /// One redraw's photo mode: held keys and the pad's sticks move the
    /// camera, the scrub runs the studio, a pick sets the focus, photos
    /// written are reported.
    pub(crate) fn photo_update(&mut self) {
        let now = Instant::now();
        let pad = self.gilrs.as_ref().and_then(|g| self.pad.map(|id| g.gamepad(id)));
        // A stick that points a gun does not fly the camera.
        let [left, right] = camera_sticks(self.pointing_right());
        let Some(m) = &mut self.photo else { return };
        m.steer(now, &self.keys, pad, [left, right]);
        let saved = reap(&mut m.saving, false);
        let wanted = m.wanted.take().filter(|t| *t != m.frame);
        for line in saved {
            println!("photo         {line}");
            match saved_notice(&line) {
                Some(text) => self.menu.notify(text),
                None => self.menu.warn(format!("Photo failed: {line}")),
            }
        }
        if let Some(target) = wanted {
            if let Err(e) = self.photo_go(target) {
                self.menu.warn(format!("Time scrub: {e}"));
            }
        }
        let Some(m) = self.photo.as_mut() else { return };
        if let (Some((x, y)), Some(g)) = (m.pick.take(), &mut self.gpu) {
            let (ox, oy) = (x - g.origin.0 as f64, y - g.origin.1 as f64);
            if ox >= 0.0 && oy >= 0.0 {
                let iz = g.drawer.core().renderer.photo_iz_at(ox as u32, oy as u32);
                match iz.filter(|z| *z > 0.0) {
                    Some(iz) => {
                        m.look.focus = 1.0 / iz;
                        m.dof = true;
                        self.menu.notify(format!("Focus at {:.2}", m.look.focus / m.scale.max(1e-6)));
                    }
                    None => self.menu.warn("Nothing to focus on there"),
                }
            }
        }
    }

    /// A key in photo mode: held ones move the camera (`photo_update`),
    /// presses do what they say.
    pub(crate) fn photo_key(&mut self, code: KeyCode, pressed: bool, repeat: bool) {
        if pressed {
            self.keys.insert(code);
        } else {
            self.keys.remove(&code);
        }
        if !pressed {
            return;
        }
        if let Some(a) = self.photo.as_mut().and_then(|m| m.key(code, repeat)) {
            self.photo_action(a);
        }
    }

    /// A gamepad button pressed in photo mode.
    pub(crate) fn photo_button(&mut self, b: gilrs::Button) {
        if let Some(a) = self.photo.as_mut().and_then(|m| m.button(b)) {
            self.photo_action(a);
        }
    }

    /// Mouse input in photo mode (not over the dock): drags move the
    /// camera, a double-click picks the focus, the wheel moves in and out.
    pub(crate) fn photo_mouse(&mut self, ev: &winit::event::WindowEvent) {
        let at = self.mouse;
        if let Some(m) = &mut self.photo {
            m.mouse(ev, at);
        }
    }

    /// Do what the dock, a key or a button asked.
    pub(crate) fn photo_action(&mut self, a: Action) {
        match a {
            Action::Leave => {
                let menu = self.photo.as_ref().is_some_and(|m| m.from_menu);
                self.leave_photo();
                if menu {
                    self.set_menu(true);
                    self.menu.pages.return_to(crate::pages::PHOTO);
                }
            }
            Action::Take => match self.take_photo(None, false) {
                Ok(t) => self.menu.notify(t),
                Err(e) => self.menu.error(format!("Photo failed: {e}")),
            },
            Action::Save => self.save_moment(),
        }
    }

    /// Quick save the frame photo mode shows. At live (or ahead of the
    /// game, run-ahead's frames, or with no history) that is the game's own
    /// quick save; scrubbed back, it is the studio's machine, run again from
    /// the history to that frame, so the save is the game as it was then.
    /// Its sound boards' state isn't kept for past frames, so the save has
    /// none and a load keeps the sound going as it is.
    fn save_moment(&mut self) {
        let (Some(m), Some(s)) = (&self.photo, &mut self.session) else { return };
        let real = s.machine.frames;
        let back = m.range.is_some() && m.frame < real;
        let Some(st) = s.studio.as_mut().filter(|_| back) else { return self.save_slot(0) };
        let data = model2::save_session_parts(st.machine(), None);
        let before = (m.live - m.frame) as f64 / model2::pacing::FPS;
        let path = s.slot_path(0);
        let result = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, data));
        println!(
            "save          {} frame {} ({before:.2} s before live): {} ({})",
            s.game.id,
            m.frame,
            path.display(),
            result.as_ref().map_or_else(|e| format!("failed: {e}"), |_| "ok".into())
        );
        match result {
            Ok(()) => {
                // No picture of a past frame to hand: the slot's old one goes.
                let _ = std::fs::remove_file(crate::saves::thumb_path(&path));
                self.menu.notify(format!("Saved: quick save, {before:.2} s before live"));
            }
            Err(e) => self.menu.error(format!("Save failed: {e}")),
        }
        self.slot_cache = None;
    }

    /// `--photo`'s next session, once the game has reached its frame
    /// (`run_script`, the runner both boards' players share).
    pub(crate) fn photo_script(&mut self) {
        let due = self.session.as_ref().filter(|s| !s.preview).map(|s| s.machine.frames);
        let Some(frames) = due else { return };
        if self.photo.is_some() {
            return;
        }
        if let Some(script) = next_script(&mut self.opts.photo, frames) {
            run_script(self, &script);
        }
    }
}

/// The Model 2 player's side of `--photo`'s runner.
impl ScriptHost for crate::Play {
    fn script_mode(&mut self) -> Option<&mut Mode> {
        self.photo.as_mut()
    }

    /// Photo mode on the frame shown; the studio's frame checked against
    /// the game's: the same machine state, when it is the game's own frame
    /// (no run-ahead; `make photo-check` reads this line).
    fn script_open(&mut self) -> Result<(), String> {
        self.enter_photo()?;
        if let (Some(s), Some(m)) = (&mut self.session, &self.photo) {
            let (real, real_hash) = (s.machine.frames, s.machine.bus.state_hash());
            if let Some(st) = s.studio.as_mut().filter(|_| m.frame == real && m.range.is_some()) {
                let h = st.machine().bus.state_hash();
                println!(
                    "photo         frame {real}: studio state hash {h:016x} {} the game's",
                    if h == real_hash { "is" } else { "DIFFERS from" }
                );
            }
        }
        Ok(())
    }

    fn script_go(&mut self, frame: u64) -> Result<(), String> {
        self.photo_go(frame)
    }

    fn script_save_moment(&mut self) {
        self.save_moment();
    }

    fn script_take(&mut self, name: Option<&str>) -> Result<String, String> {
        self.take_photo(name, true)
    }

    fn script_close(&mut self) {
        self.leave_photo();
    }
}

/// Which of the pad's sticks, left and right, fly the camera: all but the
/// one that points a gun (`gun`: whether that is the right one).
pub fn camera_sticks(gun: Option<bool>) -> [bool; 2] {
    [gun != Some(false), gun != Some(true)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stick_that_points_a_gun_does_not_fly_the_camera() {
        assert_eq!(camera_sticks(None), [true, true]);
        assert_eq!(camera_sticks(Some(false)), [false, true]);
        assert_eq!(camera_sticks(Some(true)), [true, false]);
    }

    #[test]
    fn a_photo_the_gpu_cannot_read_back_is_refused_with_a_reason() {
        // 8640 high at 16:9 is 15360 wide: 530 MB of readback, over the
        // portable 256 MiB and fine on a GPU that allows 1 GiB.
        assert!(refusal(15360, 8640, 16384, 256 << 20).is_some());
        assert_eq!(refusal(15360, 8640, 16384, 1 << 30), None);
        assert_eq!(refusal(10000, 6000, 16384, 256 << 20), None);
        // A wider window at 8640: over the buffer limit.
        let why = refusal(20000, 8640, 32768, 256 << 20).unwrap();
        assert!(why.contains("readback") && why.contains("MB"), "{why}");
        // Over the texture limit: its own message.
        let why = refusal(20000, 8640, 16384, 1 << 30).unwrap();
        assert!(why.contains("largest picture"), "{why}");
        // The same photo is fine where the buffer limit is raised.
        assert_eq!(refusal(20000, 8640, 32768, 1 << 30), None);
    }

    const MAX: u32 = 16384;

    /// Both boards' runner takes the sessions in frame order, however
    /// they were written, and only once their frame is reached.
    #[test]
    fn script_sessions_run_in_frame_order() {
        let mut q: std::collections::VecDeque<Script> =
            parse_scripts("900:name=c;300:name=a,stay=1;600:name=b").unwrap().into();
        assert_eq!(first_script_at(&q), Some(300));
        assert!(next_script(&mut q, 299).is_none());
        let at = |s: Option<Script>| s.map(|s| s.at);
        assert_eq!(at(next_script(&mut q, 1000)), Some(300));
        assert_eq!(first_script_at(&q), Some(600));
        assert_eq!(at(next_script(&mut q, u64::MAX)), Some(600));
        assert_eq!(at(next_script(&mut q, 900)), Some(900));
        assert!(next_script(&mut q, u64::MAX).is_none() && first_script_at(&q).is_none());
    }

    /// Model 3's motion blur: the shutter is the share of the images that
    /// are frames of their own, two at least.
    #[test]
    fn held_pictures_follow_the_shutter() {
        assert_eq!(held_pictures(1, 1.0), 1);
        assert_eq!(held_pictures(8, 0.5), 4);
        assert_eq!(held_pictures(8, 1.0), 8);
        assert_eq!(held_pictures(4, 0.05), 2);
        assert_eq!(held_pictures(32, 0.25), 8);
    }
    const PLAIN: f64 = 28.0;
    /// The HUD and motion blur both on.
    const FULL: f64 = 44.0;

    fn first(w: u32, h: u32, max_side: u32, cost: f64) -> (u32, u32) {
        ladder(w, h, max_side, cost)[0]
    }

    #[test]
    fn photos_supersample_or_multisample_never_both() {
        // 1080p, 1440p and 4K supersample (4x, 3x, 2x); 5K and up are not.
        assert_eq!(first(1920, 1080, MAX, PLAIN), (4, 1));
        assert_eq!(first(2560, 1440, MAX, PLAIN), (3, 1));
        assert_eq!(first(3840, 2160, MAX, PLAIN), (2, 1));
        // 4x multisampling where the budget has room for its targets.
        assert_eq!(first(5120, 2880, MAX, PLAIN), (1, 4));
        assert_eq!(first(7680, 4320, MAX, PLAIN), (1, 1));
        for cost in [PLAIN, FULL] {
            for (w, h) in [(640, 480), (1280, 720), (1920, 1080), (3840, 2160), (5120, 2880), (7680, 4320)] {
                for (k, msaa) in ladder(w, h, MAX, cost) {
                    assert!(k == 1 || msaa == 1, "{w}x{h}: {k}x with {msaa}x MSAA");
                }
            }
        }
    }

    #[test]
    fn a_4k_photo_fits_the_budget() {
        for cost in [PLAIN, FULL] {
            let (k, msaa) = first(3840, 2160, MAX, cost);
            let px = 3840.0 * 2160.0 * (k * k) as f64;
            assert!(px * (cost + if msaa > 1 { MSAA_BYTES } else { 0.0 }) <= GPU_BYTES, "{k}x {msaa}");
        }
        // The HUD and motion blur's extra targets cost the supersampling.
        assert_eq!(first(3840, 2160, MAX, FULL), (1, 4));
        assert_eq!(first(1920, 1080, MAX, FULL).0, 3);
    }

    #[test]
    fn supersampling_stays_within_the_gpus_largest_texture() {
        assert_eq!(first(1920, 1080, 4096, PLAIN), (2, 1));
        assert_eq!(first(1920, 1080, 1920, PLAIN), (1, 4));
    }

    #[test]
    fn the_ladder_steps_down_to_the_picture_alone() {
        assert_eq!(ladder(3840, 2160, MAX, PLAIN), [(2, 1), (1, 4), (1, 1)]);
        assert_eq!(ladder(1920, 1080, MAX, PLAIN), [(4, 1), (3, 1), (2, 1), (1, 4), (1, 1)]);
        assert_eq!(ladder(5120, 2880, MAX, PLAIN), [(1, 4), (1, 1)]);
        // Where multisampling is out of budget already, the picture alone.
        assert_eq!(ladder(15360, 8640, MAX, PLAIN), [(1, 1)]);
        for (w, h) in [(1280, 720), (3840, 2160), (7680, 4320), (15360, 8640)] {
            let l = ladder(w, h, MAX, FULL);
            assert_eq!(l.last(), Some(&(1, 1)));
            assert!(l.windows(2).all(|p| p[0].0 >= p[1].0), "{l:?} gets no cheaper");
        }
    }

    #[test]
    fn photo_mode_refuses_link_and_network_games() {
        assert_eq!(refused(false, false), None);
        assert!(refused(true, false).is_some_and(|w| w.contains("link play")));
        assert!(refused(false, true).is_some_and(|w| w.contains("network game")));
    }

    #[test]
    fn what_was_drawn_is_described() {
        assert_eq!(describe_sampling(3840, 2160, 2, 1), "7680x4320");
        assert_eq!(describe_sampling(3840, 2160, 1, 4), "3840x2160 with 4x MSAA");
    }
}
