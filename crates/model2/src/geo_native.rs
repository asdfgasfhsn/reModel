//! A native geometrizer: the display-list program that the 2B games
//! upload to their geometrizer SHARC (`overrevb`, `sgt24h`, `dynabb97`,
//! `doa`, `schamp`, and earlier versions of it: `indy500` and `fvipers`,
//! and before that `vstriker`, `lastbrnx`'s extension of it, and the
//! version `zerogun` and `pltkids` share),
//! implemented in Rust from its behaviour
//! (docs/hw/geometrizer-2b.md). It takes the same inputs as the SHARC (the
//! list from buffer RAM, the polygon memory, its own state from earlier
//! commands) and gives the same rasteriser stream, word for word: every
//! floating-point step is the SHARC's, in the program's order, through the
//! `adsp2106x` crate's arithmetic (32-bit results rounded toward zero, as
//! the program sets MODE1).
//!
//! It is picked by the code the game uploads ([`recognise`]: the
//! compiled-code hash the recompiler names that program's crate by),
//! never by game, and only on request (`GeoMode`, `--geo native`).
//!
//! Its state is kept where the program keeps it: the words of the SHARC's
//! data memory (block 1, `0x30000` up) and the few program-memory words it
//! uses as data, so a SHARC's state can be taken over ([`Native::import`])
//! and handed back ([`Native::export`]).

use crate::geo::{GeoExt, ListDma, LIST_END};
use crate::light::{Base, Block, Material};
use crate::smooth::Kind;
use adsp2106x::float::{self, Flags, Mode, Select, ToInt};
use mb86235::cpu::External;

/// The program's MODE1 arithmetic: RND32 and TRUNC (with ALUSAT for
/// integers).
const M: Mode = Mode { trunc: true, rnd32: true };

/// The value the boot writes to MSGR7 to switch the command check off.
const NO_CHECK_KEY: u32 = 0x7378_842e;

/// Data memory words (offsets from `0x30000`) the program keeps its state in.
const TRANSLATION: usize = 0x20;
const MATRIX: usize = 0x23;
const FOCUS: usize = 0x2c;
const MODE_WORD: usize = 0x2e;
const LOD: usize = 0x2f;
const LIGHT: usize = 0x30;
/// The last fast-RAM polygon's attribute bits (reset each frame).
const LAST_ATTR: usize = 0x33;
/// Set by the test command (fn 0x0E), cleared by object data.
const TESTED: usize = 0x34;
/// A quad's second vertex as read (computed-normal modes).
const PB_RAW: usize = 0x38;
/// The rotated normal (given-normal modes), or a ring of three
/// transformed vertices (computed-normal modes).
const RING: usize = 0x40;
/// Lighting parameters (4 words each) and distance coefficients.
const PARAMS: usize = 0x60;
const COEF: usize = 0xe0;
/// Program-memory data words, from [`Program::pm_base`]: the first
/// previous-edge vertex of the computed-normal modes is at `+0x10`.
const PM_WORDS: usize = 0x800;
/// `lastbrnx`'s texture-point ring (words `0x30050-0x30057`): where the
/// ring starts and its end for the flush; the ring's read pointer (in
/// words), start and write pointer for the next flush (a flush's start and
/// end addresses in texture point RAM); and the recording flag.
const RING_BASE: usize = 0x50;
const RING_READ: usize = 0x51;
const RING_FLAG: usize = 0x57;
const P0: usize = 0x10;

/// Data memory block 1 seen as 32-bit words: `0x28000-0x3FFFF`, the second
/// half aliasing the first as on the ADSP-21062.
const DM_WORDS: usize = 0x8000;

/// External bus addresses (as the SHARC program sees them, `model2b.md`).
const LIST_FIFO: u32 = 0x40_0000;
const RASTER_FIFO: u32 = 0x41_0000;
const POLY_RAM_WRITE: u32 = 0x42_0000;
const POLY_ADDRESS: u32 = 0x43_0000;
const POLY_DATA: u32 = 0x43_0001;

/// Most polygons an object may have when its count is 0 ("until the
/// terminator"): far more than the SHARC gets through in a frame's
/// instruction budget, so only a model without a terminator reaches it.
const MAX_POLYGONS: u64 = 1 << 20;
/// Most words a data loop may move (see [`Native::unbounded`]).
const MAX_LOOP: u64 = 1 << 22;

/// A program this module implements, by `adsp2106x::cpu::code_hash` of the
/// code that static discovery finds in the uploaded image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    /// The geometrizer code `overrevb`, `sgt24h`, `dynabb97`, `doa` and
    /// `schamp` upload (identical up to the end of its code).
    Shared2B,
    /// `indy500`'s and `fvipers`' code, an earlier version of the same
    /// program: it differs only in scaling the first vertex's y by the x
    /// focal length in the computed-normal modes, and in what it sends at
    /// a frame's start (which the rasteriser never sees).
    Indy500,
    /// `vstriker`'s code, earlier still: `indy500`'s without the repeated
    /// stores (which change nothing), and with its program-memory data
    /// words at `0x20C00` (just past its shorter code).
    Vstriker,
    /// `lastbrnx`'s: the shared program with a table of 32 commands whose
    /// fn 0x1A-0x1C are its own, the 2D texture-point ring buffer
    /// ([`Native::ring_flag`], [`Native::ring_flush`]), in place of the
    /// aliases of 0x0A-0x0C. Its fn 0x1B (a clipped polygon's points into
    /// the ring) isn't implemented: no run of the game sends it.
    Lastbrnx,
    /// `zerogun`'s and `pltkids`': `vstriker`'s program scheduled more
    /// loosely (NOPs between its words), with its program-memory data words
    /// at `0x22000`, objects' texture addresses sent unmasked, a zero word
    /// after each polygon block, and the fast-RAM code's fault in the computed-normal modes' triangles
    /// ([`Program::splits_edge`]) in the polygon memory code too.
    Zerogun,
}

impl Program {
    /// Where the program keeps its program-memory data words.
    pub fn pm_base(self) -> u32 {
        match self {
            Program::Vstriker => 0x2_0c00,
            Program::Zerogun => 0x2_2000,
            Program::Shared2B | Program::Indy500 | Program::Lastbrnx => 0x2_1000,
        }
    }

    /// In the computed-normal modes the first vertex's y is scaled by the
    /// x focal length (a bug the later version fixes).
    fn y0_by_fx(self) -> bool {
        matches!(self, Program::Indy500 | Program::Vstriker | Program::Zerogun)
    }

    /// The bits of an object's or direct data's texture point and header
    /// addresses that are sent.
    fn address_mask(self) -> u32 {
        if self == Program::Zerogun {
            u32::MAX
        } else {
            0xff_ffff
        }
    }

    /// A zero word is sent after each polygon block.
    fn ends_blocks(self) -> bool {
        self == Program::Zerogun
    }

    /// In the computed-normal modes a triangle with link type 0 or 2 moves
    /// only x of the next edge's first vertex, the other moves past a jump
    /// that isn't delayed: every version's fast-RAM code (`fast`), and
    /// `zerogun`'s polygon memory code.
    fn splits_edge(self, fast: bool) -> bool {
        fast || self == Program::Zerogun
    }
}

/// Code hashes of the programs implemented here.
pub const PROGRAMS: &[(u64, Program)] = &[
    (0x1539_3321_f266_b9cf, Program::Shared2B),
    (0x1ee9_9ebc_8a45_8237, Program::Indy500),
    (0x9b6f_b0e1_100b_f66e, Program::Vstriker),
    (0x9082_2719_cbee_82cd, Program::Lastbrnx),
    (0x8c50_2dff_b7ce_9a1e, Program::Zerogun),
];

