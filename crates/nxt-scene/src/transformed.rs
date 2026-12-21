//! The chart types that build their own elements: Renko, Kagi, Line Break and Point &
//! Figure (`nxt_core::Derived`).
//!
//! # Rules
//!
//! - The elements are built from the closes of the bars of the displayed interval, and the
//!   chart shows the elements in their place: the time scale, the crosshair, the readout,
//!   QueryValues, RangeChanged and the indicators count elements, not bars. An indicator is
//!   computed over the elements as if they were bars (its closes are the elements' ends).
//! - An element's time is the time of the bar that made it (one millisecond more for each
//!   further element the same bar made), so the time axis labels an element with that time
//!   and drawings, signals and trading marks, which are placed by time, find the element
//!   of their time.
//! - A new or changed last bar is read again from the state before it: the last element
//!   may grow or change and new ones may come, as from any other bar. Earlier elements are
//!   final. A replay step reads its bar the same way; a step back builds the elements again.
//! - Changing to or from one of these types, or its parameters, builds everything again and
//!   shows the default view of the new elements.
//! - Renko and Line Break are drawn as candles, Kagi as a line of thick (yang, up color) and
//!   thin (yin, down color) pieces, Point & Figure as columns of X (up color) and O (down
//!   color) marks, or as plain columns when a mark would be smaller than [`MIN_MARK`]
//!   device pixels. Only marks whole inside the pane are drawn.

use crate::panes::RIGHT;
use crate::plots::{body_width, px, Plot, Stroke, Trace, EDGE_SLACK, FAR};
use crate::text::LAYERS;
use crate::theme::Palette;
use crate::{interval_bars, Engine};
use core::ops::Range;
use nxt_core::{BoxSize, Clamp, PriceScale, Reversal, Transform, ValueMap};
use nxt_protocol::{
    ChartParams, ChartType, Dash, PathVerb, CHART_MODE_ATR, CHART_MODE_PERCENT, RENKO_WICKS,
};

/// Width of a thick (yang) Kagi line in CSS pixels; a thin one is one device pixel.
const YANG_WIDTH: f32 = 2.0;

/// The smallest Point & Figure mark drawn as a mark, in device pixels, across and up.
pub(crate) const MIN_MARK: f64 = 5.0;

/// The bezier handle of a quarter circle, as a fraction of the radius.
const KAPPA: f64 = 0.552_284_749_8;

/// Most verbs one Path operation of O marks holds: whole marks of six verbs each.
const MAX_MARK_VERBS: usize = 65_532;

/// The lowest and highest box index on screen, with one box more on each side: from the
/// prices at the top and the bottom of the pane. `None` when they are not numbers.
fn visible_boxes(map: ValueMap, price: &PriceScale, size: f64, plot: &Plot) -> Option<(f64, f64)> {
    let edge = |y: f64| map.from_scale(price.y_to_price(y)) / size;
    let (a, b) = (edge(0.0), edge(plot.height()));
    let (lowest, highest) = (a.min(b).floor() - 1.0, a.max(b).ceil() + 1.0);
    (lowest.is_finite() && highest.is_finite()).then_some((lowest, highest))
}

/// What a chart type and its parameters build; `None` for a type that builds nothing.
pub(crate) fn transform_of(chart_type: ChartType, params: ChartParams) -> Option<Transform> {
    match chart_type {
        ChartType::Renko => Some(Transform::Renko {
            size: if params.mode == CHART_MODE_ATR {
                BoxSize::Atr(params.count)
            } else {
                BoxSize::Fixed(params.value)
            },
            wicks: params.flags & RENKO_WICKS != 0,
        }),
        ChartType::Kagi => Some(Transform::Kagi {
            reversal: match params.mode {
                CHART_MODE_ATR => Reversal::Atr(params.count),
                CHART_MODE_PERCENT => Reversal::Percent(params.value),
                _ => Reversal::Fixed(params.value),
            },
        }),
        ChartType::LineBreak => Some(Transform::LineBreak {
            lines: params.count,
        }),
        ChartType::PointFigure => Some(Transform::PointFigure {
            size: params.value,
            reversal: params.count,
        }),
        _ => None,
    }
}

impl Engine {
    /// Builds the elements again from the bars of the displayed interval.
    pub(crate) fn derived_rebuild(&mut self) {
        if let Some(derived) = &mut self.derived {
            derived.rebuild(interval_bars(&self.base, &self.resampled));
        }
    }

    /// Gives the elements the precision of the bars they are built from.
    pub(crate) fn derived_precision(&mut self) {
        let interval = interval_bars(&self.base, &self.resampled);
        let precision = interval
            .price_precision()
            .unwrap_or_else(|| interval.display_precision());
        if let Some(derived) = &mut self.derived {
            derived.set_price_precision(Some(precision));
        }
    }

    /// Everything that counts the shown bars after they became other ones: a derived chart
    /// type came, went or changed its parameters.
    pub(crate) fn derived_replaced(&mut self) {
        self.derived_rebuild();
        self.sources_replaced();
        self.signals_interval_changed();
        self.reset_alerts();
        self.price_decimals = self.displayed().display_precision();
        self.drawings.invalidate();
        self.default_view();
    }

