//! A graphics driver that crashes the process while the player starts (an
//! access violation in a Vulkan driver, issue #26) can't be caught in
//! process. So the player leaves a marker, `gpu-start.txt` in the data
//! folder (RecompLauncher's too), before the graphics steps and marks it
//! done after the first picture is presented. A marker still saying
//! "starting" at the next launch means the last start died in a graphics
//! step: if the API was chosen automatically, the next one in the list is
//! tried, and the one that gets a picture on screen is kept as the saved
//! `gpu_backend` setting. An API chosen by `--gpu-backend`, `WGPU_BACKEND`
//! or by hand in the settings is never changed.
//!
//! A probe that times out is slow, not crashed: it is logged and the API
//! stays a candidate (and nothing is recorded as known-good that run).
//! The candidates are never an empty list.
//!
//! A start also copes with the driver within one run. When no API is known
//! to work on this machine (a first start, the last start died in a
//! graphics step, the machine's graphics hardware changed), each candidate
//! is probed in a child process (`--gpu-probe API`: instance, adapter,
//! device, nothing on screen), so a crash only kills the probe; the first
//! that passes is used and kept in the marker as known-good, and later
//! starts skip the probe. A failure that is an error and not a crash (no
//! adapter, a device or surface that is refused) moves on to the next API in
//! the same process. Every attempt is logged and kept for the report's
//! system.txt.

use std::sync::Mutex;

/// A graphics API (what `--gpu-backend` takes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Dx12,
    Vulkan,
    Gl,
    Metal,
}

impl Backend {
    /// What `--gpu-backend`, `WGPU_BACKEND` and the setting call it.
    pub fn name(self) -> &'static str {
        match self {
            Backend::Dx12 => "dx12",
            Backend::Vulkan => "vulkan",
            Backend::Gl => "gl",
            Backend::Metal => "metal",
        }
    }

    pub fn shown(self) -> &'static str {
        match self {
            Backend::Dx12 => "DirectX 12",
            Backend::Vulkan => "Vulkan",
            Backend::Gl => "OpenGL",
            Backend::Metal => "Metal",
        }
    }

    pub fn parse(s: &str) -> Option<Backend> {
        match s.trim().to_ascii_lowercase().as_str() {
            "dx12" | "d3d12" => Some(Backend::Dx12),
            "vulkan" | "vk" => Some(Backend::Vulkan),
            "gl" | "opengl" => Some(Backend::Gl),
            "metal" => Some(Backend::Metal),
            _ => None,
        }
    }

    fn to_wgpu(self) -> wgpu::Backends {
        match self {
            Backend::Dx12 => wgpu::Backends::DX12,
            Backend::Vulkan => wgpu::Backends::VULKAN,
            Backend::Gl => wgpu::Backends::GL,
            Backend::Metal => wgpu::Backends::METAL,
        }
    }

    pub fn from_wgpu(b: wgpu::Backend) -> Option<Backend> {
        match b {
            wgpu::Backend::Dx12 => Some(Backend::Dx12),
            wgpu::Backend::Vulkan => Some(Backend::Vulkan),
            wgpu::Backend::Gl => Some(Backend::Gl),
            wgpu::Backend::Metal => Some(Backend::Metal),
            _ => None,
        }
    }
}

/// The APIs to try in turn on this system.
pub fn order() -> &'static [Backend] {
    if cfg!(windows) {
        &[Backend::Dx12, Backend::Vulkan, Backend::Gl]
    } else if cfg!(target_os = "macos") {
        &[Backend::Metal]
    } else {
        &[Backend::Vulkan, Backend::Gl]
    }
}

/// Why this run uses the API it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// Nothing said: wgpu picks.
    Auto,
    /// The `gpu_backend` setting (hand-written or saved by a fallback).
    Setting,
    /// `--gpu-backend` or `WGPU_BACKEND`.
    Forced,
    /// Tried because the last start died on another.
    Fallback,
    /// Every API died; back to automatic, and not tried again.
    GaveUp,
    /// The API an earlier start recorded as known-good on this machine.
    Known,
    /// The first API that passed a probe in this start.
    Probed,
}

impl Chosen {
    const ALL: [Chosen; 7] = [
        Chosen::Auto,
        Chosen::Setting,
        Chosen::Forced,
        Chosen::Fallback,
        Chosen::GaveUp,
        Chosen::Known,
        Chosen::Probed,
    ];

    fn name(self) -> &'static str {
        match self {
            Chosen::Auto => "auto",
            Chosen::Setting => "setting",
            Chosen::Forced => "forced",
            Chosen::Fallback => "fallback",
            Chosen::GaveUp => "gave-up",
            Chosen::Known => "known",
            Chosen::Probed => "probed",
        }
    }

    fn parse(s: &str) -> Option<Chosen> {
        Chosen::ALL.into_iter().find(|c| c.name() == s)
    }

    fn why(self) -> &'static str {
        match self {
            Chosen::Auto => "automatic",
            Chosen::Setting => "the gpu_backend setting (by hand, or saved by an earlier fallback)",
            Chosen::Forced => "forced by --gpu-backend or WGPU_BACKEND",
            Chosen::Fallback => "fallback: an earlier start died on another API",
            Chosen::GaveUp => "every API died before; back to automatic",
            Chosen::Known => "known-good from an earlier start",
            Chosen::Probed => "passed a probe in this start",
        }
    }
}

