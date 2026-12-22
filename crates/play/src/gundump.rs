//! `--gun-dump [SECS]`: a window that asks for a few shots with each light
//! gun and writes what every mouse-like device sends, by the window library's
//! own events, to `gun-dump.txt`, for issue #22 (docs/play.md, "Controller
//! check"). No game and no settings. Nothing plays with several guns yet:
//! this is to learn what real ones send.
//!
//! The file is posted in public: a device's path never reaches it, only what
//! [`Model::of`] takes from it, and keys are named in one step only.
//!
//! What winit 0.30 tells: on Windows and X11 each device has an id of its
//! own (on Windows with a path that names it), on Wayland and macOS all
//! pointers are one. On Windows a device that sends positions and not
//! movements has them delivered as "movements" with nothing to say so
//! ([`Pointer::kind`] judges by the values).

use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

/// The seconds `--gun-dump` runs for at most when it is given none.
pub const DEFAULT_SECS: u64 = 180;

/// What the player is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Nothing: what the guns send when left alone.
    Still,
    /// A shot at a target, in fractions of the window.
    Aim(f32, f32),
    /// A shot beside the screen.
    Off,
    /// Every other button.
    Buttons,
}

const ROUND: [Step; 7] = [
    Step::Aim(0.5, 0.5),
    Step::Aim(0.1, 0.1),
    Step::Aim(0.9, 0.1),
    Step::Aim(0.1, 0.9),
    Step::Aim(0.9, 0.9),
    Step::Off,
    Step::Buttons,
];
/// How long the guns are to be left alone.
const STILL: Duration = Duration::from_secs(3);
/// After a shot: what else it sends still belongs to its step.
const AFTER: Duration = Duration::from_millis(400);
/// A device's movements are printed at most this often (all are counted).
const EVERY: Duration = Duration::from_millis(100);

/// What may be told of a Windows device path: the kind of connection and the
/// model's numbers. The rest names one device on one computer (the part after
/// the second `#`), and with Bluetooth LE often holds its hardware address,
/// so this takes the known fields and leaves everything else.
#[derive(Clone, Debug, Default, PartialEq)]
struct Model {
    bus: &'static str,
    vid: Option<String>,
    pid: Option<String>,
    mi: Option<String>,
    col: Option<String>,
}

impl Model {
    fn of(path: &str) -> Model {
        let path = path.to_ascii_uppercase();
        let id = path.split('#').nth(1).unwrap_or_default();
        let hex = |v: &str, n: std::ops::RangeInclusive<usize>| {
            (n.contains(&v.len()) && v.bytes().all(|b| b.is_ascii_hexdigit())).then(|| v.to_string())
        };
        let mut m = Model::default();
        let mut parts = id.split(['&', '_']);
        while let Some(p) = parts.next() {
            match p {
                // (Bluetooth has who gave the number before it: 0002046D, 02046D.)
                "VID" => m.vid = parts.next().and_then(|v| hex(v, 4..=8)).map(|v| v[v.len() - 4..].to_string()),
                "PID" => m.pid = parts.next().and_then(|v| hex(v, 4..=4)),
                "MI" => m.mi = parts.next().and_then(|v| hex(v, 2..=2)),
                _ => m.col = m.col.or_else(|| p.strip_prefix("COL").and_then(|v| hex(v, 2..=2))),
            }
        }
        m.bus = match () {
            _ if id.starts_with("{00001812-") => "Bluetooth LE",
            _ if id.starts_with("{00001124-") => "Bluetooth",
            _ if id.starts_with("RDP_") || path.contains("TERMINPUT") => "remote desktop",
            _ if m.vid.is_some() => "USB",
            _ => "no USB ids",
        };
        m
    }

    fn text(&self) -> String {
        let named = [("VID", &self.vid), ("PID", &self.pid), ("MI", &self.mi), ("Col", &self.col)];
        let named = named.iter().filter_map(|(n, v)| v.as_ref().map(|v| format!(" {n} {v}")));
        format!("{}{}", self.bus, named.collect::<String>())
    }
}

/// How the system knows a device.
enum Known {
    /// A Windows device path: never written, only compared within the run.
    #[cfg_attr(not(windows), allow(dead_code))]
    Path(String),
    /// The window library's own number for it, or why there is no name.
    Plain(String),
}

/// One device, as its events add up.
#[derive(Default)]
struct Pointer {
    name: String,
    /// What is told of it.
    model: String,
    /// Its path, to compare with the others'.
    path: Option<String>,
    moves: u64,
    lo: [f64; 2],
    hi: [f64; 2],
    last: [f64; 2],
    /// The sum of its movements since the step began.
    sum: [f64; 2],
    buttons: BTreeSet<u32>,
    keys: BTreeSet<String>,
    /// Key presses outside the step that asks for them: counted, not named.
    typed: u64,
    /// The named keys that are down.
    held: BTreeSet<String>,
    axes: BTreeSet<u32>,
    wheel: u64,
    printed: Option<Instant>,
}

