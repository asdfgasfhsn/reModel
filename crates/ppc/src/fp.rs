//! Floating-point arithmetic as the PowerPC defines it, on register bit
//! patterns, so results (NaNs included) are the same on every host.
//!
//! Registers hold doubles. A single-precision instruction rounds its exact
//! result once, to single; here that is the double result made
//! round-to-odd with the operation's exact error, then rounded to single,
//! which gives the same bits. NaNs never reach the host's arithmetic: an
//! operand NaN is passed on (frA first, then frB, then frC, made quiet) and
//! an invalid operation makes the positive quiet NaN.
//!
//! What is not modelled is listed in docs/hw/ppc603e.md ("Floating point").

/// The NaN an invalid operation makes.
pub const QNAN: u64 = 0x7ff8_0000_0000_0000;
const SIGN: u64 = 0x8000_0000_0000_0000;
const QUIET: u64 = 0x0008_0000_0000_0000;
/// The low 29 fraction bits: those a single has not.
const BELOW_SINGLE: u64 = 0x1fff_ffff;

// FPSCR bits (IBM bit n is `1 << (31 - n)`).
pub const FX: u32 = 1 << 31;
pub const FEX: u32 = 1 << 30;
pub const VX: u32 = 1 << 29;
pub const OX: u32 = 1 << 28;
pub const UX: u32 = 1 << 27;
pub const ZX: u32 = 1 << 26;
pub const XX: u32 = 1 << 25;
pub const VXSNAN: u32 = 1 << 24;
pub const VXISI: u32 = 1 << 23;
pub const VXIDI: u32 = 1 << 22;
pub const VXZDZ: u32 = 1 << 21;
pub const VXIMZ: u32 = 1 << 20;
pub const VXVC: u32 = 1 << 19;
pub const FR: u32 = 1 << 18;
pub const FI: u32 = 1 << 17;
pub const FPRF: u32 = 0x1f << 12;
pub const VXSOFT: u32 = 1 << 10;
pub const VXSQRT: u32 = 1 << 9;
pub const VXCVI: u32 = 1 << 8;
/// The rounding mode: 0 nearest, 1 toward zero, 2 toward +infinity, 3
/// toward -infinity.
pub const RN: u32 = 3;
/// Every invalid-operation cause; VX is their OR.
pub const VX_ALL: u32 = VXSNAN | VXISI | VXIDI | VXZDZ | VXIMZ | VXVC | VXSOFT | VXSQRT | VXCVI;
/// The sticky exception bits (FX is set when one of them goes from 0 to 1).
pub const EXCEPTIONS: u32 = OX | UX | ZX | XX | VX_ALL;

#[inline]
pub fn is_nan(b: u64) -> bool {
    b & !SIGN > 0x7ff0_0000_0000_0000
}

#[inline]
pub fn is_snan(b: u64) -> bool {
    is_nan(b) && b & QUIET == 0
}

#[inline]
fn is_inf(b: u64) -> bool {
    b & !SIGN == 0x7ff0_0000_0000_0000
}

#[inline]
fn is_zero(b: u64) -> bool {
    b & !SIGN == 0
}

/// A single as the register holds it (`lfs`): the same value as a double,
/// and a NaN keeps its sign, its fraction and whether it signals.
pub fn single_to_double(w: u32) -> u64 {
    if w & 0x7fff_ffff > 0x7f80_0000 {
        (u64::from(w >> 31) << 63) | 0x7ff0_0000_0000_0000 | (u64::from(w & 0x007f_ffff) << 29)
    } else {
        f64::from(f32::from_bits(w)).to_bits()
    }
}

/// A register stored as a single (`stfs`), by the architecture's rule: no
/// rounding and no exceptions. A value a single holds comes out exactly;
/// one in the single denormal range is truncated; anything else takes the
/// sign, the exponent's top bit and low seven bits and the top 23 fraction
/// bits (the architecture leaves a value too small for a single undefined;
/// this is what the same rule gives there: zero with the sign. Unconfirmed
/// on the chip.)
pub fn double_to_single(d: u64) -> u32 {
    let exp = (d >> 52) as u32 & 0x7ff;
    if exp > 896 || d & !SIGN == 0 {
        (((d >> 62) as u32) << 30) | ((d >> 29) as u32 & 0x3fff_ffff)
    } else if exp >= 874 {
        // Denormal as a single: the leading one and the fraction, shifted
        // down to the exponent -126.
        let frac = (1u64 << 52) | (d & 0x000f_ffff_ffff_ffff);
        let shift = 897 - exp; // 1..=23
        (((d >> 63) as u32) << 31) | (frac >> (29 + shift)) as u32
    } else {
        ((d >> 63) as u32) << 31
    }
}

