//! `remodel flicker-check`: find what flickers in a sequence of consecutive
//! frames (`--capture-seq`). A pixel that changes and is back at its old
//! colour within a few frames is a *toggle*. For each toggle the polygon
//! shown before (A) and the one shown instead (B) are looked up, and A is
//! searched for in the frame it vanished from, which tells the possible
//! causes apart:
//!
//! - `same`: the same polygon in another colour (texture, light, palette);
//! - `not-sent`: A's model or polygon isn't in the frame's stream: the game
//!   or the geometrizer left it out;
//! - `culled`: A is in the stream, but as a back face or not to be drawn;
//! - `flip`: both polygons are drawn and cover the pixel in both frames, and
//!   their order changed (their sort keys in both frames are reported);
//! - `covered`: A is drawn and covers the pixel, but B came in front of it;
//! - `cutout`: A covers the pixel with a transparent texel or a
//!   checkerboard hole;
//! - `moved`: A is drawn but no longer covers the pixel.
//!
//! Colours and polygons are the software renderer's (the depth buffer
//! off), at the native size unless `--height` says otherwise; `--gpu` takes
//! the colours from the GPU instead, `--depth` with its depth buffer on.
//!
//! `--moving` looks for flips while the camera moves too, by the polygon each
//! pixel shows instead of its colour. `--pops` follows whole models: those that
//! come into the stream or leave it well inside the picture, those swapped
//! for another in the same place (a level of detail), and those gone for a few
//! frames only.
//!
//! `--rule` sorts by another rule than the renderer's, to test what the board
//! may do, and `--decals` counts the evidence the games' own models hold: a
//! polygon lying in the plane of a larger one of the same model, inside it (a
//! window on a wall), is meant to show, so a rule that sorts it under
//! the larger one is wrong there. Rules are a key precision (`f24`, the
//! stream's; `f32`, the geometrizer's before it drops the low 8 bits, which
//! only 2A captures hold, `zlow.bin`;
//! `mN`, that rounded to N mantissa bits; `gapN`, that with values closer than N
//! steps of the one before taken as equal; `gapN-D`, or closer than D
//! millionths of a unit of depth, `raster::group_keys`) and which of two equal keys
//! shows (`new`, the later in the list; `old`, the earlier). Without it, the
//! renderer's own: `gap32-100` where the capture has the low bits, else `f24-new`.
//!
//! `--against NAME` compares two rules instead of two frames: every pair of
//! polygons of which one shows where the other did, with the frame where most
//! pixels changed and its crops (the other rule's picture, then this one's).
//!
//! `--chains` reports how far the renderer's groups of close keys reach, and
//! `--misdrawn` what that costs: the pixels where a polygon shows over one that
//! is nearer by both of the rule's limits.

use model2::capture::{self, Frame};
use model2::raster::{self, Placed, Poly};
use model2::video::{self, Hud, View};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;

pub struct Options {
    pub view: Option<View>,
    pub gpu: bool,
    pub depth: bool,
    /// None: the renderer's own.
    pub rule: Option<Rule>,
    /// `--against`: the rule to compare `rule` with.
    pub against: Option<Rule>,
    /// Only frames in this range (inclusive).
    pub range: (u64, u64),
    /// A change counts from this difference in a channel.
    pub threshold: u8,
    /// Longest excursion, in frames, that still counts as a toggle.
    pub hold: usize,
    pub top: usize,
    /// Count toggles only between frames whose camera stands still.
    pub still: bool,
    /// Only toggles inside this output rectangle (x0, y0, x1, y1).
    pub rect: Option<[usize; 4]>,
    /// Frames to save whole as `frame-N.png`.
    pub shots: Vec<u64>,
    /// Pixels to list every covering polygon of, in the frames drawn.
    pub probes: Vec<crate::depth_check::Probe>,
}

/// How a sort key is rounded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Precision {
    F24,
    F32,
    /// The full-precision value rounded to this many mantissa bits (the
    /// stream has 15, truncated).
    Bits(u8),
    /// Full-precision values that follow each other by less than this many
    /// steps of a 32-bit float are one key.
    Gap(u32),
    /// ... or by less than so many millionths of a unit of depth.
    Near(u32, u32),
}

/// A sorting rule to try ([`RULES`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rule {
    pub precision: Precision,
    /// Of two equal keys the earlier polygon in the list shows.
    pub old: bool,
}

/// The rules by name; the first is the renderer's for the stream's keys alone.
pub const RULES: [(&str, Rule); 8] = [
    ("f24-new", Rule { precision: Precision::F24, old: false }),
    ("f24-old", Rule { precision: Precision::F24, old: true }),
    ("f32-new", Rule { precision: Precision::F32, old: false }),
    ("f32-old", Rule { precision: Precision::F32, old: true }),
    ("m12-new", Rule { precision: Precision::Bits(12), old: false }),
    ("gap32", Rule { precision: Precision::Gap(32), old: false }),
    ("m12-old", Rule { precision: Precision::Bits(12), old: true }),
    ("gap32-100", Rule { precision: SHIPPED, old: false }),
];

/// The renderer's rule where the capture has the low bits.
const SHIPPED: Precision = Precision::Near(raster::KEY_GAP, (raster::KEY_NEAR * 1e6 + 0.5) as u32);

impl Rule {
    pub fn parse(s: &str) -> Option<Rule> {
        if let Some(r) = RULES.iter().find(|r| r.0 == s) {
            return Some(r.1);
        }
        if let Some((n, d)) = s.strip_prefix("gap").and_then(|s| s.split_once('-')) {
            return Some(Rule { precision: Precision::Near(n.parse().ok()?, d.parse().ok()?), old: false });
        }
        if let Some(n) = s.strip_prefix("gap") {
            return Some(Rule { precision: Precision::Gap(n.parse().ok()?), old: false });
        }
        let (bits, tie) = s.strip_prefix('m')?.split_once('-')?;
        let bits = bits.parse().ok().filter(|b| (1..23).contains(b))?;
        let old = match tie {
            "old" => true,
            "new" => false,
            _ => return None,
        };
        Some(Rule { precision: Precision::Bits(bits), old })
    }

    fn key(self, z24: f32, z32: f32) -> f32 {
        match self.precision {
            Precision::F24 => z24,
            Precision::F32 | Precision::Gap(_) | Precision::Near(..) => z32,
            Precision::Bits(n) => {
                let drop = 23 - n as u32;
                f32::from_bits(z32.to_bits().saturating_add(1 << (drop - 1)) >> drop << drop)
            }
        }
    }