impl Pointer {
    /// What its movements look like: positions are never negative and get
    /// far larger than a hand's movement between two reports.
    fn kind(&self) -> &'static str {
        let (low, high) = (self.lo[0].min(self.lo[1]), self.hi[0].max(self.hi[1]));
        match () {
            _ if self.moves == 0 => "no movement",
            _ if low < 0.0 => "relative (it sends movements)",
            _ if self.moves >= 5 && high >= 2000.0 => "looks absolute (it sends positions)",
            _ => "unclear",
        }
    }
}

/// Everything recorded, and the lines to print.
struct Log {
    start: Instant,
    ids: HashMap<DeviceId, usize>,
    all: Vec<Pointer>,
    out: Vec<String>,
    /// The step that asks for buttons: keys are named.
    keys: bool,
}

impl Log {
    fn new(start: Instant) -> Log {
        Log { start, ids: HashMap::new(), all: Vec::new(), out: Vec::new(), keys: false }
    }

    fn say(&mut self, now: Instant, text: String) {
        self.out.push(format!("{:9.3}  {text}", now.saturating_duration_since(self.start).as_secs_f64()));
    }

    fn device(&mut self, id: DeviceId, known: impl Fn() -> Known, now: Instant) -> usize {
        if let Some(&i) = self.ids.get(&id) {
            return i;
        }
        let i = self.add(known(), now);
        self.ids.insert(id, i);
        i
    }

    fn add(&mut self, known: Known, now: Instant) -> usize {
        let name = format!("device {}", self.all.len() + 1);
        let (model, path) = match known {
            Known::Plain(s) => (s, None),
            Known::Path(p) => {
                let mut text = Model::of(&p).text();
                // Whether a path stays the same when a device is plugged in again.
                let twin = |o: &&Pointer| o.path.is_some() && o.model.split(';').next() == Some(&text);
                if let Some(o) = self.all.iter().find(|o| o.path.as_ref() == Some(&p)) {
                    text += &format!("; same path as {}", o.name);
                } else if let Some(o) = self.all.iter().find(twin) {
                    text += &format!("; same model as {}, another path", o.name);
                }
                (text, Some(p))
            }
        };
        self.say(now, format!("{name}: {model}"));
        self.all.push(Pointer { name, model, path, ..Pointer::default() });
        self.all.len() - 1
    }

    /// An event of device `id`. One that only came or went is not listed.
    fn of_device(&mut self, id: DeviceId, known: impl Fn() -> Known, ev: &DeviceEvent, now: Instant) {
        match ev {
            DeviceEvent::Added => {}
            // (Back again, it is looked up again: its path may be another.)
            DeviceEvent::Removed => {
                if let Some(i) = self.ids.remove(&id) {
                    self.event(i, ev, now);
                }
            }
            _ => {
                let i = self.device(id, known, now);
                self.event(i, ev, now);
            }
        }
    }

    fn step(&mut self, step: Step, text: &str, now: Instant) {
        self.keys = step == Step::Buttons;
        for p in &mut self.all {
            p.sum = [0.0; 2];
            // (A key still down is let go unseen: its next press counts.)
            p.held.clear();
        }
        self.say(now, format!("== {text}"));
    }

    fn event(&mut self, i: usize, ev: &DeviceEvent, now: Instant) {
        let p = &mut self.all[i];
        let line = match ev {
            DeviceEvent::MouseMotion { delta: (x, y) } => {
                let v = [*x, *y];
                let first = p.moves == 0;
                for (a, v) in v.into_iter().enumerate() {
                    p.lo[a] = if first { v } else { p.lo[a].min(v) };
                    p.hi[a] = if first { v } else { p.hi[a].max(v) };
                    p.sum[a] += v;
                }
                (p.last, p.moves) = (v, p.moves + 1);
                if p.printed.is_some_and(|t| now.saturating_duration_since(t) < EVERY) {
                    return;
                }
                p.printed = Some(now);
                format!("move {x} {y}")
            }
            DeviceEvent::Button { button, state } => {
                p.buttons.insert(*button);
                let how = if *state == ElementState::Pressed { "down" } else { "up" };
                let ([x, y], [sx, sy]) = (p.last, p.sum);
                format!("button {button} {how}, last move {x} {y}, all since the step began {sx} {sy}")
            }
            DeviceEvent::Key(k) if !self.keys => {
                p.typed += (k.state == ElementState::Pressed) as u64;
                return;
            }
            DeviceEvent::Key(k) => {
                let key = match k.physical_key {
                    PhysicalKey::Code(c) => format!("{c:?}"),
                    PhysicalKey::Unidentified(c) => format!("{c:?}"),
                };
                let down = k.state == ElementState::Pressed;
                // (A held key repeats; one let go that was typed before the step is not named.)
                let same = if down { !p.held.insert(key.clone()) } else { !p.held.remove(&key) };
                if same {
                    return;
                }
                p.keys.insert(key.clone());
                format!("key {key} {}", if down { "down" } else { "up" })
            }
            DeviceEvent::MouseWheel { delta } => {
                p.wheel += 1;
                format!("wheel {delta:?}")
            }
            // (X and Y come again as a movement.)
            DeviceEvent::Motion { axis, value } => {
                if !p.axes.insert(*axis) || *axis < 2 {
                    return;
                }
                format!("axis {axis} {value}")
            }
            DeviceEvent::Added => return,
            DeviceEvent::Removed => "went away".to_string(),
        };
        let name = self.all[i].name.clone();
        self.say(now, format!("{name}: {line}"));
    }