/// The code hash a program image is recognised by: [`adsp2106x::cpu::code_hash`]
/// of the words [`adsp2106x::codegen::discover`] finds as code.
pub fn image_hash(image: &[u64]) -> u64 {
    let words: Vec<u32> = adsp2106x::codegen::discover(image).code.into_iter().collect();
    adsp2106x::cpu::code_hash(image, &words)
}

/// Words of program memory an upload fills (DMA channel 6's 12,288
/// halves): the program writes data words above them as it runs.
const UPLOAD_WORDS: usize = 0x1000;

/// The program an image holds (as `adsp2106x::cpu::program_image` reads
/// one, after the upload or later), if this module implements it. Only the
/// upload's words count, without trailing zeros, so the data the program
/// keeps above them doesn't change the answer.
pub fn recognise(image: &[u64]) -> Option<Program> {
    let mut image = &image[..image.len().min(UPLOAD_WORDS)];
    while let [rest @ .., 0] = image {
        image = rest;
    }
    let h = image_hash(image);
    PROGRAMS.iter().find(|p| p.0 == h).map(|p| p.1)
}

/// Why the native geometrizer stopped producing output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// A command word failed the command check: the program then loops
    /// forever (as the SHARC does) and draws nothing more.
    BadCommand(u32),
    /// A command this model doesn't implement (code upload and call,
    /// fn 0x1D/0x1E), or a loop with no end.
    Unsupported(u32),
}

/// The native geometrizer's state (the program's own, see the module
/// comment) and diagnostics.
#[derive(Clone)]
pub struct Native {
    pub program: Program,
    dm: Vec<u32>,
    pm: [u32; PM_WORDS],
    /// Command words are checked (MSGR7 doesn't hold the key).
    check: bool,
    /// Frame handshakes the boot still waits for (two after an upload).
    boot_frames: u8,
    pub stop: Option<Stop>,
}

/// What a frame reads and writes: the list, polygon memory, the
/// rasteriser stream.
pub struct Io<'a, 'b> {
    pub list: &'a mut ListDma<'b>,
    pub poly: GeoExt<'a>,
    pub latch: &'a mut u32,
    pub out: &'a mut Vec<u32>,
    /// Smooth motion's hook (`crate::smooth`): the transforms a real frame
    /// sets are noted, an in-between's replaced. None: nothing happens.
    pub tap: Option<&'a mut crate::smooth::Tap>,
    /// Smooth shading's side channel (`crate::light`): each object block's
    /// facts and each polygon's normal and lighting, as the program used
    /// them. None: nothing is recorded (and nothing computed for it).
    pub light: Option<&'a mut crate::light::Tap>,
    /// The low 8 bits of each view-space z, which the stream's 24-bit
    /// floats drop, at the z word's place in `out` (2A only; the renderer
    /// sorts by them, `crate::raster::Sources::z_low`). None: not kept.
    pub z_low: Option<&'a mut Vec<u8>>,
}

impl Io<'_, '_> {
    /// A view-space z, a 32-bit float: the stream takes its upper 24 bits.
    #[inline]
    pub(crate) fn emit_z(&mut self, z: u32) {
        if let Some(low) = self.z_low.as_deref_mut() {
            low.resize(self.out.len(), 0);
            low.push(z as u8);
        }
        self.out.push(z >> 8);
    }
    /// A transform command's operands as read, before they are used.
    #[inline]
    pub(crate) fn xform(&mut self, kind: crate::smooth::Kind, w: &mut [u32]) {
        if let Some(t) = self.tap.as_deref_mut() {
            t.xform(kind, w);
        }
    }
    /// A light vector command's operands as read, before they are used
    /// (photo mode's free camera turns them, `crate::photo`).
    #[inline]
    pub(crate) fn light_dir(&mut self, w: &mut [u32]) {
        if let Some(t) = self.tap.as_deref_mut() {
            t.light(w);
        }
    }
    /// An object at model address `oba`.
    #[inline]
    pub(crate) fn object(&mut self, oba: u32) {
        if let Some(t) = self.tap.as_deref_mut() {
            t.object(oba);
            self.poly.block();
        }
    }
    /// A block of direct data (fn 2), which a replay notes as having no
    /// known motion.
    #[inline]
    pub(crate) fn direct(&mut self) {
        if let Some(t) = self.tap.as_deref_mut() {
            t.direct();
            self.poly.block();
        }
    }
    #[inline]
    pub(crate) fn rd(&mut self) -> u32 {
        self.list.next().unwrap_or(LIST_END)
    }
    #[inline]
    pub(crate) fn emit(&mut self, w: u32) {
        self.out.push(w);
    }
}

// The SHARC's arithmetic on 32-bit values (a register's bits 39-8).

#[inline(always)]
fn r40(v: u32) -> u64 {
    (v as u64) << 8
}
#[inline(always)]
fn r32(v: u64) -> u32 {
    (v >> 8) as u32
}
#[inline(always)]
fn mul(a: u32, b: u32) -> u32 {
    r32(float::mul(r40(a), r40(b), M).0)
}
/// A product and whether it is negative (the multiplier's MN).
#[inline(always)]
fn mul_neg(a: u32, b: u32) -> (u32, bool) {
    let (v, f) = float::mul(r40(a), r40(b), M);
    (r32(v), f.neg)
}
#[inline(always)]
fn add(a: u32, b: u32) -> u32 {
    r32(float::add(r40(a), r40(b), false, false, M).0)
}
#[inline(always)]
fn add_flags(a: u32, b: u32) -> (u32, Flags) {
    let (v, f) = float::add(r40(a), r40(b), false, false, M);
    (r32(v), f)
}
#[inline(always)]
fn sub(a: u32, b: u32) -> u32 {
    r32(float::add(r40(a), r40(b), true, false, M).0)
}
#[inline(always)]
fn abs(a: u32) -> u32 {
    r32(float::sign_op(r40(a), false, true, M).0)
}
/// `PASS`'s flags.
#[inline(always)]
fn pass_flags(a: u32) -> Flags {
    float::sign_op(r40(a), false, false, M).1
}
/// The `LT` condition after a float ALU operation with these flags.
#[inline(always)]
fn lt(f: Flags) -> bool {
    f.neg && !f.zero
}
#[inline(always)]
fn max(a: u32, b: u32) -> u32 {
    r32(float::select(Select::Max, r40(a), r40(b), M).0)
}
#[inline(always)]
fn rsqrts(a: u32) -> u32 {
    r32(float::rsqrts(r40(a), M).0)
}
/// `FIX` under TRUNC with ALUSAT: toward minus infinity, saturating; a NaN
/// gives all ones.
#[inline(always)]
fn fix(a: u32) -> u32 {
    match float::to_int(r40(a), 0, ToInt::Floor, true, M).0 {
        Ok(v) => v,
        Err(nan) => r32(nan),
    }
}
/// Integer `CLIP x BY y`.
#[inline(always)]
fn clip(x: u32, y: u32) -> u32 {
    let (x, ay) = (x as i32 as i64, (y as i32 as i64).abs());
    (if x.abs() < ay {
        x
    } else if x >= 0 {
        ay
    } else {
        -ay
    }) as u32
}
/// Integer add with ALUSAT.
#[inline(always)]
fn sat_add(a: u32, b: u32) -> u32 {
    (a as i32).saturating_add(b as i32) as u32
}

const HALF: u32 = 0x3f00_0000;
const THREE: u32 = 0x4040_0000;

/// Where an object's words come from: polygon memory through the address
/// latch (ROM from `0x800000`, polygon RAM below), or the SHARC's own
/// memory ("fast" polygon RAM, model addresses with bit 24 set).
#[derive(Clone, Copy)]
enum Source {
    Poly(u32),
    Internal(u32),
}

