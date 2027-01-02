//! `--perf-log`: what the game's thread was doing when it ran slow. Each
//! redraw whose emulation took longer than its frames' share of real time
//! prints a `slow` line with what the JITs did in it (blocks installed and
//! the time installing them, which is on this thread; code run on the
//! interpreter because no translation was ready; translations dropped or
//! thrown away; jobs waiting on the workers), so a slowdown can be told
//! apart as the JIT's or not. Leaving the game prints a `frame times`
//! summary like the CLI's `run` and `bench`.
//!
//! It also times the redraws themselves ([`spans`]): each one that comes
//! more than one and a half refreshes after the one before prints a `gap`
//! line saying where the time went (the surface's wait for a texture, the
//! present, drawing, the event loop, emulation, the geometrizer), and
//! leaving the game a `redraw gaps` summary, so a stutter with a fast
//! emulation can be told apart as the display's, the draw thread's or the
//! event loop's.
//!
//! All of that is counted whether or not `--perf-log` is on ([`PerfLog::new`]
//! with `log` false prints nothing): Report a problem puts the worst of the
//! late redraws in `pacing.txt` ([`PerfLog::late_text`]), so a report of a
//! hitch says where its time went. What is kept is bounded.

use std::time::{Duration, Instant};

/// When the player started, for [`stamp`].
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// The elapsed-time prefix of a `--perf-log` line (`[  123.4s] `), so a
/// stall can be matched to what the player was doing then. The loggers of
/// the profiling lines (`slow`, `gap`, `long draw`, `status`, `underrun`,
/// ...) put it first.
pub fn stamp() -> String {
    stamp_of(START.get_or_init(Instant::now).elapsed())
}

/// [`stamp`] for a moment that has passed.
fn stamp_at(t: Instant) -> String {
    stamp_of(since_start(t))
}

/// From the player's start to `t`.
fn since_start(t: Instant) -> Duration {
    t.saturating_duration_since(*START.get_or_init(Instant::now))
}

fn stamp_of(t: Duration) -> String {
    format!("[{:7.1}s] ", t.as_secs_f64())
}

/// Start the clock of [`stamp`] (the first stamp does it too).
pub fn start_clock() {
    START.get_or_init(Instant::now);
}

/// The file `--perf-log` also writes its lines to (`open_file`).
static FILE: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);

/// Where the perf lines are being written, if to a file.
static PATH: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

pub fn file_path() -> Option<std::path::PathBuf> {
    PATH.lock().ok()?.clone()
}

/// Print a `--perf-log` line, and write it to the log file if one is open.
/// Every line of the report goes through here, so the file holds just
/// those lines (the session's `play.log` has everything else).
pub fn emit(line: &str) {
    println!("{line}");
    if let Ok(mut f) = FILE.lock() {
        if let Some(f) = f.as_mut() {
            use std::io::Write;
            let _ = writeln!(f, "{line}");
        }
    }
}

/// The window's setup lines (`surface`, `present`, `gpu time`), printed
/// once at startup, before a game opens its file: each file starts with them.
static SETUP: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Print a setup line (`emit`), kept for the head of every perf file.
pub fn emit_setup(line: &str) {
    emit(line);
    if let Ok(mut v) = SETUP.lock() {
        if v.len() < 32 {
            v.push(line.to_string());
        }
    }
}

/// Start writing the perf lines to `path` (made, with its folder, if need
/// be; replaced if there), the setup lines first. Err if it can't be created.
pub fn open_file(path: &std::path::Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::File::create(path)?;
    for line in SETUP.lock().map(|v| v.clone()).unwrap_or_default() {
        use std::io::Write;
        writeln!(f, "{line}")?;
    }
    *FILE.lock().unwrap() = Some(f);
    *PATH.lock().unwrap() = Some(path.to_path_buf());
    Ok(())
}

/// Start a game's log: its file (`file`, else a new one of the game's in
/// `<data>/perf/`), and the report's header: what the machine and settings
/// are, with no names, paths or other personal data.
pub fn start(set: &str, file: Option<std::path::PathBuf>, v: &crate::settings::GameSettings) {
    let path = file.unwrap_or_else(|| default_path(&crate::settings::data_dir().join("perf"), set, 20));
    match open_file(&path) {
        Ok(()) => println!("perf log      {}", path.display()),
        Err(e) => eprintln!("perf log      {}: {e}; printing only", path.display()),
    }
    let keys = ["preset", "exact", "run_ahead", "smooth", "aa", "temporal", "render", "depth", "shading"];
    emit(&format!(
        "machine       reModel {}; {}; {}; settings: {}",
        remodel_version::VERSION,
        crate::log::os_details(),
        crate::log::host(),
        keys.iter().map(|k| format!("{k} {}", v.get(k))).collect::<Vec<_>>().join(", "),
    ));
    if let Some(c) = crate::log::physical_cores() {
        emit(&format!("machine       {c} physical cores"));
    }
}

/// The `pipelines` line: the GPU pipelines built since the player started
/// (the last 128), and how many of them a draw had to wait for.
pub fn pipelines_text() -> String {
    let all = gpu::pipes::since(*START.get_or_init(Instant::now));
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let sum = |ahead: bool| -> (usize, Duration) {
        let v = all.iter().filter(|b| b.ahead == ahead);
        v.fold((0, Duration::ZERO), |(n, d), b| (n + 1, d + b.took))
    };
    let (drawing, ahead) = (sum(false), sum(true));
    let longest = all.iter().max_by_key(|b| b.took);
    format!(
        "{}pipelines     {} built while drawing or opening the window, {:.1} ms; {} ahead on their own thread, {:.1} ms{}",
        stamp(),
        drawing.0,
        ms(drawing.1),
        ahead.0,
        ms(ahead.1),
        longest.map_or(String::new(), |b| format!("; longest {:.1} ms ({})", ms(b.took), b.what))
    )
}

