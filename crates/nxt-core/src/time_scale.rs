//! The horizontal axis: bars laid out by index at a fixed spacing.

use crate::Clamp;
use core::ops::Range;

/// Smallest bar spacing, in CSS pixels per bar.
pub const MIN_BAR_SPACING: f64 = 0.02;
/// Largest bar spacing, in CSS pixels per bar.
pub const MAX_BAR_SPACING: f64 = 200.0;
/// Bar spacing of a new scale.
pub const DEFAULT_BAR_SPACING: f64 = 6.0;
/// Number of bars [`TimeScale::fit_default`] shows.
pub const DEFAULT_VISIBLE_BARS: usize = 150;
/// Number of bar centers that scrolling keeps inside the plot (fewer when the series is
/// shorter).
pub const MIN_BARS_IN_VIEW: usize = 2;
/// Largest plot width the scale accepts, in CSS pixels.
pub const MAX_WIDTH: f64 = 10_000_000.0;

/// Fraction of a bar slot that must be inside the plot for the bar to count as visible.
const SLIVER: f64 = 1.0e-6;

/// Maps bar indexes to horizontal pixel positions and back.
///
/// Coordinates are CSS pixels measured from the left edge of the plot: the plot spans
/// `0..=width` and x grows to the right. Bar `i` is centered at [`TimeScale::index_to_x`]`(i)`
/// and occupies half a spacing on either side of its center. With `right_offset == 0` the
/// center of the last bar is exactly on the right edge; a positive offset leaves that many
/// bars of empty space to its right, a negative one pushes the newest bars out of view.
///
/// Every setter ignores NaN and clamps what is left to the scale's limits, so the state
/// never holds a non-finite number. Positions are exact for series of up to 2^52 bars, far
/// more than fit in memory.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeScale {
    bar_spacing: f64,
    right_offset: f64,
    width: f64,
    bar_count: usize,
    /// A fit asked for while the plot had no width; applied when it gets one.
    pending_fit: Option<usize>,
}

impl Default for TimeScale {
    fn default() -> Self {
        TimeScale::new()
    }
}

impl TimeScale {
    /// A scale with no bars, no width, [`DEFAULT_BAR_SPACING`] and a zero right offset.
    pub fn new() -> TimeScale {
        TimeScale {
            bar_spacing: DEFAULT_BAR_SPACING,
            right_offset: 0.0,
            width: 0.0,
            bar_count: 0,
            pending_fit: None,
        }
    }

    /// CSS pixels from one bar center to the next.
    pub fn bar_spacing(&self) -> f64 {
        self.bar_spacing
    }

    /// Bars between the center of the last bar and the right edge of the plot.
    pub fn right_offset(&self) -> f64 {
        self.right_offset
    }

    /// Plot width in CSS pixels.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// Number of bars in the series this scale lays out.
    pub fn bar_count(&self) -> usize {
        self.bar_count
    }

    /// Sets the plot width. Negative widths become zero; NaN and infinities are ignored.
    ///
    /// The right offset is kept, so the last bar keeps its distance from the right edge.
    /// A fit that was asked for while the width was zero is applied now.
    pub fn set_width(&mut self, width: f64) {
        if !width.is_finite() {
            return;
        }
        self.width = width.clamped(0.0, MAX_WIDTH);
        match self.pending_fit {
            Some(bars) if self.width > 0.0 => self.fit_last(bars),
            _ => self.clamp_offset(),
        }
    }

    /// Sets the bar spacing, clamped to its limits. The right offset is kept.
    pub fn set_bar_spacing(&mut self, bar_spacing: f64) {
        if bar_spacing.is_nan() {
            return;
        }
        self.bar_spacing = bar_spacing.clamped(MIN_BAR_SPACING, MAX_BAR_SPACING);
        self.clamp_offset();
    }

    /// Sets the right offset, clamped to the scroll limits.
    pub fn set_right_offset(&mut self, right_offset: f64) {
        if right_offset.is_nan() {
            return;
        }
        self.right_offset = right_offset;
        self.clamp_offset();
    }

    /// Tells the scale how many bars the series has after its data was replaced.
    ///
    /// The right offset is kept (and clamped). Call [`TimeScale::fit_default`] afterwards to
    /// show new data in the default view.
    pub fn set_bar_count(&mut self, bar_count: usize) {
        self.bar_count = bar_count;
        self.clamp_offset();
    }

