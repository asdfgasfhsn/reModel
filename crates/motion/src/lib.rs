//! Smooth motion's matching and blending, shared by the boards (the
//! Model 2 geometrizer's in-betweens, `model2::smooth`, and the Model 3
//! lister's, `model3::smooth`): a frame's transforms matched with the
//! frame before's ([`Plan::new`]) and blended between them ([`Plan::values`]):
//! rotations by quaternion, translations and scales linearly, frame N's
//! values for anything unmatched or too far apart, nothing at all across a
//! camera cut. Interpolation only, never a guess at the next frame
//! (docs/hw/geometrizer.md, "Smooth motion").
//!
//! It knows nothing of either board: a transform is twelve words (IEEE
//! single precision bits) of a kind, with a key (the model it places) for
//! matching.

use std::collections::HashMap;

/// What a transform command sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Rotation (9 words, column by column: the images of x, y, z) and
    /// translation (3).
    Matrix,
    /// A second matrix in the same layout (`topskatr`'s fn 0x1B, for its
    /// skinned models).
    Matrix2,
    /// Translation only (3 words).
    Translation,
    /// Focal lengths (2 words).
    Focus,
}

impl Kind {
    /// Words the command takes.
    pub fn words(self) -> usize {
        match self {
            Kind::Matrix | Kind::Matrix2 => 12,
            Kind::Translation => 3,
            Kind::Focus => 2,
        }
    }

    /// A rotation and scale, with a translation (the matrices).
    pub fn rigid(self) -> bool {
        matches!(self, Kind::Matrix | Kind::Matrix2)
    }
}

/// A transform as a frame's list set it: its words (IEEE single
/// precision bits, as the list holds them) and the model address of the
/// object drawn next ([`NO_KEY`] if none was).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xform {
    pub kind: Kind,
    pub words: [u32; 12],
    pub key: u32,
}

/// [`Xform::key`] of a transform no object followed.
pub const NO_KEY: u32 = u32::MAX;

impl Xform {
    pub fn new(kind: Kind, w: &[u32]) -> Self {
        let mut words = [0; 12];
        words[..w.len()].copy_from_slice(w);
        Xform { kind, words, key: NO_KEY }
    }

    pub fn f(&self, k: usize) -> f32 {
        f32::from_bits(self.words[k])
    }

    /// The translation (Matrix, Matrix2, Translation).
    pub fn translation(&self) -> [f32; 3] {
        let o = if self.kind.rigid() { 9 } else { 0 };
        [self.f(o), self.f(o + 1), self.f(o + 2)]
    }
}

/// How far apart frame N-1's and frame N's transforms may be before an
/// in-between stops blending them.
pub mod limits {
    /// A translation that moves by more than this times its distance from
    /// the eye: not the same object, or a cut. Drawn at frame N's.
    pub const JUMP: f32 = 1.0;
    /// A rotation by more than this (radians) is too fast to tell which way
    /// it turned (a wheel): it steps at the halfway point instead, while
    /// its translation and scale still blend.
    pub const SPIN: f32 = 2.0;
    /// A camera cut: when at least `CUT_SHARE` of a frame's matched
    /// matrices turned by more than `CUT_TURN` (radians) or moved by more
    /// than `CUT_MOVE` times their distance, nothing in it is blended.
    pub const CUT_TURN: f32 = 0.8;
    pub const CUT_MOVE: f32 = 0.5;
    pub const CUT_SHARE: f32 = 0.5;
    /// Focal lengths that change by more than this fraction: a cut too.
    pub const ZOOM: f32 = 0.25;
    /// Matching by key looks this many occurrences either side of a
    /// transform's own place among those with its kind and key (games
    /// reorder identical objects, such as players' shadows, by depth).
    pub const WINDOW: usize = 32;
    /// Matching another key (a part whose model changed with its pose):
    /// moved by at most `NEAR` times its distance, its 3x3 part changed by
    /// at most `RESHAPE` of its size.
    pub const NEAR: f32 = 0.2;
    pub const RESHAPE: f32 = 0.5;
}

/// How one transform of frame N is drawn between frame N-1's and its own.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pair {
    /// Frame N's values whatever `t` (unmatched, or too far apart).
    Snap,
    /// A rotation with a scale per axis, and a translation.
    Rigid(Rigid),
    /// Element by element (translations, focal lengths, and matrices that
    /// aren't a rotation and scale).
    Linear { a: [f32; 12], b: [f32; 12] },
}