/// `GAME-YYYYMMDD-HHMMSS` for `t` (UTC): a name for a run's files.
pub fn utc_name(game: &str, t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (y, m, d) = crate::saves::civil_from_days(secs.div_euclid(86_400));
    let r = secs.rem_euclid(86_400);
    format!("{game}-{y:04}{m:02}{d:02}-{:02}{:02}{:02}", r / 3600, r % 3600 / 60, r % 60)
}

/// `YYYY-MM-DDTHH:MM:SSZ` for `t` (UTC).
pub fn utc_iso(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (y, m, d) = crate::saves::civil_from_days(secs.div_euclid(86_400));
    let r = secs.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", r / 3600, r % 3600 / 60, r % 60)
}

/// The default perf log of a run of `game` now: `<dir>/GAME-YYYYMMDD-HHMMSS.log`,
/// the oldest beyond the last `keep` in `dir` removed first.
pub fn default_path(dir: &std::path::Path, game: &str, keep: usize) -> std::path::PathBuf {
    let mut old: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| is_run_log(&e.file_name().to_string_lossy()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    old.sort();
    // Room for the one about to be made.
    let excess = (old.len() + 1).saturating_sub(keep);
    for (_, p) in old.into_iter().take(excess) {
        let _ = std::fs::remove_file(p);
    }
    let base = utc_name(game, std::time::SystemTime::now());
    let mut path = dir.join(format!("{base}.log"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base}-{n}.log"));
        n += 1;
    }
    path
}

/// Whether a file name is one `default_path` makes:
/// `GAME-YYYYMMDD-HHMMSS.log`, with an optional `-N` before the extension.
pub fn is_run_log(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".log") else { return false };
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    let stem = match stem.rsplit_once('-') {
        // A `-N` suffix, unless that is the time itself.
        Some((head, tail)) if !digits(tail, 6) && tail.bytes().all(|b| b.is_ascii_digit()) && !tail.is_empty() => head,
        _ => stem,
    };
    let mut it = stem.rsplitn(3, '-');
    let (time, date, game) = (it.next(), it.next(), it.next());
    matches!((game, date, time), (Some(g), Some(d), Some(t)) if !g.is_empty() && digits(d, 8) && digits(t, 6))
}

/// The JITs' counters at one point, to take differences of.
#[derive(Clone, Copy, Default)]
struct Snapshot {
    /// i960: blocks installed, host time installing them (this thread),
    /// instructions interpreted outside blocks, blocks dropped because
    /// their code changed, finished translations thrown away.
    blocks: u64,
    link: Duration,
    interpreted: u64,
    dropped: u64,
    discarded: u64,
    /// The copro JITs, summed: blocks, words interpreted outside blocks,
    /// translations thrown away.
    copro_blocks: u64,
    copro_interpreted: u64,
    copro_discarded: u64,
}

/// What a board has counted so far, as [`PerfLog`] reads it: a Model 2
/// machine's (`From`), or only the frames run by a board on threads of its own.
#[derive(Clone, Copy, Default)]
pub struct Counts {
    /// The board's frame now.
    pub frames: u64,
    /// The geometrizer's waits in emulation.
    geo_waited: Duration,
    jit: Snapshot,
    /// Whether the JIT is on (None: the board counts nothing of it here).
    jit_on: Option<bool>,
}

impl Counts {
    pub fn frames(frames: u64) -> Self {
        Counts { frames, ..Counts::default() }
    }
}

impl From<&model2::Machine> for Counts {
    fn from(m: &model2::Machine) -> Self {
        Counts { frames: m.frames, geo_waited: m.bus.geo.waited, jit: Snapshot::of(m), jit_on: Some(m.jit_on()) }
    }
}

impl Snapshot {
    fn of(m: &model2::Machine) -> Self {
        let mut s = Snapshot::default();
        if let Some(j) = m.jit_stats() {
            (s.blocks, s.link, s.interpreted, s.dropped, s.discarded) =
                (j.blocks, j.link, j.interpreted, j.dropped, j.discarded);
        }
        for (_, c, _) in m.copro_jit_stats() {
            s.copro_blocks += c.blocks;
            s.copro_interpreted += c.interpreted;
            s.copro_discarded += c.discarded;
        }
        s
    }
}

pub struct PerfLog {
    /// The game's set, at the start of every line (games started from the
    /// launcher one after another share the terminal).
    set: &'static str,
    last: Snapshot,
    /// Host milliseconds of emulation per frame, a redraw's time shared
    /// among its frames.
    frames: Vec<f32>,
    slow: u32,
    gaps: Gaps,
    /// `--perf-log`: print the lines, and keep every frame's time for the
    /// summary.
    log: bool,
    /// The frames emulated over their budget (a redraw's together), the
    /// slowest.
    slow_worst: Vec<SlowFrame>,
    /// Blocks translated and the time installing them since the last
    /// hand-over, for the gap it may be.
    installed: (u64, Duration),
    /// The board's frames a second, which a frame's due time is from.
    fps: f64,
}

/// How many of the worst redraws and of the slowest frames are kept.
const KEPT: usize = 12;

/// A redraw whose frames took longer to emulate than they last.
struct SlowFrame {
    per: Duration,
    frame: u64,
    at: Duration,
    blocks: u64,
    install: Duration,
    interpreted: u64,
}

impl PerfLog {
    /// `log`: `--perf-log`, print; otherwise only keep what
    /// [`PerfLog::late_text`] says.
    pub fn new(set: &'static str, board: impl Into<Counts>, fps: f64, log: bool) -> Self {
        spans::start();
        let m = board.into();
        let gaps = Gaps { geo_waited: m.geo_waited, ..Gaps::default() };
        PerfLog {
            set,
            last: m.jit,
            frames: Vec::new(),
            slow: 0,
            gaps,
            log,
            slow_worst: Vec::new(),
            installed: Default::default(),
            fps,
        }
    }

