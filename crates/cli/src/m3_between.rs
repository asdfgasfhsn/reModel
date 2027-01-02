//! `m3-boot --between T`: smooth motion's in-betweens on Model 3
//! (`model3::smooth`), made of every picture the game asks for as the
//! player's lister makes them: how stable the scene's keys are from one
//! picture to the next (the models' addresses and the nodes'), what the
//! matching found, what recording and an in-between cost, and a check
//! that each in-between differs from both of its frames and lies between
//! them. With `--between-shots DIR` and a GPU, some of them drawn as
//! pictures: frame N-1's pose, the in-between and frame N
//! (docs/hw/model3.md, "Smooth motion").

use model3::draw::{Kept, List};
use model3::smooth::{Between, Recorder};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// The check's least shares of the polygons that moved a point or more:
/// at the in-between, apart from both ends by a twentieth of the way, and
/// near the way between them (within a tenth of its length and half a
/// point). `vf3a`, `srally2` and `daytona2` played through had 98.4% and
/// 99.6% at their least (docs/hw/model3.md, "Smooth motion").
pub const APART: f64 = 0.97;
pub const BETWEEN: f64 = 0.99;

/// A picture's models by (view, model): the nodes each was reached from,
/// in the walk's order.
type Nodes = HashMap<(u32, u32), Vec<u32>>;

/// A list drawn on the GPU: its width, its height and its pixels (four
/// bytes each).
type Drawn = (u32, u32, Vec<u8>);

/// The tallies of a run.
pub struct Probe {
    pub t: f32,
    pub shots: Option<PathBuf>,
    kept: Kept,
    recorder: Recorder,
    /// The last picture's frame and its models by (view, model) and by
    /// (view, node, model): each key's nodes, in the walk's order.
    last: Option<(u64, Nodes)>,
    pictures: u64,
    models: u64,
    /// Of the models (each time one is reached), those whose (view,
    /// model) the picture before had, and whose (view, node, model) it
    /// had; and those that were reached from the same node as the same
    /// one of their model's in the picture before (the k-th of its
    /// (view, model) both times).
    model_kept: u64,
    node_kept: u64,
    same_node: u64,
    matched: u64,
    snapped: u64,
    cuts: u64,
    stills: u64,
    gaps: BTreeMap<u64, u64>,
    /// Frames from one picture to the next, whatever the matching took,
    /// and the most models a picture had.
    apart_frames: BTreeMap<u64, u64>,
    most_models: usize,
    record_ms: Vec<f64>,
    between_ms: Vec<f64>,
    /// With a GPU: each in-between's draw, the call's own time and to the
    /// GPU's end (ms).
    draw_ms: [Vec<f64>; 2],
    /// The check: polygons in all three lists that moved; of them, those
    /// at the in-between that are away from both ends and between them.
    moved: u64,
    apart: u64,
    inside: u64,
    shots_made: u64,
    /// The last picture's polygons that moved, and the picture the last
    /// shot was of.
    last_moved: u64,
    shot_at: Option<u64>,
}

impl Probe {
    pub fn new(t: f32, shots: Option<PathBuf>) -> Probe {
        Probe {
            t,
            shots,
            kept: Kept::default(),
            recorder: Recorder::default(),
            last: None,
            pictures: 0,
            models: 0,
            model_kept: 0,
            node_kept: 0,
            same_node: 0,
            matched: 0,
            snapped: 0,
            cuts: 0,
            stills: 0,
            gaps: BTreeMap::new(),
            apart_frames: BTreeMap::new(),
            most_models: 0,
            record_ms: Vec::new(),
            between_ms: Vec::new(),
            draw_ms: Default::default(),
            moved: 0,
            apart: 0,
            inside: 0,
            shots_made: 0,
            last_moved: 0,
            shot_at: None,
        }
    }

