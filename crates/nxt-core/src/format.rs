//! Text for axis labels: prices, volumes, dates and times.
//!
//! Every function appends to a `String` the caller owns, so a buffer that already has room
//! is reused without allocating. Digits are produced with integer arithmetic only, which
//! makes the output identical on every platform.

use crate::calendar::{Calendar, DateTime, MS_PER_DAY, MS_PER_MINUTE};
use crate::num::pow10;
use crate::ticks::TickLevel;

/// Largest number of decimals [`format_price`] prints; larger requests are reduced to it.
pub const MAX_DECIMALS: u8 = 18;

/// Magnitudes from here on are printed as `1.23e18`.
const EXPONENT_FORM_FROM: f64 = 1.0e18;

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The months of the Jalali calendar, Farvardin to Esfand, in three Latin letters.
const JALALI_MONTH_NAMES: [&str; 12] = [
    "Far", "Ord", "Kho", "Tir", "Mor", "Sha", "Meh", "Aba", "Aza", "Dey", "Bah", "Esf",
];

/// Volume suffixes with the power of ten each one stands for.
const VOLUME_UNITS: [(u32, &str); 5] = [(0, ""), (3, "K"), (6, "M"), (9, "B"), (12, "T")];

/// Appends `value` with exactly `decimals` digits after the decimal point.
///
/// The value is rounded to the nearest printable number; a value exactly halfway between
/// two is rounded away from zero (`0.125` with two decimals gives `0.13`). The rounding uses
/// the exact value of the `f64`, so `1.005`, which is stored as slightly less, gives `1.00`.
/// A result of zero has no minus sign. There is no thousands separator and no exponent
/// below `1e18`; from there on the form is `1.23e18`. NaN prints as `NaN` and infinities as
/// `inf` and `-inf`.
pub fn format_price(out: &mut String, value: f64, decimals: u8) {
    if value.is_nan() {
        out.push_str("NaN");
        return;
    }
    let magnitude = value.abs();
    if magnitude >= EXPONENT_FORM_FROM {
        if value < 0.0 {
            out.push('-');
        }
        push_exponent_form(out, magnitude);
        return;
    }
    let decimals = decimals.min(MAX_DECIMALS);
    let (whole, fraction) = split_fixed(magnitude, decimals);
    if value < 0.0 && (whole != 0 || fraction != 0) {
        out.push('-');
    }
    push_uint(out, whole, 1);
    if decimals > 0 {
        out.push('.');
        push_uint(out, fraction, usize::from(decimals));
    }
}

/// Appends a volume in short form: `532`, `12.5`, `1.23K`, `4.56M`, `7.89B`, `1.20T`.
///
/// Below one thousand the value has up to two decimals and no trailing zeros. From one
/// thousand on it has exactly two decimals and a suffix. Values of `1e18` and above print
/// as `1.23e18`; NaN and infinities print as in [`format_price`].
pub fn format_volume(out: &mut String, value: f64) {
    if value.is_nan() {
        out.push_str("NaN");
        return;
    }
    let magnitude = value.abs();
    if magnitude >= EXPONENT_FORM_FROM {
        if value < 0.0 {
            out.push('-');
        }
        push_exponent_form(out, magnitude);
        return;
    }
    let mut chosen = (0, 0, "");
    for &(exponent, suffix) in &VOLUME_UNITS {
        let (whole, hundredths) = split_fixed(magnitude / pow10(exponent), 2);
        chosen = (whole, hundredths, suffix);
        // A value that rounds up to 1000.00 belongs to the next unit, when there is one.
        if whole < 1000 {
            break;
        }
    }
    let (whole, hundredths, suffix) = chosen;
    if value < 0.0 && (whole != 0 || hundredths != 0) {
        out.push('-');
    }
    push_uint(out, whole, 1);
    if !suffix.is_empty() {
        out.push('.');
        push_uint(out, hundredths, 2);
        out.push_str(suffix);
    } else if hundredths % 10 != 0 {
        out.push('.');
        push_uint(out, hundredths, 2);
    } else if hundredths != 0 {
        out.push('.');
        push_uint(out, hundredths / 10, 1);
    }
}

/// Appends the label of a time tick in UTC, in the form its level asks for: the year
/// (`2027`), the month (`Jan`), the day of the month (`14`) or the time (`09:30`, and
/// `09:30:15` when the seconds are not zero).
pub fn format_time_tick(out: &mut String, time_ms: i64, level: TickLevel) {
    format_time_tick_in(out, Calendar::Gregorian, time_ms, level);
}

/// [`format_time_tick`] in a calendar: the year, month and day are those of `calendar`.
/// Jalali months are written `Far`, `Ord`, `Kho`, `Tir`, `Mor`, `Sha`, `Meh`, `Aba`, `Aza`,
/// `Dey`, `Bah` and `Esf`.
pub fn format_time_tick_in(out: &mut String, calendar: Calendar, time_ms: i64, level: TickLevel) {
    let date = DateTime::from_unix_ms(time_ms);
    let (year, month, day) = calendar.date_of(time_ms);
    match level {
        TickLevel::Year => push_year(out, year),
        TickLevel::Month => {
            let names = match calendar {
                Calendar::Gregorian => &MONTH_NAMES,
                Calendar::Jalali => &JALALI_MONTH_NAMES,
            };
            let name = usize::from(month).checked_sub(1).and_then(|m| names.get(m));
            out.push_str(name.copied().unwrap_or("?"));
        }
        TickLevel::Day => push_uint(out, u64::from(day), 1),
        TickLevel::Time => push_time(out, &date, date.second != 0),
    }
}