    /// Whether the lines are printed.
    pub fn logs(&self) -> bool {
        self.log
    }

    /// One redraw: `ran` frames emulated in `emulate`, `queued` the audio
    /// waiting to play (seconds) if there is sound.
    pub fn redraw(&mut self, board: impl Into<Counts>, ran: u32, emulate: Duration, queued: Option<f64>) {
        let m = board.into();
        // The geometrizer's waits in it (for its worker, from the frames'
        // ends): the geometrizer's time, not emulation's.
        self.gaps.geo_emulating += m.geo_waited.saturating_sub(self.gaps.geo_waited);
        self.gaps.geo_waited = m.geo_waited;
        if ran == 0 {
            return;
        }
        let now = m.jit;
        let ms = emulate.as_secs_f64() * 1000.0;
        let per = ms / ran as f64;
        if self.log {
            self.frames.extend(std::iter::repeat_n(per as f32, ran as usize));
        }
        let budget = 1000.0 / self.fps;
        let d = |a: u64, b: u64| a.saturating_sub(b);
        let (l, n) = (self.last, now);
        let blocks = d(n.blocks, l.blocks) + d(n.copro_blocks, l.copro_blocks);
        let install = n.link.saturating_sub(l.link);
        self.installed.0 += blocks;
        self.installed.1 += install;
        if per > budget {
            self.slow += 1;
            self.slow_worst.push(SlowFrame {
                per: emulate / ran,
                frame: m.frames,
                at: since_start(Instant::now()),
                blocks,
                install,
                interpreted: d(n.interpreted, l.interpreted),
            });
            self.slow_worst.sort_by_key(|s| std::cmp::Reverse(s.per));
            self.slow_worst.truncate(KEPT);
        }
        if per > budget && self.log {
            let jit = match m.jit_on {
                None => String::new(),
                Some(false) => "; no JIT".to_string(),
                Some(true) => format!(
                    "; i960 JIT: +{} blocks ({:.2} ms installing), {} instructions interpreted, {} dropped, {} thrown away; \
                     copro JITs: +{} blocks, {} words interpreted, {} thrown away; {} jobs on the workers",
                    d(n.blocks, l.blocks),
                    (n.link.saturating_sub(l.link)).as_secs_f64() * 1000.0,
                    d(n.interpreted, l.interpreted),
                    d(n.dropped, l.dropped),
                    d(n.discarded, l.discarded),
                    d(n.copro_blocks, l.copro_blocks),
                    d(n.copro_interpreted, l.copro_interpreted),
                    d(n.copro_discarded, l.copro_discarded),
                    model2::jit::busy(),
                ),
            };
            let audio = queued.map_or(String::new(), |q| format!("; audio {:.0} ms queued", q * 1000.0));
            emit(&format!(
                "{}slow          {} frame {}: {ran} frames in {ms:.1} ms ({per:.1} ms each, {budget:.1} due){jit}{audio}",
                stamp(),
                self.set,
                m.frames
            ));
        }
        self.last = now;
    }

    /// A redraw was handed to drawing (`refresh`: the display's period,
    /// or the game's frame period if not known; `inline`: drawn on this
    /// thread, `--no-overlap`): a `gap` line if it came late.
    ///
    /// With variable refresh (`vrr`) a redraw is expected once a game frame
    /// (`frame`), not once a refresh: the gap is judged against that, and
    /// counted in game frames.
    pub fn submitted(
        &mut self,
        board: impl Into<Counts>,
        refresh: Duration,
        frame: Duration,
        vrr: bool,
        inline: bool,
        context: &str,
    ) {
        let m = board.into();
        let now = Instant::now();
        spans::set_refresh(refresh);
        let spans = spans::take();
        let g = &mut self.gaps;
        g.vrr = vrr;
        let geo = std::mem::take(&mut g.geo_emulating);
        let installed = std::mem::take(&mut self.installed);
        let planned = g.idle.take();
        let Some(prev) = g.last.replace(now) else {
            spans::take_long(now);
            return;
        };
        g.redraws += 1;
        // A redraw the event loop waited for on purpose (the menu's heartbeat)
        // starts counting at the time it was due, not at the last hand-over.
        let began = spans.iter().filter(|s| s.kind == Kind::RedrawStart).map(|s| s.a).max();
        let prev = counted_from(prev, planned, began, now);
        let gap = now - prev;
        let long = spans::take_long(prev);
        if gap <= gap_limit(refresh, frame, vrr) {
            return;
        }
        // What a gap is counted in: refreshes, or game frames with variable refresh.
        let unit = if vrr { frame } else { refresh };
        // Each span is logged as it ends, so all of those that overlap the
        // gap are here (the redraw before's start, logged with the gap
        // before, is taken to be at its start).
        let all = spans;
        let t = attribute(&all, prev, now, inline, geo);
        g.count += 1;
        g.worst = g.worst.max(gap);
        for (sum, v) in g.time.iter_mut().zip(t) {
            *sum += v;
        }
        let cause = cause(&t);
        g.by_cause[cause] += 1;
        let r = gap.as_secs_f64() / unit.as_secs_f64();
        g.buckets[[2.0, 3.0, 5.0, 10.0].iter().take_while(|&&b| r >= b).count()] += 1;
        let pipelines = gpu::pipes::since(prev).into_iter().filter(|b| !b.ahead);
        g.note_worst(Late {
            gap,
            frame: m.frames,
            cause,
            context: context.to_string(),
            at: since_start(now),
            time: t,
            gpu: crate::gputime::near(prev).and_then(|(v, inside)| inside.then_some(v)),
            blocks: installed.0,
            install: installed.1,
            pipelines: pipelines.fold((0, Duration::ZERO), |(n, d), b| (n + 1, d + b.took)),
        });
        for s in &all {
            match s.kind {
                Kind::RedrawStart => g.qos_main = s.qos,
                // Drawn inline, the surface's wait is on the game's thread.
                Kind::Surface if !inline => g.qos_draw = s.qos,
                _ => {}
            }
        }
        if !self.log {
            return;
        }
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let mut parts: Vec<String> =
            CAUSES.iter().zip(t).filter(|(_, v)| ms(*v) >= 0.05).map(|(c, v)| format!("{c} {:.1}", ms(v))).collect();
        // The GPU's own time (`--perf-log` with timestamp queries): of the
        // frames drawn in the gap if their results are in, else the last
        // one measured.
        match crate::gputime::near(prev) {
            Some((v, true)) => parts.push(format!("gpu {v:.1}")),
            Some((v, false)) => parts.push(format!("gpu {v:.1} (the last frames measured)")),
            None => {}
        }
        emit(&format!(
            "{}gap           {} frame {}: redraw {:.1} ms after the last ({:.1} {}); ms: {}; mostly {}; while: {}",
            stamp(),
            self.set,
            m.frames,
            ms(gap),
            gap.as_secs_f64() / unit.as_secs_f64(),
            if vrr { "game frames" } else { "refreshes" },
            parts.join(", "),
            CAUSES[cause],
            context,
        ));
        // The draws in it that ran long: what delayed this redraw.
        for l in long {
            emit(&format!("{}{}", stamp_at(l.at), l.line));
        }
    }

