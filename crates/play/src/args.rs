//! One command line for `remodel-play`, both boards (docs/play.md, "The
//! command line"): every option is read once, by the player's parser
//! (`crate::options`), whatever board the game is on, and means the same
//! on both, or is refused with a message saying which board it is for and
//! why the other can't take it ([`MODEL2_ONLY`], [`MODEL3_ONLY`]).
//!
//! What is here: the options that came from the Model 3 player's own
//! command line ([`More`], parsed by [`more`] for the options the Model 2
//! parser doesn't know), the board check ([`check`]), the help for both
//! ([`usage`]), and what a Model 3 session is given from the one parse
//! ([`model3`]): `remodel-play --model3 SET`, `--game SET` and a set the
//! launcher starts all build it the same way, so an option given on the
//! command line reaches a Model 3 set as it reaches a Model 2 game.

use crate::settings::Settings;
use crate::{library, m3, Options, Play};
use std::iter::Peekable;
use std::path::{Path, PathBuf};

/// The board a game is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Board {
    Model2,
    Model3,
}

impl Board {
    fn name(self) -> &'static str {
        match self {
            Board::Model2 => "Model 2 games",
            Board::Model3 => "Model 3 sets",
        }
    }

    /// The options only this board's games take, with why.
    fn only(self) -> &'static [(&'static [&'static str], &'static str)] {
        match self {
            Board::Model2 => MODEL2_ONLY,
            Board::Model3 => MODEL3_ONLY,
        }
    }
}

/// Options for Model 2 games only, and why a Model 3 set can't take them.
/// Everything else works on both.
pub(crate) const MODEL2_ONLY: &[(&[&str], &str)] = &[
    (&["--scene"], "a scene is a Model 2 save state that `remodel scene make` keeps"),
    (
        &["--input2", "--input3", "--input4"],
        "a linked Model 3 set's machines all take its one --keys script",
    ),
    (
        &["--link-pack", "--link-keyboard"],
        "a linked Model 3 set's machines have no texture packs, and its keyboard plays its seat",
    ),
    (
        &["--interp"],
        "it picks the i960's interpreter over this build's recompiled code; a Model 3 set has none (--no-jit runs its interpreter)",
    ),
    (&["--jit-warm"], "the hot-block lists it warms are the i960 JIT's"),
    (&["--no-idle-skip"], "idle skipping is the i960's"),
    (&["--geo"], "the geometrizer is a Model 2 board's"),
    (
        &[
            "--temporal",
            "--stipple",
            "--depth",
            "--shading",
            "--crease",
            "--shading-fine",
            "--shading-balance",
            "--table-black",
            "--materials",
            "--materials-relief",
        ],
        "the Model 2 renderer's: the Model 3 renderer has no such pass (docs/play.md, \"On a Model 3 board\")",
    ),
    (
        &["--pack", "--texture-pack", "--tex-filter", "--pack-log", "--pack-fixes"],
        "texture packs are made for Model 2 games; there are none for Model 3 sets",
    ),
    (&["--catalogue", "--catalogue-dir", "--catalogue-every"], "it watches the Model 2 renderer's textures and layouts"),
    (
        &["--events", "--replay-timing"],
        "a Model 3 set's recording holds no menu, settings or window events to time (docs/replay.md)",
    ),
    (&["--record-tour"], "tours drive the Model 2 CLI's runs (docs/uplift-studio.md)"),
    (
        &["--input"],
        "a Model 3 set's scripted input is --keys (m3-boot's script); --input is `remodel run`'s, by a Model 2 game's input names",
    ),
    (
        &["--frame-log", "--sound-log", "--no-overlap"],
        "the Model 2 frame loop's; a Model 3 set runs on threads of its own (its timing: --perf-log, --stats and the overlay)",
    ),
    (&["--stress-settings"], "it changes the Model 2 menu's settings"),
    (&["--shot-size"], "a Model 3 set's shot is its window's picture, not a render at a given size"),
];

/// Options for Model 3 sets only, and why a Model 2 game can't take them.
pub(crate) const MODEL3_ONLY: &[(&[&str], &str)] = &[
    (
        &["--kept", "--eeprom", "--home"],
        "a Model 3 cabinet's store and save folder, as the launcher gives them; a Model 2 game keeps its EEPROM, backup and saves in the data folder by itself",
    ),
    (
        &["--keys"],
        "a Model 2 game's scripted input is --input (`remodel run`'s script); --keys is m3-boot's, by a Model 3 set's switches and dials",
    ),
    (
        &["--stats"],
        "it counts the Model 3 session's threads (the board model, the lister); a Model 2 game's timing is --perf-log's",
    ),
    (&["--from-launcher"], "the launcher's way of starting a Model 3 set (a Model 2 game needs none)"),
];