/// True if a single holds this register's value exactly.
fn fits_single(b: u64) -> bool {
    !is_nan(b) && f64::from(f64::from_bits(b) as f32).to_bits() == b
}

/// The result class for FPSCR[FPRF] (C and the four condition bits).
/// `single`: a denormal is one in the single format.
pub fn class(b: u64, single: bool) -> u32 {
    let neg = b & SIGN != 0;
    if is_nan(b) {
        return 0x11;
    }
    if is_inf(b) {
        return if neg { 0x09 } else { 0x05 };
    }
    if is_zero(b) {
        return if neg { 0x12 } else { 0x02 };
    }
    let denormal = if single { f64::from_bits(b).abs() < f64::from(f32::MIN_POSITIVE) } else { (b >> 52) & 0x7ff == 0 };
    match (denormal, neg) {
        (true, true) => 0x18,
        (true, false) => 0x14,
        (false, true) => 0x08,
        (false, false) => 0x04,
    }
}

/// A NaN result of a single-precision instruction: a single's fraction.
fn nan_as(b: u64, single: bool) -> u64 {
    if single {
        b & !BELOW_SINGLE
    } else {
        b
    }
}

/// The result when an operand is a NaN: the first NaN in `operands` (given
/// in the architecture's order: frA, frB, frC), made quiet; VXSNAN if any
/// operand signals.
fn nan_operand(operands: &[u64], single: bool) -> Option<(u64, u32)> {
    let first = *operands.iter().find(|&&b| is_nan(b))?;
    let flags = if operands.iter().any(|&b| is_snan(b)) { VXSNAN } else { 0 };
    Some((nan_as(first | QUIET, single), flags))
}

/// `s` is the double nearest an exact result and `err` has the sign of
/// (exact - s): the result rounded to odd, which rounds to single as the
/// exact result does.
fn to_odd(s: f64, err: f64) -> f64 {
    let bits = s.to_bits();
    if err == 0.0 || err.is_nan() || !s.is_finite() || s == 0.0 || bits & 1 == 1 {
        return s;
    }
    // The neighbour on the exact result's side: the bit pattern grows away
    // from zero.
    if (err > 0.0) == (s > 0.0) {
        f64::from_bits(bits + 1)
    } else {
        f64::from_bits(bits - 1)
    }
}

/// Round to single and back, to nearest.
fn single(x: f64) -> u64 {
    f64::from(x as f32).to_bits()
}

/// `a + b`, with `b` already negated for a subtraction.
fn add_values(a: f64, b: f64, single_result: bool) -> u64 {
    let s = a + b;
    if !single_result {
        return s.to_bits();
    }
    // Knuth's two-sum: the exact error of `s`.
    let bb = s - a;
    let err = (a - (s - bb)) + (b - bb);
    single(to_odd(s, err))
}

fn mul_values(a: f64, b: f64, single_result: bool) -> u64 {
    let p = a * b;
    if !single_result {
        return p.to_bits();
    }
    single(to_odd(p, a.mul_add(b, -p)))
}

/// `frA + frB` (`fadd`), or `frA - frB` with `negate_b` (`fsub`). Returns
/// the result and the FPSCR exception bits it raises.
pub fn add(a: u64, b: u64, negate_b: bool, single_result: bool) -> (u64, u32) {
    if let Some(r) = nan_operand(&[a, b], single_result) {
        return r;
    }
    let b = if negate_b { b ^ SIGN } else { b };
    if is_inf(a) && is_inf(b) && (a ^ b) & SIGN != 0 {
        return (QNAN, VXISI);
    }
    (add_values(f64::from_bits(a), f64::from_bits(b), single_result), 0)
}

/// `frA * frC`.
pub fn mul(a: u64, c: u64, single_result: bool) -> (u64, u32) {
    if let Some(r) = nan_operand(&[a, c], single_result) {
        return r;
    }
    if (is_inf(a) && is_zero(c)) || (is_zero(a) && is_inf(c)) {
        return (QNAN, VXIMZ);
    }
    (mul_values(f64::from_bits(a), f64::from_bits(c), single_result), 0)
}