/// An API that got a picture on screen on this machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub backend: Backend,
    /// The adapter and driver it ran on.
    pub gpu: String,
    /// A cheap fingerprint of the machine's graphics hardware (see
    /// [`system_key`]), where the system offers one.
    pub key: Option<String>,
}

/// The marker file's content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marker {
    /// Still starting (`true`) or a picture was presented.
    pub starting: bool,
    /// The API being tried (none while it is not known: automatic, before
    /// the adapter is chosen).
    pub backend: Option<Backend>,
    pub chosen: Chosen,
    /// The APIs a start already died on, in this round of fallbacks.
    pub tried: Vec<Backend>,
    /// The API that last got a picture on screen, with the GPU and driver.
    pub known: Option<Known>,
    /// The `gpu_backend` setting a fallback saved (`saved =`): it is not
    /// the player's own word, so a start that dies on it still falls back.
    /// Dropped when the setting no longer matches (changed by hand).
    pub saved: Option<Backend>,
}

impl Marker {
    pub fn parse(text: &str) -> Option<Marker> {
        let mut m = Marker {
            starting: false,
            backend: None,
            chosen: Chosen::Auto,
            tried: Vec::new(),
            known: None,
            saved: None,
        };
        let (mut known, mut gpu, mut key) = (None, String::new(), None);
        let mut state = false;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "state" => {
                    state = true;
                    m.starting = v == "starting";
                }
                "backend" => m.backend = Backend::parse(v),
                "chosen" => m.chosen = Chosen::parse(v)?,
                "tried" => m.tried = v.split(',').filter_map(Backend::parse).collect(),
                "saved" => m.saved = Backend::parse(v),
                "known" => known = Backend::parse(v),
                "known_gpu" => gpu = v.to_string(),
                "known_key" => key = Some(v.to_string()).filter(|k| !k.is_empty()),
                _ => {}
            }
        }
        m.known = known.map(|backend| Known { backend, gpu, key });
        state.then_some(m)
    }

    pub fn text(&self) -> String {
        let mut s = format!(
            "# remodel-play: the last graphics start (docs/play.md, \"Startup crash\")\nstate = {}\nbackend = {}\nchosen = {}\ntried = {}\n",
            if self.starting { "starting" } else { "done" },
            self.backend.map_or("auto", Backend::name),
            self.chosen.name(),
            self.tried.iter().map(|b| b.name()).collect::<Vec<_>>().join(",")
        );
        if let Some(b) = self.saved {
            s += &format!("saved = {}\n", b.name());
        }
        if let Some(k) = &self.known {
            s += &format!("known = {}\nknown_gpu = {}\n", k.backend.name(), k.gpu.replace(['\n', '\r'], " "));
            if let Some(key) = &k.key {
                s += &format!("known_key = {key}\n");
            }
        }
        s
    }
}

/// What to do this run.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    /// The API to ask for (none: not decided yet, or the forced one).
    pub backend: Option<Backend>,
    pub chosen: Chosen,
    pub tried: Vec<Backend>,
    /// A line for the log.
    pub note: Option<String>,
    /// The APIs to probe in a child process, in order, before the real
    /// start (empty: no probing).
    pub probe: Vec<Backend>,
}

/// A cheap fingerprint of the graphics hardware that doesn't load a driver
/// (a driver is what may crash): on Linux the PCI vendor and device ids of
/// the display adapters. Elsewhere none; a driver update that breaks the
/// start there shows up as a start that died, which also drops the
/// known-good record.
pub fn system_key() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let mut ids = Vec::new();
        for e in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let rd =
                |f: &str| std::fs::read_to_string(e.path().join("device").join(f)).ok().map(|s| s.trim().to_string());
            if let (Some(v), Some(d)) = (rd("vendor"), rd("device")) {
                ids.push(format!("{v}:{d}"));
            }
        }
        ids.sort();
        (!ids.is_empty()).then(|| ids.join(","))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Pick the API from the last start's marker, whether `--gpu-backend` or
/// `WGPU_BACKEND` forces one, the saved setting, the system's `order` and
/// `now`, the fingerprint of the graphics hardware now (see [`system_key`]).
pub fn decide(
    prev: Option<&Marker>,
    forced: bool,
    setting: Option<Backend>,
    order: &[Backend],
    now: Option<&str>,
) -> Plan {
    let plan = |backend, chosen, tried, note, probe| Plan { backend, chosen, tried, note, probe };
    if forced {
        return plan(None, Chosen::Forced, vec![], None, vec![]);
    }
    // A setting a fallback saved is not the player's word: a start that
    // died on it falls back again.
    let setting_saved = |m: &Marker| setting.is_some() && m.saved == setting;
    let died = prev.filter(|m| {
        m.starting
            && (matches!(m.chosen, Chosen::Auto | Chosen::Fallback | Chosen::Known | Chosen::Probed)
                || (m.chosen == Chosen::Setting && setting_saved(m)))
    });
    // An API written into the settings after an automatic start died is
    // the player's answer to it.
    let died = died.filter(|m| !(m.chosen != Chosen::Fallback && setting.is_some() && !setting_saved(m)));
    if let Some(m) = died.filter(|_| order.len() > 1) {
        let mut tried = m.tried.clone();
        if let Some(b) = m.backend.filter(|b| !tried.contains(b)) {
            tried.push(b);
        }
        let was = m.backend.map_or(String::new(), |b| format!(" on {}", b.shown()));
        let left: Vec<Backend> = order.iter().copied().filter(|b| !tried.contains(b)).collect();
        return match left.first() {
            Some(&b) => {
                let note = format!(
                    "gpu           the last start died in the graphics driver{was}; trying {} (set gpu_backend in play-settings.txt or --gpu-backend to choose)",
                    b.shown()
                );
                plan(Some(b), Chosen::Fallback, tried, Some(note), left)
            }
            None => plan(
                None,
                Chosen::GaveUp,
                vec![],
                Some(
                    "gpu           the last start died in the graphics driver on every API tried; back to the automatic choice (set gpu_backend in play-settings.txt or --gpu-backend to choose)"
                        .into(),
                ),
                vec![],
            ),
        };
    }
    if let Some(b) = setting {
        return plan(Some(b), Chosen::Setting, vec![], None, vec![]);
    }
    // A known-good API: the last start got a picture on it, and the
    // graphics hardware is the one it was on.
    let known = prev
        .filter(|m| !m.starting)
        .and_then(|m| m.known.as_ref())
        .filter(|k| order.contains(&k.backend) && (k.key.is_none() || now.is_none() || k.key.as_deref() == now));
    if let Some(k) = known {
        return plan(Some(k.backend), Chosen::Known, vec![], None, vec![]);
    }
    // Nothing known on this machine: probe the APIs, unless there is only one.
    let probe = if order.len() > 1 { order.to_vec() } else { vec![] };
    plan(None, Chosen::Auto, vec![], None, probe)
}