/// Options that name something of one set: they need `--game SET` (or
/// `--model3 SET`).
const NEED_A_SET: &[&str] = &[
    "--kept",
    "--eeprom",
    "--home",
    "--keys",
    "--quick-save-at",
    "--quick-load-at",
    "--reset-at",
    "--load-state",
    "--cheats",
    "--from-launcher",
];

/// The options the Model 3 player had that the Model 2 parser doesn't
/// read itself (it hands them to [`more`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct More {
    /// `--model3 SET [PARENT...]`: the set and the sets it borrows chips
    /// from.
    pub(crate) names: Vec<String>,
    pub(crate) kept: Option<PathBuf>,
    pub(crate) eeprom: Option<PathBuf>,
    pub(crate) home: Option<PathBuf>,
    /// `--load-state FILE`: the game started from this state (both boards).
    pub(crate) load_state: Option<PathBuf>,
    pub(crate) stats: bool,
    pub(crate) quick_at: (Option<u64>, Option<u64>),
    pub(crate) reset_at: Option<u64>,
    /// `--cheats NAME,..`: on from the start (both boards).
    pub(crate) cheats: Option<Vec<String>>,
    pub(crate) keys: model3::keys::Keys,
    /// `--refresh HZ`: the display's rate when the window system does not
    /// say it (both boards).
    pub(crate) refresh: Option<f64>,
    /// `--aspect W:H` wider than 4:3 (Model 3 sets).
    pub(crate) aspect_wide: Option<f32>,
    pub(crate) from_launcher: bool,
    /// The command line's set-specific part (the script, the state, the
    /// cheats, `--frames`) has gone to the Model 3 set it names: it is
    /// that session's only, as a Model 2 game's is.
    pub(crate) given_to_m3: bool,
    /// The Model 3 session playing ends the run (it was given `--frames`):
    /// the player quits with it, as at a Model 2 game's `--frames`.
    pub(crate) m3_ends_run: bool,
}

/// An option the Model 2 parser doesn't know (`a`): one of [`More`]'s, or
/// a set's name (only `--model3` takes those; [`check`] says so). `cli`
/// puts a setting in the command line's settings layer, as the parser
/// does for its own.
pub(crate) fn more<I, R>(
    a: &str,
    args: &mut Peekable<I>,
    m: &mut More,
    cli: &mut impl FnMut(&str, &str) -> R,
) -> Result<(), String>
where
    I: Iterator<Item = String>,
{
    let mut value = || args.next().ok_or_else(|| format!("{a} needs a value"));
    let frame = |v: String, what: &str| v.parse::<u64>().map_err(|_| format!("{what} wants a frame's number"));
    match a {
        "--kept" => m.kept = Some(value()?.into()),
        "--eeprom" => m.eeprom = Some(value()?.into()),
        "--home" => m.home = Some(value()?.into()),
        "--load-state" => m.load_state = Some(value()?.into()),
        "--stats" => m.stats = true,
        "--from-launcher" => m.from_launcher = true,
        "--keys" => m.keys.extend(model3::keys::parse(&value()?)?),
        "--quick-save-at" => m.quick_at.0 = Some(frame(value()?, a)?),
        "--quick-load-at" => m.quick_at.1 = Some(frame(value()?, a)?),
        "--reset-at" => m.reset_at = Some(frame(value()?, a)?),
        "--cheats" => m.cheats = Some(value()?.split(',').filter(|n| !n.is_empty()).map(str::to_string).collect()),
        "--refresh" => {
            m.refresh = Some(
                value()?.parse().ok().filter(|hz| (20.0..=500.0).contains(hz)).ok_or("--refresh wants 20 to 500 Hz")?,
            )
        }
        // The levels one at a time, as --mix SFX:MUSIC sets both.
        "--sound-db" | "--music-db" => {
            let db: f32 = value()?.parse().map_err(|_| format!("{a} wants a number"))?;
            cli(if a == "--sound-db" { "sfx_db" } else { "music_db" }, &db.to_string());
        }
        // The board's lines times N, as --render boardN.
        "--scale" => {
            let n: u32 = value()?.parse().ok().filter(|n| (1..=8).contains(n)).ok_or("--scale wants 1 to 8")?;
            cli("render", &format!("board{n}"));
        }
        _ if a.starts_with('-') => return Err(format!("unknown option {a}")),
        _ => m.names.push(a.to_string()),
    }
    Ok(())
}

/// `--aspect`'s value beyond `fit`, `4:3` and `16:9` (`settings::Aspect`):
/// a width and height from 4:3 to 32:9, which a Model 3 set draws that wide
/// whatever the window's shape (the setting stays Fit; `4:3` is the
/// board's own). The shared setting has no such fixed shape: kept for
/// Model 3 runs that want one picture shape on any window (a still, a
/// timing run).
pub(crate) fn aspect(v: &str, m: &mut More) -> Result<crate::settings::Aspect, String> {
    let r = m3::parse_aspect(v)
        .ok_or("--aspect wants fit, 4:3, 16:9, or (a Model 3 set) a width and height from 4:3 to 32:9")?;
    let board = (r - 4.0 / 3.0).abs() < 1e-3;
    m.aspect_wide = (!board).then_some(r);
    Ok(if board { crate::settings::Aspect::Four3 } else { crate::settings::Aspect::Fit })
}