    /// A picture the game asked for at `frame`: its in-between at `t`,
    /// and the list of frame N alone where it has none. Returns the
    /// in-between and the lists of its ends (frame N-1's pose and frame
    /// N's), for the pictures.
    pub fn take(
        &mut self,
        d: &model3::pci13::Device,
        rom: Option<&[u32]>,
        layout: model3::scene::Layout,
        frame: u64,
    ) -> Option<(Arc<Between>, [List; 3])> {
        let (list, taken) = model3::draw::list_taken(&mut self.kept, d, rom, layout, None, 0);
        let started = Instant::now();
        let between = self.recorder.next(Arc::new(taken), frame, 0);
        self.record_ms.push(started.elapsed().as_secs_f64() * 1000.0);
        self.pictures += 1;
        // The keys' stability.
        let mut keys: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for m in between.taken().models() {
            let r = &m.reached;
            keys.entry((r.view, r.model)).or_default().push(r.node);
        }
        self.models += between.taken().models().len() as u64;
        self.most_models = self.most_models.max(between.taken().models().len());
        if let Some((last_frame, last)) = &self.last {
            *self.apart_frames.entry((frame - last_frame).min(99)).or_default() += 1;
            let last_nodes: HashSet<(u32, u32, u32)> =
                last.iter().flat_map(|(k, ns)| ns.iter().map(move |n| (k.0, *n, k.1))).collect();
            for (k, nodes) in &keys {
                let before = last.get(k);
                for (i, n) in nodes.iter().enumerate() {
                    self.model_kept += u64::from(before.is_some());
                    self.node_kept += u64::from(last_nodes.contains(&(k.0, *n, k.1)));
                    self.same_node += u64::from(before.and_then(|b| b.get(i)) == Some(n));
                }
            }
        }
        self.last = Some((frame, keys));
        *self.gaps.entry(between.gap).or_default() += 1;
        let plan = between.plan();
        (self.matched, self.snapped) = (self.matched + plan.matched as u64, self.snapped + plan.snapped as u64);
        self.cuts += u64::from(plan.cut);
        if between.still() {
            self.stills += 1;
            return None;
        }
        let started = Instant::now();
        let mid = between.list(self.t)?;
        self.between_ms.push(started.elapsed().as_secs_f64() * 1000.0);
        let start = between.list(0.0)?;
        let moved = self.moved;
        self.check(&start, &mid, &list);
        self.last_moved = self.moved - moved;
        Some((between, [start, mid, list]))
    }

