//! Fixed-point numbers: an `i64` counting hundred-millionths.
//!
//! Prices, quantities and money all use [`Fixed`]. One unit is `10⁻⁸`, so the largest value
//! is about 92 billion. Sums use checked `i64` arithmetic; products and quotients go through
//! `i128` and are rounded once, by a rule the caller names.
//!
//! # Rounding rules used by the broker
//!
//! | Quantity | Rule |
//! |---|---|
//! | Notional value `price × quantity` | half to even |
//! | Realized result of a partial close (share of the cost basis) | half to even |
//! | Fees, margin requirements, slippage, half spread | up (against the trader) |
//! | Fill prices moved by spread or slippage | to the tick, away from the trader |
//! | Order quantities | down to the quantity step |
//!
//! Every money amount the broker books is a `Fixed` computed once and then added and
//! subtracted exactly, so the ledger always balances to the last unit.

use core::fmt;

/// Units per whole number: `10⁸`.
pub const SCALE: i64 = 100_000_000;

/// A fixed-point number with 8 decimal places.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fixed(i64);

/// A price in quote currency per unit.
pub type Price = Fixed;
/// A quantity in base units.
pub type Qty = Fixed;
/// An amount of quote currency.
pub type Money = Fixed;

/// How to round the exact result of a product or quotient to 8 decimals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    /// Toward negative infinity.
    Down,
    /// Toward positive infinity.
    Up,
    /// Toward zero.
    TowardZero,
    /// To the nearest; a tie goes to the even neighbour.
    HalfEven,
}

/// Divides `num` by `den` (non-zero) and rounds by `rule`.
fn div_round(num: i128, den: i128, rule: Rounding) -> i128 {
    let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
    let q = num.div_euclid(den); // floor, because den > 0
    let r = num.rem_euclid(den); // 0 <= r < den
    if r == 0 {
        return q;
    }
    match rule {
        Rounding::Down => q,
        Rounding::Up => q + 1,
        Rounding::TowardZero => {
            if q < 0 {
                q + 1
            } else {
                q
            }
        }
        Rounding::HalfEven => {
            let twice = 2 * r;
            if twice > den || (twice == den && q % 2 != 0) {
                q + 1
            } else {
                q
            }
        }
    }
}

fn narrow(v: i128) -> Option<Fixed> {
    i64::try_from(v).ok().map(Fixed)
}

impl Fixed {
    /// Zero.
    pub const ZERO: Fixed = Fixed(0);
    /// One.
    pub const ONE: Fixed = Fixed(SCALE);
    /// The largest value.
    pub const MAX: Fixed = Fixed(i64::MAX);

    /// The number with raw value `units` (hundred-millionths).
    pub const fn from_units(units: i64) -> Fixed {
        Fixed(units)
    }

    /// The raw value in hundred-millionths.
    pub const fn units(self) -> i64 {
        self.0
    }

    /// A whole number, or `None` on overflow.
    pub fn from_int(n: i64) -> Option<Fixed> {
        n.checked_mul(SCALE).map(Fixed)
    }

    /// `mantissa × 10^-decimals`, exactly, or `None` if it needs more than 8 decimals or
    /// overflows. `from_decimal(125, 2)` is 1.25.
    pub fn from_decimal(mantissa: i64, decimals: u32) -> Option<Fixed> {
        if decimals > 8 {
            return None;
        }
        let factor = 10_i64.pow(8 - decimals);
        mantissa.checked_mul(factor).map(Fixed)
    }

    /// The nearest fixed-point number to `x` (ties to even), or `None` for NaN, infinities
    /// and values out of range.
    pub fn from_f64(x: f64) -> Option<Fixed> {
        if !x.is_finite() {
            return None;
        }
        let scaled = (x * SCALE as f64).round_ties_even();
        // 2⁶³ is exactly representable as f64; anything at or beyond it does not fit.
        const LIMIT: f64 = 9_223_372_036_854_775_808.0;
        if !(-LIMIT..LIMIT).contains(&scaled) {
            return None;
        }
        Some(Fixed(scaled as i64))
    }

    /// The value as `f64`: the raw value divided by `10⁸`, one IEEE operation, so the result is
    /// the same on every target.
    pub fn to_f64(self) -> f64 {
        self.0 as f64 / SCALE as f64
    }

