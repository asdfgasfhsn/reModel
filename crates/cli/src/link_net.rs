//! `link-net`: one machine of a linked game on this host, the others on
//! other hosts, the link board's blocks carried between them over UDP
//! (`crates/linknet`, docs/hw/link-board.md section 12). Headless, scripted
//! inputs, for testing two processes on one machine over loopback (with
//! fault injection) and for trying a real network. The machine is the same
//! one `link-run` builds for the node, so the same inputs and delay give the
//! same state hash.

use super::link_run::{node_machine, shot};
use super::*;
use linknet::{Config, Faults, Host, HostStatus, Join, JoinStatus, NetLink, Step};
use model2::link::LinkHub;
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

const USAGE_NET: &str = "usage: remodel --game G link-net (--host [PORT] | --join HOST:PORT | --browse [SECS]) [--nodes N] [--frames F] [--input S]
        [--delay D] [--auto-delay [MIN:MAX]] [--net-delay sharp|smooth] [--name NAME] [--no-mdns] [--bind IP] [--timeout S] [--check-every F] [--lobby-wait S] [--eeprom FILE]
        [--shot-every K] [--shot-at F,F,..] [--leave-at F] [--hash-every K] [--realtime]
        [--latency MS] [--jitter MS] [--loss PCT] [--dup PCT] [--seed N] [--faults SPEC] [--corrupt-rx-at F] [--tamper-byte OFF:V]
        [--write-settings FILE [--base-byte OFF:V]] [--fallback]
  --host [PORT]   host the session (default port 47890) and wait for --nodes N - 1 players (default 2); this host runs node 1 (CAR 1, the master)
  --join H:P      join the host at H:P; the host assigns the node
  --browse [SECS] list the hosts found on the network (mDNS and broadcast) for SECS seconds (default 3) and exit; says for each whether this machine can join it
  --name NAME     the player's user name (default: Player); at most 16 characters
  --no-mdns       host/browse: broadcast discovery only, no mDNS
  --delay D       host: the link delay D in frames (default: from the measured round trip). D = 1 means no slack
  --auto-delay [MIN:MAX]  host: let D follow the network (up to the lateness of the others' records as soon as it is above D, down after a calm spell; default 2:8); `--delay D` is where it starts
  --net-delay sharp|smooth  host: how D follows it (default sharp: the 95th percentile of about 10 s, at most 5, down once the last 5 s have fitted a lower D for 2 s; smooth: the 99th percentile, up to 8, down after 30 s calm); every host measures the host's way
  --delay-plan F:D[,..]   host, a test: announce D becoming D at the host's frame F (the change takes effect a few frames later, on every host)
  --frames F      end after this many frames (every host should give the same)
  --input S       scripted inputs as `run`'s --input, for this host's machine
  --timeout S     silence that ends the session (default 12)
  --check-every F frames between state checks (default 60, 0 off)
  --free-play     host: set the game's own FREE PLAY coin setting in the settings every node starts from
  --eeprom FILE   host: the settings file all nodes start from, the game's own store (EEPROM, I/O board record, backup SRAM; default: the game's defaults)
  --fallback      host: a --eeprom file that is not this game's record starts the session from the defaults, as the player does (default: an error)
  --write-settings FILE  write the game's settings file in its store (the defaults, with --base-byte OFF:V set and the checksum fixed) and exit: a test's host file
  --realtime      run at the arcade's 57.524 frames a second on the player's pacer (frames when due, the session pumped every 2 ms): the holds of that pacing, though without the player's schedule slip, so a host that starts ahead stays ahead
  --leave-at F    say goodbye and stop at frame F (a test)
  fault injection on what this host sends (tests): --latency/--jitter MS added one way, --loss/--dup PCT, --seed;
  --faults SPEC       the same and more as `REMODEL_NET_FAULTS`: presets (wifi-good, wifi-busy, wifi-bad, wifi-spiky), burst loss, reordering, stalls, phases over time (e.g. `wifi-busy,seed=3` or `seed=5;20:clean;15:wifi-bad`; docs/play.md, Test hooks); use it instead of the flags above
  --starve H:F        hold this host's records from frame F back from host H (a test of the leave agreement: the others must relay them)
  --corrupt-rx-at F   damage the record received for frame F (a test of the state check)
  --tamper-byte OFF:V set byte OFF of this machine's settings image after agreeing them (a test: the host refuses)
";

