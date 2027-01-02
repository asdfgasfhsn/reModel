//! Smooth motion: in-between frames drawn by interpolating the 3D geometry
//! between two game frames, for displays faster than the game's 57.5 Hz
//! (docs/hw/geometrizer.md, "Smooth motion").
//!
//! The game's logic, the display lists and the real geometrizer frames
//! are untouched. While the native geometrizer runs frame N it records
//! the transforms the list sets (the matrix, translation, `topskatr`'s
//! second matrix and the focal lengths), each with the model address of
//! the next object drawn as its key ([`Tap::Record`]). They are matched
//! with frame N-1's by kind, key and order ([`Plan::new`]). For a display
//! refresh at a fraction `t` between the two, a copy of the native
//! geometrizer, in its state from before frame N, runs frame N's list
//! again with each matched transform blended between frame N-1's value
//! and frame N's ([`Tap::Replay`]); everything else (which objects, their
//! lighting, the windows, direct data, the 2D layers) is frame N's. So it
//! shows frame N-1's motion caught up to frame N: one game frame of
//! latency, never a guess at frame N+1.
//!
//! It is render-only: the replay runs on its own copy of the geometrizer's
//! state, reads polygon RAM as it was before frame N and keeps the list's
//! polygon RAM writes in an overlay of its own, and its stream goes only
//! to the renderer.
//!
//! Motion vectors ([`Frame::motion`]) replay frame N's list once more with
//! frame N-1's transforms, and with polygon RAM as frame N-1 left it: a
//! model the list itself rewrites every frame (`lastbrnx`'s fighters'
//! models in polygon RAM, whose vertices move between frames under one
//! transform) is then frame N-1's model too, not frame N's posed with
//! frame N-1's transform.
//!
//! Generic over the programs: any native program that calls
//! [`crate::geo_native::Io::xform`] and [`crate::geo_native::Io::object`]
//! where it takes a transform and an object gets in-betweens.

use std::collections::HashMap;
use std::sync::Arc;

pub use motion::{limits, Kind, Plan, Xform, NO_KEY};

/// The kinds of value a command of this kind sets, as bits for
/// [`Tap::Replay`]'s `snapped`: a matrix sets the translation too.
fn sets(kind: Kind) -> u8 {
    match kind {
        Kind::Matrix => 1 | 4,
        Kind::Matrix2 => 2,
        Kind::Translation => 4,
        Kind::Focus => 8,
    }
}

/// A polygon RAM access by a motion replay (word addresses), and each
/// object or direct data block begun, in order ([`unsure_blocks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Block,
    Read(u32),
    Write(u32),
}

/// The blocks whose model data, read from polygon RAM as frame N-1 left
/// it, may not be what frame N-1's object read: they read a word frame
/// N's list writes more than once, or before the list writes it. (A word
/// the list writes once, before it is read, holds frame N-1's value of it
/// before frame N, if frame N-1's list did the same: only the list writes
/// polygon RAM.)
pub fn unsure_blocks(log: &[Access]) -> Vec<usize> {
    let mut writes: HashMap<u32, u32> = HashMap::new();
    for a in log {
        if let Access::Write(x) = a {
            *writes.entry(*x).or_default() += 1;
        }
    }
    if writes.is_empty() {
        return Vec::new();
    }
    let (mut done, mut block, mut out) = (std::collections::HashSet::new(), None, Vec::new());
    for a in log {
        match *a {
            Access::Block => block = Some(block.map_or(0, |b| b + 1)),
            Access::Write(x) => {
                done.insert(x);
            }
            Access::Read(x) => {
                let sure = writes.get(&x).is_none_or(|&n| n == 1 && done.contains(&x));
                if let (false, Some(b)) = (sure, block) {
                    if out.last() != Some(&b) {
                        out.push(b);
                    }
                }
            }
        }
    }
    out
}

/// The native geometrizer's hook for transforms and objects
/// ([`crate::geo_native::Io::tap`]).
pub enum Tap {
    /// A real frame: note the transforms and their keys.
    Record { list: Vec<Xform>, keyed: usize },
    /// An in-between: give the transforms these values, in order. Once a
    /// command doesn't match the next value (the list isn't the one
    /// recorded) the rest go through unchanged.
    ///
    /// For motion vectors it also notes, per object block of the output
    /// (each raster `0x1` command, in order), whether every transform in
    /// effect was matched and blended: `snap` says which values are frame
    /// N's whatever `t` ([`Plan::snaps`]; empty: none), `snapped` has a bit
    /// per kind of value now in effect that is ([`Kind::sets`]), and
    /// `blocks` gets one entry per object ([`Tap::object`]) or direct data
    /// block ([`Tap::direct`]).
    ///
    /// `turn`, for photo mode's free camera (`crate::photo`): a rotation
    /// (column by column) given to the light vectors the list sets, which
    /// are in view space as the transforms are, so the scene keeps its
    /// lighting when the camera turns. None: they go through unchanged.
    Replay {
        values: Vec<Xform>,
        next: usize,
        lost: bool,
        snap: Vec<bool>,
        snapped: u8,
        blocks: Vec<bool>,
        turn: Option<[f32; 9]>,
    },
}

