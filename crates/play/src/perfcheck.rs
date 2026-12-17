//! `--perf-check`: an unattended performance check on someone else's
//! machine, in one file to send back (docs/usage.md, "Performance check").
//!
//! The player runs itself: a few games for a fixed time each, in a real
//! window with the real presentation and `--perf-log`, in data folders of
//! their own (nobody's settings, saves or EEPROMs are read or changed), and
//! between them, with no window, the same frames of a game at each picture
//! setting (`gpu::cost::sweep`). With `--against PLAYER` the same runs are
//! made with another build too, one after the other, to see before and
//! after.
//!
//! Nothing here needs a shell, Python or a Unix: only the player's own
//! executable and the ROM folder. The file holds no names or paths
//! ([`crate::report::Redactor`]) and nothing of the ROMs.

use crate::report::Redactor;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const USAGE: &str = "\
usage: remodel-play --perf-check [FILE] [--rom DIR] [--secs N] [--games A,B,C]
                    [--against PLAYER] [--no-sweep] [--windowed]
  FILE       the results (default remodel-perf-check-DATE.txt here)
  --rom      the ROM folder (default: the player's own)
  --secs     how long each game is played (default 40; 20 with --against)
  --games    the sets to play (default: three of those in the ROM folder,
             one for each kind of board)
  --against  another build's remodel-play, run through the same games
  --no-sweep leave out the part without a window
  --windowed play in a window, not fullscreen
  --present  the present mode of the runs (as the player's --present)
  --via      run each game through this script, as tools/hidden-play: given
             the seconds and the options, the player in PLAY (for checking
             the check on a desktop in use; its windows are not shown)
";

/// The games to play, in order of preference, one list for each board: the
/// first of each that the ROM folder has.
const CHOICES: [&[&str]; 3] = [
    &["daytona", "vf2", "srallyc", "vcop", "desert"],
    &["fvipers", "zerogun", "vstriker", "indy500", "gunblade"],
    &["topskatr", "hotd", "stcc", "skisuprg", "bel"],
];

struct Options {
    file: PathBuf,
    rom: PathBuf,
    secs: u32,
    games: Vec<&'static romset::Game>,
    against: Option<PathBuf>,
    sweep: bool,
    windowed: bool,
    present: Option<String>,
    via: Option<PathBuf>,
}

/// One run of the player: what it is called, the game, its own options.
struct Leg {
    name: String,
    game: &'static str,
    args: Vec<&'static str>,
}

/// The settings a game is played at: as installed, the two lower 3D
/// scales a slow GPU would use, and the heaviest preset.
const LOW: &[&str] = &["--render", "67"];
const LOWEST: &[&str] = &["--render", "50"];
const MODERN: &[&str] =
    &["--aa", "4", "--tex-filter", "mip", "--temporal", "on", "--depth", "on", "--shading", "vertex", "--smooth", "on"];

fn legs(games: &[&'static romset::Game], against: bool) -> Vec<Leg> {
    let leg = |name: &str, g: &&'static romset::Game, args: &[&'static str]| Leg {
        name: format!("{}, {name}", g.id),
        game: g.id,
        args: args.to_vec(),
    };
    let mut v: Vec<Leg> = games.iter().map(|g| leg("default settings", g, &[])).collect();
    if let Some(g) = games.first() {
        v.push(leg("default settings again (its code translated before)", g, &[]));
        if !against {
            v.push(leg("3D at 67%", g, LOW));
            v.push(leg("3D at 50%", g, LOWEST));
        }
        v.push(leg("smooth modern's settings", g, MODERN));
    }
    v
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut file = None;
    let (mut rom, mut secs, mut ids, mut against) = (None, None, None, None);
    let (mut sweep, mut windowed, mut present, mut via) = (true, false, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--rom" => rom = Some(PathBuf::from(value()?)),
            "--secs" => secs = Some(value()?.parse::<u32>().map_err(|_| "--secs wants a number")?.clamp(5, 300)),
            "--games" => ids = Some(value()?),
            "--against" => against = Some(PathBuf::from(value()?)),
            "--present" => present = Some(value()?),
            "--via" => via = Some(PathBuf::from(value()?)),
            "--no-sweep" => sweep = false,
            "--windowed" => windowed = true,
            f if !f.starts_with('-') && file.is_none() => file = Some(PathBuf::from(f)),
            _ => return Err(format!("{a}: not an option of --perf-check")),
        }
    }
    let rom = rom.unwrap_or_else(|| crate::settings::Settings::load().rom);
    let has = |g: &&'static romset::Game| romset::RomSet::load(g, &rom, false).is_ok();
    let games: Vec<&'static romset::Game> = match &ids {
        Some(list) => {
            list.split(',').map(|id| romset::games::find(id).map_err(|e| e.to_string())).collect::<Result<_, _>>()?
        }
        None => {
            CHOICES.iter().filter_map(|l| l.iter().filter_map(|id| romset::games::find(id).ok()).find(has)).collect()
        }
    };
    if let Some(g) = games.iter().find(|g| ids.is_some() && !has(g)) {
        return Err(format!("{}: not in the ROM folder, or not complete", g.id));
    }
    if games.is_empty() {
        return Err("none of the games this plays is in the ROM folder (--rom DIR says where, --games which)".into());
    }
    if let Some(p) = against.as_ref().filter(|p| !p.is_file()) {
        return Err(format!("--against {}: no such file", p.display()));
    }
    // Absolute: the runs have a folder of their own.
    let full = |p: PathBuf| std::path::absolute(&p).unwrap_or(p);
    let name = crate::perf::utc_name("remodel-perf-check", std::time::SystemTime::now());
    Ok(Options {
        file: full(file.unwrap_or_else(|| format!("{name}.txt").into())),
        rom: full(rom),
        secs: secs.unwrap_or(if against.is_some() { 20 } else { 40 }),
        games,
        against: against.map(full),
        sweep,
        windowed,
        present,
        via: via.map(full),
    })
}

