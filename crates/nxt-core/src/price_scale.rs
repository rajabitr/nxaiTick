//! The vertical axis: a linear map between prices and pixels.

use crate::Clamp;

/// Margin above and below the fitted data in automatic mode, as a fraction of the height.
pub const DEFAULT_MARGIN: f64 = 0.1;
/// Largest pane height the scale accepts, in CSS pixels.
pub const MAX_HEIGHT: f64 = 10_000_000.0;

/// Data prices beyond this magnitude are treated as being this large.
const DATA_LIMIT: f64 = 1.0e300;
/// The visible range never extends beyond this magnitude.
const RANGE_LIMIT: f64 = 1.0e303;
/// Smallest visible span relative to the larger bound, so prices stay distinguishable.
const MIN_RELATIVE_SPAN: f64 = 1.0e-12;
/// Smallest visible span in absolute terms.
const MIN_ABSOLUTE_SPAN: f64 = 1.0e-290;
/// A data range narrower than this fraction of its magnitude is treated as flat.
const FLAT_RELATIVE_SPAN: f64 = 1.0e-9;
/// Largest sum of the two margins.
const MAX_TOTAL_MARGIN: f64 = 0.9;

/// Maps prices to vertical pixel positions inside a pane and back.
///
/// Coordinates are CSS pixels and y grows downwards: the range maximum is drawn at `top`
/// and the range minimum at `top + height`.
///
/// The scale starts in automatic mode, where [`PriceScale::fit`] makes the range follow the
/// visible data. [`PriceScale::scale_by`], [`PriceScale::pan_by_pixels`] and
/// [`PriceScale::set_range`] switch to manual mode, which keeps the range until
/// [`PriceScale::set_auto`] is called.
///
/// The range always satisfies `min < max` with both bounds finite, whatever is passed in.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceScale {
    top: f64,
    height: f64,
    min: f64,
    max: f64,
    auto: bool,
    margin_top: f64,
    margin_bottom: f64,
}

impl Default for PriceScale {
    fn default() -> Self {
        PriceScale::new()
    }
}

impl PriceScale {
    /// An automatic scale with the range `0..1`, no pane and [`DEFAULT_MARGIN`] margins.
    pub fn new() -> PriceScale {
        PriceScale {
            top: 0.0,
            height: 0.0,
            min: 0.0,
            max: 1.0,
            auto: true,
            margin_top: DEFAULT_MARGIN,
            margin_bottom: DEFAULT_MARGIN,
        }
    }

    /// Y of the top of the pane.
    pub fn top(&self) -> f64 {
        self.top
    }

    /// Height of the pane.
    pub fn height(&self) -> f64 {
        self.height
    }

    /// Price at the bottom of the pane.
    pub fn min(&self) -> f64 {
        self.min
    }

    /// Price at the top of the pane.
    pub fn max(&self) -> f64 {
        self.max
    }

    /// Whether the range follows the data.
    pub fn is_auto(&self) -> bool {
        self.auto
    }

    /// Margins as fractions of the height, `(top, bottom)`.
    pub fn margins(&self) -> (f64, f64) {
        (self.margin_top, self.margin_bottom)
    }

    /// Places the scale in its pane. A negative height becomes zero; a call with a NaN or
    /// infinite argument is ignored.
    pub fn set_pane(&mut self, top: f64, height: f64) {
        if !top.is_finite() || !height.is_finite() {
            return;
        }
        self.top = top;
        self.height = height.clamped(0.0, MAX_HEIGHT);
    }

    /// Sets the automatic-mode margins as fractions of the height.
    ///
    /// The top margin is clamped to `0..=0.9` and the bottom margin to what is left of
    /// `0.9`, so the data always keeps at least a tenth of the height. The new margins take
    /// effect at the next [`PriceScale::fit`]. A call with a NaN argument is ignored.
    pub fn set_margins(&mut self, top: f64, bottom: f64) {
        if top.is_nan() || bottom.is_nan() {
            return;
        }
        self.margin_top = top.clamped(0.0, MAX_TOTAL_MARGIN);
        self.margin_bottom = bottom.clamped(0.0, MAX_TOTAL_MARGIN - self.margin_top);
    }

