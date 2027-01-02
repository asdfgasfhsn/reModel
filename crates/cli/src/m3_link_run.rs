//! `m3-link-run`: several Model 3 machines of one set in one process,
//! each with a network board (`model3::netboard`), joined by the link
//! hub Model 2's link play uses (`model2::link::LinkHub`, through
//! `romset::link_port::LinkPort`), run in lockstep a frame at a time
//! (docs/model3-link.md, step 3). Headless: it logs the hub's handshake
//! and each board's status, reads RAM and shared memory at frames, and
//! draws the machines' screens side by side.

use model2::link::{Ghost, LinkHub};
use model3::keys::{apply as set_controls, parse as keys, Keys};
use model3::netboard::{self, NetBoard};
use model3::{rom, Machine};
use std::path::PathBuf;

const USAGE: &str = "usage: remodel m3-link-run SET [PARENT...] [--nodes N] [--frames F] [--delay D]
       [--keys SCRIPT] [--keysN SCRIPT] [--kept FILE] [--keptN FILE] [--dials HEX,..]
       [--at F,F,.. --watch ADDR[:b|:w|:l],..] [--shots F,F,.. --shot-dir DIR [--shots-wide N,..]
       [--gpu-hud edges|center]] [--save-kept DIR] [--no-jit]
       [--leave NODE:F] [--ghost freeze|mirror|down] [--ghost-keep A:B,..] [--save-at F FILE] [--load FILE]
       [--roles] [--free-play] [--setN SET]
  --keysN, --keptN   node N's (from 0) key script and kept file, over --keys and --kept
  --setN SET         node N runs SET (a clone or the parent of the run's set: whether the two link)
  --roles            each node's kept file made node N of the run (0 the master, N car N + 1) as the
                     player sets a link session's cabinets (the file's settings must be the game's own:
                     a cabinet's that ran, as --save-kept writes them)
  --free-play        each node's kept file put on the game's own FREE PLAY coin setting, as the player
                     puts a link session's cabinets (wants --kept)
  --shots-wide N,..  each --shots screen also drawn on the GPU N points wider on each side
                     (FRAME-wN.png, the nodes side by side), with --gpu-hud edges the HUD at the
                     edges (each node's set's, as m3-boot --frames-wide and the player draw it)
  --watch            RAM (or the board's, 0xC0000000 on) values printed per node at the --at frames
  --save-kept DIR    write each node's kept file to DIR/nodeN.kept at the end
  --dump DIR         write each node's RAM, its board's program memory (as the board's 68000
                     sees it) and shared memory to DIR/nodeN.{ram,board,shared} at the end
  --leave NODE:F     node NODE leaves after its record of frame F (a player who quit or dropped out): from F + 1
                     the others see what --ghost says (default the set's own, from its link play entry); the
                     node's own machine goes on (repeatable); --ghost-keep the block's byte ranges a mirrored
                     leaver keeps (hex; over the entry's: experiments)
  --save-at F FILE   save every machine and the hub at frame F; --load FILE goes on from such a save
The end says each node's host time a frame (and the board's: the slower's) and its JIT's counts;
with --jit-cache DIR every node shares DIR/hot.txt's list, and REMODEL_PPC_JIT_BG=1 translates
on the workers as the player does (the same state hashes either way)";

struct Args {
    set: String,
    parents: Vec<String>,
    nodes: usize,
    frames: u64,
    delay: usize,
    keys: Vec<Option<Keys>>,
    all_keys: Keys,
    kept: Vec<Option<PathBuf>>,
    all_kept: Option<PathBuf>,
    dials: Vec<u8>,
    at: Vec<u64>,
    watch: Vec<Watch>,
    shots: Vec<u64>,
    out: Option<PathBuf>,
    /// `--shots-wide`: the shots drawn wider on the GPU too, by so many
    /// points each side; `--gpu-hud edges`: with the HUD at the edges.
    shots_wide: Vec<usize>,
    hud_edges: bool,
    save_kept: Option<PathBuf>,
    dump: Option<PathBuf>,
    jit: bool,
    /// The hub's order of the received blocks (`model2::link::source`), if
    /// not the board's (`NetBoard::hub_slots`).
    layout: Option<u8>,
    leave: Vec<(usize, u64)>,
    ghost: Option<Ghost>,
    ghost_keep: Option<Vec<(usize, usize)>>,
    save: Option<(u64, PathBuf)>,
    load: Option<PathBuf>,
    roles: bool,
    free_play: bool,
    /// A node's own set, over `set`.
    sets: Vec<Option<String>>,
}

/// A `--watch` value: an address (from `r13`'s value if `r13`, the games'
/// small data base), and a size in bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Watch {
    r13: bool,
    addr: u32,
    size: usize,
}

/// `--watch`'s `[r13+]ADDR[:b|:w|:l]` (a long by default).
fn watch(spec: &str) -> Result<Watch, String> {
    let (a, size) = match spec.rsplit_once(':') {
        Some((a, "b")) => (a, 1),
        Some((a, "w")) => (a, 2),
        Some((a, "l")) => (a, 4),
        Some(_) => return Err(format!("--watch {spec}: ADDR[:b|:w|:l]")),
        None => (spec, 4),
    };
    let (r13, a) = match a.strip_prefix("r13+") {
        Some(a) => (true, a),
        None => (false, a),
    };
    let addr =
        u32::from_str_radix(a.trim_start_matches("0x"), 16).map_err(|_| format!("--watch {spec}: a hex address"))?;
    Ok(Watch { r13, addr, size })
}

fn frames(v: &str, what: &str) -> Result<Vec<u64>, String> {
    v.split(',').map(|f| f.parse().map_err(|_| format!("{what} wants frames with commas between"))).collect()
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        set: String::new(),
        parents: Vec::new(),
        nodes: 2,
        frames: 3000,
        delay: 1,
        keys: vec![None; 8],
        all_keys: Keys::new(),
        kept: vec![None; 8],
        all_kept: None,
        dials: Vec::new(),
        at: Vec::new(),
        watch: Vec::new(),
        shots: Vec::new(),
        out: None,
        shots_wide: Vec::new(),
        hud_edges: false,
        save_kept: None,
        dump: None,
        jit: true,
        layout: None,
        leave: Vec::new(),
        ghost: None,
        ghost_keep: None,
        save: None,
        load: None,
        roles: false,
        free_play: false,
        sets: vec![None; 8],
    };
    let mut names = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} wants a value"));
        let number = |v: &str, what: &str| v.parse::<u64>().map_err(|_| format!("{what} wants a number"));
        // `--keysN`, `--keptN`: a node's own.
        let node = |prefix: &str| arg.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok()).filter(|&n| n < 8);
        match arg.as_str() {
            "--nodes" => {
                a.nodes = number(value()?, "--nodes")? as usize;
                if !(2..=8).contains(&a.nodes) {
                    return Err("--nodes wants 2 to 8".into());
                }
            }
            "--frames" => a.frames = number(value()?, "--frames")?,
            "--delay" => a.delay = number(value()?, "--delay")?.clamp(1, 60) as usize,
            "--keys" => a.all_keys.extend(keys(value()?)?),
            "--kept" => a.all_kept = Some(value()?.into()),
            "--dials" => {
                a.dials = value()?
                    .split(',')
                    .map(|d| u8::from_str_radix(d, 16))
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--dials wants hex bytes with commas between")?
            }
            "--at" => a.at = frames(value()?, "--at")?,
            "--watch" => a.watch = value()?.split(',').map(watch).collect::<Result<_, _>>()?,
            "--shots" => a.shots = frames(value()?, "--shots")?,
            "--shot-dir" => a.out = Some(value()?.into()),
            "--shots-wide" => {
                a.shots_wide = value()?
                    .split(',')
                    .map(|n| n.parse().map_err(|_| "--shots-wide wants points with commas between"))
                    .collect::<Result<_, _>>()?
            }
            "--gpu-hud" => {
                a.hud_edges = match value()?.as_str() {
                    "edges" => true,
                    "center" => false,
                    _ => return Err("--gpu-hud takes edges or center".into()),
                }
            }
            "--save-kept" => a.save_kept = Some(value()?.into()),
            "--dump" => a.dump = Some(value()?.into()),
            "--no-jit" => a.jit = false,
            "--layout" => a.layout = Some(number(value()?, "--layout")?.min(4) as u8),
            "--leave" => {
                let v = value()?;
                let (n, f) = v.split_once(':').ok_or("--leave wants NODE:FRAME")?;
                a.leave.push((number(n, "--leave's node")? as usize, number(f, "--leave's frame")?));
            }
            "--ghost" => {
                a.ghost = Some(match value()?.as_str() {
                    "freeze" => Ghost::Freeze,
                    "mirror" => Ghost::Mirror,
                    "down" => Ghost::Down,
                    _ => return Err("--ghost wants freeze, mirror or down".into()),
                })
            }
            "--ghost-keep" => {
                let hex = |v: &str| usize::from_str_radix(v.trim_start_matches("0x"), 16);
                a.ghost_keep = Some(
                    value()?
                        .split(',')
                        .map(|r| r.split_once(':').and_then(|(x, y)| Some((hex(x).ok()?, hex(y).ok()?))))
                        .collect::<Option<_>>()
                        .ok_or("--ghost-keep wants hex ranges A:B with commas between")?,
                )
            }
            "--save-at" => {
                let f = number(value()?, "--save-at")?;
                a.save = Some((f, value()?.into()));
            }
            "--load" => a.load = Some(value()?.into()),
            "--roles" => a.roles = true,
            "--free-play" => a.free_play = true,
            _ if node("--keys").is_some() => {
                let n = node("--keys").expect("a node");
                a.keys[n].get_or_insert_with(Keys::new).extend(keys(value()?)?);
            }
            _ if node("--set").is_some() => {
                let n = node("--set").expect("a node");
                a.sets[n] = Some(value()?.clone());
            }
            _ if node("--kept").is_some() => {
                let n = node("--kept").expect("a node");
                a.kept[n] = Some(value()?.into());
            }
            f if f.starts_with("--") => return Err(format!("m3-link-run: unknown option {f}\n{USAGE}")),
            name => names.push(name.to_string()),
        }
    }
    let mut names = names.into_iter();
    a.set = names.next().ok_or(USAGE)?;
    a.parents = names.collect();
    if a.leave.iter().any(|&(n, _)| n >= a.nodes) {
        return Err("--leave: a node of the run, from 0".into());
    }
    if a.roles && !romset::games::model3_link::has_roles(&a.set) {
        return Err(format!("--roles: how {}'s cabinets keep their roles is not known", a.set));
    }
    if a.free_play && !romset::games::model3_link::has_free_play(&a.set) {
        return Err(format!("--free-play: {}'s linked cabinets have no known free play setting", a.set));
    }
    if a.free_play && (0..a.nodes).any(|i| a.kept[i].is_none() && a.all_kept.is_none()) {
        return Err("--free-play: each node wants a kept file (--kept), whose settings it changes".into());
    }
    if !a.shots.is_empty() && a.out.is_none() {
        return Err("--shots wants --shot-dir DIR for the pictures".into());
    }
    Ok(a)
}