    /// The event loop is waiting on purpose until `until` (the menu's
    /// heartbeat, an idle launcher), or not (None): the next redraw's gap
    /// counts from then.
    pub fn idling(&mut self, until: Option<Instant>) {
        self.gaps.idle = until;
    }

    /// Redraws that aren't the game's (photo mode): the next one handed
    /// over starts timing again.
    pub fn pause(&mut self) {
        self.gaps.last = None;
        self.gaps.idle = None;
        spans::take();
    }

    /// The `redraw gaps` line: how many came late, and what took the time.
    pub fn gaps_summary(&self) -> String {
        let g = &self.gaps;
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let mut out = format!(
            "{}redraw gaps   {}: {} of {} redraws came {}",
            stamp(),
            self.set,
            g.count,
            g.redraws,
            if g.vrr { "over a game frame and a refresh, plus a quarter, late" } else { "over 1.5 refreshes late" }
        );
        if g.count > 0 {
            let causes: Vec<String> =
                CAUSES.iter().zip(g.by_cause).filter(|(_, n)| *n > 0).map(|(c, n)| format!("{c} {n}")).collect();
            let time: Vec<String> = CAUSES
                .iter()
                .zip(g.time)
                .map(|(c, v)| (c, ms(v) / g.count as f64))
                .filter(|(_, v)| *v >= 0.05)
                .map(|(c, v)| format!("{c} {v:.1}"))
                .collect();
            out += &format!(
                ", worst {:.1} ms; mostly: {}; ms in each: {}",
                ms(g.worst),
                causes.join(", "),
                time.join(", ")
            );
        }
        if g.count > 0 {
            let b = g.buckets;
            out += &format!(
                "\n                         gaps by size ({}): 1.5-2: {}, 2-3: {}, 3-5: {}, 5-10: {}, over 10: {}",
                if g.vrr { "game frames" } else { "refreshes" },
                b[0],
                b[1],
                b[2],
                b[3],
                b[4]
            );
            for l in g.worst_list.iter().take(5) {
                out += &format!(
                    "\n                         worst: {:.1} ms at frame {}, mostly {}, while {}",
                    ms(l.gap),
                    l.frame,
                    CAUSES[l.cause],
                    l.context
                );
            }
        }
        if let Some(main) = qos_name(g.qos_main) {
            out += &format!("; QoS: game's thread {main}");
            if let Some(draw) = qos_name(g.qos_draw) {
                out += &format!(", draw thread {draw}");
            }
        }
        out
    }

    /// For `pacing.txt`: how many redraws came late and why, the worst of
    /// them with what each spent its time on, and the slowest frames.
    pub fn late_text(&self) -> String {
        let g = &self.gaps;
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let mut s = format!(
            "Late         {} of {} redraws came {}\n",
            g.count,
            g.redraws,
            if g.vrr { "over a game frame and a refresh, plus a quarter, late" } else { "over 1.5 refreshes late" }
        );
        if g.count > 0 {
            let causes: Vec<String> =
                CAUSES.iter().zip(g.by_cause).filter(|(_, n)| *n > 0).map(|(c, n)| format!("{c} {n}")).collect();
            s += &format!("  mostly     {}\n", causes.join(", "));
            let b = g.buckets;
            s += &format!(
                "  by size    1.5-2 refreshes: {}, 2-3: {}, 3-5: {}, 5-10: {}, over 10: {}\n",
                b[0], b[1], b[2], b[3], b[4]
            );
            s += "The worst (time since the player started, the gap, where its ms went):\n";
        }
        for l in &g.worst_list {
            let time: Vec<String> = CAUSES
                .iter()
                .zip(l.time)
                .filter(|(_, v)| ms(*v) >= 0.5)
                .map(|(c, v)| format!("{c} {:.1}", ms(v)))
                .collect();
            s += &format!(
                "  {:>8.1} s  frame {:<7} {:6.1} ms  {}",
                l.at.as_secs_f64(),
                l.frame,
                ms(l.gap),
                time.join(", ")
            );
            if l.pipelines.0 > 0 {
                s += &format!("; {} GPU pipelines built, {:.1} ms", l.pipelines.0, ms(l.pipelines.1));
            }
            if l.blocks > 0 {
                s += &format!("; {} blocks of code translated, {:.1} ms installing", l.blocks, ms(l.install));
            }
            if let Some(v) = l.gpu {
                s += &format!("; GPU {v:.1} ms");
            }
            s += &format!("; {}\n", l.context);
        }
        if !self.slow_worst.is_empty() {
            s += "The slowest frames to emulate (ms each):\n";
        }
        for f in &self.slow_worst {
            s += &format!(
                "  {:>8.1} s  frame {:<7} {:6.1} ms  {} blocks of code translated, {:.1} ms installing; {} instructions interpreted\n",
                f.at.as_secs_f64(),
                f.frame,
                ms(f.per),
                f.blocks,
                ms(f.install),
                f.interpreted
            );
        }
        s
    }