/// The transform, lights and constants an object is drawn with.
#[derive(Clone, Copy)]
struct Ctx {
    t: [u32; 3],
    m: [u32; 9],
    fx: u32,
    fy: u32,
    l: [u32; 3],
    lod: u32,
}

impl Ctx {
    /// Model to view space: the translation first, then x, y and z terms.
    #[inline(always)]
    fn xform(&self, p: [u32; 3]) -> [u32; 3] {
        let m = &self.m;
        let row = |t: u32, a: u32, b: u32, c: u32| add(add(add(t, mul(p[0], a)), mul(p[1], b)), mul(p[2], c));
        [row(self.t[0], m[0], m[3], m[6]), row(self.t[1], m[1], m[4], m[7]), row(self.t[2], m[2], m[5], m[8])]
    }

    /// A normal into view space (rotation only).
    #[inline(always)]
    fn rotate(&self, n: [u32; 3]) -> [u32; 3] {
        let m = &self.m;
        let row = |a: u32, b: u32, c: u32| add(add(mul(n[0], a), mul(n[1], b)), mul(n[2], c));
        [row(m[0], m[3], m[6]), row(m[1], m[4], m[7]), row(m[2], m[5], m[8])]
    }

    /// A transformed vertex as the rasteriser takes it: x and y times the
    /// focal lengths, z as it is, each a 24-bit float.
    #[inline(always)]
    fn emit(&self, io: &mut Io, v: [u32; 3]) {
        io.emit(mul(self.fx, v[0]) >> 8);
        io.emit(mul(self.fy, v[1]) >> 8);
        io.emit(v[2] >> 8);
    }
}

#[inline(always)]
fn dot(a: [u32; 3], b: [u32; 3]) -> u32 {
    add(add(mul(a[0], b[0]), mul(a[1], b[1])), mul(a[2], b[2]))
}

/// The diffuse factor: |n·L|, or 0 when the light and the eye are on
/// different sides of the polygon (computed as a difference of the product
/// with itself, as the program does).
#[inline(always)]
fn diffuse_term(dotl: u32, dotp: u32) -> u32 {
    let (p, neg) = mul_neg(dotl, dotp);
    if neg {
        sub(p, p)
    } else {
        abs(dotl)
    }
}

/// The specular term raised by the control value's bits (0: none; then
/// squared once for 2-3, twice for 4-6, three times from 7).
#[inline(always)]
fn specular_power(mut s: u32, control: u32) -> u32 {
    if control == 0 {
        s = sub(s, s);
    }
    if control >> 1 != 0 {
        s = mul(s, s);
    }
    if control >> 2 != 0 {
        s = mul(s, s);
    }
    if sat_add(control, 1) >> 3 != 0 {
        s = mul(s, s);
    }
    s
}

/// For the side channel: how many times [`specular_power`] squares the
/// term for `control` ([`Material::NO_SPEC`]: no term; control 0 makes it
/// zero).
fn light_squarings(specular: bool, control: u32) -> u32 {
    if !specular || control == 0 {
        return Material::NO_SPEC;
    }
    (control >> 1 != 0) as u32 + (control >> 2 != 0) as u32 + (sat_add(control, 1) >> 3 != 0) as u32
}

impl Program {
    /// A number for this program in saved display lists (`smooth::Frame::to_bytes`).
    pub fn id(self) -> u8 {
        match self {
            Program::Shared2B => 0,
            Program::Indy500 => 1,
            Program::Vstriker => 2,
            Program::Lastbrnx => 3,
            Program::Zerogun => 4,
        }
    }

    pub fn from_id(id: u8) -> Option<Self> {
        [Program::Shared2B, Program::Indy500, Program::Vstriker, Program::Lastbrnx, Program::Zerogun]
            .into_iter()
            .find(|p| p.id() == id)
    }
}

impl Native {
    /// The state after an upload of `program` that leaves `msgr7` in MSGR7.
    pub fn new(program: Program, msgr7: u32) -> Self {
        let mut dm = vec![0; DM_WORDS];
        dm[LAST_ATTR] = 0x3_0100;
        Native { program, dm, pm: [0; PM_WORDS], check: msgr7 != NO_CHECK_KEY, boot_frames: 2, stop: None }
    }

    /// A state to load a saved one into (`State::load`) for `program`.
    pub fn blank(program: Program) -> Self {
        Native::new(program, NO_CHECK_KEY)
    }

    /// Take over a SHARC's state between frames: its data words, and the
    /// boot handshakes still to come after `frames` frames since the upload.
    pub fn import(&mut self, s: &adsp2106x::cpu::Sharc, frames: u64) {
        for (i, w) in self.dm.iter_mut().enumerate() {
            *w = s.mem.read32(0x3_0000 + i as u32);
        }
        let base = self.program.pm_base();
        for (i, w) in self.pm.iter_mut().enumerate() {
            *w = (s.mem.read48(base + i as u32) >> 16) as u32;
        }
        self.check = s.iop.get(0xf).copied() != Some(NO_CHECK_KEY);
        self.boot_frames = 2u64.saturating_sub(frames) as u8;
        if matches!(self.stop, Some(Stop::Unsupported(_))) {
            self.stop = None;
        }
    }

    /// Write the state into a SHARC's memory, where the program keeps it.
    pub fn export(&self, s: &mut adsp2106x::cpu::Sharc) {
        for (i, &w) in self.dm.iter().enumerate() {
            s.mem.write32(0x3_0000 + i as u32, w);
        }
        for (i, &w) in self.pm.iter().enumerate() {
            let a = self.program.pm_base() + i as u32;
            let low = s.mem.read48(a) & 0xffff;
            s.mem.write48(a, (w as u64) << 16 | low);
        }
    }

    /// The data words the state is kept in (for comparing with a SHARC's).
    pub fn data(&self) -> (&[u32], &[u32]) {
        (&self.dm, &self.pm)
    }

    #[inline(always)]
    fn dm_index(addr: u32) -> Option<usize> {
        (0x2_8000..0x4_0000).contains(&addr).then_some((addr & 0x7fff) as usize)
    }

    /// A data-memory read of the program's: internal memory or the bus.
    fn read(&mut self, io: &mut Io, addr: u32) -> u32 {
        if let Some(i) = Self::dm_index(addr) {
            return self.dm[i];
        }
        match addr {
            LIST_FIFO => io.rd(),
            POLY_DATA => io.poly.read(*io.latch),
            _ => 0,
        }
    }

    /// A data-memory write of the program's.
    fn write(&mut self, io: &mut Io, addr: u32, v: u32) {
        if let Some(i) = Self::dm_index(addr) {
            self.dm[i] = v;
            return;
        }
        match addr {
            RASTER_FIFO => io.emit(v),
            POLY_RAM_WRITE..=0x42_ffff => io.poly.write(addr - POLY_RAM_WRITE, v),
            POLY_ADDRESS => *io.latch = v,
            // Program memory as data (block 0), the IOP registers and the
            // rest of the bus: nothing this model keeps.
            _ => {}
        }
    }

    /// A loop count as `LCNTR` takes it: 0 runs 2^32 times.
    fn count(n: u32) -> u64 {
        if n == 0 {
            1 << 32
        } else {
            n as u64
        }
    }

    /// A data loop far longer than the SHARC gets through in a frame (a
    /// count of 0 runs 2^32 times): stop here rather than spin.
    fn unbounded(&mut self, n: u64, fnc: u32) -> bool {
        if n > MAX_LOOP {
            self.stop = Some(Stop::Unsupported(fnc));
            return true;
        }
        false
    }