/// A matrix as a rotation, a scale per axis and a translation, at frame
/// N-1 and frame N (index 0 and 1): the rotations as unit quaternions (the
/// second on the first's side), the scales, the translations, and what the
/// rebuilt 3x3 part misses of the game's (it is only nearly a rotation
/// times a scale), so the ends are the game's matrices; `flip` for a
/// mirrored matrix (both are), `step` for a rotation too fast to blend.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rigid {
    q: [[f32; 4]; 2],
    s: [[f32; 3]; 2],
    t: [[f32; 3]; 2],
    rest: [[f32; 9]; 2],
    flip: bool,
    step: bool,
}

/// The 3x3 part for rotation `q` and scales `s` (mirrored with `flip`).
fn rebuild(q: [f32; 4], s: [f32; 3], flip: bool) -> [f32; 9] {
    let c = columns(q);
    let sign = if flip { -1.0 } else { 1.0 };
    std::array::from_fn(|k| c[k / 3][k % 3] * s[k / 3] * sign)
}

/// Frame N's transforms and how each is drawn in between.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    cur: Vec<Xform>,
    pairs: Vec<Pair>,
    /// Per transform (empty: none so far, or none at all): matched with
    /// one of frame N-1's that placed another model (key), so the model
    /// posed with frame N-1's transform is not where frame N-1 drew its
    /// points (a pose model swapped in; vstriker's players). Focal lengths
    /// apply to everything and never count. Only for [`Plan::unknown`]:
    /// the in-betweens blend these as any other.
    rekeyed: Vec<bool>,
    /// A camera cut: nothing is blended.
    pub cut: bool,
    /// Transforms matched with one of frame N-1's, and of those, drawn at
    /// frame N's for being too far apart.
    pub matched: usize,
    pub snapped: usize,
}

fn norm(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// How far a translation moved, relative to its distance from the eye.
fn moved(a: [f32; 3], b: [f32; 3]) -> f32 {
    let r = norm(a).max(norm(b));
    if r > 0.0 {
        dist(a, b) / r
    } else {
        0.0
    }
}

/// A matrix's columns (the images of x, y, z) with their lengths, if it is
/// a rotation (possibly mirrored) times a scale per axis.
fn rigid(m: &[f32; 9]) -> Option<([[f32; 3]; 3], [f32; 3], bool)> {
    let col = |c: usize| [m[3 * c], m[3 * c + 1], m[3 * c + 2]];
    let mut cols = [col(0), col(1), col(2)];
    let mut s = [0.0; 3];
    for (c, s) in cols.iter_mut().zip(&mut s) {
        *s = norm(*c);
        if !(*s > 1e-12 && s.is_finite()) {
            return None;
        }
        for x in c.iter_mut() {
            *x /= *s;
        }
    }
    let d = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let tol = 2e-2;
    if d(cols[0], cols[1]).abs() > tol || d(cols[0], cols[2]).abs() > tol || d(cols[1], cols[2]).abs() > tol {
        return None;
    }
    let [a, b, c] = cols;
    let det =
        a[0] * (b[1] * c[2] - b[2] * c[1]) - b[0] * (a[1] * c[2] - a[2] * c[1]) + c[0] * (a[1] * b[2] - a[2] * b[1]);
    if (det.abs() - 1.0).abs() > 5e-2 {
        return None;
    }
    let flip = det < 0.0;
    if flip {
        // A mirrored rotation: -R is a proper one.
        for c in &mut cols {
            for x in c.iter_mut() {
                *x = -*x;
            }
        }
    }
    Some((cols, s, flip))
}

/// A rotation's unit quaternion (w, x, y, z), from its columns.
fn quat(c: &[[f32; 3]; 3]) -> [f32; 4] {
    // r(i, j): row i, column j.
    let r = |i: usize, j: usize| c[j][i];
    let tr = r(0, 0) + r(1, 1) + r(2, 2);
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [0.25 * s, (r(2, 1) - r(1, 2)) / s, (r(0, 2) - r(2, 0)) / s, (r(1, 0) - r(0, 1)) / s]
    } else if r(0, 0) > r(1, 1) && r(0, 0) > r(2, 2) {
        let s = (1.0 + r(0, 0) - r(1, 1) - r(2, 2)).sqrt() * 2.0;
        [(r(2, 1) - r(1, 2)) / s, 0.25 * s, (r(0, 1) + r(1, 0)) / s, (r(0, 2) + r(2, 0)) / s]
    } else if r(1, 1) > r(2, 2) {
        let s = (1.0 + r(1, 1) - r(0, 0) - r(2, 2)).sqrt() * 2.0;
        [(r(0, 2) - r(2, 0)) / s, (r(0, 1) + r(1, 0)) / s, 0.25 * s, (r(1, 2) + r(2, 1)) / s]
    } else {
        let s = (1.0 + r(2, 2) - r(0, 0) - r(1, 1)).sqrt() * 2.0;
        [(r(1, 0) - r(0, 1)) / s, (r(0, 2) + r(2, 0)) / s, (r(1, 2) + r(2, 1)) / s, 0.25 * s]
    };
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    q.map(|x| x / n)
}