    /// The end of a game's log: its summaries, and where the file is.
    pub fn finish(&self) {
        if !self.log {
            return;
        }
        emit(&self.summary());
        emit(&self.gaps_summary());
        emit(&pipelines_text());
        if let Some(path) = file_path() {
            println!("perf log      {}", path.display());
        }
    }

    /// The `frame times` line: host milliseconds of emulation per frame.
    pub fn summary(&self) -> String {
        let mut v = self.frames.clone();
        if v.is_empty() {
            return format!("{}frame times   {}: no frames", stamp(), self.set);
        }
        v.sort_by(f32::total_cmp);
        let at = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
        let over = |ms: f32| v.iter().filter(|&&x| x > ms).count();
        format!(
            "{}frame times   {}: {} frames emulated, ms: median {:.2}, p99 {:.2}, p99.9 {:.2}, worst {:.1}; over 8 ms {}, over 16.7 ms {}; {} slow redraws",
            stamp(),
            self.set,
            v.len(),
            at(0.5),
            at(0.99),
            at(0.999),
            v[v.len() - 1],
            over(8.0),
            over(16.7),
            self.slow
        )
    }
}

impl Drop for PerfLog {
    fn drop(&mut self) {
        spans::stop();
    }
}

/// Where a gap's time went, in [`CAUSES`]' order.
const CAUSES: [&str; 8] =
    ["surface", "present", "drawing", "event loop", "emulation", "geometrizer", "other", "waiting for the frame"];
const SURFACE: usize = 0;
const PRESENT: usize = 1;
const DRAWING: usize = 2;
const EVENT_LOOP: usize = 3;
const EMULATION: usize = 4;
const GEOMETRIZER: usize = 5;
const OTHER: usize = 6;
/// Variable refresh's deliberate wait for the next game frame to fall due.
const FRAME_WAIT: usize = 7;

/// The redraw gaps so far.
#[derive(Default)]
struct Gaps {
    /// When the last redraw was handed to drawing.
    last: Option<Instant>,
    /// The geometrizer's `waited` when last seen, and its waits since in
    /// emulation (until the next hand-over).
    geo_waited: Duration,
    geo_emulating: Duration,
    redraws: u64,
    count: u64,
    worst: Duration,
    /// Time in each cause, and the gaps each was most of.
    time: [Duration; 8],
    by_cause: [u64; 8],
    /// Gaps by size in refreshes: 1.5-2, 2-3, 3-5, 5-10, over 10.
    buckets: [u64; 5],
    /// The worst of them.
    worst_list: Vec<Late>,
    /// The QoS classes the threads ran at (macOS).
    qos_main: u32,
    qos_draw: u32,
    /// The event loop's deliberate wait (`PerfLog::idling`): when the next
    /// redraw is due.
    idle: Option<Instant>,
    /// The last redraw was judged under variable refresh.
    vrr: bool,
}

/// A redraw that came late.
#[derive(Default)]
struct Late {
    gap: Duration,
    frame: u64,
    /// What took most of it, and what was going on.
    cause: usize,
    context: String,
    /// When, since the player started.
    at: Duration,
    time: [Duration; 8],
    /// The GPU's time (ms) for a frame in it, where that is measured.
    gpu: Option<f32>,
    /// Code translated since the redraw before, and the time installing it.
    blocks: u64,
    install: Duration,
    /// GPU pipelines built in it, and their time.
    pipelines: (u32, Duration),
}

impl Gaps {
    /// Add a gap to the worst ones. A run of redraws that were late for the
    /// same reason (the same frame, the same cause and what was going on:
    /// a paused game's menu) is one entry, its longest.
    fn note_worst(&mut self, late: Late) {
        match self
            .worst_list
            .iter_mut()
            .find(|w| w.frame == late.frame && w.cause == late.cause && w.context == late.context)
        {
            Some(w) if w.gap < late.gap => *w = late,
            Some(_) => {}
            None => self.worst_list.push(late),
        }
        self.worst_list.sort_by_key(|l| std::cmp::Reverse(l.gap));
        self.worst_list.truncate(KEPT);
    }
}

/// Where a redraw's gap starts: at the last hand-over (`prev`), or, when
/// the event loop was waiting on purpose until `planned`, at that time (a
/// redraw that came earlier, for an event, at its start `began`), so the
/// wait is not the gap but a wake that came late is.
fn counted_from(prev: Instant, planned: Option<Instant>, began: Option<Instant>, now: Instant) -> Instant {
    let Some(due) = planned else { return prev };
    due.max(prev).min(began.unwrap_or(now)).min(now)
}

use spans::Kind;