    fn summary(&self) -> Vec<String> {
        let mut v = vec!["Devices:".to_string()];
        for p in &self.all {
            v.push(format!("  {}: {}", p.name, p.model));
            if p.moves > 0 {
                let ([x0, y0], [x1, y1]) = (p.lo, p.hi);
                v.push(format!("    {} moves, x {x0} to {x1}, y {y0} to {y1}: {}", p.moves, p.kind()));
            }
            if !p.buttons.is_empty() {
                v.push(format!("    buttons {:?}", p.buttons));
            }
            if !p.keys.is_empty() {
                v.push(format!("    keys {}", p.keys.iter().cloned().collect::<Vec<_>>().join(" ")));
            }
            if p.typed > 0 {
                v.push(format!("    {} key presses in the other steps (only counted)", p.typed));
            }
            if p.wheel > 0 {
                v.push(format!("    {} wheel events", p.wheel));
            }
        }
        if self.all.is_empty() {
            v.push("  none sent anything".into());
        }
        v
    }
}

/// Where the run is among the steps.
struct Script {
    gun: usize,
    at: usize,
    step: Step,
    begun: Instant,
    /// A shot was fired: the next step comes at this time.
    next: Option<Instant>,
}

impl Script {
    fn new(now: Instant) -> Script {
        Script { gun: 1, at: 0, step: Step::Still, begun: now, next: None }
    }

    fn text(&self) -> String {
        let g = self.gun;
        match self.step {
            Step::Still => "Leave the guns alone for a moment".into(),
            Step::Aim(..) => format!("Gun {g}: aim at the mark and pull the trigger"),
            Step::Off => format!("Gun {g}: aim beside the screen and pull the trigger"),
            Step::Buttons => format!("Gun {g}: press every other button, then Enter on the keyboard"),
        }
    }

    /// A button of a pointing device, or (`enter`) the Enter key, went down.
    fn pressed(&mut self, enter: bool, now: Instant) {
        let done = match self.step {
            Step::Still => false,
            Step::Buttons => enter,
            _ => true,
        };
        if done && self.next.is_none() && now.saturating_duration_since(self.begun) >= AFTER {
            self.next = Some(now + AFTER);
        }
    }

    /// The time passing; true when a new step begins.
    fn tick(&mut self, now: Instant) -> bool {
        let over = match self.step {
            Step::Still => now.saturating_duration_since(self.begun) >= STILL,
            _ => self.next.is_some_and(|t| now >= t),
        };
        if over {
            if self.step == Step::Buttons {
                (self.gun, self.at) = (self.gun + 1, 0);
            }
            self.step = ROUND[self.at];
            (self.at, self.begun, self.next) = (self.at + 1, now, None);
        }
        over
    }
}

struct Screen {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    ctx: egui::Context,
    egui: egui_wgpu::Renderer,
}

/// The terminal and the file. The file has each line at once: a run that is
/// killed leaves what it had.
struct Out(Option<std::fs::File>);

impl Out {
    fn line(&mut self, text: &str) {
        println!("{text}");
        if let Some(Err(e)) = self.0.as_mut().map(|f| writeln!(f, "{text}")) {
            eprintln!("gun-dump: the file can't be written ({e})");
            self.0 = None;
        }
    }
}

struct App {
    out: Out,
    /// Why there is no window.
    failed: Option<String>,
    log: Log,
    script: Script,
    end: Instant,
    screen: Option<Screen>,
    /// The cursor, in fractions of the window.
    cursor: Option<[f64; 2]>,
    /// Where the first frame with a mark goes as a PNG, until it is saved.
    shot: Option<PathBuf>,
    /// The step now has been drawn; if not, why the last try failed.
    drawn: bool,
    missed: Option<String>,
}