impl Tap {
    pub fn record() -> Self {
        Tap::Record { list: Vec::new(), keyed: 0 }
    }

    /// A replay giving the transforms `values`, every one blended.
    pub fn replay(values: Vec<Xform>) -> Self {
        Tap::Replay { values, next: 0, lost: false, snap: Vec::new(), snapped: 0, blocks: Vec::new(), turn: None }
    }

    /// A light vector command's words (three IEEE singles, view space), as
    /// read from the list: turned by a replay's `turn`, else unchanged.
    pub fn light(&mut self, w: &mut [u32]) {
        if let (Tap::Replay { turn: Some(r), .. }, [x, y, z]) = (self, w) {
            let v = [f32::from_bits(*x), f32::from_bits(*y), f32::from_bits(*z)];
            let o: [f32; 3] = std::array::from_fn(|i| r[i] * v[0] + r[3 + i] * v[1] + r[6 + i] * v[2]);
            [*x, *y, *z] = o.map(f32::to_bits);
        }
    }

    /// A transform command's words, as read from the list: noted, or
    /// replaced by the blended values.
    pub fn xform(&mut self, kind: Kind, w: &mut [u32]) {
        match self {
            Tap::Record { list, .. } => list.push(Xform::new(kind, w)),
            Tap::Replay { values, next, lost, snap, snapped, .. } => {
                match values.get(*next) {
                    Some(v) if !*lost && v.kind == kind => w.copy_from_slice(&v.words[..w.len()]),
                    _ => *lost = true,
                }
                if snap.get(*next).copied().unwrap_or(false) {
                    *snapped |= sets(kind);
                } else {
                    *snapped &= !sets(kind);
                }
                *next += 1;
            }
        }
    }

    /// An object (model at `oba`): the key of the transforms since the last.
    pub fn object(&mut self, oba: u32) {
        match self {
            Tap::Record { list, keyed } => {
                for x in &mut list[*keyed..] {
                    x.key = oba;
                }
                *keyed = list.len();
            }
            Tap::Replay { lost, snapped, blocks, .. } => blocks.push(*snapped == 0 && !*lost),
        }
    }

    /// A block of direct data (polygons given in view space): no motion
    /// known for it.
    pub fn direct(&mut self) {
        if let Tap::Replay { blocks, .. } = self {
            blocks.push(false);
        }
    }

    /// What a recording found.
    pub fn into_list(self) -> Vec<Xform> {
        match self {
            Tap::Record { list, .. } => list,
            Tap::Replay { values, .. } => values,
        }
    }
}

/// The native geometrizer as it was before a frame, to run the frame
/// again.
#[derive(Clone)]
pub enum Native {
    B(Box<crate::geo_native::Native>),
    C(Box<crate::geo_native_2c::Native>),
}

impl Native {
    fn write(&self, w: &mut state::Writer) {
        use state::State;
        match self {
            Native::B(n) => {
                (0u8, n.program.id()).save(w);
                n.save(w);
            }
            Native::C(n) => {
                (1u8, n.program.id()).save(w);
                n.save(w);
            }
        }
    }

    fn read(r: &mut state::Reader) -> Result<Native, String> {
        use state::State;
        let mut head = (0u8, 0u8);
        head.load(r).map_err(|e| e.to_string())?;
        let bad = || format!("a geometrizer program numbered {} of kind {} this build does not know", head.1, head.0);
        match head.0 {
            0 => {
                let mut n =
                    crate::geo_native::Native::blank(crate::geo_native::Program::from_id(head.1).ok_or_else(bad)?);
                n.load(r).map_err(|e| e.to_string())?;
                Ok(Native::B(Box::new(n)))
            }
            1 => {
                let mut n =
                    crate::geo_native_2c::Native::new(crate::geo_native_2c::Program::from_id(head.1).ok_or_else(bad)?);
                n.load(r).map_err(|e| e.to_string())?;
                Ok(Native::C(Box::new(n)))
            }
            _ => Err(bad()),
        }
    }
}

/// A display list's file starts with these four bytes, then a version
/// number (`u32`, little endian), then the zlib-compressed [`Frame`].
const DISPLAY_MAGIC: &[u8; 4] = b"RMDL";
const DISPLAY_VERSION: u32 = 1;

/// Everything an in-between of one game frame needs, apart from the
/// machine: the geometrizer's state before frame N, frame N's list (a copy
/// of buffer RAM), polygon memory as it was then, the matched transforms.
/// Shared (`Arc`) so a front end can draw in-betweens while the engine
/// runs the next frame.
pub struct Frame {
    /// Replays keep the low bits of z ([`Drawing::z_low`]).
    z_low: bool,
    native: Native,
    buffer: Vec<u8>,
    jumps: Vec<u32>,
    read_ptr: u32,
    latch: u32,
    poly: Arc<Vec<u32>>,
    rom: Arc<Vec<u32>>,
    /// Texture point RAM after frame N, to draw the in-betweens with.
    pub points: Vec<u16>,
    pub plan: Plan,
    /// The game frame (the engine's count) this is frame N of.
    pub frame: u64,
    /// The window the rasteriser had from the frame before, which a
    /// replay's stream is given as frame N's was (`geo::carry_window`).
    window: Option<[u32; 7]>,
    /// [`Frame::motion`], made on first use.
    motion: std::sync::OnceLock<Motion>,
}

