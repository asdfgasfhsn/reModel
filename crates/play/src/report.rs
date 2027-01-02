//! Report a problem (docs/play.md, "Reporting a problem"): the files a bug
//! report needs, gathered into one zip in `<data>/reports/`, and the
//! pre-filled GitHub issue to go with it. Nothing is uploaded: the player
//! writes a file and opens a browser, and the person attaches the file.
//!
//! This module has no drawing (the pages are `menu::report`): the kinds of
//! problem and how they map to the issue form, the system summary
//! (`system_text`), redaction of the home folder and user name, the zip,
//! the issue's URL, and the platform's openers.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

/// The bug form on GitHub (`.github/ISSUE_TEMPLATE/bug.yml`).
pub const NEW_ISSUE: &str = "https://github.com/asdfgasfhsn/reModel/issues/new";

/// The longest the pre-filled URL may be: browsers and GitHub take much
/// more, but a short one survives a QR code, a chat and a proxy.
pub const URL_MAX: usize = 6000;

/// A kind of problem the first page offers.
pub struct Kind {
    pub label: &'static str,
    pub sub: &'static str,
    /// The form's "What kind of problem" option it fills in (bug.yml).
    pub form: &'static str,
    /// Which files start ticked: crash dumps, the controller check, the
    /// perf log.
    pub dumps: bool,
    pub check: bool,
    pub perf: bool,
    /// A picture of the game's frame.
    pub frame: bool,
}

pub const KINDS: [Kind; 6] = [
    Kind {
        label: "Crash or freeze",
        sub: "It closed, or stopped responding.",
        form: "Crash (the player closed)",
        dumps: true,
        check: false,
        perf: false,
        frame: false,
    },
    Kind {
        label: "Slow or stuttering",
        sub: "Low frame rate, or hitching.",
        form: "Speed or smoothness",
        dumps: false,
        check: false,
        perf: true,
        frame: false,
    },
    Kind {
        label: "Picture",
        sub: "Missing, wrong or flickering.",
        form: "Graphics",
        dumps: false,
        check: false,
        perf: false,
        frame: true,
    },
    Kind {
        label: "Sound",
        sub: "Missing, crackling or late.",
        form: "Sound",
        dumps: false,
        check: false,
        perf: false,
        frame: false,
    },
    Kind {
        label: "Controls or input",
        sub: "Something does nothing, or is late.",
        form: "Controls or input",
        dumps: false,
        check: true,
        perf: false,
        frame: false,
    },
    Kind {
        label: "Something else",
        sub: "Anything not above.",
        form: "Something else",
        dumps: false,
        check: false,
        perf: false,
        frame: false,
    },
];

/// What the player knows about the machine that only it can see: the
/// graphics device, the window and the displays, the audio device, the
/// controllers. The player (`main`) fills it as they come up and refreshes
/// the window's part while the report pages are open.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// "NVIDIA GeForce RTX 3060", the backend ("Vulkan"), the device
    /// type, the driver's name and its version string, the PCI ids.
    pub gpu_name: String,
    pub gpu_backend: String,
    pub gpu_type: String,
    pub gpu_driver: String,
    pub gpu_driver_info: String,
    pub gpu_ids: String,
    /// The present mode chosen, and those on offer.
    pub present: String,
    /// One line per display: name, size, refresh rate, scale, position.
    pub displays: Vec<String>,
    /// The window: size, fullscreen, scale, which display.
    pub window: String,
    /// "name, 48000 Hz, 2 channels, F32, buffer Range { .. }".
    pub audio: String,
    /// One line per controller gilrs sees.
    pub pads: Vec<String>,
    /// How far the axes of a wheel and pedals went, and how each is set up.
    pub axes: Vec<String>,
    /// The player was started with `--game`, and the launcher has been shown.
    pub cli_game: bool,
    /// Which versions made and last wrote the settings file, as read.
    pub settings_made: String,
    pub launcher_seen: bool,
    /// The set last started and what its ROMs were ([`romset::RomSet::sources_text`]).
    pub roms: Option<(String, String)>,
    /// What the running game has been through, and how it paced.
    pub played: Option<Played>,
}

/// What the player knows of the game it is running, for a report: the
/// cheats, the save states, the pacing, and a picture of the frame taken
/// when the report was opened (before the menu covered it).
#[derive(Clone, Debug, Default)]
pub struct Played {
    /// The set this is about, and its title.
    pub game: String,
    pub title: String,
    /// The cheats on now, and every one that has been on this session (labels).
    pub cheats_on: Vec<String>,
    pub cheats_ever: Vec<String>,
    /// The save states loaded this session (file names; `resume.save` is Continue).
    pub states: Vec<String>,
    /// `pacing::Pacing::text`, as of the last refresh.
    pub pacing: String,
    /// `net.txt`: the session's network record, if it is a network game.
    pub net: Option<String>,
    /// The game's frame as a PNG.
    pub frame: Option<Vec<u8>>,
    /// A Model 3 session's kept file (`--kept`), where it is not the data
    /// folder's `model3/SET/SET.kept`.
    pub kept: Option<PathBuf>,
}

static FACTS: Mutex<Facts> = Mutex::new(Facts {
    gpu_name: String::new(),
    gpu_backend: String::new(),
    gpu_type: String::new(),
    gpu_driver: String::new(),
    gpu_driver_info: String::new(),
    gpu_ids: String::new(),
    present: String::new(),
    displays: Vec::new(),
    window: String::new(),
    audio: String::new(),
    pads: Vec::new(),
    axes: Vec::new(),
    cli_game: false,
    settings_made: String::new(),
    launcher_seen: false,
    roms: None,
    played: None,
});

/// True about once a second: the player refreshes the window's facts while
/// the report pages are open.
pub fn due() -> bool {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if l.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1)) {
        *l = Some(std::time::Instant::now());
        return true;
    }
    false
}

/// The facts, to read or fill in.
pub fn facts() -> MutexGuard<'static, Facts> {
    FACTS.lock().unwrap_or_else(|e| e.into_inner())
}