/// The value of `size` bytes at `addr`, big-endian: the board's memory from
/// `0xC000_0000`, RAM below.
fn peek(m: &Machine, addr: u32, size: usize) -> Option<u32> {
    if let Some(net) = m.bus.net.as_ref().filter(|_| NetBoard::has(addr, size)) {
        return Some(net.read(addr, size));
    }
    let a = addr as usize;
    let b = m.bus.ram.get(a..a + size)?;
    Some(b.iter().fold(0, |v, &x| v << 8 | u32::from(x)))
}

/// The status register, and what it says.
pub(crate) fn status(net: &NetBoard) -> String {
    let s = net.register(netboard::STATUS);
    match net.library() {
        netboard::Library::Scud => {
            format!("{s:#06x} (state {}, {} nodes, node {})", s >> 13, s >> 5 & 0x1f, s & 0x1f)
        }
        netboard::Library::Lemans => format!("{s:#06x} (version C, {} nodes, node {})", net.nodes, net.node),
    }
}

/// The hub for the run: the set's link play entry's (`romset::games::link_play`: the blocks, how a
/// player who leaves shows), else the `scud` library's blocks of `0x400` with a leaver frozen.
fn hub_for(a: &Args) -> Result<LinkHub, String> {
    if let Some(play) = romset::games::link_play(&a.set).filter(|p| a.nodes > p.max_nodes) {
        return Err(format!("{}: {} nodes, the set links at most {}", a.set, a.nodes, play.max_nodes));
    }
    let mut hub = LinkHub::new(a.nodes, a.delay);
    configure(&mut hub, a);
    Ok(hub)
}

