//! What the host sets about the view and the writing of the chart: the visible time range,
//! the range of a price scale, the price precision, the calendar and the side of the price
//! axis; and the PanesChanged event that reports the panes and their scales.

use nxt_core::{Clamp, ScaleMode, ValueMap};
use nxt_protocol::{Calendar, PaneState, ScaleState, Side, PRICE_PRECISION_AUTO};

use crate::panes::{LEFT, RIGHT};
use crate::{shown, Engine, LAYERS};

/// The scale mode as the wire names it.
fn wire_mode(mode: ScaleMode) -> nxt_protocol::ScaleMode {
    match mode {
        ScaleMode::Normal => nxt_protocol::ScaleMode::Normal,
        ScaleMode::Log => nxt_protocol::ScaleMode::Log,
        ScaleMode::Percent => nxt_protocol::ScaleMode::Percent,
        ScaleMode::Indexed => nxt_protocol::ScaleMode::Indexed,
    }
}

/// A value of a scale's own units in the units of its axis labels, kept finite: the top
/// of a log scale may be past what an `f64` holds.
fn label_units(mode: ScaleMode, scaled: f64) -> f64 {
    let value = match mode {
        ScaleMode::Log => ValueMap::new(mode, 1.0).map_or(scaled, |map| map.from_scale(scaled)),
        _ => scaled,
    };
    if value.is_nan() {
        0.0
    } else {
        value.clamped(f64::MIN, f64::MAX)
    }
}

impl Engine {
    /// Shows the bars from the first at or after `from_ms` to the last at or before `to_ms`.
    /// Kept for later while the chart has no bars or no width.
    pub(crate) fn set_visible_range(&mut self, from_ms: i64, to_ms: i64) {
        let series = shown(&self.base, &self.resampled, &self.derived);
        if series.is_empty() || self.time.width() <= 0.0 {
            self.wanted_range = Some((from_ms, to_ms));
            return;
        }
        self.wanted_range = None;
        self.show_times(from_ms, to_ms);
        // Shown again when the plot's width changes, until the user pans or zooms.
        self.sticky = Some(crate::Fit::Range(from_ms, to_ms));
    }

    /// Shows the bars between two times across the plot.
    pub(crate) fn show_times(&mut self, from_ms: i64, to_ms: i64) {
        let series = shown(&self.base, &self.resampled, &self.derived);
        let (Some(first), Some(after)) = (
            series.first_logical_at_or_after(from_ms),
            series.first_logical_at_or_after(to_ms.saturating_add(1)),
        ) else {
            return;
        };
        let last = after.saturating_sub(1);
        if last < first {
            return;
        }
        self.time.show_range(first as f64, last as f64);
    }

    /// Applies a visible range that waited for bars or for a width.
    pub(crate) fn apply_wanted_range(&mut self) {
        if let Some((from_ms, to_ms)) = self.wanted_range {
            self.tracked(|engine| engine.set_visible_range(from_ms, to_ms));
        }
    }

    /// Sets the range of one price scale, in the units of its labels, or makes it
    /// automatic. A log scale ignores a range that reaches 0 or below.
    pub(crate) fn set_price_range(&mut self, pane_id: u32, side: Side, range: Option<(f64, f64)>) {
        let Some(at) = self.pane_index(pane_id) else {
            return;
        };
        let index = match side {
            Side::Right => RIGHT,
            Side::Left => LEFT,
        };
        let scale = &mut self.panes[at].scales[index];
        match range {
            None => scale.price.set_auto(),
            Some((from, to)) => {
                if scale.mode == ScaleMode::Log {
                    if from <= 0.0 || to <= 0.0 {
                        return;
                    }
                    scale.price.set_range(from.ln(), to.ln());
                } else {
                    scale.price.set_range(from, to);
                }
            }
        }
    }

    /// The precision that wins: SetPricePrecision's, then SetBars', then SetSymbol's.
    pub(crate) fn effective_precision(&self) -> Option<u8> {
        self.forced_precision
            .or(self.bars_precision)
            .or(self.symbol_precision)
    }

