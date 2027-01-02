//! `m3-boot`: run a Model 3 set's program from reset on the board model
//! (`model3`, docs/hw/model3.md) and report where it got to and what it
//! touched that the model does not know. A research tool: what it
//! draws (`--points`, `--picture`) is to check the reading of the scene
//! by, and is not the game's picture.

use model3::bus::{Event, Kind, Log};
use model3::{pages, rom, scan, Machine};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// How many instructions at the end of a run are watched for a loop.
const TAIL: u64 = 20_000;

struct Args {
    set: String,
    parents: Vec<String>,
    steps: u64,
    trace: Option<(u32, u32)>,
    /// A file for the screen as the GPU draws it, and its pixels a point.
    gpu: Option<std::path::PathBuf>,
    gpu_scale: u32,
    /// Points more on each side than the screen's, in `--gpu`'s picture.
    wide: usize,
    /// How many times to list the scene's polygons at the end, timed.
    list_times: u32,
    /// `--list-each`: list every picture, and draw it at these scales.
    list_each: Option<Vec<u32>>,
    /// `--between T`: smooth motion's in-betweens of every picture at `t`
    /// (`crate::m3_between`), and `--between-shots DIR`: some drawn.
    between: Option<f32>,
    between_shots: Option<std::path::PathBuf>,
    /// `--styles`: the player's picture styles for `--gpu`'s and
    /// `--list-each`'s drawings (`gpu::m3::Styles`).
    styles: gpu::m3::Styles,
    /// Print each frame that took longer than this (ms) of the board
    /// model's time, with what it did.
    frame_times: Option<f64>,
    /// `--pace`: frames held to the board's 60 a second, as the player
    /// has them (with `--frame-times`).
    pace: bool,
    /// `--scout`: a scout beside the machine (`model3::scout`).
    scout: bool,
    /// How many instructions run before the trace starts.
    trace_from: u64,
    events: usize,
    scans: usize,
    /// How many groups of chips the scan chain has (1 or 2).
    chain: usize,
    /// What is done to the switches and dials, and when; the DIP
    /// switches that are on and the dials' values from the start.
    keys: Keys,
    dips: u8,
    dials: Vec<u8>,
    /// How many of the last bytes sent to the serial port to list, and
    /// a file to write them all to with their frames (for `m3-sound`).
    sent: usize,
    sent_log: Option<std::path::PathBuf>,
    /// A file to write the bytes sent to the drive board to, a line each:
    /// the frame, the port and the byte (`Bus::ff_tap`, the player's
    /// rumble's tap; docs/force-feedback.md).
    ff_log: Option<std::path::PathBuf>,
    /// A text file to write the blocks given the block device in, a line
    /// of 16-bit words each.
    blocks: Option<std::path::PathBuf>,
    /// Keep what code runs and report on it.
    code: bool,
    /// Run the program translated (`jit::ppc`).
    jit: bool,
    jit_check: bool,
    /// A file the settings EEPROM starts from, if it is there, and is
    /// written to at the end.
    eeprom: Option<std::path::PathBuf>,
    /// What the cabinet keeps with the power off: read at the start,
    /// written at the end.
    kept: Option<std::path::PathBuf>,
    /// `--net-board`: the machine has the network board, the only node
    /// of its ring (`model3::netboard`).
    net_board: bool,
    /// `--net-ring COUNT,NODE`: what its status reports instead (for
    /// research: no other node is there).
    net_ring: Option<(u8, u8)>,
    /// The CPU's version register, if not the 603e's.
    pvr: Option<u32>,
    wait: Option<u64>,
    until: Option<u32>,
    /// A text file to list the scene's polygons in at the end.
    polygons: Option<std::path::PathBuf>,
    /// `--views`: print the scene's views and where their models are.
    views: bool,
    /// `--gpu-hud edges`: `--gpu`'s wider picture with the HUD at the edges
    /// (a set with a wide HUD, `model3::hud_edges`).
    hud_edges: bool,
    probe: Option<(usize, usize)>,
    /// With `picture`: a file to list the polygons that show in it.
    shown: Option<std::path::PathBuf>,
    /// Places to disassemble at the end: an address and a count each.
    dis: Vec<(u32, u32)>,
    /// A folder to write PCI device 13's memories to at the end.
    dump: Option<std::path::PathBuf>,
    /// A PNG to draw the scene's corners in at the end.
    points: Option<std::path::PathBuf>,
    /// A PNG to draw the screen in at the end: the scene with the 2D
    /// device's layers behind and in front of it.
    screen: Option<std::path::PathBuf>,
    /// A PNG to draw the 2D device's four layers in at the end.
    layers: Option<std::path::PathBuf>,
    /// A folder to draw the screen in each time device 13's trigger is
    /// written, and which of those times: from this frame, one in so
    /// many, no more than so many.
    frames: Option<std::path::PathBuf>,
    frames_from: u64,
    frames_every: u64,
    frames_most: u64,
    frames_wide: Vec<usize>,
    /// A PNG to draw device 13's sheets of pictures in at the end.
    sheets: Option<std::path::PathBuf>,
    /// Which of the sheets' sizes `--sheets` draws (0 the full size,
    /// each one after half the one before).
    sheets_size: usize,
    /// The one view `picture` draws.
    view: Option<u32>,
    /// A PNG to draw the scene in at the end.
    picture: Option<std::path::PathBuf>,
    /// A file to write the RAM to at the end.
    ram: Option<std::path::PathBuf>,
    /// How many of the SCSI chip's last memory moves to list.
    moves: usize,
    /// A save state to start from, one to write, and after how many
    /// instructions' time it is written (at the end if not given).
    load_state: Option<std::path::PathBuf>,
    save_state: Option<std::path::PathBuf>,
    save_at: Option<u64>,
}

/// The 2D device of `m`, with the whole of its stage's painting for a wide
/// picture (`model3::sky`).
fn with_sky(m: &Machine) -> model3::tiles::Device {
    let mut tiles = m.bus.tiles.clone();
    tiles.painting = model3::sky::Source::default().read(m);
    tiles
}

/// The most corners `--points` draws, and the side of one of its panels.
const MOST_POINTS: usize = 4_000_000;
const PANEL: usize = 384;

/// The scene's corners as dots: a row for each view that has any, and in
/// it the corners seen along each of the three axes (x right and y up,
/// x right and z up, z right and y up), each panel framed on the middle
/// 96% of what it shows. No perspective, no faces: it shows whether the
/// models and their placings make shapes. Returns the PNG and the rows.
/// The screens drawn as a run goes.
struct Shots {
    dir: std::path::PathBuf,
    from: u64,
    every: u64,
    most: u64,
    /// Triggers seen from frame `from` on, and screens made.
    seen: u64,
    made: u64,
    /// The frame the trigger was last written in, and the frame last
    /// looked at.
    triggered_in: u64,
    looked_in: u64,
    layout: model3::scene::Layout,
    /// `--frames-wide N,..`: each screen drawn on the GPU as well, that
    /// many points wider on each side (`FRAME-wN.png`), with `--gpu-hud`'s
    /// HUD; the GPU once made.
    wide: Vec<usize>,
    beside: &'static [romset::games::WideWord],
    hud: Option<model3::hud_edges::WideHud>,
    /// The race over the screens drawn, a width's each (`wide`).
    races: Vec<model3::hud_edges::Race>,
    gpu: WideGpu,
    /// `--views` with `--frames`: a line for each screen, of the layers
    /// its views' polygons are in (how many models in each).
    views: bool,
}

