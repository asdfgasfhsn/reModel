//! Smooth motion on Model 3 (docs/hw/model3.md, "Smooth motion"):
//! in-between pictures for displays faster than the board's 60 Hz, made by
//! listing a frame's scene again with its models' placings blended from
//! the frame before's to its own.
//!
//! The lister takes each scene as it lists it ([`draw::list_taken`]): the
//! views and, in the order the walk reaches them, every model with its
//! placing (the eye's and every node's matrix and offset above it, made
//! one) and its polygons. A frame's placings are matched with the frame
//! before's and blended by Model 2's rules ([`motion::Plan`]: rotations
//! by quaternion, translations and scales linearly, frame N's for anything
//! unmatched or too far apart, nothing on a camera cut). An in-between at
//! `t` ([`Between::list`]) lists frame N's scene with the blended placings:
//! which models, their polygons, textures, the views, their lights and
//! hazes, and the 2D layers are all frame N's. It shows frame N-1's motion
//! caught up to frame N: a frame of latency, never a guess at frame N+1.
//!
//! A placing is matched first by where the walk reached it: the same
//! view, node and model as in the frame before ([`Recorder`]): the games
//! build their scenes alike from one frame to the next, so most nodes are
//! where they were. What is left is matched by Model 2's rules, with the
//! view's number and the model's address as the key ([`key`]), as Model
//! 2's geometrizer keys a transform by the model it places: by place among
//! the model's own, and by how far it moved (docs/hw/model3.md, "Smooth
//! motion", has the counts and why both).
//!
//! Render-only: nothing of the machine is read; the scenes are those the
//! lister already has.

use crate::draw::{self, List, Taken};
use crate::scene::{self, Placing};
use motion::{Kind, Plan, Xform};
use std::sync::Arc;

/// The key a model's placing is matched by: the view's number in the top
/// byte, the model's address below.
pub fn key(r: &scene::Reached) -> u32 {
    (r.view & 0xff) << 24 | r.model & scene::ADDRESS
}

/// A placing as a transform of Model 2's layout: the rotation column by
/// column (the images of x, y and z), then the translation.
pub fn xform(p: &Placing, key: u32) -> Xform {
    let mut words = [0; 12];
    for c in 0..3 {
        for i in 0..3 {
            words[3 * c + i] = p.r[i][c].to_bits();
        }
    }
    for i in 0..3 {
        words[9 + i] = p.t[i].to_bits();
    }
    Xform { kind: Kind::Matrix, words, key }
}

/// [`xform`]'s placing back (no textures moved).
pub fn placing(x: &Xform) -> Placing {
    let f = |k: usize| f32::from_bits(x.words[k]);
    Placing {
        r: std::array::from_fn(|i| std::array::from_fn(|c| f(3 * c + i))),
        t: [f(9), f(10), f(11)],
        textures: [0; 2],
    }
}

/// A frame's scene as the lister took it, its placings matched with the
/// frame before's: what its in-betweens are listed from. Shared (`Arc`)
/// with the window, which lists them as the display's refreshes come.
pub struct Between {
    /// The board model's frame this is frame N of.
    pub frame: u64,
    /// The board model's frames from frame N-1's picture to this one's (1
    /// for a game that draws every frame, 2 at 30 a second), over which
    /// the in-betweens go; 0 with no frame N-1.
    pub gap: u64,
    taken: Arc<Taken>,
    plan: Plan,
}

impl Between {
    /// Frame N's scene (`taken`) matched with frame N-1's placings
    /// (`prev`, [`Between::transforms`] of the frame before; empty after a
    /// load, a reset or a gap: nothing is blended then), `hints` giving
    /// for each of frame N's models the one of frame N-1 reached from the
    /// same node, where there was one ([`Recorder`]).
    pub fn new(prev: &[Xform], hints: &[Option<usize>], taken: Arc<Taken>, frame: u64, gap: u64) -> Between {
        let cur = taken.models().iter().map(|m| xform(&m.reached.placing, key(&m.reached))).collect();
        let gap = if prev.is_empty() { 0 } else { gap };
        Between { frame, gap, plan: Plan::hinted(prev, cur, hints), taken }
    }

    /// Frame N's placings as transforms, in the order the walk reached
    /// them: the next frame's `prev`.
    pub fn transforms(&self) -> &[Xform] {
        self.plan.transforms()
    }

    /// The matching: how many placings matched, snapped, and whether it
    /// is a cut.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The scene as it was taken.
    pub fn taken(&self) -> &Taken {
        &self.taken
    }