/// What motion vectors need from a frame's plan: frame N's list posed
/// with frame N-1's transforms, which has frame N's stream's layout word
/// for word (the native geometrizers emit every polygon of every object,
/// whatever the transforms), so a vertex's previous view-space position is
/// at the same place in `s0` as its current one in the real stream.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    /// The frame's list posed with the frame before's transforms (and
    /// polygon RAM as the frame before left it); empty on a cut.
    pub s0: Vec<u32>,
    /// Per object block of the stream (each raster `0x1` command, in
    /// order): every transform in effect was matched and blended (not
    /// snapped to frame N's) with one that placed the same model
    /// ([`Plan::unknown`]), and its model data is frame N-1's
    /// ([`unsure_blocks`]), so its motion is known. Direct data: false.
    pub valid: Vec<bool>,
    /// A camera cut ([`Plan::cut`]): nothing to take motion from.
    pub cut: bool,
}

/// A frame's list run again: the raster stream, and the bits of z it drops
/// (`crate::raster::Sources::z_low`; empty where they aren't kept).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drawing {
    pub stream: Vec<u32>,
    pub z_low: Vec<u8>,
}

impl Frame {
    /// Whether replays keep the bits of z the stream drops: on for a frame
    /// of a machine that keeps them, off for one read from a file (which
    /// doesn't say) until this.
    pub fn set_z_low(&mut self, on: bool) {
        self.z_low = on;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        native: Native,
        buffer: Vec<u8>,
        jumps: Vec<u32>,
        read_ptr: u32,
        latch: u32,
        poly: Arc<Vec<u32>>,
        rom: Arc<Vec<u32>>,
        points: Vec<u16>,
        plan: Plan,
        frame: u64,
        window: Option<[u32; 7]>,
        z_low: bool,
    ) -> Self {
        Frame {
            z_low,
            native,
            buffer,
            jumps,
            read_ptr,
            latch,
            poly,
            rom,
            points,
            plan,
            frame,
            window,
            motion: Default::default(),
        }
    }

    /// The frame as a file (`display.bin` in a scene,
    /// docs/uplift-studio.md, "Scenes"): everything the native geometrizer
    /// needs to run frame N's list again with other transforms, and with
    /// no machine: its state before the frame, the list, polygon RAM, the
    /// polygon ROM (so the file holds game data: keep it under `out/`) and
    /// frame N's transforms (not the in-between's plan, and not the
    /// texture point RAM, which a capture holds).
    pub fn to_bytes(&self) -> Vec<u8> {
        use state::State;
        let mut w = state::Writer::default();
        self.native.write(&mut w);
        self.buffer.save(&mut w);
        self.jumps.save(&mut w);
        (self.read_ptr, self.latch, self.frame).save(&mut w);
        (*self.poly).save(&mut w);
        (*self.rom).save(&mut w);
        self.window.is_some().save(&mut w);
        self.window.unwrap_or_default().save(&mut w);
        let xs = self.plan.transforms();
        (xs.len() as u32).save(&mut w);
        for x in xs {
            (x.kind.id(), x.key).save(&mut w);
            x.words.save(&mut w);
        }
        let mut out = DISPLAY_MAGIC.to_vec();
        out.extend(DISPLAY_VERSION.to_le_bytes());
        out.extend(png::zlib::compress(&w.buf));
        out
    }

    /// A frame from [`Frame::to_bytes`]: it renders as the frame did
    /// ([`Frame::render_posed`]); it has no in-betweens.
    pub fn from_bytes(data: &[u8]) -> Result<Frame, String> {
        use state::State;
        if data.len() < 8 || &data[..4] != DISPLAY_MAGIC {
            return Err("not a display list file".into());
        }
        let version = u32::from_le_bytes(data[4..8].try_into().unwrap());
        if version != DISPLAY_VERSION {
            return Err(format!("display list version {version}, this build reads {DISPLAY_VERSION}"));
        }
        let raw = png::zlib::decompress(&data[8..])?;
        let mut r = state::Reader::new(&raw);
        let e = |e: state::Error| e.to_string();
        let native = Native::read(&mut r)?;
        let (mut buffer, mut jumps): (Vec<u8>, Vec<u32>) = Default::default();
        buffer.load(&mut r).map_err(e)?;
        jumps.load(&mut r).map_err(e)?;
        let mut ids = (0u32, 0u32, 0u64);
        ids.load(&mut r).map_err(e)?;
        let (mut poly, mut rom): (Vec<u32>, Vec<u32>) = Default::default();
        poly.load(&mut r).map_err(e)?;
        rom.load(&mut r).map_err(e)?;
        let (mut has_window, mut window) = (false, [0u32; 7]);
        has_window.load(&mut r).map_err(e)?;
        window.load(&mut r).map_err(e)?;
        let mut n = 0u32;
        n.load(&mut r).map_err(e)?;
        let mut xs = Vec::new();
        for _ in 0..n {
            let (mut head, mut words) = ((0u8, 0u32), [0u32; 12]);
            head.load(&mut r).map_err(e)?;
            words.load(&mut r).map_err(e)?;
            let kind = Kind::from_id(head.0).ok_or("a transform of an unknown kind")?;
            xs.push(Xform { kind, words, key: head.1 });
        }
        if !r.done() {
            return Err("display list has trailing data".into());
        }
        let plan = Plan::new(&[], xs);
        let window = has_window.then_some(window);
        Ok(Frame::new(
            native,
            buffer,
            jumps,
            ids.0,
            ids.1,
            Arc::new(poly),
            Arc::new(rom),
            Vec::new(),
            plan,
            ids.2,
            window,
            false,
        ))
    }