/// The option names given (`--perf-log=FILE` as `--perf-log`).
fn flags(given: &[String]) -> Vec<&str> {
    given.iter().filter(|a| a.starts_with("--")).map(|a| a.split('=').next().unwrap_or(a)).collect()
}

/// Which of `flags` are for `board`'s games only, with why.
fn only_for(board: Board, flags: &[&str]) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    for f in flags {
        if let Some((_, why)) = board.only().iter().find(|(names, _)| names.contains(f)) {
            if !out.iter().any(|(g, _): &(String, _)| g == f) {
                out.push((f.to_string(), *why));
            }
        }
    }
    out
}

/// The board of the game the command line starts, if it names one.
pub(crate) fn board(o: &Options, model3: bool) -> Option<Board> {
    if model3 {
        return Some(Board::Model3);
    }
    match &o.game {
        Some(g) if romset::catalogue::model3(g).is_some() => Some(Board::Model3),
        Some(_) => Some(Board::Model2),
        None if o.replay.is_some() => Some(match o.replay.as_deref().is_some_and(crate::live::of_model3) {
            true => Board::Model3,
            false => Board::Model2,
        }),
        None => None,
    }
}

/// Check the parsed command line (`given`, `o`, `s.cli`) against the
/// board of the game it starts (`model3`: `--model3 SET`): an option for
/// the other board's games is refused, saying which board it is for and
/// why. With no game named (the launcher chooses), the options for one
/// board are noted: they reach only that board's games.
pub(crate) fn check(given: &[String], o: &Options, s: &Settings, model3: bool) -> Result<(), String> {
    let flags = flags(given);
    match (model3, o.more.names.first()) {
        (false, Some(n)) => return Err(format!("unknown option {n}")),
        (true, None) => return Err(String::new()),
        _ => {}
    }
    if model3 && o.game.is_some() {
        return Err("--game: not with --model3, which names the set".into());
    }
    if model3 && o.net.is_some() {
        // A network session starts in the launcher's lobby, as a Model 2 game's.
        return Err("--host and --join start in the lobby: give --game SET, not --model3".into());
    }
    let board = board(o, model3);
    let set = o.more.names.first().or(o.game.as_ref()).cloned().unwrap_or_default();
    match board {
        Some(b) => {
            let other = if b == Board::Model2 { Board::Model3 } else { Board::Model2 };
            if let Some((f, why)) = only_for(other, &flags).into_iter().next() {
                let on = if b == Board::Model3 { "a Model 3 set" } else { "a Model 2 game" };
                return Err(format!("{f} is for {} only, and {set} is {on}: {why}", other.name()));
            }
        }
        None => {
            if let Some(f) = flags.iter().find(|f| NEED_A_SET.contains(f)) {
                return Err(format!("{f} is for one set: give --game SET"));
            }
            for b in [Board::Model2, Board::Model3] {
                let only: Vec<String> = only_for(b, &flags).into_iter().map(|(f, _)| f).collect();
                if !only.is_empty() {
                    println!(
                        "note          {} reach {} only (remodel-play --help, \"Boards\")",
                        only.join(", "),
                        b.name()
                    );
                }
            }
        }
    }
    // A Model 3 set draws at the window's pixels or the board's times N:
    // a share of the window is drawn as the window's (`m3::menu`).
    if board == Some(Board::Model3)
        && s.cli.get("render").is_some_and(|v| matches!(gpu::RenderRes::parse(v), Some(gpu::RenderRes::Percent(_))))
    {
        return Err("--render: a Model 3 set draws at screen or board1 to board8, not a share of the screen".into());
    }
    if board == Some(Board::Model2) && o.more.aspect_wide.is_some() {
        return Err(format!(
            "--aspect W:H is for Model 3 sets only, and {set} is a Model 2 game: its picture is fit (to the window) or 4:3"
        ));
    }
    if o.more.load_state.is_some() && (o.scene.is_some() || o.start_from != library::Start::New) {
        return Err("--load-state: not with --scene or --start-from, which give the state to start from too".into());
    }
    if let Some(names) = &o.more.cheats {
        if o.record.is_some() || o.replay.is_some() || o.players > 0 || o.net.is_some() {
            return Err("--cheats: not with --record, --replay or link play (a recording keeps the menu's cheats as they are turned on and off; link play has none)".into());
        }
        let defs = match board {
            Some(Board::Model3) => Some(romset::pokes::m3_cheats(&set)),
            _ => romset::games::find(&set).ok().map(romset::pokes::cheats),
        };
        if let Some(defs) = defs {
            if let Some(n) = names.iter().find(|n| !defs.iter().any(|p| &p.name == *n)) {
                let have: Vec<&str> = defs.iter().map(|p| p.name.as_str()).collect();
                return Err(format!(
                    "--cheats: {set} has no cheat named {n} ({})",
                    if have.is_empty() { "it has none".to_string() } else { format!("it has {}", have.join(", ")) }
                ));
            }
        }
    }
    Ok(())
}

