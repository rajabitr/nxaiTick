//! Price scale modes: how a value becomes a height.
//!
//! A [`PriceScale`](crate::PriceScale) is always linear. A mode puts a map in front of it:
//! the scene turns each value into *scale units* with [`ValueMap::to_scale`], fits and draws
//! in those units, and turns a pixel back into a value with [`ValueMap::from_scale`].

use crate::num::scale10;
use crate::ticks::{price_ticks, DEFAULT_PRICE_TICK_SPACING};

/// How a price scale maps values to heights.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ScaleMode {
    /// Height is linear in the value.
    #[default]
    Normal,
    /// Height is linear in the natural logarithm of the value. Values at or below zero
    /// cannot be shown.
    Log,
    /// Height is linear in `(value / base − 1) × 100`, the change in percent from a base.
    Percent,
    /// Height is linear in `value / base × 100`: the base becomes 100.
    Indexed,
}

impl ScaleMode {
    /// Whether the map needs a base value (percent and indexed do).
    pub fn needs_base(self) -> bool {
        matches!(self, ScaleMode::Percent | ScaleMode::Indexed)
    }
}

/// A scale mode with its base: the map from values to scale units for one source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueMap {
    mode: ScaleMode,
    base: f64,
}

impl ValueMap {
    /// The map of [`ScaleMode::Normal`]: scale units are values.
    pub const IDENTITY: ValueMap = ValueMap {
        mode: ScaleMode::Normal,
        base: 1.0,
    };

    /// The map of `mode` with `base`, or `None` when the mode needs a base and `base` is
    /// not a finite number other than zero. Normal and log ignore `base`.
    pub fn new(mode: ScaleMode, base: f64) -> Option<ValueMap> {
        if !mode.needs_base() {
            return Some(ValueMap { mode, base: 1.0 });
        }
        if base.is_finite() && base != 0.0 {
            Some(ValueMap { mode, base })
        } else {
            None
        }
    }

    /// The mode.
    pub fn mode(&self) -> ScaleMode {
        self.mode
    }

    /// The base, 1 for the modes that need none.
    pub fn base(&self) -> f64 {
        self.base
    }

    /// `value` in scale units, or NaN when the mode cannot show it (NaN in, or a value at
    /// or below zero on a log scale).
    #[inline]
    pub fn to_scale(&self, value: f64) -> f64 {
        match self.mode {
            ScaleMode::Normal => value,
            ScaleMode::Log => {
                if value > 0.0 {
                    libm::log(value)
                } else {
                    f64::NAN
                }
            }
            ScaleMode::Percent => (value / self.base - 1.0) * 100.0,
            ScaleMode::Indexed => value / self.base * 100.0,
        }
    }

    /// The value at `scaled` scale units: the inverse of [`ValueMap::to_scale`].
    #[inline]
    pub fn from_scale(&self, scaled: f64) -> f64 {
        match self.mode {
            ScaleMode::Normal => scaled,
            ScaleMode::Log => libm::exp(scaled),
            ScaleMode::Percent => self.base * (1.0 + scaled / 100.0),
            ScaleMode::Indexed => self.base * (scaled / 100.0),
        }
    }
}

/// One label of a log scale: a value and the decimals to print it with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogTick {
    /// The value, not its logarithm.
    pub value: f64,
    /// Decimals that print the value exactly.
    pub decimals: u8,
}

/// The most ticks [`log_ticks`] writes.
pub const MAX_LOG_TICKS: usize = 64;

/// The natural logarithm of 4. Below this span a log scale is labelled like a linear one.
const LN_4: f64 = 1.386_294_361_119_890_6;

/// Smallest and largest natural logarithm whose value is a normal `f64`.
const LOG_MIN: f64 = -690.0;
const LOG_MAX: f64 = 709.0;

/// Labels for a log scale that shows `lo..=hi` (natural logarithms) over `height` pixels,
/// at least `min_spacing` pixels apart, written to `out` in increasing order.
///
/// - When the scale spans a factor of 4 or more, the labels are 1, 2 and 5 times powers
///   of ten, from the bottom up, each kept only if it is far enough from the one before.
/// - Over a narrower span they are the ticks of a linear scale, spaced for the top of the
///   scale, where a log scale squeezes values closest together.
///
/// `out` is cleared first; it is empty when the range is empty or not finite, or the
/// height is not positive. It does not grow beyond [`MAX_LOG_TICKS`] entries, so a buffer
/// with that capacity never reallocates.
pub fn log_ticks(lo: f64, hi: f64, height: f64, min_spacing: f64, out: &mut Vec<LogTick>) {
    out.clear();
    if !lo.is_finite() || !hi.is_finite() || !height.is_finite() || lo >= hi || height <= 0.0 {
        return;
    }
    let spacing = if min_spacing.is_finite() && min_spacing > 0.0 {
        min_spacing
    } else {
        DEFAULT_PRICE_TICK_SPACING
    };
    let lo = lo.max(LOG_MIN);
    let hi = hi.min(LOG_MAX);
    if lo >= hi {
        return;
    }
    let span = hi - lo;
    let low = libm::exp(lo);
    let high = libm::exp(hi);
    if span < LN_4 {
        // The pixels per unit of value are fewest at the top: height / (span × high).
        // A linear scale has height / (high − low); the ratio of the two is
        // (r − 1) / (r × ln r) with r = high / low.
        let ratio = high / low;
        let squeezed = height * (ratio - 1.0) / (ratio * span);
        let ticks = price_ticks(low, high, squeezed, spacing);
        let decimals = ticks.decimals();
        for value in ticks.iter().take(MAX_LOG_TICKS) {
            out.push(LogTick { value, decimals });
        }
        return;
    }
    let per_unit = height / span;
    let first = libm::floor(libm::log10(low)) as i32;
    let last = libm::ceil(libm::log10(high)) as i32;
    let mut previous = f64::NEG_INFINITY;
    for exponent in first..=last {
        for mantissa in [1.0, 2.0, 5.0] {
            let value = scale10(mantissa, exponent);
            if value < low || value > high {
                continue;
            }
            let at = libm::log(value);
            if (at - previous) * per_unit < spacing {
                continue;
            }
            previous = at;
            let decimals = u8::try_from(exponent.saturating_neg().clamp(0, 18)).unwrap_or(0);
            out.push(LogTick { value, decimals });
            if out.len() == MAX_LOG_TICKS {
                return;
            }
        }
    }
}