struct Args {
    host: Option<u16>,
    join: Option<String>,
    browse: Option<f32>,
    no_mdns: bool,
    nodes: usize,
    frames: u64,
    delay: Option<usize>,
    auto: Option<(usize, usize)>,
    profile: linknet::Profile,
    plan: Vec<(u64, usize)>,
    name: String,
    bind: String,
    timeout: f32,
    check_every: u16,
    lobby_wait: f32,
    eeprom: Option<PathBuf>,
    free_play: bool,
    shot_every: u64,
    shot_at: Vec<u64>,
    leave_at: u64,
    hash_every: u64,
    ram_trace: bool,
    realtime: bool,
    faults: Faults,
    /// --latency, --jitter, --loss or --dup was given.
    flag_shapes: bool,
    tamper: Option<(usize, u8)>,
    base_byte: Option<(usize, u8)>,
    fallback: bool,
    write_settings: Option<PathBuf>,
}

fn parse(o: &Opts) -> Result<Args, String> {
    let mut a = Args {
        host: None,
        join: None,
        browse: None,
        no_mdns: false,
        nodes: 2,
        frames: 3000,
        delay: None,
        auto: None,
        profile: linknet::Profile::default(),
        plan: vec![],
        name: String::new(),
        bind: "0.0.0.0".into(),
        timeout: linknet::SILENCE_TIMEOUT.as_secs_f32(),
        check_every: 60,
        lobby_wait: 120.0,
        eeprom: None,
        free_play: false,
        shot_every: 0,
        shot_at: vec![],
        leave_at: 0,
        hash_every: 0,
        ram_trace: false,
        realtime: false,
        faults: Faults::default(),
        flag_shapes: false,
        tamper: None,
        base_byte: None,
        fallback: false,
        write_settings: None,
    };
    let args: Vec<&String> = o.args.iter().skip(1).collect();
    let mut i = 0;
    let next = |i: &mut usize, f: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i).map(|s| s.to_string()).ok_or_else(|| format!("{f} wants a value"))
    };
    while i < args.len() {
        let f = args[i].as_str();
        let num = |s: String| s.parse::<u64>().map_err(|_| format!("{f} wants a number"));
        let flt =
            |s: String| s.parse::<f32>().ok().filter(|n| n.is_finite()).ok_or_else(|| format!("{f} wants a number"));
        match f {
            "--host" => {
                let port = match args.get(i + 1).and_then(|s| s.trim_start_matches(':').parse::<u16>().ok()) {
                    Some(p) => {
                        i += 1;
                        p
                    }
                    None => linknet::DEFAULT_PORT,
                };
                a.host = Some(port);
            }
            "--join" => a.join = Some(next(&mut i, f)?),
            "--browse" => {
                let secs = match args.get(i + 1).and_then(|s| s.parse::<f32>().ok()) {
                    Some(v) => {
                        i += 1;
                        v
                    }
                    None => 3.0,
                };
                a.browse = Some(secs);
            }
            "--no-mdns" => a.no_mdns = true,
            "--nodes" => a.nodes = num(next(&mut i, f)?)? as usize,
            "--frames" => a.frames = num(next(&mut i, f)?)?,
            "--delay" => a.delay = Some(num(next(&mut i, f)?)? as usize),
            "--auto-delay" => {
                let (lo, hi) = match args.get(i + 1).filter(|s| s.contains(':')) {
                    Some(v) => {
                        i += 1;
                        let (l, h) = v.split_once(':').unwrap();
                        (
                            l.parse().map_err(|_| "--auto-delay wants MIN:MAX")?,
                            h.parse().map_err(|_| "--auto-delay wants MIN:MAX")?,
                        )
                    }
                    None => (linknet::AUTO_MIN, linknet::AUTO_MAX),
                };
                a.auto = Some((lo, hi));
            }
            "--net-delay" => {
                a.profile = linknet::Profile::parse(&next(&mut i, f)?).ok_or("--net-delay wants sharp or smooth")?
            }
            "--delay-plan" => {
                for part in next(&mut i, f)?.split(',').filter(|p| !p.is_empty()) {
                    let (fr, d) = part.split_once(':').ok_or("--delay-plan wants FRAME:D")?;
                    a.plan.push((
                        fr.parse().map_err(|_| "--delay-plan: bad frame")?,
                        d.parse().map_err(|_| "--delay-plan: bad delay")?,
                    ));
                }
            }
            "--name" => a.name = next(&mut i, f)?,
            "--bind" => a.bind = next(&mut i, f)?,
            "--timeout" => a.timeout = flt(next(&mut i, f)?)?,
            "--check-every" => a.check_every = num(next(&mut i, f)?)? as u16,
            "--lobby-wait" => a.lobby_wait = flt(next(&mut i, f)?)?,
            "--free-play" => a.free_play = true,
            "--eeprom" => a.eeprom = Some(PathBuf::from(next(&mut i, f)?)),
            "--fallback" => a.fallback = true,
            "--write-settings" => a.write_settings = Some(PathBuf::from(next(&mut i, f)?)),
            "--base-byte" => {
                let v = next(&mut i, f)?;
                let p: Vec<u32> = v.split(':').filter_map(parse_num).collect();
                let [off, val] = p[..] else { return Err("--base-byte wants OFFSET:VALUE".into()) };
                a.base_byte = Some((off as usize, val as u8));
            }
            "--shot-every" => a.shot_every = num(next(&mut i, f)?)?,
            "--shot-at" => {
                a.shot_at = next(&mut i, f)?.split(',').filter_map(|x| x.parse().ok()).collect();
            }
            "--leave-at" => a.leave_at = num(next(&mut i, f)?)?,
            "--hash-every" => a.hash_every = num(next(&mut i, f)?)?,
            "--ram-trace" => a.ram_trace = true,
            "--realtime" => a.realtime = true,
            _ if fault_option(f, &mut || next(&mut i, f), &mut a.faults, &mut a.flag_shapes)? => {}
            "--tamper-byte" => {
                let v = next(&mut i, f)?;
                let p: Vec<u32> = v.split(':').filter_map(parse_num).collect();
                let [off, val] = p[..] else { return Err("--tamper-byte wants OFFSET:VALUE".into()) };
                a.tamper = Some((off as usize, val as u8));
            }
            other => return Err(format!("unknown option {other}")),
        }
        i += 1;
    }
    if a.browse.is_some() {
        if a.host.is_some() || a.join.is_some() {
            return Err("--browse is on its own (no --host or --join)".into());
        }
    } else if a.write_settings.is_some() {
        // Writes the file and exits: no session.
    } else if a.host.is_some() == a.join.is_some() {
        return Err("give --host, --join or --browse".into());
    }
    if a.flag_shapes && !a.faults.phases.is_empty() {
        return Err("--latency, --jitter, --loss and --dup change the base conditions, which the phases of --faults replace: put them in the phases".into());
    }
    if !(2..=8).contains(&a.nodes) {
        return Err("--nodes: 2 to 8".into());
    }
    Ok(a)
}