/// Split the time from `from` to `to` (between two hand-overs) by what
/// the game's thread was doing (`spans`): emulating (less the
/// geometrizer's waits in it, `geo`), waiting for the geometrizer's
/// frame, waiting for the draw thread (the frame before still drawing:
/// the surface's wait for a texture, the present or the drawing), idle in
/// the event loop until it delivered the redraw, or other work in it.
/// Drawn `inline`, the surface's and present's waits are the game
/// thread's own.
fn attribute(spans: &[spans::Span], from: Instant, to: Instant, inline: bool, geo: Duration) -> [Duration; 8] {
    // The redraws, and the waits between them that were for the draw
    // thread (the redraw before deferred itself: `next_start`).
    let mut events: Vec<&spans::Span> = spans.iter().collect();
    events.sort_by_key(|s| s.a);
    let (mut busy, mut deferred, mut frame_wait) = (Vec::new(), Vec::new(), Vec::new());
    // What a wait after a redraw was for: nothing, the draw thread, or
    // variable refresh's next game frame.
    let (mut open, mut defer, mut idle_from): (Option<Instant>, Wait, Option<(Instant, Wait)>) =
        (None, Wait::None, None);
    for s in &events {
        match s.kind {
            Kind::RedrawStart => {
                match idle_from.take() {
                    Some((at, Wait::Draw)) => deferred.push((at, s.a)),
                    Some((at, Wait::Frame)) => frame_wait.push((at, s.a)),
                    _ => {}
                }
                open = Some(s.a);
                defer = Wait::None;
            }
            Kind::Defer => defer = Wait::Draw,
            Kind::FrameWait => defer = Wait::Frame,
            Kind::RedrawEnd => {
                busy.push((open.take().unwrap_or(from), s.a));
                idle_from = Some((s.a, defer));
            }
            _ => {}
        }
    }
    if let Some(at) = open {
        busy.push((at, to));
    }
    match idle_from {
        Some((at, Wait::Draw)) => deferred.push((at, to)),
        Some((at, Wait::Frame)) => frame_wait.push((at, to)),
        _ => {}
    }
    let of =
        |k: Kind| -> Vec<(Instant, Instant)> { spans.iter().filter(|s| s.kind == k).map(|s| (s.a, s.b)).collect() };
    let (emulate, geometry, finish, surface, present) =
        (of(Kind::Emulate), of(Kind::Geometry), of(Kind::Finish), of(Kind::Surface), of(Kind::Present));
    let draw = of(Kind::Draw);
    let mut cuts: Vec<Instant> = vec![from, to];
    for &(a, b) in busy
        .iter()
        .chain(&deferred)
        .chain(&frame_wait)
        .chain(&emulate)
        .chain(&geometry)
        .chain(&finish)
        .chain(&surface)
        .chain(&present)
        .chain(&draw)
    {
        cuts.extend([a, b].into_iter().filter(|t| (from..=to).contains(t)));
    }
    cuts.sort();
    cuts.dedup();
    let within = |l: &[(Instant, Instant)], t: Instant| l.iter().any(|&(a, b)| a <= t && t < b);
    let mut out = [Duration::ZERO; 8];
    for w in cuts.windows(2) {
        let (a, d) = (w[0], w[1] - w[0]);
        let on_draw = |out: &mut [Duration; 8]| {
            let i = if within(&surface, a) {
                SURFACE
            } else if within(&present, a) {
                PRESENT
            } else {
                DRAWING
            };
            out[i] += d;
        };
        if within(&emulate, a) {
            out[EMULATION] += d;
        } else if within(&geometry, a) {
            out[GEOMETRIZER] += d;
        } else if within(&frame_wait, a) {
            out[FRAME_WAIT] += d;
        } else if within(&finish, a) || within(&deferred, a) {
            on_draw(&mut out);
        } else if !within(&busy, a) {
            out[EVENT_LOOP] += d;
        } else if inline && (within(&surface, a) || within(&present, a) || within(&draw, a)) {
            on_draw(&mut out);
        } else {
            out[OTHER] += d;
        }
    }
    let geo = geo.min(out[EMULATION]);
    out[EMULATION] -= geo;
    out[GEOMETRIZER] += geo;
    out
}

/// What the game's thread waited for after a redraw (`attribute`).
#[derive(Clone, Copy, PartialEq)]
enum Wait {
    None,
    Draw,
    Frame,
}

/// How long after the redraw before a redraw is a gap. A redraw is due once
/// a refresh (`refresh`), so one over one and a half is late; with variable
/// refresh once a game frame (`frame`), so one over a frame and a refresh
/// (a redraw that missed its frame waits for the next refresh), and a quarter
/// more, as the overlay judges a late picture (`overlay::Pacing::late_ms`).
pub(crate) fn gap_limit(refresh: Duration, frame: Duration, vrr: bool) -> Duration {
    if vrr {
        (frame + refresh).mul_f64(crate::overlay::LATE_MARGIN)
    } else {
        refresh.mul_f64(1.5)
    }
}

/// The cause that took most of a gap.
fn cause(t: &[Duration; 8]) -> usize {
    (0..t.len()).max_by_key(|&i| t[i]).unwrap_or(OTHER)
}

/// A macOS quality-of-service class's name (`qos_class_t`).
fn qos_name(q: u32) -> Option<&'static str> {
    Some(match q {
        0x21 => "user-interactive",
        0x19 => "user-initiated",
        0x15 => "default",
        0x11 => "utility",
        0x09 => "background",
        _ => return None,
    })
}

/// The redraws' timing, from the game's thread and the draw thread: on
/// while a game runs (a dozen short spans a redraw), else a check of a flag.
pub mod spans {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    use std::time::Instant;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Kind {
        /// A redraw's handler, on the game's thread.
        RedrawStart,
        RedrawEnd,
        /// The redraw waits for the draw thread instead (`next_start`).
        Defer,
        /// Emulating the frames due.
        Emulate,
        /// The redraw waits on purpose for the next game frame to fall due
        /// (variable refresh, `vrr_wait`).
        FrameWait,
        /// Waiting for the geometrizer's frame, to draw it.
        Geometry,
        /// Waiting for the draw thread to finish the frame before.
        Finish,
        /// On the thread drawing: the surface's wait for a texture, and
        /// the present.
        Surface,
        Present,
        /// Drawing on the game's thread (a Model 3 set's redraw).
        Draw,
    }