/// How a Model 3 set is started: the set and its borrows (`names`), its
/// cabinet's `kept` file and `home` and the state `load` (the launcher's
/// or `--start-from`'s); `cli_set`: this is the set the command line
/// names, which also takes its script, state, cheats and `--frames`.
pub(crate) struct Launch {
    pub(crate) names: Vec<String>,
    pub(crate) kept: Option<PathBuf>,
    pub(crate) home: Option<PathBuf>,
    pub(crate) load: Option<PathBuf>,
    pub(crate) from_launcher: bool,
    pub(crate) cli_set: bool,
}

/// What the Model 3 set started as `l` says plays with, from the player's
/// one command line (`o`, and its settings layer `s.cli`).
pub(crate) fn model3(o: &Options, s: &Settings, l: Launch) -> m3::Args {
    let m = &o.more;
    let cli_set = l.cli_set;
    // `--record` and `--replay` (`m3::taped`), each with its perf log.
    let set = l.names.first().cloned().unwrap_or_default();
    let tape = match (&o.replay, &o.record) {
        _ if !cli_set => None,
        (Some(file), _) => Some(m3::taped::Tape::Replay(file.clone())),
        (None, Some(name)) => {
            let home = crate::settings::data_dir().join("model3").join(&set);
            let (dir, name) = crate::rec::target(name.as_deref(), &set, &home);
            Some(m3::taped::Tape::Record { dir, name, every: o.hash_every })
        }
        (None, None) => None,
    };
    let taped_log = match &tape {
        Some(m3::taped::Tape::Record { dir, name, .. }) => Some(Some(dir.join(format!("{name}.perf.log")))),
        _ => None,
    };
    m3::Args {
        names: l.names,
        rom: s.rom.clone(),
        eeprom: m.eeprom.clone().filter(|_| cli_set),
        kept: m.kept.clone().filter(|_| cli_set).or(l.kept),
        home: m.home.clone().filter(|_| cli_set).or(l.home),
        load: m.load_state.clone().filter(|_| cli_set).or(l.load),
        sound: o.sound,
        jit: o.jit,
        keys: if cli_set { m.keys.clone() } else { Vec::new() },
        // The player's --seconds ends the player (`Play::time_up`), for
        // both boards.
        seconds: None,
        frames: o.frames.filter(|_| cli_set),
        fast: o.fast,
        stats: m.stats,
        perf_log: taped_log.or_else(|| o.perf_log.then(|| o.perf_log_file.clone())),
        refresh: m.refresh,
        vrr: o.vrr,
        overlay: o.overlay,
        cli: s.cli.clone(),
        aspect_wide: m.aspect_wide,
        shot: o.shot.clone().filter(|_| cli_set),
        quick_at: if cli_set { m.quick_at } else { (None, None) },
        reset_at: m.reset_at.filter(|_| cli_set),
        // The player's --nav reaches every session (`Play::due_nav`).
        nav: Default::default(),
        from_launcher: l.from_launcher || m.from_launcher,
        photo: if cli_set { o.photo.clone() } else { Default::default() },
        photo_history: o.photo_history,
        photo_dir: o.photo_dir.clone(),
        cheats: m.cheats.clone().filter(|_| cli_set).unwrap_or_default(),
        // The player's --ff-log reaches every session (`Play::open_m3`).
        ff_log: None,
        // `--players N`: that many on one screen (a network session's is
        // agreed in the launcher's lobby, `Play::start_m3_net`).
        link: (cli_set && o.players > 1).then_some(m3::LinkAsk::Screen(o.players)),
        preview: false,
        tape,
    }
}

