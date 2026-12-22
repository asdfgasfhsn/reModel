//! `--gun-dump [SECS]`: a window that asks for a few shots with each light
//! gun and prints what every pointing device sends, by the window library's
//! own events, for a bug report (docs/play.md, "Controller check"). No game
//! and no settings. Nothing plays with several guns yet: this is to learn
//! what real ones send.
//!
//! What winit 0.30 tells: on Windows and X11 each device has an id of its
//! own (on Windows with a path that names it), on Wayland and macOS all
//! pointers are one. On Windows a device that sends positions and not
//! movements has them delivered as "movements" with nothing to say so
//! ([`Pointer::kind`] judges by the values).

use std::collections::{BTreeSet, HashMap};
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

/// One device, as its events add up.
#[derive(Debug, Default)]
struct Pointer {
    name: String,
    path: Option<String>,
    moves: u64,
    lo: [f64; 2],
    hi: [f64; 2],
    last: [f64; 2],
    /// The sum of its movements since the step began.
    sum: [f64; 2],
    buttons: BTreeSet<u32>,
    keys: BTreeSet<String>,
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
}

impl Log {
    fn new(start: Instant) -> Log {
        Log { start, ids: HashMap::new(), all: Vec::new(), out: Vec::new() }
    }

    fn say(&mut self, now: Instant, text: String) {
        self.out.push(format!("{:9.3}  {text}", now.saturating_duration_since(self.start).as_secs_f64()));
    }

    fn device(&mut self, id: DeviceId, path: impl Fn() -> Option<String>, now: Instant) -> usize {
        if let Some(&i) = self.ids.get(&id) {
            return i;
        }
        let i = self.add(path(), now);
        self.ids.insert(id, i);
        i
    }

    fn add(&mut self, path: Option<String>, now: Instant) -> usize {
        let name = format!("device {}", self.all.len() + 1);
        self.say(now, format!("{name}: {}", path.as_deref().unwrap_or("(this system gives no name)")));
        self.all.push(Pointer { name, path, ..Pointer::default() });
        self.all.len() - 1
    }

    fn step(&mut self, text: &str, now: Instant) {
        self.all.iter_mut().for_each(|p| p.sum = [0.0; 2]);
        self.say(now, format!("== {text}"));
    }

    fn event(&mut self, i: usize, ev: &DeviceEvent, now: Instant) {
        let p = &mut self.all[i];
        let line = match ev {
            DeviceEvent::MouseMotion { delta: (x, y) } => {
                let v = [*x, *y];
                for a in 0..2 {
                    let first = p.moves == 0;
                    p.lo[a] = if first { v[a] } else { p.lo[a].min(v[a]) };
                    p.hi[a] = if first { v[a] } else { p.hi[a].max(v[a]) };
                    p.sum[a] += v[a];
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
            DeviceEvent::Key(k) => {
                let key = match k.physical_key {
                    PhysicalKey::Code(c) => format!("{c:?}"),
                    PhysicalKey::Unidentified(c) => format!("{c:?}"),
                };
                let new = p.keys.insert(key.clone());
                // (A held key repeats.)
                if !new && k.state == ElementState::Pressed {
                    return;
                }
                format!("key {key} {}", if k.state == ElementState::Pressed { "down" } else { "up" })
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
            v.push(format!("  {}: {}", p.name, p.path.as_deref().unwrap_or("no name")));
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

struct App {
    log: Log,
    script: Script,
    end: Instant,
    screen: Option<Screen>,
    /// The cursor, in fractions of the window.
    cursor: Option<[f64; 2]>,
}

impl App {
    fn flush(&mut self) {
        self.log.out.drain(..).for_each(|l| println!("{l}"));
    }

    fn draw(&mut self) {
        let text = self.script.text();
        let Some(s) = &mut self.screen else { return };
        let frame = match s.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => return s.surface.configure(&s.device, &s.config),
        };
        let size = [s.config.width, s.config.height];
        let ppp = s.window.scale_factor() as f32;
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32) / ppp);
        let mut raw = egui::RawInput { screen_rect: Some(area), ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
        let step = self.script.step;
        let out = s.ctx.run_ui(raw, |ui| {
            let p = ui.ctx().layer_painter(egui::LayerId::background());
            let (white, dim) = (egui::Color32::WHITE, egui::Color32::GRAY);
            let write = |y: f32, size: f32, text: &str, c| {
                let at = egui::pos2(area.center().x, area.height() * y);
                p.text(at, egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(size), c);
            };
            write(0.68, 28.0, &text, white);
            write(0.75, 16.0, "Everything these devices send is recorded, keys typed here too. Esc ends it.", dim);
            if let Step::Aim(x, y) = step {
                let c = egui::pos2(area.width() * x, area.height() * y);
                let line = egui::Stroke::new(2.0, white);
                p.circle_stroke(c, 24.0, line);
                p.line_segment([c - egui::vec2(36.0, 0.0), c + egui::vec2(36.0, 0.0)], line);
                p.line_segment([c - egui::vec2(0.0, 36.0), c + egui::vec2(0.0, 36.0)], line);
            }
        });
        let jobs = s.ctx.tessellate(out.shapes, out.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: out.pixels_per_point };
        for (id, all) in &out.textures_delta.set {
            all.iter().for_each(|d| s.egui.update_texture(&s.device, &s.queue, *id, d));
        }
        let mut enc = s.device.create_command_encoder(&Default::default());
        let extra = s.egui.update_buffers(&s.device, &s.queue, &mut enc, &jobs, &screen);
        let view = frame.texture.create_view(&Default::default());
        {
            let ops = wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store };
            let to = wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops };
            let mut pass = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("gun dump"),
                    color_attachments: &[Some(to)],
                    ..Default::default()
                })
                .forget_lifetime();
            s.egui.render(&mut pass, &jobs, &screen);
        }
        s.queue.submit(extra.into_iter().chain([enc.finish()]));
        s.window.pre_present_notify();
        s.queue.present(frame);
    }
}