impl Facts {
    /// The graphics card and driver in one line, for the form's field.
    pub fn hardware(&self) -> String {
        if self.gpu_name.is_empty() {
            return String::new();
        }
        let driver = [self.gpu_driver.as_str(), self.gpu_driver_info.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        let mut s = self.gpu_name.clone();
        if !driver.is_empty() {
            s.push_str(&format!(", driver {driver}"));
        }
        if !self.gpu_backend.is_empty() {
            s.push_str(&format!(" ({})", self.gpu_backend));
        }
        s
    }
}

/// The form's "System" option for this machine.
pub fn os_option() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "macOS (Apple silicon)"
        } else {
            "macOS (Intel)"
        }
    } else if cfg!(target_os = "linux") {
        if steam_deck() {
            "Steam Deck"
        } else {
            "Linux"
        }
    } else {
        "Other"
    }
}

/// Running on a Steam Deck: Steam's own variable, or the SteamOS release.
fn steam_deck() -> bool {
    if std::env::var("SteamDeck").is_ok_and(|v| v == "1") {
        return true;
    }
    std::fs::read_to_string("/etc/os-release").is_ok_and(|t| t.lines().any(|l| l.trim() == "VARIANT_ID=steamdeck"))
}

/// How the player was started, as the form's option and the whole story
/// (what was detected, and what can't be told).
pub fn started(f: &Facts) -> (&'static str, String) {
    let env = |k: &str| std::env::var_os(k).is_some();
    let mut notes: Vec<String> = Vec::new();
    let steam = ["SteamAppId", "SteamGameId", "SteamOverlayGameId", "STEAM_COMPAT_DATA_PATH"].iter().any(|k| env(k));
    let option = if env("RECOMPLAUNCHER_DATA") {
        notes.push("RecompLauncher (RECOMPLAUNCHER_DATA is set)".into());
        "RecompLauncher"
    } else if steam {
        notes.push("Steam (its environment variables are set)".into());
        "Steam"
    } else if f.cli_game && !f.launcher_seen {
        notes.push("with --game, no launcher shown".into());
        "A shortcut, or --game from a terminal"
    } else {
        notes.push("reModel's own launcher".into());
        "reModel's own launcher"
    };
    if env("APPIMAGE") {
        notes.push("as an AppImage".into());
    }
    if crate::settings::portable() {
        notes.push("portable (portable.txt)".into());
    }
    if env("FLATPAK_ID") {
        notes.push("in a Flatpak".into());
    }
    notes.push("a terminal or another front end cannot be told from the inside".into());
    (option, notes.join("; "))
}

// ---------------------------------------------------------------- system

/// The machine's memory, bytes, where the platform tells it.
pub fn ram_total() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let t = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb: u64 =
            t.lines().find_map(|l| l.strip_prefix("MemTotal:"))?.trim().trim_end_matches("kB").trim().parse().ok()?;
        return Some(kb * 1024);
    }
    #[cfg(target_os = "macos")]
    // SAFETY: sysctlbyname into a u64 and its length.
    unsafe {
        let mut v: u64 = 0;
        let mut len = std::mem::size_of::<u64>();
        let name = c"hw.memsize";
        if libc::sysctlbyname(name.as_ptr(), (&mut v as *mut u64).cast(), &mut len, std::ptr::null_mut(), 0) == 0 {
            return Some(v);
        }
        return None;
    }
    #[cfg(windows)]
    // SAFETY: GlobalMemoryStatusEx on a struct with its length set.
    unsafe {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 {
            return Some(m.ullTotalPhys);
        }
        return None;
    }
    #[allow(unreachable_code)]
    None
}

/// Which cheats are on, and which were this session.
fn cheats_line(p: &Played) -> String {
    let names = |v: &[String]| v.join(", ");
    if p.cheats_ever.is_empty() && p.cheats_on.is_empty() {
        return "none turned on this session".into();
    }
    let gone: Vec<String> = p.cheats_ever.iter().filter(|c| !p.cheats_on.contains(c)).cloned().collect();
    let mut s =
        if p.cheats_on.is_empty() { "none on now".to_string() } else { format!("on now: {}", names(&p.cheats_on)) };
    if !gone.is_empty() {
        s.push_str(&format!("; turned on earlier and off again: {}", names(&gone)));
    }
    s
}

/// Whether a save state was loaded, or the game continued from one.
fn states_line(p: &Played) -> String {
    if p.states.is_empty() {
        return "none loaded this session (the game ran from power-on)".into();
    }
    let what: Vec<String> = p
        .states
        .iter()
        .map(|n| if n == "resume.save" { "Continue (resume.save)".to_string() } else { n.clone() })
        .collect();
    format!("loaded this session, in order: {}", what.join(", "))
}

/// The session's kind and desktop on Linux ("wayland, Hyprland").
fn session() -> String {
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let mut parts = Vec::new();
    if let Some(s) = get("XDG_SESSION_TYPE") {
        parts.push(s);
    } else if get("WAYLAND_DISPLAY").is_some() {
        parts.push("wayland".into());
    } else if get("DISPLAY").is_some() {
        parts.push("x11".into());
    }
    if let Some(d) = get("XDG_CURRENT_DESKTOP") {
        parts.push(d);
    }
    parts.join(", ")
}

