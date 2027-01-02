//! `m3-link-net`: one Model 3 machine of a linked set on this host, the
//! others on other hosts, its network board's blocks carried between them
//! over UDP in lockstep by the same session and driver Model 2's `link-net`
//! uses (`crates/linknet`: setup, `Session`, `NetLink` holding the
//! `LinkHub`), through the board's `LinkPort` (docs/model3-link.md,
//! "Network, headless"). Headless, scripted keys, for two processes on one
//! machine over loopback (with fault injection) and for trying a real
//! network. The machine is the one `m3-link-run` builds for the node, so the
//! same keys, kept file and delay give the same state hash.

use super::link_net::{connect, fault_option, notices_as, report, Lobby};
use super::m3_link_run::{follow_board, geometry, node_machine, status};
use linknet::{Config, Faults, NetLink, Step};
use model2::link::LinkHub;
use model3::keys::{apply as set_controls, parse as keys, Keys};
use model3::netboard::{self, NetBoard};
use model3::{rom, Machine};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// Model 3's frame rate, which the session's clocks and the pacer use.
const FPS: f64 = 60.0;

const TAG: &str = "m3-link-net";

const USAGE: &str = "usage: remodel m3-link-net SET [PARENT...] (--host [PORT] | --join HOST:PORT) [--nodes N] [--delay D]
       [--frames F] [--keys SCRIPT] [--kept FILE] [--dials HEX,..] [--no-jit] [--name NAME] [--bind IP]
       [--timeout S] [--check-every F] [--lobby-wait S] [--leave-at F] [--hash-every K] [--realtime]
       [--latency MS] [--jitter MS] [--loss PCT] [--dup PCT] [--seed N] [--faults SPEC] [--starve H:F] [--corrupt-rx-at F]
  --host [PORT]   host the session (default port 47890; no mDNS) and wait for --nodes N - 1 players (default 2); this host runs node 1
  --join H:P      join the host at H:P; the host assigns the node
  --delay D       host: the link delay D in frames (default: from the measured round trip)
  --keys, --kept  this machine's key script and kept file (its cabinet's role: node 1 MASTER, the others SLAVE with their car numbers)
  --leave-at F    say goodbye and stop at frame F (a test: the others go on, the leaver as the set's link play entry says)
  --hash-every K  print the state hash every K frames
  --realtime      run at 60 frames a second on the player's pacer (default: as fast as the others allow)
  the fault injection options are link-net's (on what this host sends)";

struct Args {
    set: String,
    parents: Vec<String>,
    host: Option<u16>,
    join: Option<String>,
    nodes: usize,
    frames: u64,
    delay: Option<usize>,
    keys: Keys,
    kept: Option<PathBuf>,
    dials: Vec<u8>,
    jit: bool,
    name: String,
    bind: String,
    timeout: f32,
    check_every: u16,
    lobby_wait: f32,
    leave_at: u64,
    hash_every: u64,
    realtime: bool,
    faults: Faults,
    flag_shapes: bool,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        set: String::new(),
        parents: Vec::new(),
        host: None,
        join: None,
        nodes: 2,
        frames: 3000,
        delay: None,
        keys: Keys::new(),
        kept: None,
        dials: Vec::new(),
        jit: true,
        name: String::new(),
        bind: "0.0.0.0".into(),
        timeout: 5.0,
        check_every: 60,
        lobby_wait: 120.0,
        leave_at: 0,
        hash_every: 0,
        realtime: false,
        faults: Faults::default(),
        flag_shapes: false,
    };
    let mut names = Vec::new();
    let mut i = 0;
    let next = |i: &mut usize, f: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i).cloned().ok_or_else(|| format!("{f} wants a value"))
    };
    while i < args.len() {
        let f = args[i].as_str();
        let num = |s: String| s.parse::<u64>().map_err(|_| format!("{f} wants a number"));
        let flt =
            |s: String| s.parse::<f32>().ok().filter(|n| n.is_finite()).ok_or_else(|| format!("{f} wants a number"));
        match f {
            "--host" => {
                a.host = Some(match args.get(i + 1).and_then(|s| s.trim_start_matches(':').parse::<u16>().ok()) {
                    Some(p) => {
                        i += 1;
                        p
                    }
                    None => linknet::DEFAULT_PORT,
                })
            }
            "--join" => a.join = Some(next(&mut i, f)?),
            "--nodes" => a.nodes = num(next(&mut i, f)?)? as usize,
            "--frames" => a.frames = num(next(&mut i, f)?)?,
            "--delay" => a.delay = Some(num(next(&mut i, f)?)?.clamp(1, 60) as usize),
            "--keys" => a.keys.extend(keys(&next(&mut i, f)?)?),
            "--kept" => a.kept = Some(next(&mut i, f)?.into()),
            "--dials" => {
                a.dials = next(&mut i, f)?
                    .split(',')
                    .map(|d| u8::from_str_radix(d, 16))
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--dials wants hex bytes with commas between")?
            }
            "--no-jit" => a.jit = false,
            "--name" => a.name = next(&mut i, f)?,
            "--bind" => a.bind = next(&mut i, f)?,
            "--timeout" => a.timeout = flt(next(&mut i, f)?)?,
            "--check-every" => a.check_every = num(next(&mut i, f)?)? as u16,
            "--lobby-wait" => a.lobby_wait = flt(next(&mut i, f)?)?,
            "--leave-at" => a.leave_at = num(next(&mut i, f)?)?,
            "--hash-every" => a.hash_every = num(next(&mut i, f)?)?,
            "--realtime" => a.realtime = true,
            _ if fault_option(f, &mut || next(&mut i, f), &mut a.faults, &mut a.flag_shapes)? => {}
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            name => names.push(name.to_string()),
        }
        i += 1;
    }
    let mut names = names.into_iter();
    a.set = names.next().ok_or("give the set")?;
    a.parents = names.collect();
    if a.host.is_some() == a.join.is_some() {
        return Err("give --host or --join".into());
    }
    if a.flag_shapes && !a.faults.phases.is_empty() {
        return Err("--latency, --jitter, --loss and --dup change the base conditions, which the phases of --faults replace: put them in the phases".into());
    }
    if !(2..=8).contains(&a.nodes) {
        return Err("--nodes: 2 to 8".into());
    }
    Ok(a)
}