    /// Nothing to blend (a cut, or nothing matched): frame N's picture is
    /// every in-between.
    pub fn still(&self) -> bool {
        self.gap == 0 || self.plan.still()
    }

    /// The placings at `t` (0: frame N-1's, 1: frame N's), in the walk's
    /// order.
    pub fn placings(&self, t: f32) -> Vec<Placing> {
        self.plan.values(t).iter().map(placing).collect()
    }

    /// The picture's list at `t` between frame N-1 and frame N, or None
    /// where it is frame N's own (`t` of 1 or more, or nothing to blend):
    /// draw frame N's list then.
    pub fn list(&self, t: f32) -> Option<List> {
        if t >= 1.0 || self.still() {
            return None;
        }
        Some(self.taken.list(Some(&self.placings(t))))
    }
}

/// The most board frames between two pictures that are blended: a game
/// drawing at 20 frames a second has 3. More is a pause in the pictures
/// (the 2D layers alone, `STILL` in the player), not motion.
pub const MOST_GAP: u64 = 4;

/// Where a model was reached: its view, the node that led to it, the
/// model, and which of the node's ways to the model it is (a node reached
/// twice, from two lists, is two).
type NodeKey = (u32, u32, u32, u32);

/// Each model of `taken` by where it was reached, and its place.
fn node_keys(taken: &Taken) -> Vec<NodeKey> {
    let mut seen: std::collections::HashMap<(u32, u32, u32), u32> = Default::default();
    let mut keys = Vec::with_capacity(taken.models().len());
    for m in taken.models() {
        let r = &m.reached;
        let n = seen.entry((r.view, r.node, r.model)).or_default();
        keys.push((r.view, r.node, r.model, *n));
        *n += 1;
    }
    keys
}

/// A frame as the next is matched with it: its frame, its epoch, its
/// placings and where each was reached.
struct Last {
    frame: u64,
    epoch: u64,
    xforms: Vec<Xform>,
    nodes: std::collections::HashMap<NodeKey, usize>,
}

/// The frames' placings as the lister goes, to match each frame with the
/// one before: none across a load, a reset or a run-ahead change
/// (`epoch`, the player's count of them), nor across more than
/// [`MOST_GAP`] frames. A model reached from the same node as in the frame
/// before is matched with what that node placed first (the games build
/// their scenes alike from one frame to the next: 93 to 97% of the models
/// are, docs/hw/model3.md, "Smooth motion"), the rest by Model 2's rules.
#[derive(Default)]
pub struct Recorder {
    last: Option<Last>,
}

impl Recorder {
    /// Frame `frame`'s scene, taken in `epoch`: matched with the frame
    /// before's if that was taken in the same epoch.
    pub fn next(&mut self, taken: Arc<Taken>, frame: u64, epoch: u64) -> Arc<Between> {
        let keys = node_keys(&taken);
        // (Two pictures in one frame, as `daytona2` asks for now and then,
        // are a frame apart.)
        let last = self.last.take().filter(|l| l.epoch == epoch && l.frame <= frame && frame - l.frame <= MOST_GAP);
        let between = Arc::new(match &last {
            Some(l) => {
                let hints: Vec<Option<usize>> = keys.iter().map(|k| l.nodes.get(k).copied()).collect();
                Between::new(&l.xforms, &hints, taken, frame, (frame - l.frame).max(1))
            }
            None => Between::new(&[], &[], taken, frame, 0),
        });
        let mut nodes = last.map(|l| l.nodes).unwrap_or_default();
        nodes.clear();
        nodes.extend(keys.into_iter().enumerate().map(|(i, k)| (k, i)));
        self.last = Some(Last { frame, epoch, xforms: between.transforms().to_vec(), nodes });
        between
    }

    /// Forget the frame before: the next is matched with nothing.
    pub fn forget(&mut self) {
        self.last = None;
    }
}

/// [`draw::list_taken`] as the lister uses it, and the frame's
/// in-betweens from `recorder`.
#[allow(clippy::too_many_arguments)]
pub fn list_and_record(
    recorder: &mut Recorder,
    kept: &mut draw::Kept,
    d: &crate::pci13::Device,
    rom: Option<&[u32]>,
    layout: scene::Layout,
    more: usize,
    frame: u64,
    epoch: u64,
) -> (List, Arc<Between>) {
    let (list, taken) = draw::list_taken(kept, d, rom, layout, None, more);
    (list, recorder.next(Arc::new(taken), frame, epoch))
}