    /// Parses a plain decimal such as `-12.5`, `0.00012` or `42`. At most 8 decimals; no
    /// exponent, no spaces, no `+`.
    pub fn parse(text: &str) -> Option<Fixed> {
        let (neg, body) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (int, frac) = match body.split_once('.') {
            Some((i, f)) => (i, f),
            None => (body, ""),
        };
        if int.is_empty() && frac.is_empty() {
            return None;
        }
        if !int.bytes().all(|b| b.is_ascii_digit()) || !frac.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // Trailing zeros beyond 8 decimals are harmless; other digits are not.
        let frac = frac.trim_end_matches('0');
        if frac.len() > 8 {
            return None;
        }
        let mut units: i64 = 0;
        for b in int.bytes() {
            units = units.checked_mul(10)?.checked_add(i64::from(b - b'0'))?;
        }
        units = units.checked_mul(SCALE)?;
        let mut f: i64 = 0;
        for b in frac.bytes() {
            f = f * 10 + i64::from(b - b'0');
        }
        f *= 10_i64.pow(8 - frac.len() as u32);
        units = units.checked_add(f)?;
        Some(Fixed(if neg { -units } else { units }))
    }

    /// `self + rhs`, or `None` on overflow.
    pub fn checked_add(self, rhs: Fixed) -> Option<Fixed> {
        self.0.checked_add(rhs.0).map(Fixed)
    }

    /// `self − rhs`, or `None` on overflow.
    pub fn checked_sub(self, rhs: Fixed) -> Option<Fixed> {
        self.0.checked_sub(rhs.0).map(Fixed)
    }

    /// `−self`, or `None` for the smallest value.
    pub fn checked_neg(self) -> Option<Fixed> {
        self.0.checked_neg().map(Fixed)
    }

    /// `self × rhs` rounded by `rule`, or `None` on overflow.
    pub fn mul(self, rhs: Fixed, rule: Rounding) -> Option<Fixed> {
        let p = i128::from(self.0) * i128::from(rhs.0);
        narrow(div_round(p, i128::from(SCALE), rule))
    }

    /// `self ÷ rhs` rounded by `rule`, or `None` on overflow or when `rhs` is zero.
    pub fn div(self, rhs: Fixed, rule: Rounding) -> Option<Fixed> {
        if rhs.0 == 0 {
            return None;
        }
        let n = i128::from(self.0) * i128::from(SCALE);
        narrow(div_round(n, i128::from(rhs.0), rule))
    }

    /// `self × num ÷ den` with one rounding, or `None` on overflow or when `den` is zero.
    pub fn mul_div(self, num: Fixed, den: Fixed, rule: Rounding) -> Option<Fixed> {
        if den.0 == 0 {
            return None;
        }
        let n = i128::from(self.0) * i128::from(num.0);
        narrow(div_round(n, i128::from(den.0), rule))
    }

    /// `self` rounded to a multiple of `step` (positive) by `rule`. A step of zero or less
    /// returns `self`.
    pub fn round_to(self, step: Fixed, rule: Rounding) -> Option<Fixed> {
        if step.0 <= 0 {
            return Some(self);
        }
        let k = div_round(i128::from(self.0), i128::from(step.0), rule);
        narrow(k * i128::from(step.0))
    }

    /// The absolute value, or `None` for the smallest value.
    pub fn checked_abs(self) -> Option<Fixed> {
        self.0.checked_abs().map(Fixed)
    }

    /// Whether the value is below zero.
    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// Whether the value is above zero.
    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }

    /// Whether the value is zero.
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// −1, 0 or 1.
    pub const fn signum(self) -> i64 {
        self.0.signum()
    }
}