    /// One frame: the list from the read pointer until END (the SHARC's
    /// frame protocol: two handshakes after an upload, then a list a frame).
    pub fn run_frame(&mut self, io: &mut Io) {
        let mut first = false;
        if self.boot_frames > 0 {
            // The first frame passes one handshake; the second the other,
            // and then the list.
            self.boot_frames -= 1;
            if self.boot_frames > 0 {
                return;
            }
            self.dm[TESTED] = 0;
            first = true;
        }
        if self.stop.is_some() {
            return;
        }
        // `zerogun`'s resets it only where it starts over for a new frame.
        if !(first && self.program == Program::Zerogun) {
            self.dm[LAST_ATTR] = 0x3_0100;
        }
        loop {
            let w = io.rd();
            let fnc = (w >> 23) & 0x1f;
            if self.check && (fnc != w & 0x1f || fnc != (w >> 8) & 0x1f) {
                self.stop = Some(Stop::BadCommand(w));
                return;
            }
            let cmd = 0xff00_0000 | w >> 23;
            match fnc {
                0x00 => io.emit(cmd),
                0x01 | 0x11 => self.object(io, cmd),
                0x02 | 0x12 => self.direct(io, cmd),
                0x03 | 0x13 => {
                    io.emit(cmd);
                    for _ in 0..6 {
                        let v = io.rd();
                        io.emit((v & 0xfff) | (v & 0x0fff_0000) >> 4);
                    }
                }
                0x04 => {
                    io.emit(cmd);
                    let addr = io.rd();
                    io.emit(addr);
                    let n = io.rd();
                    io.emit(n);
                    let n = Self::count(n);
                    if self.unbounded(n, fnc) {
                        return;
                    }
                    for _ in 0..n {
                        let v = io.rd();
                        io.emit(v);
                    }
                }
                0x05 | 0x15 => {
                    let addr = io.rd();
                    let mut at = if addr & 1 << 24 != 0 {
                        addr.wrapping_add(0xff03_0100)
                    } else {
                        addr.wrapping_add(POLY_RAM_WRITE)
                    };
                    let n = Self::count(io.rd());
                    if self.unbounded(n, fnc) {
                        return;
                    }
                    for _ in 0..n {
                        let v = io.rd();
                        self.write(io, at, v);
                        at = at.wrapping_add(1);
                    }
                }
                0x06 => {
                    let index = io.rd();
                    let mut coef = 0x3_00e0u32.wrapping_add(index);
                    let mut param = 0x3_0060u32.wrapping_add(index << 2);
                    let n = Self::count(io.rd());
                    if self.unbounded(2 * n, fnc) {
                        return;
                    }
                    for _ in 0..n {
                        let v = io.rd();
                        let byte = |k: u32| ((v >> (8 * k)) & 0xff) as f32;
                        let c = io.rd();
                        // Diffuse, ambient, specular control (an integer),
                        // specular scale.
                        for x in [byte(0).to_bits(), byte(1).to_bits(), v >> 24, byte(2).to_bits()] {
                            self.write(io, param, x);
                            param = param.wrapping_add(1);
                        }
                        self.write(io, coef, c);
                        coef = coef.wrapping_add(1);
                    }
                }
                0x07 | 0x17 => self.dm[MODE_WORD] = io.rd(),
                0x08 | 0x18 => {
                    io.emit(cmd);
                    let v = io.rd();
                    io.emit(v >> 8);
                }
                0x09 | 0x19 => {
                    let mut f = [io.rd(), io.rd()];
                    io.xform(Kind::Focus, &mut f);
                    self.dm[FOCUS..FOCUS + 2].copy_from_slice(&f);
                }
                0x1a if self.program == Program::Lastbrnx => self.ring_flag(io),
                0x1b if self.program == Program::Lastbrnx => {
                    self.stop = Some(Stop::Unsupported(fnc));
                    return;
                }
                0x1c if self.program == Program::Lastbrnx => {
                    if self.ring_flush(io) {
                        return;
                    }
                }
                0x0a | 0x1a => {
                    let mut l = [io.rd(), io.rd(), io.rd()];
                    io.light_dir(&mut l);
                    for (k, &v) in l.iter().enumerate() {
                        self.dm[LIGHT + k] = v;
                        self.pm[8 + k] = v;
                    }
                }
                0x0b | 0x1b => {
                    let mut m: [u32; 12] = std::array::from_fn(|_| io.rd());
                    io.xform(Kind::Matrix, &mut m);
                    for (k, &v) in m.iter().enumerate() {
                        if k < 9 {
                            self.dm[MATRIX + k] = v;
                        } else {
                            self.dm[TRANSLATION + k - 9] = v;
                        }
                        if k < 3 {
                            self.pm[k] = v;
                        } else if k >= 9 {
                            self.pm[k - 6] = v;
                        }
                    }
                }
                0x0c | 0x1c => {
                    let mut t = [io.rd(), io.rd(), io.rd()];
                    io.xform(Kind::Translation, &mut t);
                    for (k, &v) in t.iter().enumerate() {
                        self.dm[TRANSLATION + k] = v;
                        self.pm[3 + k] = v;
                    }
                }
                0x0d => {
                    let mut addr = io.rd();
                    let n = Self::count(io.rd());
                    if self.unbounded(n, fnc) {
                        return;
                    }
                    for _ in 0..n {
                        let v = self.read(io, addr);
                        io.emit(v);
                        addr = addr.wrapping_add(1);
                    }
                }
                0x0e => {
                    if self.test(io) {
                        return;
                    }
                }
                0x0f | 0x1f => return,
                0x10 => {
                    io.rd();
                }
                0x14 => {
                    io.emit(cmd);
                    let addr = io.rd();
                    io.emit(addr);
                    let n = io.rd();
                    io.emit(n << 2);
                    let n = Self::count(n);
                    if self.unbounded(n, fnc) {
                        return;
                    }
                    for _ in 0..n {
                        let v = io.rd();
                        for k in 0..4 {
                            io.emit((v >> (8 * k)) & 0xff);
                        }
                    }
                }
                0x16 => self.dm[LOD] = io.rd(),
                // 0x1D uploads code into the program and calls it, 0x1E calls
                // uploaded code: not modelled.
                _ => {
                    self.stop = Some(Stop::Unsupported(fnc));
                    return;
                }
            }
        }
    }

    /// `lastbrnx`'s fn 0x1A: switch the ring's recording on (an operand
    /// other than 0; when it was off, the end for the flush is set to the
    /// ring's own) or off (the flush's read pointer and start go back to
    /// the ring's base).
    fn ring_flag(&mut self, io: &mut Io) {
        let on = io.rd();
        let was = self.dm[RING_FLAG];
        self.dm[RING_FLAG] = on;
        if on != 0 {
            if was == 0 {
                self.dm[0x56] = self.dm[0x55];
            }
        } else {
            self.dm[RING_READ] = self.dm[RING_BASE];
            self.dm[0x54] = self.dm[0x53];
        }
    }

    /// `lastbrnx`'s fn 0x1C: send what the ring holds (16-bit halves, the
    /// low half of each word first, from `2 * 0x30051` as a short-word
    /// address) to the rasteriser as a memory write, command 4, address
    /// `0x30054`'s old value and a count; then restart the ring at the
    /// operand's address. True if it can't finish.
    fn ring_flush(&mut self, io: &mut Io) -> bool {
        let from = self.dm[RING_READ];
        let start = self.dm[0x54];
        let n = (self.dm[0x56] as i32).saturating_sub(start as i32) as u32 >> 1;
        let at = from << 1;
        let addr = io.rd();
        let base = self.dm[RING_BASE];
        self.dm[0x53] = addr;
        self.dm[0x55] = addr;
        self.dm[0x54] = addr;
        self.dm[0x56] = addr;
        self.dm[RING_READ] = base;
        self.dm[0x52] = base;
        self.dm[RING_FLAG] = 0;
        self.dm[0x5b] = 0;
        let n = n << 1;
        if n == 0 {
            return false;
        }
        io.emit(0xff00_0004);
        io.emit(start);
        io.emit(n);
        let n = Self::count(n);
        if self.unbounded(n, 0x1c) {
            return true;
        }
        for k in 0..n as u32 {
            let a = at.wrapping_add(k);
            let word = Self::dm_index(a >> 1).map_or(0, |i| self.dm[i]);
            io.emit(if a & 1 != 0 { word >> 16 } else { word & 0xffff });
        }
        false
    }