    /// In automatic mode, fits the range to the data's `(low, high)` plus the margins.
    /// Returns whether the range changed.
    ///
    /// The argument is what [`crate::Series::high_low`] returns for the visible bars.
    /// `None` (no visible bar) and non-finite values keep the previous range. A flat range,
    /// such as a single bar with `low == high`, is widened by one percent of the price on
    /// either side. In manual mode this does nothing.
    pub fn fit(&mut self, low_high: Option<(f64, f64)>) -> bool {
        let Some((a, b)) = low_high else {
            return false;
        };
        if !self.auto || !a.is_finite() || !b.is_finite() {
            return false;
        }
        let mut low = a.min(b).clamped(-DATA_LIMIT, DATA_LIMIT);
        let mut high = a.max(b).clamped(-DATA_LIMIT, DATA_LIMIT);
        let magnitude = low.abs().max(high.abs());
        if high - low <= magnitude * FLAT_RELATIVE_SPAN {
            let pad = if magnitude > 0.0 {
                magnitude * 0.01
            } else {
                1.0
            };
            low -= pad;
            high += pad;
        }
        let span = (high - low) / (1.0 - self.margin_top - self.margin_bottom);
        let range = normalized(
            low - span * self.margin_bottom,
            high + span * self.margin_top,
        );
        let changed = range != (self.min, self.max);
        (self.min, self.max) = range;
        changed
    }

    /// Returns to automatic mode. The range changes at the next [`PriceScale::fit`].
    pub fn set_auto(&mut self) {
        self.auto = true;
    }

    /// Switches to manual mode and keeps the current range.
    pub fn set_manual(&mut self) {
        self.auto = false;
    }

    /// Switches to manual mode with the given range. The bounds may come in either order.
    /// A call with a NaN bound is ignored.
    pub fn set_range(&mut self, min: f64, max: f64) {
        if min.is_nan() || max.is_nan() {
            return;
        }
        self.auto = false;
        (self.min, self.max) = normalized(min, max);
    }

    /// Switches to manual mode and magnifies around the center of the pane: the visible
    /// span is divided by `factor`, so a factor above one zooms in. A factor that is not a
    /// positive finite number is ignored.
    pub fn scale_by(&mut self, factor: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        self.auto = false;
        let half = (self.max - self.min) / 2.0;
        let center = self.min + half;
        (self.min, self.max) = normalized(center - half / factor, center + half / factor);
    }

    /// Switches to manual mode and scrolls by a distance in pixels. A positive `dy` moves
    /// the prices down the screen. Ignored when `dy` is not finite or the pane has no height.
    pub fn pan_by_pixels(&mut self, dy: f64) {
        if !dy.is_finite() || self.height <= 0.0 {
            return;
        }
        let shift = dy / self.height * (self.max - self.min);
        if !shift.is_finite() {
            return;
        }
        self.auto = false;
        (self.min, self.max) = normalized(self.min + shift, self.max + shift);
    }

    /// Y of a price. Prices above the range give a y above the pane, and so on. The result
    /// is finite for every finite price; on a pane without height it is `top`.
    pub fn price_to_y(&self, price: f64) -> f64 {
        if self.height <= 0.0 {
            return self.top;
        }
        let y = self.top + (self.max - price) / (self.max - self.min) * self.height;
        y.clamped(-f64::MAX, f64::MAX)
    }

    /// Price at a y position. The inverse of [`PriceScale::price_to_y`]. On a pane without
    /// height every y gives the middle of the range.
    pub fn y_to_price(&self, y: f64) -> f64 {
        if self.height <= 0.0 {
            return self.min + (self.max - self.min) / 2.0;
        }
        let price = self.max - (y - self.top) / self.height * (self.max - self.min);
        price.clamped(-f64::MAX, f64::MAX)
    }
}

/// Orders two non-NaN bounds, keeps them inside the range limit and at least the minimum
/// span apart. The result is always finite with `min < max`.
fn normalized(a: f64, b: f64) -> (f64, f64) {
    let mut min = a.min(b).clamped(-RANGE_LIMIT, RANGE_LIMIT);
    let mut max = a.max(b).clamped(-RANGE_LIMIT, RANGE_LIMIT);
    let min_span = (min.abs().max(max.abs()) * MIN_RELATIVE_SPAN).max(MIN_ABSOLUTE_SPAN);
    if max - min < min_span {
        let center = min + (max - min) / 2.0;
        min = center - min_span / 2.0;
        max = center + min_span / 2.0;
    }
    (min, max)
}