    /// Brings the shown bars, the sources and the view up to date after the bars of the
    /// displayed interval changed at their end: they had `interval_before` bars and the
    /// chart showed `before`.
    pub(crate) fn shown_changed_at_end(&mut self, interval_before: usize, before: usize) {
        let Some(derived) = &mut self.derived else {
            self.sources_follow_end(before.saturating_sub(1));
            self.bars_added_at_end(before);
            return;
        };
        let interval = interval_bars(&self.base, &self.resampled);
        let from = derived.follow_end(interval, interval_before.saturating_sub(1));
        let after = derived.series().len();
        if from + 1 >= before && after >= before {
            self.sources_follow_end(from);
        } else {
            // Elements before the last one were taken back: rare, and computed again.
            self.sources_jumped(from);
        }
        if after < before {
            self.time.set_bar_count(after);
            self.dirty = [true; LAYERS];
        } else {
            self.bars_added_at_end(before);
        }
    }

    /// Whether Point & Figure is drawn with marks: when a box and a slot are both at least
    /// [`MIN_MARK`] device pixels. `false` for the other chart types.
    pub(crate) fn point_figure_marks(&self, visible: &Range<usize>, plot: &Plot) -> bool {
        let (Some(derived), ChartType::PointFigure) = (&self.derived, self.chart_type) else {
            return false;
        };
        let Transform::PointFigure { size, .. } = derived.transform() else {
            return false;
        };
        let ratio = plot.grid.ratio();
        if self.time.bar_spacing() * ratio < MIN_MARK {
            return false;
        }
        let Some(map) = self.main_map_at(visible.start) else {
            return false;
        };
        let price = &self.panes[0].scales[RIGHT].price;
        // No more boxes on screen than rows: in a log scale a box at the top can be large
        // while the boxes lower down are too many to go through.
        match visible_boxes(map, price, size, plot) {
            Some((lowest, highest)) if highest - lowest <= plot.rows => {}
            _ => return false,
        }
        // The box at the top of the last visible column: the smallest one on screen in a
        // log scale is lower, but marks are drawn by box and stay apart.
        let series = derived.series();
        let Some(last) = visible.end.checked_sub(1).and_then(|i| series.bar(i)) else {
            return false;
        };
        let top = price.price_to_y(map.to_scale(last.high));
        let below = price.price_to_y(map.to_scale(last.high - size));
        ((below - top) * ratio).abs() >= MIN_MARK
    }

    /// The line of a Kagi chart over the visible elements and one more on each side: one
    /// stroke for each run of one thickness, cut to the pane.
    pub(crate) fn paint_kagi(&mut self, plot: &Plot, palette: &Palette) {
        let Some(derived) = &self.derived else {
            return;
        };
        let Some((first, last)) = self.time.visible_logical_range() else {
            return;
        };
        let series = derived.series();
        let Some(end) = series.len().checked_sub(1) else {
            return;
        };
        let first = usize::try_from(first.saturating_sub(1).max(0))
            .unwrap_or(0)
            .min(end);
        let last = usize::try_from(last.saturating_add(1).max(0))
            .unwrap_or(0)
            .min(end);
        let Some(map) = self.main_map_at(first) else {
            return;
        };
        let ratio = plot.grid.ratio();
        let price = &self.panes[0].scales[RIGHT].price;
        let time = &self.time;
        // Lines on the centers of device pixels, so that one device pixel wide stays sharp.
        let x = |index: usize| {
            let column = (time.index_to_x(index as f64) * ratio + EDGE_SLACK)
                .floor()
                .clamped(-FAR, FAR);
            plot.grid.css(column + 0.5)
        };
        let y = |value: f64| {
            let at = map.to_scale(value);
            if at.is_finite() {
                plot.grid
                    .css((price.price_to_y(at) * ratio).floor().clamped(-FAR, FAR) + 0.5)
            } else {
                f64::NAN
            }
        };
        let thin = Stroke {
            rgba: palette.down,
            width: plot.line_width(),
            dash: Dash::Solid,
        };
        let thick = Stroke {
            rgba: palette.up,
            width: YANG_WIDTH,
            dash: Dash::Solid,
        };
        let trace = &mut self.scratch.trace;
        let display = &mut self.display;
        // Writes the run so far and starts the next where it ended.
        let mut flush = |trace: &mut Trace, yang: bool| {
            if trace.raw.len() >= 2 {
                trace.stroke(plot, if yang { thick } else { thin }, display);
            }
            let end = trace.raw.last().copied();
            trace.begin();
            trace.raw.extend(end);
        };
        trace.begin();
        let mut yang = derived.kagi(first).is_some_and(|piece| piece.start_yang);
        for index in first..=last {
            let (Some(line), Some(piece)) = (series.bar(index), derived.kagi(index)) else {
                continue;
            };
            let at = x(index);
            // After the first line this point ends the step across from the line before,
            // at the height where that line ended.
            trace.raw.push([at, y(line.open)]);
            if piece.start_yang != yang {
                flush(trace, yang);
                yang = piece.start_yang;
            }
            if piece.end_yang != piece.start_yang && piece.switch.is_finite() {
                trace.raw.push([at, y(piece.switch)]);
                flush(trace, yang);
                yang = piece.end_yang;
            }
            trace.raw.push([at, y(line.close)]);
        }
        flush(trace, yang);
        trace.begin();
    }

