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

    fn shown(self) -> &'static str {
        match self {
            Backend::Dx12 => "DX12",
            Backend::Vulkan => "Vulkan",
            Backend::Gl => "GL",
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

    fn from_wgpu(b: wgpu::Backend) -> Option<Backend> {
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
}

impl Chosen {
    fn name(self) -> &'static str {
        match self {
            Chosen::Auto => "auto",
            Chosen::Setting => "setting",
            Chosen::Forced => "forced",
            Chosen::Fallback => "fallback",
            Chosen::GaveUp => "gave-up",
        }
    }

    fn parse(s: &str) -> Option<Chosen> {
        [Chosen::Auto, Chosen::Setting, Chosen::Forced, Chosen::Fallback, Chosen::GaveUp]
            .into_iter()
            .find(|c| c.name() == s)
    }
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
}

impl Marker {
    pub fn parse(text: &str) -> Option<Marker> {
        let mut m = Marker { starting: false, backend: None, chosen: Chosen::Auto, tried: Vec::new() };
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
                _ => {}
            }
        }
        state.then_some(m)
    }

    pub fn text(&self) -> String {
        format!(
            "# remodel-play: the last graphics start (docs/play.md, \"Startup crash\")\nstate = {}\nbackend = {}\nchosen = {}\ntried = {}\n",
            if self.starting { "starting" } else { "done" },
            self.backend.map_or("auto", Backend::name),
            self.chosen.name(),
            self.tried.iter().map(|b| b.name()).collect::<Vec<_>>().join(",")
        )
    }
}

/// What to do this run.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    /// The API to ask for (none: leave `WGPU_BACKEND` as it is).
    pub backend: Option<Backend>,
    pub chosen: Chosen,
    pub tried: Vec<Backend>,
    /// A line for the log.
    pub note: Option<String>,
}

/// Pick the API from the last start's marker, whether `--gpu-backend` or
/// `WGPU_BACKEND` forces one, the saved setting and the system's `order`.
pub fn decide(prev: Option<&Marker>, forced: bool, setting: Option<Backend>, order: &[Backend]) -> Plan {
    let plan = |backend, chosen, tried, note| Plan { backend, chosen, tried, note };
    if forced {
        return plan(None, Chosen::Forced, vec![], None);
    }
    let died = prev.filter(|m| m.starting && matches!(m.chosen, Chosen::Auto | Chosen::Fallback));
    // An API written into the settings after an automatic start died is
    // the player's answer to it.
    let died = died.filter(|m| !(m.chosen == Chosen::Auto && setting.is_some()));
    if let Some(m) = died.filter(|_| order.len() > 1) {
        let mut tried = m.tried.clone();
        if let Some(b) = m.backend.filter(|b| !tried.contains(b)) {
            tried.push(b);
        }
        let was = m.backend.map_or(String::new(), |b| format!(" on {}", b.shown()));
        return match order.iter().copied().find(|b| !tried.contains(b)) {
            Some(b) => {
                let note = format!(
                    "gpu           the last start died in the graphics driver{was}; trying {} (set gpu_backend in play-settings.txt or --gpu-backend to choose)",
                    b.shown()
                );
                plan(Some(b), Chosen::Fallback, tried, Some(note))
            }
            None => plan(
                None,
                Chosen::GaveUp,
                vec![],
                Some(
                    "gpu           the last start died in the graphics driver on every API tried; back to the automatic choice (set gpu_backend in play-settings.txt or --gpu-backend to choose)"
                        .into(),
                ),
            ),
        };
    }
    match setting {
        Some(b) => plan(Some(b), Chosen::Setting, vec![], None),
        None => plan(None, Chosen::Auto, vec![], None),
    }
}

struct State {
    marker: Marker,
    /// The API to save once a picture is presented.
    save: Option<Backend>,
    done: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn marker_path() -> std::path::PathBuf {
    crate::settings::data_dir().join("gpu-start.txt")
}

fn lock() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// At startup, after the options: read the last marker, choose the API
/// (setting `WGPU_BACKEND` for it) and log why. Still single-threaded
/// enough for `set_var`, as `--gpu-backend` is.
pub fn begin(setting: Option<Backend>) {
    let forced = std::env::var_os("WGPU_BACKEND").is_some_and(|v| !v.is_empty());
    let prev = std::fs::read_to_string(marker_path()).ok().and_then(|t| Marker::parse(&t));
    let plan = decide(prev.as_ref(), forced, setting, order());
    if let Some(note) = &plan.note {
        println!("{note}");
    }
    if let Some(b) = plan.backend {
        std::env::set_var("WGPU_BACKEND", b.name());
    }
    let backend = plan.backend.or_else(|| std::env::var("WGPU_BACKEND").ok().and_then(|v| Backend::parse(&v)));
    let marker = Marker { starting: true, backend, chosen: plan.chosen, tried: plan.tried };
    *lock() = Some(State { marker, save: None, done: false });
}

/// Before a graphics step: note it in the marker (with the API once the
/// adapter says which, `actual`). The test hook
/// `REMODEL_TEST_CRASH_AT=STEP[:BACKEND]` aborts here, as a driver would.
pub fn step(step: &str, actual: Option<wgpu::Backend>) {
    let backend = {
        let mut g = lock();
        let Some(s) = g.as_mut() else { return };
        if s.done {
            return;
        }
        if let Some(b) = actual.and_then(Backend::from_wgpu) {
            s.marker.backend = Some(b);
        }
        s.marker.starting = true;
        let _ = std::fs::write(marker_path(), s.marker.text());
        s.marker.backend
    };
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
    }
    s.marker.tried.clear();
    let _ = std::fs::write(marker_path(), s.marker.text());
}