struct State {
    marker: Marker,
    /// The API to save once a picture is presented.
    save: Option<Backend>,
    done: bool,
    /// `--gpu-backend` or `WGPU_BACKEND` names the API: it is the only one.
    forced: bool,
    /// The `gpu_backend` setting as read.
    setting: Option<Backend>,
    /// Tried first.
    pin: Option<Backend>,
    /// Not tried in this process: they crashed a probe or the last start.
    avoid: Vec<Backend>,
    /// What this start did, one line per attempt.
    attempts: Vec<String>,
    /// What the last start's marker said, for the report.
    prev: String,
    /// The API and adapter that worked, to record when a picture is shown.
    learned: Option<Known>,
    /// A probe timed out (a slow machine, not a crash): which API works
    /// here is not settled, so nothing is recorded as known-good.
    unsure: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn marker_path() -> std::path::PathBuf {
    crate::settings::data_dir().join("gpu-start.txt")
}

fn lock() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A line for the log, and for the report's attempt list.
fn say(line: String) {
    println!("gpu           {line}");
    if let Some(s) = lock().as_mut() {
        s.attempts.push(line);
    }
}

/// The marker's lines on one line, for the report.
fn condense(text: &str) -> String {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect::<Vec<_>>().join("; ")
}

/// At startup, after the options: read the last marker, choose the API
/// and log why; probe the candidates in child processes when nothing is
/// known to work here.
pub fn begin(setting: Option<Backend>) {
    let forced = std::env::var_os("WGPU_BACKEND").is_some_and(|v| !v.is_empty());
    let text = std::fs::read_to_string(marker_path()).ok();
    let prev = text.as_deref().and_then(Marker::parse);
    let key = system_key();
    let mut plan = decide(prev.as_ref(), forced, setting, order(), key.as_deref());
    if let Some(note) = &plan.note {
        println!("{note}");
    }
    let mut avoid = plan.tried.clone();
    let probe = std::mem::take(&mut plan.probe);
    let backend = plan.backend.or_else(|| std::env::var("WGPU_BACKEND").ok().and_then(|v| Backend::parse(&v)));
    let marker = Marker {
        starting: true,
        backend,
        chosen: plan.chosen,
        tried: plan.tried.clone(),
        known: prev.as_ref().filter(|m| !m.starting).and_then(|m| m.known.clone()),
        // Kept while the setting is still what a fallback saved, unless that
        // start just died.
        saved: prev
            .as_ref()
            .and_then(|m| m.saved)
            .filter(|b| Some(*b) == setting && !matches!(plan.chosen, Chosen::Fallback | Chosen::GaveUp)),
    };
    // The state first, so the probe's lines are kept for the report.
    *lock() = Some(State {
        marker,
        save: None,
        done: false,
        forced,
        setting,
        pin: plan.backend,
        avoid: vec![],
        attempts: vec![],
        prev: text.as_deref().map(condense).unwrap_or_else(|| "none (first start, or the file was deleted)".into()),
        learned: None,
        unsure: false,
    });
    let mut pin = plan.backend;
    let mut learned = None;
    let mut unsure = false;
    if !probe.is_empty() {
        let (found, crashed, timed_out) = probe_all(&probe, key.as_deref());
        avoid.extend(crashed);
        unsure = timed_out;
        if let Some(k) = found {
            pin = Some(k.backend);
            if plan.chosen != Chosen::Fallback {
                plan.chosen = Chosen::Probed;
            }
            learned = Some(k);
        } else if plan.chosen == Chosen::Fallback {
            plan.chosen = Chosen::Auto;
            pin = None;
        }
    }
    if let Some(s) = lock().as_mut() {
        s.pin = pin;
        s.avoid = avoid;
        s.learned = learned;
        s.unsure = unsure;
        s.marker.chosen = plan.chosen;
        s.marker.backend = pin.or(s.marker.backend);
    }
}

/// The APIs to try in this process, in order: the one chosen first, then
/// the system's others, leaving out those that crashed. None when
/// `--gpu-backend` or `WGPU_BACKEND` names the API: that one alone, as
/// wgpu reads it.
pub fn candidates() -> Option<Vec<Backend>> {
    let g = lock();
    let Some(s) = g.as_ref() else { return Some(order().to_vec()) };
    if s.forced {
        return None;
    }
    Some(candidate_list(s.pin, &s.avoid, order()))
}

/// The pinned API first, then the system's others without those to avoid;
/// never empty: when everything is to be avoided, all are tried anyway (a
/// slow or odd machine beats not starting), the avoided ones last.
fn candidate_list(pin: Option<Backend>, avoid: &[Backend], order: &[Backend]) -> Vec<Backend> {
    let mut v: Vec<Backend> = pin.into_iter().collect();
    for &b in order {
        if !v.contains(&b) && !avoid.contains(&b) {
            v.push(b);
        }
    }
    for &b in order {
        if !v.contains(&b) {
            v.push(b);
        }
    }
    v
}

/// The instance for one candidate (none: as the environment says).
pub fn instance(b: Option<Backend>, display: Box<dyn wgpu::wgt::WgpuHasDisplayHandle>) -> wgpu::Instance {
    let mut d = wgpu::InstanceDescriptor::new_with_display_handle_from_env(display);
    if let Some(b) = b {
        d.backends = b.to_wgpu();
    }
    wgpu::Instance::new(d)
}

/// The test hook `REMODEL_TEST_NO_ADAPTER=API[,API]`: the player's own
/// start (not the probe) finds no adapter on that API.
pub fn test_no_adapter(b: Option<Backend>) -> bool {
    let Some(b) = b else { return false };
    std::env::var("REMODEL_TEST_NO_ADAPTER").is_ok_and(|v| v.split(',').any(|x| Backend::parse(x) == Some(b)))
}

/// One attempt failed in this process: log it, and what comes next.
pub fn failed(b: Option<Backend>, why: &str, next: Option<Backend>) {
    let forced = std::env::var("WGPU_BACKEND").unwrap_or_default();
    let api = b.map_or(if forced.is_empty() { "graphics".to_string() } else { forced }, |b| b.shown().to_string());
    match next {
        Some(n) => say(format!("{api}: {why}; trying {}", n.shown())),
        None => say(format!("{api}: {why}")),
    }
}

/// An attempt worked: log it, and keep what ran for the marker.
pub fn worked(info: &wgpu::AdapterInfo) {
    let gpu = adapter_text(info);
    let b = Backend::from_wgpu(info.backend);
    say(format!("{}: OK, {gpu}", b.map_or("graphics", Backend::shown)));
    let why = lock().as_ref().map_or(String::new(), |s| match s.pin.filter(|p| Some(*p) != b && !s.forced) {
        Some(p) => format!("{} failed, so the next API in the list", p.shown()),
        None => s.marker.chosen.why().to_string(),
    });
    println!("gpu           using {} ({why})", b.map_or("the API wgpu chose", Backend::shown));
    let mut g = lock();
    if let (Some(s), Some(b)) = (g.as_mut(), b) {
        if let Some(k) = s.marker.known.as_ref().filter(|k| k.backend == b && k.gpu != gpu) {
            println!(
                "gpu           the adapter or driver changed since the last start (was {}); recorded again",
                k.gpu
            );
        }
        if !s.unsure {
            s.learned = Some(Known { backend: b, gpu, key: system_key() });
        }
    }
}

fn adapter_text(info: &wgpu::AdapterInfo) -> String {
    format!("{} ({:?}), driver \"{}\" {}", info.name, info.device_type, info.driver, info.driver_info)
        .trim()
        .to_string()
}

/// The error to stop on when no API worked: every attempt of this process.
pub fn exhausted() -> String {
    let mut g = lock();
    let tried: Vec<String> = g
        .as_ref()
        .map(|s| {
            s.attempts
                .iter()
                .filter(|a| !a.contains("probe"))
                .map(|a| a.split("; trying ").next().unwrap_or(a).to_string())
                .collect()
        })
        .unwrap_or_default();
    let msg = format!("no graphics API could start the player: {}", tried.join(" | "));
    // An error is not a crash: the next start must not read it as one.
    if let Some(s) = g.as_mut() {
        s.marker.starting = false;
        s.marker.tried.clear();
        let _ = std::fs::write(marker_path(), s.marker.text());
    }
    drop(g);
    println!("gpu           {msg}");
    msg
}

/// Before a graphics step: note it in the marker (with the API once known).
/// The test hook `REMODEL_TEST_CRASH_AT=STEP[:BACKEND]` aborts here, as a
/// driver would.
pub fn step(step: &str, actual: Option<Backend>) {
    let backend = {
        let mut g = lock();
        let Some(s) = g.as_mut() else { return };
        if s.done {
            return;
        }
        if actual.is_some() {
            s.marker.backend = actual;
        }
        s.marker.starting = true;
        let _ = std::fs::write(marker_path(), s.marker.text());
        s.marker.backend
    };
    crash_hook(step, backend);
}

fn crash_hook(step: &str, backend: Option<Backend>) {
    if let Ok(spec) = std::env::var("REMODEL_TEST_CRASH_AT") {
        let (at, only) = spec.split_once(':').map_or((spec.as_str(), None), |(a, b)| (a, Backend::parse(b)));
        if at == step && only.is_none_or(|o| Some(o) == backend) {
            crate::log::note(&format!("test crash    aborting at {step} (REMODEL_TEST_CRASH_AT={spec})"));
            std::process::abort();
        }
    }
}

/// A picture was presented: the start worked. Marks the marker done once.
pub fn presented() {
    let mut g = lock();
    let Some(s) = g.as_mut() else { return };
    if s.done {
        return;
    }
    s.done = true;
    s.marker.starting = false;
    if s.marker.chosen == Chosen::Fallback {
        s.save = s.marker.backend;
        s.marker.saved = s.save;
    }
    // A forced or hand-set API says nothing about what works on its own.
    if !matches!(s.marker.chosen, Chosen::Forced | Chosen::Setting) && !s.unsure {
        if let Some(k) = s.learned.take() {
            s.marker.known = Some(k);
        }
    }
    s.marker.tried.clear();
    let _ = std::fs::write(marker_path(), s.marker.text());
}

/// The player is quitting normally. A start that ends before the first
/// picture (the window closed during a slow start, a `--seconds` or
/// `--frames` run ending early) is not a crash: the marker must not still
/// say "starting".
pub fn quit() {
    let mut g = lock();
    let Some(s) = g.as_mut() else { return };
    if quit_marker(s) {
        let _ = std::fs::write(marker_path(), s.marker.text());
    }
}

/// Clear "starting" on a clean exit; whether the marker changed.
fn quit_marker(s: &mut State) -> bool {
    if s.done || !s.marker.starting {
        return false;
    }
    s.marker.starting = false;
    s.marker.tried.clear();
    true
}

/// The API a fallback found working, once, for the main thread to save as
/// the `gpu_backend` setting.
pub fn take_save() -> Option<Backend> {
    let mut g = lock();
    g.as_mut().and_then(|s| s.save.take())
}

/// The "Graphics start" section of the report's system.txt.
pub fn report_text() -> String {
    let g = lock();
    let Some(s) = g.as_ref() else {
        return "Graphics start\n  not recorded (this player has not begun a start)\n".into();
    };
    let mut t = String::from("Graphics start\n");
    let mut line = |k: &str, v: String| t.push_str(&format!("  {k:<13}{v}\n"));
    line(
        "gpu_backend",
        format!(
            "{}{}",
            s.setting.map_or("not set (automatic)", Backend::name),
            if s.forced { "; overridden by --gpu-backend or WGPU_BACKEND" } else { " (setting in play-settings.txt)" }
        ),
    );
    line(
        "this start",
        format!("{}; {}", s.marker.backend.map_or("API not known yet", Backend::shown), s.marker.chosen.why()),
    );
    for a in &s.attempts {
        line("attempt", a.clone());
    }
    if s.attempts.is_empty() {
        line("attempt", "none logged (nothing to probe, nothing failed)".into());
    }
    line("marker was", s.prev.clone());
    line("marker now", condense(&s.marker.text()));
    match &s.marker.known {
        Some(k) => line(
            "known-good",
            format!("{}: {}; hardware key {}", k.backend.shown(), k.gpu, k.key.as_deref().unwrap_or("none")),
        ),
        None => line("known-good", "none recorded".into()),
    }
    t
}

// ------------------------------------------------------------------ probe

/// How long a probe may take before it counts as hung.
const PROBE_SECS: u64 = 10;

/// The exit code of a probe that failed cleanly (its last line says why).
const PROBE_FAILED: i32 = 3;

/// `remodel-play --gpu-probe API` (hidden): create the instance, the
/// adapter and the device on that API, with nothing on screen, tell what
/// they are and exit. Run by [`begin`] in a child process, since a driver
/// that crashes does so here and not in the player.
pub fn probe_main(name: &str) -> ! {
    let Some(b) = Backend::parse(name) else {
        println!("unknown API {name}");
        std::process::exit(2);
    };
    crash_hook("probe instance", Some(b));
    let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
    d.backends = b.to_wgpu();
    let instance = wgpu::Instance::new(d);
    crash_hook("probe adapter", Some(b));
    let adapter = match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    })) {
        Ok(a) => a,
        Err(e) => {
            println!("no adapter ({e})");
            std::process::exit(PROBE_FAILED);
        }
    };
    let info = adapter.get_info();
    crash_hook("probe device", Some(b));
    if let Err(e) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("remodel probe"),
        required_limits: gpu::limits(&adapter),
        required_features: gpu::features(&adapter),
        ..Default::default()
    })) {
        println!("device error ({e}) on {}", adapter_text(&info));
        std::process::exit(PROBE_FAILED);
    }
    println!("ok {}", adapter_text(&info));
    std::process::exit(0);
}