/// A unit quaternion's rotation, as columns.
fn columns(q: [f32; 4]) -> [[f32; 3]; 3] {
    let [w, x, y, z] = q;
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)],
        [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)],
        [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

fn qdot(a: [f32; 4], b: [f32; 4]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

/// The angle between two unit quaternions on the same side (radians).
fn angle(a: [f32; 4], b: [f32; 4]) -> f32 {
    2.0 * qdot(a, b).clamp(-1.0, 1.0).acos()
}

/// Spherical interpolation of unit quaternions on the same side.
fn slerp(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let d = qdot(a, b).clamp(-1.0, 1.0);
    let (wa, wb) = if d > 0.9995 {
        (1.0 - t, t)
    } else {
        let th = d.acos();
        let s = th.sin();
        (((1.0 - t) * th).sin() / s, (t * th).sin() / s)
    };
    let q: [f32; 4] = std::array::from_fn(|k| a[k] * wa + b[k] * wb);
    let n = qdot(q, q).sqrt();
    q.map(|x| x / n)
}

fn floats(x: &Xform) -> [f32; 12] {
    std::array::from_fn(|k| x.f(k))
}

/// How to draw `b` (frame N's) between `a` (frame N-1's) and itself, and
/// whether it moved like a cut (for [`Plan::new`]'s count).
fn pair(a: &Xform, b: &Xform) -> (Pair, bool) {
    let (fa, fb) = (floats(a), floats(b));
    let n = b.kind.words();
    if fa[..n].iter().chain(&fb[..n]).any(|x| !x.is_finite()) {
        return (Pair::Snap, false);
    }
    match b.kind {
        Kind::Focus => {
            let zoom = (0..2).any(|k| (fb[k] - fa[k]).abs() > limits::ZOOM * fa[k].abs().max(fb[k].abs()));
            (if zoom { Pair::Snap } else { Pair::Linear { a: fa, b: fb } }, zoom)
        }
        Kind::Translation => {
            let m = moved(a.translation(), b.translation());
            (if m > limits::JUMP { Pair::Snap } else { Pair::Linear { a: fa, b: fb } }, m > limits::CUT_MOVE)
        }
        Kind::Matrix | Kind::Matrix2 => {
            let (ta, tb) = (a.translation(), b.translation());
            let m = moved(ta, tb);
            if m > limits::JUMP {
                return (Pair::Snap, true);
            }
            let (ma, mb): ([f32; 9], [f32; 9]) = (std::array::from_fn(|k| fa[k]), std::array::from_fn(|k| fb[k]));
            match (rigid(&ma), rigid(&mb)) {
                (Some((ca, sa, fla)), Some((cb, sb, flb))) if fla == flb => {
                    let qa = quat(&ca);
                    let mut qb = quat(&cb);
                    if qdot(qa, qb) < 0.0 {
                        qb = qb.map(|x| -x);
                    }
                    let turn = angle(qa, qb);
                    let step = turn > limits::SPIN;
                    let cut = m > limits::CUT_MOVE || turn > limits::CUT_TURN;
                    let (ra, rb) = (rebuild(qa, sa, fla), rebuild(qb, sb, fla));
                    let rest = [std::array::from_fn(|k| ma[k] - ra[k]), std::array::from_fn(|k| mb[k] - rb[k])];
                    let r = Rigid { q: [qa, qb], s: [sa, sb], t: [ta, tb], rest, flip: fla, step };
                    (Pair::Rigid(r), cut)
                }
                // A mirror that comes or goes, or not a rotation: frame N's.
                (Some(_), Some(_)) => (Pair::Snap, true),
                _ => (Pair::Linear { a: fa, b: fb }, m > limits::CUT_MOVE),
            }
        }
    }
}

impl Pair {
    /// The words at `t` (0: frame N-1's, 1: frame N's).
    fn at(&self, b: &Xform, t: f32) -> [u32; 12] {
        let mut w = b.words;
        match self {
            Pair::Snap => {}
            Pair::Linear { a, b: fb } => {
                for k in 0..b.kind.words() {
                    w[k] = lerp(a[k], fb[k], t).to_bits();
                }
            }
            Pair::Rigid(r) => {
                let q = match (r.step, t < 0.5) {
                    (true, true) => r.q[0],
                    (true, false) => r.q[1],
                    (false, _) => slerp(r.q[0], r.q[1], t),
                };
                let s = std::array::from_fn(|j| lerp(r.s[0][j], r.s[1][j], t));
                let m = rebuild(q, s, r.flip);
                for k in 0..9 {
                    w[k] = (m[k] + lerp(r.rest[0][k], r.rest[1][k], t)).to_bits();
                }
                for i in 0..3 {
                    w[9 + i] = lerp(r.t[0][i], r.t[1][i], t).to_bits();
                }
            }
        }
        w
    }
}

/// Candidate matches: (distance, places apart, frame N's index, frame
/// N-1's).
type Candidates = Vec<(f32, usize, usize, usize)>;

/// Take the candidates nearest first (then closest in place), each
/// transform once.
fn assign(mut c: Candidates, matched: &mut [Option<usize>], used: &mut [bool]) {
    c.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (_, _, ci, pj) in c {
        if matched[ci].is_none() && !used[pj] {
            matched[ci] = Some(pj);
            used[pj] = true;
        }
    }
}

/// The indices of `list`'s transforms grouped by `group`, in order.
fn groups<K: std::hash::Hash + Eq>(list: &[Xform], group: impl Fn(&Xform) -> K) -> HashMap<K, Vec<usize>> {
    let mut out: HashMap<K, Vec<usize>> = HashMap::new();
    for (i, x) in list.iter().enumerate() {
        out.entry(group(x)).or_default().push(i);
    }
    out
}

/// How different two matrices' 3x3 parts are, relative to their size: 0
/// for the same, up to 2 (0 for kinds without one).
fn reshaped(a: &Xform, b: &Xform) -> f32 {
    if !a.kind.rigid() {
        return 0.0;
    }
    let (mut d, mut na, mut nb) = (0.0, 0.0, 0.0);
    for k in 0..9 {
        let (x, y) = (a.f(k), b.f(k));
        d += (x - y) * (x - y);
        na += x * x;
        nb += y * y;
    }
    let n = na.max(nb).sqrt();
    if n > 0.0 && d.is_finite() {
        d.sqrt() / n
    } else {
        2.0
    }
}

impl Plan {
    /// Match frame N's transforms (`cur`) with frame N-1's (`prev`) of the
    /// same kind, cheapest first. The cost is the distance between their
    /// translations, doubled between different keys (the same model drawn
    /// again is the likelier match), plus a tenth of the distance from the
    /// eye times how much the 3x3 part differs ([`reshaped`]: of two parts
    /// drawn at one place, the one turned the same way). Candidates:
    /// - the same key, at most [`limits::WINDOW`] apart in place among the
    ///   key's transforms and moved by at most [`limits::JUMP`] times its
    ///   distance;
    /// - another key, moved by at most [`limits::NEAR`] times its distance
    ///   and reshaped by at most [`limits::RESHAPE`] (a part of a model drawn
    ///   in a new pose is often a model of its own, games share pose models
    ///   between characters, and reorder their lists: found by place, from
    ///   frame N-1's sorted by depth).
    pub fn new(prev: &[Xform], cur: Vec<Xform>) -> Self {
        Plan::hinted(prev, cur, &[])
    }

    /// [`Plan::new`], with a match the caller knows of for some of frame
    /// N's transforms (`hints`, one each in `cur`'s order: frame N-1's
    /// that is the same object; Model 3's scene-graph node, `model3::smooth`).
    /// A hint of the same kind and key, moved by at most [`limits::NEAR`]
    /// times its distance, is taken before anything else; what is left
    /// is matched as by [`Plan::new`] among what is left. With no hints
    /// it is [`Plan::new`] exactly.
    pub fn hinted(prev: &[Xform], cur: Vec<Xform>, hints: &[Option<usize>]) -> Self {
        let mut matched = vec![None; cur.len()];
        let mut used = vec![false; prev.len()];
        let cost = |c: &Xform, p: &Xform, other: bool| {
            if c.kind == Kind::Focus {
                return 0.0;
            }
            let (tc, tp) = (c.translation(), p.translation());
            dist(tc, tp) * if other { 2.0 } else { 1.0 } + 0.1 * norm(tc) * reshaped(c, p)
        };
        let m =
            |c: &Xform, p: &Xform| if c.kind == Kind::Focus { 0.0 } else { moved(p.translation(), c.translation()) };
        let key = |x: &Xform| (x.kind, x.key);
        for (ci, h) in hints.iter().enumerate().take(cur.len()) {
            if let Some(pj) = h.filter(|&pj| pj < prev.len() && !used[pj]) {
                if key(&prev[pj]) == key(&cur[ci]) && m(&cur[ci], &prev[pj]) <= limits::NEAR {
                    matched[ci] = Some(pj);
                    used[pj] = true;
                }
            }
        }
        let mut c = Candidates::new();
        let (pk, ck) = (groups(prev, key), groups(&cur, key));
        for (k, cs) in &ck {
            let Some(ps) = pk.get(k) else { continue };
            for (oc, &ci) in cs.iter().enumerate().filter(|(_, &ci)| matched[ci].is_none()) {
                let (lo, hi) = (oc.saturating_sub(limits::WINDOW), (oc + limits::WINDOW + 1).min(ps.len()));
                let near = (lo..hi).filter(|&op| !used[ps[op]] && m(&cur[ci], &prev[ps[op]]) <= limits::JUMP);
                c.extend(near.map(|op| (cost(&cur[ci], &prev[ps[op]], false), oc.abs_diff(op), ci, ps[op])));
            }
        }
        // Another key: frame N-1's of the kind by depth; one that moved by
        // at most NEAR of its distance is within a quarter of frame N's
        // distance in depth.
        let mut by_depth: HashMap<Kind, Vec<(f32, usize)>> = HashMap::new();
        for (j, p) in prev.iter().enumerate().filter(|(j, p)| p.kind != Kind::Focus && !used[*j]) {
            by_depth.entry(p.kind).or_default().push((p.translation()[2], j));
        }
        for v in by_depth.values_mut() {
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        for (ci, x) in cur.iter().enumerate().filter(|(ci, _)| matched[*ci].is_none()) {
            let Some(ps) = by_depth.get(&x.kind) else { continue };
            let (t, band) = (x.translation(), limits::NEAR / (1.0 - limits::NEAR) * norm(x.translation()));
            let from = ps.partition_point(|&(z, _)| z < t[2] - band);
            for &(_, j) in ps[from..].iter().take_while(|&&(z, _)| z <= t[2] + band) {
                let p = &prev[j];
                if p.key != x.key && m(x, p) <= limits::NEAR && reshaped(x, p) <= limits::RESHAPE {
                    c.push((cost(x, p, true), 0, ci, j));
                }
            }
        }
        // Focal lengths under another key: by order, after any of the key.
        let focus = |l: &[Xform]| l.iter().enumerate().filter(|(_, x)| x.kind == Kind::Focus).map(|(i, _)| i).collect();
        let (pf, cf): (Vec<usize>, Vec<usize>) = (focus(prev), focus(&cur));
        for (oc, &ci) in cf.iter().enumerate().filter(|(_, &ci)| matched[ci].is_none()) {
            let other = pf.iter().enumerate().filter(|(_, &j)| prev[j].key != cur[ci].key && !used[j]);
            c.extend(other.map(|(op, &j)| (1.0, oc.abs_diff(op), ci, j)));
        }
        assign(c, &mut matched, &mut used);
        let prev_keys: std::collections::HashSet<(Kind, u32)> = prev.iter().map(key).collect();

        let mut plan = Plan { pairs: Vec::with_capacity(cur.len()), ..Default::default() };
        // Matrices matched, and those that turned or moved like a cut; a
        // matrix whose model frame N-1 drew too but that matched nothing
        // (it jumped) counts as both.
        let (mut cuts, mut rigid_matched) = (0, 0);
        for (x, m) in cur.iter().zip(&matched) {
            let Some(j) = *m else {
                if x.kind.rigid() && prev_keys.contains(&key(x)) {
                    rigid_matched += 1;
                    cuts += 1;
                }
                plan.pairs.push(Pair::Snap);
                continue;
            };
            let (p, cut) = pair(&prev[j], x);
            plan.matched += 1;
            if p == Pair::Snap {
                plan.snapped += 1;
            }
            if x.kind.rigid() {
                rigid_matched += 1;
                cuts += cut as usize;
            } else if x.kind == Kind::Focus && cut {
                // A zoom that jumps is a cut whatever the objects do.
                plan.cut = true;
            }
            plan.pairs.push(p);
        }
        if rigid_matched > 0 && cuts as f32 >= limits::CUT_SHARE * rigid_matched as f32 {
            plan.cut = true;
        }
        plan.rekeyed = cur
            .iter()
            .zip(&matched)
            .map(|(x, m)| m.is_some_and(|j| prev[j].key != x.key && x.kind != Kind::Focus))
            .collect();
        plan.cur = cur;
        plan
    }

    /// Frame N's transforms, as recorded.
    pub fn transforms(&self) -> &[Xform] {
        &self.cur
    }

    /// Per transform, in frame N's order: drawn at frame N's values
    /// whatever `t` (unmatched, or too far apart to blend).
    pub fn snaps(&self) -> Vec<bool> {
        self.pairs.iter().map(|p| *p == Pair::Snap).collect()
    }

    /// Per transform, in frame N's order: where the objects it places
    /// were in frame N-1 is unknown, so they get no motion vectors
    /// (Model 2's `model2::smooth::Motion::valid`): snapped
    /// ([`Plan::snaps`]), or matched with a transform that placed another
    /// model.
    pub fn unknown(&self) -> Vec<bool> {
        let mut s = self.snaps();
        for (s, r) in s.iter_mut().zip(&self.rekeyed) {
            *s |= r;
        }
        s
    }

    /// Nothing to blend: draw frame N as it is.
    pub fn still(&self) -> bool {
        self.cut || self.pairs.iter().all(|p| *p == Pair::Snap)
    }

    /// The transforms for an in-between at `t`, in frame N's order.
    pub fn values(&self, t: f32) -> Vec<Xform> {
        let t = t.clamp(0.0, 1.0);
        self.cur
            .iter()
            .zip(&self.pairs)
            .map(|(x, p)| {
                let words = if self.cut || t >= 1.0 { x.words } else { p.at(x, t) };
                Xform { words, ..*x }
            })
            .collect()
    }
}

impl Kind {
    /// Its number in a file.
    pub fn id(self) -> u8 {
        match self {
            Kind::Matrix => 0,
            Kind::Matrix2 => 1,
            Kind::Translation => 2,
            Kind::Focus => 3,
        }
    }

    /// The kind numbered `id` ([`Kind::id`]).
    pub fn from_id(id: u8) -> Option<Self> {
        [Kind::Matrix, Kind::Matrix2, Kind::Translation, Kind::Focus].into_iter().find(|k| k.id() == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matrix(m: [f32; 9], t: [f32; 3], key: u32) -> Xform {
        let w: Vec<u32> = m.iter().chain(&t).map(|x| x.to_bits()).collect();
        Xform { key, ..Xform::new(Kind::Matrix, &w) }
    }

    /// Rotation about z by `a` radians, scaled by `s`, as columns.
    fn rot_z(a: f32, s: f32) -> [f32; 9] {
        let (c, d) = (a.cos() * s, a.sin() * s);
        [c, d, 0.0, -d, c, 0.0, 0.0, 0.0, s]
    }

    fn f(w: &[u32; 12]) -> [f32; 12] {
        w.map(f32::from_bits)
    }

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    /// A transform matched with one that placed another model blends like
    /// any other, but its motion is unknown; focal lengths never are.
    #[test]
    fn another_model_in_its_place_has_unknown_motion() {
        let focus = |f: f32, key| Xform { key, ..Xform::new(Kind::Focus, &[f.to_bits(), f.to_bits()]) };
        let prev = [
            focus(400.0, 1),
            matrix(rot_z(0.1, 1.0), [0.0, 0.0, 100.0], 7),
            matrix(rot_z(0.0, 1.0), [5.0, 0.0, 100.0], 8),
        ];
        // The first object is drawn again; the second's place is taken by
        // another model (a new pose), the focal lengths keyed differently.
        let cur = vec![
            focus(400.0, 2),
            matrix(rot_z(0.12, 1.0), [0.5, 0.0, 100.0], 7),
            matrix(rot_z(0.02, 1.0), [5.5, 0.0, 100.0], 9),
        ];
        let plan = Plan::new(&prev, cur);
        assert_eq!(plan.matched, 3);
        assert_eq!(plan.snaps(), [false, false, false]);
        assert_eq!(plan.unknown(), [false, false, true]);
        // The in-between still blends it.
        assert!(!close(&f(&plan.values(0.5)[2].words), &f(&plan.values(1.0)[2].words)));
    }

    #[test]
    fn rotation_blends_on_the_arc_and_keeps_scale() {
        let a = matrix(rot_z(0.0, 2.0), [0.0, 0.0, 10.0], 1);
        let b = matrix(rot_z(0.5, 4.0), [2.0, 0.0, 10.0], 1);
        let plan = Plan::new(&[a], vec![b]);
        assert!(!plan.cut);
        let mid = f(&plan.values(0.5)[0].words);
        // Halfway round, halfway in scale (3) and translation.
        assert!(close(&mid[..9], &rot_z(0.25, 3.0)), "{mid:?}");
        assert!(close(&mid[9..], &[1.0, 0.0, 10.0]));
        // The ends are the frames' own words exactly.
        assert_eq!(plan.values(1.0)[0].words, b.words);
        assert!(close(&f(&plan.values(0.0)[0].words), &f(&a.words)));
        // A matrix that is only nearly a rotation (as the games' are) is
        // still its own at t = 0, not the nearest rotation.
        let mut m = rot_z(0.0, 2.0);
        m[3] = 0.03;
        let a = matrix(m, [0.0, 0.0, 10.0], 1);
        let start = f(&Plan::new(&[a], vec![b]).values(0.0)[0].words);
        assert!(start.iter().zip(f(&a.words)).all(|(x, y)| (x - y).abs() < 1e-6), "{start:?}");
    }

    #[test]
    fn mirrored_matrices_stay_mirrored() {
        let mut m = rot_z(0.0, 1.0);
        let mut n = rot_z(0.4, 1.0);
        m[8] = -1.0;
        n[8] = -1.0;
        let plan = Plan::new(&[matrix(m, [0.0, 0.0, 5.0], 7)], vec![matrix(n, [0.0, 0.0, 5.0], 7)]);
        let mid = f(&plan.values(0.5)[0].words);
        let mut want = rot_z(0.2, 1.0);
        want[8] = -1.0;
        assert!(close(&mid[..9], &want), "{mid:?}");
    }

    #[test]
    fn non_rigid_matrices_blend_linearly() {
        // A shear.
        let a = matrix([1.0, 0.0, 0.0, 0.5, 1.0, 0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 5.0], 3);
        let b = matrix([1.0, 0.0, 0.0, 1.5, 1.0, 0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 5.0], 3);
        let mid = f(&Plan::new(&[a], vec![b]).values(0.5)[0].words);
        assert!(close(&mid[..9], &[1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0]));
    }

    #[test]
    fn big_jumps_snap_and_cuts_stop_everything() {
        let a = matrix(rot_z(0.0, 1.0), [0.0, 0.0, 10.0], 1);
        // Moved by more than its distance: not matched, frame N's, and
        // (all there is) a cut.
        let far = matrix(rot_z(0.0, 1.0), [25.0, 0.0, -5.0], 1);
        let plan = Plan::new(&[a], vec![far]);
        assert_eq!(plan.matched, 0);
        assert!(plan.cut);
        assert_eq!(plan.values(0.3)[0].words, far.words);
        // A mirror that comes or goes is matched, but snaps.
        let mut m = rot_z(0.0, 1.0);
        m[8] = -1.0;
        let plan = Plan::new(&[a], vec![matrix(m, [0.0, 0.0, 10.0], 1)]);
        assert_eq!((plan.matched, plan.snapped), (1, 1));
        // Every object turned by 90 degrees at once: a cut.
        let prev: Vec<Xform> = (0..4).map(|k| matrix(rot_z(0.0, 1.0), [k as f32, 0.0, 10.0], k)).collect();
        let cur: Vec<Xform> = (0..4).map(|k| matrix(rot_z(1.6, 1.0), [k as f32, 0.0, 10.0], k)).collect();
        let plan = Plan::new(&prev, cur.clone());
        assert!(plan.cut && plan.still());
        assert_eq!(plan.values(0.5)[2].words, cur[2].words);
        // One fast spinner among still objects is not a cut: it steps at
        // the halfway point while its translation blends.
        let mut cur: Vec<Xform> = prev.clone();
        cur[0] = matrix(rot_z(3.0, 1.0), [1.0, 0.0, 10.0], 0);
        let plan = Plan::new(&prev, cur);
        assert!(!plan.cut);
        let early = f(&plan.values(0.25)[0].words);
        assert!(close(&early[..9], &rot_z(0.0, 1.0)));
        assert!(close(&early[9..], &[0.25, 0.0, 10.0]));
    }

    /// A hint is taken before the nearest candidate, where it moved by at
    /// most NEAR of its distance and has the same key; with none, the plan
    /// is `Plan::new`'s.
    #[test]
    fn hints_come_first_within_reach() {
        let at = |x: f32, key| matrix(rot_z(0.0, 1.0), [x, 0.0, 20.0], key);
        // Two of one model: by distance the first would take the second's.
        let prev = vec![at(0.0, 5), at(1.0, 5)];
        let cur = vec![at(1.2, 5), at(3.0, 5)];
        let by_place = Plan::new(&prev, cur.clone());
        assert_eq!(by_place.values(0.5)[0].words, Plan::hinted(&prev, cur.clone(), &[]).values(0.5)[0].words);
        assert!(close(&f(&by_place.values(0.5)[0].words)[9..], &[1.1, 0.0, 20.0]));
        // The hint says the first is the first: so it is, and the second
        // takes what is left.
        let hinted = Plan::hinted(&prev, cur.clone(), &[Some(0), None]);
        let v = hinted.values(0.5);
        assert!(close(&f(&v[0].words)[9..], &[0.6, 0.0, 20.0]));
        assert!(close(&f(&v[1].words)[9..], &[2.0, 0.0, 20.0]));
        // A hint that moved too far, or of another key, is no hint: matched
        // by place instead.
        let far = Plan::hinted(&prev, vec![at(9.0, 5)], &[Some(0)]);
        assert!(close(&f(&far.values(0.5)[0].words)[9..], &[5.0, 0.0, 20.0]), "the nearer");
        let other = Plan::hinted(&prev, vec![at(0.1, 6)], &[Some(0)]);
        assert!(close(&f(&other.values(0.5)[0].words)[9..], &[0.05, 0.0, 20.0]));
    }

    #[test]
    fn matching_by_key_and_place() {
        let at = |x: f32, key| matrix(rot_z(0.0, 1.0), [x, 0.0, 20.0], key);
        // Frame N draws a new object (key 9) first and one of three of
        // model 5 is gone: the others still find their own.
        let prev = vec![at(0.0, 5), at(4.0, 5), at(8.0, 5), at(1.0, 6)];
        let cur = vec![at(9.0, 9), at(4.2, 5), at(8.2, 5), at(1.2, 6)];
        let plan = Plan::new(&prev, cur.clone());
        assert_eq!(plan.matched, 3);
        let v = plan.values(0.5);
        assert_eq!(v[0].words, cur[0].words, "unmatched: frame N's");
        assert!(close(&f(&v[1].words)[9..], &[4.1, 0.0, 20.0]), "nearest of its model, not the first");
        assert!(close(&f(&v[2].words)[9..], &[8.1, 0.0, 20.0]));
        assert!(close(&f(&v[3].words)[9..], &[1.1, 0.0, 20.0]));
        // A part whose model changed (a new pose) at the same place still
        // matches; one that moved far doesn't.
        let plan = Plan::new(&[at(1.0, 6)], vec![at(1.1, 7)]);
        assert_eq!(plan.matched, 1);
        assert_eq!(Plan::new(&[at(1.0, 6)], vec![at(9.0, 7)]).matched, 0);
        // Identical objects drawn in another order: each finds its own.
        let prev: Vec<Xform> = (0..6).map(|k| at(k as f32 * 3.0, 5)).collect();
        let cur: Vec<Xform> = (0..6).rev().map(|k| at(k as f32 * 3.0 + 0.1, 5)).collect();
        let v = Plan::new(&prev, cur).values(0.5);
        for (k, x) in v.iter().enumerate() {
            let want = (5 - k) as f32 * 3.0 + 0.05;
            assert!(close(&f(&x.words)[9..], &[want, 0.0, 20.0]), "{k}");
        }
        // Two characters sharing pose models: A, now in the pose B was in,
        // keeps its own previous transform rather than taking B's, even with
        // the list reordered.
        let prev = vec![at(0.0, 0x10), at(6.0, 0x11)];
        let cur = vec![at(6.1, 0x12), at(0.1, 0x11)];
        let v = Plan::new(&prev, cur).values(0.5);
        assert!(close(&f(&v[0].words)[9..], &[6.05, 0.0, 20.0]));
        assert!(close(&f(&v[1].words)[9..], &[0.05, 0.0, 20.0]));
        // Kinds don't mix.
        let t = Xform { key: 5, ..Xform::new(Kind::Translation, &[4f32.to_bits(), 0, 20f32.to_bits()]) };
        assert_eq!(Plan::new(&[t], vec![at(4.0, 5)]).matched, 0);
    }
}