/// The API a fallback found working, once, for the main thread to save as
/// the `gpu_backend` setting.
pub fn take_save() -> Option<Backend> {
    let mut g = lock();
    g.as_mut().and_then(|s| s.save.take())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Backend::*;

    const LIN: &[Backend] = &[Vulkan, Gl];
    const WIN: &[Backend] = &[Dx12, Vulkan, Gl];

    fn died(backend: Option<Backend>, chosen: Chosen, tried: &[Backend]) -> Marker {
        Marker { starting: true, backend, chosen, tried: tried.to_vec() }
    }

    #[test]
    fn the_marker_round_trips() {
        let m = died(Some(Vulkan), Chosen::Fallback, &[Dx12]);
        assert_eq!(Marker::parse(&m.text()), Some(m));
        let m = Marker { starting: false, backend: None, chosen: Chosen::Auto, tried: vec![] };
        assert_eq!(Marker::parse(&m.text()), Some(m));
        assert_eq!(Marker::parse("garbage"), None);
        assert_eq!(Marker::parse("state = starting\nchosen = nonsense\n"), None);
    }

    #[test]
    fn a_died_automatic_start_tries_the_next_api() {
        let p = decide(Some(&died(Some(Vulkan), Chosen::Auto, &[])), false, None, LIN);
        assert_eq!((p.backend, p.chosen, p.tried.clone()), (Some(Gl), Chosen::Fallback, vec![Vulkan]));
        assert!(p.note.unwrap().contains("died in the graphics driver on Vulkan; trying GL"));
        // Windows goes through all three, then gives up.
        let p = decide(Some(&died(Some(Dx12), Chosen::Auto, &[])), false, None, WIN);
        assert_eq!(p.backend, Some(Vulkan));
        let p = decide(Some(&died(Some(Vulkan), Chosen::Fallback, &[Dx12])), false, None, WIN);
        assert_eq!((p.backend, p.tried), (Some(Gl), vec![Dx12, Vulkan]));
        let p = decide(Some(&died(Some(Gl), Chosen::Fallback, &[Dx12, Vulkan])), false, None, WIN);
        assert_eq!((p.backend, p.chosen, p.tried), (None, Chosen::GaveUp, vec![]));
        assert!(p.note.unwrap().contains("back to the automatic choice"));
        // Not known which: the first of the list.
        assert_eq!(decide(Some(&died(None, Chosen::Auto, &[])), false, None, WIN).backend, Some(Dx12));
    }

    #[test]
    fn nothing_else_triggers_a_fallback() {
        let m = |b, c| Some(died(Some(b), c, &[]));
        // Done, forced, set by hand, gave up, a single-API system.
        let done = Marker { starting: false, ..died(Some(Vulkan), Chosen::Auto, &[]) };
        assert_eq!(decide(Some(&done), false, None, LIN).chosen, Chosen::Auto);
        assert_eq!(decide(m(Vulkan, Chosen::Auto).as_ref(), true, None, LIN).chosen, Chosen::Forced);
        assert_eq!(decide(m(Vulkan, Chosen::Forced).as_ref(), false, None, LIN).chosen, Chosen::Auto);
        let p = decide(m(Vulkan, Chosen::Setting).as_ref(), false, Some(Vulkan), LIN);
        assert_eq!((p.backend, p.chosen), (Some(Vulkan), Chosen::Setting));
        assert_eq!(decide(m(Vulkan, Chosen::GaveUp).as_ref(), false, None, LIN).chosen, Chosen::Auto);
        assert_eq!(decide(m(Metal, Chosen::Auto).as_ref(), false, None, &[Metal]).chosen, Chosen::Auto);
        // A setting made after an automatic start died wins over the fallback.
        let p = decide(m(Vulkan, Chosen::Auto).as_ref(), false, Some(Gl), LIN);
        assert_eq!((p.backend, p.chosen), (Some(Gl), Chosen::Setting));
        // No marker: the setting, or automatic.
        assert_eq!(decide(None, false, Some(Gl), LIN).backend, Some(Gl));
        assert_eq!(decide(None, false, None, LIN).backend, None);
    }

    #[test]
    fn names_parse() {
        assert_eq!(Backend::parse(" GL "), Some(Gl));
        assert_eq!(Backend::parse("d3d12"), Some(Dx12));
        assert_eq!(Backend::parse("auto"), None);
    }
}