/// The run's settings of `hub`, a new one's or a loaded one's: the set's geometry and ghost,
/// the slots in the board's order (`netboard::layout_of`, until the board says its own:
/// `NetBoard::hub_slots`) and the run's leavers.
fn configure(hub: &mut LinkHub, a: &Args) {
    geometry(hub, &a.set, a.layout);
    if let Some(g) = a.ghost {
        hub.ghost = g;
    }
    if let Some(k) = &a.ghost_keep {
        hub.ghost_keep = k.clone();
    }
    for &(n, f) in &a.leave {
        hub.leave(n, f);
    }
}

/// The set's geometry on `hub`: its link play entry's blocks and ghost (else the `scud`
/// library's blocks of `0x400`, a leaver frozen) and the slots in the board's order
/// (`netboard::layout_of`, as the player's `m3::linked::fit_hub`, or `layout`). `m3-link-net`
/// sets its hub up the same way.
pub(crate) fn geometry(hub: &mut LinkHub, set: &str, layout: Option<u8>) {
    match romset::games::link_play(set) {
        Some(play) => hub.set_play(play),
        None => (hub.tx, hub.rx, hub.block) = (netboard::RECORDS, netboard::RECORDS + 0x400, 0x400),
    }
    hub.layout = layout.unwrap_or(netboard::layout_of(hub.tx, hub.rx));
}