/// The whole check; the process's exit code.
pub fn run(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{USAGE}");
        return 0;
    }
    match options(args).and_then(|o| check(&o)) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            1
        }
    }
}

/// The results file: every line as it comes, so a check cut short still
/// leaves what it found.
struct Results {
    file: std::fs::File,
    redact: Redactor,
    rom: String,
}

impl Results {
    fn add(&mut self, text: &str) {
        let text = text.replace(&self.rom, "ROMS");
        let _ = writeln!(self.file, "{}", self.redact.apply(&text));
        let _ = self.file.flush();
    }
}

fn check(o: &Options) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| format!("the player's own file: {e}"))?;
    let work = std::env::temp_dir().join(format!("remodel-perf-check-{}", std::process::id()));
    let file = std::fs::File::create(&o.file).map_err(|e| format!("{}: {e}", o.file.display()))?;
    let mut out = Results { file, redact: Redactor::current(), rom: o.rom.to_string_lossy().into_owned() };
    let mut builds = vec![("this build", me.clone(), work.join("this"))];
    if let Some(p) = &o.against {
        builds.push(("the other build", p.clone(), work.join("other")));
    }
    let legs = legs(&o.games, o.against.is_some());
    let sweeps = if o.sweep { o.games.len().min(2) } else { 0 };
    let runs = legs.len() * builds.len();
    let secs = runs as u32 * (o.secs + 4) + sweeps as u32 * 45;
    println!(
        "Performance check: {runs} runs of {} s and {sweeps} without a window, about {} minutes in all.\n\
         Leave the machine alone meanwhile; the game windows open and close by themselves, without sound.",
        o.secs,
        secs.div_ceil(60)
    );
    out.add(&format!("reModel performance check, {}", crate::perf::utc_iso(std::time::SystemTime::now())));
    out.add(&crate::report::system_text(None, ""));
    for (what, exe, _) in &builds {
        let v = Command::new(exe).arg("--version").stdin(Stdio::null()).output();
        let v = v.map_or_else(|e| e.to_string(), |v| String::from_utf8_lossy(&v.stdout).trim().to_string());
        out.add(&format!("{what}: {v}"));
    }
    let started = Instant::now();
    let mut failed = 0;
    for i in 0..sweeps {
        let id = o.games[i].id;
        println!("[{}/{}] {id}: the picture settings, no window", i + 1, sweeps + runs);
        let mut c = Command::new(&me);
        c.arg("--perf-sweep").arg(id).arg(&o.rom);
        let (text, ok) = timed(&mut c, &builds[0].2, &work.join("sweep.txt"), Duration::from_secs(240));
        out.add(&format!("\n=== {id}: the same frames at each setting, no window ===\n{}", text.trim_end()));
        failed += !ok as u32;
    }
    let mut n = sweeps;
    for leg in &legs {
        for (what, exe, data) in &builds {
            n += 1;
            println!("[{n}/{}] {} ({what}), {} s", sweeps + runs, leg.name, o.secs);
            let log = work.join("perf.log");
            let _ = std::fs::remove_file(&log);
            let secs = o.secs.to_string();
            let mut c = match &o.via {
                Some(script) => {
                    let mut c = Command::new(script);
                    c.env("PLAY", exe).arg(&secs);
                    c
                }
                None => Command::new(exe),
            };
            c.args(["--game", leg.game, "--input", "coin-start", "--no-sound", "--no-splash"]);
            c.arg("--rom").arg(&o.rom).args(&leg.args);
            if o.via.is_none() {
                c.args(["--seconds", &secs]);
            }
            if let Some(p) = &o.present {
                c.args(["--present", p]);
            }
            if !o.windowed {
                c.arg("--fullscreen");
            }
            c.arg("--perf-log").arg(&log);
            let (said, ok) = timed(&mut c, data, &work.join("said.txt"), Duration::from_secs(u64::from(o.secs) + 60));
            let perf = std::fs::read_to_string(&log).unwrap_or_default();
            out.add(&format!("\n=== {} ({what}) ===", leg.name));
            for l in summary(&said, &perf) {
                out.add(&l);
            }
            if !ok {
                failed += 1;
                let tail: Vec<&str> = said.lines().rev().take(25).collect();
                out.add("The run failed. The last it said:");
                for l in tail.iter().rev() {
                    out.add(l);
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    out.add(&format!("\nTook {:.0} s; {failed} runs failed.", started.elapsed().as_secs_f64()));
    println!("\nDone. Please send back this file:\n  {}", o.file.display());
    Ok(())
}

/// Run `c` with a data folder of its own, its output to a file, at most
/// `limit` long: what it said, and whether it ended well.
fn timed(c: &mut Command, data: &Path, said: &Path, limit: Duration) -> (String, bool) {
    let result = (|| -> std::io::Result<bool> {
        std::fs::create_dir_all(data)?;
        let file = std::fs::File::create(said)?;
        let err = file.try_clone()?;
        // The player keeps everything in this folder (`romset::datadir`).
        c.env("RECOMPLAUNCHER_DATA", data).stdin(Stdio::null()).stdout(file).stderr(err);
        let mut child = c.spawn()?;
        let began = Instant::now();
        loop {
            if let Some(s) = child.try_wait()? {
                return Ok(s.success());
            }
            if began.elapsed() > limit {
                child.kill()?;
                child.wait()?;
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    })();
    let text = std::fs::read(said).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned());
    match result {
        Ok(ok) => (text, ok),
        Err(e) => (format!("{text}\ncould not run: {e}"), false),
    }
}

/// The lines of a run worth sending: what it ran on, the sums at its end,
/// and the late redraws and slow frames (at most [`MOST`] of each kind).
fn summary(said: &str, perf: &str) -> Vec<String> {
    const MOST: usize = 40;
    let mut v: Vec<String> = said
        .lines()
        .filter(|l| l.starts_with("gpu  ") || l.starts_with("display  ") || l.starts_with("settings  "))
        .map(str::to_string)
        .collect();
    let kinds = ["gap  ", "slow  ", "long draw", "gpu memory", "draw phases", "status  "];
    let mut seen = [0usize; 6];
    for l in perf.lines() {
        // After the time, which a line of a run has first.
        let body = l.split_once("s] ").map_or(l, |(_, b)| b);
        if let Some(k) = kinds.iter().position(|k| body.starts_with(k)) {
            seen[k] += 1;
            if seen[k] > MOST {
                continue;
            }
        }
        v.push(l.to_string());
    }
    for (k, n) in kinds.iter().zip(seen) {
        if n > MOST {
            v.push(format!("({} more `{}` lines left out)", n - MOST, k.trim()));
        }
    }
    v
}

/// `--perf-sweep GAME ROMS`, the part without a window, in a process of its
/// own.
pub fn sweep(id: &str, rom: &str) -> i32 {
    let go = || -> Result<(), String> {
        let game = romset::games::find(id).map_err(|e| e.to_string())?;
        let roms = romset::RomSet::load(game, Path::new(rom), false).map_err(|e| e.to_string())?;
        let script = model2::input::InputScript::parse("coin-start", &game.controls)?;
        let mut m = model2::Machine::new(&roms);
        // The JIT on, as the player has it; if it cannot start, the error is
        // ignored and the interpreter runs (slower to the first frame).
        let _ = m.enable_jit(Default::default());
        gpu::cost::sweep(&roms, &mut m, &script, 2400, &mut |l| println!("{l}"))
    };
    match go() {
        Ok(()) => 0,
        Err(e) => {
            println!("error: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_game_it_plays_exists() {
        for id in CHOICES.iter().flat_map(|l| l.iter()) {
            assert!(romset::games::find(id).is_ok(), "{id}");
        }
    }

    #[test]
    fn a_comparison_fits_the_time() {
        let g = romset::games::find("daytona").ok().unwrap();
        for (against, builds, secs) in [(false, 1, 40), (true, 2, 20)] {
            let total = legs(&[g, g, g], against).len() as u32 * builds * (secs + 4) + 90;
            assert!(total <= 600, "{total} s");
        }
    }

    #[test]
    fn the_summary_keeps_the_end_and_bounds_the_rest() {
        let mut perf: String = (0..100).map(|i| format!("[   {i}.0s] gap           g frame {i}: x\n")).collect();
        perf += "[  40.0s] redraw gaps   g: 3 of 4\n";
        let v = summary("gpu           Some GPU\nroms          secret\n", &perf);
        assert_eq!(v[0], "gpu           Some GPU");
        assert!(v.iter().any(|l| l.contains("redraw gaps")));
        assert!(!v.iter().any(|l| l.contains("secret")));
        assert_eq!(v.last().unwrap(), "(60 more `gap` lines left out)");
    }
}