/// The system summary (`system.txt`): everything about the machine and the
/// player's set-up that a report is read with. `game` is the set and title
/// being played, if any; `settings` a line or two on how it is set.
pub fn system_text(game: Option<(&str, &str)>, settings: &str) -> String {
    let f = facts().clone();
    let mut s = String::new();
    let mut line = |k: &str, v: String| s.push_str(&format!("{k:<10}{v}\n"));
    line("reModel", remodel_version::VERSION.to_string());
    line("Game", game.map_or("none (the launcher)".to_string(), |(id, title)| format!("{id} ({title})")));
    if !settings.is_empty() {
        line("Settings", settings.to_string());
    }
    if !f.settings_made.is_empty() {
        line("File", f.settings_made.clone());
    }
    if let Some((id, _)) = game {
        match f.roms.as_ref().filter(|(set, _)| set == id) {
            Some((_, text)) => {
                let mut lines = text.lines();
                line("ROMs", lines.next().unwrap_or_default().to_string());
                for l in lines {
                    line("", l.to_string());
                }
            }
            None => line("ROMs", "not loaded in this run (start the game, then report)".into()),
        }
    }
    if let Some((id, _)) = game {
        match f.played.as_ref().filter(|p| p.game == id) {
            Some(p) => {
                line("Cheats", cheats_line(p));
                line("States", states_line(p));
            }
            None => {
                line("Cheats", "not known (the game is not running in this report)".into());
                line("States", "not known (the game is not running in this report)".into());
            }
        }
    }
    let sess = session();
    line(
        "OS",
        format!("{}{}", crate::log::os_details(), if sess.is_empty() { String::new() } else { format!(", {sess}") }),
    );
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get());
    let cores = crate::log::physical_cores().map_or(String::new(), |c| format!(", {c} cores"));
    line("CPU", format!("{}, {threads} threads{cores}", crate::log::cpu_name()));
    line("RAM", ram_total().map_or("unknown".to_string(), |b| format!("{:.1} GiB", b as f64 / (1u64 << 30) as f64)));
    if f.gpu_name.is_empty() {
        line("GPU", "not started yet".into());
    } else {
        line(
            "GPU",
            format!(
                "{}, {} backend, {}, driver \"{}\" {}, ids {}",
                f.gpu_name, f.gpu_backend, f.gpu_type, f.gpu_driver, f.gpu_driver_info, f.gpu_ids
            ),
        );
    }
    line("Present", if f.present.is_empty() { "unknown".into() } else { f.present.clone() });
    if f.displays.is_empty() {
        line("Display", "unknown".into());
    }
    for d in &f.displays {
        line("Display", d.clone());
    }
    line("Window", if f.window.is_empty() { "unknown".into() } else { f.window.clone() });
    line("Audio", if f.audio.is_empty() { "no output device opened".into() } else { f.audio.clone() });
    if f.pads.is_empty() {
        line("Pads", "none seen".into());
    }
    for p in &f.pads {
        line("Pad", p.clone());
    }
    for a in &f.axes {
        line("Axis", a.clone());
    }
    let (_, how) = started(&f);
    line("Started", how);
    line("Data", format!("{}, {}", crate::settings::data_why().text(), crate::settings::data_dir().display()));
    for k in ["WGPU_BACKEND", "WGPU_POWER_PREF", "RECOMPLAUNCHER_DATA", "REMODEL_DATA"] {
        if let Ok(v) = std::env::var(k) {
            line("Env", format!("{k}={v}"));
        }
    }
    line("User", "~ (home folder and user name are removed from every text file; crash.dmp and hang.dmp, if included, are not redacted)".into());
    s.push('\n');
    s.push_str(&crate::gpustart::report_text());
    s
}

// -------------------------------------------------------------- redaction

/// Replaces the home folder and the user's name with `~` in a text.
pub struct Redactor {
    /// Spellings of the home folder, longest first.
    homes: Vec<String>,
    user: String,
}

impl Redactor {
    pub fn new(home: &str, user: &str) -> Redactor {
        let mut homes: Vec<String> = Vec::new();
        let home = home.trim_end_matches(['/', '\\']);
        if home.len() > 1 {
            let slash = home.replace('\\', "/");
            let back = home.replace('/', "\\");
            let escaped = back.replace('\\', "\\\\");
            for h in [home.to_string(), slash, back, escaped] {
                if !homes.contains(&h) {
                    homes.push(h);
                }
            }
        }
        homes.sort_by_key(|h| std::cmp::Reverse(h.len()));
        // A one- or two-letter name, or root, would hit ordinary words.
        let user = if user.chars().count() < 3 || user == "root" { String::new() } else { user.to_string() };
        Redactor { homes, user }
    }

    /// For the person running the player.
    pub fn current() -> Redactor {
        let home = dirs::home_dir().map(|h| h.to_string_lossy().into_owned()).unwrap_or_default();
        let user = ["USER", "USERNAME", "LOGNAME"]
            .iter()
            .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
            .or_else(|| home.rsplit(['/', '\\']).next().map(str::to_string))
            .unwrap_or_default();
        Redactor::new(&home, &user)
    }

    pub fn apply(&self, text: &str) -> String {
        let mut out = text.to_string();
        for h in &self.homes {
            out = replace_ci(&out, h, "~", false);
        }
        if !self.user.is_empty() {
            out = replace_ci(&out, &self.user, "~", true);
        }
        out
    }

    /// How many places `apply` changes.
    pub fn count(&self, text: &str) -> usize {
        let mut n = 0;
        let mut t = text.to_string();
        for h in &self.homes {
            n += find_all(&t, h, false).len();
            t = replace_ci(&t, h, "~", false);
        }
        if !self.user.is_empty() {
            n += find_all(&t, &self.user, true).len();
        }
        n
    }
}

/// Where `needle` is in `hay`, ignoring ASCII case; with `word`, only where
/// it is not part of a longer word.
fn find_all(hay: &str, needle: &str, word: bool) -> Vec<usize> {
    if needle.is_empty() {
        return Vec::new();
    }
    let (h, n) = (hay.to_ascii_lowercase(), needle.to_ascii_lowercase());
    let bytes = h.as_bytes();
    let alnum = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80;
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = h[from..].find(&n) {
        let at = from + i;
        let end = at + n.len();
        let clear = !word || ((at == 0 || !alnum(bytes[at - 1])) && (end >= bytes.len() || !alnum(bytes[end])));
        if clear {
            out.push(at);
            from = end;
        } else {
            from = at + 1;
            while !h.is_char_boundary(from) {
                from += 1;
            }
        }
    }
    out
}

fn replace_ci(hay: &str, needle: &str, with: &str, word: bool) -> String {
    let hits = find_all(hay, needle, word);
    let mut out = String::with_capacity(hay.len());
    let mut at = 0;
    for i in hits {
        out.push_str(&hay[at..i]);
        out.push_str(with);
        at = i + needle.len();
    }
    out.push_str(&hay[at..]);
    out
}

// -------------------------------------------------------------------- URL

/// `%XX`-encode everything but RFC 3986's unreserved characters.
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The form's URL with `fields` (id, value) filled in. Values are cut to
/// 300 characters and empty ones left out; if the whole is still over
/// [`URL_MAX`] the last fields are dropped, whole.
pub fn issue_url(fields: &[(&str, &str)]) -> String {
    let mut parts: Vec<String> = fields
        .iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(k, v)| {
            let v: String = v.trim().chars().filter(|c| !c.is_control()).take(300).collect();
            format!("{k}={}", encode(&v))
        })
        .collect();
    let build = |p: &[String]| {
        let mut u = format!("{NEW_ISSUE}?template=bug.yml");
        for x in p {
            u.push('&');
            u.push_str(x);
        }
        u
    };
    while build(&parts).len() > URL_MAX && !parts.is_empty() {
        parts.pop();
    }
    build(&parts)
}