    /// The raster stream between frame N-1 and frame N at `t` (0 to 1),
    /// or None where it is frame N's own (`t` of 1 or more, a cut, nothing
    /// matched): draw the engine's stream then.
    pub fn render(&self, t: f32) -> Option<Drawing> {
        if t >= 1.0 || self.plan.still() {
            return None;
        }
        Some(self.render_values(self.plan.values(t)))
    }

    /// [`Frame::render`] with the in-between's lighting side channel
    /// (`crate::light::Frame`, numbered as frame N): the replay records it
    /// as the engine records a game frame's with `Engine::set_light` on,
    /// so smooth shading draws in-betweens at the level of the game
    /// frames around them, not from the stream alone.
    pub fn render_lit(&self, t: f32) -> Option<(Drawing, crate::light::Frame)> {
        if t >= 1.0 || self.plan.still() {
            return None;
        }
        let mut tap = crate::light::Tap::new();
        let (drawing, _) = self.replay(self.plan.values(t), Vec::new(), None, Some(&mut tap), None);
        Some((drawing, tap.finish(self.frame)))
    }

    /// Motion data for this frame ([`Motion`]): one replay at `t` = 0,
    /// with polygon RAM as frame N-1 left it, made on first use and kept.
    /// On a cut there is no replay (`s0` empty); when nothing matched the
    /// replay still runs, every block invalid.
    pub fn motion(&self) -> &Motion {
        self.motion.get_or_init(|| {
            if self.plan.cut {
                return Motion { cut: true, ..Default::default() };
            }
            let mut log = Vec::new();
            let (s0, mut valid) = self.replay(self.plan.values(0.0), self.plan.unknown(), Some(&mut log), None, None);
            for b in unsure_blocks(&log) {
                if let Some(v) = valid.get_mut(b) {
                    *v = false;
                }
            }
            Motion { s0: s0.stream, valid, cut: false }
        })
    }

    /// Frame N's list again with these transforms.
    pub(crate) fn render_values(&self, values: Vec<Xform>) -> Drawing {
        self.replay(values, Vec::new(), None, None, None).0
    }

    /// Frame N's list again with these transforms (photo mode's free
    /// camera, `crate::photo`: frame N's or an in-between's, moved into
    /// another view), its light vectors turned by `turn` (column by
    /// column); with `lit`, its lighting side channel too, numbered as
    /// frame N.
    pub fn render_posed(
        &self,
        values: Vec<Xform>,
        turn: Option<[f32; 9]>,
        lit: bool,
    ) -> (Drawing, Option<crate::light::Frame>) {
        let mut tap = lit.then(crate::light::Tap::new);
        let (drawing, _) = self.replay(values, Vec::new(), None, tap.as_mut(), turn);
        (drawing, tap.map(|t| t.finish(self.frame)))
    }