/// A fault injection option (`--faults SPEC` through `linknet::Faults`, `--latency`,
/// `--jitter`, `--loss`, `--dup`, `--seed`, `--starve H:F`, `--corrupt-rx-at F`) into `faults`,
/// its value from `value`: whether `f` was one. `shapes` is set by the four flags that change the
/// base conditions (which `--faults`' phases replace). `m3-link-net` takes the same.
pub(super) fn fault_option(
    f: &str,
    value: &mut dyn FnMut() -> Result<String, String>,
    faults: &mut Faults,
    shapes: &mut bool,
) -> Result<bool, String> {
    let num = |s: String| s.parse::<u64>().map_err(|_| format!("{f} wants a number"));
    let flt = |s: String| s.parse::<f32>().ok().filter(|n| n.is_finite()).ok_or_else(|| format!("{f} wants a number"));
    match f {
        "--faults" => {
            let (starve, corrupt) = (faults.starve, faults.corrupt_frame);
            *faults = Faults::parse_checked(&value()?).map_err(|e| format!("--faults: {}", e.1))?;
            (faults.starve, faults.corrupt_frame) = (starve, corrupt);
        }
        "--latency" | "--jitter" | "--loss" | "--dup" => {
            let v = flt(value()?)?;
            *match f {
                "--latency" => &mut faults.latency_ms,
                "--jitter" => &mut faults.jitter_ms,
                "--loss" => &mut faults.loss_pct,
                _ => &mut faults.dup_pct,
            } = v;
            *shapes = true;
        }
        "--seed" => faults.seed = num(value()?)?,
        "--starve" => {
            let v = value()?;
            let p: Vec<u64> = v.split(':').filter_map(|x| x.parse().ok()).collect();
            let [h, fr] = p[..] else { return Err("--starve wants HOST:FRAME".into()) };
            faults.starve = Some((h as usize, fr));
        }
        "--corrupt-rx-at" => faults.corrupt_frame = num(value()?)?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn run(o: &Opts, roms: &RomSet) -> ExitCode {
    let a = match parse(o) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n{USAGE_NET}");
            return ExitCode::FAILURE;
        }
    };
    match go(o, roms, &a) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn go(o: &Opts, roms: &RomSet, a: &Args) -> Result<ExitCode, String> {
    let play = romset::games::link_play(roms.game.id)
        .ok_or_else(|| format!("{}: no link play data (crates/romset/src/games/link.rs)", roms.game.id))?;
    if a.nodes > play.max_nodes {
        return Err(format!("{} links at most {} nodes", roms.game.id, play.max_nodes));
    }
    let dir = OUT_DIR.get().cloned().unwrap_or_else(|| PathBuf::from("out").join("link-net"));
    let frames_dir = dir.join("frames");
    std::fs::create_dir_all(&frames_dir).map_err(|e| e.to_string())?;
    let cfg = Config {
        game: roms.game.id.to_string(),
        rom_hash: linknet::rom_hash(roms),
        version: env!("CARGO_PKG_VERSION").to_string(),
        name: linknet::name_or_default(&a.name),
        block: play.block as u16,
        max_hosts: play.max_nodes,
        fps: model2::pacing::FPS,
        faults: a.faults.clone(),
        timeout: Duration::from_secs_f32(a.timeout),
        check_every: a.check_every,
    };
    if let Some(secs) = a.browse {
        return browse(&cfg, secs, a.no_mdns);
    }
    println!("link-net      player name {}", cfg.name);
    // The master's settings: the file given (the game's store: EEPROM, I/O board record or SRAM image).
    // Unless `--fallback` is given a file that is not this game's record is an error; with it the
    // session starts from the defaults and says so, as the player does. Free play goes on top.
    let file = match &a.eeprom {
        Some(p) => Some(std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?),
        None => None,
    };
    // Free play is part of the master's settings, so every host runs it and the settings hash covers it.
    if a.free_play && play.free_play.is_none() {
        return Err(format!("{}: no free play data (crates/romset/src/games/link.rs)", roms.game.id));
    }
    let (base_file, why) = play.host_base(file.as_deref(), None, a.free_play);
    if let Some(why) = why {
        if !a.fallback {
            return Err(format!("--eeprom: not this game's settings ({why})"));
        }
        println!("link-net      settings file not used ({why}); starting from the game's defaults");
    }
    if let Some(out) = &a.write_settings {
        // A test's settings file in the game's store: the defaults (or `--eeprom`'s) with `--base-byte`, checksum fixed.
        let mut img = match a.base_byte {
            Some((at, v)) => play.with_byte(base_file.as_deref(), at, v),
            None => play.settings.image(base_file.as_deref(), play.role_off, play.settings.record[play.role_off], &[]),
        };
        if play.has_sram_part() {
            // The EEPROM's own 128 bytes: the SRAM part of the image is `sram.bin`'s.
            img.truncate(romset::EEPROM_BYTES);
        }
        if play.settings.store == romset::SettingsStore::BackupRam {
            img.resize(romset::kept::SRAM_BYTES, play.settings.fill);
        }
        std::fs::write(out, &img).map_err(|e| format!("{}: {e}", out.display()))?;
        println!("link-net      wrote {} ({} bytes)", out.display(), img.len());
        return Ok(ExitCode::SUCCESS);
    }
    let hash_for = |p: &linknet::Params, h: usize| {
        linknet::settings_hash(play, p.base.as_deref(), p.hosts[h].nodes[0] as usize, p.nodes(), &[])
    };

    let extra: Vec<(usize, u8)> = a.tamper.into_iter().collect();
    // This host's settings from the master's, as they will be run (with any test tampering), and their hash.
    let own_hash = |p: &linknet::Params, h: usize| {
        linknet::settings_hash(play, p.base.as_deref(), p.hosts[h].nodes[0] as usize, p.nodes(), &extra)
    };
    let lobby = Lobby {
        tag: "link-net",
        game: roms.game.id,
        host: a.host,
        join: a.join.as_deref(),
        bind: &a.bind,
        mdns: !a.no_mdns,
        nodes: a.nodes,
        delay: a.delay,
        auto: a.auto,
        profile: a.profile,
        lobby_wait: a.lobby_wait,
    };
    let (sess, params) = connect(cfg, &lobby, base_file, &hash_for, &own_hash)?;
    run_session(o, roms, a, play, sess, params, &frames_dir)
}

/// How a session is set up: hosted on `host`'s port (waiting for `nodes` players) or joined at
/// `join`; the rest is the host's.
pub(super) struct Lobby<'a> {
    /// The command's name, for its log lines.
    pub tag: &'a str,
    pub game: &'a str,
    pub host: Option<u16>,
    pub join: Option<&'a str>,
    pub bind: &'a str,
    /// Advertise the hosted session on mDNS.
    pub mdns: bool,
    pub nodes: usize,
    pub delay: Option<usize>,
    pub auto: Option<(usize, usize)>,
    pub profile: linknet::Profile,
    pub lobby_wait: f32,
}