/// The URL for this machine and kind.
pub fn issue_url_for(kind: usize, game: Option<&str>) -> String {
    let f = facts().clone();
    let (started, _) = started(&f);
    let hardware = f.hardware();
    issue_url(&[
        ("version", remodel_version::VERSION),
        ("kind", KINDS[kind.min(KINDS.len() - 1)].form),
        ("game", game.unwrap_or("")),
        ("os", os_option()),
        ("hardware", &hardware),
        ("started", started),
    ])
}

// -------------------------------------------------------------------- zip

fn dos_time(t: SystemTime) -> (u16, u16) {
    let secs = t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (y, m, d) = crate::saves::civil_from_days(secs.div_euclid(86_400));
    let r = secs.rem_euclid(86_400);
    let time = (((r / 3600) << 11) | ((r % 3600 / 60) << 5) | ((r % 60) / 2)) as u16;
    let date = (((y - 1980).clamp(0, 127) as u16) << 9) | ((m as u16) << 5) | d as u16;
    (time, date)
}

/// A zip of `entries` (name, bytes), each deflated where that is smaller.
pub fn zip(entries: &[(String, Vec<u8>)], when: SystemTime) -> Vec<u8> {
    let (time, date) = dos_time(when);
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let le16 = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    let le32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    for (name, data) in entries {
        let crc = png::crc32(data);
        let packed = png::zlib::deflate(data);
        let (method, body): (u16, &[u8]) = if packed.len() < data.len() { (8, &packed) } else { (0, data) };
        let at = out.len() as u32;
        // Local header.
        le32(&mut out, 0x0403_4b50);
        le16(&mut out, 20);
        le16(&mut out, 0x0800);
        le16(&mut out, method);
        le16(&mut out, time);
        le16(&mut out, date);
        le32(&mut out, crc);
        le32(&mut out, body.len() as u32);
        le32(&mut out, data.len() as u32);
        le16(&mut out, name.len() as u16);
        le16(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(body);
        // Central directory entry.
        le32(&mut central, 0x0201_4b50);
        le16(&mut central, 20);
        le16(&mut central, 20);
        le16(&mut central, 0x0800);
        le16(&mut central, method);
        le16(&mut central, time);
        le16(&mut central, date);
        le32(&mut central, crc);
        le32(&mut central, body.len() as u32);
        le32(&mut central, data.len() as u32);
        le16(&mut central, name.len() as u16);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le32(&mut central, 0);
        le32(&mut central, at);
        central.extend_from_slice(name.as_bytes());
    }
    let cd_at = out.len() as u32;
    out.extend_from_slice(&central);
    le32(&mut out, 0x0605_4b50);
    le16(&mut out, 0);
    le16(&mut out, 0);
    le16(&mut out, entries.len() as u16);
    le16(&mut out, entries.len() as u16);
    le32(&mut out, central.len() as u32);
    le32(&mut out, cd_at);
    le16(&mut out, 0);
    out
}

// ------------------------------------------------------------------ items

/// One thing the report can hold.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: &'static str,
    pub name: String,
    pub sub: String,
    /// It can be unticked.
    pub optional: bool,
    /// It exists on this machine (an absent one is listed, greyed).
    pub present: bool,
    /// Ticked to begin with, for the kind chosen.
    pub on: bool,
    /// What goes in the zip: (name, bytes), text already redacted.
    pub files: Vec<(String, Vec<u8>)>,
    /// The exact text the View shows.
    pub view: String,
    pub size: usize,
    /// Places the home folder or user name was replaced by `~`.
    pub changed: usize,
}

/// What `gather` reads the items from.
pub struct Gather<'a> {
    pub data: &'a Path,
    /// The set and its title, if a game is running or selected.
    pub game: Option<(&'a str, &'a str)>,
    pub kind: usize,
    /// The game's settings, as lines of text (None: no game).
    pub settings: Option<String>,
    /// The controller check's summary, if it has been run.
    pub check: Option<String>,
    pub system: String,
    /// The pacing summary (`pacing.txt`), if a game is running.
    pub pacing: Option<String>,
    /// The network record (`net.txt`), if the session is a network game.
    pub net: Option<String>,
    /// The game's frame as a PNG, if a game is running.
    pub frame: Option<Vec<u8>>,
}

/// How much of a big log goes in: its last bytes.
const TAIL: usize = 3 << 20;

fn read_tail(path: &Path, max: usize) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() <= max {
        return Some(String::from_utf8_lossy(&bytes).into_owned());
    }
    let cut = bytes.len() - max;
    let text = String::from_utf8_lossy(&bytes[cut..]);
    let text = text.split_once('\n').map_or(&*text, |(_, rest)| rest);
    Some(format!("[the first {cut} bytes of this file are left out]\n{text}"))
}

/// The file this run writes, else the newest `GAME-YYYYMMDD-HHMMSS.log` of
/// `game` in `<data>/perf/` (none without a game).
fn last_perf(data: &Path, game: Option<&str>) -> Option<PathBuf> {
    let game = game?;
    if let Some(p) = crate::perf::file_path().filter(|p| p.is_file()) {
        return Some(p);
    }
    let prefix = format!("{game}-");
    std::fs::read_dir(data.join("perf"))
        .ok()?
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with(&prefix)
                && crate::perf::is_run_log(&n)
                && !n[prefix.len()..].trim_end_matches(".log").contains(|c: char| c.is_alphabetic())
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max()
        .map(|(_, p)| p)
}

fn kb(n: usize) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 10 << 10 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else if n < 10 << 20 {
        format!("{} KB", n >> 10)
    } else {
        format!("{:.1} MB", n as f64 / (1 << 20) as f64)
    }
}

/// A Model 3 set, not a Model 2 game (whose files and logs differ).
fn model3(id: &str) -> bool {
    romset::games::find(id).is_err() && romset::catalogue::model3(id).is_some()
}