    /// Tells the scale that `added` bars were appended to the series.
    ///
    /// When the last bar is in view the view follows: the new last bar takes the screen
    /// position of the old one. When the last bar is scrolled out of view, the bars on
    /// screen stay where they are.
    pub fn bars_appended(&mut self, added: usize) {
        let follows = self.last_bar_in_view();
        self.bar_count = self.bar_count.saturating_add(added);
        if !follows {
            self.right_offset -= added as f64;
        }
        self.clamp_offset();
    }

    /// X of the center of the bar at a (possibly fractional or out-of-range) index. Finite
    /// for every finite index.
    pub fn index_to_x(&self, index: f64) -> f64 {
        let x = self.width - (self.right_index() - index) * self.bar_spacing;
        x.clamped(-f64::MAX, f64::MAX)
    }

    /// Fractional index under an x position. The inverse of [`TimeScale::index_to_x`].
    pub fn x_to_index(&self, x: f64) -> f64 {
        let index = self.right_index() - (self.width - x) / self.bar_spacing;
        index.clamped(-f64::MAX, f64::MAX)
    }

    /// Index of the bar whose center is nearest to `x`, clamped to the series. `None` when
    /// the series is empty or `x` is NaN.
    pub fn nearest_index(&self, x: f64) -> Option<usize> {
        let last = self.bar_count.checked_sub(1)?;
        if x.is_nan() {
            return None;
        }
        let index = self.x_to_index(x).round().clamped(0.0, last as f64);
        Some(index as usize)
    }

    /// Indexes of the bars that intersect the plot, clamped to the series. Empty when the
    /// series is empty, the plot has no width, or no bar is in view. A bar that only touches
    /// an edge of the plot does not count.
    pub fn visible_range(&self) -> Range<usize> {
        let Some((first, last)) = self.visible_logical_range() else {
            return 0..0;
        };
        let count = i64::try_from(self.bar_count).unwrap_or(i64::MAX);
        let first = first.max(0);
        let last = last.min(count - 1);
        if first > last {
            return 0..0;
        }
        match (usize::try_from(first), usize::try_from(last)) {
            (Ok(first), Ok(last)) => first..last + 1,
            _ => 0..0,
        }
    }

    /// First and last logical index whose bar slot intersects the plot, not clamped to the
    /// series: the range also covers the empty space before the first bar and after the last
    /// one. `None` when the plot has no width.
    pub fn visible_logical_range(&self) -> Option<(i64, i64)> {
        if self.width <= 0.0 {
            return None;
        }
        // Bar `i` spans the indexes `i - 0.5 .. i + 0.5`. A fit puts a slot edge exactly on
        // a plot edge, where rounding could let in a bar with nothing to show, so a slot
        // counts only when more than a sliver of it is inside.
        let first = (self.x_to_index(0.0) - 0.5 + SLIVER).floor() + 1.0;
        let last = (self.right_index() + 0.5 - SLIVER).ceil() - 1.0;
        (first <= last).then_some((first as i64, last as i64))
    }

    /// Scrolls by a distance in pixels. A positive `dx` moves the bars to the right, which
    /// brings older bars into view.
    pub fn pan_by_pixels(&mut self, dx: f64) {
        if !dx.is_finite() {
            return;
        }
        self.right_offset -= dx / self.bar_spacing;
        self.clamp_offset();
    }

    /// Multiplies the bar spacing by `factor` and keeps the index under `x` at `x`.
    ///
    /// A factor above one zooms in. The anchor can move when the zoom runs into a scroll
    /// limit. A factor that is not a positive finite number is ignored, and so is a zoom
    /// that a spacing limit leaves at the current spacing: nothing moves, not even by the
    /// rounding of keeping the anchor in place.
    pub fn zoom_at(&mut self, x: f64, factor: f64) {
        if !x.is_finite() || !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let spacing = (self.bar_spacing * factor).clamped(MIN_BAR_SPACING, MAX_BAR_SPACING);
        if spacing == self.bar_spacing {
            return;
        }
        let anchor = self.x_to_index(x);
        self.bar_spacing = spacing;
        self.right_offset = anchor - self.last_index() + (self.width - x) / self.bar_spacing;
        self.clamp_offset();
    }