/// A hash of the set's ROMs as the machine loads them, so two hosts agree only on the same
/// chips: the set's name, then the program, the data groups and the model ROM, each with its
/// length.
fn rom_hash(set: &str, roms: &rom::Roms) -> u64 {
    // The player's network game hashes the same parts (`m3::linked::rom_hash`), so the two join.
    let names: Vec<String> = (0..roms.data.len()).map(|g| format!("data{g}")).collect();
    let models: Vec<u8> = roms.models.iter().flat_map(|m| m.iter().flat_map(|w| w.to_le_bytes())).collect();
    let mut parts: Vec<(&str, &[u8])> = vec![("program", &roms.program[..])];
    for (name, data) in names.iter().zip(&roms.data) {
        parts.push((name, data.as_deref().map_or(&[][..], |d| &d[..])));
    }
    parts.push(("models", &models));
    linknet::parts_hash(set, &parts)
}

pub fn main(rom_dir: &std::path::Path, args: &[String]) -> ExitCode {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match go(rom_dir, &a) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn go(rom_dir: &std::path::Path, a: &Args) -> Result<ExitCode, String> {
    let play = romset::games::link_play(&a.set)
        .ok_or_else(|| format!("{}: no link play data (crates/romset/src/games/model3_link.rs)", a.set))?;
    if a.nodes > play.max_nodes {
        return Err(format!("{} links at most {} nodes", a.set, play.max_nodes));
    }
    let set = rom::Set::open(rom_dir, &a.set, &a.parents)?;
    let roms = rom::Roms::load(&set)?;
    let cfg = Config {
        game: a.set.clone(),
        rom_hash: rom_hash(&a.set, &roms),
        version: env!("CARGO_PKG_VERSION").to_string(),
        name: linknet::name_or_default(&a.name),
        block: play.block as u16,
        max_hosts: play.max_nodes,
        fps: FPS,
        faults: a.faults.clone(),
        timeout: Duration::from_secs_f32(a.timeout),
        check_every: a.check_every,
    };
    println!("{TAG:<13} player name {}", cfg.name);
    // Each cabinet's settings are its own kept file (`SettingsStore::Model3Kept`, an image of
    // size 0): what the hosts agree on is that empty image, the same for every node.
    debug_assert_eq!(play.settings.size, 0);
    let settings = linknet::fnv(linknet::FNV_START, &[]);
    let same = |_: &linknet::Params, _: usize| settings;
    let lobby = Lobby {
        tag: TAG,
        game: &a.set,
        host: a.host,
        join: a.join.as_deref(),
        bind: &a.bind,
        mdns: false,
        nodes: a.nodes,
        delay: a.delay,
        auto: None,
        profile: linknet::Profile::default(),
        lobby_wait: a.lobby_wait,
    };
    let (sess, params) = connect(cfg, &lobby, None, &same, &same)?;

    let me = sess.me;
    let node = params.hosts[me].nodes[0] as usize;
    let nodes = params.nodes();
    let delay = params.delay as usize;
    let (mut m, idle) = node_machine(&roms, &a.set, a.jit, &a.dials, a.kept.as_deref(), None, false)?;
    if let Some(file) = &a.kept {
        println!("node {node}: kept from {}", file.display());
    }
    let mut hub = LinkHub::new(nodes, delay);
    geometry(&mut hub, &a.set, None);
    let mut net = NetLink::new(hub, sess);
    let names: Vec<String> = net.sess.names().to_vec();
    println!(
        "{TAG:<13} {} node {node} of {nodes} (you are {}, player {}), delay D = {delay}, players {names:?}",
        a.set,
        names[me],
        me + 1
    );
    net.sess.begin();
    let started = Instant::now();
    let mut pacer = linknet::NetPacer::new(FPS);
    pacer.fast = !a.realtime;
    let last = if a.leave_at != 0 { a.leave_at.min(a.frames) } else { a.frames };
    pacer.stop_at = Some(last);
    let mut r = Frames {
        m: &mut m,
        net: &mut net,
        idle: &idle,
        keys: &a.keys,
        a,
        nodes,
        last_status: u16::MAX,
        stall_since: None,
    };
    let mut end: Option<linknet::End> = None;
    while !pacer.finished(r.m.frames) {
        let w = pacer.wake(&mut r).map_err(|s| format!("node {node} stopped: {s:?}"))?;
        if let Some(e) = w.end {
            end = Some(e);
            break;
        }
        let wait = w.at.saturating_duration_since(Instant::now());
        std::thread::sleep(if a.realtime { wait } else { wait.min(Duration::from_micros(100)) });
    }
    let left = end.is_none() && a.leave_at != 0 && r.m.frames >= a.leave_at;
    if left {
        net.sess.bye("left");
    }
    if end.is_none() && !left {
        net.linger(a.frames, Duration::from_secs(3));
    }
    let board = m.bus.net.as_ref().expect("a board");
    // In `m3-link-run`'s form, its node numbered from 0 as there.
    println!(
        "node {node}: status {}, {} commands, link frames {}, state hash {:016x}",
        status(board),
        board.commands,
        board.frames,
        m.hash()
    );
    report(&net, m.frames, FPS, TAG, None);
    println!("host time     {:.1}s for {} frames", started.elapsed().as_secs_f64(), m.frames);
    match end {
        Some(e) => {
            eprintln!("{TAG}: {e} (at frame {})", m.frames);
            Ok(ExitCode::from(2))
        }
        None => Ok(ExitCode::SUCCESS),
    }
}

/// The machine as the pacer drives it: the keys and the frame, then its boundary (the hub's
/// slots following the board, as `m3-link-run`'s do) and the log.
struct Frames<'a> {
    m: &'a mut Machine,
    net: &'a mut NetLink,
    idle: &'a model3::inputs::Inputs,
    keys: &'a Keys,
    a: &'a Args,
    nodes: usize,
    last_status: u16,
    stall_since: Option<Instant>,
}