/// The game's EEPROM and, if it keeps one, its backup RAM or I/O board
/// record, from its folder in the data folder: binary, as they are. A
/// Model 3 set's are in one file, `model3/SET/SET.kept` (the EEPROM, the
/// backup memory and the clock; an older player's `model3/SET.kept` until
/// the set is played again), or the running session's `--kept`, and go in
/// as it is.
fn game_files_item(data: &Path, id: &str) -> Item {
    let (dir, mut names) = (data.join(id), vec!["eeprom.bin"]);
    let mut kept3 = format!("{id}.kept");
    let dir = if model3(id) {
        let session = facts().played.as_ref().filter(|p| p.game == id).and_then(|p| p.kept.clone());
        let file = session.unwrap_or_else(|| {
            let (now, old) = (crate::m3::launch::kept_file(data, id), data.join("model3").join(&kept3));
            if !now.exists() && old.exists() {
                old
            } else {
                now
            }
        });
        kept3 = file.file_name().map_or(kept3, |n| n.to_string_lossy().into_owned());
        names = vec![kept3.as_str()];
        file.parent().map_or_else(|| data.join("model3"), Path::to_path_buf)
    } else {
        dir
    };
    if let Some(k) = romset::games::find(id).ok().and_then(romset::Kept::of) {
        names.push(k.file());
    }
    let files: Vec<(String, Vec<u8>)> =
        names.iter().filter_map(|n| Some((n.to_string(), std::fs::read(dir.join(n)).ok()?))).collect();
    let present = !files.is_empty();
    let size = files.iter().map(|f| f.1.len()).sum();
    Item {
        id: "nv",
        name: "Saved memory".into(),
        sub: if present { "Test menu, high scores".into() } else { "None saved yet".into() },
        optional: true,
        present,
        on: false,
        view: if present {
            format!(
                "{}\n\nThe settings the game keeps in its test menu (difficulty, credits, link type and so on) and \
                 its high scores, as last saved when the game was left. They are binary and go into the zip as they \
                 are; they hold no paths or names of this machine, so they are not redacted. Leave them out if you \
                 would rather not share your scores.",
                files.iter().map(|f| format!("{}: {}", f.0, kb(f.1.len()))).collect::<Vec<_>>().join("\n")
            )
        } else {
            format!("None of {} in the game's folder yet.", names.join(" or "))
        },
        files,
        size,
        changed: 0,
    }
}

/// The items of a report, in the order the page lists them.
pub fn gather(g: &Gather, redact: &Redactor) -> Vec<Item> {
    let kind = &KINDS[g.kind.min(KINDS.len() - 1)];
    let mut items = Vec::new();
    let text_item = |id: &'static str, name: &str, sub: String, optional: bool, on: bool, text: Option<String>| {
        let present = text.is_some();
        let changed = text.as_deref().map_or(0, |t| redact.count(t));
        let body = text.map(|t| redact.apply(&t)).unwrap_or_default();
        let size = body.len();
        Item {
            id,
            name: name.to_string(),
            sub,
            optional,
            present,
            on: on && present,
            files: if present { vec![(name.to_string(), body.clone().into_bytes())] } else { Vec::new() },
            view: body,
            size,
            changed,
        }
    };
    items.push(text_item("log", "play.log", "This run".into(), false, true, read_tail(&g.data.join("play.log"), TAIL)));
    items.push(text_item(
        "prev",
        "play.prev.log",
        "The run before".into(),
        true,
        true,
        read_tail(&g.data.join("play.prev.log"), TAIL),
    ));
    // The dumps: binary, as they are.
    let dumps: Vec<(String, Vec<u8>)> = ["crash.dmp", "hang.dmp"]
        .iter()
        .filter_map(|n| Some((n.to_string(), std::fs::read(g.data.join(n)).ok()?)))
        .collect();
    let size = dumps.iter().map(|d| d.1.len()).sum();
    let present = !dumps.is_empty();
    items.push(Item {
        id: "dump",
        name: "Crash dump".into(),
        sub: if present { "The last crash or hang".into() } else { "After a crash or hang".into() },
        optional: true,
        present,
        on: present && kind.dumps,
        view: if present {
            format!(
                "{}\n\nThese are binary and go into the zip as they are. A dump holds the call stacks and \
                 thread state of the player's threads (and the stack memory they point to, which can hold paths on \
                 this machine and the user name), but not the whole heap. It is not redacted. Leave it out if you \
                 would rather not share that.",
                dumps.iter().map(|d| format!("{}: {}", d.0, kb(d.1.len()))).collect::<Vec<_>>().join("\n")
            )
        } else {
            format!(
                "No crash.dmp or hang.dmp in {}. The last run ended normally (play.prev.log has an exit line), or \
                 this is not Windows (only Windows writes dumps).",
                redact.apply(&g.data.to_string_lossy())
            )
        },
        files: dumps,
        size,
        changed: 0,
    });
    if let Some((id, _)) = g.game {
        let text = g.settings.clone().map(|s| format!("[{id}]\n{s}"));
        items.push(text_item("set", "settings.txt", "The settings in use".into(), true, true, text));
        items.push(game_files_item(g.data, id));
        items.push(Item {
            id: "frame",
            name: "frame.png".into(),
            sub: "The game's picture".into(),
            optional: true,
            present: g.frame.is_some(),
            on: g.frame.is_some() && kind.frame,
            view: match &g.frame {
                Some(png) => format!(
                    "frame.png: the game's own frame as it was when this report was opened ({}), without the menu \
                     or the bezel. It is a PNG and goes into the zip as it is. It shows what the game was showing, \
                     nothing of the desktop.",
                    kb(png.len())
                ),
                None => "No picture: the game is not running (a report from the launcher), or its frame could not \
                         be drawn."
                    .into(),
            },
            size: g.frame.as_ref().map_or(0, Vec::len),
            files: g.frame.iter().map(|p| ("frame.png".to_string(), p.clone())).collect(),
            changed: 0,
        });
        items.push(text_item("pace", "pacing.txt", "Speed of this run".into(), true, true, g.pacing.clone()));
        if g.net.is_some() {
            items.push(text_item("net", "net.txt", "Network play, no addresses".into(), true, true, g.net.clone()));
        }
        let perf = last_perf(g.data, g.game.map(|g| g.0));
        let perf_name = perf.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
        let text = perf.as_deref().and_then(|p| read_tail(p, TAIL / 2));
        let mut it = text_item(
            "perf",
            "perf.log",
            match &perf_name {
                Some(_) => "The last --perf-log run".into(),
                None => "Made by --perf-log".into(),
            },
            true,
            kind.perf,
            text,
        );
        if let Some(n) = perf_name {
            for f in &mut it.files {
                f.0 = format!("perf/{n}");
            }
        }
        items.push(it);
    }
    items.push(text_item("ctl", "controllers.txt", "Controller check".into(), true, kind.check, g.check.clone()));
    items.push(text_item("sys", "system.txt", "This computer".into(), false, true, Some(g.system.clone())));
    items
}