/// The pixels of `texture`, which `enc` draws, as RGB.
fn pixels(s: &Screen, mut enc: wgpu::CommandEncoder, texture: &wgpu::Texture) -> Result<Vec<u8>, String> {
    let (w, h) = (s.config.width, s.config.height);
    let row = (w * 4).div_ceil(256) * 256;
    let buffer = s.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("gun dump shot"),
        size: row as u64 * h as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    s.queue.submit([enc.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = s.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
    let data = slice.get_mapped_range().map_err(|e| e.to_string())?;
    Ok(rgb(&data, w as usize, row as usize, s.config.format))
}

/// Rows of `row` bytes, 4 to a pixel, as packed RGB of width `w`.
fn rgb(data: &[u8], w: usize, row: usize, format: wgpu::TextureFormat) -> Vec<u8> {
    let bgr = matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let of = |p: &[u8]| if bgr { [p[2], p[1], p[0]] } else { [p[0], p[1], p[2]] };
    data.chunks(row).flat_map(|r| r[..w * 4].chunks(4).flat_map(of)).collect()
}

impl App {
    fn flush(&mut self) {
        self.log.out.drain(..).for_each(|l| self.out.line(&l));
    }

    fn draw(&mut self) {
        let (text, step) = (self.script.text(), self.script.step);
        let Some(s) = &mut self.screen else { return };
        if let Some(path) = self.shot.take_if(|_| matches!(step, Step::Aim(..))) {
            match s.save(&path, step, &text) {
                Ok(()) => println!("shot          saved"),
                Err(e) => println!("shot          not saved: {e}"),
            }
        }
        let frame = match s.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            // (Hidden, or the surface is out of date: `about_to_wait` asks again.)
            other => {
                let why = format!("{other:?}");
                let why = why.split(['(', ' ']).next().unwrap_or_default().to_string();
                s.surface.configure(&s.device, &s.config);
                if self.missed.as_ref() != Some(&why) {
                    self.log.say(Instant::now(), format!("window: no picture ({why}), trying again"));
                    self.missed = Some(why);
                }
                return;
            }
        };
        self.drawn = true;
        if self.missed.take().is_some() {
            self.log.say(Instant::now(), "window: has its picture".into());
        }
        let enc = s.paint(&frame.texture, step, &text);
        s.queue.submit([enc.finish()]);
        s.window.pre_present_notify();
        s.queue.present(frame);
    }
}

impl Screen {
    /// Draw a step on `to`, of the window's size and format; to be submitted.
    fn paint(&mut self, to: &wgpu::Texture, step: Step, text: &str) -> wgpu::CommandEncoder {
        let size = [self.config.width, self.config.height];
        let ppp = self.window.scale_factor() as f32;
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32) / ppp);
        let mut raw = egui::RawInput { screen_rect: Some(area), ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
        let mut out = self.ctx.run_ui(raw, |ui| {
            let p = ui.ctx().layer_painter(egui::LayerId::background());
            let (white, dim) = (egui::Color32::WHITE, egui::Color32::GRAY);
            let write = |y: f32, size: f32, text: &str, c| {
                let at = egui::pos2(area.center().x, area.height() * y);
                p.text(at, egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(size), c);
            };
            write(0.68, 28.0, text, white);
            write(0.75, 16.0, "Mouse movements and buttons are recorded, and keys in the 'every other button' step. Enter skips a step, Esc ends.", dim);
            if let Step::Aim(x, y) = step {
                let c = egui::pos2(area.width() * x, area.height() * y);
                let line = egui::Stroke::new(2.0, white);
                p.circle_stroke(c, 24.0, line);
                p.line_segment([c - egui::vec2(36.0, 0.0), c + egui::vec2(36.0, 0.0)], line);
                p.line_segment([c - egui::vec2(0.0, 36.0), c + egui::vec2(0.0, 36.0)], line);
            }
        });
        let jobs = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: out.pixels_per_point };
        for (id, all) in &out.textures_delta.set {
            all.iter().for_each(|d| self.egui.update_texture(&self.device, &self.queue, *id, d));
        }
        // (Nothing is freed: one font atlas for the whole run.)
        out.textures_delta.clear();
        let mut enc = self.device.create_command_encoder(&Default::default());
        let extra = self.egui.update_buffers(&self.device, &self.queue, &mut enc, &jobs, &screen);
        self.queue.submit(extra);
        let view = to.create_view(&Default::default());
        let ops = wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store };
        let to = wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops };
        let mut pass = enc
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gun dump"),
                color_attachments: &[Some(to)],
                ..Default::default()
            })
            .forget_lifetime();
        self.egui.render(&mut pass, &jobs, &screen);
        drop(pass);
        enc
    }

    /// Save a step as the window draws it to a PNG, whether or not the
    /// system shows the window.
    fn save(&mut self, path: &Path, step: Step, text: &str) -> Result<(), String> {
        let (w, h) = (self.config.width, self.config.height);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gun dump shot"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let enc = self.paint(&texture, step, text);
        let p = pixels(self, enc, &texture)?;
        std::fs::write(path, png::encode_rgb(w as usize, h as usize, &p)).map_err(|e| e.to_string())
    }
}