/// Writes the shortest exact decimal: `1.5`, `-0.00000001`, `42`. This is the form used in
/// reports, so it never changes between targets.
impl fmt::Display for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let v = i128::from(self.0);
        let neg = v < 0;
        let a = v.unsigned_abs();
        let int = a / SCALE as u128;
        let frac = a % SCALE as u128;
        if neg {
            f.write_str("-")?;
        }
        write!(f, "{int}")?;
        if frac != 0 {
            let digits = format!("{frac:08}");
            write!(f, ".{}", digits.trim_end_matches('0'))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(s: &str) -> Fixed {
        Fixed::parse(s).unwrap()
    }

    #[test]
    fn parse_and_display_round_trip() {
        for s in [
            "0",
            "1",
            "-1",
            "1.5",
            "-0.00000001",
            "75943.12",
            "42",
            "0.1",
        ] {
            assert_eq!(fx(s).to_string(), s);
        }
        assert_eq!(fx("75943.12000000").to_string(), "75943.12");
        assert_eq!(fx(".5").to_string(), "0.5");
        assert_eq!(fx("3.").to_string(), "3");
        assert_eq!(Fixed::parse("1.000000001"), None);
        assert_eq!(Fixed::parse("1e5"), None);
        assert_eq!(Fixed::parse(""), None);
        assert_eq!(Fixed::parse("-"), None);
        assert_eq!(Fixed::parse("."), None);
        assert_eq!(Fixed::parse("99999999999999"), None);
        assert_eq!(Fixed::MAX.to_string(), "92233720368.54775807");
        assert_eq!(
            Fixed::from_units(i64::MIN).to_string(),
            "-92233720368.54775808"
        );
    }

    #[test]
    fn rounding_rules() {
        // 1 / 3 at 8 decimals.
        let third_down = Fixed::ONE.div(fx("3"), Rounding::Down).unwrap();
        let third_up = Fixed::ONE.div(fx("3"), Rounding::Up).unwrap();
        assert_eq!(third_down.to_string(), "0.33333333");
        assert_eq!(third_up.to_string(), "0.33333334");
        let neg_third = fx("-1").div(fx("3"), Rounding::Down).unwrap();
        assert_eq!(neg_third.to_string(), "-0.33333334");
        let neg_third_tz = fx("-1").div(fx("3"), Rounding::TowardZero).unwrap();
        assert_eq!(neg_third_tz.to_string(), "-0.33333333");
        // Ties: 0.00000001 × 0.5 = 0.000000005 → 0 (even), 0.00000003 × 0.5 → 0.00000002.
        let half = fx("0.5");
        assert_eq!(
            fx("0.00000001").mul(half, Rounding::HalfEven).unwrap(),
            Fixed::ZERO
        );
        assert_eq!(
            fx("0.00000003").mul(half, Rounding::HalfEven).unwrap(),
            fx("0.00000002")
        );
        assert_eq!(
            fx("-0.00000003").mul(half, Rounding::HalfEven).unwrap(),
            fx("-0.00000002")
        );
        assert_eq!(
            fx("0.00000001").mul(half, Rounding::Up).unwrap(),
            fx("0.00000001")
        );
        // Above a tie rounds away.
        assert_eq!(
            fx("0.00000001").mul(fx("0.6"), Rounding::HalfEven).unwrap(),
            fx("0.00000001")
        );
    }

    #[test]
    fn products_and_overflow() {
        assert_eq!(
            fx("75943.12").mul(fx("0.5"), Rounding::HalfEven).unwrap(),
            fx("37971.56")
        );
        assert_eq!(Fixed::MAX.checked_add(Fixed::from_units(1)), None);
        assert_eq!(Fixed::MAX.mul(fx("2"), Rounding::Down), None);
        assert_eq!(Fixed::ONE.div(Fixed::ZERO, Rounding::Down), None);
        assert_eq!(
            fx("10")
                .mul_div(fx("3"), fx("4"), Rounding::HalfEven)
                .unwrap(),
            fx("7.5")
        );
    }

    #[test]
    fn round_to_step() {
        let tick = fx("0.01");
        assert_eq!(
            fx("100.005").round_to(tick, Rounding::Up).unwrap(),
            fx("100.01")
        );
        assert_eq!(
            fx("100.005").round_to(tick, Rounding::Down).unwrap(),
            fx("100")
        );
        assert_eq!(
            fx("100.005").round_to(tick, Rounding::HalfEven).unwrap(),
            fx("100")
        );
        assert_eq!(
            fx("-100.005").round_to(tick, Rounding::Down).unwrap(),
            fx("-100.01")
        );
        assert_eq!(
            fx("1.234").round_to(Fixed::ZERO, Rounding::Up).unwrap(),
            fx("1.234")
        );
    }

    #[test]
    fn from_f64_is_nearest() {
        assert_eq!(Fixed::from_f64(1.5).unwrap(), fx("1.5"));
        assert_eq!(Fixed::from_f64(75943.12).unwrap(), fx("75943.12"));
        assert_eq!(Fixed::from_f64(-0.1).unwrap(), fx("-0.1"));
        assert_eq!(Fixed::from_f64(f64::NAN), None);
        assert_eq!(Fixed::from_f64(1e12), None);
        assert_eq!(fx("2.25").to_f64(), 2.25);
    }
}