/// Write the zip of the ticked items into `<data>/reports/`; its path.
pub fn save(data: &Path, game: Option<&str>, items: &[Item], ticked: &[bool]) -> Result<PathBuf, String> {
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    for (it, on) in items.iter().zip(ticked) {
        if *on && it.present {
            entries.extend(it.files.iter().cloned());
        }
    }
    let dir = data.join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let now = SystemTime::now();
    let path = dir.join(format!("report-{}.zip", crate::perf::utc_name(game.unwrap_or("launcher"), now)));
    std::fs::write(&path, zip(&entries, now)).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

// ---------------------------------------------------------------- openers

/// Run `cmd` detached (waited for on a thread of its own, so it leaves no
/// zombie); an error if it can't be started, e.g. no `xdg-open`.
fn launch(mut cmd: std::process::Command) -> std::io::Result<()> {
    use std::process::Stdio;
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    std::thread::Builder::new().name("opener".into()).spawn(move || {
        let _ = child.wait();
    })?;
    Ok(())
}

/// Open `url` in the browser.
pub fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let cmd = {
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    launch(cmd)
}

/// Open the folder `dir` in the file manager.
pub fn open_folder(dir: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let cmd = {
        let mut c = std::process::Command::new("explorer");
        c.arg(dir);
        c
    };
    #[cfg(target_os = "macos")]
    let cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(dir);
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(dir);
        c
    };
    launch(cmd)
}