/// `REMODEL_M3_ARGS` (`"--frames 600 --stats"`): options for every Model 3
/// session this player starts (a scripted run of the launcher, as
/// `tools/m3-leak-check.sh` makes), read by the same parser and check, over
/// what the command line gave the session (`a`).
fn env_options(a: &mut m3::Args, line: &str) -> Result<(), String> {
    let given: Vec<String> = line.split_whitespace().map(String::from).collect();
    if given.is_empty() {
        return Ok(());
    }
    let mut s = Settings::default();
    s.cli.clear();
    let o = crate::options(&mut s, given.clone())?;
    if let Some((f, why)) = only_for(Board::Model2, &flags(&given)).into_iter().next() {
        return Err(format!("REMODEL_M3_ARGS: {f} is for Model 2 games only: {why}"));
    }
    let m = o.more;
    a.cli.extend(s.cli);
    a.sound &= o.sound;
    a.jit &= o.jit;
    a.fast |= o.fast;
    a.stats |= m.stats;
    a.seconds = o.seconds.or(a.seconds);
    a.frames = o.frames.or(a.frames);
    a.shot = o.shot.or(a.shot.take());
    a.keys.extend(m.keys);
    a.quick_at = (m.quick_at.0.or(a.quick_at.0), m.quick_at.1.or(a.quick_at.1));
    a.reset_at = m.reset_at.or(a.reset_at);
    a.cheats.extend(m.cheats.unwrap_or_default());
    a.load = m.load_state.or(a.load.take());
    a.refresh = m.refresh.or(a.refresh);
    a.vrr = o.vrr.or(a.vrr);
    a.overlay = o.overlay.or(a.overlay);
    a.aspect_wide = m.aspect_wide.or(a.aspect_wide);
    a.nav = o.nav;
    a.photo.extend(o.photo);
    a.photo_dir = o.photo_dir.or(a.photo_dir.take());
    a.ff_log = o.ff_log;
    Ok(())
}

impl Play {
    /// The Model 3 session for `entry` from the player's command line, as
    /// the launcher or `--game` starts it (`start_m3`), from the state
    /// `load`.
    pub(crate) fn m3_launch(
        &mut self,
        entry: &romset::catalogue::Entry,
        load: Option<PathBuf>,
    ) -> Result<m3::Args, String> {
        let data = crate::settings::data_dir();
        let cli_set = self.opts.game.as_deref() == Some(entry.id) && !self.opts.more.given_to_m3;
        let launch = Launch {
            names: m3::launch::names(entry),
            kept: Some(m3::launch::kept_file(&data, entry.id)),
            home: Some(m3::launch::home_dir(&data, entry)),
            load,
            // Its menu's way out says "Back to games".
            from_launcher: true,
            cli_set,
        };
        let mut a = model3(&self.opts, &self.settings, launch);
        if cli_set {
            self.opts.more.given_to_m3 = true;
            self.opts.more.m3_ends_run = self.opts.frames.is_some() || self.opts.replay.is_some();
        }
        env_options(&mut a, &std::env::var("REMODEL_M3_ARGS").unwrap_or_default())?;
        Ok(a)
    }

    /// A Model 3 set that can't start, or has ended, and the command line
    /// asked for a run that ends with it (`--model3`, `--frames`): the
    /// player ends too.
    pub(crate) fn m3_ends_run(&self) -> bool {
        self.m3_only || self.opts.more.m3_ends_run
    }

    /// A Model 2 game the command line started (`--game`): its state and
    /// cheats (`--load-state`, `--cheats`), as a Model 3 set takes them.
    pub(crate) fn cli_game_started(&mut self) {
        if let Some(names) = self.opts.more.cheats.take() {
            if let Some(s) = &mut self.session {
                s.set_cheats(&names);
                println!("cheats        {}", names.join(", "));
            }
        }
        if let Some(file) = self.opts.more.load_state.take() {
            self.load_file(&file, &format!("Loaded {}", file.display()));
        }
    }
}

/// `remodel-play`'s help: the options (Model 2's parser's, then those the
/// Model 3 player brought), the boards' differences from the tables
/// above, and a Model 3 set's keys.
pub(crate) fn usage(options: &str) -> String {
    let mut out = String::from(options);
    out.push_str(MORE_HELP);
    out.push_str(
        "\nBoards: every option works for both boards' games but these, refused with
a message when --game or --model3 names a set of the other board (and noted
when the launcher chooses the game):\n",
    );
    for b in [Board::Model2, Board::Model3] {
        out.push_str(&format!("  {} only:\n", b.name()));
        for (names, why) in b.only() {
            out.push_str(&wrap(&format!("{}: {why}", names.join(", ")), 4, 78));
        }
    }
    out.push_str(MODEL3_KEYS);
    out
}

