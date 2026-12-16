//! `link-run`: several real machines of one game in one process, joined by
//! a link hub (`model2::link::LinkHub`), run in lockstep a frame at a time.
//! Experimental and headless (docs/hw/link-board.md, section 8a): it writes
//! side-by-side pictures of every machine's screen and a log of the
//! handshake, the nodes' states and what they put in their blocks.

use super::*;
use model2::link::LinkHub;
use romset::LinkPlay;

const USAGE_LINK: &str = "usage: remodel --game G link-run [--nodes N] [--frames F] [--input0 S --input1 S ...]
        [--delay D] [--link-types 1,2,..] [--eeprom FILE] [--base-byte OFF:V] [--free-play] [--log-words] [--coverage] [--coverage-from F] [--geo-at F] [--beat-until F]
        [--shot-every K] [--shot-at F,F,..]
        [--log-every K] [--trace NODE] [--drop-at F] [--freeze NODE:F] [--leave NODE:F] [--save-at F FILE] [--load FILE]
  --input S    inputs for every node without its own --inputN (as `run`'s --input)
  --link-types the role setting patched into each node's settings (the game's own values: srallyc LINK TYPE 1 CAR 1 (master), 2 CAR 2, ..; daytona link ID 1 MASTER, 2 SLAVE; default the game's, master first)
  --geo-at F   write node 0's geometry port writes of frame F to geo-trace-0.txt
  --beat-until F   stop flipping bit 7 of 0x1A14002 every frame at F (a test; daytona's handshake needs it, docs/hw/link-board.md section 10)
  --coverage   write each node's executed instruction addresses to coverage-N.txt
  --log-words  log every change of a block word (by default only for games whose block layout is known, minus the moving numbers)
  --eeprom     the settings record to start from (default: the game's defaults); the user's files are never written
  --base-byte OFF:V set byte OFF of the starting settings, checksum fixed (a test: a setting that is not the default)
  --free-play  set the game's own FREE PLAY coin setting in every node's settings (no coins to start a game; srallyc, daytona)
  --set-byte N:OFF:V   set byte OFF of node N's settings image (before the CRC is fixed)
  --delay-at F:D[,..]  D becomes D from boundary F (a session's delay changes: what `link-net` logs as `delay D -> D' from frame F`)
  --delay-to N:D[,..]  the other nodes' blocks reach node N D frames late (a test)
  --skew A,B,..        node i starts running A frames late (a test)
  --ids A,B,..         hand out these node IDs in place of master first (a test)
  --layout L           received-block order, 3 (default: own block last, 1-based IDs) or older guesses 0-2
  --dump-at F,..       write every node's block and received blocks at those frames
  --beat-phase C     cycles after the vblank at which the heartbeat bit flips (default model2::bus::LINK_BEAT_PHASE; 99999999 is the old flip at the frame boundary: a test)
  --changes-from F   from frame F to the end, find the 16-bit words of work RAM that go up by exactly one in at least 20% of the frames, and write them with that share to counters-N.txt (the game's logic tick counters: docs/hw/link-board.md section 10.7)
  --ram-dump N:ADDR:FILE, --watch N:ADDR   dump a node's memory at the end / log the writes to a word
  --leave NODE:F   node NODE leaves after its record of frame F (a player who quit or dropped out): from F + 1 its records are repeats of frame F's, as the hub of a networked session does for the agreed drop frame (repeatable; the node's own machine goes on, its state is not meant to be compared)
  --ghost freeze|mirror|down, --ghost-keep A:B,.. --ghost-sum OFF   how a node that left shows (default: the game's own, a copy of the lowest node still playing; docs/hw/link-board.md section 12.3): experiments
  --fresh-hub          with --load: lose the board's state (only the machines were saved)
";

/// The ghost options over the game's own (`--ghost`, `--ghost-keep`, `--ghost-sum`: experiments).
fn set_ghost(hub: &mut LinkHub, a: &Args) {
    if let Some(g) = a.ghost {
        hub.ghost = g;
    }
    if let Some(k) = &a.ghost_keep {
        hub.ghost_keep = k.clone();
    }
    if a.ghost_sum.is_some() {
        hub.ghost_sum = a.ghost_sum;
    }
}

fn u32at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn f32at(b: &[u8], o: usize) -> f32 {
    f32::from_bits(u32at(b, o))
}

/// What a block holds, as far as the game's layout is known (docs/hw/link-board.md sections 4 and 10).
fn block_summary(b: &[u8], p: &LinkPlay) -> String {
    let (Some(_), Some(_)) = (p.state_off, p.pos_off) else {
        return format!("{:08x} {:08x} {:08x} {:08x}", u32at(b, 0), u32at(b, 4), u32at(b, 8), u32at(b, 12));
    };
    format!(
        "id {} car {} st {} seed {:#x} pos ({:.1},{:.1},{:.1}) clk {}",
        u16::from_le_bytes([b[0], b[1]]),
        u16::from_le_bytes([b[2], b[3]]),
        u32at(b, 0x18),
        u32at(b, 0x1c),
        f32at(b, 0x28),
        f32at(b, 0x2c),
        f32at(b, 0x30),
        u32at(b, 0x19c)
    )
}

struct Args {
    nodes: usize,
    frames: u64,
    delay: usize,
    types: Option<Vec<u8>>,
    log_words: bool,
    coverage: bool,
    cov_from: u64,
    beat_until: u64,
    geo_trace: u64,
    eeprom: Option<PathBuf>,
    base_byte: Option<(usize, u8)>,
    free_play: bool,
    shot_every: u64,
    shot_at: Vec<u64>,
    log_every: u64,
    trace: Option<usize>,
    drop_at: u64,
    freeze: Option<(usize, u64)>,
    leave: Vec<(usize, u64)>,
    ghost: Option<model2::link::Ghost>,
    ghost_keep: Option<Vec<(usize, usize)>>,
    ghost_sum: Option<usize>,
    save: Option<(u64, PathBuf)>,
    dump_at: Vec<u64>,
    set_bytes: Vec<(usize, usize, u8)>,
    fresh_hub: bool,
    layout: u8,
    delay_to: Vec<(usize, usize)>,
    delay_at: Vec<(u64, usize)>,
    skew: Vec<u64>,
    ids: Option<Vec<u8>>,
    ram_dump: Option<(usize, u32, PathBuf)>,
    watch: Option<(usize, u32)>,
    changes_from: Option<u64>,
    beat_phase: Option<u64>,
    load: Option<PathBuf>,
    inputs: Vec<Option<String>>,
}

fn parse(o: &Opts) -> Result<Args, String> {
    let mut a = Args {
        nodes: 2,
        frames: 3000,
        delay: 1,
        types: None,
        log_words: false,
        coverage: false,
        cov_from: 0,
        beat_until: 0,
        geo_trace: 0,
        eeprom: None,
        base_byte: None,
        free_play: false,
        shot_every: 0,
        shot_at: vec![],
        log_every: 0,
        trace: None,
        drop_at: 0,
        freeze: None,
        leave: vec![],
        ghost: None,
        ghost_keep: None,
        ghost_sum: None,
        save: None,
        dump_at: vec![],
        set_bytes: vec![],
        fresh_hub: false,
        layout: 3,
        delay_to: vec![],
        delay_at: vec![],
        skew: vec![0; 8],
        ids: None,
        ram_dump: None,
        watch: None,
        changes_from: None,
        beat_phase: None,
        load: None,
        inputs: vec![None; 8],
    };
    let mut it = o.args.iter().skip(1);
    let num = |s: Option<&String>, what: &str| -> Result<u64, String> {
        s.and_then(|s| parse_num(s)).map(u64::from).ok_or_else(|| format!("{what} wants a number"))
    };
    while let Some(f) = it.next() {
        match f.as_str() {
            "--nodes" => a.nodes = num(it.next(), f)? as usize,
            "--frames" => a.frames = num(it.next(), f)?,
            "--delay" => a.delay = num(it.next(), f)? as usize,
            "--shot-every" => a.shot_every = num(it.next(), f)?,
            "--log-every" => a.log_every = num(it.next(), f)?,
            "--trace" => a.trace = Some(num(it.next(), f)? as usize),
            "--drop-at" => a.drop_at = num(it.next(), f)?,
            "--shot-at" => {
                let v = it.next().ok_or("--shot-at wants frames")?;
                a.shot_at = v.split(',').filter_map(|x| parse_num(x).map(u64::from)).collect();
            }
            "--dump-at" => {
                let v = it.next().ok_or("--dump-at wants frames")?;
                a.dump_at = v.split(',').filter_map(|x| parse_num(x).map(u64::from)).collect();
            }
            "--ram-dump" => {
                let v = it.next().ok_or("--ram-dump wants NODE:ADDR:FILE")?;
                let mut p = v.splitn(3, ':');
                let (n, ad, f) = (p.next(), p.next(), p.next());
                let (Some(n), Some(ad), Some(f)) = (n.and_then(|x| x.parse().ok()), ad.and_then(parse_num), f) else {
                    return Err("--ram-dump wants NODE:ADDR:FILE".into());
                };
                a.ram_dump = Some((n, ad, PathBuf::from(f)));
            }
            "--beat-phase" => a.beat_phase = Some(num(it.next(), f)?),
            "--changes-from" => a.changes_from = Some(num(it.next(), f)?),
            "--watch" => {
                let v = it.next().ok_or("--watch wants NODE:ADDR")?;
                let (n, ad) = v.split_once(':').ok_or("--watch wants NODE:ADDR")?;
                a.watch =
                    Some((n.parse().map_err(|_| "--watch: bad node")?, parse_num(ad).ok_or("--watch: bad address")?));
            }
            "--ids" => {
                let v = it.next().ok_or("--ids wants a list")?;
                a.ids = Some(v.split(',').filter_map(|x| x.parse().ok()).collect());
            }
            "--skew" => {
                let v = it.next().ok_or("--skew wants a list")?;
                a.skew = v.split(',').filter_map(|x| x.parse().ok()).collect();
                a.skew.resize(8, 0);
            }
            "--delay-at" => {
                let v = it.next().ok_or("--delay-at wants FRAME:D[,FRAME:D]")?;
                for part in v.split(',').filter(|p| !p.is_empty()) {
                    let (f, d) = part.split_once(':').ok_or("--delay-at wants FRAME:D")?;
                    let (f, d): (u64, usize) = (
                        f.parse().map_err(|_| "--delay-at: bad frame")?,
                        d.parse().map_err(|_| "--delay-at: bad delay")?,
                    );
                    if !(1..=60).contains(&d) || a.delay_at.last().is_some_and(|l| l.0 >= f) || f < 2 {
                        return Err("--delay-at: frames in increasing order from 2, delays 1 to 60".into());
                    }
                    a.delay_at.push((f, d));
                }
            }
            "--delay-to" => {
                let v = it.next().ok_or("--delay-to wants NODE:D[,NODE:D]")?;
                for part in v.split(',') {
                    let (n, d) = part.split_once(':').ok_or("--delay-to wants NODE:D")?;
                    a.delay_to.push((
                        n.parse().map_err(|_| "--delay-to: bad node")?,
                        d.parse().map_err(|_| "--delay-to: bad delay")?,
                    ));
                }
            }
            "--layout" => a.layout = num(it.next(), f)? as u8,
            "--set-byte" => {
                let v = it.next().ok_or("--set-byte wants NODE:OFFSET:VALUE")?;
                let p: Vec<u32> = v.split(':').filter_map(parse_num).collect();
                let [n, off, val] = p[..] else { return Err("--set-byte wants NODE:OFFSET:VALUE".into()) };
                a.set_bytes.push((n as usize, off as usize, val as u8));
            }
            "--fresh-hub" => a.fresh_hub = true,
            "--log-words" => a.log_words = true,
            "--coverage" => a.coverage = true,
            "--geo-at" => a.geo_trace = num(it.next(), f)?,
            "--beat-until" => a.beat_until = num(it.next(), f)?,
            "--coverage-from" => {
                a.coverage = true;
                a.cov_from = num(it.next(), f)?;
            }
            "--link-types" => {
                let v = it.next().ok_or("--link-types wants a list")?;
                a.types = Some(v.split(',').filter_map(|x| x.parse().ok()).collect());
            }
            "--free-play" => a.free_play = true,
            "--eeprom" => a.eeprom = Some(PathBuf::from(it.next().ok_or("--eeprom wants a file")?)),
            "--base-byte" => {
                let v = it.next().ok_or("--base-byte wants OFF:V")?;
                let (o, x) = v.split_once(':').ok_or("--base-byte wants OFF:V")?;
                let n = |t: &str| t.strip_prefix("0x").map_or_else(|| t.parse::<u32>(), |h| u32::from_str_radix(h, 16));
                let (o, x) =
                    (n(o).map_err(|_| "--base-byte: bad offset")?, n(x).map_err(|_| "--base-byte: bad value")?);
                a.base_byte = Some((o as usize, x as u8));
            }
            "--freeze" => {
                let v = it.next().ok_or("--freeze wants NODE:FRAME")?;
                let (n, fr) = v.split_once(':').ok_or("--freeze wants NODE:FRAME")?;
                a.freeze = Some((
                    n.parse().map_err(|_| "--freeze: bad node")?,
                    fr.parse().map_err(|_| "--freeze: bad frame")?,
                ));
            }
            "--leave" => {
                let v = it.next().ok_or("--leave wants NODE:FRAME")?;
                let (n, fr) = v.split_once(':').ok_or("--leave wants NODE:FRAME")?;
                a.leave
                    .push((n.parse().map_err(|_| "--leave: bad node")?, fr.parse().map_err(|_| "--leave: bad frame")?));
            }
            "--ghost" => {
                a.ghost = Some(match it.next().map(|s| s.as_str()) {
                    Some("freeze") => model2::link::Ghost::Freeze,
                    Some("mirror") => model2::link::Ghost::Mirror,
                    Some("down") => model2::link::Ghost::Down,
                    _ => return Err("--ghost wants freeze, mirror or down".into()),
                })
            }
            "--ghost-keep" => {
                let v = it.next().ok_or("--ghost-keep wants A:B[,A:B..]")?;
                a.ghost_keep = Some(
                    v.split(',')
                        .filter_map(|x| x.split_once(':'))
                        .filter_map(|(x, y)| Some((parse_num(x)? as usize, parse_num(y)? as usize)))
                        .collect(),
                );
            }
            "--ghost-sum" => a.ghost_sum = Some(num(it.next(), f)? as usize),
            "--save-at" => {
                let fr = num(it.next(), f)?;
                a.save = Some((fr, PathBuf::from(it.next().ok_or("--save-at wants FRAME FILE")?)));
            }
            "--load" => a.load = Some(PathBuf::from(it.next().ok_or("--load wants a file")?)),
            s if s.starts_with("--input") && s.len() == 8 => {
                let n = (s.as_bytes()[7] as char).to_digit(10).ok_or("bad --inputN")? as usize;
                if n >= 8 {
                    return Err("--inputN: N is 0 to 7".into());
                }
                a.inputs[n] = Some(it.next().ok_or("--inputN wants a script")?.clone());
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    if !(1..=8).contains(&a.nodes) {
        return Err("--nodes: 1 to 8".into());
    }
    if a.types.as_ref().is_some_and(|t| t.len() < a.nodes) {
        return Err("--link-types: one per node".into());
    }
    Ok(a)
}

pub fn run(o: &Opts, roms: &RomSet) -> ExitCode {
    let a = match parse(o) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n{USAGE_LINK}");
            return ExitCode::FAILURE;
        }
    };
    match go(o, roms, &a) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Node `i`'s machine of a linked run of `play`'s game: the game's settings
/// image for its role (`base`: the settings to start from, `extra`: bytes set
/// before the CRC is fixed) loaded where the game keeps them, and a link board
/// joined to a hub. Shared by `link-run` and `link-net`, so the same node is
/// the same machine in both.
#[allow(clippy::too_many_arguments)]
pub(crate) fn node_machine(
    roms: &RomSet,
    o: &Opts,
    play: &LinkPlay,
    i: usize,
    nodes: usize,
    role: u8,
    base: Option<&[u8]>,
    extra: &[(usize, u8)],
) -> model2::Machine {
    let mut m = machine(roms);
    m.bus.geo.set_threaded(!o.single_thread);
    let set = play.node_set(i, nodes, extra);
    let image = play.settings.image(base, play.role_off, role, &set);
    m.bus.settings_load(play.settings.store, &image);
    let kind = m.bus.link.as_ref().map_or(romset::LinkBoard::Idle, |l| l.kind());
    m.bus.link = Some(model2::link::Link::new(kind).joined());
    m
}

/// `remodel --game G link-settings FILE`: check a settings image the game itself wrote (a
/// `run`'s `eeprom.bin`, a `link-run`'s `eeprom-N.bin`) against the game's `LinkPlay`
/// record: the checksum of each copy, and print the role bytes and the write counter. Exit
/// status 1 if a checksum is not what the data gives (`docs/hw/eeprom-records.md`).
pub(crate) fn settings(o: &Opts, roms: &RomSet) -> ExitCode {
    let Some(file) = o.args.get(1) else {
        eprintln!("usage: remodel --game G link-settings FILE");
        return ExitCode::from(2);
    };
    let Some(play) = romset::games::link_play(roms.game.id) else {
        eprintln!("{}: no link play data (crates/romset/src/games/link.rs)", roms.game.id);
        return ExitCode::from(2);
    };
    let image = match std::fs::read(file) {
        Ok(b) if b.len() >= play.settings.size.min(romset::EEPROM_BYTES) => b,
        Ok(_) => {
            eprintln!("{file}: too short for the record");
            return ExitCode::from(2);
        }
        Err(e) => {
            eprintln!("{file}: {e}");
            return ExitCode::from(2);
        }
    };
    let crc = &play.settings.crc;
    match crc.check(&image) {
        Ok(()) => {
            let ctr = if crc.kind == romset::SumKind::S32a {
                format!(", write counter {}", u32::from_le_bytes(image[crc.at + 4..crc.at + 8].try_into().unwrap()))
            } else {
                String::new()
            };
            let car = play.car_off.map_or(String::new(), |c| format!(", ID byte {:#x} = {}", c, image[c]));
            // Whether the record is on the game's FREE PLAY setting, as the game's own save wrote it.
            let free = match play.free_play {
                Some(fp) if fp.iter().all(|b| image.get(b.at) == Some(&b.on)) => ", free play",
                _ => "",
            };
            println!(
                "{}: checksums ok, role byte {:#x} = {}{car}{ctr}{free}",
                roms.game.id, play.role_off, image[play.role_off]
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("{}: checksum differs: {e}", roms.game.id);
            ExitCode::FAILURE
        }
    }
}

fn go(o: &Opts, roms: &RomSet, a: &Args) -> Result<(), String> {
    let play = romset::games::link_play(roms.game.id)
        .ok_or_else(|| format!("{}: no link play data (crates/romset/src/games/link.rs)", roms.game.id))?;
    if a.nodes > play.max_nodes {
        return Err(format!("{} links at most {} nodes", roms.game.id, play.max_nodes));
    }
    let types: Vec<u8> = a
        .types
        .clone()
        .unwrap_or_else(|| (0..a.nodes).map(|i| *play.roles.get(i).or(play.roles.last()).unwrap()).collect());
    let (tx_o, rx_o, blk) = (play.tx, play.rx, play.block);
    let dir = OUT_DIR.get().cloned().unwrap_or_else(|| PathBuf::from("out").join("link-run"));
    let frames_dir = dir.join("frames");
    let _ = std::fs::remove_dir_all(&frames_dir);
    std::fs::create_dir_all(&frames_dir).map_err(|e| e.to_string())?;
    let base = match &a.eeprom {
        Some(p) => Some(std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?),
        None => None,
    };
    let base = if a.free_play {
        if play.free_play.is_none() {
            return Err(format!("{}: no free play data (crates/romset/src/games/link.rs)", roms.game.id));
        }
        play.with_free_play(base.as_deref(), true)
    } else {
        base
    };
    let base = match a.base_byte {
        Some((at, v)) => Some(play.with_byte(base.as_deref(), at, v)),
        None => base,
    };
    let scripts: Vec<model2::input::InputScript> = (0..a.nodes)
        .map(|i| {
            let spec = a.inputs[i].as_deref().or(o.input.as_deref()).unwrap_or("");
            model2::input::InputScript::parse(spec, &roms.game.controls).map_err(|e| format!("input {i}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    let mut ms: Vec<model2::Machine> = (0..a.nodes)
        .map(|i| {
            let extra: Vec<(usize, u8)> = a.set_bytes.iter().filter(|b| b.0 == i).map(|b| (b.1, b.2)).collect();
            let mut m = node_machine(roms, o, play, i, a.nodes, types[i], base.as_deref(), &extra);
            m.coverage.enable(a.coverage);
            if let Some(l) = m.bus.link.as_mut() {
                l.beat_until = a.beat_until;
                if let Some(p) = a.beat_phase {
                    l.beat_phase = p;
                }
            }
            if let Some((_, ad)) = a.watch.filter(|w| w.0 == i) {
                m.bus.watch = Some(Box::new(model2::bus::Watch::word(ad)));
            }
            if a.trace == Some(i) {
                m.bus.link_trace = Some(Vec::new());
            }
            m
        })
        .collect();
    let mut hub = LinkHub::for_game(a.nodes, a.delay, play);
    hub.drop_at = a.drop_at;
    hub.freeze = a.freeze;
    set_ghost(&mut hub, a);
    for &(n, f) in &a.leave {
        if n < a.nodes {
            hub.leave(n, f);
        }
    }
    hub.layout = a.layout;
    for &(f, d) in &a.delay_at {
        hub.schedule_delay(f, d);
    }
    for &(n, d) in &a.delay_to {
        if n < a.nodes {
            hub.delays[n] = d.max(1);
        }
    }
    if let Some(ids) = &a.ids {
        if ids.len() != a.nodes {
            return Err("--ids: one per node".into());
        }
        hub.fixed_ids = Some(ids.clone());
    }
    let mut log = String::new();
    let mut blocks = String::new();
    // (last 16-bit words, frames each went up by one, frames counted) per node (`--changes-from`).
    let mut changes: Vec<(Vec<u16>, Vec<u32>, u64)> = (0..a.nodes).map(|_| (Vec::new(), Vec::new(), 0)).collect();
    let say = |log: &mut String, s: String| {
        println!("{s}");
        log.push_str(&s);
        log.push('\n');
    };
    if let Some(p) = &a.load {
        let data = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let raw = png::zlib::decompress(data.strip_prefix(b"LINKRUN-SAVE-2\n").ok_or("not a link-run save")?)
            .map_err(|e| format!("save damaged: {e}"))?;
        let mut at = 0usize;
        let take = |at: &mut usize| -> Result<&[u8], String> {
            let n = u64::from_le_bytes(raw.get(*at..*at + 8).ok_or("save truncated")?.try_into().unwrap()) as usize;
            let s = raw.get(*at + 8..*at + 8 + n).ok_or("save truncated")?;
            *at += 8 + n;
            Ok(s)
        };
        for m in ms.iter_mut() {
            let s = take(&mut at)?;
            m.load_state(s)?;
        }
        let h = take(&mut at)?.to_vec();
        let mut buses: Vec<&mut model2::bus::Model2Bus> = ms.iter_mut().map(|m| &mut m.bus).collect();
        hub = LinkHub::load(&h, &mut buses)?;
        hub.set_play(play);
        if a.fresh_hub {
            // Only the machines were saved: the board's own state is lost.
            hub = LinkHub::for_game(a.nodes, a.delay, play);
            for &(f, d) in &a.delay_at {
                hub.schedule_delay(f, d);
            }
            for m in ms.iter_mut() {
                if let Some(l) = m.bus.link.as_mut() {
                    (l.started, l.master) = (false, false);
                }
            }
        }
        hub.drop_at = a.drop_at;
        hub.freeze = a.freeze;
        set_ghost(&mut hub, a);
        for &(n, f) in &a.leave {
            if n < a.nodes {
                hub.leave(n, f);
            }
        }
        hub.layout = a.layout;
        for (m, s) in ms.iter_mut().zip(&scripts) {
            s.apply(m.frames, &mut m.bus);
        }
        say(&mut log, format!("state         loaded {} (frame {})", p.display(), ms[0].frames));
    }
    say(
        &mut log,
        format!(
            "link-run      {} {} nodes, delay {}, link types {:?}",
            roms.game.id,
            a.nodes,
            a.delay,
            &types[..a.nodes]
        ) + &a.delay_at.iter().map(|(f, d)| format!(", D = {d} from frame {f}")).collect::<String>(),
    );
    let mut last_state = vec![u32::MAX; a.nodes];
    let mut last_rx = vec![u32::MAX; a.nodes];
    // The received block that is the node's own echo.
    let own_k = if a.layout == 3 { a.nodes - 1 } else { 0 };
    let mut last_tx: Vec<Vec<u8>> = vec![vec![0; blk]; a.nodes];
    let started = std::time::Instant::now();
    let mut frame = ms[0].frames;
    let mut step = 0u64;
    while frame < a.frames {
        step += 1;
        for (i, m) in ms.iter_mut().enumerate() {
            // A node held in reset for `skew` steps boots that much later than the first.
            if step < a.skew[i] {
                continue;
            }
            let f0 = m.frames;
            while m.frames == f0 {
                m.run_slice(u64::MAX).map_err(|s| format!("node {i} stopped: {s:?}"))?;
            }
        }
        frame = ms[0].frames;
        let _ = step;
        let mut buses: Vec<&mut model2::bus::Model2Bus> = ms.iter_mut().map(|m| &mut m.bus).collect();
        for l in hub.exchange(frame, &mut buses) {
            say(&mut log, format!("frame {frame:>6}: {l}"));
        }
        let mut line = String::new();
        for (i, m) in ms.iter().enumerate() {
            let Some(ram) = m.bus.link_ram() else { continue };
            let (ready, id, total) = (ram[0], ram[2], ram[3]);
            let tx = &ram[tx_o..tx_o + blk];
            let st = u32at(tx, 0x18);
            if st != last_state[i] {
                say(
                    &mut log,
                    format!(
                        "frame {frame:>6}: node {i} state {} -> {st} (ready {ready} id {id} total {total}) own: {}",
                        last_state[i] as i32,
                        block_summary(tx, play)
                    ),
                );
                last_state[i] = st;
            }
            // Every change of a word of the node's block outside the car's moving
            // numbers (the position and wheel floats, the race clock).
            for w in (0..blk).step_by(4) {
                if !a.log_words && play.state_off.is_none() {
                    break;
                }
                if !a.log_words && ((0x24..0x80).contains(&w) || w == 0x19c || w == 0x18) {
                    continue;
                }
                if tx[w..w + 4] != last_tx[i][w..w + 4] {
                    say(
                        &mut log,
                        format!(
                            "frame {frame:>6}: node {i} block word {w:#05x}: {:#x} -> {:#x}",
                            u32at(&last_tx[i], w),
                            u32at(tx, w)
                        ),
                    );
                }
            }
            last_tx[i].copy_from_slice(tx);
            if a.nodes > 1 {
                let other = if own_k == 0 { 1 } else { 0 };
                let rx1 = &ram[rx_o + other * blk..rx_o + (other + 1) * blk];
                let s1 = u32at(rx1, play.state_off.unwrap_or(0));
                if s1 != last_rx[i] {
                    say(
                        &mut log,
                        format!(
                            "frame {frame:>6}: node {i} sees the other at state {s1}: {}",
                            block_summary(rx1, play)
                        ),
                    );
                    last_rx[i] = s1;
                }
            }
            if hub.is_ready() && (a.log_every == 0 || frame.is_multiple_of(a.log_every)) {
                let mut s = format!(" | n{i} {}", block_summary(tx, play));
                for k in (0..a.nodes).filter(|&k| k != own_k) {
                    s.push_str(&format!(
                        " ; rx{k} {}",
                        block_summary(&ram[rx_o + k * blk..rx_o + (k + 1) * blk], play)
                    ));
                }
                line.push_str(&s);
            }
        }
        if !line.is_empty() {
            blocks.push_str(&format!("f{frame}{line}\n"));
        }
        if a.changes_from.is_some_and(|f| frame >= f) {
            // Words of work RAM that went up by exactly one since the last frame.
            for (i, m) in ms.iter().enumerate() {
                let ram = m.bus.memory_at(0x0050_0000).unwrap_or(&[]);
                let c = &mut changes[i];
                // The first frame only sets the baseline; it is not compared.
                let first = c.0.len() != ram.len() / 2;
                if first {
                    c.0 = vec![0; ram.len() / 2];
                    c.1 = vec![0; ram.len() / 2];
                }
                for (k, w) in ram.as_chunks::<2>().0.iter().enumerate() {
                    let v = u16::from_le_bytes(*w);
                    if !first && v == c.0[k].wrapping_add(1) {
                        c.1[k] += 1;
                    }
                    c.0[k] = v;
                }
                if !first {
                    c.2 += 1;
                }
            }
        }
        if a.dump_at.contains(&frame) {
            for (i, m) in ms.iter().enumerate() {
                if let Some(ram) = m.bus.link_ram() {
                    let mut t = String::new();
                    for (k, blk) in ram[tx_o..rx_o + a.nodes * blk].chunks(blk).enumerate() {
                        t.push_str(&format!(
                            "block {}\n",
                            if k == 0 { "tx".to_string() } else { format!("rx{}", k - 1) }
                        ));
                        for (n, w) in blk.chunks(16).enumerate() {
                            t.push_str(&format!(
                                "{:03x}: {}\n",
                                n * 16,
                                w.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
                            ));
                        }
                    }
                    let _ = std::fs::write(dir.join(format!("blocks-{frame}-n{i}.txt")), t);
                }
            }
        }
        if let Some((at, path)) = a.save.as_ref().filter(|s| s.0 == frame) {
            let mut raw = Vec::new();
            for m in ms.iter_mut() {
                let s = m.save_state();
                raw.extend((s.len() as u64).to_le_bytes());
                raw.extend(s);
            }
            let buses: Vec<&mut model2::bus::Model2Bus> = ms.iter_mut().map(|m| &mut m.bus).collect();
            let h = hub.save(&buses);
            raw.extend((h.len() as u64).to_le_bytes());
            raw.extend(h);
            let mut out = b"LINKRUN-SAVE-2\n".to_vec();
            out.extend(png::zlib::compress(&raw));
            std::fs::write(path, &out).map_err(|e| format!("{}: {e}", path.display()))?;
            say(&mut log, format!("state         saved {} at frame {at} ({} KB)", path.display(), out.len() / 1024));
        }
        if a.geo_trace != 0 {
            if frame == a.geo_trace {
                ms[0].bus.geo_trace = Some(Vec::new());
            } else if frame == a.geo_trace + 1 {
                if let Some(t) = ms[0].bus.geo_trace.take() {
                    let text: String = t.iter().map(|(a, v)| format!("{a:08x} {v:08x}\n")).collect();
                    let _ = std::fs::write(dir.join("geo-trace-0.txt"), text);
                }
            }
        }
        if a.cov_from != 0 && frame == a.cov_from {
            for m in ms.iter_mut() {
                m.coverage.clear();
            }
        }
        for (m, s) in ms.iter_mut().zip(&scripts) {
            s.apply(m.frames, &mut m.bus);
        }
        if (a.shot_every > 0 && frame.is_multiple_of(a.shot_every)) || a.shot_at.contains(&frame) {
            shot(&mut ms, &frames_dir.join(format!("{frame:06}.png")));
        }
    }
    shot(&mut ms, &frames_dir.join("final.png"));
    if let Some((n, ad, f)) = &a.ram_dump {
        if let Some(mem) = ms.get(*n).and_then(|m| m.bus.memory_at(*ad)) {
            let _ = std::fs::write(f, mem);
            say(&mut log, format!("ram dump      node {n} {ad:#x}: {} bytes to {}", mem.len(), f.display()));
        }
    }
    if let Some((n, ad)) = a.watch {
        if let Some(hits) = ms.get(n).and_then(|m| m.bus.watch.as_ref()).map(|w| &w.hits) {
            for &(t, ip, addr, v, sz, _) in hits.iter().take(400) {
                say(
                    &mut log,
                    format!(
                        "watch node {n} {ad:#x}: frame {:>6} ip {ip:#x} {addr:#010x} <- {v:#x} ({sz} bytes)",
                        t / model2::bus::FRAME_CYCLES
                    ),
                );
            }
        }
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for (i, m) in ms.iter_mut().enumerate() {
        m.bus.geo.sync();
        let sh = m.bus.state_hash();
        say(&mut log, format!("node {i}        state hash {sh:016x} ({} frames, ip {:#x})", m.frames, m.cpu.ip));
        h = linknet::fnv(h, &sh.to_le_bytes());
        if a.coverage {
            let cov: String = m.coverage.iter().map(|x| format!("{x:08x}\n")).collect();
            let _ = std::fs::write(dir.join(format!("coverage-{i}.txt")), cov);
        }
        let store = m.bus.settings_dump(play.settings.store, play.settings.size);
        let _ = std::fs::write(dir.join(format!("eeprom-{i}.bin")), store);
        if let Some(t) = &m.bus.link_trace {
            let text: String = t
                .iter()
                .map(|x| {
                    format!(
                        "{:>6} +{:06} ip {:08x} {} {:08x} {} {:0w$x}\n",
                        x.cycle / model2::bus::FRAME_CYCLES,
                        x.cycle % model2::bus::FRAME_CYCLES,
                        x.ip,
                        if x.write { "W" } else { "R" },
                        x.addr,
                        x.size,
                        x.value,
                        w = x.size as usize * 2
                    )
                })
                .collect();
            let _ = std::fs::write(dir.join(format!("link-trace-{i}.txt")), text);
        }
    }
    let buses: Vec<&mut model2::bus::Model2Bus> = ms.iter_mut().map(|m| &mut m.bus).collect();
    h = linknet::fnv(h, &hub.save(&buses));
    if a.changes_from.is_some() {
        for (i, c) in changes.iter().enumerate() {
            let text: String =
                c.1.iter()
                    .enumerate()
                    .filter(|&(_, &n)| u64::from(n) * 10 >= c.2 * 2)
                    .map(|(k, &n)| format!("{:08x} {:.3}\n", 0x0050_0000 + k * 2, f64::from(n) / c.2.max(1) as f64))
                    .collect();
            let _ = std::fs::write(dir.join(format!("counters-{i}.txt")), text);
        }
    }
    say(&mut log, format!("combined hash {h:016x}"));
    say(
        &mut log,
        format!("host time     {:.1}s for {frame} frames of {} nodes", started.elapsed().as_secs_f64(), a.nodes),
    );
    let _ = std::fs::write(dir.join("link-run.log"), log);
    let _ = std::fs::write(dir.join("blocks.txt"), blocks);
    Ok(())
}

/// Every node's screen, side by side, to a PNG.
pub(crate) fn shot(ms: &mut [model2::Machine], path: &Path) {
    let mut views = Vec::new();
    for m in ms.iter_mut() {
        m.bus.geo.sync();
        println!("shot          {}: frame {}, {} geometry words in the frame's stream; geo words {}, TGP fault {:?}, empty copro reads {} {:?}", path.display(), m.frames, m.bus.geo.engine().stream.len(), m.bus.geo_words, m.bus.tgp_fault, m.bus.copro_empty_reads, m.bus.copro_empty_by_ip.iter().take(4).collect::<Vec<_>>());
        views.push(render(m, None, path));
    }
    let (w, h) = (views[0].0.width, views[0].0.height);
    let gap = 4usize;
    // One row up to four screens, then rows of four.
    let cols = views.len().min(4);
    let rows = views.len().div_ceil(cols);
    let tw = w * cols + gap * (cols - 1);
    let th = h * rows + gap * (rows - 1);
    let mut rgb = vec![40u8; tw * th * 3];
    for (n, (_, px)) in views.iter().enumerate() {
        let (cx, cy) = (n % cols, n / cols);
        for y in 0..h {
            let dst = ((cy * (h + gap) + y) * tw + cx * (w + gap)) * 3;
            rgb[dst..dst + w * 3].copy_from_slice(&px[y * w * 3..(y + 1) * w * 3]);
        }
    }
    let _ = std::fs::write(path, png::encode_rgb(tw, th, &rgb));
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_default_records_check_out() {
        // The CRC of a record the game itself wrote (link type 0), docs/hw/link-board.md section 2.
        let p = romset::games::link_play("srallyc").unwrap();
        let mut e = p.settings.image(None, p.role_off, 0, &[]);
        assert_eq!((e[0], e[1]), (0x71, 0xad));
        e = p.settings.image(Some(&e), p.role_off, 1, &[]);
        assert_eq!(e[0x0b], 1);
        assert_eq!(p.settings.crc.compute(&e), u16::from_le_bytes([e[0], e[1]]));
        // Daytona's own default record (the manifest's, link ID SINGLE) keeps its CRC.
        let p = romset::games::link_play("daytona").unwrap();
        let e = p.settings.image(None, p.role_off, 0, &[]);
        assert_eq!((e[8], e[9]), (0x31, 0x3c));
    }
}