impl Shots {
    /// The trigger was written: draw the screen, if this is one to draw.
    fn take(&mut self, m: &Machine) -> Result<(), String> {
        if m.frames < self.from || self.made >= self.most {
            return Ok(());
        }
        self.seen += 1;
        if !(self.seen - 1).is_multiple_of(self.every) {
            return Ok(());
        }
        let d = m.bus.pci13.as_triggered().unwrap_or_else(|| m.bus.pci13.clone());
        if self.views {
            let mut layers = [0usize; 8];
            let views = model3::scene::views(&d);
            model3::scene::each_model(&d, self.layout, &mut |view, _, _: &model3::scene::Placing| {
                if let Some(v) = views.get(view as usize) {
                    layers[v.layer as usize & 7] += 1;
                }
            });
            let at: Vec<String> =
                layers.iter().enumerate().filter(|l| *l.1 > 0).map(|(l, n)| format!("L{l}:{n}")).collect();
            let [behind, front] = m.bus.tiles.layers();
            let cover = |l: &[u8]| l.as_chunks::<4>().0.iter().filter(|p| p[3] != 0).count() * 100 / (l.len() / 4);
            let race = self.hud.as_ref().map(|h| {
                let list =
                    model3::draw::list_with(&mut Default::default(), &d, m.bus.roms.models(), self.layout, None, 0);
                let mut drawn = [0usize; 8];
                let mut seen = BTreeSet::new();
                for i in &list.items {
                    if seen.insert((i.view, i.model)) {
                        drawn[i.layer as usize & 7] += 1;
                    }
                }
                format!(" drawn {drawn:?} race {}", model3::hud_edges::has_scene(&list, h))
            });
            println!(
                "    frame {} layers {} 2d {}% {}%{}",
                m.frames,
                at.join(" "),
                cover(&behind),
                cover(&front),
                race.unwrap_or_default()
            );
        }
        let p = model3::draw::picture(&d, m.bus.roms.models(), self.layout, None, Some(&m.bus.tiles));
        let file = self.dir.join(format!("{:06}.png", m.frames));
        std::fs::write(&file, png::encode_rgb(p.width, p.height, &p.rgb))
            .map_err(|e| format!("{}: {e}", file.display()))?;
        self.made += 1;
        self.races.resize(self.wide.len(), Default::default());
        for (&more, race) in self.wide.iter().zip(&mut self.races) {
            let (w, h, rgb) = self.gpu.draw(m, &d, self.layout, more, self.hud.as_ref(), race)?;
            if self.views && race.held() {
                println!("    frame {} w{more}: race held (its HUD left, no scene)", m.frames);
            }
            let file = self.dir.join(format!("{:06}-w{more}.png", m.frames));
            std::fs::write(&file, png::encode_rgb(w, h, &rgb)).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        Ok(())
    }
}

/// The GPU a run draws its wider pictures on (`m3-boot --frames-wide`,
/// `m3-link-run --shots-wide`: one way for both), made the first time.
#[derive(Default)]
pub(crate) struct WideGpu(Option<(gpu::Renderer, gpu::m3::Renderer)>);

impl WideGpu {
    /// Machine `m`'s screen `d` drawn `more` points wider on each side, with
    /// `hud`'s HUD at the edges (`model3::hud_edges::place`, the player's
    /// way, over `race`, the screens before's): its width, height and RGB.
    pub(crate) fn draw(
        &mut self,
        m: &Machine,
        d: &model3::pci13::Device,
        layout: model3::scene::Layout,
        more: usize,
        hud: Option<&model3::hud_edges::WideHud>,
        race: &mut model3::hud_edges::Race,
    ) -> Result<(usize, usize, Vec<u8>), String> {
        if self.0.is_none() {
            let host = gpu::Renderer::new()?;
            let r = gpu::m3::Renderer::new(host.device(), host.queue());
            self.0 = Some((host, r));
        }
        let (host, r) = self.0.as_mut().expect("made");
        r.send_sheets(d.sheets());
        let mut list = model3::draw::list_with(&mut Default::default(), d, m.bus.roms.models(), layout, None, more);
        let (layers, _) = model3::hud_edges::place(&with_sky(m), &mut list, hud, race);
        let (w, h) = (list.width as u32, list.height as u32);
        let t = r.draw(&list, Some((&layers[0], &layers[1])), 1);
        let rgba = host.read_texture(t, w, h);
        Ok((w as usize, h as usize, rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect()))
    }
}

/// How many instructions run between looks at the trigger's count.
const LOOK_EVERY: u64 = 20_000;

/// `--code`: what of the program ran, whether the RAM's code is the
/// ROM's, where the indirect branches went, and how much of what ran a
/// walk of the code finds without running it.
fn code_report(m: &Machine, cover: &model3::code::Cover) {
    use model3::code;
    let (ram, rom): (Vec<u32>, Vec<u32>) = (cover.ram().collect(), cover.rom().collect());
    let ends = |v: &[u32]| format!("{:08x}-{:08x}", v.first().copied().unwrap_or(0), v.last().copied().unwrap_or(0));
    println!(
        "  the code that ran: {} instructions in RAM ({}), {} in the program ROM ({}), {} executions elsewhere",
        ram.len(),
        ends(&ram),
        rom.len(),
        ends(&rom),
        cover.elsewhere
    );
    // Is the RAM's code a copy of the program ROM's? Look for a few
    // stretches of it in the ROM and count what is the same that far on.
    let program = &m.bus.roms.program;
    let base = (program.len() as u32).wrapping_neg();
    let mut shifts: BTreeMap<u32, usize> = BTreeMap::new();
    for &at in ram.iter().step_by((ram.len() / 24).max(1)) {
        let at = at as usize;
        let Some(piece) = m.bus.ram.get(at..at + 32) else { continue };
        if let Some(found) = program.windows(32).step_by(4).position(|w| w == piece) {
            *shifts.entry(base.wrapping_add((found * 4) as u32).wrapping_sub(at as u32)).or_default() += 1;
        }
    }
    match shifts.iter().max_by_key(|s| *s.1) {
        Some((&shift, _)) => {
            let same = ram.iter().filter(|&&at| m.bus.peek32(at) == m.bus.peek32(at.wrapping_add(shift))).count();
            println!(
                "    {same} of the RAM's {} are the program ROM's words {shift:08x} further on (RAM 0 is ROM {shift:08x})",
                ram.len()
            );
        }
        None => println!("    none of the RAM's code was found in the program ROM as it is"),
    }
    for share in [0.5, 0.9, 0.99] {
        let (runs, taken, total) = cover.busiest(share);
        let list: Vec<String> = runs
            .iter()
            .take(8)
            .map(|&(lo, hi, n)| format!("{lo:08x}-{hi:08x} {:.1}%", 100.0 * n as f64 / total.max(1) as f64))
            .collect();
        println!(
            "    {:.0}% of the {total} instructions run in RAM were at {taken} addresses in {} stretches: {}",
            100.0 * share,
            runs.len(),
            list.join(", ")
        );
    }
    let kind = |site: u32| m.bus.peek32(site).map(|w| ppc::decode(site, w).flow());
    let calls = cover.indirect.keys().filter(|&&s| kind(s) == Some(ppc::Flow::IndirectCall)).count();
    let by_return = cover
        .indirect
        .keys()
        .filter(|&&s| matches!(kind(s), Some(ppc::Flow::Return | ppc::Flow::CondReturn | ppc::Flow::ExceptionReturn)))
        .count();
    let places: BTreeSet<u32> = cover.indirect.values().flatten().copied().collect();
    println!(
        "    branches through a register (returns aside): {} places in the code, {calls} of them calls and {by_return} returns that are jumps, going to {} addresses",
        cover.indirect.len(),
        places.len()
    );
    let mut most: Vec<(&u32, &BTreeSet<u32>)> = cover.indirect.iter().collect();
    most.sort_by_key(|s| std::cmp::Reverse(s.1.len()));
    let list: Vec<String> = most.iter().take(6).map(|(site, to)| format!("{site:08x} to {}", to.len())).collect();
    println!("    those that went to the most: {}", list.join(", "));
    let read = |at: u32| m.bus.peek32(at).filter(|_| (at as usize) < m.bus.ram.len() || at >= base);
    let enters: Vec<String> = cover.entries.iter().map(|a| format!("{a:08x}")).collect();
    println!("    the program ROM's code enters the RAM's at {}", enters.join(", "));
    let entries = code::VECTORS.iter().flat_map(|&v| [v, 0xfff0_0000 | v]).chain(cover.entries.iter().copied());
    let ran: BTreeSet<u32> = ram.iter().chain(&rom).copied().collect();
    for (what, seeds) in [
        ("from the exception vectors and that entry", entries.clone().collect::<Vec<u32>>()),
        ("with the addresses the register branches went to", entries.chain(places.iter().copied()).collect()),
    ] {
        let found = code::walk(read, seeds);
        let missed: Vec<u32> = ran.difference(&found).copied().collect();
        let first: Vec<String> = missed.iter().take(4).map(|a| format!("{a:08x}")).collect();
        println!(
            "    a walk {what} finds {} instructions, {} of the {} that ran ({:.2}%){}",
            found.len(),
            ran.len() - missed.len(),
            ran.len(),
            100.0 * (ran.len() - missed.len()) as f64 / ran.len().max(1) as f64,
            if missed.is_empty() { String::new() } else { format!("; not found: {} ...", first.join(", ")) }
        );
    }
}

use model3::keys::{apply as set_controls, parse as keys, Keys};

/// What goes on as a run goes: the controls' script, and screens drawn.
struct Doing {
    idle: model3::inputs::Inputs,
    keys: Keys,
    shots: Option<Shots>,
    /// The address to stop at, and whether the program got there.
    until: Option<u32>,
    reached: bool,
    timing: Option<FrameTimes>,
    listing: Option<Listing>,
}

/// `--list-each`: every picture the game asks for listed as the player's
/// lister lists it, with the models kept, and drawn on the GPU at some
/// scales; how long each took.
struct Listing {
    layout: model3::scene::Layout,
    kept: model3::draw::Kept,
    /// Each picture: its frame, the list's ms, the 2D layers' ms, its
    /// polygons.
    lists: Vec<(u64, f64, f64, usize)>,
    /// The lists' hashes, folded.
    hash: u64,
    /// The sheets' count of pictures at the last list, and the lists at
    /// which it had changed (the sheets went to the window).
    pictures: u64,
    changed: Vec<u64>,
    gpu: Option<ListingGpu>,
    between: Option<crate::m3_between::Probe>,
}

struct ListingGpu {
    host: gpu::Renderer,
    renderer: gpu::m3::Renderer,
    scales: Vec<u32>,
    /// The sheets' count of pictures when last sent, and how many times
    /// only parts of them were.
    pictures: u64,
    parts: usize,
    /// The sheets' sending (ms), and for each scale each picture's draw
    /// (the call's own time, then to the GPU's end), ms.
    sends: Vec<f64>,
    draws: Vec<Vec<(f64, f64)>>,
    /// Every 60th picture read back, hashed, folded.
    hash: u64,
}

/// `--styles`: the player's picture styles, as `aa=4,bloom=50,look`
/// (edge smoothing's samples, the glow's strength, the built-in Comic
/// look).
fn styles(v: &str) -> Result<gpu::m3::Styles, String> {
    let mut s = gpu::m3::Styles::default();
    for part in v.split(',').filter(|p| !p.is_empty()) {
        match part.split_once('=') {
            Some(("aa", n)) => {
                s.samples = n.parse().ok().filter(|n| [1, 4, 8].contains(n)).ok_or("aa wants 1, 4 or 8")?
            }
            Some(("bloom", n)) => s.bloom = n.parse().ok().filter(|n| *n <= 100).ok_or("bloom wants 0 to 100")?,
            None if part == "look" => s.look = Some(std::sync::Arc::new(model2::look::Look::comic())),
            _ => return Err(format!("--styles: {part}? (aa=4, bloom=50, look)")),
        }
    }
    Ok(s)
}

/// A hash of a polygon list: its polygons' corners and what covers them.
fn list_hash(list: &model3::draw::List) -> u64 {
    let mut bytes = Vec::new();
    for i in &list.items {
        bytes.extend(list.spots(i).iter().flatten().flat_map(|f| f.to_bits().to_le_bytes()));
        bytes.extend(
            i.colour
                .iter()
                .chain(&i.clip)
                .chain(&[i.shine])
                .chain(&i.haze.floats())
                .flat_map(|f| f.to_bits().to_le_bytes()),
        );
        let words = [i.view, i.level, i.once, i.model, i.polygon as u32, u32::from(i.mixed), u32::from(i.faces)];
        bytes.extend(words.iter().chain(&i.header).flat_map(|w| w.to_le_bytes()));
        bytes.extend(format!("{:?}", i.texture).bytes());
    }
    crate::gates::hash_bytes(&bytes)
}

/// The middle, the 99th hundredth and the most of `v`, ms.
pub(crate) fn spread(v: &mut [f64]) -> String {
    if v.is_empty() {
        return "none".into();
    }
    v.sort_by(f64::total_cmp);
    let at = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    format!("median {:.2}, p99 {:.2}, the most {:.2} ms", at(0.5), at(0.99), v[v.len() - 1])
}

impl Listing {
    fn take(&mut self, m: &mut Machine) -> Result<(), String> {
        let Some(d) = m.bus.pci13.as_triggered() else { return Ok(()) };
        let rom = m.bus.roms.models();
        let started = std::time::Instant::now();
        let list = model3::draw::list_with(&mut self.kept, &d, rom, self.layout, None, 0);
        let listed = started.elapsed().as_secs_f64() * 1000.0;
        let layers = m.bus.tiles.layers_widened(0);
        let layered = started.elapsed().as_secs_f64() * 1000.0 - listed;
        self.hash = linknet::fnv(self.hash, &list_hash(&list).to_le_bytes());
        self.lists.push((m.frames, listed, layered, list.items.len()));
        self.between(m, &d)?;
        if d.pictures != self.pictures {
            self.pictures = d.pictures;
            self.changed.push(m.frames);
        }
        if let Some(g) = self.gpu.as_mut() {
            if d.pictures != g.pictures {
                // What changed, as the player sends it: the whole sheets
                // the first time, then the parts pictures were placed on.
                g.pictures = d.pictures;
                let sent = m.bus.pci13.take_sheet_parts();
                let started = std::time::Instant::now();
                g.renderer.send_sheets_sent(&sent);
                g.parts += usize::from(matches!(sent, model3::pci13::SheetsSent::Parts(_)));
                g.host.device().poll(gpu::wgpu::PollType::wait_indefinitely()).map_err(|e| format!("gpu: {e}"))?;
                g.sends.push(started.elapsed().as_secs_f64() * 1000.0);
            }
            let nth = self.lists.len();
            for (k, &scale) in g.scales.iter().enumerate() {
                let started = std::time::Instant::now();
                g.renderer.draw(&list, Some((&layers[0], &layers[1])), scale);
                let own = started.elapsed().as_secs_f64() * 1000.0;
                g.host.device().poll(gpu::wgpu::PollType::wait_indefinitely()).map_err(|e| format!("gpu: {e}"))?;
                g.draws[k].push((own, started.elapsed().as_secs_f64() * 1000.0));
                if nth.is_multiple_of(60) {
                    let (w, h) = (list.width as u32 * scale, list.height as u32 * scale);
                    let t = g.renderer.draw(&list, Some((&layers[0], &layers[1])), scale);
                    let rgba = g.host.read_texture(t, w, h);
                    g.hash = linknet::fnv(g.hash, &rgba);
                }
            }
        }
        Ok(())
    }