/// `frA / frB`.
pub fn div(a: u64, b: u64, single_result: bool) -> (u64, u32) {
    if let Some(r) = nan_operand(&[a, b], single_result) {
        return r;
    }
    if is_inf(a) && is_inf(b) {
        return (QNAN, VXIDI);
    }
    if is_zero(a) && is_zero(b) {
        return (QNAN, VXZDZ);
    }
    let flags = if is_zero(b) && !is_inf(a) { ZX } else { 0 };
    let (x, y) = (f64::from_bits(a), f64::from_bits(b));
    let q = x / y;
    if !single_result {
        return (q.to_bits(), flags);
    }
    // The remainder x - q*y is exact in a fused multiply-add; the exact
    // quotient lies on its side of q (through y's sign).
    let rem = (-q).mul_add(y, x);
    let err = if y < 0.0 { -rem } else { rem };
    (single(to_odd(q, err)), flags)
}

/// The fused multiply-adds: `frA * frC + frB` (`fmadd`), with `negate_b`
/// `frA * frC - frB` (`fmsub`), and with `negate_result` the negation of
/// either (`fnmadd`, `fnmsub`; a NaN result is not negated).
///
/// A single result is exact when all three operands are singles (compiled
/// code's case). Otherwise the double result is rounded again, which can
/// be one unit off the chip's in rare cases.
pub fn madd(a: u64, c: u64, b: u64, negate_b: bool, negate_result: bool, single_result: bool) -> (u64, u32) {
    if let Some(r) = nan_operand(&[a, b, c], single_result) {
        return r;
    }
    if (is_inf(a) && is_zero(c)) || (is_zero(a) && is_inf(c)) {
        return (QNAN, VXIMZ);
    }
    let b = if negate_b { b ^ SIGN } else { b };
    let product_sign = (a ^ c) & SIGN;
    if (is_inf(a) || is_inf(c)) && is_inf(b) && product_sign != b & SIGN {
        return (QNAN, VXISI);
    }
    let r = if single_result && fits_single(a) && fits_single(c) && fits_single(b) {
        let (x, y, z) = (f64::from_bits(a) as f32, f64::from_bits(c) as f32, f64::from_bits(b) as f32);
        f64::from(x.mul_add(y, z)).to_bits()
    } else {
        let r = f64::from_bits(a).mul_add(f64::from_bits(c), f64::from_bits(b));
        if single_result {
            single(r)
        } else {
            r.to_bits()
        }
    };
    (if negate_result { r ^ SIGN } else { r }, 0)
}

/// Round a double to single in rounding mode `rn` (`frsp`).
pub fn round_to_single(b: u64, rn: u32) -> (u64, u32) {
    if let Some(r) = nan_operand(&[b], true) {
        return r;
    }
    let x = f64::from_bits(b);
    let nearest = x as f32;
    let back = f64::from(nearest);
    let r = match rn & RN {
        1 if back.abs() > x.abs() => {
            if nearest > 0.0 {
                nearest.next_down()
            } else {
                nearest.next_up()
            }
        }
        2 if back < x => nearest.next_up(),
        3 if back > x => nearest.next_down(),
        _ => nearest,
    };
    (f64::from(r).to_bits(), 0)
}

/// Convert to a 32-bit integer in rounding mode `rn` (`fctiw`; `fctiwz`
/// passes 1), saturating. Returns the integer and the exception bits.
pub fn to_int(b: u64, rn: u32) -> (u32, u32) {
    if is_nan(b) {
        return (0x8000_0000, VXCVI | if is_snan(b) { VXSNAN } else { 0 });
    }
    let x = f64::from_bits(b);
    let r = match rn & RN {
        0 => x.round_ties_even(),
        1 => x.trunc(),
        2 => x.ceil(),
        _ => x.floor(),
    };
    if r > 2_147_483_647.0 {
        (0x7fff_ffff, VXCVI)
    } else if r < -2_147_483_648.0 {
        (0x8000_0000, VXCVI)
    } else {
        (r as i32 as u32, 0)
    }
}

/// Compare (`fcmpu`, or `fcmpo` with `ordered`). Returns the condition
/// nibble (LT 8, GT 4, EQ 2, unordered 1) and the exception bits.
/// `invalid_enabled` is FPSCR[VE]: with it, `fcmpo` on a signalling NaN
/// raises VXSNAN alone.
pub fn compare(a: u64, b: u64, ordered: bool, invalid_enabled: bool) -> (u32, u32) {
    if is_nan(a) || is_nan(b) {
        let signalling = is_snan(a) || is_snan(b);
        let flags = match (ordered, signalling) {
            (false, false) => 0,
            (false, true) => VXSNAN,
            (true, false) => VXVC,
            (true, true) if invalid_enabled => VXSNAN,
            (true, true) => VXSNAN | VXVC,
        };
        return (1, flags);
    }
    let (x, y) = (f64::from_bits(a), f64::from_bits(b));
    let nibble = if x < y {
        8
    } else if x > y {
        4
    } else {
        2
    };
    (nibble, 0)
}