/// Why a probe failed, and whether it took the child down.
struct ProbeFail {
    why: String,
    hard: bool,
    /// Killed after [`PROBE_SECS`]: not hard, but nothing is learned.
    timeout: bool,
}

fn probe_one(b: Backend) -> Result<String, ProbeFail> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let soft = |why: String| ProbeFail { why, hard: false, timeout: false };
    let exe = std::env::current_exe().map_err(|e| soft(format!("can't find the player's own executable ({e})")))?;
    let mut cmd = Command::new(exe);
    cmd.arg("--gpu-probe").arg(b.name()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let mut child = cmd.spawn().map_err(|e| soft(format!("can't start the probe ({e})")))?;
    let began = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if began.elapsed().as_secs() >= PROBE_SECS => {
                let _ = child.kill();
                let _ = child.wait();
                // Slow, not crashed (a virus scanner on every child): no
                // verdict on the API.
                return Err(ProbeFail { why: format!("timed out after {PROBE_SECS} s"), hard: false, timeout: true });
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
            Err(e) => return Err(soft(format!("can't wait for the probe ({e})"))),
        }
    };
    let mut out = String::new();
    if let Some(mut o) = child.stdout.take() {
        let _ = o.read_to_string(&mut out);
    }
    let last = out.lines().last().unwrap_or("").trim().to_string();
    match (status.code(), last.strip_prefix("ok ")) {
        (Some(0), Some(gpu)) => Ok(gpu.to_string()),
        (Some(PROBE_FAILED), _) => Err(soft(last)),
        (code, _) => Err(ProbeFail { why: exit_text(code, &status), hard: true, timeout: false }),
    }
}

