//! Powers of ten without a math library.
//!
//! `powf` and `log10` round differently from one platform's math library to the next. The
//! functions here use only multiplication and division, which IEEE 754 defines exactly, so
//! their results are the same bits everywhere.

/// The powers of ten that an `f64` holds exactly.
const EXACT: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// `10^exponent` for a non-negative exponent. Exact up to `10^22`; infinite above `10^308`.
pub(crate) fn pow10(exponent: u32) -> f64 {
    let mut left = exponent.min(400) as usize;
    let mut power = 1.0;
    while left > 22 {
        power *= 1e22;
        left -= 22;
    }
    power * EXACT.get(left).copied().unwrap_or(f64::INFINITY)
}

/// `value * 10^exponent`. With an exact `value` and `|exponent| <= 22` this is the `f64`
/// nearest to the true product, because only one operation rounds.
pub(crate) fn scale10(value: f64, exponent: i32) -> f64 {
    if exponent >= 0 {
        value * pow10(exponent.unsigned_abs())
    } else {
        value / pow10(exponent.unsigned_abs())
    }
}