    /// fn 0x0E, the board test: 32 words of a walking one, then blocks of
    /// polygon memory (address, count, checksum) to sum. Nothing is drawn;
    /// the blocks are kept in fast polygon RAM's place. True if it can't
    /// finish.
    fn test(&mut self, io: &mut Io) -> bool {
        for i in 0..32 {
            // A word that isn't the pattern calls a routine from the last
            // instructions of the loop, which on the SHARC tests the loop
            // end twice (UM §3.5.1.1): the count goes wrong, which this
            // model doesn't follow.
            if io.rd() != 1 << i {
                self.stop = Some(Stop::Unsupported(0x0e));
                return true;
            }
        }
        let n = io.rd();
        if n != 0 {
            let blocks = Self::count(n);
            if self.unbounded(3 * blocks, 0x0e) {
                return true;
            }
            let mut at = 0x3_0100u32;
            for _ in 0..3 * blocks {
                let v = io.rd();
                self.write(io, at, v);
                at = at.wrapping_add(1);
            }
            for k in 0..blocks {
                let base = 0x3_0100u32.wrapping_add(3 * k as u32);
                let mut addr = self.read(io, base);
                let words = Self::count(self.read(io, base.wrapping_add(1)));
                if words > MAX_LOOP {
                    self.stop = Some(Stop::Unsupported(0x0e));
                    return true;
                }
                // The sums only set FLAG outputs; the reads set the latch.
                for _ in 0..words {
                    *io.latch = addr;
                    addr = addr.wrapping_add(1);
                }
            }
        }
        self.dm[TESTED] = u32::MAX;
        false
    }

    /// fn 2, direct data: polygons given in view space, passed through
    /// with the raster command of object data.
    fn direct(&mut self, io: &mut Io, cmd: u32) {
        io.direct();
        if let Some(t) = io.light.as_deref_mut() {
            let l = [self.dm[LIGHT], self.dm[LIGHT + 1], self.dm[LIGHT + 2]];
            t.block(0, Block::DIRECT | Block::TRUNCATE, self.dm[FOCUS], self.dm[FOCUS + 1], l);
        }
        let tpa = io.rd();
        let tha = io.rd();
        io.emit(cmd.wrapping_sub(1));
        let mask = self.program.address_mask();
        io.emit(tpa & mask);
        io.emit(tha & mask);
        for _ in 0..6 {
            let v = io.rd();
            io.emit(v >> 8);
        }
        let mut attr = io.rd();
        loop {
            let a = attr & 0xff_ffff;
            let w: [u32; 5] = std::array::from_fn(|_| io.rd() >> 8);
            io.emit(a);
            io.emit(w[0]);
            io.emit(w[1]);
            io.emit(w[2]);
            io.emit(w[3]);
            io.emit(w[4]);
            if a & 1 != 0 {
                for _ in 0..3 {
                    let v = io.rd();
                    io.emit(v >> 8);
                }
            }
            attr = io.rd();
            if attr & 3 == 0 {
                break;
            }
        }
        if self.program.ends_blocks() {
            io.emit(0);
        }
    }

    #[inline(always)]
    fn word(&self, io: &mut Io, src: Source, k: u32) -> u32 {
        match src {
            Source::Poly(base) => io.poly.read(base.wrapping_add(k)),
            Source::Internal(base) => {
                let a = base.wrapping_add(k);
                Self::dm_index(a).map_or(0, |i| self.dm[i])
            }
        }
    }

    #[inline(always)]
    fn vertex(&self, io: &mut Io, src: Source, k: u32) -> [u32; 3] {
        [self.word(io, src, k), self.word(io, src, k + 1), self.word(io, src, k + 2)]
    }

    /// The lighting parameters for an attribute word: diffuse, ambient,
    /// specular control and scale, and the distance coefficient.
    #[inline(always)]
    fn params(&self, attr: u32) -> ([u32; 4], u32) {
        let p = PARAMS + ((attr >> 16) & 0x7c) as usize;
        ([self.dm[p], self.dm[p + 1], self.dm[p + 2], self.dm[p + 3]], self.dm[COEF + (attr >> 27) as usize])
    }

    /// fn 1, object data: a model from polygon memory, transformed, lit and
    /// sent as a polygon block (geometrizer.md §4.2).
    fn object(&mut self, io: &mut Io, cmd: u32) {
        self.dm[TESTED] = 0;
        let tpa = io.rd();
        let tha = io.rd();
        let oba = io.rd();
        let obc = io.rd();
        io.object(oba);
        io.emit(cmd);
        let mask = self.program.address_mask();
        io.emit(tpa & mask);
        io.emit(tha & mask);
        let src = if oba & 1 << 24 != 0 { Source::Internal(oba.wrapping_add(0xff03_0100)) } else { Source::Poly(oba) };
        let mode = self.dm[MODE_WORD];
        let c = Ctx {
            t: [self.dm[TRANSLATION], self.dm[TRANSLATION + 1], self.dm[TRANSLATION + 2]],
            m: std::array::from_fn(|k| self.dm[MATRIX + k]),
            fx: self.dm[FOCUS],
            fy: self.dm[FOCUS + 1],
            l: [self.dm[LIGHT], self.dm[LIGHT + 1], self.dm[LIGHT + 2]],
            lod: self.dm[LOD],
        };
        let polygons = if obc == 0 { MAX_POLYGONS } else { obc as u64 };
        let specular = mode & 1 != 0;
        if let Some(t) = io.light.as_deref_mut() {
            // Back faces lit, arithmetic rounding toward zero.
            let mut flags = Block::TRUNCATE;
            if mode & 2 != 0 {
                flags |= Block::COMPUTED;
            }
            if specular {
                flags |= Block::SPECULAR;
            }
            t.block(oba, flags, c.fx, c.fy, c.l);
        }
        let p0 = c.xform(self.vertex(io, src, 0));
        if self.program.y0_by_fx() && mode & 2 != 0 {
            Ctx { fy: c.fx, ..c }.emit(io, p0);
        } else {
            c.emit(io, p0);
        }
        let p1 = c.xform(self.vertex(io, src, 3));
        c.emit(io, p1);
        let (done, ahead) = if mode & 2 == 0 {
            (self.given_normals(io, &c, src, polygons, specular), 4)
        } else {
            self.pm[P0..P0 + 3].copy_from_slice(&p0);
            self.dm[RING..RING + 3].copy_from_slice(&p1);
            (self.computed_normals(io, &c, src, polygons, specular), 6)
        };
        // (The fast-RAM code of the given-normal modes sends none after a
        // terminator.)
        let fast = matches!(src, Source::Internal(_));
        if self.program.ends_blocks() && !(fast && mode & 2 == 0 && done < polygons) {
            io.emit(0);
        }
        // The program reads each polygon's first words while it finishes
        // the one before: the address latch is left a few words into the
        // polygon after the last one drawn.
        if let Source::Poly(oba) = src {
            *io.latch = oba.wrapping_add(6 + 10 * done as u32 + ahead);
        }
    }