/// `text` wrapped at `width`, every line indented `indent`.
fn wrap(text: &str, indent: usize, width: usize) -> String {
    let (mut out, mut line) = (String::new(), String::new());
    for word in text.split(' ') {
        if !line.is_empty() && indent + line.len() + 1 + word.len() > width {
            out.push_str(&format!("{}{line}\n", " ".repeat(indent)));
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push_str(&format!("{}{line}\n", " ".repeat(indent)));
    }
    out
}

const MORE_HELP: &str = "
More options (both boards unless \"Boards\" below says):
  --model3 SET [PARENT...]
                     play Model 3 set SET with no launcher behind it, as
                     remodel-play-m3 SET does; it must be the first argument,
                     the sets it borrows chips from after it
  --load-state FILE  with --game: start from this save state
  --cheats NAME,..   with --game: the set's cheats on from the start (its poke
                     table's names; docs/play.md, \"Cheats\"); the menu's
                     Cheats page turns them on and off. Not with --record,
                     --replay or link play
  --sound-db N, --music-db N
                     the sound board's and the music board's level in dB,
                     one at a time (as --mix SFX:MUSIC)
  --scale N          the 3D picture at the board's lines times N, 1 to 8 (as
                     --render boardN)
  --aspect W:H       Model 3: the picture as wide as W:H, from 4:3 to 32:9,
                     whatever the window's shape, showing more of the scene
                     at the sides (beside fit, 4:3 and 16:9)
  --refresh HZ       the display's refresh rate when the window system does
                     not say it (a headless compositor's output)
  --stats            Model 3: a line a second: the board model's time, the
                     pictures asked for, listed and drawn
  --keys SCRIPT      Model 3: switches and dials by frame, as m3-boot's
                     (FRAME:NAME[*FRAMES],FRAME:dialN=HH)
  --quick-save-at F, --quick-load-at F
                     as F5 or F9 pressed at frame F (a Model 3 set's end
                     report then has the machine's and the sound boards'
                     state hashes; link play says the combined hash at
                     each)
  --reset-at F       as the menu's Start the game over chosen at frame F; --frames
                     then counts from the reset
  --kept FILE        Model 3: what the cabinet keeps with the power off
                     (settings, backup memory, clock), read at the start and
                     written at the end (default: model3/SET/SET.kept in the
                     data folder, none with --eeprom); a new cabinet of a
                     linked game is first set to stand alone
  --eeprom FILE      Model 3: the settings EEPROM, read at the start and
                     written at the end
  --home DIR         Model 3: the set's folder for its saves and the picture
                     it was left at (default: model3/SET/ in the data folder)

REMODEL_M3_ARGS=\"--frames 600 --stats\" gives every Model 3 set this player
starts those options too (a scripted run through the launcher).
";

const MODEL3_KEYS: &str = "
A Model 3 set's keys (the menu's Controls page changes them): C or 5 coin,
Enter or 1 start, F1 service, F2 test, and the player's own (Esc, F5 to F11).
  Fighting: arrows, X punch, V kick, Z guard, A escape.
  Striker: arrows, Z short pass, X long pass, V shoot.
  spikeout: arrows, X beat, V charge, Z jump, A shift.
  Driving: left and right the wheel, up the gas, down the brake,
           V B N M the views, A and Z a gear up and down, and for scud,
           daytona2 and srally2 Q W E R the gears and X neutral (the lever
           starts there),
           Space the handbrake (harley: the rear brake), M harley's music.
  Gun:     the mouse aims, its left button shoots and its right reloads
           (oceanhun: the left and right shots, also Z and X).
  von2:    the left lever W A S D, Q its shot, E its turbo;
           the right lever the arrows, . its shot, / its turbo.
  skichamp: left and right lean the skis (the inclining and the swing
           together), Z and X the left and right pole, Q and W select 1
           and 2 (start is select 3).
  magtruck: up the lever (pump it), Space the foot pedal.
  bass:    arrows the rod (up raises it: sharply as a bass bites to hook it),
           W A S D the stick, Space reels, X casts, Z selects.
  swtrilgy: arrows the stick, X or Space fire 0, Z fire 1, A and S event 0
           and 1.
";

/// A `remodel-play --model3` command line (the set, then options) read by
/// the player's one parser and check, as `main` reads it, and the session
/// it gives (for tests; `Settings::default` as the settings).
#[cfg(test)]
pub(crate) fn model3_line(given: Vec<String>) -> Result<m3::Args, String> {
    let mut s = Settings::default();
    let o = crate::options(&mut s, given.clone())?;
    check(&given, &o, &s, true)?;
    Ok(model3(&o, &s, model3_launch(&o)))
}

/// `--model3 SET [PARENT...]`'s session: the command line's set, its files
/// as given, else the cabinet's kept file in the data folder as the
/// launcher keeps it ([`default_kept`]; `m3::home_of` finds its home from
/// the kept file).
pub(crate) fn model3_launch(o: &Options) -> Launch {
    let m = &o.more;
    let set = m.names.first().map_or("", String::as_str);
    let kept = default_kept(set, m.kept.as_deref(), m.eeprom.as_deref(), &crate::settings::data_dir());
    let load = m3::start_file(set, kept.as_deref(), m.home.as_deref(), o.start_from, o.players);
    Launch { names: m.names.clone(), kept, home: None, load, from_launcher: false, cli_set: true }
}

/// The kept file of `--model3 SET` with no `--kept`: the launcher's, in the
/// data folder `data` (`m3::launch::kept_file`), so a new cabinet of a
/// linked racer is set to stand alone the first time it is played from
/// any entry point (`m3::power_on`), and keeps its settings after. Until
/// 2026-12-26 there was none, so `remodel-play --model3 scud` (and `make
/// hidden-play M3=1`) booted a new cabinet as the game ships it, a linked
/// master, to `NETWORK BOARD NOT PRESENT` every time. None with `--eeprom`:
/// the caller gives the cabinet's settings itself. `--kept` itself is
/// taken over this ([`model3`]).
fn default_kept(set: &str, kept: Option<&Path>, eeprom: Option<&Path>, data: &Path) -> Option<PathBuf> {
    match (kept, eeprom) {
        (Some(k), _) => Some(k.to_path_buf()),
        (None, Some(_)) => None,
        (None, None) => Some(m3::launch::kept_file(data, set)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<(Options, Settings), String> {
        let given: Vec<String> = line.split_whitespace().map(String::from).collect();
        let model3 = given.first().is_some_and(|a| a == "--model3");
        let given: Vec<String> = given.into_iter().skip(usize::from(model3)).collect();
        let mut s = Settings::default();
        let o = crate::options(&mut s, given.clone())?;
        check(&given, &o, &s, model3)?;
        Ok((o, s))
    }

    fn refused(line: &str) -> String {
        match parse(line) {
            Ok(_) => panic!("{line}: taken"),
            Err(e) => e,
        }
    }

    /// `--game SET` with a Model 3 set: the player's options reach the set
    /// (they used to be dropped: `make play GAME=vf3a JIT=0` ran the JIT),
    /// and `--frames` ends its run.
    #[test]
    fn a_model_3_set_by_game_takes_the_players_options() {
        let (o, s) = parse("--game vf3a --no-jit --no-sound --frames 600 --aa 4 --run-ahead 2 --sound-db 3").unwrap();
        let e = romset::catalogue::model3("vf3a").unwrap();
        let launch =
            Launch { names: vec![e.id.into()], kept: None, home: None, load: None, from_launcher: true, cli_set: true };
        let a = model3(&o, &s, launch);
        assert!(!a.jit && !a.sound);
        assert_eq!(a.frames, Some(600));
        assert_eq!(a.cli.get("aa").map(String::as_str), Some("4"));
        assert_eq!(a.cli.get("run_ahead").map(String::as_str), Some("2"));
        assert_eq!(a.cli.get("sfx_db").map(String::as_str), Some("3"));
        // Another set from the launcher later: the run's options, not the script.
        let launch = Launch {
            names: vec!["scud".into()],
            kept: None,
            home: None,
            load: None,
            from_launcher: true,
            cli_set: false,
        };
        let a = model3(&o, &s, launch);
        assert!(!a.jit && a.frames.is_none());
    }

    /// One parser for `--model3` too: the set's names, its options, and
    /// the Model 2 player's (`--mix`, `--render`) meaning the same.
    #[test]
    fn model3_reads_the_one_command_line() {
        let a = model3_line(
            "scudj scud --kept k --mix 2:-9 --scale 3 --aspect 21:9 --stats --keys 10:coin1 --frames 9"
                .split_whitespace()
                .map(String::from)
                .collect(),
        )
        .unwrap();
        assert_eq!(a.names, ["scudj", "scud"]);
        assert_eq!(a.kept.as_deref(), Some(std::path::Path::new("k")));
        assert_eq!((a.cli["sfx_db"].as_str(), a.cli["music_db"].as_str()), ("2", "-9"));
        assert_eq!(a.cli["render"], "board3");
        assert_eq!(a.cli["wide"], "true");
        assert!(a.aspect_wide.is_some_and(|r| (r - 21.0 / 9.0).abs() < 1e-6));
        assert!(a.stats && a.keys.len() == 1 && a.frames == Some(9));
        // --start-from: the set's own saves, beside its kept file.
        let a =
            model3_line(["vf3a", "--kept", "d/vf3a.kept", "--start-from", "slot2"].map(String::from).to_vec()).unwrap();
        assert_eq!(a.load.as_deref(), Some(std::path::Path::new("d/vf3a/saves/slot2.save")));
        assert!(model3_line(vec![]).is_err(), "a set is needed");
    }

    /// Every way a player starts a Model 3 set gives its cabinet a kept
    /// file, so a new one of a linked racer is set to stand alone the first
    /// time (`m3::power_on`, `model3::kept::alone`): `--model3 SET` with no
    /// `--kept` had none, and a new `scud` booted as a linked master to
    /// `NETWORK BOARD NOT PRESENT` (2026-12-26).
    #[test]
    fn a_model_3_cabinet_always_has_a_kept_file() {
        let data = Path::new("d");
        let launcher = Path::new("d/model3/scud/scud.kept");
        assert_eq!(m3::launch::kept_file(data, "scud"), launcher);
        // `--model3 scud`: the launcher's file.
        assert_eq!(default_kept("scud", None, None, data).as_deref(), Some(launcher));
        // `--kept` (`make m3-play`'s M3_KEPT): that one.
        assert_eq!(default_kept("scud", Some(Path::new("k")), None, data).as_deref(), Some(Path::new("k")));
        assert_eq!(
            default_kept("scud", Some(Path::new("k")), Some(Path::new("e")), data).as_deref(),
            Some(Path::new("k"))
        );
        // `--eeprom` alone: the caller's settings, no kept file of its own.
        assert_eq!(default_kept("scud", None, Some(Path::new("e")), data), None);
        // Through the parser: `--model3 scud` has a kept file, in the data
        // folder's model3/scud/, and its saves beside it.
        let a = model3_line(["scud", "--start-from", "slot1"].map(String::from).to_vec()).unwrap();
        let kept = a.kept.expect("a kept file");
        assert!(kept.ends_with("model3/scud/scud.kept"), "{}", kept.display());
        assert_eq!(a.load.as_deref(), Some(kept.parent().unwrap().join("saves/slot1.save").as_path()));
    }

    /// Each option works on both boards or is refused for the other's
    /// games, saying which board it is for.
    #[test]
    fn an_option_for_the_other_board_is_refused() {
        let e = refused("--game vf3a --geo chip");
        assert!(e.contains("--geo is for Model 2 games only") && e.contains("vf3a is a Model 3 set"), "{e}");
        let e = refused("--model3 vf3a --link-pack none");
        assert!(e.contains("Model 2 games only"), "{e}");
        // Link play's sound is both boards' (`link::Audio`).
        assert!(parse("--game scud --players 2 --link-audio mix").is_ok());
        // Link play is both boards' (docs/model3-link.md, step 6).
        assert!(parse("--game scud --players 2 --link-layout side").is_ok());
        assert!(parse("--game scud --host 47890 --net-players 2 --name a").is_ok());
        assert!(refused("--model3 scud --join 127.0.0.1:47890").contains("--game SET"));
        let e = refused("--game daytona --stats");
        assert!(e.contains("--stats is for Model 3 sets only") && e.contains("daytona is a Model 2 game"), "{e}");
        assert!(parse("--game daytona --keys 10:coin1").is_err());
        assert!(parse("--game daytona --aspect 21:9").is_err());
        // 16:9 is a shape the setting has (`settings::Aspect`): both boards.
        assert!(parse("--game daytona --aspect 16:9").is_ok() && parse("--game vf3a --aspect 16:9").is_ok());
        assert!(parse("--game vf3a --render 75").is_err());
        assert!(parse("--game vf3a --render board2").is_ok());
        // Both boards.
        for opt in ["--no-jit", "--frames 9", "--seconds 2", "--fast", "--scale 2", "--sound-db 1", "--refresh 60"] {
            assert!(parse(&format!("--game vf3a {opt}")).is_ok(), "{opt} on Model 3");
            assert!(parse(&format!("--game daytona {opt}")).is_ok(), "{opt} on Model 2");
        }
        // A set's options want a set; the launcher's run takes the rest.
        assert!(refused("--load-state x.save").contains("give --game SET"));
        assert!(parse("--geo chip --stats").is_ok());
        // Positional names are --model3's alone.
        assert!(refused("vf3a").contains("unknown option vf3a"));
        assert!(parse("--model3 vf3a --game scud").is_err());
    }

    #[test]
    fn cheats_are_checked_against_the_sets_table() {
        let e = refused("--game vf3a --cheats nonesuch");
        assert!(e.contains("vf3a has no cheat named nonesuch"), "{e}");
        assert!(parse("--game vf3a --cheats x --record").is_err());
        assert!(parse("--game vf3a --load-state s --start-from quick").is_err());
    }

    /// Every option in the tables is one the parser reads, and the help
    /// names them all.
    #[test]
    fn the_tables_name_real_options_and_the_help_has_them() {
        let help = usage(crate::USAGE);
        for b in [Board::Model2, Board::Model3] {
            for (names, _) in b.only() {
                for n in *names {
                    assert!(help.contains(n), "{n} in the help");
                }
            }
        }
        for opt in ["--load-state", "--cheats", "--stats", "--keys", "--kept", "--model3", "--refresh"] {
            assert!(help.contains(opt), "{opt}");
        }
    }

    #[test]
    fn remodel_m3_args_adds_to_every_session() {
        let mut a = model3_line(vec!["vf3a".into(), "--frames".into(), "5".into()]).unwrap();
        env_options(&mut a, "--frames 600 --stats --fast --aa 4").unwrap();
        assert!(a.frames == Some(600) && a.stats && a.fast && a.cli["aa"] == "4");
        assert!(env_options(&mut a, "--geo chip").is_err());
    }
}