#[cfg(windows)]
fn path_of(id: DeviceId) -> Option<String> {
    use winit::platform::windows::DeviceIdExtWindows;
    id.persistent_identifier()
}

#[cfg(not(windows))]
fn path_of(id: DeviceId) -> Option<String> {
    Some(format!("{id:?}"))
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        let want = Window::default_attributes()
            .with_title("reModel: what the light guns send")
            .with_fullscreen(Some(Fullscreen::Borderless(None)));
        let window = Arc::new(el.create_window(want).expect("a window"));
        let o = crate::open_gpu(el, &window, false, false);
        let size = window.inner_size();
        let config =
            o.surface.get_default_config(&o.adapter, size.width.max(1), size.height.max(1)).expect("it can present");
        o.surface.configure(&o.device, &config);
        let egui = egui_wgpu::Renderer::new(&o.device, config.format, Default::default());
        let ctx = egui::Context::default();
        println!("window        {} x {}, scale {}", size.width, size.height, window.scale_factor());
        window.request_redraw();
        self.screen = Some(Screen { window, surface: o.surface, device: o.device, queue: o.queue, config, ctx, egui });
        let now = Instant::now();
        (self.script, self.log.start) = (Script::new(now), now);
        let text = self.script.text();
        self.log.step(&text, now);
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
                    k => self.log.say(now, format!("window: key {k:?}")),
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
        let i = self.log.device(id, || path_of(id), now);
        self.log.event(i, &ev, now);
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
            self.log.step(&format!("{text}{at}"), now);
            self.flush();
            if let Some(s) = &self.screen {
                s.window.request_redraw();
            }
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

/// Run the dump; the process exit code.
pub fn run(secs: u64) -> i32 {
    println!("gun-dump: every pointing device's events for {secs} s at most; Esc ends it sooner");
    println!("Keys typed while its window is in front are recorded too: some guns send them.");
    println!("os = {} ({})", romset::bindings::joy::this_os(), system_note());
    let el = match EventLoop::new() {
        Ok(el) => el,
        Err(e) => {
            eprintln!("gun-dump: no window: {e}");
            return 1;
        }
    };
    let now = Instant::now();
    let end = now + Duration::from_secs(secs);
    let mut app = App { log: Log::new(now), script: Script::new(now), end, screen: None, cursor: None };
    if let Err(e) = el.run_app(&mut app) {
        eprintln!("gun-dump: {e}");
        return 1;
    }
    app.flush();
    println!();
    app.log.summary().iter().for_each(|l| println!("{l}"));
    0
}

#[cfg(test)]
mod tests {
    use super::*;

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
            log.add(Some(path.into()), now);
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
        log.step("next", now);
        log.event(1, &mv(7.0, -2.0), now);
        log.event(1, &DeviceEvent::Button { button: 0, state: ElementState::Pressed }, now);
        assert!(log.out.last().unwrap().ends_with("button 0 down, last move 7 -2, all since the step began 7 -2"));
        assert!(log.summary().iter().any(|l| l.contains("x 0 to 49000, y 32768 to 32768: looks absolute")));
    }
}