/// Show `file` in the file manager: its folder, with the file selected
/// where the platform can (Windows, macOS).
pub fn show_file(file: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let cmd = {
        let mut c = std::process::Command::new("explorer");
        use std::os::windows::process::CommandExt;
        // One raw argument: `/select,"C:\a b\f.zip"`; `arg` would quote the whole of it.
        c.raw_arg(format!("/select,\"{}\"", file.display()));
        c
    };
    #[cfg(target_os = "macos")]
    let cmd = {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(file);
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(file.parent().unwrap_or(file));
        c
    };
    launch(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_folder_and_user_name_become_a_tilde() {
        let r = Redactor::new("/home/alice", "alice");
        assert_eq!(
            r.apply("rom: /home/alice/Games/Model 2/vf2.zip\nuser alice logged in, alicecooper too"),
            "rom: ~/Games/Model 2/vf2.zip\nuser ~ logged in, alicecooper too"
        );
        assert_eq!(r.count("/home/alice/x and alice and /HOME/ALICE/y"), 3);
    }

    #[test]
    fn windows_homes_in_every_spelling() {
        let r = Redactor::new("C:\\Users\\Bob Smith", "Bob Smith");
        let t = "C:\\Users\\Bob Smith\\AppData, c:/users/bob smith/x, \"C:\\\\Users\\\\Bob Smith\\\\y\"";
        assert_eq!(r.apply(t), "~\\AppData, ~/x, \"~\\\\y\"");
    }

    #[test]
    fn short_or_root_names_are_left_to_the_paths() {
        let r = Redactor::new("/root", "root");
        assert_eq!(r.apply("/root/x root is the superuser"), "~/x root is the superuser");
        let r = Redactor::new("/home/al", "al");
        assert_eq!(r.apply("/home/al/x al also all"), "~/x al also all");
    }

    #[test]
    fn redaction_leaves_the_rest_alone() {
        let r = Redactor::new("/home/alice", "alice");
        let t = "no personal data here: gpu NVIDIA, 60 Hz";
        assert_eq!(r.apply(t), t);
        assert_eq!(r.count(t), 0);
    }

    #[test]
    fn urls_are_encoded_and_short() {
        let u = issue_url(&[
            ("version", "v0.18.7 (c75f61e)"),
            ("game", ""),
            ("hardware", "RTX 3060, driver 580.95 & more"),
        ]);
        assert_eq!(
            u,
            "https://github.com/asdfgasfhsn/reModel/issues/new?template=bug.yml&version=v0.18.7%20%28c75f61e%29\
             &hardware=RTX%203060%2C%20driver%20580.95%20%26%20more"
        );
        assert!(u.is_ascii());
    }

    #[test]
    fn a_long_url_drops_whole_fields_from_the_end() {
        let long = "é".repeat(300);
        let fields: Vec<(String, String)> = (0..12).map(|i| (format!("f{i}"), long.clone())).collect();
        let refs: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let u = issue_url(&refs);
        assert!(u.len() <= URL_MAX, "{}", u.len());
        assert!(u.contains("f0="));
        assert!(!u.contains("f11="));
        assert!(!u.ends_with('%'), "no cut escape at the end: {}", &u[u.len() - 8..]);
    }

    #[test]
    fn values_are_cut_to_300_characters() {
        let u = issue_url(&[("what", &"x".repeat(1000))]);
        assert_eq!(u.matches('x').count(), 300);
    }

    #[test]
    fn every_kind_fills_in_an_option_the_form_has() {
        let form = include_str!("../../../.github/ISSUE_TEMPLATE/bug.yml").replace("\r\n", "\n");
        let at = form.find("id: kind").expect("the form has a kind field");
        let section = &form[at..form[at..].find("id: game").map_or(form.len(), |e| at + e)];
        for k in &KINDS {
            assert!(section.contains(&format!("- {}\n", k.form)), "{} is not an option of the form", k.form);
        }
        // And each is used once.
        let mut forms: Vec<_> = KINDS.iter().map(|k| k.form).collect();
        forms.sort();
        forms.dedup();
        assert_eq!(forms.len(), KINDS.len());
    }

    #[test]
    fn the_prefilled_fields_are_the_forms_ids() {
        let form = include_str!("../../../.github/ISSUE_TEMPLATE/bug.yml").replace("\r\n", "\n");
        for id in ["version", "kind", "game", "os", "hardware", "started"] {
            assert!(form.contains(&format!("id: {id}\n")), "the form has no field {id}");
        }
        let u = issue_url_for(4, Some("vf2"));
        assert!(u.contains("&kind=Controls%20or%20input") && u.contains("&game=vf2") && u.contains("&version="));
    }

    #[test]
    fn the_kinds_tick_what_helps() {
        assert!(KINDS[0].dumps && !KINDS[0].perf);
        assert!(KINDS[1].perf);
        assert!(KINDS[4].check);
        assert_eq!(KINDS.iter().filter(|k| k.frame).count(), 1, "only Picture ticks the frame");
        assert!(!KINDS[5].dumps && !KINDS[5].check && !KINDS[5].perf);
    }

    #[test]
    fn the_zip_reads_back() {
        let big: Vec<u8> = b"a line of a log\n".iter().cycle().take(40_000).copied().collect();
        let entries = vec![
            ("play.log".to_string(), big.clone()),
            ("perf/x.log".to_string(), b"short".to_vec()),
            ("empty.txt".to_string(), Vec::new()),
        ];
        let bytes = zip(&entries, SystemTime::now());
        assert!(bytes.len() < big.len() / 2, "deflated: {}", bytes.len());
        let z = romset::zip::Zip::parse(bytes).unwrap();
        assert_eq!(z.names().count(), 3);
        for (n, d) in &entries {
            assert_eq!(&z.read(n).unwrap().unwrap(), d, "{n}");
        }
    }

    #[test]
    fn the_report_holds_the_ticked_items_and_redacts_them() {
        let dir = std::env::temp_dir().join(format!("remodel-report-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("play.log"), "rom /home/alice/roms\nexit 0\n").unwrap();
        std::fs::write(dir.join("crash.dmp"), [0u8, 1, 2, 3]).unwrap();
        let g = Gather {
            data: &dir,
            game: Some(("vf2", "Virtua Fighter 2")),
            kind: 0,
            settings: Some("speed = exact".into()),
            check: None,
            system: "reModel v0\nUser ~\n".into(),
            pacing: None,
            net: None,
            frame: None,
        };
        let items = gather(&g, &Redactor::new("/home/alice", "alice"));
        let ids: Vec<_> = items.iter().map(|i| i.id).collect();
        assert_eq!(ids, ["log", "prev", "dump", "set", "nv", "frame", "pace", "perf", "ctl", "sys"]);
        let by = |id| items.iter().find(|i| i.id == id).unwrap();
        assert_eq!(by("log").view, "rom ~/roms\nexit 0\n");
        assert!(by("dump").present && by("dump").on, "a crash ticks the dumps");
        assert!(!by("prev").present && !by("ctl").present);
        assert!(by("set").view.starts_with("[vf2]"));
        let ticked: Vec<bool> = items.iter().map(|i| i.on).collect();
        let path = save(&dir, Some("vf2"), &items, &ticked).unwrap();
        assert!(
            path.starts_with(dir.join("reports"))
                && path.file_name().unwrap().to_string_lossy().starts_with("report-vf2-")
        );
        let z = romset::zip::Zip::open(&path).unwrap();
        let mut names: Vec<&str> = z.names().collect();
        names.sort();
        assert_eq!(names, ["crash.dmp", "play.log", "settings.txt", "system.txt"]);
        assert_eq!(z.read("crash.dmp").unwrap().unwrap(), vec![0, 1, 2, 3]);
        assert_eq!(z.read("play.log").unwrap().unwrap(), b"rom ~/roms\nexit 0\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_system_text_says_which_roms_the_game_ran_from() {
        let text = "srallyc (Sega Rally Championship)\n  2 chips, all known-good; from /r/srallyc.zip\n  a.1  known-good  /r/srallyc.zip:a.1\n";
        facts().roms = Some(("srallyc".into(), text.into()));
        let s = system_text(Some(("srallyc", "Sega Rally Championship")), "");
        assert!(s.contains("ROMs      srallyc (Sega Rally Championship)\n"), "{s}");
        assert!(s.contains("            2 chips, all known-good; from /r/srallyc.zip\n"), "{s}");
        assert!(s.contains("a.1  known-good  /r/srallyc.zip:a.1"), "{s}");
        // Another game than the one loaded: no borrowed ROM lines.
        let other = system_text(Some(("daytona", "Daytona USA")), "");
        assert!(other.contains("ROMs      not loaded in this run") && !other.contains("srallyc.zip"), "{other}");
        assert!(!system_text(None, "").contains("ROMs"));
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("remodel-report-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn game_gather<'a>(dir: &'a Path, kind: usize) -> Gather<'a> {
        Gather {
            data: dir,
            game: Some(("vf2", "Virtua Fighter 2")),
            kind,
            settings: Some("x".into()),
            check: None,
            system: "s".into(),
            pacing: None,
            net: None,
            frame: None,
        }
    }

    #[test]
    fn the_games_own_settings_are_attached_as_they_are_and_never_ticked() {
        let dir = scratch("nv");
        let r = Redactor::new("/home/alice", "alice");
        let none = gather(&game_gather(&dir, 0), &r);
        let nv = none.iter().find(|i| i.id == "nv").unwrap();
        assert!(!nv.present && !nv.on && nv.files.is_empty(), "nothing saved: listed, greyed");
        std::fs::create_dir_all(dir.join("vf2")).unwrap();
        // Bytes that look like a path stay as they are: binary is not redacted.
        let eeprom = b"/home/alice\x00\x01\x02".to_vec();
        std::fs::write(dir.join("vf2/eeprom.bin"), &eeprom).unwrap();
        let kept = romset::games::find("vf2").ok().and_then(romset::Kept::of).expect("vf2 keeps a second file");
        std::fs::write(dir.join("vf2").join(kept.file()), [9u8; 4]).unwrap();
        for kind in 0..KINDS.len() {
            let items = gather(&game_gather(&dir, kind), &r);
            let nv = items.iter().find(|i| i.id == "nv").unwrap();
            assert!(nv.present && nv.optional && !nv.on, "kind {kind}: unticked by default");
            assert!(nv.sub.contains("Test menu") && nv.sub.contains("high scores"), "{}", nv.sub);
            assert_eq!(nv.changed, 0);
        }
        let items = gather(&game_gather(&dir, 0), &r);
        let nv = items.iter().find(|i| i.id == "nv").unwrap();
        assert_eq!(nv.files[0], ("eeprom.bin".to_string(), eeprom.clone()));
        assert_eq!(nv.files[1], (kept.file().to_string(), vec![9u8; 4]));
        assert_eq!(nv.size, eeprom.len() + 4);
        // Only with a game.
        let g = Gather { game: None, ..game_gather(&dir, 0) };
        assert!(gather(&g, &r).iter().all(|i| i.id != "nv"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_games_frame_is_a_picture_ticked_for_the_picture_kind() {
        let dir = scratch("frame");
        let r = Redactor::new("/home/alice", "alice");
        let png = png::encode_rgb(2, 2, &[7u8; 12]);
        for (kind, k) in KINDS.iter().enumerate() {
            let g = Gather { frame: Some(png.clone()), ..game_gather(&dir, kind) };
            let items = gather(&g, &r);
            let f = items.iter().find(|i| i.id == "frame").unwrap();
            assert!(f.present && f.optional, "kind {kind}");
            assert_eq!(f.on, k.frame);
            assert_eq!(f.on, kind == 2, "only the Picture kind ticks it");
            assert_eq!(f.files, vec![("frame.png".to_string(), png.clone())]);
            assert!(f.sub.contains("game's picture"), "{}", f.sub);
        }
        let none = gather(&game_gather(&dir, 2), &r);
        let f = none.iter().find(|i| i.id == "frame").unwrap();
        assert!(!f.present && !f.on && f.files.is_empty());
        // It reads back out of the zip as the same image.
        let g = Gather { frame: Some(png.clone()), ..game_gather(&dir, 2) };
        let items = gather(&g, &r);
        let ticked: Vec<bool> = items.iter().map(|i| i.on).collect();
        let path = save(&dir, Some("vf2"), &items, &ticked).unwrap();
        let z = romset::zip::Zip::open(&path).unwrap();
        assert_eq!(z.read("frame.png").unwrap().unwrap(), png);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_pacing_summary_is_a_redacted_text_file_with_a_game() {
        let dir = scratch("pace");
        let r = Redactor::new("/home/alice", "alice");
        let text = "Session      5 min 00 s since the game started\nAudio        0 underruns /home/alice\n";
        let g = Gather { pacing: Some(text.into()), ..game_gather(&dir, 1) };
        let items = gather(&g, &r);
        let p = items.iter().find(|i| i.id == "pace").unwrap();
        assert!(p.present && p.on && p.optional);
        assert_eq!(p.name, "pacing.txt");
        assert!(p.view.contains("5 min 00 s") && p.view.contains("~") && !p.view.contains("alice"), "{}", p.view);
        assert_eq!(p.changed, 1);
        assert_eq!(p.files[0].0, "pacing.txt");
        let none = gather(&game_gather(&dir, 1), &r);
        assert!(!none.iter().find(|i| i.id == "pace").unwrap().present);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A Model 3 set's report: its kept file (EEPROM, backup memory,
    /// clock) as its own settings, and its last perf log.
    #[test]
    fn a_model_3_sets_report_has_its_kept_file_and_its_perf_log() {
        let dir = scratch("m3");
        let r = Redactor::new("/home/alice", "alice");
        let g = Gather {
            game: Some(("vf3a", "Virtua Fighter 3")),
            pacing: Some("ran 60 frames".into()),
            ..game_gather(&dir, 1)
        };
        let items = gather(&g, &r);
        let nv = items.iter().find(|i| i.id == "nv").unwrap();
        assert!(!nv.present && nv.view.contains("vf3a.kept"), "{}", nv.view);
        // An older player's, loose in `model3/`, until the set is played again.
        std::fs::create_dir_all(dir.join("model3/vf3a")).unwrap();
        std::fs::write(dir.join("model3/vf3a.kept"), [7u8; 16]).unwrap();
        let items = gather(&g, &r);
        let nv = items.iter().find(|i| i.id == "nv").unwrap();
        assert_eq!(nv.files, [("vf3a.kept".to_string(), vec![7u8; 16])]);
        // In the set's folder.
        std::fs::write(dir.join("model3/vf3a/vf3a.kept"), [8u8; 16]).unwrap();
        let items = gather(&g, &r);
        let nv = items.iter().find(|i| i.id == "nv").unwrap();
        assert_eq!(nv.files, [("vf3a.kept".to_string(), vec![8u8; 16])]);
        let perf = items.iter().find(|i| i.id == "perf").unwrap();
        assert!(!perf.present && perf.sub.contains("--perf-log"), "{}", perf.sub);
        std::fs::create_dir_all(dir.join("perf")).unwrap();
        std::fs::write(dir.join("perf/vf3a-20270101-010203.log"), "a line\n").unwrap();
        let items = gather(&g, &r);
        assert!(items.iter().find(|i| i.id == "perf").unwrap().present);
        assert!(items.iter().find(|i| i.id == "pace").unwrap().present);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_system_text_says_which_cheats_and_states_the_session_had() {
        let played = |cheats_on: &[&str], ever: &[&str], states: &[&str]| Played {
            game: "vf2".into(),
            cheats_on: cheats_on.iter().map(|s| s.to_string()).collect(),
            cheats_ever: ever.iter().map(|s| s.to_string()).collect(),
            states: states.iter().map(|s| s.to_string()).collect(),
            ..Played::default()
        };
        let text = |p: Option<Played>| {
            facts().played = p;
            system_text(Some(("vf2", "Virtua Fighter 2")), "")
        };
        let s = text(Some(played(&[], &[], &[])));
        assert!(s.contains("Cheats    none turned on this session\n"), "{s}");
        assert!(s.contains("States    none loaded this session"), "{s}");
        let s = text(Some(played(
            &["Free credits"],
            &["Free credits", "Time never runs out"],
            &["resume.save", "slot2.save"],
        )));
        assert!(
            s.contains("Cheats    on now: Free credits; turned on earlier and off again: Time never runs out\n"),
            "{s}"
        );
        assert!(s.contains("States    loaded this session, in order: Continue (resume.save), slot2.save\n"), "{s}");
        let s = text(Some(played(&[], &["Free credits"], &[])));
        assert!(s.contains("Cheats    none on now; turned on earlier and off again: Free credits\n"), "{s}");
        // Another game, or none running: not guessed.
        let mut other = played(&["Free credits"], &["Free credits"], &["quick.save"]);
        other.game = "daytona".into();
        let s = text(Some(other));
        assert!(s.contains("Cheats    not known") && !s.contains("quick.save"), "{s}");
        // The launcher's report has neither line.
        facts().played = None;
        let s = system_text(None, "");
        assert!(!s.contains("Cheats") && !s.contains("States"), "{s}");
    }

    #[test]
    fn the_launcher_report_has_no_game_files() {
        let dir = std::env::temp_dir().join(format!("remodel-report-test2-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let g = Gather {
            data: &dir,
            game: None,
            kind: 5,
            settings: None,
            check: None,
            system: "x".into(),
            pacing: Some("p".into()),
            net: None,
            frame: Some(vec![1]),
        };
        let ids: Vec<_> = gather(&g, &Redactor::new("/h/u", "uu")).iter().map(|i| i.id).collect();
        assert_eq!(ids, ["log", "prev", "dump", "ctl", "sys"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