    /// Whether `a` shows over `b`, by their keys and places in the list.
    fn over(self, a: &Sent, b: &Sent) -> bool {
        let (ka, kb) = (self.key(a.key24, a.key32), self.key(b.key24, b.key32));
        let tie = match self.precision {
            Precision::Gap(n) => ka.to_bits().abs_diff(kb.to_bits()) < n,
            Precision::Near(n, d) => ka.to_bits().abs_diff(kb.to_bits()) < n || (ka - kb).abs() < d as f32 * 1e-6,
            _ => ka == kb,
        };
        !tie && ka < kb || tie && (a.at > b.at) != self.old
    }
}

/// A polygon as the stream has it.
#[derive(Clone, Copy, Debug)]
struct Sent {
    id: Id,
    at: u32,
    /// The raster's rules draw it (its link and facing).
    drawn: bool,
    /// Its sort key's mode (attribute bits 10-11).
    mode: u32,
    key24: f32,
    key32: f32,
    /// A corner of it is in front of the eye, well inside the picture.
    in_view: bool,
}

/// Back at the old colour: at most this far off in a channel.
const SAME: u8 = 3;
/// The camera is still when the median model moved less than this, in game
/// pixels, since the frame before.
const STILL: f32 = 0.25;

/// A polygon across frames: its model (the block's texture point and
/// header addresses), which copy of the model in the frame, and its place
/// in the model's list.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
struct Id {
    model: (u32, u32),
    copy: u32,
    offset: u32,
}

/// The stream's polygons by the index of their attribute word.
fn identify(stream: &[u32], z_low: &[u8]) -> HashMap<u32, Sent> {
    let rd = |i: usize| stream.get(i).copied().unwrap_or(0xff00_000f);
    // A z word at both precisions.
    let z = |i: usize| {
        (f32::from_bits(rd(i) << 8), { f32::from_bits(rd(i) << 8 | z_low.get(i).copied().unwrap_or(0) as u32) })
    };
    let mut out = HashMap::new();
    let mut copies: HashMap<(u32, u32), u32> = HashMap::new();
    let mut i = 0;
    while i < stream.len() {
        let w = stream[i];
        i += 1;
        if w >> 24 != 0xff {
            continue;
        }
        match w & 0xf {
            0x3 => i += 6,
            0x8 => i += 1,
            0x4 => i += 2 + rd(i + 1) as usize,
            0x1 => {
                let model = (rd(i) & 0xff_ffff, rd(i + 1) & 0xff_ffff);
                let n = copies.entry(model).or_default();
                let copy = *n;
                *n += 1;
                let (mut p0, mut p1) = (z(i + 4), z(i + 7));
                // A corner at stream word `k`, about the middle of the picture.
                let seen = |k: usize| {
                    let [x, y, z] = [0, 1, 2].map(|c| f32::from_bits(rd(k + c) << 8));
                    z > 0.0 && (x / z).abs() < 150.0 && (y / z).abs() < 100.0
                };
                let mut key = (1e10, 1e10);
                i += 8;
                let start = i;
                loop {
                    let attr = rd(i);
                    if attr >> 24 == 0xff || attr & 3 == 0 {
                        break;
                    }
                    let quad = attr & 1 != 0;
                    let pa = z(i + 5);
                    let pb = if quad { z(i + 8) } else { pa };
                    let (link, mode) = ((attr >> 8) & 3, (attr >> 10) & 3);
                    let fold =
                        |f: fn(f32, f32) -> f32| (f(f(p0.0, p1.0), f(pa.0, pb.0)), f(f(p0.1, p1.1), f(pa.1, pb.1)));
                    key = match mode {
                        0 => key,
                        1 => fold(f32::min),
                        2 => fold(f32::max),
                        _ => (1e10, 1e10),
                    };
                    let drawn = link != 0 && (attr & (1 << 17) != 0 || rd(i + 1) & (1 << 23) == 0);
                    let id = Id { model, copy, offset: (i - start) as u32 };
                    let in_view = seen(i + 3) || quad && seen(i + 6);
                    out.insert(i as u32, Sent { id, at: i as u32, drawn, mode, key24: key.0, key32: key.1, in_view });
                    (p0, p1) = match link {
                        1 => (p0, pa),
                        3 => (pb, p1),
                        _ => (pa, pb),
                    };
                    i += if quad { 9 } else { 6 };
                }
            }
            _ => {}
        }
    }
    out
}

/// A frame drawn, with everything a toggle is traced through.
struct Drawn {
    frame: u64,
    rgb: Vec<u8>,
    polys: Vec<Poly>,
    placed: Vec<Placed>,
    owner: Vec<u32>,
    ids: HashMap<u32, Sent>,
    /// The drawn polygons (indices into `placed`) by identity.
    at: HashMap<Id, usize>,
    sent: HashMap<Id, bool>,
}

fn draw(f: &Frame, rom: &[u16], view: &View, o: (Option<Rule>, bool), gpu: Option<&mut gpu::Renderer>) -> Drawn {
    let src = f.sources(rom);
    let mut polys = raster::build(&f.stream, &src);
    let view = &video::frame_view(&f.tiles, &f.palette, &polys, view);
    video::HudLayout::new(&f.tiles, &f.palette, view).anchor(&mut polys, view);
    let ids = identify(&f.stream, &f.z_low);
    if let Some(rule) = o.0 {
        for p in &mut polys {
            if let Some(s) = ids.get(&p.at) {
                p.key = rule.key(s.key24, s.key32);
            }
        }
        if let Precision::Gap(n) = rule.precision {
            raster::group_keys(&mut polys, n, 0.0);
        }
        if let Precision::Near(n, d) = rule.precision {
            raster::group_keys(&mut polys, n, d as f32 * 1e-6);
        }
        if rule.old {
            // `place` sorts stably and draws the last of equal keys on top.
            polys.reverse();
        }
    }
    let placed = raster::place(&mut polys, view);
    let owner = raster::visible(&polys, &placed, &src, view).owner;
    let rgb = match gpu {
        Some(g) => {
            let layers = video::layers_2d(&f.tiles, &f.palette, view, !placed.is_empty());
            g.set_quality(gpu::Quality { depth: o.1, ..Default::default() });
            g.frame(&polys, &placed, &src, view, &layers)
        }
        None => raster::draw_view_depth(&mut polys.clone(), &src, view, o.1).0,
    };
    let at = placed.iter().enumerate().filter_map(|(k, p)| Some((ids.get(&polys[p.poly].at)?.id, k))).collect();
    let sent = ids.values().map(|s| (s.id, s.drawn)).collect();
    Drawn { frame: f.frame, rgb, polys, placed, owner, ids, at, sent }
}

impl Drawn {
    fn id(&self, pixel: usize) -> Option<Id> {
        let k = *self.owner.get(pixel)? as usize;
        Some(self.ids.get(&self.polys[self.placed.get(k)?.poly].at)?.id)
    }

    /// The full depth key of the polygon a pixel shows (0: none).
    fn depth(&self, pixel: usize) -> f32 {
        let k = self.owner.get(pixel).map_or(usize::MAX, |&k| k as usize);
        self.placed.get(k).and_then(|p| self.ids.get(&self.polys[p.poly].at)).map_or(0.0, |s| s.key32)
    }