/// `fres`: the reciprocal as a single, correctly rounded. The chip gives
/// an estimate from a table (within 1/256), so its low bits can differ.
pub fn reciprocal_estimate(b: u64) -> (u64, u32) {
    if let Some(r) = nan_operand(&[b], true) {
        return r;
    }
    let (r, flags) = div(1.0f64.to_bits(), b, true);
    (r, flags)
}

/// `frsqrte`: the reciprocal square root as a double, correctly rounded
/// from the rounded root. The chip gives an estimate from a table (within
/// 1/32), so its low bits can differ.
pub fn rsqrt_estimate(b: u64) -> (u64, u32) {
    if let Some(r) = nan_operand(&[b], false) {
        return r;
    }
    if is_zero(b) {
        return ((b & SIGN) | 0x7ff0_0000_0000_0000, ZX);
    }
    if b & SIGN != 0 {
        return (QNAN, VXSQRT);
    }
    ((1.0 / f64::from_bits(b).sqrt()).to_bits(), 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(x: f64) -> u64 {
        x.to_bits()
    }

    /// A small deterministic generator (xorshift64*).
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }
        /// A finite single with a spread of exponents.
        fn single(&mut self) -> f32 {
            loop {
                let v = self.next();
                // Keep the exponent near the middle most of the time so
                // sums and products stay in range, and sometimes anywhere.
                let bits = if v & 0xf00 == 0 {
                    v as u32
                } else {
                    let exp = 127 - 12 + (v >> 40) as u32 % 24;
                    (v as u32 & 0x807f_ffff) | (exp << 23)
                };
                let f = f32::from_bits(bits);
                if f.is_finite() {
                    return f;
                }
            }
        }
    }

    #[test]
    fn single_load_and_store_round_trip() {
        let mut rng = Rng(0x1234_5678_9abc_def1);
        for _ in 0..200_000 {
            let w = rng.next() as u32;
            assert_eq!(double_to_single(single_to_double(w)), w, "{w:08x}");
        }
        for w in [0, 0x8000_0000, 1, 0x8000_0001, 0x007f_ffff, 0x0080_0000, 0x7f7f_ffff] {
            assert_eq!(double_to_single(single_to_double(w)), w, "{w:08x}");
            assert_eq!(single_to_double(w), f64::from(f32::from_bits(w)).to_bits());
        }
        // Infinities and NaNs: a signalling NaN stays signalling.
        assert_eq!(single_to_double(0x7f80_0000), 0x7ff0_0000_0000_0000);
        assert_eq!(single_to_double(0xff80_0001), 0xfff0_0000_2000_0000);
        assert!(is_snan(single_to_double(0x7fa0_0000)));
        assert!(!is_snan(single_to_double(0x7fc0_0000)));
    }

    #[test]
    fn store_single_truncates_what_a_single_cannot_hold() {
        // A double between two singles: the fraction is cut, not rounded.
        let x = d(1.0) | 0x1fff_ffff;
        assert_eq!(double_to_single(x), 1.0f32.to_bits());
        // In the single denormal range.
        let tiny = d(f64::from(f32::from_bits(3)) * 1.25);
        assert_eq!(double_to_single(tiny), 3);
        // Too small for a single at all.
        assert_eq!(double_to_single(d(-1e-300)), 0x8000_0000);
    }

    /// The single-precision operations against the host's own single
    /// arithmetic, which is exact for single operands.
    #[test]
    fn single_results_match_single_arithmetic() {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for i in 0..300_000 {
            let (x, y, z) = (rng.single(), rng.single(), rng.single());
            let (a, b, c) = (d(x.into()), d(y.into()), d(z.into()));
            let want = |r: f32| f64::from(r).to_bits();
            if (x + y).is_nan() || (x * y).is_nan() || (x / y).is_nan() {
                continue;
            }
            assert_eq!(add(a, b, false, true).0, want(x + y), "{i}: {x:e} + {y:e}");
            assert_eq!(add(a, b, true, true).0, want(x - y), "{i}: {x:e} - {y:e}");
            assert_eq!(mul(a, b, true).0, want(x * y), "{i}: {x:e} * {y:e}");
            assert_eq!(div(a, b, true).0, want(x / y), "{i}: {x:e} / {y:e}");
            if !x.mul_add(y, z).is_nan() {
                assert_eq!(madd(a, b, c, false, false, true).0, want(x.mul_add(y, z)));
                assert_eq!(madd(a, b, c, true, true, true).0, want(-x.mul_add(y, -z)));
            }
        }
    }

    /// Double operands to a single-precision operation: one rounding of
    /// the exact result, where rounding the double result again would
    /// differ.
    #[test]
    fn single_results_round_once() {
        // 1 + 2^-24 + 2^-60: just above the midpoint of two singles. The
        // double sum is the midpoint exactly (the 2^-60 is lost), which
        // rounds to even, 1.0; the exact sum rounds up.
        let a = d(1.0 + 2f64.powi(-24));
        let b = d(2f64.powi(-60));
        let up = f64::from(f32::from_bits(1.0f32.to_bits() + 1)).to_bits();
        assert_eq!(add(a, b, false, true).0, up);
        assert_eq!(add(a, b, true, true).0, d(1.0));
        // The same through a product: (1 + 2^-24)(1 + 2^-36) is above the
        // midpoint by 2^-36 + 2^-60.
        let c = d(1.0 + 2f64.powi(-36));
        assert_eq!(mul(a, c, true).0, up);
        // And a quotient just below it: (1 + 2^-24) / (1 + 2^-52).
        assert_eq!(div(a, d(1.0 + f64::EPSILON), true).0, d(1.0));
        // Double precision is the host's.
        assert_eq!(add(a, b, false, false).0, d(1.0 + 2f64.powi(-24) + 2f64.powi(-60)));
    }

    #[test]
    fn nans_propagate_in_operand_order() {
        let qa = 0x7ff8_0000_0000_00aa;
        let qb = 0xfff8_0000_0000_00bb;
        let sa = 0x7ff0_0000_0000_00cc;
        assert_eq!(add(qa, qb, false, false), (qa, 0));
        assert_eq!(add(d(1.0), qb, true, false), (qb, 0));
        assert_eq!(add(sa, qb, false, false), (sa | QUIET, VXSNAN));
        assert_eq!(mul(d(2.0), sa, false), (sa | QUIET, VXSNAN));
        // frA, then frB, then frC.
        assert_eq!(madd(d(1.0), qa, qb, false, false, false), (qb, 0));
        assert_eq!(madd(d(1.0), qa, d(1.0), false, true, false), (qa, 0));
        // A single result keeps a single's fraction.
        assert_eq!(add(qa, d(1.0), false, true), (0x7ff8_0000_0000_0000, 0));
        assert_eq!(add(qa | 0x2000_0000, d(1.0), false, true).0, 0x7ff8_0000_2000_0000);
    }

    #[test]
    fn invalid_operations_make_the_positive_quiet_nan() {
        let inf = d(f64::INFINITY);
        let ninf = d(f64::NEG_INFINITY);
        let zero = d(0.0);
        assert_eq!(add(inf, ninf, false, false), (QNAN, VXISI));
        assert_eq!(add(inf, inf, true, false), (QNAN, VXISI));
        assert_eq!(add(inf, inf, false, false), (inf, 0));
        assert_eq!(mul(inf, zero, false), (QNAN, VXIMZ));
        assert_eq!(div(inf, ninf, false), (QNAN, VXIDI));
        assert_eq!(div(zero, d(-0.0), true), (QNAN, VXZDZ));
        assert_eq!(div(d(-3.0), zero, false), (ninf, ZX));
        assert_eq!(div(inf, zero, false), (inf, 0));
        assert_eq!(madd(inf, zero, d(1.0), false, false, false), (QNAN, VXIMZ));
        assert_eq!(madd(inf, d(1.0), ninf, false, false, false), (QNAN, VXISI));
        assert_eq!(madd(inf, d(1.0), inf, true, false, false), (QNAN, VXISI));
        assert_eq!(madd(inf, d(1.0), ninf, true, true, false), (ninf, 0));
        assert_eq!(rsqrt_estimate(d(-4.0)), (QNAN, VXSQRT));
        assert_eq!(rsqrt_estimate(d(-0.0)), (ninf, ZX));
        assert_eq!(rsqrt_estimate(d(4.0)), (d(0.5), 0));
        assert_eq!(reciprocal_estimate(d(4.0)), (d(0.25), 0));
        assert_eq!(reciprocal_estimate(zero), (inf, ZX));
    }

    #[test]
    fn integer_conversion_rounds_and_saturates() {
        assert_eq!(to_int(d(2.5), 0), (2, 0));
        assert_eq!(to_int(d(3.5), 0), (4, 0));
        assert_eq!(to_int(d(-2.5), 0), (-2i32 as u32, 0));
        assert_eq!(to_int(d(2.9), 1), (2, 0));
        assert_eq!(to_int(d(-2.9), 1), (-2i32 as u32, 0));
        assert_eq!(to_int(d(2.1), 2), (3, 0));
        assert_eq!(to_int(d(-2.1), 3), (-3i32 as u32, 0));
        assert_eq!(to_int(d(2_147_483_647.4), 0), (0x7fff_ffff, 0));
        assert_eq!(to_int(d(2_147_483_647.5), 0), (0x7fff_ffff, VXCVI));
        assert_eq!(to_int(d(-2_147_483_648.0), 0), (0x8000_0000, 0));
        assert_eq!(to_int(d(-2_147_483_649.0), 1), (0x8000_0000, VXCVI));
        assert_eq!(to_int(d(f64::INFINITY), 0), (0x7fff_ffff, VXCVI));
        assert_eq!(to_int(QNAN, 0), (0x8000_0000, VXCVI));
        assert_eq!(to_int(0x7ff0_0000_0000_0001, 0), (0x8000_0000, VXCVI | VXSNAN));
    }

    #[test]
    fn rounding_to_single_honours_the_mode() {
        let below = 1.0f32;
        let above = f32::from_bits(1.0f32.to_bits() + 1);
        let x = d(1.0 + 2f64.powi(-30));
        let single = |f: f32| f64::from(f).to_bits();
        assert_eq!(round_to_single(x, 0).0, single(below));
        assert_eq!(round_to_single(x, 1).0, single(below));
        assert_eq!(round_to_single(x, 2).0, single(above));
        assert_eq!(round_to_single(x, 3).0, single(below));
        let nx = x ^ SIGN;
        assert_eq!(round_to_single(nx, 0).0, single(-below));
        assert_eq!(round_to_single(nx, 1).0, single(-below));
        assert_eq!(round_to_single(nx, 2).0, single(-below));
        assert_eq!(round_to_single(nx, 3).0, single(-above));
        // Overflow: to nearest gives infinity, toward zero the largest.
        let big = d(1e300);
        assert_eq!(round_to_single(big, 0).0, d(f64::INFINITY));
        assert_eq!(round_to_single(big, 1).0, single(f32::MAX));
        assert_eq!(round_to_single(big, 3).0, single(f32::MAX));
        // A signalling NaN is made quiet and cut to a single's fraction.
        assert_eq!(round_to_single(0x7ff0_0000_3000_0001, 0), (0x7ff8_0000_2000_0000, VXSNAN));
    }

    #[test]
    fn compares_and_classes() {
        assert_eq!(compare(d(1.0), d(2.0), false, false), (8, 0));
        assert_eq!(compare(d(2.0), d(1.0), true, false), (4, 0));
        assert_eq!(compare(d(0.0), d(-0.0), true, false), (2, 0));
        assert_eq!(compare(QNAN, d(1.0), false, false), (1, 0));
        assert_eq!(compare(QNAN, d(1.0), true, false), (1, VXVC));
        let snan = 0x7ff0_0000_0000_0001;
        assert_eq!(compare(d(1.0), snan, false, false), (1, VXSNAN));
        assert_eq!(compare(d(1.0), snan, true, false), (1, VXSNAN | VXVC));
        assert_eq!(compare(d(1.0), snan, true, true), (1, VXSNAN));

        assert_eq!(class(QNAN, false), 0x11);
        assert_eq!(class(d(f64::NEG_INFINITY), false), 0x09);
        assert_eq!(class(d(-1.0), false), 0x08);
        assert_eq!(class(d(-0.0), false), 0x12);
        assert_eq!(class(d(0.0), false), 0x02);
        assert_eq!(class(d(1.0), true), 0x04);
        assert_eq!(class(d(f64::INFINITY), true), 0x05);
        assert_eq!(class(1, false), 0x14);
        assert_eq!(class(SIGN | 1, false), 0x18);
        // A single denormal is a normal double.
        let tiny = d(f64::from(f32::from_bits(1)));
        assert_eq!(class(tiny, true), 0x14);
        assert_eq!(class(tiny, false), 0x04);
    }
}