/// The hub's slots as the board now says them (`NetBoard::hub_slots`, `layout` over its order),
/// when they have changed and fit the shared memory for `nodes` nodes: the line to log.
pub(crate) fn follow_board(hub: &mut LinkHub, net: &NetBoard, nodes: usize, layout: Option<u8>) -> Option<String> {
    let (size, (tx, rx, order)) = (net.block(), net.hub_slots());
    let slots = (tx, rx, size, layout.unwrap_or(order));
    if size != 0 && slots != (hub.tx, hub.rx, hub.block, hub.layout) && rx + size * nodes <= netboard::SHARED_SIZE {
        (hub.tx, hub.rx, hub.block, hub.layout) = slots;
        return Some(format!("blocks of {size:#x} bytes at {rx:#x}, layout {}", hub.layout));
    }
    None
}

/// A node's machine as the link runs build it: the translator on this thread (the same state
/// each run), a joined network board, the cabinet's dials and kept file (`kept`, the roles); and
/// its inputs at rest, which the key script's frames go on from.
pub(crate) fn node_machine(
    roms: &rom::Roms,
    set: &str,
    jit: bool,
    dials: &[u8],
    kept: Option<&std::path::Path>,
    role: Option<usize>,
    free_play: bool,
) -> Result<(Machine, model3::inputs::Inputs), String> {
    let mut m = Machine::new(roms.clone());
    // As `m3-boot`'s: with REMODEL_PPC_JIT_BG on other threads as the
    // player translates (the same state, in another host time), and
    // with `--jit-cache` the set's hot-block list, one for every node
    // as a link session's machines share it.
    m.set_jit(jit, std::env::var_os("REMODEL_PPC_JIT_BG").is_some())?;
    if let Some((_, list)) = crate::JIT_LIST.get() {
        m.set_jit_list(list.clone());
    }
    m.bus.net = Some(NetBoard::default().join());
    for (dial, value) in m.bus.inputs.dials.iter_mut().zip(dials) {
        *dial = *value;
    }
    if let Some(file) = kept {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        // The player's way of setting a session's cabinets (`m3::linked::cabinets`).
        let bytes = match role {
            Some(n) => romset::games::model3_link::set_role(set, &bytes, n)
                .ok_or_else(|| format!("{}: not {set}'s settings, its role can't be set", file.display()))?,
            None => bytes,
        };
        let bytes = match free_play {
            true => romset::games::model3_link::set_free_play(set, &bytes, true, None)
                .ok_or_else(|| format!("{}: not {set}'s settings, free play can't be set", file.display()))?,
            false => bytes,
        };
        m.bus.remember(&bytes, set).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    m.bus.pci13.latch = true;
    let idle = m.bus.inputs.clone();
    Ok((m, idle))
}

/// What a save starts with.
const SAVE_HEAD: &[u8] = b"M3-LINK-RUN-SAVE-1\n";

/// Save every machine (its network board in its state) and the hub, as the hub's own save asks:
/// the boards' flags with the hub's records.
fn save(file: &std::path::Path, ms: &mut [Machine], hub: &LinkHub) -> Result<(), String> {
    let mut raw = Vec::new();
    let mut put = |s: Vec<u8>| {
        raw.extend((s.len() as u64).to_le_bytes());
        raw.extend(s);
    };
    for m in ms.iter() {
        put(m.save_state());
    }
    let ports: Vec<&mut NetBoard> = ms.iter_mut().map(|m| m.bus.net.as_mut().expect("a board")).collect();
    put(hub.save(&ports));
    let mut out = SAVE_HEAD.to_vec();
    out.extend(png::zlib::compress(&raw));
    std::fs::write(file, out).map_err(|e| format!("{}: {e}", file.display()))
}

/// Go on from [`save`]'s file: the machines, then the hub, with the run's own settings (its
/// geometry, layout, ghost and leavers) over the saved state.
fn load(file: &std::path::Path, ms: &mut [Machine], a: &Args) -> Result<LinkHub, String> {
    let data = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let raw = png::zlib::decompress(data.strip_prefix(SAVE_HEAD).ok_or("not an m3-link-run save")?)
        .map_err(|e| format!("the save is damaged: {e}"))?;
    let mut at = 0;
    let mut take = || -> Result<&[u8], String> {
        let n = raw.get(at..at + 8).ok_or("the save is cut short")?;
        let n = u64::from_le_bytes(n.try_into().expect("8 bytes")) as usize;
        let s = raw.get(at + 8..at + 8 + n).ok_or("the save is cut short")?;
        at += 8 + n;
        Ok(s)
    };
    for m in ms.iter_mut() {
        m.load_state(take()?)?;
    }
    let saved = take()?;
    let mut ports: Vec<&mut NetBoard> = ms.iter_mut().map(|m| m.bus.net.as_mut().expect("a board")).collect();
    let mut hub = LinkHub::load(saved, &mut ports)?;
    configure(&mut hub, a);
    Ok(hub)
}

pub fn main(rom_dir: &std::path::Path, args: &[String]) -> Result<(), String> {
    let a = parse(args)?;
    let mut chips: Vec<(String, rom::Roms)> = Vec::new();
    let mut ms = Vec::new();
    let mut idles = Vec::new();
    for i in 0..a.nodes {
        let name = a.sets[i].clone().unwrap_or_else(|| a.set.clone());
        if !chips.iter().any(|(n, _)| *n == name) {
            let parents: Vec<String> =
                std::iter::once(&a.set).chain(&a.parents).filter(|p| **p != name).cloned().collect();
            chips.push((name.clone(), rom::Roms::load(&rom::Set::open(rom_dir, &name, &parents)?)?));
        }
        let roms = &chips.iter().find(|(n, _)| *n == name).expect("loaded").1;
        if name != a.set {
            println!("node {i}: {name}");
        }
        let kept = a.kept[i].as_ref().or(a.all_kept.as_ref());
        let role = a.roles.then_some(i);
        let (m, idle) = node_machine(roms, &name, a.jit, &a.dials, kept.map(|p| p.as_path()), role, a.free_play)?;
        if let Some(file) = kept {
            let as_node = if a.roles { format!(", made node {i}") } else { String::new() };
            let as_node = if a.free_play { format!("{as_node}, on free play") } else { as_node };
            println!("node {i}: kept from {}{as_node}", file.display());
        }
        idles.push(idle);
        ms.push(m);
    }
    let scripts: Vec<Keys> = (0..a.nodes).map(|i| a.keys[i].clone().unwrap_or_else(|| a.all_keys.clone())).collect();
    let hub = hub_for(&a)?;
    let layout = model3::scene::Layout::of(&model3::scan::versions_in(&ms[0].bus.roms.program));
    if let Some(dir) = &a.out {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    println!("{}: {} machines, link delay {}", a.set, a.nodes, a.delay);
    let mut last_status = vec![u16::MAX; a.nodes];
    let mut hub = hub;
    if let Some(p) = &a.load {
        hub = load(p, &mut ms, &a)?;
        println!("loaded {} (frame {})", p.display(), ms[0].frames);
    }
    let mut wide = crate::m3::WideGpu::default();
    // The race over the shots drawn, by width and node.
    let mut races = vec![vec![model3::hud_edges::Race::default(); a.nodes]; a.shots_wide.len()];
    let started = std::time::Instant::now();
    // Each node's host time a frame, and the board's (the slower's).
    let mut times = vec![Vec::new(); a.nodes + 1];
    while ms[0].frames < a.frames {
        let mut board = 0f64;
        for (i, m) in ms.iter_mut().enumerate() {
            set_controls(m, &idles[i], &scripts[i]);
            let t0 = std::time::Instant::now();
            m.run_frame().map_err(|s| format!("node {i} stopped at frame {}: {s:?}", m.frames))?;
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            times[i].push(ms);
            board = board.max(ms);
        }
        times[a.nodes].push(board);
        let frame = ms[0].frames;
        if let Some(line) = follow_board(&mut hub, ms[0].bus.net.as_ref().expect("a board"), a.nodes, a.layout) {
            println!("frame {frame}: {line}");
        }
        let mut ports: Vec<&mut NetBoard> = ms.iter_mut().map(|m| m.bus.net.as_mut().expect("a board")).collect();
        for line in hub.exchange(frame, &mut ports) {
            println!("frame {frame}: {line}");
        }
        for (i, m) in ms.iter().enumerate() {
            let net = m.bus.net.as_ref().expect("a board");
            let s = net.register(netboard::STATUS);
            if s != last_status[i] {
                println!("frame {frame}: node {i} status {}", status(net));
                last_status[i] = s;
            }
        }
        if a.at.contains(&frame) && !a.watch.is_empty() {
            for (i, m) in ms.iter().enumerate() {
                let values: Vec<String> = a
                    .watch
                    .iter()
                    .map(|w| {
                        let addr = if w.r13 { m.cpu.gpr[13].wrapping_add(w.addr) } else { w.addr };
                        match peek(m, addr, w.size) {
                            Some(v) => format!("{addr:08x}={v:0n$x}", n = 2 * w.size),
                            None => format!("{addr:08x}=-"),
                        }
                    })
                    .collect();
                println!("frame {frame}: node {i} {}", values.join(" "));
            }
        }
        if let Some((_, file)) = a.save.as_ref().filter(|s| s.0 == frame) {
            save(file, &mut ms, &hub)?;
            println!("frame {frame}: saved {}", file.display());
        }
        if a.shots.contains(&frame) {
            let pictures: Vec<_> = ms
                .iter()
                .map(|m| {
                    let d = m.bus.pci13.as_triggered().unwrap_or_else(|| m.bus.pci13.clone());
                    model3::draw::picture(&d, m.bus.roms.models(), layout, None, Some(&m.bus.tiles))
                })
                .collect();
            let (w, h) = (pictures[0].width, pictures[0].height);
            let mut rgb = vec![0u8; w * a.nodes * h * 3];
            for (i, p) in pictures.iter().enumerate().filter(|(_, p)| p.width == w && p.height == h) {
                for y in 0..h {
                    let to = (y * w * a.nodes + i * w) * 3;
                    rgb[to..to + w * 3].copy_from_slice(&p.rgb[y * w * 3..(y + 1) * w * 3]);
                }
            }
            let file = a.out.as_ref().expect("checked").join(format!("{frame:06}.png"));
            std::fs::write(&file, png::encode_rgb(w * a.nodes, h, &rgb))
                .map_err(|e| format!("{}: {e}", file.display()))?;
            println!("frame {frame}: picture {}", file.display());
            for (&more, races) in a.shots_wide.iter().zip(&mut races) {
                let mut pictures = Vec::new();
                for (i, m) in ms.iter().enumerate() {
                    let d = m.bus.pci13.as_triggered().unwrap_or_else(|| m.bus.pci13.clone());
                    // Each node's own set's HUD (a `--setN` clone's is its title's).
                    let set = a.sets[i].as_deref().unwrap_or(&a.set);
                    let hud = model3::hud_edges::wide_hud(set).filter(|_| a.hud_edges);
                    pictures.push(wide.draw(m, &d, layout, more, hud.as_ref(), &mut races[i])?);
                }
                let (w, h) = (pictures[0].0, pictures[0].1);
                let mut rgb = vec![0u8; w * a.nodes * h * 3];
                for (i, p) in pictures.iter().enumerate().filter(|(_, p)| (p.0, p.1) == (w, h)) {
                    for y in 0..h {
                        let to = (y * w * a.nodes + i * w) * 3;
                        rgb[to..to + w * 3].copy_from_slice(&p.2[y * w * 3..(y + 1) * w * 3]);
                    }
                }
                let file = a.out.as_ref().expect("checked").join(format!("{frame:06}-w{more}.png"));
                std::fs::write(&file, png::encode_rgb(w * a.nodes, h, &rgb))
                    .map_err(|e| format!("{}: {e}", file.display()))?;
            }
        }
    }
    println!("ran {} frames of {} machines in {:.1} s", a.frames, a.nodes, started.elapsed().as_secs_f64());
    for (i, t) in times.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
        let over = t.iter().filter(|&&ms| ms > 1e3 / 60.0).count();
        let (most, at) = t.iter().enumerate().fold((0f64, 0), |m, (k, &ms)| if ms > m.0 { (ms, k) } else { m });
        let mean = t.iter().sum::<f64>() / t.len() as f64;
        let who = if i == a.nodes { "board".to_string() } else { format!("node {i}") };
        println!(
            "{who}: frame times: {over} over a frame's, the longest {most:.1} ms (frame {}), mean {mean:.2} ms",
            at + 1
        );
    }
    for (i, m) in ms.iter().enumerate() {
        if let Some(j) = &m.jit {
            let s = &j.stats;
            println!(
                "node {i}: jit {} blocks, {} ahead, {} shared, {} promoted, {} moved, {} stale, {} rewritten, \
                 {} given up, {} kept; {:.0} ms translating, {:.1} ms here; {} entered, {} runs, {} looked",
                s.blocks,
                s.ahead,
                s.shared,
                s.promoted,
                s.moved,
                s.stale,
                s.rewritten,
                s.given_up,
                s.kept,
                s.time.as_secs_f64() * 1e3,
                s.here.as_secs_f64() * 1e3,
                s.entered,
                s.runs,
                s.looked
            );
        }
    }
    let mut combined = linknet::FNV_START;
    for (i, m) in ms.iter().enumerate() {
        let net = m.bus.net.as_ref().expect("a board");
        let h = m.hash();
        combined = linknet::fnv(combined, &h.to_le_bytes());
        println!(
            "node {i}: status {}, {} commands, link frames {}, state hash {h:016x}",
            status(net),
            net.commands,
            net.frames
        );
    }
    println!("combined state hash {combined:016x}");
    if let Some(dir) = &a.dump {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for (i, m) in ms.iter().enumerate() {
            let net = m.bus.net.as_ref().expect("a board");
            let board: Vec<u8> =
                (0..netboard::PROGRAM_SIZE as u32 / 4).flat_map(|w| net.board_word(2 * w).to_be_bytes()).collect();
            for (ext, bytes) in [("ram", &m.bus.ram[..]), ("board", &board[..]), ("shared", &net.shared[..])] {
                let file = dir.join(format!("node{i}.{ext}"));
                std::fs::write(&file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
            }
        }
    }
    if let Some(dir) = &a.save_kept {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for (i, m) in ms.iter().enumerate() {
            let file = dir.join(format!("node{i}.kept"));
            let set = a.sets[i].as_ref().unwrap_or(&a.set);
            model3::kept::write_file(&file, &m.bus.kept(set)).map_err(|e| format!("{}: {e}", file.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// Two boards as `scud`'s library starts them (the master's role word
    /// 0, the slave's 1, blocks of 0x400 bytes), joined by the hub as the
    /// run joins them.
    #[test]
    fn the_hub_numbers_the_nodes_and_puts_the_own_block_last() {
        let mut boards: Vec<NetBoard> = (0..2u32)
            .map(|role| {
                let mut b = NetBoard::default().join();
                b.write(netboard::PROGRAM + 0x800, 4, role << 16);
                b.write(netboard::PROGRAM + 0x808, 4, 0x0004_0000);
                b.set_register(netboard::COMMAND, 0xf000);
                assert_eq!(b.register(netboard::STATUS), 0, "looking until the hub has every node");
                b.write(netboard::SHARED + 0x104, 4, 0xc0de_0000 | role);
                b
            })
            .collect();
        let mut hub = LinkHub::new(2, 1);
        hub.layout = 4;
        (hub.tx, hub.rx, hub.block) = (netboard::RECORDS, netboard::RECORDS + 0x400, 0x400);
        let mut ports: Vec<&mut NetBoard> = boards.iter_mut().collect();
        let log = hub.exchange(1, &mut ports);
        assert!(log.iter().any(|l| l.contains("link ready")), "{log:?}");
        let [m, s] = &boards[..] else { unreachable!() };
        assert_eq!((m.register(netboard::STATUS), s.register(netboard::STATUS)), (0x2041, 0x2042));
        // Node 1 (the master): the slave's block, then its own; node 2: the master's, then its own.
        assert_eq!(
            (m.read(netboard::SHARED + 0x504, 4), m.read(netboard::SHARED + 0x904, 4)),
            (0xc0de_0001, 0xc0de_0000)
        );
        assert_eq!(
            (s.read(netboard::SHARED + 0x504, 4), s.read(netboard::SHARED + 0x904, 4)),
            (0xc0de_0000, 0xc0de_0001)
        );
    }

    #[test]
    fn options_per_node_and_for_all() {
        let a = parse(&s(&["scud", "--keys", "10:coin1", "--keys1", "20:test", "--kept0", "m.kept", "--nodes", "3"]))
            .unwrap();
        assert_eq!((a.set.as_str(), a.nodes), ("scud", 3));
        assert!(a.keys[0].is_none() && a.keys[1].as_ref().unwrap().len() == 1);
        assert_eq!(a.kept[0].as_deref(), Some(std::path::Path::new("m.kept")));
        assert_eq!(watch("c0000504:w").unwrap(), Watch { r13: false, addr: 0xc000_0504, size: 2 });
        assert_eq!(watch("r13+7ad0:b").unwrap(), Watch { r13: true, addr: 0x7ad0, size: 1 });
        assert!(parse(&s(&["scud", "--shots", "5"])).err().unwrap().contains("--shot-dir"));
        assert!(parse(&s(&["scud", "--nodes", "1"])).is_err());
        let a = parse(&s(&["scud", "--leave", "1:4600", "--ghost", "freeze", "--ghost-keep", "44:108,0:4"])).unwrap();
        assert_eq!(
            (a.leave, a.ghost, a.ghost_keep),
            (vec![(1, 4600)], Some(Ghost::Freeze), Some(vec![(0x44, 0x108), (0, 4)]))
        );
        let a = parse(&s(&["scud", "--save-at", "4500", "x.save", "--load", "y.save"])).unwrap();
        assert_eq!((a.save, a.load), (Some((4500, "x.save".into())), Some("y.save".into())));
        assert!(parse(&s(&["scud", "--leave", "2:10"])).is_err(), "a node of the run");
        let a = parse(&s(&["scud", "--roles", "--set1", "scuda"])).unwrap();
        assert!(a.roles && a.sets[0].is_none());
        assert_eq!(a.sets[1].as_deref(), Some("scuda"));
        assert!(parse(&s(&["lemans24", "--roles"])).is_ok());
        assert!(parse(&s(&["von2", "--roles"])).is_err(), "its roles are not decoded");
        let a = parse(&s(&["scud", "--shots", "5", "--shot-dir", "d", "--shots-wide", "83,186", "--gpu-hud", "edges"]))
            .unwrap();
        assert_eq!((a.shots_wide, a.hud_edges), (vec![83, 186], true));
        assert!(parse(&s(&["scud", "--gpu-hud", "left"])).is_err());
    }

    /// The hub takes the set's link play entry: its blocks, the board's slot order and the
    /// mirrored leaver keeping its car; a set without one gets `scud`'s blocks and a frozen leaver.
    #[test]
    fn the_hub_follows_the_sets_entry() {
        let hub = hub_for(&parse(&s(&["daytona2", "--leave", "1:100"])).unwrap()).unwrap();
        assert_eq!((hub.tx, hub.rx, hub.block, hub.layout), (0x100, 0x450, 0x350, netboard::LAYOUT));
        assert_eq!(
            (hub.ghost, hub.ghost_keep.as_slice(), hub.left_at(1)),
            (Ghost::Mirror, &[(0x64, 0xd4)][..], Some(100))
        );
        let hub = hub_for(&parse(&s(&["lemans24"])).unwrap()).unwrap();
        assert_eq!((hub.tx, hub.rx, hub.block, hub.layout), (0x100, 0x100, 0xcc0, 0), "version C's");
        let hub = hub_for(&parse(&s(&["von2"])).unwrap()).unwrap();
        assert_eq!((hub.block, hub.ghost), (0x400, Ghost::Freeze));
        assert!(hub_for(&parse(&s(&["harley", "--nodes", "5"])).unwrap()).is_err(), "harley links 4");
    }
}