    fn poly(&self, id: &Id) -> Option<&Poly> {
        Some(&self.polys[self.placed[*self.at.get(id)?].poly])
    }

    fn colour(&self, i: usize) -> [u8; 3] {
        [self.rgb[i * 3], self.rgb[i * 3 + 1], self.rgb[i * 3 + 2]]
    }
}

/// Median distance, in game pixels, the same polygons' first points moved.
fn motion(a: &Drawn, b: &Drawn) -> f32 {
    let mut d: Vec<f32> =
        b.at.iter()
            .filter_map(|(id, &k)| {
                let (p, q) = (a.poly(id)?.points.first()?, b.polys[b.placed[k].poly].points.first()?);
                Some((p.x - q.x).abs().max((p.y - q.y).abs()))
            })
            .collect();
    if d.is_empty() {
        return f32::MAX;
    }
    let mid = d.len() / 2;
    *d.select_nth_unstable_by(mid, f32::total_cmp).1
}

/// Whether polygon `k` of `d.placed` covers output pixel `i`, whatever its texel.
fn covers(d: &Drawn, k: usize, i: usize, view: &View) -> bool {
    let (x, y) = ((i % view.width) as f32, (i / view.width) as f32);
    let pl = &d.placed[k];
    if x + 0.5 < pl.clip.0 || x + 0.5 > pl.clip.2 || y + 0.5 < pl.clip.1 || y + 0.5 > pl.clip.3 {
        return false;
    }
    let (px, py, n) = (x + 0.5, y + 0.5, pl.points.len());
    let mut inside = false;
    for a in 0..n {
        let (p, q) = (&pl.points[a], &pl.points[(a + 1) % n]);
        if (p.y > py) != (q.y > py) && px < (q.x - p.x) * (py - p.y) / (q.y - p.y) + p.x {
            inside = !inside;
        }
    }
    inside
}