    /// Gives the series the precision that wins and works out the decimals of the prices.
    pub(crate) fn apply_precision(&mut self) {
        // The decoders have checked every precision, so this succeeds.
        let _ = self.base.set_price_precision(self.effective_precision());
        if let Some(resampled) = &mut self.resampled {
            resampled.set_price_precision(self.base.price_precision());
        }
        self.derived_precision();
        self.price_decimals = self.displayed().display_precision();
        self.dirty = [true; LAYERS];
    }

    pub(crate) fn set_price_precision(&mut self, precision: u32) {
        self.forced_precision = if precision == PRICE_PRECISION_AUTO {
            None
        } else {
            u8::try_from(precision).ok()
        };
        self.apply_precision();
    }

    pub(crate) fn set_calendar(&mut self, calendar: Calendar) {
        let calendar = match calendar {
            Calendar::Gregorian => nxt_core::Calendar::Gregorian,
            Calendar::Jalali => nxt_core::Calendar::Jalali,
        };
        if calendar != self.calendar {
            self.calendar = calendar;
            self.dirty = [true; LAYERS];
        }
    }

    pub(crate) fn set_price_axis_side(&mut self, side: Side) {
        let left = side == Side::Left;
        if left != self.axis_left {
            self.axis_left = left;
            // The two axes trade places and widths.
            std::mem::swap(&mut self.axis_width, &mut self.left_width);
            self.layout = crate::Layout::new(
                self.width,
                self.height,
                self.dpr,
                self.axis_width,
                self.left_width,
            );
            self.apply_layout();
            self.dirty = [true; LAYERS];
            self.drawings.invalidate();
        }
    }

    /// Whether the scales of `side` (0 right, 1 left) are drawn on the right of the plot.
    pub(crate) fn drawn_right(&self, side: usize) -> bool {
        (side == RIGHT) != self.axis_left
    }

    /// The side of the scales drawn on the right of the plot, or on its left.
    pub(crate) fn side_drawn(&self, right: bool) -> usize {
        if right != self.axis_left {
            RIGHT
        } else {
            LEFT
        }
    }

    /// Sends a PanesChanged when the panes, their weights, the modes of their scales, or
    /// whether a scale is automatic and the range of a manual one, differ from what was
    /// last reported. A new engine counts as reported.
    pub(crate) fn report_panes(&mut self) {
        let mut now = std::mem::take(&mut self.panes_scratch);
        now.clear();
        now.extend(self.panes.iter().map(|pane| {
            let scale = |k: usize| {
                let scale = &pane.scales[k];
                let auto = scale.price.is_auto();
                let (from, to) = if auto {
                    (0.0, 0.0)
                } else {
                    (
                        label_units(scale.mode, scale.price.min()),
                        label_units(scale.mode, scale.price.max()),
                    )
                };
                ScaleState {
                    mode: wire_mode(scale.mode),
                    auto,
                    from,
                    to,
                }
            };
            PaneState {
                pane_id: pane.id,
                // As the wire has it: finite and above 0.
                weight: (pane.weight as f32).clamped(f32::MIN_POSITIVE, f32::MAX),
                scales: [scale(RIGHT), scale(LEFT)],
            }
        }));
        if now != self.panes_report {
            self.pending.panes_changed(&now);
            std::mem::swap(&mut now, &mut self.panes_report);
        }
        self.panes_scratch = now;
    }
}

/// What a new engine has reported: one pane, id 0, weight 3, every scale normal and
/// automatic.
pub(crate) fn first_report() -> Vec<PaneState> {
    let auto = ScaleState {
        mode: nxt_protocol::ScaleMode::Normal,
        auto: true,
        from: 0.0,
        to: 0.0,
    };
    vec![PaneState {
        pane_id: 0,
        weight: crate::panes::MAIN_PANE_WEIGHT as f32,
        scales: [auto, auto],
    }]
}