#[cfg(windows)]
fn known(id: DeviceId) -> Known {
    use winit::platform::windows::DeviceIdExtWindows;
    id.persistent_identifier().map_or_else(|| Known::Plain("Windows gives no name".into()), Known::Path)
}

#[cfg(not(windows))]
fn known(id: DeviceId) -> Known {
    Known::Plain(format!("{id:?}"))
}

impl ApplicationHandler<crate::Wake> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        let want = Window::default_attributes()
            .with_title("reModel: what the light guns send")
            .with_fullscreen(Some(Fullscreen::Borderless(None)));
        let window = match el.create_window(want) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.failed = Some(format!("no window could be opened ({e})"));
                return el.exit();
            }
        };
        let o = match crate::try_open_gpu(el, &window, false, false) {
            Ok(o) => o,
            Err(e) => {
                self.failed = Some(e.trim_end_matches([':', ' ']).to_string());
                return el.exit();
            }
        };
        let size = window.inner_size();
        let Some(config) = o.surface.get_default_config(&o.adapter, size.width.max(1), size.height.max(1)) else {
            self.failed = Some("the graphics card can't draw to the window".into());
            return el.exit();
        };
        o.surface.configure(&o.device, &config);
        let egui = egui_wgpu::Renderer::new(&o.device, config.format, Default::default());
        let ctx = egui::Context::default();
        self.out.line(&format!("window {} x {}, scale {}", size.width, size.height, window.scale_factor()));
        window.request_redraw();
        self.screen = Some(Screen { window, surface: o.surface, device: o.device, queue: o.queue, config, ctx, egui });
        let now = Instant::now();
        (self.script, self.log.start) = (Script::new(now), now);
        let text = self.script.text();
        self.log.step(self.script.step, &text, now);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        let now = Instant::now();
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(size) => {
                if let Some(s) = &mut self.screen {
                    (s.config.width, s.config.height) = (size.width.max(1), size.height.max(1));
                    s.surface.configure(&s.device, &s.config);
                    s.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let size = self.screen.as_ref().map(|s| s.window.inner_size()).unwrap_or_default();
                self.cursor = Some([position.x / size.width.max(1) as f64, position.y / size.height.max(1) as f64]);
            }
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => {
                let at = self.cursor.map_or("outside".into(), |[x, y]| format!("at {x:.4} {y:.4} of the window"));
                self.log.say(now, format!("cursor: {button:?} pressed {at}"));
                self.script.pressed(false, now);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => {
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) => el.exit(),
                    PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => self.script.pressed(true, now),
                    k if self.log.keys => self.log.say(now, format!("window: key {k:?}")),
                    _ => {}
                }
            }
            WindowEvent::Focused(on) => {
                self.log.say(now, format!("window: {} the focus", if on { "has" } else { "lost" }));
            }
            _ => {}
        }
        self.flush();
    }

    fn device_event(&mut self, _: &ActiveEventLoop, id: DeviceId, ev: DeviceEvent) {
        let now = Instant::now();
        self.log.of_device(id, || known(id), &ev, now);
        if matches!(ev, DeviceEvent::Button { state: ElementState::Pressed, .. }) {
            self.script.pressed(false, now);
        }
        self.flush();
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.end || crate::STOP_ASKED.load(std::sync::atomic::Ordering::SeqCst) {
            return el.exit();
        }
        if self.script.tick(now) {
            let (text, step) = (self.script.text(), self.script.step);
            let at = if let Step::Aim(x, y) = step { format!(" ({x}, {y} of the window)") } else { String::new() };
            self.log.step(step, &format!("{text}{at}"), now);
            self.flush();
            self.drawn = false;
        }
        if let Some(s) = self.screen.as_ref().filter(|_| !self.drawn) {
            s.window.request_redraw();
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.end.min(now + Duration::from_millis(50))));
    }
}