fn far(a: [u8; 3], b: [u8; 3]) -> u8 {
    (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}

/// Why the polygon `a` shown at pixel `i` in `before` isn't in `now`.
fn cause(before: &Drawn, now: &Drawn, i: usize, view: &View) -> (&'static str, Option<Id>, Option<Id>) {
    let (a, b) = (before.id(i), now.id(i));
    let why = match (a, b) {
        (a, b) if a == b => "same",
        (None, _) => "appeared",
        (Some(id), _) => match (now.sent.get(&id), now.at.get(&id)) {
            (None, _) => "not-sent",
            (Some(false), _) => "culled",
            (Some(true), None) => "clipped",
            (_, Some(&k)) if !covers(now, k, i, view) => "moved",
            (_, Some(&k)) if (k as u32) < now.owner[i] => {
                match b.and_then(|b| before.at.get(&b)) {
                    // Behind A before (else A showed through a hole in it).
                    Some(&k) if (k as u32) < before.owner[i] && covers(before, k, i, view) => "flip",
                    _ => "covered",
                }
            }
            _ => "cutout",
        },
    };
    (why, a, b)
}

/// One cause: polygon pair and reason, with what it did.
#[derive(Default)]
struct Tally {
    pixels: usize,
    frames: BTreeMap<u64, usize>,
    bbox: Option<[usize; 4]>,
    /// Sort keys of A and B where they toggled: before, and then.
    keys: Option<[Option<f32>; 4]>,
}

pub fn run(root: &Path, windows: (&[usize], &[usize]), out_dir: &Path, o: &Options) -> Result<(), String> {
    let rom =
        capture::load_texture_rom(root).map_err(|e| format!("{}: {e} (capture with --capture-seq)", root.display()))?;
    let view = o.view.unwrap_or_else(|| View::new(384, 4.0 / 3.0, Hud::Center)).with_hud_windows(windows.0, windows.1);
    let mut gpu = if o.gpu { Some(gpu::Renderer::new()?) } else { None };
    println!("colours       {}", gpu.as_ref().map_or("software".to_string(), |g| g.adapter().to_string()));
    println!("view          {}x{}", view.width, view.height);
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let n = view.width * view.height;
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    let mut frames = capture::frames(root).map_err(|e| e.to_string())?;
    let mut recent: VecDeque<(Drawn, bool)> = VecDeque::new();
    let mut tallies: BTreeMap<(&'static str, Option<Id>, Option<Id>), Tally> = BTreeMap::new();
    let mut heat = vec![0u32; n];
    let (mut seen, mut still_frames, mut toggles) = (0usize, 0usize, 0usize);
    let mut last_rgb = Vec::new();
    loop {
        // Read in order (the frames are deltas), draw a batch side by side.
        let mut batch = Vec::new();
        for f in frames.by_ref() {
            let (_, f) = f.map_err(|e| e.to_string())?;
            if f.frame > o.range.1 {
                break;
            }
            if f.frame >= o.range.0 {
                batch.push(f);
            }
            if batch.len() == jobs {
                break;
            }
        }
        if batch.is_empty() {
            break;
        }
        let drawn: Vec<Drawn> = match gpu.as_mut() {
            Some(g) => batch.iter().map(|f| draw(f, &rom, &view, (o.rule, o.depth), Some(g))).collect(),
            None => std::thread::scope(|s| {
                let (rom, view) = (&rom, &view);
                let t: Vec<_> =
                    batch.iter().map(|f| s.spawn(move || draw(f, rom, view, (o.rule, o.depth), None))).collect();
                t.into_iter().map(|t| t.join().expect("draw")).collect()
            }),
        };
        for d in drawn {
            seen += 1;
            let still = recent.back().is_some_and(|(p, _)| motion(p, &d) < STILL);
            still_frames += still as usize;
            // The excursion ends at `d`: it began after the newest earlier
            // frame of the same colour, and everything between was away.
            if !recent.is_empty() && (!o.still || still) {
                let newest = recent.len() - 1;
                #[allow(clippy::needless_range_loop)] // `i` is the pixel, in every frame
                for i in 0..n {
                    let c = d.colour(i);
                    let now = if o.still { None } else { d.id(i) };
                    let shows = |k: usize| recent[k].0.id(i) == now;
                    if o.still && far(recent[newest].0.colour(i), c) <= o.threshold || !o.still && shows(newest) {
                        continue;
                    }
                    if let Some([x0, y0, x1, y1]) = o.rect {
                        let (x, y) = (i % view.width, i / view.width);
                        if x < x0 || x >= x1 || y < y0 || y >= y1 {
                            continue;
                        }
                    }
                    let Some(k) =
                        (0..newest)
                            .rev()
                            .find(|&k| if o.still { far(recent[k].0.colour(i), c) <= SAME } else { shows(k) })
                    else {
                        continue;
                    };
                    if o.still && !(k + 1..=newest).all(|j| recent[j].1) {
                        continue;
                    }
                    // Away at once, not drifting off.
                    if o.still && far(recent[k + 1].0.colour(i), c) <= o.threshold {
                        continue;
                    }
                    let (a, b) = (&recent[k].0, &recent[k + 1].0);
                    let key = cause(a, b, i, &view);
                    if !o.still && key.0 != "flip" {
                        continue;
                    }
                    let t = tallies.entry(key).or_default();
                    t.pixels += 1;
                    *t.frames.entry(b.frame).or_default() += 1;
                    let (x, y) = (i % view.width, i / view.width);
                    let q = t.bbox.get_or_insert([x, y, x, y]);
                    *q = [q[0].min(x), q[1].min(y), q[2].max(x), q[3].max(y)];
                    let key_of = |d: &Drawn, id: &Option<Id>| id.as_ref().and_then(|id| d.poly(id)).map(|p| p.key);
                    t.keys.get_or_insert_with(|| {
                        [key_of(a, &key.1), key_of(a, &key.2), key_of(b, &key.1), key_of(b, &key.2)]
                    });
                    heat[i] += 1;
                    toggles += 1;
                }
            }
            if o.shots.contains(&d.frame) {
                let file = out_dir.join(format!("frame-{:05}.png", d.frame));
                std::fs::write(&file, png::encode_rgb(view.width, view.height, &d.rgb)).map_err(|e| e.to_string())?;
            }
            for p in o.probes.iter().filter(|p| p.frame == d.frame && p.x < view.width && p.y < view.height) {
                let i = p.y * view.width + p.x;
                println!("probe {},{}@{}: colour {:?}, shown {}", p.x, p.y, p.frame, d.colour(i), d.owner[i]);
                for (k, pl) in
                    d.placed.iter().enumerate().filter(|(k, _)| covers(&d, *k, i, &view) || d.owner[i] == *k as u32)
                {
                    let q = &d.polys[pl.poly];
                    let points: Vec<String> =
                        pl.points.iter().map(|v| format!("{:.1},{:.2} z {:.3}", v.x, v.y, 1.0 / v.iz)).collect();
                    let id = d.ids.get(&q.at).map(|s| (s.id, s.mode));
                    println!(
                        "  {k}: {id:x?} key {:.4} luma {} colour {:?} textured {} checker {}: {}",
                        q.key,
                        q.luma,
                        q.colour,
                        q.texture.is_some(),
                        q.checker,
                        points.join(" | ")
                    );
                }
            }
            last_rgb.clone_from(&d.rgb);
            recent.push_back((d, still));
            while recent.len() > o.hold + 1 {
                recent.pop_front();
            }
        }
    }
    println!("frames        {seen}, {still_frames} with the camera still");
    println!("toggles       {toggles} pixels away and back within {} frames", o.hold);
    let mut by_cause: BTreeMap<&str, usize> = BTreeMap::new();
    for ((why, ..), t) in &tallies {
        *by_cause.entry(why).or_default() += t.pixels;
    }
    for (why, px) in &by_cause {
        println!("  {why:<10}  {px}");
    }
    let mut rows: Vec<_> = tallies.iter().collect();
    rows.sort_by_key(|(_, t)| std::cmp::Reverse(t.pixels));
    let name = |id: &Option<Id>| {
        id.map_or("-".to_string(), |i| format!("{:06x}/{:06x}#{}+{}", i.model.0, i.model.1, i.copy, i.offset))
    };
    println!(
        "{:<9} {:>7} {:>6} {:<27} {:<27} {:<19} first frames; keys A,B before | then",
        "cause", "pixels", "frames", "A (was shown)", "B (shown instead)", "box"
    );
    for ((why, a, b), t) in rows.iter().take(o.top) {
        let q = t.bbox.unwrap_or_default();
        let first: Vec<String> = t.frames.keys().take(4).map(u64::to_string).collect();
        let k = t.keys.unwrap_or_default().map(|k| k.map_or("-".to_string(), |k| format!("{k:.4}")));
        println!(
            "{why:<9} {:>7} {:>6} {:<27} {:<27} {:<19} {}; {},{} | {},{}",
            t.pixels,
            t.frames.len(),
            name(a),
            name(b),
            format!("{},{}-{},{}", q[0], q[1], q[2], q[3]),
            first.join(","),
            k[0],
            k[1],
            k[2],
            k[3]
        );
    }
    // The last frame, dimmed, with the toggling pixels over it.
    if last_rgb.len() == n * 3 {
        for (i, &h) in heat.iter().enumerate() {
            let px = &mut last_rgb[i * 3..i * 3 + 3];
            if h == 0 {
                px.iter_mut().for_each(|c| *c /= 2);
            } else {
                px.copy_from_slice(&[255, 255 - h.min(25) as u8 * 10, 0]);
            }
        }
        let file = out_dir.join("toggles.png");
        std::fs::write(&file, png::encode_rgb(view.width, view.height, &last_rgb)).map_err(|e| e.to_string())?;
        println!("picture       {} (yellow: once, red: often)", file.display());
    }
    Ok(())
}

/// One model (an object block) as a frame draws it.
#[derive(Clone, Copy, Debug)]
struct Body {
    model: (u32, u32),
    /// Screen box of its drawn polygons, game pixels.
    bbox: [f32; 4],
    /// The nearest 1/z.
    iz: f32,
    /// Pixels it shows in the picture.
    shown: usize,
}

impl Body {
    fn centre(&self) -> (f32, f32) {
        ((self.bbox[0] + self.bbox[2]) / 2.0, (self.bbox[1] + self.bbox[3]) / 2.0)
    }

    fn size(&self) -> f32 {
        (self.bbox[2] - self.bbox[0]).max(self.bbox[3] - self.bbox[1])
    }

    /// Wholly inside its window, clear of the edges: it can't have come in
    /// from the side.
    fn inside(&self, clip: (f32, f32, f32, f32)) -> bool {
        let m = 4.0;
        self.bbox[0] > clip.0 + m && self.bbox[1] > clip.1 + m && self.bbox[2] < clip.2 - m && self.bbox[3] < clip.3 - m
    }

    /// In the same place at a like size and depth.
    fn near(&self, o: &Body) -> bool {
        let ((x, y), (u, v)) = (self.centre(), o.centre());
        let reach = 6.0 + 0.5 * self.size().min(o.size());
        (x - u).abs() < reach && (y - v).abs() < reach && (self.iz / o.iz).max(o.iz / self.iz) < 1.3
    }
}

/// The frame's models in the main window (the one with the most polygons).
fn bodies(d: &Drawn) -> (Vec<Body>, (f32, f32, f32, f32)) {
    let mut count: BTreeMap<usize, usize> = BTreeMap::new();
    for p in &d.polys {
        *count.entry(p.window).or_default() += 1;
    }
    let main = count.iter().max_by_key(|c| c.1).map_or(0, |c| *c.0);
    let clip = d.polys.iter().find(|p| p.window == main).map_or((0.0, 0.0, 0.0, 0.0), |p| p.clip);
    let mut shown: HashMap<u32, usize> = HashMap::new();
    for pl in d.owner.iter().filter_map(|&k| d.placed.get(k as usize)) {
        *shown.entry(d.polys[pl.poly].block).or_default() += 1;
    }
    let mut out: BTreeMap<u32, Body> = BTreeMap::new();
    for p in d.polys.iter().filter(|p| p.window == main) {
        let Some(id) = d.ids.get(&p.at).map(|s| s.id) else { continue };
        let b = out.entry(p.block).or_insert(Body {
            model: id.model,
            bbox: [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            iz: 0.0,
            shown: shown.get(&p.block).copied().unwrap_or(0),
        });
        for v in &p.points {
            b.bbox = [b.bbox[0].min(v.x), b.bbox[1].min(v.y), b.bbox[2].max(v.x), b.bbox[3].max(v.y)];
            b.iz = b.iz.max(v.iz);
        }
    }
    (out.into_values().collect(), clip)
}

/// The bodies of `b` that no body of the same model in `a` accounts for: the
/// nearest pairs are matched first.
fn unmatched<'a>(a: &[Body], b: &'a [Body]) -> Vec<&'a Body> {
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for (i, p) in a.iter().enumerate() {
        for (j, q) in b.iter().enumerate().filter(|(_, q)| q.model == p.model) {
            let ((x, y), (u, v)) = (p.centre(), q.centre());
            pairs.push(((x - u).abs() + (y - v).abs(), i, j));
        }
    }
    pairs.sort_by(|p, q| p.0.total_cmp(&q.0));
    let (mut used_a, mut used_b) = (vec![false; a.len()], vec![false; b.len()]);
    for (_, i, j) in pairs {
        if !used_a[i] && !used_b[j] {
            (used_a[i], used_b[j]) = (true, true);
        }
    }
    b.iter().zip(used_b).filter(|(_, u)| !u).map(|(b, _)| b).collect()
}

/// `--pops`: models that come and go inside the picture.
pub fn pops(root: &Path, windows: (&[usize], &[usize]), o: &Options) -> Result<(), String> {
    let rom = capture::load_texture_rom(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let view = View::new(384, 4.0 / 3.0, Hud::Center).with_hud_windows(windows.0, windows.1);
    let mut all = Vec::new();
    for f in capture::frames(root).map_err(|e| e.to_string())? {
        let (_, f) = f.map_err(|e| e.to_string())?;
        if f.frame >= o.range.0 && f.frame <= o.range.1 {
            all.push(f);
        }
    }
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    // Frame number, its models, the main window's clip rectangle.
    #[allow(clippy::type_complexity)]
    let mut frames: Vec<(u64, Vec<Body>, (f32, f32, f32, f32))> = Vec::new();
    // Polygons the stream has to show that never reach the draw list.
    let (mut sent, mut lost, mut lost_seen) = (0usize, 0usize, Vec::new());
    for batch in all.chunks(jobs) {
        let drawn: Vec<Drawn> = std::thread::scope(|s| {
            let (rom, view) = (&rom, &view);
            let t: Vec<_> = batch.iter().map(|f| s.spawn(move || draw(f, rom, view, (o.rule, false), None))).collect();
            t.into_iter().map(|t| t.join().expect("draw")).collect()
        });
        for d in drawn {
            for p in d.ids.values().filter(|p| p.drawn) {
                sent += 1;
                if !d.at.contains_key(&p.id) {
                    lost += 1;
                    if p.in_view {
                        lost_seen.push((d.frame, p.id));
                    }
                }
            }
            let (b, clip) = bodies(&d);
            frames.push((d.frame, b, clip));
        }
    }
    println!(
        "polygons      {sent} sent to be drawn, {lost} not drawn, of those {} with a corner in the picture",
        lost_seen.len()
    );
    let min = 12; // pixels a model must show to matter
    let (mut entered, mut swaps, mut popped, mut left, mut dropouts) = (0, 0, Vec::new(), Vec::new(), Vec::new());
    for w in 1..frames.len() {
        let ((_, a, _), (n, b, clip)) = (&frames[w - 1], &frames[w]);
        let (gone, new) = (unmatched(b, a), unmatched(a, b));
        // A cut: most of the picture changed.
        if new.len() * 2 > b.len() {
            continue;
        }
        for q in new.iter().filter(|q| q.shown >= min) {
            // Was it there a few frames ago, and nothing in its place since?
            let earlier = (w.saturating_sub(o.hold + 1)..w - 1)
                .rev()
                .find(|&k| frames[k].1.iter().any(|p| p.model == q.model && p.near(q)));
            if !q.inside(*clip) {
                entered += 1;
            } else if gone.iter().any(|p| p.near(q)) {
                swaps += 1;
            } else if let Some(k) = earlier {
                dropouts.push((*n, frames[k].0, **q));
            } else {
                popped.push((*n, **q));
            }
        }
        for q in gone.iter().filter(|q| q.shown >= min && q.inside(*clip)) {
            if !new.iter().any(|p| p.near(q)) {
                left.push((*n, **q));
            }
        }
    }
    println!(
        "models        {} frames: {entered} came in at an edge, {swaps} swapped in place, {} popped in inside, {} vanished inside, {} back after a gap",
        frames.len(),
        popped.len(),
        left.len(),
        dropouts.len()
    );
    let show = |what: &str, list: &mut Vec<(u64, Body)>| {
        list.sort_by_key(|(_, b)| std::cmp::Reverse(b.shown));
        for (n, b) in list.iter().take(o.top) {
            let q = b.bbox;
            println!(
                "  {what:<9} frame {n}: {:06x}/{:06x}, {} px shown, box {:.0},{:.0}-{:.0},{:.0}, z {:.1}",
                b.model.0,
                b.model.1,
                b.shown,
                q[0],
                q[1],
                q[2],
                q[3],
                1.0 / b.iz
            );
        }
    };
    show("popped in", &mut popped);
    show("vanished", &mut left);
    for (n, from, b) in dropouts.iter().take(o.top) {
        println!("  gap       {from} to {n}: {:06x}/{:06x}, {} px shown", b.model.0, b.model.1, b.shown);
    }
    for (n, id) in lost_seen.iter().take(o.top) {
        println!("  not drawn frame {n}: {:06x}/{:06x}#{}+{}", id.model.0, id.model.1, id.copy, id.offset);
    }
    Ok(())
}

/// One pair of polygons that two rules put in another order.
#[derive(Default)]
struct Swap {
    pixels: usize,
    frames: usize,
    first: u64,
    last: u64,
    /// The frame with the most pixels changed: their number, the frame, their
    /// box, and that box and its surroundings by either rule.
    most: (usize, u64, [usize; 4], Vec<u8>, (usize, usize)),
    /// The two polygons' full depth keys there.
    keys: [f32; 2],
}

/// `--against`: what shows by one rule and not by the other, over all frames.
pub fn against(
    root: &Path,
    windows: (&[usize], &[usize]),
    out_dir: &Path,
    other: Rule,
    o: &Options,
) -> Result<(), String> {
    let rom = capture::load_texture_rom(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let view = o.view.unwrap_or_else(|| View::new(384, 4.0 / 3.0, Hud::Center)).with_hud_windows(windows.0, windows.1);
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    type Pair = (Option<Id>, Option<Id>);
    let mut swaps: BTreeMap<Pair, Swap> = BTreeMap::new();
    let (mut frames, mut changed, mut pixels) = (0, 0, 0);
    let mut all = capture::frames(root).map_err(|e| e.to_string())?;
    loop {
        let mut batch = Vec::new();
        for f in all.by_ref() {
            let (_, f) = f.map_err(|e| e.to_string())?;
            if f.frame >= o.range.0 && f.frame <= o.range.1 {
                batch.push(f);
            }
            if batch.len() == jobs {
                break;
            }
        }
        if batch.is_empty() {
            break;
        }
        let drawn: Vec<(Drawn, Drawn)> = std::thread::scope(|s| {
            let (rom, view) = (&rom, &view);
            let both = |f| (draw(f, rom, view, (Some(other), false), None), draw(f, rom, view, (o.rule, false), None));
            let t: Vec<_> = batch.iter().map(|f| s.spawn(move || both(f))).collect();
            t.into_iter().map(|t| t.join().expect("draw")).collect()
        });
        for (a, b) in drawn {
            frames += 1;
            let mut here: BTreeMap<Pair, (usize, [usize; 4], [f32; 2])> = BTreeMap::new();
            for i in (0..view.width * view.height).filter(|&i| far(a.colour(i), b.colour(i)) > SAME) {
                let (x, y) = (i % view.width, i / view.width);
                let (n, q, _) =
                    here.entry((a.id(i), b.id(i))).or_insert_with(|| (0, [x, y, x, y], [a.depth(i), b.depth(i)]));
                *n += 1;
                *q = [q[0].min(x), q[1].min(y), q[2].max(x), q[3].max(y)];
            }
            changed += !here.is_empty() as usize;
            // The copy's number isn't kept: it changes as models come and go.
            let plain = |id: Option<Id>| id.map(|id| Id { copy: 0, ..id });
            for ((p, q), (n, bbox, keys)) in here {
                pixels += n;
                let s = swaps.entry((plain(p), plain(q))).or_default();
                if s.frames == 0 {
                    s.first = a.frame;
                }
                s.pixels += n;
                s.frames += (s.last != a.frame) as usize;
                s.last = a.frame;
                if n > s.most.0 {
                    let (w, h) = (96.min(view.width), 72.min(view.height));
                    let at = |lo: usize, hi: usize, size: usize, max: usize| {
                        ((lo + hi) / 2).saturating_sub(size / 2).min(max - size)
                    };
                    let (x0, y0) = (at(bbox[0], bbox[2], w, view.width), at(bbox[1], bbox[3], h, view.height));
                    let mut crop = Vec::with_capacity((2 * w + 2) * h * 3);
                    for y in y0..y0 + h {
                        let row = |d: &Drawn| d.rgb[(y * view.width + x0) * 3..(y * view.width + x0 + w) * 3].to_vec();
                        crop.extend(row(&a));
                        crop.extend([255, 0, 255, 255, 0, 255]);
                        crop.extend(row(&b));
                    }
                    s.most = (n, a.frame, bbox, crop, (2 * w + 2, h));
                    s.keys = keys;
                }
            }
        }
    }
    let mut rows: Vec<_> = swaps.iter().collect();
    rows.sort_by_key(|(_, s)| std::cmp::Reverse(s.pixels));
    println!("against       {frames} frames, {changed} changed, {pixels} pixels, {} polygon pairs", rows.len());
    let name = |id: &Option<Id>| id.map_or("-".into(), |i| format!("{:06x}/{:06x}+{}", i.model.0, i.model.1, i.offset));
    for (k, ((a, b), s)) in rows.iter().enumerate().take(o.top) {
        let (n, f, q, crop, (w, h)) = &s.most;
        println!(
            "{k:>3} {:<22} -> {:<22} {:>7} px in {:>3} frames {}-{}; most {n} at {f}, box {},{}-{},{}, z {:.5} and {:.5}",
            name(a),
            name(b),
            s.pixels,
            s.frames,
            s.first,
            s.last,
            q[0],
            q[1],
            q[2],
            q[3],
            s.keys[0],
            s.keys[1]
        );
        let file = out_dir.join(format!("swap-{k:02}.png"));
        std::fs::write(&file, png::encode_rgb(*w, *h, crop)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Pairs of a frame drawn against their own depths: the second is farther
/// by both limits and still shows over the first, in so many pixels.
fn misdrawn(d: &Drawn, f: &Frame, rom: &[u16], view: &View) -> Vec<(Sent, Sent, usize)> {
    let src = f.sources(rom);
    let sent: Vec<Option<Sent>> = d.placed.iter().map(|p| d.ids.get(&d.polys[p.poly].at).copied()).collect();
    let poly = |k: usize| &d.polys[d.placed[k].poly];
    let mut out = Vec::new();
    for b in 0..sent.len() {
        let Some(far) = sent[b] else { continue };
        for a in (0..b).rev() {
            if poly(a).window != poly(b).window {
                break;
            }
            let Some(nigh) = sent[a] else { continue };
            if far.key32 - nigh.key32 < raster::KEY_NEAR
                || far.key32.to_bits().abs_diff(nigh.key32.to_bits()) < raster::KEY_GAP
                || !raster::overlap(&poly(a).points, &poly(b).points)
            {
                continue;
            }
            let pair = [d.placed[b].clone(), d.placed[a].clone()];
            let shown = raster::visible(&d.polys, &pair, &src, view).owner;
            let n = shown.iter().zip(&d.owner).filter(|&(&s, &o)| s == 1 && o == b as u32).count();
            if n > 0 {
                out.push((nigh, far, n));
            }
        }
    }
    out
}

/// `--misdrawn`: [`misdrawn`] over all frames, by the rule.
pub fn misdrawn_all(root: &Path, windows: (&[usize], &[usize]), game: &str, o: &Options) -> Result<(), String> {
    let rom = capture::load_texture_rom(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let view = o.view.unwrap_or_else(|| View::new(384, 4.0 / 3.0, Hud::Center)).with_hud_windows(windows.0, windows.1);
    let (mut frames, mut hit, mut pixels) = (0, 0, 0);
    type Key = ((u32, u32), u32, (u32, u32), u32);
    let mut rows: BTreeMap<Key, (usize, usize, usize, u64, f32, f32)> = BTreeMap::new();
    let mut all = capture::frames(root).map_err(|e| e.to_string())?;
    loop {
        let batch: Vec<Frame> = all.by_ref().filter_map(|f| f.ok().map(|f| f.1)).take(6).collect();
        if batch.is_empty() {
            break;
        }
        let done: Vec<_> = std::thread::scope(|s| {
            let (rom, view) = (&rom, &view);
            let t: Vec<_> = batch
                .iter()
                .map(|f| s.spawn(move || misdrawn(&draw(f, rom, view, (o.rule, false), None), f, rom, view)))
                .collect();
            t.into_iter().map(|t| t.join().expect("draw")).collect()
        });
        for (f, m) in batch.iter().zip(done) {
            frames += 1;
            hit += !m.is_empty() as usize;
            for (a, b, n) in m {
                pixels += n;
                let r = rows.entry((a.id.model, a.id.offset, b.id.model, b.id.offset)).or_default();
                r.0 += 1;
                r.1 += n;
                if n > r.2 {
                    (r.2, r.3, r.4, r.5) = (n, f.frame, a.key32, b.key32);
                }
            }
        }
    }
    println!(
        "{game:<9} misdrawn {frames} frames: {hit} with a nearer polygon covered, {pixels} pixels, {} pairs",
        rows.len()
    );
    let mut rows: Vec<_> = rows.into_iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1 .1));
    for ((a, ao, b, bo), (n, px, most, at, za, zb)) in rows.into_iter().take(o.top) {
        println!(
            "    {:06x}/{:06x}+{ao} (z {za:.5}) under {:06x}/{:06x}+{bo} (z {zb:.5}): {px} px in {n} frames, most {most} at {at}",
            a.0, a.1, b.0, b.1
        );
    }
    Ok(())
}

/// `--chains`: what grouping close keys joins that its keys would tell apart
/// ([`raster::group_keys`]): the longest groups, and the pairs a group draws
/// the other way round than the stream's keys do.
pub fn chains(root: &Path, game: &str, o: &Options) -> Result<(), String> {
    let rom = capture::load_texture_rom(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let (mut frames, mut polygons, mut joined, mut long, mut turned) = (0, 0, 0, 0, 0);
    // (steps or polygons, frame, key).
    let mut deepest = 0.0f32;
    let (mut widest, mut fullest, mut worst) = ((0, 0, 0.0f32), (0, 0, 0.0f32), (0, 0, 0.0f32));
    for f in capture::frames(root).map_err(|e| e.to_string())? {
        let (_, f) = f.map_err(|e| e.to_string())?;
        if f.frame < o.range.0 || f.frame > o.range.1 {
            continue;
        }
        if f.z_low.is_empty() {
            if identify(&f.stream, &[]).is_empty() {
                continue; // no polygons
            }
            return Err(format!("{game}: the capture has no low bits of z (a 2A game's has)"));
        }
        frames += 1;
        let ids = identify(&f.stream, &f.z_low);
        let mut polys = raster::build(&f.stream, &f.sources(&rom));
        polygons += polys.len();
        polys.sort_by(|a, b| a.window.cmp(&b.window).then(b.key.total_cmp(&a.key)));
        for group in polys.chunk_by(|a, b| a.window == b.window && a.key.to_bits() == b.key.to_bits()) {
            let sent: Vec<&Sent> = group.iter().filter_map(|p| ids.get(&p.at)).collect();
            let bits = || sent.iter().map(|s| s.key32.to_bits());
            let (Some(lo), Some(hi)) = (bits().min(), bits().max()) else { continue };
            if lo == hi {
                continue;
            }
            joined += 1;
            let key = f32::from_bits(hi);
            let deep = (key - f32::from_bits(lo)).abs();
            // Ends that aren't close themselves: a chain.
            if hi - lo >= raster::KEY_GAP && deep >= raster::KEY_NEAR {
                long += 1;
                widest = if hi - lo > widest.0 { (hi - lo, f.frame, key) } else { widest };
                deepest = deepest.max(deep / key.abs());
            }
            fullest = if sent.len() > fullest.0 { (sent.len(), f.frame, key) } else { fullest };
            for (k, a) in sent.iter().enumerate() {
                for b in &sent[k + 1..] {
                    let (first, last) = if a.at < b.at { (a, b) } else { (b, a) };
                    if last.key24 > first.key24 {
                        turned += 1;
                        let apart = last.key32.to_bits().abs_diff(first.key32.to_bits());
                        worst = if apart > worst.0 { (apart, f.frame, key) } else { worst };
                    }
                }
            }
        }
    }
    println!(
        "{game:<9} chains   {frames} frames, {polygons} polygons: {joined} groups of different keys, {long} of them chains \
         (ends {} steps and {} or more apart); longest {} steps (frame {}, z {:.4}), {:.5}% of z at most; most polygons {} (frame {}, z {:.4}); \
         {turned} pairs drawn against the stream's keys, at most {} steps apart (frame {}, z {:.4})",
        raster::KEY_GAP,
        raster::KEY_NEAR,
        widest.0, widest.1, widest.2, deepest * 100.0, fullest.0, fullest.1, fullest.2, worst.0, worst.1, worst.2
    );
    Ok(())
}

/// A decal found on its surface, over the frames it was seen in.
#[derive(Default)]
struct Decal {
    frames: usize,
    /// The decal comes after its surface in the model's list.
    later: bool,
    mode: (u32, u32),
    /// Frames each of [`RULES`] draws it under its surface.
    hidden: [usize; RULES.len()],
    /// Frames the keys are equal at f24, f32 and m12.
    ties: [usize; 3],
    /// Frames tied at f24 but not at f32, and those where f32 shows the decal.
    split: [usize; 2],
    example: u64,
}

impl Decal {
    /// The later of the two takes the z of the polygon before it.
    fn linked(&self) -> bool {
        (if self.later { self.mode.0 } else { self.mode.1 }) == 0
    }
}

/// Twice the signed area of a polygon on the screen.
fn area(p: &[raster::SVtx]) -> f32 {
    (0..p.len()).map(|a| (&p[a], &p[(a + 1) % p.len()])).map(|(p, q)| p.x * q.y - q.x * p.y).sum()
}

/// Whether `a` lies inside `b` on the screen (to half a pixel), smaller, and
/// in its plane (to 0.1% of 1/z).
fn lies_on(a: &[raster::SVtx], b: &[raster::SVtx]) -> bool {
    let (aa, ab) = (area(a), area(b));
    if aa.abs() < 8.0 || aa.abs() > 0.9 * ab.abs() {
        return false;
    }
    let s = ab.signum();
    let inside = a.iter().all(|v| {
        (0..b.len()).all(|k| {
            let (p, q) = (&b[k], &b[(k + 1) % b.len()]);
            let (dx, dy) = (q.x - p.x, q.y - p.y);
            let len = dx.hypot(dy);
            len < 1e-3 || s * (dx * (v.y - p.y) - dy * (v.x - p.x)) / len >= -0.5
        })
    });
    // 1/z is linear on the screen: the surface's, through its first corner
    // and the two that span the most.
    inside && {
        let (p, q, r) = (&b[0], &b[1], &b[2]);
        let det = (q.x - p.x) * (r.y - p.y) - (r.x - p.x) * (q.y - p.y);
        det.abs() > 1.0
            && a.iter().chain(b).all(|v| {
                let u = ((v.x - p.x) * (r.y - p.y) - (r.x - p.x) * (v.y - p.y)) / det;
                let t = ((q.x - p.x) * (v.y - p.y) - (v.x - p.x) * (q.y - p.y)) / det;
                let iz = p.iz + u * (q.iz - p.iz) + t * (r.iz - p.iz);
                (iz / v.iz - 1.0).abs() < 1e-3
            })
    }
}

/// `--decals`: the decals in the captured frames and which rules hide them.
pub fn decals(root: &Path, game: &str, o: &Options) -> Result<(), String> {
    let rom = capture::load_texture_rom(root).map_err(|e| format!("{}: {e}", root.display()))?;
    type Key = ((u32, u32), u32, u32);
    let mut found: BTreeMap<Key, Decal> = BTreeMap::new();
    let (mut frames, mut low_bits) = (0, false);
    // Through a surface with holes either order can be meant.
    let opaque = |p: &Poly| !p.checker && p.texture.is_none_or(|t| !t.translucent);
    for f in capture::frames(root).map_err(|e| e.to_string())? {
        let (_, f) = f.map_err(|e| e.to_string())?;
        if f.frame < o.range.0 || f.frame > o.range.1 {
            continue;
        }
        frames += 1;
        let polys = raster::build(&f.stream, &f.sources(&rom));
        let ids = identify(&f.stream, &f.z_low);
        low_bits |= ids.values().any(|s| s.key24 != s.key32);
        for block in polys.chunk_by(|a, b| a.block == b.block) {
            for a in block {
                for b in block.iter().filter(|b| b.at != a.at && opaque(b)) {
                    if !lies_on(&a.points, &b.points) {
                        continue;
                    }
                    let (Some(sa), Some(sb)) = (ids.get(&a.at), ids.get(&b.at)) else { continue };
                    let d = found.entry((sa.id.model, sa.id.offset, sb.id.offset)).or_default();
                    if d.frames == 0 {
                        (d.later, d.mode, d.example) = (sa.at > sb.at, (sa.mode, sb.mode), f.frame);
                    }
                    d.frames += 1;
                    for (n, (_, r)) in d.hidden.iter_mut().zip(RULES) {
                        *n += !r.over(sa, sb) as usize;
                    }
                    if sa.key24 == sb.key24 && sa.key32 != sb.key32 {
                        d.split[0] += 1;
                        d.split[1] += (sa.key32 < sb.key32) as usize;
                    }
                    for (n, r) in d.ties.iter_mut().zip([0, 2, 4]) {
                        let r = RULES[r].1;
                        *n += (r.key(sa.key24, sa.key32) == r.key(sb.key24, sb.key32)) as usize;
                    }
                }
            }
        }
    }
    println!(
        "decals        {game}: {} pairs in {frames} frames; full-precision keys {}",
        found.len(),
        if low_bits { "present" } else { "absent (f32 is f24)" }
    );
    // Pairs whose keys tie: only these tell the rules apart. By the decal's
    // place in the list, and whether the later of the pair has a key of its own.
    println!("{game:<9} ties at full precision (the tie order decides), by the decal's place in the list");
    for linked in [true, false] {
        for later in [true, false] {
            let set = || found.values().filter(|d| d.linked() == linked && d.later == later);
            let exact = set().filter(|d| d.ties[1] > 0).count();
            println!(
                "{game:<9}   exact {} {:<6} {exact:>6} pairs",
                if linked { "previous-z" } else { "own-key   " },
                if later { "after" } else { "before" }
            );
        }
    }
    for later in [true, false] {
        let set: Vec<_> = found.values().filter(|d| d.later == later && d.split[0] > 0).collect();
        let right = set.iter().filter(|d| d.split[1] == d.split[0]).count();
        let wrong = set.iter().filter(|d| d.split[1] == 0).count();
        println!(
            "{game:<9}   f24-only {:<6} {:>6} pairs: f32 shows the decal always {right}, never {wrong}, sometimes {}; unstable at f24 {}, at f32 {}",
            if later { "after" } else { "before" },
            set.len(),
            set.len() - right - wrong,
            set.iter().filter(|d| d.hidden[0] > 0 && d.hidden[0] < d.frames).count(),
            set.iter().filter(|d| d.hidden[2] > 0 && d.hidden[2] < d.frames).count(),
        );
    }
    let mut worst: Vec<_> = found.iter().filter(|(_, d)| d.ties[0] > 0 && d.mode.0 != 0).collect();
    worst.sort_by_key(|(_, d)| std::cmp::Reverse(d.ties[0]));
    for ((model, a, b), d) in worst.iter().take(o.top) {
        println!(
            "{game:<9} tie  {:06x}/{:06x}+{a} on +{b}: seen {}, modes {}/{}, {}, ties {:?}, hidden {:?}, first at {}",
            model.0,
            model.1,
            d.frames,
            d.mode.0,
            d.mode.1,
            if d.later { "after" } else { "before" },
            d.ties,
            d.hidden,
            d.example
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polygons_are_identified_by_model_copy_and_offset() {
        // Two copies of one model of a drawn triangle and a back-facing quad.
        let object = |s: &mut Vec<u32>| {
            s.extend([0xff00_0001, 0x10, 0x20, 0, 0, 0, 0, 0, 0]);
            s.extend([0x102, 0, 0, 0, 0, 0]);
            s.extend([0x101, 1 << 23, 0, 0, 0, 0, 0, 0, 0]);
            s.push(0);
        };
        let mut s = vec![0xff00_0003, 0, 0, 0, 0, 0, 0];
        object(&mut s);
        object(&mut s);
        s.push(0xff00_000f);
        let mut ids: Vec<_> = identify(&s, &[]).into_values().map(|s| (s.id, s.drawn)).collect();
        ids.sort_by_key(|s| s.0);
        let id = |copy, offset| Id { model: (0x10, 0x20), copy, offset };
        assert_eq!(ids, [(id(0, 0), true), (id(0, 6), false), (id(1, 0), true), (id(1, 6), false)]);
    }
}