/// "crashed (exit code 0xC0000005)" or "killed by signal 6".
fn exit_text(code: Option<i32>, status: &std::process::ExitStatus) -> String {
    #[cfg(not(unix))]
    let _ = status;
    match code {
        #[cfg(windows)]
        Some(c) => format!("crashed (exit code {:#010X})", c as u32),
        #[cfg(not(windows))]
        Some(c) => format!("exited with code {c}"),
        None => {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                status
                    .signal()
                    .map_or("ended without a code".to_string(), |s| format!("crashed (killed by signal {s})"))
            }
            #[cfg(not(unix))]
            {
                "ended without a code".to_string()
            }
        }
    }
}

/// Probe the candidates in order until one passes. Returns it (with the
/// adapter it found) and the APIs whose probe took the child down.
fn probe_all(list: &[Backend], key: Option<&str>) -> (Option<Known>, Vec<Backend>, bool) {
    let began = std::time::Instant::now();
    println!(
        "gpu           no graphics API is known to work on this machine yet: probing {} in a child process each",
        list.iter().map(|b| b.shown()).collect::<Vec<_>>().join(", ")
    );
    let mut crashed = Vec::new();
    let mut timed_out = false;
    let mut found = None;
    for (i, &b) in list.iter().enumerate() {
        let t = std::time::Instant::now();
        match probe_one(b) {
            Ok(gpu) => {
                say(format!("{}: probe OK in {} ms, {gpu}", b.shown(), t.elapsed().as_millis()));
                found = Some(Known { backend: b, gpu, key: key.map(str::to_string) });
                break;
            }
            Err(f) => {
                if f.hard {
                    crashed.push(b);
                }
                timed_out |= f.timeout;
                let next = list.get(i + 1).map_or(String::new(), |n| format!("; trying {}", n.shown()));
                say(format!("{}: probe failed, {}{next}", b.shown(), f.why));
            }
        }
    }
    println!("gpu           probing took {} ms", began.elapsed().as_millis());
    (found, crashed, timed_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Backend::*;

    const LIN: &[Backend] = &[Vulkan, Gl];
    const WIN: &[Backend] = &[Dx12, Vulkan, Gl];

    fn died(backend: Option<Backend>, chosen: Chosen, tried: &[Backend]) -> Marker {
        Marker { starting: true, backend, chosen, tried: tried.to_vec(), known: None, saved: None }
    }

    fn done_with(b: Backend, key: Option<&str>) -> Marker {
        Marker {
            starting: false,
            backend: Some(b),
            chosen: Chosen::Probed,
            tried: vec![],
            known: Some(Known { backend: b, gpu: "Some GPU, driver \"x\" 1.0".into(), key: key.map(str::to_string) }),
            saved: None,
        }
    }

    fn dec(prev: Option<&Marker>, forced: bool, setting: Option<Backend>, order: &[Backend]) -> Plan {
        decide(prev, forced, setting, order, None)
    }

    #[test]
    fn the_marker_round_trips() {
        let m = died(Some(Vulkan), Chosen::Fallback, &[Dx12]);
        assert_eq!(Marker::parse(&m.text()), Some(m));
        let m =
            Marker { starting: false, backend: None, chosen: Chosen::Auto, tried: vec![], known: None, saved: None };
        assert_eq!(Marker::parse(&m.text()), Some(m));
        let m = done_with(Gl, Some("0x8086:0x9a49"));
        assert_eq!(Marker::parse(&m.text()), Some(m));
        let m = done_with(Gl, None);
        assert_eq!(Marker::parse(&m.text()), Some(m));
        assert_eq!(Marker::parse("garbage"), None);
        assert_eq!(Marker::parse("state = starting\nchosen = nonsense\n"), None);
        // A marker from before the probe has no known-good.
        assert_eq!(Marker::parse("state = done\nbackend = vulkan\nchosen = auto\ntried =\n").unwrap().known, None);
    }

    #[test]
    fn a_died_automatic_start_tries_the_next_api() {
        let p = dec(Some(&died(Some(Vulkan), Chosen::Auto, &[])), false, None, LIN);
        assert_eq!((p.backend, p.chosen, p.tried.clone()), (Some(Gl), Chosen::Fallback, vec![Vulkan]));
        assert_eq!(p.probe, vec![Gl]);
        assert!(p.note.unwrap().contains("died in the graphics driver on Vulkan; trying OpenGL"));
        // Windows goes through all three, then gives up.
        let p = dec(Some(&died(Some(Dx12), Chosen::Auto, &[])), false, None, WIN);
        assert_eq!((p.backend, p.probe), (Some(Vulkan), vec![Vulkan, Gl]));
        let p = dec(Some(&died(Some(Vulkan), Chosen::Fallback, &[Dx12])), false, None, WIN);
        assert_eq!((p.backend, p.tried), (Some(Gl), vec![Dx12, Vulkan]));
        let p = dec(Some(&died(Some(Gl), Chosen::Fallback, &[Dx12, Vulkan])), false, None, WIN);
        assert_eq!((p.backend, p.chosen, p.tried, p.probe), (None, Chosen::GaveUp, vec![], vec![]));
        assert!(p.note.unwrap().contains("back to the automatic choice"));
        // Not known which: the first of the list.
        assert_eq!(dec(Some(&died(None, Chosen::Auto, &[])), false, None, WIN).backend, Some(Dx12));
    }

    #[test]
    fn a_death_after_a_probe_or_a_known_good_start_falls_back() {
        for chosen in [Chosen::Probed, Chosen::Known] {
            let p = dec(Some(&died(Some(Vulkan), chosen, &[])), false, None, LIN);
            assert_eq!((p.backend, p.chosen), (Some(Gl), Chosen::Fallback));
        }
    }

    #[test]
    fn nothing_else_triggers_a_fallback() {
        let m = |b, c| Some(died(Some(b), c, &[]));
        // Done, forced, set by hand, gave up, a single-API system.
        let done = Marker { starting: false, ..died(Some(Vulkan), Chosen::Auto, &[]) };
        assert_eq!(dec(Some(&done), false, None, LIN).chosen, Chosen::Auto);
        assert_eq!(dec(m(Vulkan, Chosen::Auto).as_ref(), true, None, LIN).chosen, Chosen::Forced);
        assert_eq!(dec(m(Vulkan, Chosen::Forced).as_ref(), false, None, LIN).chosen, Chosen::Auto);
        let p = dec(m(Vulkan, Chosen::Setting).as_ref(), false, Some(Vulkan), LIN);
        assert_eq!((p.backend, p.chosen), (Some(Vulkan), Chosen::Setting));
        assert_eq!(dec(m(Vulkan, Chosen::GaveUp).as_ref(), false, None, LIN).chosen, Chosen::Auto);
        let p = dec(m(Metal, Chosen::Auto).as_ref(), false, None, &[Metal]);
        assert_eq!((p.chosen, p.probe), (Chosen::Auto, vec![]));
        // A setting made after an automatic start died wins over the fallback.
        let p = dec(m(Vulkan, Chosen::Auto).as_ref(), false, Some(Gl), LIN);
        assert_eq!((p.backend, p.chosen), (Some(Gl), Chosen::Setting));
        // No marker: the setting, or automatic.
        assert_eq!(dec(None, false, Some(Gl), LIN).backend, Some(Gl));
        assert_eq!(dec(None, false, None, LIN).backend, None);
    }

    #[test]
    fn probing_happens_only_when_nothing_is_known_to_work() {
        // A first start probes every API in the system's order.
        let p = dec(None, false, None, WIN);
        assert_eq!((p.backend, p.chosen, p.probe), (None, Chosen::Auto, WIN.to_vec()));
        // A start that got a picture on an API: used without a probe.
        let m = done_with(Gl, None);
        let p = dec(Some(&m), false, None, LIN);
        assert_eq!((p.backend, p.chosen, p.probe), (Some(Gl), Chosen::Known, vec![]));
        // Forced, hand-set and a single-API system never probe.
        assert!(dec(None, true, None, LIN).probe.is_empty());
        assert!(dec(None, false, Some(Gl), LIN).probe.is_empty());
        assert!(dec(None, false, None, &[Metal]).probe.is_empty());
        // The known API is not on this system's list: probe again.
        assert_eq!(dec(Some(&done_with(Dx12, None)), false, None, LIN).probe, LIN.to_vec());
    }

    #[test]
    fn the_known_good_is_dropped_when_the_start_died_or_the_hardware_changed() {
        // The same hardware keeps it; a different fingerprint drops it.
        let m = done_with(Vulkan, Some("a:b"));
        assert_eq!(decide(Some(&m), false, None, LIN, Some("a:b")).chosen, Chosen::Known);
        let p = decide(Some(&m), false, None, LIN, Some("c:d"));
        assert_eq!((p.chosen, p.probe), (Chosen::Auto, LIN.to_vec()));
        // Where the system gives no fingerprint, the record stands.
        assert_eq!(decide(Some(&m), false, None, LIN, None).chosen, Chosen::Known);
        // The last start died after the record was written: it is not used,
        // the next API is probed.
        let mut died_after = m.clone();
        died_after.starting = true;
        let p = decide(Some(&died_after), false, None, LIN, Some("a:b"));
        assert_eq!((p.backend, p.chosen, p.probe), (Some(Gl), Chosen::Fallback, vec![Gl]));
    }

    #[test]
    fn candidates_start_with_the_pinned_api_and_skip_the_crashed() {
        *lock() = Some(State {
            marker: died(None, Chosen::Probed, &[]),
            save: None,
            done: false,
            forced: false,
            setting: None,
            pin: Some(Gl),
            avoid: vec![],
            attempts: vec![],
            prev: String::new(),
            learned: None,
            unsure: false,
        });
        let all = if cfg!(windows) {
            vec![Gl, Dx12, Vulkan]
        } else if cfg!(target_os = "macos") {
            vec![Gl, Metal]
        } else {
            vec![Gl, Vulkan]
        };
        assert_eq!(candidates(), Some(all));
        let crashed = if cfg!(target_os = "macos") { Metal } else { Vulkan };
        lock().as_mut().unwrap().avoid = vec![crashed];
        lock().as_mut().unwrap().pin = None;
        assert_eq!(candidates().unwrap().last(), Some(&crashed));
        lock().as_mut().unwrap().forced = true;
        assert_eq!(candidates(), None);
        *lock() = None;
    }

    #[test]
    fn the_report_section_has_the_attempts_the_marker_and_the_setting() {
        let known =
            Known { backend: Vulkan, gpu: "GPU X (DiscreteGpu), driver \"d\" 1.2".into(), key: Some("a:b".into()) };
        *lock() = Some(State {
            marker: Marker { known: Some(known), ..died(Some(Vulkan), Chosen::Probed, &[]) },
            save: None,
            done: false,
            forced: false,
            setting: Some(Gl),
            pin: Some(Vulkan),
            avoid: vec![],
            attempts: vec!["Vulkan: probe OK in 200 ms, GPU X".into(), "OpenGL: no adapter; trying Vulkan".into()],
            prev: "state = done; backend = gl".into(),
            learned: None,
            unsure: false,
        });
        let t = report_text();
        *lock() = None;
        println!("{t}");
        assert!(t.starts_with("Graphics start\n"));
        assert!(t.contains("gpu_backend  gl (setting in play-settings.txt)"), "{t}");
        assert!(t.contains("attempt      Vulkan: probe OK in 200 ms, GPU X"), "{t}");
        assert!(t.contains("marker was   state = done; backend = gl"), "{t}");
        assert!(t.contains("known-good   Vulkan: GPU X"), "{t}");
        assert!(t.contains("passed a probe in this start"), "{t}");
    }

    fn state(marker: Marker) -> State {
        State {
            marker,
            save: None,
            done: false,
            forced: false,
            setting: None,
            pin: None,
            avoid: vec![],
            attempts: vec![],
            prev: String::new(),
            learned: None,
            unsure: false,
        }
    }

    #[test]
    fn candidates_are_never_empty() {
        // Everything avoided: all are tried anyway.
        assert_eq!(candidate_list(None, &[Vulkan, Gl], LIN), vec![Vulkan, Gl]);
        assert_eq!(candidate_list(None, &[Dx12, Vulkan, Gl], WIN), vec![Dx12, Vulkan, Gl]);
        // Some avoided: the others first, the avoided last.
        assert_eq!(candidate_list(None, &[Dx12], WIN), vec![Vulkan, Gl, Dx12]);
        assert_eq!(candidate_list(Some(Gl), &[Gl, Vulkan], LIN), vec![Gl, Vulkan]);
        assert_eq!(candidate_list(None, &[], LIN), vec![Vulkan, Gl]);
    }

    #[test]
    fn a_timed_out_probe_is_soft() {
        let f = ProbeFail { why: String::new(), hard: false, timeout: true };
        assert!(!f.hard && f.timeout);
        // probe_all counts only hard failures as crashed: a state where
        // nothing crashed leaves the avoid list empty and everything a candidate.
        *lock() = Some(state(died(None, Chosen::Auto, &[])));
        assert_eq!(candidates().unwrap(), order().to_vec());
        *lock() = None;
    }

    #[test]
    fn a_saved_fallback_setting_falls_back_again_when_it_dies() {
        let mut m = died(Some(Gl), Chosen::Setting, &[]);
        m.saved = Some(Gl);
        let p = dec(Some(&m), false, Some(Gl), WIN);
        assert_eq!((p.backend, p.chosen, p.tried), (Some(Dx12), Chosen::Fallback, vec![Gl]));
        // A setting by hand (no saved record, or another API) stays authoritative.
        m.saved = None;
        let p = dec(Some(&m), false, Some(Gl), WIN);
        assert_eq!((p.backend, p.chosen), (Some(Gl), Chosen::Setting));
        m.saved = Some(Vulkan);
        let p = dec(Some(&m), false, Some(Gl), WIN);
        assert_eq!((p.backend, p.chosen), (Some(Gl), Chosen::Setting));
        // A saved setting that did not die is used as it is.
        let mut ok = died(Some(Gl), Chosen::Setting, &[]);
        ok.starting = false;
        ok.saved = Some(Gl);
        assert_eq!(dec(Some(&ok), false, Some(Gl), WIN).chosen, Chosen::Setting);
        // The record round-trips.
        assert_eq!(Marker::parse(&m.text()), Some(m));
    }

    #[test]
    fn a_clean_exit_before_the_first_picture_is_not_a_crash() {
        let mut st = state(died(Some(Vulkan), Chosen::Auto, &[Dx12]));
        assert!(quit_marker(&mut st));
        assert!(!st.marker.starting && st.marker.tried.is_empty());
        // The next start does not fall back.
        let p = dec(Some(&st.marker), false, None, LIN);
        assert_ne!(p.chosen, Chosen::Fallback);
        // Nothing to change after a picture, or when not starting.
        let mut done = state(died(Some(Vulkan), Chosen::Auto, &[]));
        done.done = true;
        assert!(!quit_marker(&mut done));
        assert!(!quit_marker(&mut st));
    }

    #[test]
    fn names_parse() {
        assert_eq!(Backend::parse(" GL "), Some(Gl));
        assert_eq!(Backend::parse("d3d12"), Some(Dx12));
        assert_eq!(Backend::parse("auto"), None);
    }
}