    /// Mode bit 1 clear: each polygon's normal comes with it. Returns the
    /// number of polygons drawn.
    fn given_normals(&mut self, io: &mut Io, c: &Ctx, src: Source, polygons: u64, specular: bool) -> u64 {
        let fast = matches!(src, Source::Internal(_));
        let mut at = 6u32;
        for done in 0..polygons {
            let attr = self.word(io, src, at);
            if fast {
                self.dm[LAST_ATTR] = attr & 0x3_ffff;
            }
            if attr & 3 == 0 {
                return done;
            }
            io.emit(attr & 0x3_ffff);
            let n = c.rotate(self.vertex(io, src, at + 1));
            if !fast {
                self.dm[RING..RING + 3].copy_from_slice(&n);
            }
            let pa = c.xform(self.vertex(io, src, at + 4));
            let dotl = dot(n, c.l);
            let dotp = dot(n, pa);
            let back = if lt(pass_flags(dotp)) { 0x100 } else { 0 };
            let ([diffuse, ambient, control, scale], coef) = self.params(attr);
            if let Some(t) = io.light.as_deref_mut() {
                let sq = light_squarings(specular, control);
                t.face(n, false, back == 0, Base::Dotl, attr, [ambient, diffuse, scale], sq);
                // The diffuse factor follows the sign of n·L times n·P, not
                // the facing: edge-on (n·P = ±0) it is |n·L|.
                if ((dotl >> 31 != 0) == mul_neg(dotl, dotp).1) != (back == 0) {
                    t.flip_last();
                }
            }
            let mut lum = add(mul(diffuse_term(dotl, dotp), diffuse), ambient);
            if specular {
                let s = max(sub(mul(add(dotl, dotl), n[2]), c.l[2]), 0);
                lum = add(lum, mul(specular_power(s, control), scale));
            }
            let luma = sat_add(clip(fix(lum), 0xff), back) << 15;
            let dist = mul(mul(coef, abs(dotp)), c.lod);
            io.emit(luma);
            io.emit(dist >> 8);
            c.emit(io, pa);
            if attr & 1 != 0 {
                let pb = c.xform(self.vertex(io, src, at + 7));
                c.emit(io, pb);
            }
            at = at.wrapping_add(10);
        }
        // The fast-RAM code sends the polygon's last word from the loop's
        // last instruction and again after the loop: an object that ends
        // by its count, not a terminator, ends with that word twice.
        if fast {
            if let Some(&w) = io.out.last() {
                io.emit(w);
            }
        }
        polygons
    }

    /// Mode bit 1 set: each polygon's normal is computed from its new
    /// vertex and the previous edge (whose vertices the program tracks as
    /// the rasteriser links them, geometrizer.md §3.4), normalised with
    /// RSQRTS and two Newton steps. The normals in the model are skipped.
    /// Returns the number of polygons drawn.
    fn computed_normals(&mut self, io: &mut Io, c: &Ctx, src: Source, polygons: u64, specular: bool) -> u64 {
        // The ring of three vertices, by word: the new vertex goes at `r`,
        // the previous edge's second vertex is the three words before it.
        // The edge's first vertex is at program-memory word `q`.
        let fast = matches!(src, Source::Internal(_));
        let (mut r, mut q) = (3usize, P0);
        let ring = |k: usize| RING + k % 9;
        let mut at = 6u32;
        for done in 0..polygons {
            let attr = self.word(io, src, at);
            if attr & 3 == 0 {
                return done;
            }
            if q + 3 > PM_WORDS {
                self.stop = Some(Stop::Unsupported(0x01));
                return done;
            }
            let quad = attr & 1 != 0;
            io.emit(attr & 0x3_ffff);
            let pa = c.xform(self.vertex(io, src, at + 4));
            for (k, &v) in pa.iter().enumerate() {
                self.dm[ring(r + k)] = v;
            }
            let p1: [u32; 3] = std::array::from_fn(|k| self.dm[ring(r + 6 + k)]);
            let p0: [u32; 3] = [self.pm[q], self.pm[q + 1], self.pm[q + 2]];
            let a: [u32; 3] = std::array::from_fn(|k| sub(pa[k], p0[k]));
            let b: [u32; 3] = std::array::from_fn(|k| sub(p1[k], p0[k]));
            let cz = sub(mul(a[1], b[0]), mul(a[0], b[1]));
            let cy = sub(mul(a[0], b[2]), mul(a[2], b[0]));
            let cx = sub(mul(a[2], b[1]), mul(a[1], b[2]));
            let len2 = add(mul(cx, cx), add(mul(cz, cz), mul(cy, cy)));
            let mut y = rsqrts(len2);
            for _ in 0..2 {
                y = mul(mul(HALF, y), sub(THREE, mul(mul(y, y), len2)));
            }
            let n = [mul(cx, y), mul(cy, y), mul(cz, y)];
            let raw_pb = quad.then(|| self.vertex(io, src, at + 7));
            if let (Some(raw), false) = (raw_pb, fast) {
                self.dm[PB_RAW..PB_RAW + 3].copy_from_slice(&raw);
            }
            let dotl = dot(n, c.l);
            let e = [add(pa[0], 0), pa[1], add(pa[2], 0)];
            let (dotp, f) = add_flags(add(mul(n[0], e[0]), mul(n[1], e[1])), mul(n[2], e[2]));
            let back = if lt(f) { 0x100 } else { 0 };
            let ([diffuse, ambient, control, scale], coef) = self.params(attr);
            if let Some(t) = io.light.as_deref_mut() {
                let sq = light_squarings(specular, control);
                t.face(n, false, back == 0, Base::Dotl, attr, [ambient, diffuse, scale], sq);
                // The diffuse factor follows the sign of n·L times n·P, not
                // the facing: edge-on (n·P = ±0) it is |n·L|.
                if ((dotl >> 31 != 0) == mul_neg(dotl, dotp).1) != (back == 0) {
                    t.flip_last();
                }
            }
            let mut lum = add(mul(diffuse_term(dotl, dotp), diffuse), ambient);
            if specular {
                let s = max(sub(mul(n[2], add(dotl, dotl)), c.l[2]), 0);
                lum = add(mul(specular_power(s, control), scale), lum);
            }
            let luma = sat_add(clip(fix(lum), 0xff), back);
            let luma = if self.program == Program::Zerogun { luma << 15 } else { (luma << 23) >> 8 };
            let dist = mul(mul(coef, abs(dotp)), c.lod);
            io.emit(luma);
            io.emit(dist >> 8);
            c.emit(io, pa);
            if let Some(raw) = raw_pb {
                let pb = c.xform(raw);
                c.emit(io, pb);
                for (k, &v) in pb.iter().enumerate() {
                    self.dm[ring(r + 3 + k)] = v;
                }
            }
            // The next polygon's edge, by this one's link type.
            let link = (attr >> 8) & 3;
            let set_p0 = |s: &mut Self, from: usize, n: usize| {
                for k in 0..n {
                    s.pm[q + k] = s.dm[ring(from + k)];
                }
            };
            match (link, quad) {
                // (Pa, Pb): a triangle's Pb is its Pa.
                (0 | 2, true) => {
                    set_p0(self, r, 3);
                    r = (r + 6) % 9;
                }
                // The fast-RAM code leaves this case after moving only x
                // (its last two moves sit past a jump that isn't delayed):
                // the edge keeps the old y and z, and both pointers are
                // left one word on.
                (0 | 2, false) if self.program.splits_edge(fast) => {
                    set_p0(self, r, 1);
                    r = (r + 2) % 9;
                    q += 1;
                }
                (0 | 2, false) => {
                    set_p0(self, r, 3);
                    r = (r + 3) % 9;
                }
                // (P0 kept, Pa).
                (1, _) => r = (r + 3) % 9,
                // (Pb, P1 kept).
                (_, true) => set_p0(self, r + 3, 3),
                (_, false) => set_p0(self, r, 3),
            }
            at = at.wrapping_add(10);
        }
        polygons
    }
}