/// The setup: the lobby, the agreement on the settings (`host_hash`: what the host expects of
/// host H's settings; `own_hash`: this host's own, as it will run them), the start.
pub(super) fn connect(
    cfg: Config,
    l: &Lobby,
    base_file: Option<Vec<u8>>,
    host_hash: &dyn Fn(&linknet::Params, usize) -> u64,
    own_hash: &dyn Fn(&linknet::Params, usize) -> u64,
) -> Result<(linknet::Session, linknet::Params), String> {
    let tag = format!("{:<13}", l.tag);
    if let Some(port) = l.host {
        let ip: std::net::IpAddr = l.bind.parse().map_err(|_| format!("--bind {}: not an address", l.bind))?;
        let mut host =
            Host::bind(cfg, SocketAddr::new(ip, port)).map_err(|e| format!("cannot listen on {ip}:{port}: {e}"))?;
        if l.mdns {
            match host.advertise() {
                Ok(()) => {
                    println!("{tag} advertising {} on mDNS (port {})", linknet::mdns::SERVICE, host.local_addr().port())
                }
                Err(e) => println!("{tag} mDNS unavailable ({e}): hosts find this one by broadcast only"),
            }
        }
        let lan = linknet::lan_address().map(|i| i.to_string()).unwrap_or_else(|| "this machine's address".into());
        println!(
            "{tag} hosting {} on {} (join with --join {lan}:{})",
            l.game,
            host.local_addr(),
            host.local_addr().port()
        );
        host.set_auto_delay(l.auto);
        host.set_delay_profile(l.profile);
        let t = Instant::now();
        let mut full_at: Option<Instant> = None;
        let mut started = false;
        let mut lobby_names = host.names();
        loop {
            if host.names() != lobby_names {
                lobby_names = host.names();
                println!("{tag} lobby: {}", lobby_names.join(", "));
            }
            if !started && host.players() >= l.nodes {
                // Let the round trips settle for a moment.
                let at = *full_at.get_or_insert_with(Instant::now);
                if at.elapsed() > Duration::from_millis(1200) || l.delay.is_some() {
                    for (n, r) in host.joiners() {
                        println!("{tag} player {n}: round trip {} ms", r.map_or("?".into(), |r| format!("{r:.2}")));
                    }
                    host.start(l.delay, base_file.clone(), host_hash)?;
                    started = true;
                }
            }
            match host.poll() {
                HostStatus::Ready(s, p) => return Ok((*s, p)),
                HostStatus::Failed(e) => return Err(e),
                _ => {}
            }
            if !started && t.elapsed().as_secs_f32() > l.lobby_wait {
                return Err(format!("only {} of {} players joined in {} s", host.players(), l.nodes, l.lobby_wait));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    } else {
        let target = l.join.ok_or("give --host or --join")?;
        let addr = target
            .to_socket_addrs()
            .map_err(|e| format!("--join {target}: {e}"))?
            .next()
            .ok_or_else(|| format!("--join {target}: no such address"))?;
        let mut join = Join::connect(cfg, addr).map_err(|e| e.to_string())?;
        loop {
            match join.poll() {
                JoinStatus::Params(p) => {
                    join.accept(own_hash(&p, join.index()));
                }
                JoinStatus::Ready(s, p) => return Ok((*s, p)),
                JoinStatus::Failed(e) => return Err(e),
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn run_session(
    o: &Opts,
    roms: &RomSet,
    a: &Args,
    play: &'static romset::LinkPlay,
    sess: linknet::Session,
    params: linknet::Params,
    frames_dir: &Path,
) -> Result<ExitCode, String> {
    let me = sess.me;
    let node = params.hosts[me].nodes[0] as usize;
    let nodes = params.nodes();
    let delay = params.delay as usize;
    let role = *play.roles.get(node).or(play.roles.last()).unwrap();
    let extra: Vec<(usize, u8)> = a.tamper.into_iter().collect();
    let mut m = node_machine(roms, o, play, node, nodes, role, params.base.as_deref(), &extra);
    let script = model2::input::InputScript::parse(o.input.as_deref().unwrap_or(""), &roms.game.controls)
        .map_err(|e| format!("input: {e}"))?;
    let hub = LinkHub::for_game(nodes, delay, play);
    let mut net = NetLink::new(hub, sess);
    if net.decides() {
        net.plan = a.plan.clone();
    }
    let names: Vec<String> = net.sess.names().to_vec();
    println!(
        "link-net      {} node {node} of {nodes} (you are {}, player {}), delay D = {delay}{}, players {names:?}",
        roms.game.id,
        names[me],
        me + 1,
        match net.sess.adaptive {
            Some(_) => format!(
                " (automatic, {}, {}..{})",
                net.sess.params.profile.name(),
                net.delay_range().0,
                net.delay_range().1
            ),
            None => String::new(),
        }
    );
    // The machine is built: a peer not heard from yet is timed from here, not from the session's agreement.
    net.sess.begin();
    let started = Instant::now();
    let trace =
        a.ram_trace.then(|| std::io::BufWriter::new(std::fs::File::create(frames_dir.join("ram-trace.txt")).unwrap()));
    // The frames run on the player's pacer (`linknet::NetPacer`): with `--realtime` at the arcade
    // rate, frames due on its clock and the session pumped every 2 ms between them; without, as fast
    // as the others allow (a frame is always due).
    let mut pacer = linknet::NetPacer::new(model2::pacing::FPS);
    pacer.fast = !a.realtime;
    let last = if a.leave_at != 0 { a.leave_at.min(a.frames) } else { a.frames };
    pacer.stop_at = Some(last);
    let mut r = Frames {
        m: &mut m,
        net: &mut net,
        script: &script,
        a,
        frames_dir,
        nodes,
        trace,
        stall_since: None,
        stall_said: false,
        late: 0,
        latest: Duration::ZERO,
    };
    let mut end: Option<linknet::End> = None;
    // To the last frame's boundary too: a frame is counted when it has run, and its boundary
    // may still be held (`NetPacer::finished`).
    while !pacer.finished(r.m.frames) {
        let w = pacer.wake(&mut r).map_err(|s| format!("machine stopped: {s:?}"))?;
        if let Some(e) = w.end {
            end = Some(e);
            break;
        }
        let wait = w.at.saturating_duration_since(Instant::now());
        // (Without --realtime a held boundary is tried every 100 us, not the pacer's 500.)
        std::thread::sleep(if a.realtime { wait } else { wait.min(Duration::from_micros(100)) });
    }
    let left = end.is_none() && a.leave_at != 0 && r.m.frames >= a.leave_at;
    let (late, latest) = (r.late, r.latest);
    drop(r);
    if left {
        net.sess.bye("left");
    }
    if end.is_none() && !left {
        net.linger(a.frames, Duration::from_secs(3));
    }
    shot(std::slice::from_mut(&mut m), &frames_dir.join("final.png"));
    m.bus.geo.sync();
    println!("node {node}        state hash {:016x} ({} frames, ip {:#x})", m.bus.state_hash(), m.frames, m.cpu.ip);
    let secs = started.elapsed().as_secs_f64();
    let late_line = format!(
        "late frames {late} of {} (behind the 57.524 Hz schedule by over 4 ms of its own, longest {:.1} ms)",
        m.frames,
        latest.as_secs_f64() * 1000.0
    );
    report(&net, m.frames, model2::pacing::FPS, "link-net", Some(&late_line));
    println!("host time     {secs:.1}s for {} frames", m.frames);
    match end {
        Some(e) => {
            eprintln!("link-net: {e} (at frame {})", m.frames);
            Ok(ExitCode::from(2))
        }
        None => Ok(ExitCode::SUCCESS),
    }
}

/// The session's figures at the end (stalls, traffic, relays, the delay schedule), one line
/// each with the command's `tag`; `extra` after the stalls (`link-net-test` reads these lines,
/// and `m3-link-net`'s test reads the same).
pub(super) fn report(net: &NetLink, frames: u64, fps: f64, tag: &str, extra: Option<&str>) {
    let tag = format!("{tag:<13}");
    let (st, ss) = (&net.stalls, &net.sess.stats);
    let rtt = net.sess.worst_rtt().map_or("?".to_string(), |r| format!("{r:.2} ms"));
    println!(
        "{tag} stalls {} of {} boundaries ({:.1} ms in all, longest {:.1} ms), round trip {rtt}",
        st.stalls,
        st.boundaries,
        st.stall_time.as_secs_f64() * 1000.0,
        st.longest.as_secs_f64() * 1000.0
    );
    if !st.start_wait.is_zero() {
        println!(
            "{tag} start wait {:.1} s (the others' game loading; not in the stall counts)",
            st.start_wait.as_secs_f64()
        );
    }
    if let Some(line) = extra {
        println!("{tag} {line}");
    }
    let per_frame = |bytes: u64| bytes as f64 / frames.max(1) as f64;
    println!(
        "{tag} sent {} packets {:.1} KB ({:.0} bytes a frame, {:.1} KB/s at {:.1} frames/s), received {} packets {:.1} KB ({:.0} bytes a frame, {:.1} KB/s at {:.1} frames/s), duplicate records {}, malformed packets {}, dropped by fault injection {}, state checks passed {}",
        ss.pkts_tx,
        ss.bytes_tx as f64 / 1024.0,
        per_frame(ss.bytes_tx),
        per_frame(ss.bytes_tx) * fps / 1024.0,
        fps,
        ss.pkts_rx,
        ss.bytes_rx as f64 / 1024.0,
        per_frame(ss.bytes_rx),
        per_frame(ss.bytes_rx) * fps / 1024.0,
        fps,
        ss.dup_recs,
        ss.bad,
        ss.lost_by_fault,
        ss.checks_ok
    );
    if ss.relayed_tx + ss.relayed_rx > 0 {
        println!(
            "{tag} records of a player who left, relayed between the players left: sent {}, received {}",
            ss.relayed_tx, ss.relayed_rx
        );
    }
    if !net.history.is_empty() {
        let sched: Vec<String> = net.history.iter().map(|(f, d)| format!("{f}:{d}")).collect();
        println!("{tag} delay schedule (for link-run --delay-at): {}", sched.join(","));
    }
}

/// The machine as the pacer drives it: the frame, then its boundary and what follows it (the
/// trace, the scripted inputs for the next frame, hashes and pictures).
struct Frames<'a> {
    m: &'a mut model2::Machine,
    net: &'a mut NetLink,
    script: &'a model2::input::InputScript,
    a: &'a Args,
    frames_dir: &'a Path,
    nodes: usize,
    trace: Option<std::io::BufWriter<std::fs::File>>,
    /// The boundary now held, since when, and whether the wait has been reported.
    stall_since: Option<Instant>,
    stall_said: bool,
    /// Late frames (`--realtime`): frames started over `LATE` after they were due, and the
    /// latest start.
    late: u64,
    latest: Duration,
}

/// A frame that starts this long after it was due on the 57.524 Hz schedule is late (its own
/// work or a late wake-up, not a wait for another host: a held boundary starts the clock again).
const LATE: Duration = Duration::from_millis(4);

impl linknet::Runner for Frames<'_> {
    type Error = i960::cpu::Stop;

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn frames(&self) -> u64 {
        self.m.frames
    }

    fn run_frame(&mut self) -> Result<(), Self::Error> {
        let f0 = self.m.frames;
        while self.m.frames == f0 {
            self.m.run_slice(u64::MAX)?;
        }
        Ok(())
    }

    fn boundary(&mut self) -> linknet::Pass {
        let frame = self.m.frames;
        match self.net.boundary(frame, &mut [&mut self.m.bus]) {
            Step::Done(log) => {
                for l in log {
                    println!("frame {frame:>6}: {l}");
                }
                notices(self.net, frame);
                self.stall_since = None;
                self.stall_said = false;
                self.after_frame(frame);
                linknet::Pass::Done
            }
            Step::Stalled => {
                notices(self.net, frame);
                // A wait that does not end says what it waits for (once).
                let since = *self.stall_since.get_or_insert_with(Instant::now);
                if !self.stall_said && since.elapsed() > Duration::from_secs(3) {
                    self.stall_said = true;
                    let nodes = self.nodes;
                    println!(
                        "link-net      waiting at boundary {frame} for (node, frame) {:?}; drop frames {:?}",
                        self.net.hub.missing(frame, self.net.local_nodes()),
                        (0..nodes).map(|n| self.net.hub.left_at(n)).collect::<Vec<_>>()
                    );
                }
                linknet::Pass::Held
            }
            Step::End(e) => linknet::Pass::End(e),
        }
    }

    fn pump(&mut self) {
        self.net.pump();
        notices(self.net, self.m.frames);
    }

    fn keepalive(&mut self) {
        self.pump();
    }

    /// Late frames (`--realtime`; the pacer tells each frame, a catch-up's too): on a busy
    /// machine these hold the peers (no D cures that: the delay rule reads the records'
    /// lateness, in which a host's own late frame cancels out; `link-net-test` reads these lines).
    fn late(&mut self, behind: Duration) {
        if behind > LATE {
            self.late += 1;
            self.latest = self.latest.max(behind);
            println!("link-net      late at frame {} by {:.1} ms", self.m.frames + 1, behind.as_secs_f64() * 1000.0);
        }
    }
}

impl Frames<'_> {
    fn after_frame(&mut self, frame: u64) {
        let m = &mut *self.m;
        if let Some(t) = self.trace.as_mut() {
            use std::io::Write;
            let h = m.bus.link_ram().map_or(0, |r| linknet::fnv(linknet::FNV_START, r));
            let _ = writeln!(t, "{frame} {h:016x} {:#x}", m.cpu.ip);
        }
        self.script.apply(m.frames, &mut m.bus);
        let a = self.a;
        if a.hash_every > 0 && frame.is_multiple_of(a.hash_every) {
            m.bus.geo.sync();
            println!("frame {frame:>6}: state hash {:016x}", m.bus.state_hash());
        }
        if (a.shot_every > 0 && frame.is_multiple_of(a.shot_every)) || a.shot_at.contains(&frame) {
            shot(std::slice::from_mut(m), &self.frames_dir.join(format!("{frame:06}.png")));
        }
    }
}

/// What the session says about players leaving, one line each (`make link-net-test` reads them).
fn notices(net: &mut NetLink, frame: u64) {
    notices_as(net, frame, "link-net");
}

/// The same with the command's `tag` (`m3-link-net`'s too).
pub(super) fn notices_as(net: &mut NetLink, frame: u64, tag: &str) {
    let tag = format!("{tag:<13}");
    for n in net.take_notices() {
        match n {
            linknet::Notice::Left { name, lost, .. } => {
                println!(
                    "{tag} {name} {} (at boundary {frame})",
                    if lost { "lost: connection silent" } else { "left" }
                );
            }
            linknet::Notice::DelayChange { from, old, d, announced_at } => {
                println!("{tag} delay {old} -> {d} from frame {from} (announced with the record of frame {announced_at}, seen at boundary {frame})");
            }
            linknet::Notice::Dropped { name, frame: f, .. } => {
                println!("{tag} drop frame of {name}: {f} (agreed at boundary {frame}; rerun link-run with --leave NODE:{f})");
            }
        }
    }
}

/// `--browse`: the hosts found in `secs` seconds, one a line, with whether this machine could join each.
fn browse(cfg: &Config, secs: f32, no_mdns: bool) -> Result<ExitCode, String> {
    use linknet::{Browser, Discovery, Found};
    let mut browser = None;
    if !no_mdns {
        match Browser::start() {
            Ok(b) => browser = Some(b),
            Err(e) => println!("link-net      mDNS unavailable ({e}): looking by broadcast only"),
        }
    }
    let mut discovery = match Discovery::broadcast() {
        Ok(d) => Some(d),
        Err(e) => {
            println!("link-net      broadcast unavailable ({e})");
            None
        }
    };
    let (mut mdns_list, mut bc_list): (Vec<Found>, Vec<Found>) = (vec![], vec![]);
    let t = Instant::now();
    while t.elapsed().as_secs_f32() < secs {
        if let Some(b) = browser.as_mut() {
            mdns_list = b.poll();
        }
        if let Some(d) = discovery.as_mut() {
            bc_list = d.poll().to_vec();
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let list = linknet::merge(&[&mdns_list, &bc_list]);
    let mine = linknet::Mine { game: &cfg.game, version: &cfg.version, rom_hash: cfg.rom_hash };
    let have = |g: &str| romset::games::find(g).is_ok();
    println!("link-net      found {} host{} in {secs} s", list.len(), if list.len() == 1 { "" } else { "s" });
    for f in &list {
        let via = match (f.mdns, f.broadcast) {
            (true, true) => "mdns+broadcast",
            (true, false) => "mdns",
            _ => "broadcast",
        };
        let can = match linknet::blocker(f, &mine, &have) {
            None => "can join".to_string(),
            Some(why) => format!("cannot join: {why}"),
        };
        println!(
            "link-net      host {:?} game {} players {}/{} free {} addr {} version {} rom {} delay {} via {via}: {can}",
            f.name,
            f.game,
            f.players,
            f.max,
            f.max.saturating_sub(f.players),
            f.addr,
            f.version,
            f.rom_hash.map_or("?".to_string(), |h| format!("{h:016x}")),
            f.delay,
        );
    }
    Ok(ExitCode::SUCCESS)
}