    /// Each polygon's middle on the screen in the three lists, by its
    /// view, model, number and which of its kind it is.
    fn check(&mut self, start: &List, mid: &List, end: &List) {
        let middles = |l: &List| {
            let mut out: HashMap<(u32, u32, usize, u32), [f32; 2]> = HashMap::new();
            let mut seen: HashMap<(u32, u32, usize), u32> = HashMap::new();
            for i in &l.items {
                let k = (i.view, i.model, i.polygon);
                let n = seen.entry(k).or_default();
                let spots = l.spots(i);
                if spots.len() >= 3 {
                    let c = spots.iter().fold([0.0, 0.0], |a, s| [a[0] + s[0], a[1] + s[1]]);
                    out.insert((k.0, k.1, k.2, *n), c.map(|x| x / spots.len() as f32));
                }
                *n += 1;
            }
            out
        };
        let (a, m, b) = (middles(start), middles(mid), middles(end));
        let dist = |p: [f32; 2], q: [f32; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
        for (k, pa) in &a {
            let (Some(pm), Some(pb)) = (m.get(k), b.get(k)) else { continue };
            let whole = dist(*pa, *pb);
            if whole < 1.0 {
                continue;
            }
            self.moved += 1;
            let (da, db) = (dist(*pa, *pm), dist(*pm, *pb));
            self.apart += u64::from(da > 0.05 * whole && db > 0.05 * whole);
            // Near the way from one to the other: a turn or the view's
            // perspective bends it a little.
            self.inside += u64::from(da + db <= 1.1 * whole + 0.5);
        }
    }

    /// The tallies, and the check: an error where fewer than
    /// [`APART`] of the polygons that moved were apart from both ends at
    /// the in-between, or fewer than [`BETWEEN`] between them.
    pub fn report(&mut self) -> Result<(), String> {
        let share = |n: u64, of: u64| 100.0 * n as f64 / of.max(1) as f64;
        println!(
            "  in-betweens   {} pictures, {} models reached in all; of them, the picture before had {:.1}% by view \
             and model, {:.1}% by view, node and model, and {:.1}% were reached from the same node as the same one \
             of their model",
            self.pictures,
            self.models,
            share(self.model_kept, self.models),
            share(self.node_kept, self.models),
            share(self.same_node, self.models)
        );
        let gaps: Vec<String> = self.gaps.iter().map(|(g, n)| format!("{g}: {n}")).collect();
        let apart: Vec<String> = self.apart_frames.iter().map(|(g, n)| format!("{g}: {n}")).collect();
        println!(
            "    pictures    at most {} models in one; frames from one picture to the next (99: 99 or more): {}",
            self.most_models,
            apart.join(", ")
        );
        println!(
            "    matched     {} placings ({:.1}% of those reached), {} of them snapped; {} cuts, {} pictures with nothing \
             to blend; frames from the picture before: {}",
            self.matched,
            share(self.matched, self.models),
            self.snapped,
            self.cuts,
            self.stills,
            gaps.join(", ")
        );
        println!(
            "    cost        recording {}; an in-between's list at t={} {}",
            crate::m3::spread(&mut self.record_ms),
            self.t,
            crate::m3::spread(&mut self.between_ms)
        );
        if !self.draw_ms[0].is_empty() {
            let [own, end] = &mut self.draw_ms;
            println!(
                "    drawn       on the GPU: the call {}; to the GPU's end {}",
                crate::m3::spread(own),
                crate::m3::spread(end)
            );
        }
        println!(
            "    check       {} polygons moved a point or more; at the in-between {:.1}% of them were apart from both \
             ends and {:.1}% between them{}",
            self.moved,
            share(self.apart, self.moved),
            share(self.inside, self.moved),
            if self.shots_made > 0 { format!("; {} pictures of three", self.shots_made) } else { String::new() }
        );
        let (apart, inside) =
            (self.apart as f64 / self.moved.max(1) as f64, self.inside as f64 / self.moved.max(1) as f64);
        if self.moved > 0 && (apart < APART || inside < BETWEEN) {
            return Err(format!(
                "--between: {:.1}% of the polygons that moved were apart from both ends (at least {:.0}% wanted) and \
                 {:.1}% between them (at least {:.0}%)",
                apart * 100.0,
                APART * 100.0,
                inside * 100.0,
                BETWEEN * 100.0
            ));
        }
        Ok(())
    }

    /// An in-between drawn on the GPU in `own` ms of the call's own time,
    /// `end` to the GPU's end.
    pub fn drawn(&mut self, own: f64, end: f64) {
        self.draw_ms[0].push(own);
        self.draw_ms[1].push(end);
    }

    /// Whether the last in-between is to be drawn: one in which 200
    /// polygons or more moved, 300 pictures or more after the last drawn,
    /// at most 12.
    pub fn wants_shot(&self) -> bool {
        let spaced = self.shot_at.is_none_or(|at| self.pictures >= at + 300);
        self.shots.is_some() && self.shots_made < 12 && self.last_moved >= 200 && spaced
    }

    /// The in-between drawn: frame N-1's pose, the in-between and frame N
    /// as PNGs in the shots folder, `FRAME-0.png`, `FRAME-tTT.png` and
    /// `FRAME-1.png`; and how many pixels the in-between's differs from
    /// each end in.
    pub fn shoot(&mut self, frame: u64, lists: &[List; 3], draw: &mut dyn FnMut(&List) -> Drawn) -> Result<(), String> {
        let Some(dir) = &self.shots else { return Ok(()) };
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let pictures: Vec<Drawn> = lists.iter().map(&mut *draw).collect();
        let tt = (self.t * 100.0).round() as u32;
        for (p, name) in pictures.iter().zip(["0".to_string(), format!("t{tt:02}"), "1".to_string()]) {
            let rgb: Vec<u8> = p.2.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
            let file = dir.join(format!("{frame:06}-{name}.png"));
            std::fs::write(&file, png::encode_rgb(p.0 as usize, p.1 as usize, &rgb))
                .map_err(|e| format!("{}: {e}", file.display()))?;
        }
        let differ = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x[..3] != y[..3]).count();
        let (s, m, e) = (&pictures[0].2, &pictures[1].2, &pictures[2].2);
        println!(
            "    frame {frame}: the in-between differs from frame N-1's pose in {} pixels and from frame N's in {} \
             (the two ends: {})",
            differ(m, s),
            differ(m, e),
            differ(s, e)
        );
        self.shots_made += 1;
        self.shot_at = Some(self.pictures);
        Ok(())
    }
}