/// Appends a full UTC timestamp for the crosshair label: `2026-12-20 14:30`.
///
/// The form follows the bar interval: the date alone (`2026-12-20`) when the interval is a
/// day or longer, and with seconds (`2026-12-20 14:30:05`) when it is shorter than a minute.
pub fn format_date_time(out: &mut String, time_ms: i64, interval_ms: i64) {
    format_date_time_in(out, Calendar::Gregorian, time_ms, interval_ms);
}

/// [`format_date_time`] with the date in a calendar: `1403-12-30 09:30` in the Jalali one.
pub fn format_date_time_in(out: &mut String, calendar: Calendar, time_ms: i64, interval_ms: i64) {
    let date = DateTime::from_unix_ms(time_ms);
    let (year, month, day) = calendar.date_of(time_ms);
    push_year(out, year);
    out.push('-');
    push_uint(out, u64::from(month), 2);
    out.push('-');
    push_uint(out, u64::from(day), 2);
    if interval_ms < MS_PER_DAY {
        out.push(' ');
        push_time(out, &date, interval_ms < MS_PER_MINUTE);
    }
}

/// `value` rounded to `decimals` decimals, as the whole part and the fraction counted in
/// units of the last decimal. `value` must be non-negative and below `1e18`.
fn split_fixed(value: f64, decimals: u8) -> (u64, u64) {
    let scale = 10u64.pow(u32::from(decimals.min(MAX_DECIMALS)));
    let whole = value.trunc();
    // Removing the whole part of an `f64` is exact.
    let mut fraction = round_scaled(value - whole, scale);
    let mut whole = whole as u64;
    if fraction >= scale {
        whole += 1;
        fraction -= scale;
    }
    (whole, fraction)
}

/// `fraction * scale` rounded to the nearest integer, halves up, computed exactly from the
/// bits of the float. `fraction` must be in `0.0..1.0` and `scale` at most `10^18`.
fn round_scaled(fraction: f64, scale: u64) -> u64 {
    let bits = fraction.to_bits();
    let biased_exponent = ((bits >> 52) & 0x7ff) as u32;
    let stored = bits & ((1 << 52) - 1);
    // fraction == mantissa / 2^shift
    let (mantissa, shift) = if biased_exponent == 0 {
        (stored, 1074)
    } else {
        (stored | (1 << 52), 1075u32.saturating_sub(biased_exponent))
    };
    if shift == 0 || shift >= 128 {
        // Not a fraction below one, or far too small to reach one half of the last decimal.
        return 0;
    }
    let product = u128::from(mantissa) * u128::from(scale);
    let quotient = (product >> shift) as u64;
    let half = 1u128 << (shift - 1);
    quotient + u64::from(product & half != 0)
}

/// Appends a magnitude of `1e18` or more as `1.23e18`. Infinity prints as `inf`.
fn push_exponent_form(out: &mut String, magnitude: f64) {
    if magnitude.is_infinite() {
        out.push_str("inf");
        return;
    }
    let mut exponent: u32 = 18;
    while exponent < 308 && magnitude / pow10(exponent + 1) >= 1.0 {
        exponent += 1;
    }
    let mut hundredths = (magnitude / pow10(exponent) * 100.0).round() as u64;
    if hundredths >= 1000 {
        hundredths /= 10;
        exponent += 1;
    }
    push_uint(out, hundredths / 100, 1);
    out.push('.');
    push_uint(out, hundredths % 100, 2);
    out.push('e');
    push_uint(out, u64::from(exponent), 1);
}

/// Appends a year with at least four digits; years before year 0 get a minus sign.
fn push_year(out: &mut String, year: i64) {
    if year < 0 {
        out.push('-');
    }
    push_uint(out, year.unsigned_abs(), 4);
}

/// Appends `HH:MM`, or `HH:MM:SS` when `seconds` is set.
fn push_time(out: &mut String, date: &DateTime, seconds: bool) {
    push_uint(out, u64::from(date.hour), 2);
    out.push(':');
    push_uint(out, u64::from(date.minute), 2);
    if seconds {
        out.push(':');
        push_uint(out, u64::from(date.second), 2);
    }
}

/// Appends an unsigned integer, padded with zeros on the left to `min_width` digits.
/// `min_width` must be at least one, or zero would print as nothing.
fn push_uint(out: &mut String, mut n: u64, min_width: usize) {
    let mut digits = [b'0'; 20];
    let mut used = 0;
    for slot in digits.iter_mut().rev() {
        if n == 0 && used >= min_width {
            break;
        }
        *slot = b'0' + (n % 10) as u8;
        n /= 10;
        used += 1;
    }
    for &digit in digits.iter().skip(digits.len() - used) {
        out.push(char::from(digit));
    }
}