/// Whether this system tells one pointer from another, and what to do if not.
fn system_note() -> &'static str {
    if cfg!(windows) {
        "each device has its own name here"
    } else if cfg!(target_os = "macos") {
        "macOS gives all pointers as one: two guns can't be told apart by this"
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        "Wayland gives all pointers as one: two guns can't be told apart by this (an X11 session can)"
    } else {
        "each device has its own number here"
    }
}

/// What follows `--gun-dump`: the seconds, and `--shot FILE`.
pub fn args(rest: &[String]) -> Result<(u64, Option<PathBuf>), &'static str> {
    let secs = |v: &str| crate::joydump::parse_secs(v).map_err(|_| "--gun-dump takes a number of seconds, 1 to 3600");
    match rest {
        [] => Ok((DEFAULT_SECS, None)),
        [s] if s != "--shot" => Ok((secs(s)?, None)),
        [o, f] if o == "--shot" => Ok((DEFAULT_SECS, Some(f.into()))),
        [s, o, f] if o == "--shot" => Ok((secs(s)?, Some(f.into()))),
        _ => Err("--gun-dump takes a number of seconds and --shot FILE, nothing else"),
    }
}

/// Where the file is, as it can be shown to others: from `%APPDATA%` (which
/// the Explorer's address bar takes) or with `~` for the home folder.
fn shown(file: &Path, appdata: Option<&str>, redact: &crate::report::Redactor) -> String {
    let file = file.to_string_lossy();
    let rest = appdata.filter(|a| !a.is_empty()).and_then(|a| file.strip_prefix(a));
    match rest.filter(|r| r.starts_with(['/', '\\'])) {
        Some(r) => format!("%APPDATA%{}", redact.apply(r)),
        None => redact.apply(&file),
    }
}