    /// The X and O marks of a Point & Figure chart, box by box, over the visible columns.
    pub(crate) fn paint_marks(&mut self, visible: &Range<usize>, plot: &Plot, palette: &Palette) {
        let Some(derived) = &self.derived else {
            return;
        };
        let Transform::PointFigure { size, .. } = derived.transform() else {
            return;
        };
        let Some(map) = self.main_map_at(visible.start) else {
            return;
        };
        let ratio = plot.grid.ratio();
        let price = &self.panes[0].scales[RIGHT].price;
        let time = &self.time;
        let row = |value: f64| {
            let at = map.to_scale(value);
            if at.is_finite() {
                (price.price_to_y(at) * ratio).round().clamped(-FAR, FAR)
            } else {
                FAR
            }
        };
        let Some((lowest, highest)) = visible_boxes(map, price, size, plot) else {
            return;
        };
        let slot = time.bar_spacing() * ratio;
        let half = (body_width(slot) - 1.0) / 2.0;
        let line = plot.line;
        let css = |device: f64| plot.grid.css(device);
        let crosses = &mut self.scratch.lines;
        crosses.clear();
        let verbs = &mut self.scratch.verbs;
        verbs.clear();
        let points = &mut self.scratch.points;
        points.clear();
        let display = &mut self.display;
        let mut flush_marks = |verbs: &mut Vec<PathVerb>, points: &mut Vec<[f32; 2]>| {
            if !verbs.is_empty() {
                display.path(0, palette.down, px(css(line)), Dash::Solid, verbs, points);
            }
            verbs.clear();
            points.clear();
        };
        for (index, column) in derived
            .series()
            .bars(visible.clone())
            .enumerate()
            .map(|(k, bar)| (visible.start + k, bar))
        {
            let center = (time.index_to_x(index as f64) * ratio + EDGE_SLACK)
                .floor()
                .clamped(-FAR, FAR)
                + 0.5;
            let up = column.close > column.open;
            let first = (column.low / size).round().max(lowest);
            let end = (column.high / size).round().min(highest + 1.0);
            let mut k = first;
            while k < end {
                let top = row((k + 1.0) * size);
                let bottom = row(k * size);
                k += 1.0;
                if bottom - top < 2.0 {
                    continue;
                }
                let (y0, y1) = (top + line, bottom - line);
                // No wider than high: a mark is a square, or narrower in a narrow slot.
                let across = half.min((y1 - y0) / 2.0);
                let (x0, x1) = (center - across, center + across);
                // Only whole marks: one cut by the edge of the pane is left out.
                if x0 < 0.0 || x1 > plot.columns || y0 < 0.0 || y1 > plot.rows {
                    continue;
                }
                let point = |x: f64, y: f64| [px(css(x + plot.left)), px(css(y + plot.top))];
                if up {
                    let [ax, ay] = point(x0, y0);
                    let [bx, by] = point(x1, y1);
                    crosses.push([ax, ay, bx, by]);
                    let [ax, ay] = point(x0, y1);
                    let [bx, by] = point(x1, y0);
                    crosses.push([ax, ay, bx, by]);
                } else {
                    if verbs.len() + 6 > MAX_MARK_VERBS {
                        flush_marks(verbs, points);
                    }
                    let (cx, cy) = (center, (y0 + y1) / 2.0);
                    let (rx, ry) = (across.max(1.0), ((y1 - y0) / 2.0).max(1.0));
                    let at = |u: f64, v: f64| point(cx + u * rx, cy + v * ry);
                    verbs.extend([
                        PathVerb::Move,
                        PathVerb::Cubic,
                        PathVerb::Cubic,
                        PathVerb::Cubic,
                        PathVerb::Cubic,
                        PathVerb::Close,
                    ]);
                    points.extend([
                        at(1.0, 0.0),
                        at(1.0, KAPPA),
                        at(KAPPA, 1.0),
                        at(0.0, 1.0),
                        at(-KAPPA, 1.0),
                        at(-1.0, KAPPA),
                        at(-1.0, 0.0),
                        at(-1.0, -KAPPA),
                        at(-KAPPA, -1.0),
                        at(0.0, -1.0),
                        at(KAPPA, -1.0),
                        at(1.0, -KAPPA),
                        at(1.0, 0.0),
                    ]);
                }
            }
        }
        flush_marks(verbs, points);
        if !crosses.is_empty() {
            self.display
                .lines(palette.up, plot.line_width(), Dash::Solid, crosses);
        }
    }
}