impl state::State for Native {
    fn save(&self, w: &mut state::Writer) {
        self.dm.save(w);
        self.pm.to_vec().save(w);
        self.check.save(w);
        self.boot_frames.save(w);
    }
    fn load(&mut self, r: &mut state::Reader) -> Result<(), state::Error> {
        self.dm.load(r)?;
        let mut pm = Vec::new();
        pm.load(r)?;
        self.pm.copy_from_slice(&pm);
        self.check.load(r)?;
        self.boot_frames.load(r)?;
        self.stop = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(v: f32) -> u32 {
        v.to_bits()
    }

    /// Run one frame of `list` (words) on `n` with polygon ROM `rom`.
    fn frame(n: &mut Native, list: &[u32], rom: &[u32]) -> Vec<u32> {
        let buffer: Vec<u8> =
            list.iter().flat_map(|w| w.to_le_bytes()).chain(std::iter::repeat(0)).take(0x2_0000).collect();
        let (mut words, mut fed, mut out, mut latch) = (0, Vec::new(), Vec::new(), 0);
        let mut ram = vec![0; 0x1_0000];
        let mut list = ListDma::new(&buffer, &[], 0, &mut words, &mut fed);
        let mut io = Io {
            list: &mut list,
            poly: GeoExt::new(&mut ram, rom),
            latch: &mut latch,
            out: &mut out,
            tap: None,
            light: None,
            z_low: None,
        };
        n.run_frame(&mut io);
        out
    }

    fn cmd(fnc: u32) -> u32 {
        fnc << 23 | fnc << 8 | fnc
    }

    /// [`frame`] with the lighting side channel's tap.
    fn frame_lit(n: &mut Native, list: &[u32], rom: &[u32]) -> (Vec<u32>, crate::light::Frame) {
        let buffer: Vec<u8> =
            list.iter().flat_map(|w| w.to_le_bytes()).chain(std::iter::repeat(0)).take(0x2_0000).collect();
        let (mut words, mut fed, mut out, mut latch) = (0, Vec::new(), Vec::new(), 0);
        let mut ram = vec![0; 0x1_0000];
        let mut list = ListDma::new(&buffer, &[], 0, &mut words, &mut fed);
        let mut tap = crate::light::Tap::new();
        let mut io = Io {
            list: &mut list,
            poly: GeoExt::new(&mut ram, rom),
            latch: &mut latch,
            out: &mut out,
            tap: None,
            light: Some(&mut tap),
            z_low: None,
        };
        n.run_frame(&mut io);
        (out, tap.finish(1))
    }

    /// The light hooks record each block's facts and each polygon's
    /// normal, facing and lighting; the luma recomputed from them in IEEE
    /// singles is the program's (within one level: it rounds toward zero)
    /// for every polygon; the list scan finds the same block facts; the
    /// stream is the same with the hooks on.
    #[test]
    fn light_hooks() {
        use crate::light::{self, test_scene, Block, Face, ScanBoard, ScanProgram, ScanState, ScanVariant};
        for mode in [0, 1, 2, 3] {
            let boot = || {
                let mut n = Native::new(Program::Shared2B, NO_CHECK_KEY);
                assert!(frame(&mut n, &[cmd(0x0f)], &[]).is_empty());
                n
            };
            let (list, rom) = (test_scene::list(mode), test_scene::rom(20));
            let (out, side) = frame_lit(&mut boot(), &list, &rom);
            assert_eq!(frame(&mut boot(), &list, &rom), out, "mode {mode}: the hooks only observe");
            assert_eq!(side.blocks.len(), 3);
            let (a, b, d) = (side.blocks[0], side.blocks[1], side.blocks[2]);
            assert_eq!((a.oba, a.fx, a.fy, a.light), (0x80_0000, 500.0, 480.0, [0.3, -0.5, 0.81]));
            assert_eq!(a.flags, Block::TRUNCATE | Block::HAS_FACES);
            assert_eq!((a.count, b.first, b.count), (20, 20, 12));
            assert_eq!(b.light, [-0.6, 0.2, 0.77]);
            let computed = if mode & 2 != 0 { Block::COMPUTED } else { 0 };
            let specular = if mode & 1 != 0 { Block::SPECULAR } else { 0 };
            assert_eq!(b.flags, Block::TRUNCATE | Block::HAS_FACES | computed | specular);
            assert_eq!((d.oba, d.flags, d.count), (0, Block::DIRECT | Block::TRUNCATE, 0));
            let faces = &side.faces;
            assert_eq!(faces[3].flags & (Face::ZERO | Face::NONE), Face::ZERO | Face::NONE, "a zero normal");
            assert!(faces.iter().all(|f| f.base() == light::Base::Dotl));
            assert_eq!((faces[1].entry(), faces[2].entry(), faces[22].entry()), (1, 2, 2));
            assert_ne!(faces[2].mat, faces[22].mat, "entry 2 changed between the objects");
            assert_eq!(side.facts().entry_changes, 1);
            let chk = light::self_check(&out, &side);
            let s = chk.stats;
            assert_eq!((s.misaligned_frames, s.misaligned_blocks, s.mismatch), (0, 0, 0), "mode {mode}: {s:?}");
            assert_eq!((s.l2, s.l1, s.l0, s.demoted), (2, 1, 0, 0));
            // Computed normals: a polygon of no area has none (NaN).
            let none = side.faces.iter().filter(|f| f.flags & (Face::NONE | Face::ZERO) == Face::NONE).count();
            assert_eq!((s.compared() + s.skipped, s.skipped as usize), (32, none));
            assert!(s.exact >= 28, "{s:?}");
            // The scan's facts are the hooks'.
            let p = ScanProgram { board: ScanBoard::B, variant: ScanVariant::Shared };
            let scan = light::scan_list(&list, p, &mut ScanState::default()).unwrap();
            let facts = |v: &[Block]| v.iter().map(|b| b.facts()).collect::<Vec<_>>();
            assert_eq!(facts(&scan), facts(&side.blocks));
            // A wrong light vector: the block is demoted, the other kept.
            let mut bad = side.clone();
            bad.blocks[0].light = [-0.3, 0.5, -0.81];
            let s = light::self_check(&out, &bad).stats;
            assert_eq!((s.l2, s.l1, s.demoted), (1, 2, 1), "{s:?}");
        }
    }

    #[test]
    fn arithmetic_helpers() {
        assert_eq!(clip(300, 0xff), 255);
        assert_eq!(clip((-300i32) as u32, 0xff), (-255i32) as u32);
        assert_eq!(clip(17, 0xff), 17);
        assert_eq!(fix(0x7fc0_0000), u32::MAX, "NaN");
        assert_eq!(fix(f(2.75)), 2);
        assert_eq!(fix(f(-2.25)), (-3i32) as u32, "toward minus infinity");
        assert_eq!(sat_add(0x7fff_ffff, 1), 0x7fff_ffff);
        // Rounded toward zero: 1 - 2^-30 is just below 1.
        assert_eq!(sub(f(1.0), f(2f32.powi(-30))), 0x3f7f_ffff);
        let s = f(0.5);
        let p = |c| f32::from_bits(specular_power(s, c));
        assert_eq!([p(0), p(1), p(2), p(3), p(4), p(7)], [0.0, 0.5, 0.25, 0.25, 0.0625, 0.00390625]);
    }

    #[test]
    fn unknown_programs_are_left_to_the_sharc() {
        assert_eq!(recognise(&[0; 16]), None);
        assert_eq!(recognise(&[]), None);
    }

    /// An object in the given-normal mode: its block's layout, the luma of
    /// a lit polygon facing the eye and its distance.
    #[test]
    fn object_block() {
        let mut n = Native::new(Program::Shared2B, NO_CHECK_KEY);
        // The boot's two handshakes: the first frame reads nothing.
        assert!(frame(&mut n, &[cmd(0x0f)], &[]).is_empty());
        let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 10.0];
        let mut list = vec![cmd(0x0b)];
        list.extend(identity.map(f));
        list.extend([cmd(0x09), f(2.0), f(3.0), cmd(0x0a), f(0.0), f(0.0), f(1.0), cmd(0x16), f(4.0)]);
        // Entry 1: diffuse 100, ambient 20, coefficient 0.5.
        list.extend([cmd(0x06), 1, 1, 20 << 8 | 100, f(0.5), cmd(0x07), 0]);
        list.extend([cmd(0x01), 0x12_3456, 0x0065_4321, 0x80_0000, 0, cmd(0x0f)]);
        // P0, P1, a quad facing +z (lighting entry and coefficient 1), the
        // terminator.
        let mut rom = vec![f(0.0), f(0.0), f(0.0), f(1.0), f(0.0), f(0.0)];
        rom.extend([1 | 1 << 18 | 1 << 27, f(0.0), f(0.0), f(1.0)]);
        rom.extend([f(1.0), f(1.0), f(0.0), f(0.0), f(1.0), f(0.0)]);
        rom.push(0);
        let out = frame(&mut n, &list, &rom);
        let v = |x: f32| f(x) >> 8;
        assert_eq!(out[..3], [0xff00_0001, 0x12_3456, 0x65_4321]);
        assert_eq!(out[3..9], [v(0.0), v(0.0), v(10.0), v(2.0), v(0.0), v(10.0)]);
        assert_eq!(out[9], 1, "attr & 0x3FFFF");
        // n·L = 1, n·Pa = 10: lit, front: 1·100 + 20.
        assert_eq!(out[10], 120 << 15);
        // 0.5 · |n·Pa| · LOD.
        assert_eq!(out[11], v(20.0));
        assert_eq!(out[12..18], [v(2.0), v(3.0), v(10.0), v(0.0), v(3.0), v(10.0)]);
        assert_eq!(out.len(), 18);
    }