/// Run the dump; the process exit code.
pub fn run(secs: u64, shot: Option<PathBuf>) -> i32 {
    let el = match EventLoop::<crate::Wake>::with_user_event().build() {
        Ok(el) => el,
        Err(e) => {
            eprintln!("gun-dump: no window could be opened ({e})");
            return 1;
        }
    };
    // Ctrl-C in the terminal ends it as Esc does, with the summary.
    crate::on_stop_signal(el.create_proxy());
    let dir = crate::settings::data_dir();
    let path = dir.join("gun-dump.txt");
    let appdata = std::env::var("APPDATA").ok().filter(|_| cfg!(windows));
    let place = shown(&path, appdata.as_deref(), &crate::report::Redactor::current());
    let file = std::fs::create_dir_all(&dir).and_then(|_| std::fs::File::create(&path));
    if let Err(e) = &file {
        eprintln!("gun-dump: {place} can't be written ({e}): copy the text from here instead");
    }
    let mut out = Out(file.ok());
    out.line(&format!("reModel {} gun-dump, for {secs} s at most", remodel_version::VERSION));
    out.line(&format!("os = {} ({})", std::env::consts::OS, system_note()));
    out.line("Keys are named in the 'every other button' step only. Read this before you post it.");
    let now = Instant::now();
    let end = now + Duration::from_secs(secs);
    let mut app = App {
        out,
        failed: None,
        log: Log::new(now),
        script: Script::new(now),
        end,
        screen: None,
        cursor: None,
        shot,
        drawn: false,
        missed: None,
    };
    if let Err(e) = el.run_app(&mut app) {
        eprintln!("gun-dump: {e}");
        return 1;
    }
    app.flush();
    if let Some(e) = app.failed {
        eprintln!("gun-dump: {e}");
        return 1;
    }
    if app.shot.is_some() {
        println!("shot          not saved: no mark was drawn");
    }
    app.out.line("");
    app.log.summary().iter().for_each(|l| app.out.line(l));
    if app.out.0.is_some() {
        println!("\nWritten to {place}\nRead it before you post it.");
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_arguments_and_the_saved_pictures_pixels() {
        let args = |s: &str| args(&s.split_whitespace().map(String::from).collect::<Vec<_>>());
        assert_eq!(args(""), Ok((DEFAULT_SECS, None)));
        assert_eq!(args("9"), Ok((9, None)));
        assert_eq!(args("9 --shot a.png"), Ok((9, Some("a.png".into()))));
        assert_eq!(args("--shot a.png"), Ok((DEFAULT_SECS, Some("a.png".into()))));
        for bad in ["x", "0", "--shot", "9 --shot", "9 a.png", "9 --shot a b"] {
            assert!(args(bad).is_err(), "{bad}");
        }
        let two_rows = [1, 2, 3, 9, 0, 0, 4, 5, 6, 9, 0, 0];
        assert_eq!(rgb(&two_rows, 1, 6, wgpu::TextureFormat::Bgra8UnormSrgb), [3, 2, 1, 6, 5, 4]);
        assert_eq!(rgb(&two_rows, 1, 6, wgpu::TextureFormat::Rgba8Unorm), [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn the_steps_go_round_once_for_each_gun() {
        let mut now = Instant::now();
        let mut s = Script::new(now);
        let mut wait = |s: &mut Script, ms: u64| {
            now += Duration::from_millis(ms);
            (s.tick(now), now)
        };
        let (_, t) = wait(&mut s, 1_000);
        s.pressed(false, t);
        assert!(!wait(&mut s, 500).0, "a press does not end the wait");
        assert!(wait(&mut s, 1_500).0);
        for gun in 1..=2 {
            for (i, step) in ROUND.into_iter().enumerate() {
                assert_eq!((s.gun, s.step), (gun, step));
                // The last shot, still held or bouncing.
                let (_, t) = wait(&mut s, 100);
                s.pressed(true, t);
                assert!(!wait(&mut s, 900).0, "too soon to be this one's");
                let (_, t) = wait(&mut s, 0);
                s.pressed(false, t);
                if step == Step::Buttons {
                    assert!(!wait(&mut s, 900).0, "its other buttons don't end it");
                    let (_, t) = wait(&mut s, 0);
                    s.pressed(true, t);
                }
                assert!(!wait(&mut s, 300).0, "what the shot still sends is its own");
                assert!(wait(&mut s, 100).0, "{i}");
            }
        }
    }

    #[test]
    fn movements_and_positions_are_told_apart_and_all_are_counted() {
        let now = Instant::now();
        let mut log = Log::new(now);
        for path in ["gun", "mouse", "desk"] {
            log.add(Known::Plain(path.into()), now);
        }
        let mv = |x, y| DeviceEvent::MouseMotion { delta: (x, y) };
        for i in 0..50 {
            let t = now + Duration::from_millis(i * 4);
            log.event(0, &mv(1000.0 * i as f64, 32768.0), t);
            log.event(1, &mv(if i % 2 == 0 { -3.0 } else { 4.0 }, 0.0), t);
        }
        log.event(2, &mv(1.0, 1.0), now);
        assert_eq!(log.all.iter().map(|p| p.moves).collect::<Vec<_>>(), [50, 50, 1]);
        assert!(log.all[0].kind().starts_with("looks absolute") && log.all[1].kind().starts_with("relative"));
        assert_eq!(log.all[2].kind(), "unclear");
        let moves = |l: &Log, n: &str| l.out.iter().filter(|x| x.contains(&format!("{n}: move"))).count();
        assert_eq!((moves(&log, "device 1"), moves(&log, "device 2")), (2, 2), "one in 100 ms");
        // A shot says where the gun was, and how far a mouse went.
        log.step(Step::Off, "next", now);
        log.event(1, &mv(7.0, -2.0), now);
        log.event(1, &DeviceEvent::Button { button: 0, state: ElementState::Pressed }, now);
        assert!(log.out.last().unwrap().ends_with("button 0 down, last move 7 -2, all since the step began 7 -2"));
        assert!(log.summary().iter().any(|l| l.contains("x 0 to 49000, y 32768 to 32768: looks absolute")));
    }

    /// Made-up paths in the shapes Windows gives, with what must never be told.
    #[test]
    fn a_device_path_tells_the_model_and_nothing_else() {
        let end = "#{378de44c-56ef-11d1-bc8c-00a0c91405dd}";
        let le = r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}_Dev_VID&021209_PID&b342_REV&0008_c0ffee123456";
        let cases = [
            (
                r"\\?\HID#VID_1209&PID_8042&MI_02&Col01#8&1a2b3c4d&0&0000".to_string(),
                "USB VID 1209 PID 8042 MI 02 Col 01",
            ),
            (r"\\?\HID#VID_1209&PID_8042#7&5e6f7a8b&0&0000".into(), "USB VID 1209 PID 8042"),
            (
                r"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&00021209_PID&b023&Col01#9&2b3c4d5e&0&0000".into(),
                "Bluetooth VID 1209 PID B023 Col 01",
            ),
            (format!("{le}&Col02#a&3c4d5e6f&0&0001"), "Bluetooth LE VID 1209 PID B342 Col 02"),
            (format!("{le}#a&3c4d5e6f&0&0001"), "Bluetooth LE VID 1209 PID B342"),
            (r"\\?\Root#RDP_MOU#0000".into(), "remote desktop"),
            (r"\\?\TERMINPUT_BUS#UMB#2&11223344&0&Session3Mouse0".into(), "remote desktop"),
            (r"\\?\ACPI#PNP0F13#4&55667788&0".into(), "no USB ids"),
            // Not what is expected where a number belongs: left out.
            (r"\\?\HID#VID_c0ffee123456&PID_alice&MI_c0ffee&Colalice#1".into(), "no USB ids"),
            ("alice".into(), "no USB ids"),
        ];
        for (path, want) in cases {
            assert_eq!(Model::of(&format!("{path}{end}")).text(), want, "{path}");
        }
    }

    #[test]
    fn paths_are_compared_and_never_written() {
        let now = Instant::now();
        let mut log = Log::new(now);
        let gun = |n: &str| Known::Path(format!(r"\\?\HID#VID_1209&PID_8042&MI_02#8&{n}&0&0000#{{378de44c}}"));
        for p in [gun("1a2b3c4d"), gun("5e6f7a8b"), gun("1a2b3c4d")] {
            log.add(p, now);
        }
        let text = [log.out.clone(), log.summary()].concat().join("\n");
        assert!(text.contains("device 2: USB VID 1209 PID 8042 MI 02; same model as device 1, another path"), "{text}");
        assert!(text.contains("device 3: USB VID 1209 PID 8042 MI 02; same path as device 1"), "{text}");
        for secret in ["1A2B3C4D", "5E6F7A8B", "378DE44C", "HID#"] {
            assert!(!text.to_ascii_uppercase().contains(secret), "{secret}: {text}");
        }
    }

    /// A device that only came and went is not in the file.
    #[test]
    fn only_devices_that_sent_something_are_listed() {
        let (now, id) = (Instant::now(), DeviceId::dummy());
        let mut log = Log::new(now);
        let known = || Known::Plain("mouse".into());
        for ev in [DeviceEvent::Added, DeviceEvent::Removed] {
            log.of_device(id, known, &ev, now);
        }
        assert!(log.all.is_empty() && log.out.is_empty());
        log.of_device(id, known, &DeviceEvent::MouseMotion { delta: (1.0, 0.0) }, now);
        log.of_device(id, known, &DeviceEvent::Removed, now);
        assert!(log.out.last().unwrap().ends_with("device 1: went away"));
        // Plugged in again it is looked up again.
        log.of_device(id, known, &DeviceEvent::MouseMotion { delta: (1.0, 0.0) }, now);
        assert_eq!(log.all.len(), 2);
    }

    #[test]
    fn keys_are_named_in_the_step_that_asks_for_them_only() {
        let now = Instant::now();
        let mut log = Log::new(now);
        log.add(Known::Plain("keyboard".into()), now);
        let key = |c, state| DeviceEvent::Key(winit::event::RawKeyEvent { physical_key: PhysicalKey::Code(c), state });
        let (down, up) = (ElementState::Pressed, ElementState::Released);
        log.step(Step::Aim(0.5, 0.5), "aim", now);
        log.event(0, &key(KeyCode::KeyQ, down), now);
        log.step(Step::Buttons, "buttons", now);
        // Let go only now: still not named.
        log.event(0, &key(KeyCode::KeyQ, up), now);
        for s in [down, down, up] {
            log.event(0, &key(KeyCode::Digit5, s), now);
        }
        log.step(Step::Still, "still", now);
        log.event(0, &key(KeyCode::KeyW, down), now);
        let text = [log.out.clone(), log.summary()].concat().join("\n");
        assert!(!text.contains("KeyQ") && !text.contains("KeyW"), "{text}");
        assert_eq!((text.matches("key Digit5 down").count(), text.matches("key Digit5 up").count()), (1, 1), "{text}");
        assert!(text.contains("keys Digit5") && text.contains("2 key presses in the other steps"), "{text}");
        // Held past the end of its step, it is seen again in the next round.
        for round in 1..=2 {
            log.step(Step::Buttons, "buttons", now);
            log.event(0, &key(KeyCode::KeyG, down), now);
            log.step(Step::Still, "still", now);
            log.event(0, &key(KeyCode::KeyG, up), now);
            assert_eq!(log.out.iter().filter(|l| l.contains("key KeyG down")).count(), round);
        }
    }

    #[test]
    fn the_file_is_named_without_the_user() {
        let r = crate::report::Redactor::new(r"C:\Users\Alice", "Alice");
        let roaming = r"C:\Users\Alice\AppData\Roaming";
        let at = |p: &str, a: Option<&str>| shown(Path::new(p), a, &r);
        let file = r"C:\Users\Alice\AppData\Roaming\remodel\gun-dump.txt";
        assert_eq!(at(file, Some(roaming)), r"%APPDATA%\remodel\gun-dump.txt");
        assert_eq!(at(file, None), r"~\AppData\Roaming\remodel\gun-dump.txt");
        assert_eq!(at(r"D:\Games\Alice\data\gun-dump.txt", Some(roaming)), r"D:\Games\~\data\gun-dump.txt");
    }
}