    /// `--between`: the in-between of this picture, and some drawn.
    fn between(&mut self, m: &Machine, d: &model3::pci13::Device) -> Result<(), String> {
        let Some(p) = self.between.as_mut() else { return Ok(()) };
        let Some((between, lists)) = p.take(d, m.bus.roms.models(), self.layout, m.frames) else { return Ok(()) };
        let Some(g) = self.gpu.as_mut() else { return Ok(()) };
        let layers = m.bus.tiles.layers_widened(0);
        let scale = g.scales[0];
        // The in-between drawn as the window draws it, timed: the call's
        // own time and to the GPU's end.
        let started = std::time::Instant::now();
        g.renderer.draw(&lists[1], Some((&layers[0], &layers[1])), scale);
        let own = started.elapsed().as_secs_f64() * 1000.0;
        g.host.device().poll(gpu::wgpu::PollType::wait_indefinitely()).map_err(|e| format!("gpu: {e}"))?;
        p.drawn(own, started.elapsed().as_secs_f64() * 1000.0);
        if !p.wants_shot() {
            return Ok(());
        }
        p.shoot(between.frame, &lists, &mut |list| {
            let (w, h) = (list.width as u32 * scale, list.height as u32 * scale);
            let t = g.renderer.draw(list, Some((&layers[0], &layers[1])), scale);
            (w, h, g.host.read_texture(t, w, h))
        })
    }