impl linknet::Runner for Frames<'_> {
    type Error = model3::Stop;

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn frames(&self) -> u64 {
        self.m.frames
    }

    fn run_frame(&mut self) -> Result<(), Self::Error> {
        set_controls(self.m, self.idle, self.keys);
        self.m.run_frame()
    }

    fn boundary(&mut self) -> linknet::Pass {
        let frame = self.m.frames;
        let board: &mut NetBoard = self.m.bus.net.as_mut().expect("a board");
        if let Some(line) = follow_board(&mut self.net.hub, board, self.nodes, None) {
            println!("frame {frame}: {line}");
        }
        match self.net.boundary(frame, &mut [&mut *board]) {
            Step::Done(log) => {
                for l in log {
                    println!("frame {frame}: {l}");
                }
                notices_as(self.net, frame, TAG);
                self.stall_since = None;
                let s = board.register(netboard::STATUS);
                if s != self.last_status {
                    println!("frame {frame}: status {}", status(board));
                    self.last_status = s;
                }
                if self.a.hash_every > 0 && frame.is_multiple_of(self.a.hash_every) {
                    println!("frame {frame}: state hash {:016x}", self.m.hash());
                }
                linknet::Pass::Done
            }
            Step::Stalled => {
                notices_as(self.net, frame, TAG);
                let since = *self.stall_since.get_or_insert_with(Instant::now);
                if since.elapsed() > Duration::from_secs(3) {
                    self.stall_since = Some(Instant::now());
                    println!(
                        "{TAG:<13} waiting at boundary {frame} for (node, frame) {:?}",
                        self.net.hub.missing(frame, self.net.local_nodes())
                    );
                }
                linknet::Pass::Held
            }
            Step::End(e) => linknet::Pass::End(e),
        }
    }

    fn pump(&mut self) {
        self.net.pump();
        notices_as(self.net, self.m.frames, TAG);
    }

    fn keepalive(&mut self) {
        self.pump();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn options() {
        let a =
            parse(&s(&["scud", "--host", "--nodes", "2", "--delay", "3", "--loss", "5", "--kept", "m.kept"])).unwrap();
        assert_eq!(
            (a.set.as_str(), a.host, a.delay, a.faults.loss_pct),
            ("scud", Some(linknet::DEFAULT_PORT), Some(3), 5.0)
        );
        assert_eq!(a.kept.as_deref(), Some(std::path::Path::new("m.kept")));
        let a = parse(&s(&["scud", "--join", "127.0.0.1:5000", "--leave-at", "4500", "--seed", "7"])).unwrap();
        assert_eq!((a.join.as_deref(), a.leave_at, a.faults.seed), (Some("127.0.0.1:5000"), 4500, 7));
        assert!(parse(&s(&["scud"])).is_err(), "--host or --join");
        assert!(parse(&s(&["scud", "--host", "--join", "x:1"])).is_err());
        assert!(parse(&s(&["--host"])).is_err(), "a set");
    }

    /// The hub of a network run is set up as `m3-link-run`'s: the set's blocks, the board's
    /// slot order.
    #[test]
    fn the_hub_is_m3_link_runs() {
        let mut hub = LinkHub::new(2, 2);
        geometry(&mut hub, "scud", None);
        assert_eq!((hub.tx, hub.rx, hub.block, hub.layout), (0x100, 0x500, 0x400, netboard::LAYOUT));
    }
}