    #[derive(Clone, Copy)]
    pub struct Span {
        pub kind: Kind,
        pub a: Instant,
        pub b: Instant,
        /// The thread's QoS class (macOS; 0 elsewhere).
        pub qos: u32,
    }

    /// A draw that took long on the thread drawing, kept until the
    /// redraw it may have delayed counts its gap (`take_long`).
    pub struct Long {
        pub at: Instant,
        pub line: String,
    }

    /// The games timing (one that starts before the one it follows has gone
    /// keeps it on).
    static ON: AtomicUsize = AtomicUsize::new(0);
    static LONG: Mutex<Vec<Long>> = Mutex::new(Vec::new());
    /// The display's refresh period in nanoseconds (0: not known yet).
    static REFRESH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static LOG: Mutex<Vec<Span>> = Mutex::new(Vec::new());
    /// More than this many spans without a hand-over to take them (the
    /// launcher, a pause): start again.
    const MAX: usize = 4096;

    pub(super) fn set_refresh(d: std::time::Duration) {
        REFRESH.store(d.as_nanos() as u64, Ordering::Relaxed);
    }

    /// The display's refresh period, once a redraw has said it.
    pub fn refresh() -> Option<std::time::Duration> {
        Some(REFRESH.load(Ordering::Relaxed)).filter(|&n| n > 0).map(std::time::Duration::from_nanos)
    }

    /// Keep a long draw (finished now) for the gap it may cause.
    pub fn note_long(line: String) {
        let mut l = LONG.lock().unwrap();
        if l.len() >= 16 {
            l.remove(0);
        }
        l.push(Long { at: Instant::now(), line });
    }

    /// The long draws that ended since `from` (they ran during the wait
    /// for a redraw that began then); the older ones are forgotten.
    pub(super) fn take_long(from: Instant) -> Vec<Long> {
        let mut all = std::mem::take(&mut *LONG.lock().unwrap());
        all.retain(|x| x.at >= from);
        all
    }