    /// Multiplies the bar spacing by `factor` and keeps the right edge fixed: the right
    /// offset does not change.
    pub fn zoom_from_right(&mut self, factor: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        self.bar_spacing = (self.bar_spacing * factor).clamped(MIN_BAR_SPACING, MAX_BAR_SPACING);
        self.clamp_offset();
    }

    /// Shows the whole series with a small empty margin on the right.
    ///
    /// When the series is too long to fit at [`MIN_BAR_SPACING`], the newest bars are shown.
    pub fn fit_all(&mut self) {
        self.fit_last(usize::MAX);
    }

    /// Shows the last [`DEFAULT_VISIBLE_BARS`] bars, or all of them when there are fewer.
    /// This is the view for newly loaded data.
    pub fn fit_default(&mut self) {
        self.fit_last(DEFAULT_VISIBLE_BARS);
    }

    /// Shows the last `bars` bars (at least one, at most all) with a small empty margin on
    /// the right. On a plot without width the fit is remembered and applied by
    /// [`TimeScale::set_width`].
    pub fn fit_last(&mut self, bars: usize) {
        if self.width <= 0.0 {
            self.pending_fit = Some(bars);
            return;
        }
        self.pending_fit = None;
        if self.bar_count == 0 {
            self.bar_spacing = DEFAULT_BAR_SPACING;
            self.right_offset = 0.0;
            self.clamp_offset();
            return;
        }
        let shown = bars.clamp(1, self.bar_count) as f64;
        let margin = right_margin_bars(shown);
        self.bar_spacing =
            (self.width / (shown + margin)).clamped(MIN_BAR_SPACING, MAX_BAR_SPACING);
        // The last bar's slot ends half a bar after its center; the margin follows it.
        self.right_offset = margin + 0.5;
        self.clamp_offset();
    }

    /// Shows the bars from index `first` to index `last`, edge to edge: the left edge of
    /// the first bar's slot on the left edge of the plot and the right edge of the last
    /// one's on the right edge. The indexes may lie past either end of the series. When
    /// that many bars do not fit between the spacing limits, the spacing is clamped and
    /// the last bar stays at the right edge. Ignored on a plot without width, and when
    /// `last` is before `first` or either is NaN.
    pub fn show_range(&mut self, first: f64, last: f64) {
        if self.width <= 0.0 || first.is_nan() || last.is_nan() || last < first {
            return;
        }
        self.pending_fit = None;
        let count = last - first + 1.0;
        self.bar_spacing = (self.width / count).clamped(MIN_BAR_SPACING, MAX_BAR_SPACING);
        self.right_offset = last + 0.5 - self.last_index();
        self.clamp_offset();
    }

    /// Index of the last bar as a float; `-1` for an empty series.
    fn last_index(&self) -> f64 {
        self.bar_count as f64 - 1.0
    }

    /// Fractional index at the right edge of the plot.
    fn right_index(&self) -> f64 {
        self.last_index() + self.right_offset
    }

    /// Whether any part of the last bar's slot is inside the plot. The slot reaches half a
    /// bar right of its center, which is `right_offset` bars left of the right edge. The
    /// scroll limits keep it from leaving on the left, and an empty series has no negative
    /// offset, so its first bars count as in view.
    fn last_bar_in_view(&self) -> bool {
        self.right_offset > -0.5
    }

    /// Keeps the right offset inside the scroll limits: the centers of the first and of the
    /// last [`MIN_BARS_IN_VIEW`] bars cannot leave the plot on the far side.
    fn clamp_offset(&mut self) {
        let count = self.bar_count as f64;
        let kept = self.bar_count.min(MIN_BARS_IN_VIEW) as f64;
        let lowest = kept - count;
        let highest = (self.width / self.bar_spacing - kept + 1.0).max(lowest);
        self.right_offset = self.right_offset.clamped(lowest, highest);
    }
}

/// Empty bars to leave right of the last bar when `shown` bars are fitted.
fn right_margin_bars(shown: f64) -> f64 {
    (shown * 0.03).clamped(0.5, 5.0)
}