    /// The report; `--between`'s check, if it failed.
    fn report(&mut self) -> Result<(), String> {
        let between = self.between.as_mut().map_or(Ok(()), crate::m3_between::Probe::report);
        let mut lists: Vec<f64> = self.lists.iter().map(|l| l.1).collect();
        let mut layers: Vec<f64> = self.lists.iter().map(|l| l.2).collect();
        println!(
            "  listed each   {} pictures (hash {:016x}): the list {}; the 2D layers {}",
            self.lists.len(),
            self.hash,
            spread(&mut lists),
            spread(&mut layers)
        );
        // The slowest picture of each stretch of 120 frames, the slowest
        // stretches first.
        let mut slow: BTreeMap<u64, (u64, f64, f64, usize)> = BTreeMap::new();
        for &l in &self.lists {
            let e = slow.entry(l.0 / 120).or_insert(l);
            if l.1 > e.1 {
                *e = l;
            }
        }
        let mut slow: Vec<_> = slow.into_values().collect();
        slow.sort_by(|a, b| b.1.total_cmp(&a.1));
        let slow: Vec<String> =
            slow.iter().take(10).map(|l| format!("frame {} {:.1} ms ({} polygons)", l.0, l.1, l.3)).collect();
        println!("  the slowest   {} (the slowest of each 120 frames)", slow.join(", "));
        let changed: Vec<String> = self.changed.iter().take(40).map(u64::to_string).collect();
        println!("  sheets new    at {} pictures, the frames: {}", self.changed.len(), changed.join(" "));
        if let Some(g) = self.gpu.as_mut() {
            println!("  sheets sent   {} times ({} of them parts): {}", g.sends.len(), g.parts, spread(&mut g.sends));
            for (scale, draws) in g.scales.iter().zip(&g.draws) {
                let mut own: Vec<f64> = draws.iter().map(|d| d.0).collect();
                let mut all: Vec<f64> = draws.iter().map(|d| d.1).collect();
                println!("  drawn x{scale}      the call {}; to the GPU's end {}", spread(&mut own), spread(&mut all));
            }
            println!("  drawn hash    {:016x} ({}, every 60th picture)", g.hash, g.host.adapter());
            if let Some(memory) = g.host.memory() {
                println!("  drawn memory  {}", memory.line());
            }
        }
        between
    }
}

/// `--frame-times`: the frames that took long, and what went on in them.
struct FrameTimes {
    over_us: u64,
    frame: u64,
    started: std::time::Instant,
    icount: u64,
    /// The JIT's time translating, blocks, instructions run in blocks,
    /// pages given up and blocks rewritten so far.
    jit: Option<(std::time::Duration, u64, u64, u64, u64, std::time::Duration)>,
    /// Frames over a frame's time (16.7 ms) and the longest, in all.
    slow: u64,
    longest: (u64, u64),
    /// `--pace`: when and at which frame the run started.
    pace: Option<(std::time::Instant, u64)>,
}

fn jit_stats(m: &Machine) -> Option<(std::time::Duration, u64, u64, u64, u64, std::time::Duration)> {
    m.jit
        .as_ref()
        .map(|j| (j.stats.time, j.stats.blocks, j.stats.ran, j.stats.given_up, j.stats.rewritten, j.stats.here))
}

impl FrameTimes {
    fn look(&mut self, m: &Machine) {
        if m.frames == self.frame {
            return;
        }
        let took = self.started.elapsed().as_micros() as u64;
        let jit = jit_stats(m);
        self.slow += u64::from(took > 16_667);
        if took > self.longest.1 {
            self.longest = (self.frame, took);
        }
        if took > self.over_us {
            let (mut what, ran) = (String::new(), m.cpu.icount - self.icount);
            if let (Some(a), Some(b)) = (self.jit, jit) {
                what = format!(
                    ", translating {:.1} ms ({} blocks; {:.1} ms on this thread; {} waiting), {} of {} instructions' time in blocks, {} given up, {} rewritten",
                    (b.0 - a.0).as_secs_f64() * 1e3,
                    b.1 - a.1,
                    (b.5 - a.5).as_secs_f64() * 1e3,
                    model2::jit::busy(),
                    b.2 - a.2,
                    ran,
                    b.3 - a.3,
                    b.4 - a.4
                );
            }
            println!("  frame {:6}  {:6.1} ms{what}", self.frame, took as f64 / 1e3);
        }
        if let Some((t0, f0)) = self.pace {
            let due = t0 + std::time::Duration::from_secs_f64((m.frames - f0) as f64 / 60.0);
            std::thread::sleep(due.saturating_duration_since(std::time::Instant::now()));
        }
        (self.frame, self.started, self.icount, self.jit) = (m.frames, std::time::Instant::now(), m.cpu.icount, jit);
    }
}

/// Run for `n` instructions' time, or to the address `until` if the
/// program gets there first (true): one instruction at a time then.
fn go(m: &mut Machine, n: u64, until: Option<u32>) -> Result<bool, model3::Stop> {
    let Some(at) = until else { return m.run(n).map(|()| false) };
    let end = m.cpu.icount + n;
    while m.cpu.icount < end {
        if m.cpu.pc == at {
            return Ok(true);
        }
        m.run(1)?;
    }
    Ok(false)
}

/// Run for `steps` instructions' time, working the controls and drawing the
/// screens on the way.
fn run(m: &mut Machine, steps: u64, doing: &mut Doing) -> Result<Option<model3::Stop>, String> {
    if doing.reached {
        return Ok(None);
    }
    if doing.keys.is_empty()
        && doing.shots.is_none()
        && doing.until.is_none()
        && doing.timing.is_none()
        && doing.listing.is_none()
    {
        return Ok(m.run(steps).err());
    }
    let mut left = steps;
    while left > 0 {
        set_controls(m, &doing.idle, &doing.keys);
        let (n, before) = (left.min(LOOK_EVERY), m.bus.pci13.triggers);
        match go(m, n, doing.until) {
            Err(stop) => return Ok(Some(stop)),
            Ok(true) => {
                doing.reached = true;
                return Ok(None);
            }
            Ok(false) => left -= n,
        }
        if let Some(t) = doing.timing.as_mut() {
            t.look(m);
        }
        if let Some(l) = doing.listing.as_mut().filter(|_| m.bus.pci13.triggers != before) {
            l.take(m)?;
        }
        // A screen at each trigger, and at each frame that goes by
        // without one (a test menu's, which has no scene).
        if let Some(shots) = doing.shots.as_mut() {
            // A wide picture's game sends what is beside the screen, as the
            // player's does.
            if !shots.wide.is_empty() {
                m.widen(shots.beside, true);
            }
            let triggered = m.bus.pci13.triggers != before;
            if triggered {
                shots.triggered_in = m.frames;
            }
            if triggered || (m.frames > shots.looked_in && shots.triggered_in + 1 < m.frames) {
                shots.take(m)?;
            }
            shots.looked_in = m.frames;
        }
    }
    Ok(None)
}

/// A save state to write when the run has gone so far.
struct Saving {
    file: std::path::PathBuf,
    set: String,
    /// The instructions' time still to run before it is written.
    left: u64,
}

impl Saving {
    fn write(&self, m: &Machine) -> Result<(), String> {
        let file = model3::save::encode(
            &model3::save::Identity::of(&self.set, m),
            &m.save_state(),
            None,
            &m.bus.cheat_names(),
        );
        std::fs::write(&self.file, &file).map_err(|e| format!("{}: {e}", self.file.display()))?;
        println!(
            "  save state    {} ({:.1} MB) at the time of {} instructions, frame {}",
            self.file.display(),
            file.len() as f64 / 1e6,
            m.cpu.icount,
            m.frames
        );
        Ok(())
    }
}

/// `run`, writing the save state on the way if it falls in these steps
/// (and then forgetting it).
fn run_saving(
    m: &mut Machine,
    steps: u64,
    doing: &mut Doing,
    saving: &mut Option<Saving>,
) -> Result<Option<model3::Stop>, String> {
    let Some(s) = saving.as_mut() else { return run(m, steps, doing) };
    if s.left > steps {
        s.left -= steps;
        return run(m, steps, doing);
    }
    let first = s.left;
    if let Some(stop) = run(m, first, doing)? {
        return Ok(Some(stop));
    }
    if let Some(shots) = &doing.shots {
        m.widen(shots.beside, false);
    }
    saving.take().expect("there").write(m)?;
    run(m, steps - first, doing)
}

fn points_image(points: &[model3::scene::Point]) -> (Vec<u8>, usize) {
    let views: BTreeSet<u32> = points.iter().map(|p| p.view).collect();
    let rows = views.len().max(1);
    let (w, h) = (3 * PANEL, rows * PANEL);
    let mut rgb = vec![0u8; w * h * 3];
    for (row, view) in views.iter().enumerate() {
        let shown: Vec<[f32; 3]> = points.iter().filter(|p| p.view == *view).map(|p| p.at).collect();
        for (panel, (ax, ay)) in [(0, 1), (0, 2), (2, 1)].into_iter().enumerate() {
            let range = |axis: usize| {
                let mut v: Vec<f32> = shown.iter().map(|p| p[axis]).filter(|c| c.is_finite()).collect();
                v.sort_by(f32::total_cmp);
                let at = |f: f32| v.get((f * (v.len().max(1) - 1) as f32) as usize).copied().unwrap_or(0.0);
                (at(0.02), at(0.98))
            };
            let ((x0, x1), (y0, y1)) = (range(ax), range(ay));
            let span = (x1 - x0).max(y1 - y0).max(1e-6) * 1.1;
            for p in &shown {
                let x = ((p[ax] - (x0 + x1) / 2.0) / span + 0.5) * PANEL as f32;
                let y = (0.5 - (p[ay] - (y0 + y1) / 2.0) / span) * PANEL as f32;
                if (0.0..PANEL as f32).contains(&x) && (0.0..PANEL as f32).contains(&y) {
                    let at = ((row * PANEL + y as usize) * w + panel * PANEL + x as usize) * 3;
                    rgb[at..at + 3].fill(255);
                }
            }
        }
    }
    (png::encode_rgb(w, h, &rgb), rows)
}

fn hex(s: &str) -> Result<u32, String> {
    let t = s.trim_start_matches("0x").replace('_', "");
    u32::from_str_radix(&t, 16).map_err(|_| format!("`{s}` is not a hexadecimal address"))
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        set: String::new(),
        parents: vec![],
        steps: 100_000_000,
        trace: None,
        trace_from: 0,
        gpu: None,
        gpu_scale: 1,
        wide: 0,
        list_times: 0,
        list_each: None,
        between: None,
        between_shots: None,
        styles: Default::default(),
        frame_times: None,
        pace: false,
        scout: false,
        events: 0,
        scans: 8,
        chain: 1,
        pvr: None,
        wait: None,
        until: None,
        polygons: None,
        views: false,
        hud_edges: false,
        probe: None,
        shown: None,
        eeprom: None,
        kept: None,
        net_board: false,
        net_ring: None,
        code: false,
        jit: false,
        jit_check: false,
        keys: Keys::new(),
        dips: 0,
        dials: Vec::new(),
        sent: 0,
        sent_log: None,
        ff_log: None,
        blocks: None,
        dis: vec![],
        dump: None,
        ram: None,
        picture: None,
        view: None,
        sheets: None,
        sheets_size: 0,
        frames: None,
        frames_from: 0,
        frames_every: 1,
        frames_most: 120,
        frames_wide: Vec::new(),
        screen: None,
        layers: None,
        points: None,
        moves: 0,
        load_state: None,
        save_state: None,
        save_at: None,
    };
    let mut names = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} wants a value"));
        match arg.as_str() {
            "--steps" => a.steps = value()?.replace('_', "").parse().map_err(|_| "--steps wants a number")?,
            "--events" => a.events = value()?.parse().map_err(|_| "--events wants a number")?,
            "--trace-from" => {
                a.trace_from = value()?.replace('_', "").parse().map_err(|_| "--trace-from wants a number")?
            }
            "--dump13" => a.dump = Some(value()?.into()),
            "--ram" => a.ram = Some(value()?.into()),
            "--points" => a.points = Some(value()?.into()),
            "--polygons" => a.polygons = Some(value()?.into()),
            "--views" => a.views = true,
            "--gpu-hud" => {
                a.hud_edges = match value()?.as_str() {
                    "edges" => true,
                    "center" | "centre" => false,
                    _ => return Err("--gpu-hud takes edges or center".into()),
                }
            }
            "--picture" => a.picture = Some(value()?.into()),
            "--shown" => a.shown = Some(value()?.into()),
            "--view" => a.view = Some(value()?.parse().map_err(|_| "--view takes a view's number")?),
            "--sheets" => a.sheets = Some(value()?.into()),
            "--sheets-size" => {
                a.sheets_size = value()?.parse().map_err(|_| "--sheets-size wants a number")?;
                if a.sheets_size >= model3::pci13::LEVELS {
                    return Err(format!("--sheets-size wants 0 to {}", model3::pci13::LEVELS - 1));
                }
            }
            "--screen" => a.screen = Some(value()?.into()),
            "--layers" => a.layers = Some(value()?.into()),
            "--frames" => a.frames = Some(value()?.into()),
            "--frames-from" => a.frames_from = value()?.parse().map_err(|_| "--frames-from wants a frame's number")?,
            "--frames-every" => {
                a.frames_every = value()?.parse().ok().filter(|&n| n > 0).ok_or("--frames-every wants a number")?
            }
            "--frames-wide" => {
                a.frames_wide = value()?
                    .split(',')
                    .map(|n| n.parse().map_err(|_| "--frames-wide wants numbers of points, as 83,186,413"))
                    .collect::<Result<_, _>>()?
            }
            "--frames-most" => a.frames_most = value()?.parse().map_err(|_| "--frames-most wants a number")?,
            "--load-state" => a.load_state = Some(value()?.into()),
            "--save-state" => a.save_state = Some(value()?.into()),
            "--save-at" => a.save_at = Some(value()?.replace('_', "").parse().map_err(|_| "--save-at wants a number")?),
            "--moves" => a.moves = value()?.parse().map_err(|_| "--moves wants a number")?,
            "--scans" => a.scans = value()?.parse().map_err(|_| "--scans wants a number")?,
            "--eeprom" => a.eeprom = Some(value()?.into()),
            "--kept" => a.kept = Some(value()?.into()),
            "--net-board" => a.net_board = true,
            "--net-ring" => {
                let v = value()?;
                let ring = v.split_once(',').and_then(|(c, n)| Some((c.parse().ok()?, n.parse().ok()?)));
                a.net_ring = Some(
                    ring.filter(|&(c, n)| (1..=31).contains(&c) && (1..=31).contains(&n))
                        .ok_or("--net-ring wants COUNT,NODE, each 1 to 31")?,
                );
                a.net_board = true;
            }
            "--code" => a.code = true,
            "--ppc-jit" => a.jit = true,
            "--ppc-jit-check" => (a.jit, a.jit_check) = (true, true),
            "--gpu" => a.gpu = Some(value()?.into()),
            "--gpu-wide" => a.wide = value()?.parse().map_err(|_| "--gpu-wide wants a number of points")?,
            "--gpu-scale" => {
                a.gpu_scale = value()?.parse().ok().filter(|n| (1..=8).contains(n)).ok_or("--gpu-scale wants 1 to 8")?
            }
            "--frame-times" => a.frame_times = Some(value()?.parse().map_err(|_| "--frame-times wants milliseconds")?),
            "--pace" => a.pace = true,
            "--scout" => a.scout = true,
            "--list-times" => a.list_times = value()?.parse().map_err(|_| "--list-times wants a number")?,
            "--list-each" => {
                let scales: Result<Vec<u32>, _> = value()?.split(',').map(str::parse).collect();
                let scales = scales.map_err(|_| "--list-each wants 0 or scales, as 2,4")?;
                a.list_each = Some(scales.into_iter().filter(|&k| k > 0).map(|k| k.min(8)).collect());
            }
            "--between" => {
                a.between =
                    Some(value()?.parse().ok().filter(|t| (0.0..1.0).contains(t)).ok_or("--between wants 0 to 1")?)
            }
            "--between-shots" => a.between_shots = Some(value()?.into()),
            "--styles" => a.styles = styles(value()?)?,
            "--keys" => a.keys.extend(keys(value()?)?),
            "--dips" => a.dips = u8::from_str_radix(value()?, 16).map_err(|_| "--dips wants a hex byte")?,
            "--dials" => {
                a.dials = value()?
                    .split(',')
                    .map(|d| u8::from_str_radix(d, 16))
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--dials wants hex bytes with commas between")?
            }
            "--sent-log" => a.sent_log = Some(value()?.into()),
            "--ff-log" => a.ff_log = Some(value()?.into()),
            "--blocks" => a.blocks = Some(value()?.into()),
            "--sent" => a.sent = value()?.parse().map_err(|_| "--sent wants a number")?,
            "--probe" => {
                let v = value()?;
                let at = v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
                a.probe = Some(at.ok_or("--probe wants X,Y")?)
            }
            "--wait" => a.wait = Some(value()?.parse().map_err(|_| "--wait wants a number")?),
            "--until" => a.until = Some(hex(value()?).map_err(|_| "--until takes an address, as --until 307dc")?),
            "--pvr" => {
                let v = value()?;
                a.pvr =
                    Some(u32::from_str_radix(v.trim_start_matches("0x"), 16).map_err(|_| "--pvr wants a hex number")?)
            }
            "--chain" => {
                a.chain = match value()?.as_str() {
                    "6" => 1,
                    "9" => 2,
                    _ => return Err("--chain wants 6 or 9".into()),
                }
            }
            "--trace" => {
                let v = value()?;
                let (lo, hi) = v.split_once('-').ok_or("--trace wants FIRST-LAST, in hexadecimal")?;
                a.trace = Some((hex(lo)?, hex(hi)?));
            }
            "--dis" => {
                let v = value()?;
                let (at, n) = v.split_once(',').unwrap_or((v, "16"));
                a.dis.push((hex(at)?, n.parse().map_err(|_| "--dis wants ADDR[,COUNT]")?));
            }
            f if f.starts_with("--") => return Err(format!("m3-boot: unknown option {f}")),
            name => names.push(name.to_string()),
        }
    }
    if a.save_at.is_some() && a.save_state.is_none() {
        return Err("--save-at goes with --save-state FILE".into());
    }
    // In-betweens are of the pictures listed as the player lists them.
    if a.between.is_some() && a.list_each.is_none() {
        a.list_each = Some(Vec::new());
    }
    let mut names = names.into_iter();
    a.set = names.next().ok_or("m3-boot wants a set: remodel m3-boot SET [PARENT...]")?;
    a.parents = names.collect();
    Ok(a)
}