    /// Frame N's list again with these transforms (`snap`: those that are
    /// frame N's whatever `t`), and per object block whether all its
    /// transforms were blended. With `log`, polygon RAM is read as it was
    /// before frame N whatever the list writes, the accesses noted there;
    /// without, the list's writes are read back, as in frame N. `light`:
    /// record its lighting side channel. `turn`: turn the light vectors
    /// ([`Tap::light`]).
    fn replay(
        &self,
        values: Vec<Xform>,
        snap: Vec<bool>,
        log: Option<&mut Vec<Access>>,
        light: Option<&mut crate::light::Tap>,
        turn: Option<[f32; 9]>,
    ) -> (Drawing, Vec<bool>) {
        let mut native = self.native.clone();
        let (mut words, mut fed, mut out, mut latch) = (0, Vec::new(), Vec::new(), self.latch);
        let mut overlay = HashMap::new();
        let mut z_low = Vec::new();
        let mut tap = Tap::Replay { values, next: 0, lost: false, snap, snapped: 0, blocks: Vec::new(), turn };
        let mut list = crate::geo::ListDma::new(&self.buffer, &self.jumps, self.read_ptr, &mut words, &mut fed);
        let poly = match log {
            Some(log) => crate::geo::GeoExt::before(&self.poly, log, &self.rom),
            None => crate::geo::GeoExt::overlay(&self.poly, &mut overlay, &self.rom),
        };
        let mut io = crate::geo_native::Io {
            list: &mut list,
            poly,
            latch: &mut latch,
            out: &mut out,
            tap: Some(&mut tap),
            light,
            z_low: self.z_low.then_some(&mut z_low),
        };
        match &mut native {
            Native::B(n) => n.run_frame(&mut io),
            Native::C(n) => n.run_frame(&mut io),
        }
        crate::geo::drop_nops(&mut out, &mut z_low);
        crate::geo::carry_window(&mut out, &mut z_low, self.window);
        let Tap::Replay { blocks, .. } = tap else { unreachable!() };
        (Drawing { stream: out, z_low }, blocks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recording_keys_transforms_by_the_next_object() {
        let mut tap = Tap::record();
        tap.xform(Kind::Focus, &mut [1, 2]);
        tap.xform(Kind::Matrix, &mut [0; 12]);
        tap.object(0x80_1234);
        tap.object(0x80_5678);
        tap.xform(Kind::Translation, &mut [0; 3]);
        let list = tap.into_list();
        assert_eq!(list.iter().map(|x| x.key).collect::<Vec<_>>(), [0x80_1234, 0x80_1234, NO_KEY]);
        // A replay that meets a different command passes the rest through.
        let mut tap = Tap::replay(list);
        let mut w = [9, 9];
        tap.xform(Kind::Focus, &mut w);
        assert_eq!(w, [1, 2]);
        let mut w = [7; 3];
        tap.xform(Kind::Translation, &mut w);
        assert_eq!(w, [7; 3]);
    }

    /// Through the 2B native geometrizer: recording changes nothing, an
    /// in-between at t = 1 is the frame's own stream word for word, one at
    /// t = 0.5 has the object halfway, and polygon RAM writes in the list
    /// stay in the in-between's overlay.
    #[test]
    fn in_betweens_through_the_native_geometrizer() {
        use crate::geo_native::{Native as N2b, Program};
        let f = |v: f32| v.to_bits();
        let cmd = |fnc: u32| fnc << 23 | fnc << 8 | fnc;
        // P0, P1, a quad facing +z, the terminator.
        let mut rom = vec![f(0.0), f(0.0), f(0.0), f(1.0), f(0.0), f(0.0)];
        rom.extend([1 | 1 << 18 | 1 << 27, f(0.0), f(0.0), f(1.0)]);
        rom.extend([f(1.0), f(1.0), f(0.0), f(0.0), f(1.0), f(0.0)]);
        rom.push(0);
        let list = |x: f32| {
            let mut l = vec![cmd(0x0b)];
            l.extend([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, x, 0.0, 10.0].map(f));
            // A polygon RAM write, then the object.
            l.extend([cmd(0x09), f(2.0), f(3.0), cmd(0x05), 0x10, 1, 0xabcd]);
            l.extend([cmd(0x01), 0, 0, 0x80_0000, 0, cmd(0x0f)]);
            l.iter().flat_map(|w| w.to_le_bytes()).chain(std::iter::repeat(0)).take(0x2_0000).collect::<Vec<u8>>()
        };
        let rom = Arc::new(rom);
        let run = |n: &mut N2b, buffer: &[u8], tap: Option<&mut Tap>, ram: &mut Vec<u32>| {
            let (mut words, mut fed, mut out, mut latch) = (0, Vec::new(), Vec::new(), 0);
            let mut list = crate::geo::ListDma::new(buffer, &[], 0, &mut words, &mut fed);
            let mut io = crate::geo_native::Io {
                list: &mut list,
                poly: crate::geo::GeoExt::new(ram, &rom),
                latch: &mut latch,
                out: &mut out,
                tap,
                light: None,
                z_low: None,
            };
            n.run_frame(&mut io);
            out.retain(|&w| w != crate::geo::RASTER_NOP);
            out
        };
        let mut ram = vec![0; 0x1_0000];
        let mut n = N2b::new(Program::Shared2B, 0x7378_842e);
        run(&mut n, &list(0.0), None, &mut ram);
        let mut tap = Tap::record();
        run(&mut n, &list(0.0), Some(&mut tap), &mut ram);
        let prev = tap.into_list();
        assert_eq!(prev.len(), 2);
        assert_eq!((prev[1].kind, prev[1].key), (Kind::Focus, 0x80_0000), "keyed by the next object");
        let (before, poly) = (n.clone(), Arc::new(vec![0; 0x1_0000]));
        let mut plain = n.clone();
        let mut tap = Tap::record();
        let real = run(&mut n, &list(2.0), Some(&mut tap), &mut ram);
        assert_eq!(real, run(&mut plain, &list(2.0), None, &mut vec![0; 0x1_0000]), "recording changes nothing");
        let plan = Plan::new(&prev, tap.into_list());
        assert_eq!(plan.matched, 2);
        let native = Native::B(Box::new(before));
        let frame = Frame::new(
            native,
            list(2.0),
            Vec::new(),
            0,
            0,
            poly.clone(),
            rom.clone(),
            Vec::new(),
            plan,
            3,
            None,
            false,
        );
        assert_eq!(frame.render_values(frame.plan.values(1.0)).stream, real);
        assert!(frame.render(1.0).is_none());
        let mid = frame.render(0.5).unwrap();
        assert_eq!(mid.stream.len(), real.len());
        // P0 at the translation, x times fx: 2 · 1 halfway, 2 · 2 in frame N.
        assert_eq!(mid.stream[3], f(2.0) >> 8);
        assert_eq!(real[3], f(4.0) >> 8);
        // With its lighting side channel: the same stream, one block with
        // its face (the stream's one object block; no window here, so
        // nothing to check its lumas against).
        let (lit, side) = frame.render_lit(0.5).unwrap();
        assert_eq!(lit, mid);
        assert_eq!((side.frame, side.blocks.len(), side.faces.len()), (3, 1, 1));
        assert_eq!(side.faces[0].n, [0.0, 0.0, 1.0]);
        assert_eq!(crate::light::self_check(&lit.stream, &side).stats.misaligned_frames, 0);
        assert!(frame.render_lit(1.0).is_none());
        assert!(poly.iter().all(|&w| w == 0), "polygon RAM untouched");
        assert_eq!(ram[0x10], 0xabcd, "the real frame's write");
        // Through its file (a scene's `display.bin`): the same frame, from
        // the game's view and from another camera, byte for byte.
        let bytes = frame.to_bytes();
        let again = Frame::from_bytes(&bytes).unwrap();
        assert_eq!((again.frame, again.plan.transforms().len()), (3, 2));
        assert_eq!(again.render_values(again.plan.values(1.0)).stream, real);
        let cam = crate::photo::Camera { eye: [1.0, 0.5, 2.0], yaw: 0.4, pitch: -0.2, roll: 0.1, zoom: 1.5 };
        let (a, la) = crate::photo::render(&frame, &cam, 1.0, true);
        let (b, lb) = crate::photo::render(&again, &cam, 1.0, true);
        assert_ne!(a.stream, real, "the camera moved something");
        assert_eq!(a, b);
        assert_eq!(la.unwrap().to_words(), lb.unwrap().to_words());
        assert_eq!(again.to_bytes(), bytes, "writing it again changes nothing");
        // Not a display list, a version this build does not read, cut short.
        assert!(Frame::from_bytes(b"nope").is_err());
        let mut newer = bytes.clone();
        newer[4] = 99;
        assert!(Frame::from_bytes(&newer).err().unwrap().contains("version 99"));
        assert!(Frame::from_bytes(&bytes[..bytes.len() / 2]).is_err());
    }

    /// A 2C geometrizer's frame (and a window) goes through the file too.
    #[test]
    fn a_2c_display_list_round_trips() {
        use crate::geo_native_2c::{Native as N2c, Program};
        let cur = vec![
            Xform { key: 7, ..Xform::new(Kind::Matrix2, &[1.0f32; 12].map(f32::to_bits)) },
            Xform::new(Kind::Focus, &[100.0f32.to_bits(), 120.0f32.to_bits()]),
        ];
        let frame = Frame::new(
            Native::C(Box::new(N2c::new(Program::TopSkater))),
            vec![1, 2, 3, 4],
            vec![4],
            8,
            9,
            Arc::new(vec![5, 6]),
            Arc::new(vec![7, 8, 9]),
            Vec::new(),
            Plan::new(&[], cur.clone()),
            12,
            Some([1, 2, 3, 4, 5, 6, 7]),
            false,
        );
        let bytes = frame.to_bytes();
        let again = Frame::from_bytes(&bytes).unwrap();
        assert_eq!(again.plan.transforms(), &cur[..]);
        assert_eq!((again.frame, again.window), (12, Some([1, 2, 3, 4, 5, 6, 7])));
        assert!(matches!(&again.native, Native::C(n) if n.program == Program::TopSkater));
        assert_eq!(again.to_bytes(), bytes);
    }

    #[test]
    fn unsure_blocks_read_words_written_twice_or_late() {
        use Access::*;
        // Block 0 reads a word written once before (sure) and one never
        // written; block 1 reads a word written again later; block 2 one
        // written after it is read; block 3 reads after the second write.
        let log = [
            Write(1),
            Write(2),
            Block,
            Read(1),
            Read(9),
            Block,
            Read(2),
            Read(3),
            Write(3),
            Write(2),
            Block,
            Read(1),
            Block,
            Read(2),
        ];
        assert_eq!(unsure_blocks(&log), [1, 3]);
        assert!(unsure_blocks(&[Block, Read(1), Block, Read(1)]).is_empty(), "no writes: nothing to doubt");
    }

    /// A model the list writes into polygon RAM every frame (`lastbrnx`'s
    /// fighters), its vertices moved under the same transform: the motion
    /// replay draws frame N-1's model with frame N-1's transform, word for
    /// word frame N-1's block, while the in-between at t = 0 still draws
    /// frame N's model. Drawn before the list writes it, or written
    /// twice, it gets no motion data.
    #[test]
    fn motion_of_a_model_the_list_rewrites() {
        use crate::geo_native::{Native as N2b, Program};
        let f = |v: f32| v.to_bits();
        let cmd = |fnc: u32| fnc << 23 | fnc << 8 | fnc;
        // P0, P1 (its x given), a double-sided quad facing +z, the
        // terminator: 17 words at polygon RAM 0x100.
        let model = |x: f32| {
            let mut m = vec![f(0.0), f(0.0), f(0.0), f(x), f(0.0), f(0.0)];
            m.extend([1 | 1 << 8 | 1 << 17 | 1 << 18 | 1 << 27, f(0.0), f(0.0), f(1.0)]);
            m.extend([f(1.0), f(1.0), f(0.0), f(0.0), f(1.0), f(0.0)]);
            m.push(0);
            m
        };
        let write = |x: f32| {
            let mut l = vec![cmd(0x05), 0x100, 17];
            l.extend(model(x));
            l
        };
        // The model written with each x of `before`, drawn at translation
        // `tx`, then written with each of `after`.
        let list = |before: &[f32], tx: f32, after: &[f32]| {
            let mut l = vec![cmd(0x09), f(2.0), f(3.0)];
            l.extend(before.iter().flat_map(|&x| write(x)));
            l.push(cmd(0x0b));
            l.extend([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, tx, 0.0, 10.0].map(f));
            l.extend([cmd(0x01), 0, 0, 0x100, 0]);
            l.extend(after.iter().flat_map(|&x| write(x)));
            l.push(cmd(0x0f));
            l.iter().flat_map(|w| w.to_le_bytes()).chain(std::iter::repeat(0)).take(0x2_0000).collect::<Vec<u8>>()
        };
        let rom = Arc::new(vec![0]);
        let run = |n: &mut N2b, buffer: &[u8], tap: &mut Tap, ram: &mut Vec<u32>| {
            let (mut words, mut fed, mut out, mut latch) = (0, Vec::new(), Vec::new(), 0);
            let mut list = crate::geo::ListDma::new(buffer, &[], 0, &mut words, &mut fed);
            let mut io = crate::geo_native::Io {
                list: &mut list,
                poly: crate::geo::GeoExt::new(ram, &rom),
                latch: &mut latch,
                out: &mut out,
                tap: Some(tap),
                light: None,
                z_low: None,
            };
            n.run_frame(&mut io);
            out.retain(|&w| w != crate::geo::RASTER_NOP);
            out
        };
        // Frames N-1 and N with these lists (before them, the model holds
        // P1 at x = 9): frame N-1's stream, frame N's, its smooth frame.
        let frames = |prev: &[u8], now: &[u8]| {
            let (mut n, mut ram) = (N2b::new(Program::Shared2B, 0x7378_842e), vec![0; 0x1_0000]);
            ram[0x100..0x111].copy_from_slice(&model(9.0));
            // A frame first, as in `motion_through_the_native_geometrizer`.
            let empty: Vec<u8> =
                cmd(0x0f).to_le_bytes().into_iter().chain(std::iter::repeat(0)).take(0x2_0000).collect();
            run(&mut n, &empty, &mut Tap::record(), &mut ram);
            let mut tap = Tap::record();
            let prev_stream = run(&mut n, prev, &mut tap, &mut ram);
            let prev = tap.into_list();
            let (before, poly) = (n.clone(), Arc::new(ram.clone()));
            let mut tap = Tap::record();
            let real = run(&mut n, now, &mut tap, &mut ram);
            let plan = Plan::new(&prev, tap.into_list());
            let native = Native::B(Box::new(before));
            let frame =
                Frame::new(native, now.to_vec(), Vec::new(), 0, 0, poly, rom.clone(), vec![], plan, 3, None, false);
            (prev_stream, real, frame)
        };
        // P1 moves from x = 1 to x = 2 in the model, the object from 0 to
        // 0.5: frame N-1's block exactly, valid.
        let (prev_stream, real, frame) = frames(&list(&[1.0], 0.0, &[]), &list(&[2.0], 0.5, &[]));
        let m = frame.motion();
        assert_eq!(m.valid, [true]);
        assert_eq!(m.s0, prev_stream);
        assert_ne!(real, prev_stream);
        // The in-between at t = 0 keeps frame N's model (P1 at 2 + 0 = 2,
        // times fx 2), as before.
        let t0 = frame.render_values(frame.plan.values(0.0));
        assert_eq!(t0.stream[6], f(4.0) >> 8);
        assert_eq!(m.s0[6], f(2.0) >> 8);
        // Written after it is drawn (the next frame's model), or twice:
        // no motion data.
        let (_, _, frame) = frames(&list(&[], 0.0, &[1.0]), &list(&[], 0.5, &[2.0]));
        assert_eq!(frame.motion().valid, [false]);
        let (_, _, frame) = frames(&list(&[5.0, 1.0], 0.0, &[]), &list(&[5.0, 2.0], 0.5, &[]));
        assert_eq!(frame.motion().valid, [false]);
    }

    /// Motion data through the 2B native geometrizer: the replay at t = 0
    /// has the real stream's layout, frame N-1's pose, and a validity entry
    /// per object block of the stream (objects whose transforms all
    /// blended, not new ones or direct data); a cut has none.
    #[test]
    fn motion_through_the_native_geometrizer() {
        use crate::geo_native::{Native as N2b, Program};
        let f = |v: f32| v.to_bits();
        let cmd = |fnc: u32| fnc << 23 | fnc << 8 | fnc;
        // Two copies of a model: P0, P1, a double-sided quad facing +z, the
        // terminator.
        let mut rom = Vec::new();
        for _ in 0..2 {
            rom.extend([f(0.0), f(0.0), f(0.0), f(1.0), f(0.0), f(0.0)]);
            rom.extend([1 | 1 << 8 | 1 << 17 | 1 << 18 | 1 << 27, f(0.0), f(0.0), f(1.0)]);
            rom.extend([f(1.0), f(1.0), f(0.0), f(0.0), f(1.0), f(0.0)]);
            rom.push(0);
        }
        let (a, b) = (0x80_0000, 0x80_0000 + 17);
        // Objects as (x, model), then direct data (a triangle).
        let list = |fx: f32, objects: &[(f32, u32)]| {
            let mut l = vec![cmd(0x09), f(fx), f(3.0)];
            for &(x, oba) in objects {
                l.push(cmd(0x0b));
                l.extend([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, x, 0.0, 10.0].map(f));
                l.extend([cmd(0x01), 0, 0, oba, 0]);
            }
            l.extend([cmd(0x02), 0, 0]);
            l.extend([0.0, 0.0, 10.0, 1.0, 0.0, 10.0].map(f));
            l.extend([2 | 1 << 8, 0, 0, f(1.0), f(1.0), f(10.0), 0, cmd(0x0f)]);
            l.iter().flat_map(|w| w.to_le_bytes()).chain(std::iter::repeat(0)).take(0x2_0000).collect::<Vec<u8>>()
        };
        let rom = Arc::new(rom);
        let run = |n: &mut N2b, buffer: &[u8], tap: &mut Tap| {
            let (mut words, mut fed, mut out, mut latch) = (0, Vec::new(), Vec::new(), 0);
            let mut ram = vec![0; 0x1_0000];
            let mut list = crate::geo::ListDma::new(buffer, &[], 0, &mut words, &mut fed);
            let mut io = crate::geo_native::Io {
                list: &mut list,
                poly: crate::geo::GeoExt::new(&mut ram, &rom),
                latch: &mut latch,
                out: &mut out,
                tap: Some(tap),
                light: None,
                z_low: None,
            };
            n.run_frame(&mut io);
            out.retain(|&w| w != crate::geo::RASTER_NOP);
            out
        };
        // Frame N-1 draws model a at x = 0; frame N at x = 2, and model b
        // (new: nothing to match) far away.
        let frames = |fx_now: f32| {
            let mut n = N2b::new(Program::Shared2B, 0x7378_842e);
            run(&mut n, &list(2.0, &[]), &mut Tap::record());
            let mut tap = Tap::record();
            let prev_stream = run(&mut n, &list(2.0, &[(0.0, a)]), &mut tap);
            let prev = tap.into_list();
            let before = n.clone();
            let mut tap = Tap::record();
            let now = list(fx_now, &[(2.0, a), (500.0, b)]);
            let real = run(&mut n, &now, &mut tap);
            let plan = Plan::new(&prev, tap.into_list());
            let poly = Arc::new(vec![0; 0x1_0000]);
            let frame = Frame::new(
                Native::B(Box::new(before)),
                now,
                Vec::new(),
                0,
                0,
                poly,
                rom.clone(),
                vec![],
                plan,
                3,
                None,
                false,
            );
            (prev_stream, real, frame)
        };
        let (prev_stream, real, frame) = frames(2.0);
        assert!(!frame.plan.cut);
        let m = frame.motion();
        assert!(!m.cut);
        assert_eq!(m.s0.len(), real.len(), "the real stream's layout");
        let blocks = real.iter().filter(|&&w| w >> 24 == 0xff && w & 0xf == 1).count();
        assert_eq!(blocks, 3);
        assert_eq!(m.valid, [true, false, false]);
        assert!(std::ptr::eq(m, frame.motion()), "made once");
        // Model a's block is frame N-1's, word for word.
        let block = |s: &[u32]| s.iter().position(|&w| w >> 24 == 0xff && w & 0xf == 1).unwrap();
        let (i, j) = (block(&m.s0), block(&prev_stream));
        assert_eq!(m.s0[i..i + 16], prev_stream[j..j + 16]);
        assert_ne!(real[i..i + 16], prev_stream[j..j + 16]);
        // Through raster::build_motion: polygon for polygon.
        let palette = vec![0u8; 0x1_c000];
        let src = crate::raster::Sources {
            z_low: &[],
            texture_rom: &[],
            texture_point_ram: &[],
            render_ram: &[],
            palette: &palette,
            xoff: 0.0,
            yoff: 0.0,
        };
        // A window first, as the games send.
        let window = [0xff00_0003, 0, 0x1ef17f, 0xf80c0, 0xf80c0, 0xf80c0, 0xf80c0];
        let with_window = |s: &[u32]| window.iter().chain(s).copied().collect::<Vec<u32>>();
        let (s0, s1) = (with_window(&m.s0), with_window(&real));
        let mi = crate::raster::MotionIn { s0: &s0, s1: &s1, tp: 0.0, valid: &m.valid, prev_centres: &[] };
        let (polys, _) = crate::raster::build_motion(&s1, &src, Some(&mi));
        assert_eq!(polys.iter().map(|p| !p.prev.is_empty()).collect::<Vec<_>>(), [true, false, false]);
        // A zoom: a cut, no replay.
        let (_, _, frame) = frames(4.0);
        assert!(frame.plan.cut);
        let m = frame.motion();
        assert!(m.cut && m.s0.is_empty() && m.valid.is_empty());
    }
}