    pub(super) fn start() {
        LONG.lock().unwrap().clear();
        LOG.lock().unwrap().clear();
        ON.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn stop() {
        ON.fetch_sub(1, Ordering::Relaxed);
        LOG.lock().unwrap().clear();
    }

    pub(super) fn take() -> Vec<Span> {
        std::mem::take(&mut *LOG.lock().unwrap())
    }

    /// The start of a span, when timing.
    pub fn begin() -> Option<Instant> {
        (ON.load(Ordering::Relaxed) > 0).then(Instant::now)
    }

    /// The span from `begin` until now.
    pub fn end(kind: Kind, begin: Option<Instant>) {
        let Some(a) = begin else { return };
        let span = Span { kind, a, b: Instant::now(), qos: qos() };
        let mut log = LOG.lock().unwrap();
        if log.len() >= MAX {
            log.clear();
        }
        log.push(span);
    }

    /// An instant.
    pub fn mark(kind: Kind) {
        end(kind, begin());
    }

    #[cfg(target_os = "macos")]
    fn qos() -> u32 {
        extern "C" {
            fn qos_class_self() -> u32;
        }
        // SAFETY: reads the calling thread's class; no arguments.
        unsafe { qos_class_self() }
    }

    #[cfg(not(target_os = "macos"))]
    fn qos() -> u32 {
        0
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn run_log_names() {
        assert!(super::is_run_log("hotd-20261212-101500.log"));
        assert!(super::is_run_log("hotd-20261212-101500-2.log"));
        assert!(!super::is_run_log("mine.log"));
        assert!(!super::is_run_log("hotd-20261212-101500.txt"));
        assert!(!super::is_run_log("notes-2.log"));
    }

    #[test]
    fn default_path_same_second_and_cleanup() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/perf-test-default-path");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mine.log"), "x").unwrap();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..3 {
            let p = super::default_path(&dir, "tg", 20);
            std::fs::write(&p, "x").unwrap();
            assert!(seen.insert(p));
        }
        assert_eq!(seen.len(), 3);
        // Keep 1: only the run logs are removed, the user's own file stays.
        let _ = super::default_path(&dir, "tg", 1);
        assert!(dir.join("mine.log").exists());
        let n = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(n, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;
    use spans::Span;

    /// Without `--perf-log` a late redraw is kept, with its time by part,
    /// for a report; the list stays short however many there are.
    #[test]
    fn a_report_names_the_worst_late_redraws() {
        let game = romset::games::find("vf2").unwrap();
        let chips = vec![Vec::new(); game.files.len()];
        let roms = romset::RomSet { game, program: vec![0; 0x1000], chips, sources: Vec::new() };
        let mut m = model2::Machine::new(&roms);
        let mut p = PerfLog::new("vf2", &m, model2::pacing::FPS, false);
        assert!(p.late_text().starts_with("Late         0 of 0 redraws"));
        let ms = Duration::from_millis;
        for i in 0..40u64 {
            p.gaps.redraws += 1;
            p.gaps.count += 1;
            let mut time = [Duration::ZERO; 8];
            time[OTHER] = ms(30 + i);
            p.gaps.note_worst(Late {
                gap: ms(30 + i),
                frame: 100 + i,
                cause: OTHER,
                context: "playing".into(),
                time,
                pipelines: (1, ms(9)),
                ..Late::default()
            });
            m.frames += 1;
            p.redraw(&m, 1, ms(20 + i), None);
        }
        let t = p.late_text();
        assert!(t.contains("frame 139 ") && t.contains("other 69.0; 1 GPU pipelines built, 9.0 ms; playing"), "{t}");
        assert!(!t.contains("frame 120 "), "only the worst");
        assert_eq!(t.lines().filter(|l| l.contains(" s  frame ")).count(), 2 * KEPT);
        assert!(p.frames.is_empty(), "every frame's time is kept for --perf-log only");
    }

    fn span(kind: Kind, t0: Instant, a: u64, b: u64) -> Span {
        let ms = |m| t0 + Duration::from_millis(m);
        Span { kind, a: ms(a), b: ms(b), qos: 0 }
    }

    #[test]
    fn a_gap_is_split_by_what_the_game_thread_waited_on() {
        let t0 = Instant::now();
        let at = |m| t0 + Duration::from_millis(m);
        // The redraw before ends at 1 ms after its hand-over at 0; the next
        // defers itself at 2 (the draw thread is waiting for the surface,
        // 0 to 15, then draws to 18); the one after starts at 18, emulates
        // for 3 ms, waits 1 for the geometrizer and hands over at 23.
        let spans = [
            span(Kind::RedrawEnd, t0, 1, 1),
            span(Kind::Surface, t0, 0, 15),
            span(Kind::RedrawStart, t0, 2, 2),
            span(Kind::Defer, t0, 2, 2),
            span(Kind::RedrawEnd, t0, 2, 2),
            span(Kind::RedrawStart, t0, 18, 18),
            span(Kind::Emulate, t0, 18, 21),
            span(Kind::Geometry, t0, 21, 22),
        ];
        let t = attribute(&spans, at(0), at(23), false, Duration::ZERO);
        let ms = |i: usize| t[i].as_millis();
        assert_eq!(ms(SURFACE), 13); // 2 to 15
        assert_eq!(ms(DRAWING), 3); // 15 to 18
        assert_eq!(ms(EVENT_LOOP), 1); // 1 to 2
        assert_eq!(ms(EMULATION), 3);
        assert_eq!(ms(GEOMETRIZER), 1);
        assert_eq!(ms(OTHER), 2); // 0 to 1, 22 to 23
        assert_eq!(cause(&t), SURFACE);
        // The geometrizer's waits inside emulation are its own.
        let t = attribute(&spans, at(0), at(23), false, Duration::from_millis(2));
        assert_eq!((t[EMULATION].as_millis(), t[GEOMETRIZER].as_millis()), (1, 3));
    }

    #[test]
    fn a_deliberate_wait_is_not_a_gap_but_a_late_wake_is() {
        let t0 = Instant::now();
        let at = |m| t0 + Duration::from_millis(m);
        // Handed over at 0, the loop waits until 500 on purpose.
        let (prev, due) = (at(0), Some(at(500)));
        // Woke on time, the redraw began at 500, handed over at 504: 4 ms.
        let from = counted_from(prev, due, Some(at(500)), at(504));
        assert_eq!((at(504) - from).as_millis(), 4);
        // Woke 42 ms late: the 42 is still a gap.
        let from = counted_from(prev, due, Some(at(542)), at(546));
        assert_eq!((at(546) - from).as_millis(), 46);
        // An event woke it early, at 120: the redraw's own time only.
        let from = counted_from(prev, due, Some(at(120)), at(124));
        assert_eq!((at(124) - from).as_millis(), 4);
        // No deliberate wait: from the last hand-over.
        assert_eq!(counted_from(prev, None, Some(at(120)), at(124)), prev);
    }

    #[test]
    fn variable_refresh_judges_a_gap_by_the_game_frame() {
        let ms = |m: f64| Duration::from_secs_f64(m / 1000.0);
        let (refresh, frame) = (ms(1000.0 / 120.0), ms(1000.0 / 57.524));
        // Off: over 1.5 refreshes is a gap, so the exact-speed 17.4 ms is one.
        assert!(ms(17.4) > gap_limit(refresh, frame, false));
        assert!(ms(12.0) <= gap_limit(refresh, frame, false));
        // On: a clean run's 17.4 and 21 ms are not, a 40 ms hitch is.
        assert!(ms(17.4) <= gap_limit(refresh, frame, true));
        assert!(ms(21.0) <= gap_limit(refresh, frame, true));
        assert!(ms(40.0) > gap_limit(refresh, frame, true));
    }

    #[test]
    fn the_wait_for_the_next_frame_is_its_own_cause() {
        let t0 = Instant::now();
        let at = |m| t0 + Duration::from_millis(m);
        let spans = [
            span(Kind::RedrawEnd, t0, 1, 1),
            span(Kind::RedrawStart, t0, 2, 2),
            span(Kind::FrameWait, t0, 2, 2),
            span(Kind::RedrawEnd, t0, 2, 2),
            span(Kind::RedrawStart, t0, 17, 17),
            span(Kind::Emulate, t0, 17, 18),
        ];
        let t = attribute(&spans, at(0), at(19), false, Duration::ZERO);
        assert_eq!(t[FRAME_WAIT].as_millis(), 15);
        assert_eq!(t[DRAWING].as_millis(), 0);
        assert_eq!(cause(&t), FRAME_WAIT);
    }

    #[test]
    fn the_same_late_redraw_is_listed_once() {
        let mut g = Gaps::default();
        let ms = Duration::from_millis;
        for gap in [30, 80, 50] {
            let late =
                Late { gap: ms(gap), frame: 7, cause: OTHER, context: "the menu is up".into(), ..Late::default() };
            g.note_worst(late);
        }
        g.note_worst(Late { gap: ms(40), frame: 9, cause: OTHER, context: "playing".into(), ..Late::default() });
        assert_eq!(g.worst_list.len(), 2);
        assert_eq!(g.worst_list[0].gap, ms(80));
    }

    #[test]
    fn stamps_are_fixed_width() {
        assert_eq!(stamp_of(Duration::from_millis(123_400)), "[  123.4s] ");
        assert_eq!(stamp_of(Duration::from_millis(1_500)), "[    1.5s] ");
    }
}