    /// `zerogun`'s version sends texture addresses whole and a zero word
    /// after a polygon block, whichever way it ends; the others neither.
    #[test]
    fn zeroguns_blocks() {
        let mut rom = vec![f(0.0); 6];
        rom.extend([1, f(0.0), f(0.0), f(1.0)]);
        rom.extend([f(1.0), f(1.0), f(0.0), f(0.0), f(1.0), f(0.0)]);
        rom.push(0);
        let blocks = |program, count| {
            let mut n = Native::new(program, NO_CHECK_KEY);
            frame(&mut n, &[cmd(0x0f)], &[]);
            frame(&mut n, &[cmd(0x01), 0x7712_3456, 0x8865_4321, 0x80_0000, count, cmd(0x0f)], &rom)
        };
        for count in [0, 1] {
            let (z, v) = (blocks(Program::Zerogun, count), blocks(Program::Vstriker, count));
            assert_eq!(z[1..3], [0x7712_3456, 0x8865_4321]);
            assert_eq!(v[1..3], [0x12_3456, 0x65_4321]);
            assert_eq!((z.len(), z.last()), (v.len() + 1, Some(&0)));
            assert_eq!(z[3..v.len()], v[3..]);
        }
    }

    /// `lastbrnx`'s ring: fn 0x1A switches the recording flag, fn 0x1C sends
    /// the queued halves (low half of each word first) as a memory write
    /// and restarts the ring at its operand.
    #[test]
    fn ring_flag_and_flush() {
        let mut n = Native::new(Program::Lastbrnx, NO_CHECK_KEY);
        assert!(frame(&mut n, &[cmd(0x0f)], &[]).is_empty());
        for (k, v) in [0x30100, 0x30100, 0x30100, 0x80c000, 0x80c000, 0x80c000, 0x80c000, 0].into_iter().enumerate() {
            n.dm[RING_BASE + k] = v;
        }
        n.dm[0x100..0x102].copy_from_slice(&[0x0002_0001, 0x0004_0003]);
        // Recording on (it was off: the end follows the start), then the
        // ring is made to hold two words.
        assert!(frame(&mut n, &[cmd(0x1a), 1, cmd(0x0f)], &[]).is_empty());
        assert_eq!(n.dm[RING_FLAG], 1);
        n.dm[0x56] = 0x80c004;
        let out = frame(&mut n, &[cmd(0x1c), 0x80c010, cmd(0x0f)], &[]);
        assert_eq!(out, [0xff00_0004, 0x80c000, 4, 1, 2, 3, 4]);
        assert_eq!((n.dm[0x53], n.dm[0x54], n.dm[0x55], n.dm[0x56]), [0x80c010; 4].into());
        assert_eq!((n.dm[RING_READ], n.dm[0x52], n.dm[RING_FLAG]), (0x30100, 0x30100, 0));
        // An empty ring sends nothing; fn 0x1A with 0 restarts it.
        assert!(frame(&mut n, &[cmd(0x1c), 0x80c020, cmd(0x0f)], &[]).is_empty());
        n.dm[RING_READ] = 0x30105;
        n.dm[0x54] = 0x80c999;
        assert!(frame(&mut n, &[cmd(0x1a), 0, cmd(0x0f)], &[]).is_empty());
        assert_eq!((n.dm[RING_READ], n.dm[0x54]), (0x30100, n.dm[0x53]));
        // fn 0x1B isn't implemented.
        assert!(frame(&mut n, &[cmd(0x1b), cmd(0x0f)], &[]).is_empty());
        assert_eq!(n.stop, Some(Stop::Unsupported(0x1b)));
        // Other programs take 0x1A-0x1C for 0x0A-0x0C.
        let mut m = Native::new(Program::Shared2B, NO_CHECK_KEY);
        frame(&mut m, &[cmd(0x0f)], &[]);
        frame(&mut m, &[cmd(0x1a), f(1.0), f(2.0), f(3.0), cmd(0x0f)], &[]);
        assert_eq!(m.dm[LIGHT..LIGHT + 3], [f(1.0), f(2.0), f(3.0)]);
    }

    /// With the check on (no MSGR7 key), a bad command word stops it.
    #[test]
    fn command_check() {
        let mut n = Native::new(Program::Shared2B, 0);
        frame(&mut n, &[], &[]);
        assert_eq!(frame(&mut n, &[cmd(0x08), f(1.0), cmd(0x0f)], &[]).len(), 2);
        assert!(frame(&mut n, &[0x0400_0000, cmd(0x0f)], &[]).is_empty());
        assert_eq!(n.stop, Some(Stop::BadCommand(0x0400_0000)));
        assert!(frame(&mut n, &[cmd(0x08), f(1.0), cmd(0x0f)], &[]).is_empty(), "for good");
    }

    #[test]
    fn state_round_trip() {
        let mut n = Native::new(Program::Shared2B, NO_CHECK_KEY);
        frame(&mut n, &[], &[]);
        frame(&mut n, &[cmd(0x0a), f(1.0), f(2.0), f(3.0), cmd(0x07), 3, cmd(0x0f)], &[]);
        let bytes = state::to_bytes(&n);
        let mut m = Native::new(Program::Shared2B, 0);
        state::State::load(&mut m, &mut state::Reader::new(&bytes)).unwrap();
        assert_eq!(m.data(), n.data());
        assert_eq!((m.check, m.boot_frames), (n.check, n.boot_frames));
    }
}