fn event_line(e: &Event) -> String {
    let kind = if e.kind == Kind::Read { "read " } else { "write" };
    format!("    pc {:08x}  {kind} {} at {:08x}  {:0w$x}", e.pc, e.size, e.addr, e.value, w = 2 * usize::from(e.size))
}

fn log_pages(log: &Log) {
    for ((page, kind), u) in &log.pages {
        let kind = if *kind == Kind::Read { "read " } else { "write" };
        println!(
            "    {:04x}xxxx {kind} {:>10}  {:08x}-{:08x}  first: pc {:08x}, {} bytes, {:x}",
            page, u.count, u.lowest, u.highest, u.first.pc, u.first.size, u.first.value
        );
    }
}

fn listing(m: &Machine, at: u32, count: u32) {
    for k in 0..count {
        let pc = at.wrapping_add(4 * k);
        match m.bus.peek32(pc) {
            Some(w) => println!("    {pc:08x}: {w:08x}  {}", ppc::decode(pc, w)),
            None => println!("    {pc:08x}: nothing known here"),
        }
    }
}

pub fn boot(rom_dir: &Path, args: &[String]) -> Result<(), String> {
    model3::save::set_made_by(remodel_version::VERSION);
    let a = parse(args)?;
    let set = rom::Set::open(rom_dir, &a.set, &a.parents)?;
    let roms = rom::Roms::load(&set)?;
    let names = |sockets: &[u32]| -> String {
        sockets.iter().filter_map(|s| roms.names.get(s)).cloned().collect::<Vec<_>>().join(", ")
    };
    println!("{}", a.set);
    let prog_len = roms.program.len();
    println!(
        "  program ROM   {} MB at {:08x} ({})",
        prog_len >> 20,
        (prog_len as u32).wrapping_neg(),
        names(&rom::PROGRAM_SOCKETS)
    );
    if let Some(words) = &roms.models {
        println!("  model ROM     {} MB ({})", words.len() >> 18, names(&rom::MODEL_SOCKETS));
    }
    for (g, sockets) in rom::DATA_SOCKETS.iter().enumerate() {
        match &roms.data[g] {
            Some(d) => println!("  data ROM {g}    {} MB ({})", d.len() >> 20, names(sockets)),
            None => println!("  data ROM {g}    none (sockets {}-{})", sockets[0], sockets[3]),
        }
    }
    let mut m = Machine::new(roms);
    println!(
        "  board         {:?} (by where the program looks for the PCI bridge), CPU version {:08x}",
        m.bus.board,
        a.pvr.unwrap_or(m.cpu.pvr)
    );
    let versions = scan::versions_in(&m.bus.roms.program);
    m.bus.tap = scan::Tap::new(scan::chain(a.chain, &versions));
    m.bus.tap.later = m.bus.board == model3::bus::Board::Later;
    m.bus.tap.keep = a.scans;
    if let Some(wait) = a.wait {
        m.bus.wait = wait;
    }
    m.idle.on = model2::idle::default_on();
    // Translated where a block is first wanted, so a run repeats in
    // time; with REMODEL_PPC_JIT_BG, on other threads as the window
    // translates (the same state, in another host time).
    let background = std::env::var_os("REMODEL_PPC_JIT_BG").is_some();
    m.set_jit(a.jit, background)?;
    m.jit_check = a.jit_check;
    if let Some((_, list)) = crate::JIT_LIST.get() {
        m.set_jit_list(list.clone());
    }
    if let Some(jit) = &mut m.jit {
        jit.count_calls(a.jit_check || std::env::var_os("REMODEL_PPC_JIT_CALLS").is_some());
        // As the window translates: in two tiers on other threads
        // (`PpcJit::new`), or with the optimiser alone.
        if !background || std::env::var_os("REMODEL_PPC_JIT_OPT").is_some() {
            jit.set_optimise(std::env::var_os("REMODEL_PPC_JIT_OPT").is_some());
        }
    }
    if let Some(pvr) = a.pvr {
        m.cpu.pvr = pvr;
    }
    m.set_net_board(a.net_board);
    if let (Some(net), Some((count, node))) = (&mut m.bus.net, a.net_ring) {
        (net.nodes, net.node) = (count, node);
    }
    if let Some(net) = &m.bus.net {
        println!("  network board present, reporting {} nodes, this one node {}", net.nodes, net.node);
    }
    m.bus.inputs.dips = a.dips;
    for (dial, value) in m.bus.inputs.dials.iter_mut().zip(&a.dials) {
        *dial = *value;
    }
    m.bus.serial.keep = a.sent;
    if a.code {
        m.cover = Some(model3::code::Cover::new(m.bus.ram.len(), m.bus.roms.program.len()));
    }
    m.bus.serial.log = a.sent_log.is_some().then(Vec::new);
    m.bus.ff_tap = a.ff_log.is_some().then(Vec::new);
    if let Some(file) = &a.kept {
        match std::fs::read(file) {
            Ok(bytes) => {
                m.bus.remember(&bytes, &a.set).map_err(|e| format!("{}: {e}", file.display()))?;
                println!("  kept          from {}", file.display());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!("  kept          nothing ({} is not there yet)", file.display())
            }
            Err(e) => return Err(format!("{}: {e}", file.display())),
        }
    }
    if let Some(file) = &a.eeprom {
        match std::fs::read(file) {
            Ok(bytes) => {
                m.bus.eeprom.load(&bytes);
                println!("  EEPROM        from {}", file.display());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!("  EEPROM        blank ({} is not there yet)", file.display())
            }
            Err(e) => return Err(format!("{}: {e}", file.display())),
        }
    }
    // The switches with no key held, as the run started them: a state
    // saved while a key script held one has it held, and must not keep it.
    let idle = m.bus.inputs.clone();
    if let Some(file) = &a.load_state {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let id = model3::save::Identity::of(&a.set, &m);
        let state = model3::save::decode(&bytes, &id).map_err(|e| format!("{}: {e}", file.display()))?;
        m.load_state(&state.machine).map_err(|e| format!("{}: {e}", file.display()))?;
        println!(
            "  save state    from {} ({:.1} MB), at the time of {} instructions, frame {}",
            file.display(),
            bytes.len() as f64 / 1e6,
            m.cpu.icount,
            m.frames
        );
    }
    let mut saving = a.save_state.as_ref().map(|file| Saving {
        file: file.clone(),
        set: a.set.clone(),
        left: a.save_at.unwrap_or(u64::MAX),
    });
    m.bus.scsi.keep = a.moves;
    m.bus.dma.keep = a.moves;
    m.bus.unknown.keep = a.events;
    m.bus.trace.keep = m.bus.trace.keep.max(a.events);
    // Pictures are of the scene as it was at the last trigger.
    m.bus.pci13.latch = a.list_each.is_some()
        || a.frames.is_some()
        || a.screen.is_some()
        || a.picture.is_some()
        || a.points.is_some()
        || a.polygons.is_some();
    let layout = model3::scene::Layout::of(&versions);
    let shots = match &a.frames {
        Some(dir) => {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            Some(Shots {
                dir: dir.clone(),
                from: a.frames_from,
                every: a.frames_every,
                most: a.frames_most,
                seen: 0,
                made: 0,
                triggered_in: 0,
                looked_in: 0,
                layout,
                wide: a.frames_wide.clone(),
                beside: romset::games::m3_wide(&a.set),
                hud: model3::hud_edges::wide_hud(&a.set).filter(|_| a.hud_edges),
                races: Vec::new(),
                gpu: WideGpu::default(),
                views: a.views,
            })
        }
        None => None,
    };
    let scout = a.scout.then(|| {
        use model3::scout;
        let t = std::time::Instant::now();
        let s = scout::Scout::start(&mut m, scout::FRAMES, scout::script(scout::ATTRACT, scout::FRAMES));
        (s, t.elapsed())
    });
    let started = std::time::Instant::now();
    // The last instructions one at a time, to say whether it is in a loop.
    let body = a.steps.saturating_sub(TAIL);
    let untraced = a.trace_from.min(body);
    let timing = a.frame_times.map(|ms| FrameTimes {
        over_us: (ms * 1e3) as u64,
        frame: m.frames,
        started: std::time::Instant::now(),
        icount: m.cpu.icount,
        jit: jit_stats(&m),
        slow: 0,
        longest: (0, 0),
        pace: a.pace.then(|| (std::time::Instant::now(), m.frames)),
    });
    let lists = match &a.list_each {
        Some(scales) => {
            let gpu = match scales.is_empty() {
                true => None,
                false => {
                    let host = gpu::Renderer::new()?;
                    let mut renderer = gpu::m3::Renderer::new(host.device(), host.queue());
                    renderer.set_styles(a.styles.clone());
                    let draws = vec![Vec::new(); scales.len()];
                    let (scales, sends, pictures, hash) = (scales.clone(), Vec::new(), u64::MAX, linknet::FNV_START);
                    Some(ListingGpu { host, renderer, scales, pictures, parts: 0, sends, draws, hash })
                }
            };
            let (kept, lists, hash) = (Default::default(), Vec::new(), linknet::FNV_START);
            let between = a.between.map(|t| crate::m3_between::Probe::new(t, a.between_shots.clone()));
            Some(Listing { layout, kept, lists, hash, pictures: u64::MAX, changed: Vec::new(), gpu, between })
        }
        None => None,
    };
    let mut doing = Doing { idle, keys: a.keys.clone(), shots, until: a.until, reached: false, timing, listing: lists };
    let mut stop = run_saving(&mut m, untraced, &mut doing, &mut saving)?;
    m.bus.trace_range = a.trace;
    if let Some(cover) = m.cover.as_mut().filter(|_| untraced != 0) {
        cover.count_from_here();
    }
    if stop.is_none() {
        stop = run_saving(&mut m, body - untraced, &mut doing, &mut saving)?;
    }
    let mut tail = BTreeSet::new();
    if stop.is_none() && !doing.reached {
        for _ in 0..a.steps.min(TAIL) {
            tail.insert(m.cpu.pc);
            if let Err(s) = m.run(1) {
                stop = Some(s);
                break;
            }
        }
    }
    if let Some(s) = &saving {
        s.write(&m)?;
    }
    if let Some(file) = &a.kept {
        model3::kept::write_file(file, &m.bus.kept(&a.set)).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    if let Some(file) = &a.eeprom {
        std::fs::write(file, m.bus.eeprom.save()).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    let secs = started.elapsed().as_secs_f64();
    // `--between`'s check, said at the end.
    let between = doing.listing.as_mut().map_or(Ok(()), Listing::report);
    println!("  ran           the time of {} instructions in {secs:.3} s", m.cpu.icount);
    match stop {
        Some(s) => println!("  stopped       {s:?}"),
        None if doing.reached => println!("  reached       {:08x}, where --until said to stop", m.cpu.pc),
        None => {
            let (lo, hi) = (tail.first().copied().unwrap_or(m.cpu.pc), tail.last().copied().unwrap_or(m.cpu.pc));
            println!(
                "  still running the last {} instructions were at {} addresses, {lo:08x}-{hi:08x}{}",
                a.steps.min(TAIL),
                tail.len(),
                if tail.len() <= 64 { " (a loop)" } else { "" }
            );
        }
    }
    let c = &m.cpu;
    println!("  pc {:08x}  lr {:08x}  msr {:08x}  srr0 {:08x}  srr1 {:08x}", c.pc, c.lr, c.msr, c.srr0, c.srr1);
    println!(
        "  dar {:08x}  dsisr {:08x}  hid0 {:08x}  sdr1 {:08x}  time base {:x}",
        c.dar,
        c.dsisr,
        c.hid0,
        c.sdr1,
        c.timebase()
    );
    let bats =
        |bats: &[[u32; 2]; 4]| bats.iter().map(|[u, l]| format!("{u:08x}:{l:08x}")).collect::<Vec<_>>().join(" ");
    println!("  ibat {}\n  dbat {}", bats(&c.ibat), bats(&c.dbat));
    for row in c.gpr.chunks(8).enumerate() {
        let regs: Vec<String> = row.1.iter().map(|r| format!("{r:08x}")).collect();
        println!("  r{:<2} {}", row.0 * 8, regs.join(" "));
    }
    // The compiled code's frames: a back chain at 0(r1), and each caller's
    // return address at 4 of its own frame. Hand-written routines differ.
    let mut frame = c.gpr[1];
    let mut returns = Vec::new();
    while let Some(up) = m.bus.peek32(frame).filter(|&up| up > frame && returns.len() < 12) {
        returns.push(format!("{:08x}", m.bus.peek32(up.wrapping_add(4)).unwrap_or(0)));
        frame = up;
    }
    if !returns.is_empty() {
        println!("  return addresses up the stack (if these are compiled frames): {}", returns.join(" "));
    }
    println!(
        "  data ROM bank {}  frames {}  interrupts: status {:02x}, enable {:02x}",
        m.bus.bank,
        m.frames,
        m.bus.irq_sources(),
        m.bus.irq_enable
    );
    println!("  state hash    {:016x}", m.hash());
    if let Some(t) = &doing.timing {
        println!(
            "  frame times   {} frames over a frame's time; the longest frame {}, {:.1} ms",
            t.slow,
            t.longest.0,
            t.longest.1 as f64 / 1e3
        );
    }
    let started_in = |t: std::time::Duration| format!("(started in {:.1} ms)", t.as_secs_f64() * 1e3);
    match scout {
        Some((Some(s), t)) if s.done() => println!("  scout         ran {} frames ahead {}", s.join(), started_in(t)),
        Some((Some(_), t)) => println!("  scout         still running at the end {}", started_in(t)),
        Some((None, _)) => println!("  scout         none (the JIT translates on this thread: REMODEL_PPC_JIT_BG)"),
        None => {}
    }
    let idle = &m.idle;
    if !idle.on {
        println!("  idle skip     off");
    } else {
        let mut loops: Vec<(&u32, &(u64, u64))> = idle.loops.iter().collect();
        loops.sort_by_key(|l| std::cmp::Reverse(l.1 .0));
        let list: Vec<String> = loops
            .iter()
            .take(6)
            .map(|(at, (n, pass))| format!("{at:08x} ({pass}) {:.1}%", 100.0 * *n as f64 / m.cpu.icount.max(1) as f64))
            .collect();
        println!(
            "  idle skip     {} instructions ({:.1}%) in {} skips, {} loops; {} of {} probes refused{}{}",
            idle.stats.skipped,
            100.0 * idle.stats.skipped as f64 / m.cpu.icount.max(1) as f64,
            idle.stats.skips,
            idle.loops.len(),
            idle.stats.refused,
            idle.stats.probes,
            if list.is_empty() { "" } else { "; the most: " },
            list.join(", ")
        );
    }
    if let Some(jit) = &m.jit {
        let s = &jit.stats;
        let ran = (m.cpu.icount - m.idle.stats.skipped).max(1);
        println!(
            "  jit           {} blocks of {} instructions ({} of them the interpreter's) in {:.0} ms, {} KB of code; \
             {} runs of blocks ran {} instructions ({:.1}% of those run); {} blocks dropped as their code was written \
             over ({} kept as their page was written elsewhere, {} translations stale), {} as their address moved, \
             {} pages given up; {} blocks translated again with the optimiser; {} queued ahead from the hot-block \
             list; {} times \
             from the machine, {} code pages looked for in the TLB on the way",
            s.blocks,
            s.instructions,
            s.interpreted,
            s.time.as_secs_f64() * 1000.0,
            s.code_bytes / 1024,
            s.runs,
            s.ran,
            100.0 * s.ran as f64 / ran as f64,
            s.rewritten,
            s.kept,
            s.stale,
            s.moved,
            s.given_up,
            s.promoted,
            s.ahead,
            s.entered,
            s.looked
        );
    }
    if let Some(jit) = &m.jit {
        let c = jit.calls();
        println!("  jit maps      {:?}", jit.maps());
        let mut by: Vec<(&&str, &u64)> = c.interpreted.iter().collect();
        by.sort_by_key(|b| std::cmp::Reverse(*b.1));
        let list: Vec<String> = by.iter().take(24).map(|(name, n)| format!("{name} {n}")).collect();
        println!(
            "  jit calls     {} loads, {} stores, {} of the interpreter's instructions: {}",
            c.loads,
            c.stores,
            c.interpreted.values().sum::<u64>(),
            list.join(", ")
        );
    }
    if let Some(cover) = &m.cover {
        code_report(&m, cover);
    }
    let (i, port) = (&m.bus.inputs, &m.bus.serial);
    println!(
        "  the serial port sent {} bytes (mode {:02x}, command {:02x}); the lamps' byte {:02x}, written {} times; {} bytes to the port before it, the last {:02x}",
        port.count, port.mode, port.command, i.lamps, i.lamps_count, i.sent_count, i.sent
    );
    if let (Some(file), Some(log)) = (&a.sent_log, &port.log) {
        // A line a byte, as `sound-render` reads Model 2's: the frame it
        // was sent in, `data`, the byte.
        let text: String = log.iter().map(|&(at, byte)| format!("{} data {byte:02x}\n", at / m.frame_period)).collect();
        std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))?;
        println!("    all {} in {}", log.len(), file.display());
    }
    if let (Some(file), Some(tap)) = (&a.ff_log, &m.bus.ff_tap) {
        // A line a byte: the frame it was written in, the port, the byte.
        let text: String =
            tap.iter().map(|&(at, port, byte)| format!("{} {port:08x} {byte:02x}\n", at / m.frame_period)).collect();
        std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))?;
        println!("  the drive board was sent {} bytes, all in {}", tap.len(), file.display());
    }
    if !port.last.is_empty() {
        let bytes: Vec<String> = port.last.iter().map(|b| format!("{b:02x}")).collect();
        println!("    the last {} sent: {}", bytes.len(), bytes.join(" "));
    }
    let tap = &m.bus.tap;
    if tap.resets + tap.instruction_loads > 0 {
        let ids: Vec<String> = tap.chain().iter().filter_map(|c| c.id).map(|id| format!("{id:08x}")).collect();
        println!("  scan chain: {}", ids.join(" "));
        println!(
            "    {} resets, {} instruction loads, {} data loads; the first of those:",
            tap.resets, tap.instruction_loads, tap.loads
        );
        for l in &tap.log {
            let name = tap.chain()[l.chip].name().unwrap_or("no ID");
            println!("    chip {} ({name}), instruction {:x}: {} bits, {:x}", l.chip, l.instruction, l.bits, l.value);
        }
    }
    let period = m.frame_period;
    if let Some(base) = m.bus.scsi.base() {
        let c = &m.bus.scsi;
        println!("  SCSI chip at {base:08x}: {} memory moves, {} bytes; the first:", c.moves, c.bytes);
        for (source, dest, bytes) in &c.first_moves {
            println!("    {bytes:#x} bytes from {source:08x} to {dest:08x}");
        }
        if !c.last_moves.is_empty() {
            println!("    the last {} (frame, instructions into it):", c.last_moves.len());
        }
        for m in &c.last_moves {
            let (frame, into) = (m.at / period, m.at % period);
            println!(
                "    {frame:5} {into:8}  {:#8x} bytes from {:08x} to {:08x}  {:08x} {:08x}",
                m.bytes, m.source, m.dest, m.head[0], m.head[1]
            );
        }
        if let Some((at, word)) = c.unknown {
            println!("    a script instruction the model does not know: {word:08x} at {at:08x}");
        }
    }
    if let Some(base) = m.bus.dma.base() {
        use model3::dma::{SELECT_CONFIG, SELECT_STATUS, SELECT_WHICH};
        let d = &m.bus.dma;
        println!(
            "  PCI device 13 at {base:08x}, the way to the 3D hardware: {} copies, {} words; the first:",
            d.copies, d.words
        );
        for c in &d.first_copies {
            println!("    {:#x} words from {:08x} to {:08x}", c.words, c.source, c.dest);
        }
        if !d.last_copies.is_empty() {
            println!("    the last {} (frame, instructions into it):", d.last_copies.len());
        }
        for c in &d.last_copies {
            let (frame, into) = (c.at / period, c.at % period);
            println!(
                "    {frame:5} {into:8}  {:#8x} words from {:08x} to {:08x}  {:08x} {:08x}",
                c.words, c.source, c.dest, c.head[0], c.head[1]
            );
        }
        for ((select, write), (count, first)) in &d.asked {
            let which = select & SELECT_WHICH;
            let what = match select & !SELECT_WHICH {
                SELECT_CONFIG => format!("configuration register {which:02x}"),
                SELECT_STATUS => format!("status word {}", which / 4),
                _ => format!("word {select:08x} (not known)"),
            };
            let did = if *write { "written" } else { "read" };
            println!("    through it, the 3D hardware's {what}: {did} {count} times, first {first:08x}");
        }
    }
    {
        use model3::tiles::{HEIGHT, LAYERS, SEE_THROUGH, SETTINGS, WIDTH};
        let t = &m.bus.tiles;
        let which = |f: &dyn Fn(usize) -> bool| {
            let layers: Vec<String> = (0..LAYERS).filter(|&n| f(n)).map(|n| n.to_string()).collect();
            if layers.is_empty() {
                "none".to_string()
            } else {
                layers.join(", ")
            }
        };
        if let Some(file) = &a.blocks {
            let lines: Vec<String> = m
                .bus
                .unscramble
                .calls
                .iter()
                .map(|c| {
                    let words: Vec<String> = c.block.iter().map(|w| format!("{w:04x}")).collect();
                    format!("{:04x} {:08x} {} {}", c.number, c.pc, c.reads, words.join(" "))
                })
                .collect();
            std::fs::write(file, lines.join("\n") + "\n").map_err(|e| format!("{}: {e}", file.display()))?;
        }
        for c in &m.bus.unscramble.calls {
            println!(
                "  the block device: {} words and the number {:04x} from pc {:08x}, {} words read: {}",
                c.block.len(),
                c.number,
                c.pc,
                c.reads,
                match c.found {
                    Some(at) => format!("the answer the game keeps at {at:08x}"),
                    None => "a routine that only returns (the game keeps no answer by the block)".to_string(),
                }
            );
        }
        println!(
            "  the 2D device: fades {:06x} {:06x}, layer settings {:08x} (in front of the 3D picture: {}; points of four bits: {})",
            t.register(0x40),
            t.register(0x44),
            t.register(SETTINGS),
            which(&|n| t.in_front(n)),
            which(&|n| t.four_bits(n)),
        );
        if let Some(dir) = &a.dump {
            // The 2D device's memory as it was written, and its
            // registers' words, little-endian.
            let (memory, registers) = t.contents();
            let registers: Vec<u8> = registers.iter().flat_map(|w| w.to_le_bytes()).collect();
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            for (name, bytes) in [("f1000000.bin", memory), ("f1180000.bin", &registers[..])] {
                let file = dir.join(name);
                std::fs::write(&file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
            }
        }
        if let Some(file) = &a.layers {
            // The four layers as they are on the screen, two by two;
            // see-through points dark grey.
            let mut rgb = vec![0x20; 3 * 2 * WIDTH * 2 * HEIGHT];
            for layer in 0..LAYERS {
                for at in 0..WIDTH * HEIGHT {
                    let (x, y) = (at % WIDTH, at / WIDTH);
                    let colour = t.point(layer, x, y);
                    if colour & SEE_THROUGH == 0 {
                        let to = 3 * ((layer / 2 * HEIGHT + y) * 2 * WIDTH + layer % 2 * WIDTH + x);
                        rgb[to..to + 3].copy_from_slice(&model3::tiles::rgb(colour));
                    }
                }
            }
            let image = png::encode_rgb(2 * WIDTH, 2 * HEIGHT, &rgb);
            std::fs::write(file, image).map_err(|e| format!("{}: {e}", file.display()))?;
            println!("    its layers drawn in {}", file.display());
        }
    }
    if let Some(base) = m.bus.pci13.base() {
        let d = &m.bus.pci13;
        println!(
            "  {} at {base:08x}: its trigger written {} times (last {:08x}), its word {:08x}; memories:",
            if m.bus.dma.base().is_some() { "the 3D hardware" } else { "PCI device 13" },
            d.triggers,
            d.last_trigger,
            d.word
        );
        // The scene as it was at the last trigger, if that was kept.
        let triggered = d.as_triggered();
        let live = d;
        let d = triggered.as_ref().unwrap_or(live);
        let s = model3::scene::walk(d, m.bus.roms.models(), layout);
        println!(
            "    its scene: {} views, {} nodes, {} lists, {} models ({} of them in the memory at {:08x}) of {} polygons{}{}",
            s.views,
            s.nodes,
            s.lists,
            s.models.len(),
            s.models_written(),
            base + model3::pci13::MEMORIES[3],
            s.polygons,
            if s.endless > 0 { format!(" ({} models with no end found)", s.endless) } else { String::new() },
            if s.gave_up { "; the walk gave up" } else { "" }
        );
        if s.textures_moved > 0 {
            println!("    {} nodes move their textures on the sheets", s.textures_moved);
        }
        if a.views {
            // Each view's rectangle and layer, and where on the screen the
            // models it shows are placed (their origins, projected).
            let views = model3::scene::views(d);
            let mut placed: Vec<Vec<(u32, [f32; 3])>> = vec![Vec::new(); views.len()];
            model3::scene::each_model(d, layout, &mut |view, model, p: &model3::scene::Placing| {
                if let Some(v) = placed.get_mut(view as usize) {
                    v.push((model, p.t));
                }
            });
            let t = &m.bus.tiles;
            for layer in 0..model3::tiles::LAYERS {
                println!(
                    "    2D layer {layer}: {}, scroll {:08x}",
                    if t.in_front(layer) { "in front" } else { "behind" },
                    t.register(model3::tiles::SCROLL + 4 * layer as u32)
                );
            }
            for (n, (v, models)) in views.iter().zip(&placed).enumerate() {
                let at: Vec<String> = models
                    .iter()
                    .take(12)
                    .map(|(m, t)| match v.project(*t) {
                        Some(s) => format!("{m:06x}@{:.0},{:.0} z{:.1}", s[0], s[1], -t[2]),
                        None => format!("{m:06x}@behind"),
                    })
                    .collect();
                println!(
                    "    view {n}: {:.0},{:.0} {:.0}x{:.0} layer {}, backdrop {:.0} of {:.0?}, {} models: {}",
                    v.x0,
                    v.y0,
                    v.width,
                    v.height,
                    v.layer,
                    v.backdrop * 255.0,
                    v.haze.colour,
                    models.len(),
                    at.join(" ")
                );
            }
        }
        if let Some(file) = &a.polygons {
            // A model's polygons once for each view it is reached in.
            let models = model3::scene::Models { written: &d.memories[3], rom: m.bus.roms.models() };
            let (mut text, mut seen) = (String::new(), std::collections::BTreeSet::new());
            model3::scene::each_model(d, layout, &mut |view, model, _: &model3::scene::Placing| {
                if seen.insert((view, model)) {
                    for (index, polygon) in models.polygons(model).iter().enumerate() {
                        let words: Vec<String> = polygon.header.iter().map(|w| format!("{w:08x}")).collect();
                        // Each corner: its place, its normal's bytes and its texture word.
                        let corners: Vec<String> = polygon
                            .corners
                            .iter()
                            .map(|c| {
                                let [x, y, z] = c.at;
                                let [i, j, k] = c.normal.map(|n| n as u8);
                                format!("{x},{y},{z},{i:02x}{j:02x}{k:02x},{:08x}", c.texture)
                            })
                            .collect();
                        text += &format!("{view} {model:06x} {index} {} | {}\n", words.join(" "), corners.join(" "));
                    }
                }
            });
            println!(
                "    {} polygons' words (view, model, number, seven words, corners) in {}",
                text.lines().count(),
                file.display()
            );
            std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        if let Some(file) = &a.points {
            let points = model3::scene::points(d, m.bus.roms.models(), layout, MOST_POINTS);
            let (image, rows) = points_image(&points);
            println!("    {} corners of {rows} views drawn in {}", points.len(), file.display());
            std::fs::write(file, image).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        println!("    {} pictures placed on its sheets, {} other things sent as pictures", d.pictures, d.not_pictures);
        if let Some(file) = &a.sheets {
            let level = a.sheets_size;
            let (width, height) = (model3::pci13::SHEET_WIDTH >> level, model3::pci13::SHEET_HEIGHT >> level);
            let mut rgb = Vec::with_capacity(3 * width * height * model3::pci13::SHEETS);
            for sheet in 0..model3::pci13::SHEETS {
                for at in 0..width * height {
                    rgb.extend(&model3::draw::fives(d.point_of(sheet, level, at % width, at / width))[..3]);
                }
            }
            // A name ending .raw: the points as they are, 16 bits each,
            // the high byte first.
            let image = if file.extension().is_some_and(|e| e == "raw") {
                let points =
                    (0..model3::pci13::SHEETS).flat_map(|sheet| (0..width * height).map(move |at| (sheet, at)));
                points.flat_map(|(sheet, at)| d.point_of(sheet, level, at % width, at / width).to_be_bytes()).collect()
            } else {
                png::encode_rgb(width, height * model3::pci13::SHEETS, &rgb)
            };
            std::fs::write(file, image).map_err(|e| format!("{}: {e}", file.display()))?;
            println!("    its sheets drawn in {}", file.display());
        }
        if let Some(file) = &a.picture {
            let mut probe = (a.probe.is_some() || a.shown.is_some())
                .then(|| model3::draw::Probe { at: a.probe, ..Default::default() });
            let rom = m.bus.roms.models();
            let p = model3::draw::picture_probed(d, rom, layout, a.view, None, probe.as_mut());
            println!("    {} polygons drawn, {} by {}, in {}", p.polygons, p.width, p.height, file.display());
            let image = png::encode_rgb(p.width, p.height, &p.rgb);
            std::fs::write(file, image).map_err(|e| format!("{}: {e}", file.display()))?;
            if let (Some(probe), Some(file)) = (&probe, &a.shown) {
                let mut text = String::new();
                for s in &probe.shown {
                    let words: Vec<String> = s.header.iter().map(|w| format!("{w:08x}")).collect();
                    let faces = if s.faces { "towards" } else { "away" };
                    let faces = format!("{faces} {}", if s.clockwise { "clockwise" } else { "anticlockwise" });
                    let (view, model, polygon, points) = (s.view, s.model, s.polygon, s.points);
                    text += &format!("{points} {faces} {view} {model:06x} {polygon} {}\n", words.join(" "));
                }
                std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))?;
                let away = probe.shown.iter().filter(|s| !s.faces).count();
                println!(
                    "    {} polygons show in it, {away} of them facing away, listed in {}",
                    probe.shown.len(),
                    file.display()
                );
            }
            if let Some((mut probe, at)) = probe.and_then(|p| Some((p, a.probe?))) {
                // Nearest first: the first that paints solid is what shows.
                probe.hits.sort_by(|a, b| b.near.total_cmp(&a.near));
                println!("    at {}, {} of it: {} polygons, the nearest first", at.0, at.1, probe.hits.len());
                for h in probe.hits.iter().take(24) {
                    let words: Vec<String> = h.header.iter().map(|w| format!("{w:08x}")).collect();
                    let paint = h
                        .paint
                        .map_or("nothing".into(), |p| format!("{:02x}{:02x}{:02x} solid {}", p[0], p[1], p[2], p[3]));
                    println!(
                        "      view {} model {:06x} polygon {}, {:.3} away, {}, puts {paint}: {}",
                        h.view,
                        h.model,
                        h.polygon,
                        1.0 / h.near,
                        if h.faces { "facing the eye" } else { "facing away" },
                        words.join(" ")
                    );
                }
            }
        }
        if let Some(file) = &a.screen {
            let p = model3::draw::picture(d, m.bus.roms.models(), layout, a.view, Some(&m.bus.tiles));
            println!("    the screen, {} by {}, drawn in {}", p.width, p.height, file.display());
            let image = png::encode_rgb(p.width, p.height, &p.rgb);
            std::fs::write(file, image).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        if a.list_times != 0 {
            // The list as a window makes it, frame after frame: once with
            // no model kept, then with them.
            let rom = m.bus.roms.models();
            let mut kept = model3::draw::Kept::default();
            let started = std::time::Instant::now();
            let list = model3::draw::list_with(&mut kept, d, rom, layout, a.view, 0);
            let first = started.elapsed().as_secs_f64() * 1000.0;
            let hash_of = |list: &model3::draw::List| crate::gates::hash_hex(list_hash(list));
            let hash = hash_of(&list);
            // The models kept change nothing: the last list made with them
            // is the first.
            let mut last = None;
            let (mut least, mut sum) = (f64::MAX, 0.0);
            for _ in 0..a.list_times {
                let started = std::time::Instant::now();
                let again = model3::draw::list_with(&mut kept, d, rom, layout, a.view, 0);
                let took = started.elapsed().as_secs_f64() * 1000.0;
                last = Some(std::hint::black_box(again));
                least = least.min(took);
                sum += took;
            }
            println!(
                "    the list      {} polygons (hash {hash}), listed in {first:.2} ms with no model kept; then {} times in {:.2} ms each ({least:.2} ms the least)",
                list.items.len(),
                a.list_times,
                sum / f64::from(a.list_times),
            );
            if let Some(again) = last.filter(|again| hash_of(again) != hash) {
                return Err(format!("the list made with the models kept differs: hash {}", hash_of(&again)));
            }
        }
        if let Some(file) = &a.gpu {
            // The same screen on the GPU, and how it differs from the
            // software's at one pixel a point.
            let started = std::time::Instant::now();
            let mut list =
                model3::draw::list_with(&mut Default::default(), d, m.bus.roms.models(), layout, a.view, a.wide);
            let hud = model3::hud_edges::wide_hud(&a.set).filter(|_| a.hud_edges);
            // One screen: no race held on from before it.
            let race = &mut model3::hud_edges::Race::default();
            let (layers, _) = model3::hud_edges::place(&with_sky(&m), &mut list, hud.as_ref(), race);
            let listed = started.elapsed().as_secs_f64() * 1000.0;
            let host = gpu::Renderer::new()?;
            let mut r = gpu::m3::Renderer::new(host.device(), host.queue());
            r.send_sheets(d.sheets());
            let (w, h) = (list.width as u32, list.height as u32);
            let draw = |r: &mut gpu::m3::Renderer, scale: u32| {
                let t = r.draw(&list, Some((&layers[0], &layers[1])), scale);
                host.read_texture(t, w * scale, h * scale)
            };
            let rgba = draw(&mut r, 1);
            let soft = model3::draw::picture(d, m.bus.roms.models(), layout, a.view, Some(&m.bus.tiles));
            let (mut differ, mut far) = (0, 0);
            // (A wider picture: the screen's part of it.)
            let here = |n: usize| (n / soft.width) * w as usize + a.wide + n % soft.width;
            for (n, s) in soft.rgb.as_chunks::<3>().0.iter().enumerate() {
                let g = rgba.as_chunks::<4>().0[here(n)];
                let most = g.iter().zip(s).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
                differ += usize::from(most > 1);
                far += usize::from(most > 16);
            }
            // The picture to keep, and to time, with the styles asked for.
            r.set_styles(a.styles.clone());
            let rgba = if a.gpu_scale > 1 || a.styles.any() { draw(&mut r, a.gpu_scale) } else { rgba };
            let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
            println!(
                "    the screen on the GPU ({}), {} polygons listed in {listed:.1} ms: of {} points {differ} differ from the software's by over 1 level ({:.2}%), {far} by over 16; {} pixels a point in {}",
                host.adapter(),
                list.items.len(),
                soft.width * soft.height,
                100.0 * differ as f64 / (soft.width * soft.height) as f64,
                a.gpu_scale,
                file.display()
            );
            if a.list_times != 0 {
                // Each drawing waited for, so the GPU's own time is in it.
                let (mut all, mut own) = (Vec::new(), Vec::new());
                for _ in 0..a.list_times {
                    let started = std::time::Instant::now();
                    r.draw(&list, Some((&layers[0], &layers[1])), a.gpu_scale);
                    own.push(started.elapsed().as_secs_f64() * 1000.0);
                    host.device().poll(gpu::wgpu::PollType::wait_indefinitely()).map_err(|e| format!("gpu: {e}"))?;
                    all.push(started.elapsed().as_secs_f64() * 1000.0);
                }
                let least = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
                let (least_all, least_own) = (least(&all), least(&own));
                println!(
                    "    drawn on it {} times: to the GPU's end {} ({least_all:.2} ms the least); the call {} \
                     ({least_own:.2} ms the least)",
                    a.list_times,
                    spread(&mut all),
                    spread(&mut own),
                );
                if let Some(memory) = host.memory() {
                    println!("    GPU memory    {}", memory.line());
                }
            }
            let image = png::encode_rgb((w * a.gpu_scale) as usize, (h * a.gpu_scale) as usize, &rgb);
            std::fs::write(file, image).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        for (start, memory) in model3::pci13::MEMORIES.iter().zip(&live.memories) {
            println!("    {:08x}: {:#x} bytes written into", base + start, memory.len());
            if let Some(dir) = &a.dump {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                let file = dir.join(format!("{:08x}.bin", base + start));
                std::fs::write(&file, memory).map_err(|e| format!("{}: {e}", file.display()))?;
            }
        }
    }
    if let Some(file) = &a.ram {
        std::fs::write(file, &m.bus.ram).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    for ((device, reg, kind), (count, first)) in &m.bus.pci_unknown {
        let kind = if *kind == Kind::Read { "read".into() } else { format!("written, first {first:x}") };
        println!("  PCI device {device} (not modelled), configuration register {reg:02x}: {kind}, {count} times");
    }
    println!("  at the pc:");
    listing(&m, c.pc.wrapping_sub(16), 9);
    if !c.diag.unknown_spr.is_empty() {
        let s: Vec<String> = c.diag.unknown_spr.iter().map(|n| n.to_string()).collect();
        println!("  SPRs the core does not know: {}", s.join(", "));
    }
    match pages::map(c, &m.bus) {
        Some(runs) => {
            println!("  the game's page tables (through its segment registers) count as there:");
            for r in runs {
                let pp = match r.attr & pages::PP {
                    2 => "read, write",
                    3 => "read only  ",
                    _ => "by the key ",
                };
                let mut flags = String::new();
                for (bit, name) in [(0x80, "C"), (0x40, "W"), (0x20, "I"), (0x10, "M"), (0x08, "G")] {
                    if r.attr & bit != 0 {
                        flags += name;
                    }
                }
                println!("    {:08x}-{:08x}  {pp}  {flags}", r.first, r.last);
            }
        }
        None => println!("  the game's page tables: not set up (the segment registers do not point at tables)"),
    }
    if let Some(net) = &m.bus.net {
        println!(
            "  network board {} commands answered, program {:?}, network {}, {} frames of it, status {:04x}",
            net.commands,
            net.library(),
            if net.started { "started" } else { "not started" },
            net.frames,
            net.register(model3::netboard::STATUS)
        );
    }
    println!("  accesses outside the known map: {}", m.bus.unknown.total);
    log_pages(&m.bus.unknown);
    if !m.bus.unknown.events.is_empty() {
        println!("  the first {} of them:", m.bus.unknown.events.len());
        m.bus.unknown.events.iter().for_each(|e| println!("{}", event_line(e)));
    }
    if let Some((lo, hi)) = a.trace {
        println!("  accesses to {lo:08x}-{hi:08x}: {}", m.bus.trace.total);
        log_pages(&m.bus.trace);
        m.bus.trace.events.iter().for_each(|e| println!("{}", event_line(e)));
    }
    for (at, n) in a.dis {
        println!("  at {at:08x}:");
        listing(&m, at, n);
    }
    between
}

#[cfg(test)]
mod tests {
    use super::keys;
    use model3::keys::Key;

    #[test]
    fn a_key_script_names_switches_frames_and_dials() {
        let k = keys("900:test*4, 1000:coin1+start2,1100:c3,1200:dip7*1,5:dial2=7f").unwrap();
        assert_eq!(
            k,
            [
                (900, 904, Key::Held(0, 0x04)),
                (1000, 1003, Key::Held(0, 0x01)),
                (1000, 1003, Key::Held(0, 0x20)),
                (1100, 1103, Key::Held(2, 0x08)),
                (1200, 1201, Key::Held(4, 0x80)),
                (5, u64::MAX, Key::Dial(2, 0x7f)),
            ]
        );
        assert_eq!(keys("0:btest").unwrap(), [(0, 3, Key::Held(1, 0x80))]);
        for bad in ["test", "9:nothing", "9:c8", "9:dial8=00", "9:dial0=xyz", "x:test"] {
            assert!(keys(bad).is_err(), "{bad}");
        }
    }
}
