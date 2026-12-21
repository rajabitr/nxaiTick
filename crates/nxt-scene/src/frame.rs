//! Builds the two layers of a frame from the engine's state.
//!
//! Everything is first worked out in whole device pixels and then written in CSS pixels,
//! so that every edge a host paints lands on a device pixel whatever the device pixel
//! ratio is. A host does not round anything.

use core::ops::Range;

use crate::layout::{AXIS_PADDING, MAX_SIDE, MIN_PRICE_AXIS_WIDTH, TIME_AXIS_HEIGHT};
use crate::panes::{LEFT, RIGHT};
use crate::plots::{body_width, px, trace_line, Place, Plot, Stroke, Trace, EDGE_SLACK, FAR};
use crate::sources::{Body, Source};
use crate::text::{FONT, FONT_SIZE};
use crate::theme::{half_alpha, with_alpha, Palette};
use crate::{shown, Engine, VOLUME_FRACTION};
use nxt_core::{
    format_date_time_in, format_price, format_time_tick_in, format_volume, log_ticks, price_ticks,
    time_ticks_in_calendar, Bar, Clamp, LogTick, ScaleMode, Series, TimeTick, ValueMap,
    DEFAULT_PRICE_TICK_SPACING, DEFAULT_TIME_TICK_SPACING,
};
use nxt_indicators::{FillKind, PlotKind};
use nxt_protocol::{Align, Baseline, ChartType, Dash, DisplayList, FeedState, TextStyle};

/// Layer numbers.
use crate::{BASE, OVERLAY};

/// Height of the last-price tag and of the crosshair's price label, in CSS pixels.
const PRICE_LABEL_HEIGHT: f64 = 18.0;
/// Height of the crosshair's time label, in CSS pixels.
const TIME_LABEL_HEIGHT: f64 = 20.0;
/// Space left and right of the text in the crosshair's time label, in CSS pixels.
const TIME_LABEL_PADDING: f64 = 6.0;
/// A price label is drawn only when its middle is at least this far from the top and the
/// bottom of its pane, so that the text is never cut.
const PRICE_LABEL_CLEARANCE: f64 = 7.0;

/// Where the readout starts, from the top-left corner of the plot, and its middle line.
const READOUT_X: f64 = 8.0;
const READOUT_Y: f64 = 14.0;
/// Space between a letter of the readout and its number, and between two groups.
const READOUT_LETTER_GAP: f64 = 4.0;
const READOUT_GROUP_GAP: f64 = 10.0;
/// The readout is left out of a plot lower than this.
const READOUT_MIN_HEIGHT: f64 = 24.0;
/// Distance between two lines of the legend.
const LEGEND_STEP: f64 = 18.0;

/// Narrowest body that is drawn as a body, in device pixels. Below it a bar is one column.
const MIN_BODY: f64 = 3.0;

/// Width of the line of the line chart types, in CSS pixels.
const MAIN_LINE_WIDTH: f32 = 2.0;

/// A profile is at most this share of the plot's width.
const PROFILE_WIDTH: f64 = 0.25;

/// Written for a value that is missing.
const NO_VALUE: &str = "\u{2205}";
/// Alpha of the shade over the bars after the one a pick would start a replay from.
const PICK_SHADE: u8 = 0x22;
/// Half the width, and the height, of the replay's mark on the time axis.
const REPLAY_MARK: f64 = 5.0;

/// One label of a price axis.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AxisTick {
    pane: usize,
    side: usize,
    /// Where it is, in the scale's units.
    at: f64,
    /// What it says.
    value: f64,
    decimals: u8,
}

/// Buffers that are filled and emptied by every frame and keep their allocations.
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    /// Wicks and bodies, by direction: up, down.
    candles: [Vec<[f32; 4]>; 2],
    /// Volume columns, by direction: up, down.
    volume: [Vec<[f32; 4]>; 2],
    /// Rectangles of plots, in up to four colors.
    rects: [Vec<[f32; 4]>; 4],
    pub(crate) lines: Vec<[f32; 4]>,
    ticks: Vec<TimeTick>,
    axis: Vec<AxisTick>,
    log: Vec<LogTick>,
    label: String,
    pub(crate) trace: Trace,
    /// Points of the Kagi line and of the O marks of Point & Figure.
    pub(crate) points: Vec<[f32; 2]>,
    /// Verbs of the O marks of Point & Figure.
    pub(crate) verbs: Vec<nxt_protocol::PathVerb>,
    /// The `dot` tool's crosshair.
    pub(crate) dot: nxt_drawings::geom::Geometry,
}

fn style(rgba: u32, align: Align) -> TextStyle {
    TextStyle {
        rgba,
        font: FONT,
        size: FONT_SIZE,
        align,
        baseline: Baseline::Middle,
    }
}

/// The largest of `values`, which are finite. Written with `f64::max` and not with a
/// comparison and an assignment: prices wander, so a branch here is mispredicted again and
/// again, and that was most of the time of a frame with folded columns.
fn fold_max(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

/// The smallest of `values`. See [`fold_max`].
fn fold_min(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::INFINITY, f64::min)
}

/// The bars that share one device pixel column.
#[derive(Debug, Clone, Copy)]
struct Column {
    at: f64,
    high: f64,
    low: f64,
    open: f64,
    close: f64,
    volume: f64,
}

/// Appends `value` with `decimals` decimals, and a plus sign in front of a number that is
/// above zero as printed.
fn push_signed(out: &mut String, value: f64, decimals: u8) {
    let start = out.len();
    format_price(out, value, decimals);
    let shows = out
        .get(start..)
        .is_some_and(|text| text.bytes().any(|byte| (b'1'..=b'9').contains(&byte)));
    if value > 0.0 && shows {
        out.insert(start, '+');
    }
}

/// Writes a value of a scale in the scale's units: a price, a percentage with its sign, or
/// an indexed value.
fn scale_label(out: &mut String, mode: ScaleMode, value: f64, decimals: u8) {
    format_price(out, value, decimals);
    if mode == ScaleMode::Percent {
        out.push('%');
    }
}

/// The lowest and highest finite values seen.
#[derive(Debug, Clone, Copy)]
struct Extent {
    low: f64,
    high: f64,
}

impl Extent {
    const EMPTY: Extent = Extent {
        low: f64::INFINITY,
        high: f64::NEG_INFINITY,
    };

    fn add(&mut self, value: f64) {
        if value.is_finite() {
            self.low = self.low.min(value);
            self.high = self.high.max(value);
        }
    }

    fn range(self) -> Option<(f64, f64)> {
        (self.low <= self.high).then_some((self.low, self.high))
    }
}

/// The readout as it is written from left to right.
struct Row {
    x: f64,
    /// Nothing may reach beyond this.
    limit: f64,
    y: f32,
    value_rgba: u32,
    /// Set when a group did not fit; nothing is written after it.
    full: bool,
}

/// Whether a chart type draws a line through the closes.
fn is_line_type(chart_type: ChartType) -> bool {
    matches!(
        chart_type,
        ChartType::Line | ChartType::StepLine | ChartType::Area | ChartType::Baseline
    )
}

/// Whether a chart type is fitted on the closes only.
fn fits_closes(chart_type: ChartType) -> bool {
    is_line_type(chart_type) || chart_type == ChartType::Columns
}

/// The first and the last bar position to draw: the visible ones and one more on each
/// side, so that lines run on to the edges.
fn positions(logical: Option<(i64, i64)>) -> Option<(i64, i64)> {
    const LIMIT: i64 = 1 << 40;
    logical.map(|(first, last)| {
        (
            first.saturating_sub(1).clamp(-LIMIT, LIMIT),
            last.saturating_add(1).clamp(-LIMIT, LIMIT),
        )
    })
}

/// The value of `values` drawn at bar position `p` with `offset`, or NaN.
fn at_position(values: &[f64], offset: i32, position: i64) -> f64 {
    let index = position - i64::from(offset);
    usize::try_from(index)
        .ok()
        .and_then(|i| values.get(i))
        .copied()
        .unwrap_or(f64::NAN)
}

impl Engine {
    /// The plot of pane `k` as a grid of device pixels.
    pub(crate) fn pane_plot(&self, k: usize) -> Plot {
        let grid = self.layout.grid;
        let (top, rows) = self
            .panes
            .get(k)
            .map_or((0.0, 0.0), |pane| (pane.top, pane.rows));
        Plot {
            grid,
            left: grid.device(self.layout.plot_left).round(),
            top,
            columns: grid.device(self.layout.plot_width).round(),
            rows,
            line: grid.line_width(),
        }
    }

    /// The whole plot, every pane and separator, as a grid of device pixels.
    fn whole_plot(&self) -> Plot {
        let grid = self.layout.grid;
        Plot {
            grid,
            left: grid.device(self.layout.plot_left).round(),
            top: 0.0,
            columns: grid.device(self.layout.plot_width).round(),
            rows: grid.device(self.layout.plot_height).round(),
            line: grid.line_width(),
        }
    }

    /// The bars the main series is drawn from: the displayed bars, or their Heikin Ashi
    /// bars.
    pub(crate) fn drawn(&self) -> &Series {
        if self.chart_type == ChartType::HeikinAshi {
            self.heikin.series()
        } else {
            shown(&self.base, &self.resampled, &self.derived)
        }
    }

    /// The map of the main series on a scale in `mode`: the base of percent and indexed
    /// modes is the close of the first visible bar.
    fn main_map(&self, mode: ScaleMode, first: usize) -> Option<ValueMap> {
        let base = self.drawn().close(first).unwrap_or(f64::NAN);
        ValueMap::new(mode, base)
    }

    /// The map of the main series on the main pane's right scale, as [`Self::main_map`].
    pub(crate) fn main_map_at(&self, first: usize) -> Option<ValueMap> {
        self.main_map(self.panes[0].scales[RIGHT].mode, first)
    }

    /// The map of a source on a scale in `mode`: the base is its first value at or after
    /// the first visible bar.
    pub(crate) fn source_map(
        source: &Source,
        mode: ScaleMode,
        visible: &Range<usize>,
    ) -> Option<ValueMap> {
        if !mode.needs_base() {
            return ValueMap::new(mode, 1.0);
        }
        let base = (visible.start..visible.end.max(visible.start + 1))
            .map(|position| source.value_at(0, position))
            .find(|value| value.is_finite())
            .unwrap_or(f64::NAN);
        ValueMap::new(mode, base)
    }

    /// The lowest and highest price of the main series over `visible`, as drawn.
    fn main_extent(&self, visible: Range<usize>) -> Option<(f64, f64)> {
        let series = self.drawn();
        if !fits_closes(self.chart_type) {
            return series.high_low(visible);
        }
        let mut extent = Extent::EMPTY;
        for run in series.runs(visible) {
            extent.add(fold_min(run.close));
            extent.add(fold_max(run.close));
        }
        extent.range()
    }

    /// Fits every automatic scale to what is drawn on it over the visible bars, and marks
    /// the scales that have something on them.
    fn fit_scales(&mut self, visible: &Range<usize>) {
        let logical = self.time.visible_logical_range();
        for k in 0..self.panes.len() {
            for side in [RIGHT, LEFT] {
                let mode = self.panes[k].scales[side].mode;
                let mut extent = Extent::EMPTY;
                let mut used = false;
                if k == 0 && side == RIGHT {
                    used = true;
                    if let (Some(map), Some((low, high))) = (
                        self.main_map(mode, visible.start),
                        self.main_extent(visible.clone()),
                    ) {
                        extent.add(map.to_scale(low));
                        extent.add(map.to_scale(high));
                    }
                }
                let pane_id = self.panes[k].id;
                for source in &self.sources {
                    if source.pane != pane_id || source.side != side {
                        continue;
                    }
                    used = true;
                    if let Some(map) = Self::source_map(source, mode, visible) {
                        source_extent(source, map, logical, &mut extent);
                    }
                }
                let scale = &mut self.panes[k].scales[side];
                scale.used = used;
                if used && scale.price.is_auto() {
                    scale.price.fit(extent.range());
                }
            }
        }
    }

    /// Chooses the ticks of every scale in use, into the scratch list.
    fn choose_ticks(&mut self) {
        self.scratch.axis.clear();
        let grid = self.layout.grid;
        for k in 0..self.panes.len() {
            let height = self.panes[k].height_css(grid);
            for side in [RIGHT, LEFT] {
                let scale = &self.panes[k].scales[side];
                if !scale.used || height <= 0.0 {
                    continue;
                }
                let (min, max) = (scale.price.min(), scale.price.max());
                let decimals = if scale.mode == ScaleMode::Log {
                    log_ticks(
                        min,
                        max,
                        height,
                        DEFAULT_PRICE_TICK_SPACING,
                        &mut self.scratch.log,
                    );
                    for tick in &self.scratch.log {
                        self.scratch.axis.push(AxisTick {
                            pane: k,
                            side,
                            at: ValueMap::new(ScaleMode::Log, 1.0)
                                .map_or(f64::NAN, |map| map.to_scale(tick.value)),
                            value: tick.value,
                            decimals: tick.decimals,
                        });
                    }
                    self.scratch.log.iter().map(|t| t.decimals).max()
                } else {
                    let ticks = price_ticks(min, max, height, DEFAULT_PRICE_TICK_SPACING);
                    for value in ticks.iter() {
                        self.scratch.axis.push(AxisTick {
                            pane: k,
                            side,
                            at: value,
                            value,
                            decimals: ticks.decimals(),
                        });
                    }
                    (!ticks.is_empty()).then(|| ticks.decimals())
                };
                if let Some(decimals) = decimals {
                    self.panes[k].scales[side].decimals = decimals;
                }
            }
        }
        // The main scale prints prices with the series' precision when it has one.
        let main = &self.panes[0].scales[RIGHT];
        if main.mode == ScaleMode::Normal {
            let from_ticks = self
                .scratch
                .axis
                .iter()
                .find(|tick| tick.pane == 0 && tick.side == RIGHT)
                .map(|tick| tick.decimals);
            self.decimals = self
                .drawn()
                .price_precision()
                .or(from_ticks)
                .unwrap_or(self.decimals);
            for tick in &mut self.scratch.axis {
                if tick.pane == 0 && tick.side == RIGHT {
                    tick.decimals = self.decimals;
                }
            }
        }
    }

    /// Decimals of the values of a scale in its labels and tags: the series' prices on
    /// the main scale, at least two elsewhere.
    fn tag_decimals(&self, pane: usize, side: usize) -> u8 {
        let scale = &self.panes[pane].scales[side];
        if pane == 0 && side == RIGHT && matches!(scale.mode, ScaleMode::Normal | ScaleMode::Log) {
            self.price_decimals
        } else {
            scale.decimals.max(2)
        }
    }

    /// The width a price axis needs: room for the widest label the visible ranges of its
    /// scales can produce, with every digit counted as the widest digit, so that the axis
    /// does not move when only the digits of the labels change. 0 for an axis with no
    /// scale in use on that side.
    fn wanted_axis_width(&mut self, side: usize) -> f64 {
        if shown(&self.base, &self.resampled, &self.derived).is_empty() {
            return if side == RIGHT {
                MIN_PRICE_AXIS_WIDTH
            } else {
                0.0
            };
        }
        let mut widest: f64 = 0.0;
        let mut any = false;
        for k in 0..self.panes.len() {
            let scale = &self.panes[k].scales[side];
            if !scale.used {
                continue;
            }
            any = true;
            let mode = scale.mode;
            let ends = [scale.price.min(), scale.price.max()];
            let main = k == 0 && side == RIGHT && mode == ScaleMode::Normal;
            let decimals = if main {
                [self.decimals, self.price_decimals]
            } else {
                [scale.decimals, self.tag_decimals(k, side)]
            };
            for decimals in decimals {
                for end in ends {
                    let value = match mode {
                        ScaleMode::Log => {
                            ValueMap::new(mode, 1.0).map_or(end, |map| map.from_scale(end))
                        }
                        _ => end,
                    };
                    let label = &mut self.scratch.label;
                    label.clear();
                    scale_label(label, mode, value, decimals);
                    widest = widest.max(self.text.steady_width(&mut self.pending, BASE, label));
                }
            }
        }
        if !any {
            return 0.0;
        }
        // On a narrow chart the right axis leaves at least half of the width to the plot,
        // and the left one a quarter of it more.
        let share = if side == RIGHT { 2.0 } else { 4.0 };
        let most = (self.layout.width / share).floor();
        (widest + 2.0 * AXIS_PADDING)
            .ceil()
            .min(most)
            .max(MIN_PRICE_AXIS_WIDTH)
    }

    /// Settles the layout for a base layer: fits the price scales to the visible bars when
    /// they are automatic, chooses the price ticks and gives the price axes the widths
    /// their labels need. Returns whether there is anything to draw, and the visible bars.
    ///
    /// The axis widths decide the plot width, which decides the visible bars, which decide
    /// the price ranges and so the labels. One more round settles it nearly always; after
    /// that the axes may only grow, which ends the search.
    fn arrange(&mut self) -> (bool, Range<usize>) {
        let mut round = 0;
        loop {
            self.apply_layout();
            let visible = self.time.visible_range();
            self.fit_scales(&visible);
            let drawing = !shown(&self.base, &self.resampled, &self.derived).is_empty()
                && self.layout.has_plot();
            if drawing {
                self.choose_ticks();
            } else {
                self.scratch.axis.clear();
            }
            // The axis drawn on the right is that of the right scales, or of the left ones
            // when the price axis is on the left.
            let mut right = self.wanted_axis_width(self.side_drawn(true));
            let mut left = self.wanted_axis_width(self.side_drawn(false));
            let settled = (right == self.axis_width && left == self.left_width)
                || (round > 0 && right <= self.axis_width && left <= self.left_width);
            if settled || round == 2 {
                return (drawing, visible);
            }
            if round > 0 {
                right = right.max(self.axis_width);
                left = left.max(self.left_width);
            }
            self.axis_width = right;
            self.left_width = left;
            self.layout = crate::Layout::new(self.width, self.height, self.dpr, right, left);
            round += 1;
        }
    }

    /// Paints layer 0: background, grid, volume, the main series, the sources, axes and
    /// the last-price tag.
    pub(crate) fn paint_base(&mut self) {
        self.text.start_layer(BASE);
        if !shown(&self.base, &self.resampled, &self.derived).is_empty() {
            // Numbers change with every pointer move; their characters are asked for once,
            // with the first frame that shows data.
            self.text.ask_glyphs(&mut self.pending);
        }
        let (drawing, visible) = self.arrange();
        let palette = self.palette;
        let layout = self.layout;
        let grid = layout.grid;
        let whole = self.whole_plot();

        self.display.layer(BASE as u32, true);
        // Up to the next device pixel, so that a surface the host rounded up is covered.
        let side = |value: f32| px(grid.ceil(f64::from(value).clamped(0.0, MAX_SIDE)));
        self.display.rect_batch(
            palette.background,
            &[[0.0, 0.0, side(self.width), side(self.height)]],
        );
        if !layout.has_plot() {
            return;
        }

        // The last close and where it is drawn, when it is inside the visible range.
        let main_mode = self.panes[0].scales[RIGHT].mode;
        let last = self.drawn().last();
        let main_map = self.main_map(main_mode, visible.start);
        let last_scaled = last
            .zip(main_map)
            .map(|(bar, map)| map.to_scale(bar.close))
            .filter(|&at| {
                let price = &self.panes[0].scales[RIGHT].price;
                at >= price.min() && at <= price.max()
            });
        let last_y = last_scaled.map(|at| self.panes[0].scales[RIGHT].price.price_to_y(at));
        let last_rgba = match last {
            Some(_) if is_line_type(self.chart_type) || self.chart_type == ChartType::HighLow => {
                palette.line
            }
            Some(bar) if bar.close < bar.open => palette.down,
            _ => palette.up,
        };

        if drawing {
            self.scratch.ticks.clear();
            if let Some(range) = self.time.visible_logical_range() {
                time_ticks_in_calendar(
                    shown(&self.base, &self.resampled, &self.derived),
                    &self.zone,
                    self.calendar,
                    range,
                    self.time.bar_spacing(),
                    DEFAULT_TIME_TICK_SPACING,
                    &mut self.scratch.ticks,
                );
            }
            for k in 0..self.panes.len() {
                let plot = self.pane_plot(k);
                if plot.rows <= 0.0 {
                    continue;
                }
                self.display.clip_set(
                    plot.x0(),
                    plot.y0(),
                    px(layout.plot_width),
                    plot.y1() - plot.y0(),
                );
                self.paint_grid(k, &plot, &palette);
                if k == 0 {
                    self.paint_main(&visible, &plot, &palette);
                }
                self.paint_sources(k, &visible, &plot, &palette);
                if k == 0 {
                    // The dotted line of the last price. A close on the lowest price of
                    // the range is drawn in the last row of the pane.
                    if let Some(y) = last_y {
                        let row = (grid.device(y) + EDGE_SLACK).floor().min(plot.rows - 1.0);
                        if let Some(y) = plot.horizontal(grid.css(row + 0.5)) {
                            self.display.lines(
                                last_rgba,
                                plot.line_width(),
                                Dash::Dotted,
                                &[[plot.x0(), y, plot.x1(), y]],
                            );
                        }
                    }
                }
                self.display.clip_clear();
            }
        }

        // The separators start on the first device pixel outside the plot.
        let x = px(grid.css(whole.left + whole.columns + whole.line / 2.0));
        let y = px(grid.css(whole.rows + whole.line / 2.0));
        let lines = &mut self.scratch.lines;
        lines.clear();
        lines.push([x, 0.0, x, px(layout.plot_height)]);
        lines.push([0.0, y, px(layout.width), y]);
        if whole.left > 0.0 {
            let x = px(grid.css(whole.left - whole.line / 2.0));
            lines.push([x, 0.0, x, px(layout.plot_height)]);
        }
        for pane in self.panes.iter().take(self.panes.len().saturating_sub(1)) {
            let y = px(grid.css(pane.top + pane.rows + whole.line / 2.0));
            lines.push([0.0, y, px(layout.width), y]);
        }
        self.display
            .lines(palette.separator, whole.line_width(), Dash::Solid, lines);

        if !drawing {
            return;
        }
        let tag = last_y.and_then(|y| self.price_tag_top(0, y));
        self.price_labels(tag, &palette);
        self.time_labels(&palette);
        if let (Some(y), Some(at)) = (last_y, last_scaled) {
            self.scratch.label.clear();
            self.write_tag_label(0, RIGHT, at);
            self.price_tag(0, RIGHT, y, last_rgba, palette.last_label_text);
        }
    }

    /// The grid of pane `k`: a horizontal line at every tick of its scale (the right one,
    /// or the left one when only that is in use), a vertical one at every time tick.
    fn paint_grid(&mut self, k: usize, plot: &Plot, palette: &Palette) {
        let pane = &self.panes[k];
        let side = if pane.scales[RIGHT].used || !pane.scales[LEFT].used {
            RIGHT
        } else {
            LEFT
        };
        let price = &pane.scales[side].price;
        let lines = &mut self.scratch.lines;
        lines.clear();
        for tick in &self.scratch.axis {
            if tick.pane == k && tick.side == side {
                if let Some(y) = plot.horizontal(price.price_to_y(tick.at)) {
                    lines.push([plot.x0(), y, plot.x1(), y]);
                }
            }
        }
        for tick in &self.scratch.ticks {
            if let Some(x) = plot.vertical(self.time.index_to_x(tick.index as f64)) {
                lines.push([x, plot.y0(), x, plot.y1()]);
            }
        }
        if !lines.is_empty() {
            self.display
                .lines(palette.grid, plot.line_width(), Dash::Solid, lines);
        }
    }

    /// The main series and its volume, in the main pane.
    fn paint_main(&mut self, visible: &Range<usize>, plot: &Plot, palette: &Palette) {
        let line_type = is_line_type(self.chart_type);
        let kagi = self.chart_type == ChartType::Kagi;
        let marks = self.point_figure_marks(visible, plot);
        self.series_rects(visible.clone(), plot, !line_type && !kagi && !marks);
        let (up, down) = if self.chart_type == ChartType::HighLow {
            (palette.line, palette.line)
        } else {
            (palette.up, palette.down)
        };
        let batches = [
            (&self.scratch.volume[0], palette.volume_up),
            (&self.scratch.volume[1], palette.volume_down),
            (&self.scratch.candles[0], up),
            (&self.scratch.candles[1], down),
        ];
        for (rects, rgba) in batches {
            if !rects.is_empty() {
                self.display.rect_batch(rgba, rects);
            }
        }
        if kagi {
            self.paint_kagi(plot, palette);
        }
        if marks {
            self.paint_marks(visible, plot, palette);
        }
        if !line_type {
            return;
        }
        let Some((first, last)) = positions(self.time.visible_logical_range()) else {
            return;
        };
        let scale = &self.panes[0].scales[RIGHT];
        let Some(map) = self.main_map(scale.mode, visible.start) else {
            return;
        };
        let place = Place {
            time: &self.time,
            price: &scale.price,
            map,
        };
        let series = shown(&self.base, &self.resampled, &self.derived);
        let close = |p: i64| {
            usize::try_from(p)
                .ok()
                .and_then(|i| series.close(i))
                .unwrap_or(f64::NAN)
        };
        let ratio = plot.grid.ratio();
        let trace = &mut self.scratch.trace;
        trace.begin();
        trace_line(
            trace,
            &place,
            first,
            last,
            self.chart_type == ChartType::StepLine,
            ratio,
            close,
        );
        trace.finish();
        let stroke = Stroke {
            rgba: palette.line,
            width: MAIN_LINE_WIDTH,
            dash: Dash::Solid,
        };
        match self.chart_type {
            ChartType::Area => {
                let bottom = plot.height();
                trace.close_to(bottom);
                trace.fill(plot, palette.area_fill, &mut self.display);
                trace.stroke(plot, stroke, &mut self.display);
            }
            ChartType::Baseline => {
                let middle = (plot.height() / 2.0).round();
                trace.baseline(
                    plot,
                    middle,
                    [
                        (palette.baseline_up_fill, palette.up),
                        (palette.baseline_down_fill, palette.down),
                    ],
                    MAIN_LINE_WIDTH,
                    &mut self.display,
                );
            }
            _ => trace.stroke(plot, stroke, &mut self.display),
        }
    }

    /// The sources of pane `k`, in the order they were added: for each, its fills, its
    /// plots and its levels.
    fn paint_sources(&mut self, k: usize, visible: &Range<usize>, plot: &Plot, palette: &Palette) {
        let pane_id = self.panes[k].id;
        let Some((first, last)) = positions(self.time.visible_logical_range()) else {
            return;
        };
        let series = shown(&self.base, &self.resampled, &self.derived);
        let ratio = plot.grid.ratio();
        for source in &self.sources {
            if source.pane != pane_id {
                continue;
            }
            let scale = &self.panes[k].scales[source.side];
            let Some(map) = Self::source_map(source, scale.mode, visible) else {
                continue;
            };
            let place = Place {
                time: &self.time,
                price: &scale.price,
                map,
            };
            let paint = Painter {
                place,
                plot,
                first,
                last,
                ratio,
                palette,
                series,
            };
            paint.fills(source, &mut self.scratch, &mut self.display);
            for (index, output) in source.outputs.iter().enumerate() {
                let style = source.style(index);
                if style.hidden || output.off {
                    continue;
                }
                let rgba = source.output_rgba(&palette.plots, index);
                paint.output(
                    source,
                    index,
                    output.kind,
                    rgba,
                    style,
                    &mut self.scratch,
                    &mut self.display,
                );
            }
            paint.levels(source, &mut self.scratch, &mut self.display);
        }
    }

    /// The labels of the price ticks of every pane, on both axes. A label that the
    /// last-price tag, whose top is at `tag`, would cover in part is left out.
    fn price_labels(&mut self, tag: Option<f64>, palette: &Palette) {
        let layout = self.layout;
        let grid = layout.grid;
        let half_text = f64::from(FONT_SIZE) / 2.0;
        for t in 0..self.scratch.axis.len() {
            let tick = self.scratch.axis[t];
            let pane = &self.panes[tick.pane];
            let top = pane.top_css(grid);
            let height = pane.height_css(grid);
            let mode = pane.scales[tick.side].mode;
            let y = pane.scales[tick.side].price.price_to_y(tick.at);
            if !y.is_finite() || y < PRICE_LABEL_CLEARANCE || y > height - PRICE_LABEL_CLEARANCE {
                continue;
            }
            let covered = tick.pane == 0
                && tick.side == RIGHT
                && tag.is_some_and(|top| {
                    y + half_text > top && y - half_text < top + grid.snap(PRICE_LABEL_HEIGHT)
                });
            if covered {
                continue;
            }
            let (x, align) = if self.drawn_right(tick.side) {
                (grid.snap(layout.plot_right() + AXIS_PADDING), Align::Left)
            } else {
                (grid.snap(layout.plot_left - AXIS_PADDING), Align::Right)
            };
            let label = &mut self.scratch.label;
            label.clear();
            scale_label(label, mode, tick.value, tick.decimals);
            self.display.text(
                style(palette.axis_text, align),
                px(x),
                px(grid.snap(top + y)),
                label,
            );
        }
    }

    /// The labels of the time ticks, on the time axis. A label that would reach beyond the
    /// plot on either side is left out.
    fn time_labels(&mut self, palette: &Palette) {
        let layout = self.layout;
        let grid = layout.grid;
        let y = px(grid.snap(layout.plot_height + TIME_AXIS_HEIGHT / 2.0));
        let style = style(palette.axis_text, Align::Center);
        for tick in &self.scratch.ticks {
            let x = self.time.index_to_x(tick.index as f64);
            let label = &mut self.scratch.label;
            label.clear();
            format_time_tick_in(
                label,
                self.calendar,
                self.zone.to_local(tick.time),
                tick.level,
            );
            let half = self.text.width(&mut self.pending, BASE, label) / 2.0;
            if x - half < 0.0 || x + half > layout.plot_width {
                continue;
            }
            self.display
                .text(style, px(grid.snap(x + layout.plot_left)), y, label);
        }
    }

    /// Top of a label on a price axis of pane `k` whose middle is at `y` in the pane,
    /// moved up or down as far as it takes to keep the label beside the pane. In CSS
    /// pixels from the top of the drawing area. `None` when the pane is lower than a
    /// label.
    fn price_tag_top(&self, k: usize, y: f64) -> Option<f64> {
        let grid = self.layout.grid;
        let pane = self.panes.get(k)?;
        let height = grid.snap(PRICE_LABEL_HEIGHT);
        let room = pane.height_css(grid) - height;
        let top = pane.top_css(grid);
        (room >= 0.0).then(|| top + grid.snap(y - height / 2.0).clamped(0.0, room))
    }

    /// Appends the label of the scale value `at` of a scale to the scratch label, as its
    /// tags write it.
    fn write_tag_label(&mut self, k: usize, side: usize, at: f64) {
        let mode = self.panes[k].scales[side].mode;
        let value = match mode {
            ScaleMode::Log => ValueMap::new(mode, 1.0).map_or(at, |map| map.from_scale(at)),
            _ => at,
        };
        let decimals = self.tag_decimals(k, side);
        scale_label(&mut self.scratch.label, mode, value, decimals);
    }

    /// A filled label on a price axis of pane `k` whose middle is at `y` in the pane,
    /// moved up or down as far as it takes to keep it beside the pane. The text is the
    /// scratch label. Left out when the pane is lower than the label.
    fn price_tag(&mut self, k: usize, side: usize, y: f64, rgba: u32, text_rgba: u32) {
        let layout = self.layout;
        let grid = layout.grid;
        let height = grid.snap(PRICE_LABEL_HEIGHT);
        let Some(top) = self.price_tag_top(k, y) else {
            return;
        };
        let (left, width, x, align) = if self.drawn_right(side) {
            (
                layout.plot_right(),
                layout.width - layout.plot_right(),
                grid.snap(layout.plot_right() + AXIS_PADDING),
                Align::Left,
            )
        } else {
            (
                0.0,
                layout.plot_left,
                grid.snap(layout.plot_left - AXIS_PADDING),
                Align::Right,
            )
        };
        if width <= 0.0 {
            return;
        }
        self.display
            .rect_batch(rgba, &[[px(left), px(top), px(width), px(height)]]);
        self.display.text(
            style(text_rgba, align),
            px(x),
            px(grid.snap(top + height / 2.0)),
            &self.scratch.label,
        );
    }

    /// Fills the scratch buffers with the rectangles of the visible bars: the main series
    /// (with `bodies`) and its volume, each split into up and down.
    ///
    /// The form follows the width of a bar's slot in device pixels:
    ///
    /// - wide enough for a body of [`MIN_BODY`] pixels and a gap: the form of the chart
    ///   type (a wick and a body, a hollow body, an OHLC bar, a high-low line, a column);
    /// - at least one pixel: one column per bar, from its high to its low;
    /// - less than one pixel: one column per device pixel, from the highest high to the
    ///   lowest low of the bars that fall in it, in the color of the move from the first
    ///   open to the last close. Its volume is the largest of those bars' volumes.
    ///
    /// So the number of rectangles is bounded by the width of the plot in device pixels,
    /// however many bars are visible.
    fn series_rects(&mut self, visible: Range<usize>, plot: &Plot, bodies: bool) {
        let map = self
            .main_map(self.panes[0].scales[RIGHT].mode, visible.start)
            .unwrap_or(ValueMap::IDENTITY);
        let Scratch {
            candles, volume, ..
        } = &mut self.scratch;
        for rects in candles.iter_mut().chain(volume.iter_mut()) {
            rects.clear();
        }
        let chart_type = self.chart_type;
        let ratio = plot.grid.ratio();
        let slot = self.time.bar_spacing() * ratio;
        let time = &self.time;
        let price = &self.panes[0].scales[RIGHT].price;
        let row = |value: f64| {
            let at = map.to_scale(value);
            if at.is_finite() {
                (price.price_to_y(at) * ratio).round().clamped(-FAR, FAR)
            } else {
                FAR
            }
        };
        let column = |index: usize| {
            (time.index_to_x(index as f64) * ratio + EDGE_SLACK)
                .floor()
                .clamped(-FAR, FAR)
        };
        let drawn = if chart_type == ChartType::HeikinAshi {
            self.heikin.series()
        } else {
            shown(&self.base, &self.resampled, &self.derived)
        };
        let displayed = shown(&self.base, &self.resampled, &self.derived);

        // Volume is scaled so that the largest visible volume fills the volume area.
        let volume_rows = (plot.rows * VOLUME_FRACTION).round();
        let max_volume = displayed.max_volume(visible.clone()).unwrap_or(0.0);
        let volume_height = |value: f64| {
            if value > 0.0 && max_volume > 0.0 {
                ((value / max_volume).min(1.0) * volume_rows)
                    .round()
                    .max(1.0)
            } else {
                0.0
            }
        };

        if slot >= 1.0 {
            let body = body_width(slot);
            let half = (body - 1.0) / 2.0;
            let wide = body >= MIN_BODY;
            let wick_half = (plot.line.min(body) - 1.0) / 2.0;
            let line = plot.line;
            let mut previous_close = visible.start.checked_sub(1).and_then(|i| drawn.close(i));
            for run in drawn.runs(visible) {
                let prices = run.open.iter().zip(run.high).zip(run.low).zip(run.close);
                for (k, ((((&open, &high), &low), &close), &amount)) in
                    prices.zip(run.volume).enumerate()
                {
                    let at = column(run.start + k);
                    let side = usize::from(close < open);
                    let (left, right) = if wide {
                        (at - half, at + half + 1.0)
                    } else {
                        (at, at + 1.0)
                    };
                    let height = volume_height(amount);
                    if height > 0.0 {
                        let bottom = plot.rows;
                        plot.push(&mut volume[side], left, right, bottom - height, bottom);
                    }
                    if !bodies {
                        continue;
                    }
                    if chart_type == ChartType::Columns {
                        let side = usize::from(previous_close.is_some_and(|p| close < p));
                        previous_close = Some(close);
                        plot.push(&mut candles[side], left, right, row(close), plot.rows);
                        continue;
                    }
                    let top = row(high);
                    let bottom = row(low).max(top + 1.0);
                    if !wide || chart_type == ChartType::HighLow {
                        let (l, r) = if wide {
                            (at - wick_half, at + wick_half + 1.0)
                        } else {
                            (left, right)
                        };
                        plot.push(&mut candles[side], l, r, top, bottom);
                        continue;
                    }
                    let rects = &mut candles[side];
                    let (wick_left, wick_right) = (at - wick_half, at + wick_half + 1.0);
                    if chart_type == ChartType::Bars {
                        plot.push(rects, wick_left, wick_right, top, bottom);
                        let tick = |value: f64| {
                            let y = row(value).clamped(top, bottom - 1.0);
                            (y - (line - 1.0) / 2.0, y + (line + 1.0) / 2.0)
                        };
                        let (y0, y1) = tick(open);
                        plot.push(rects, left, wick_left, y0, y1);
                        let (y0, y1) = tick(close);
                        plot.push(rects, wick_right, right, y0, y1);
                        continue;
                    }
                    // At least one row, and never beyond the wick: a bar that closes where
                    // it opened, at its low, is a line in the wick's last row.
                    let body_top = row(open.max(close)).min(bottom - 1.0);
                    let body_bottom = row(open.min(close)).clamped(body_top + 1.0, bottom);
                    let hollow = chart_type == ChartType::HollowCandles
                        && side == 0
                        && body_bottom - body_top > 2.0 * line
                        && right - left > 2.0 * line;
                    if hollow {
                        plot.push(rects, wick_left, wick_right, top, body_top);
                        plot.push(rects, wick_left, wick_right, body_bottom, bottom);
                        plot.push(rects, left, right, body_top, body_top + line);
                        plot.push(rects, left, right, body_bottom - line, body_bottom);
                        plot.push(
                            rects,
                            left,
                            left + line,
                            body_top + line,
                            body_bottom - line,
                        );
                        plot.push(
                            rects,
                            right - line,
                            right,
                            body_top + line,
                            body_bottom - line,
                        );
                    } else {
                        plot.push(rects, wick_left, wick_right, top, bottom);
                        plot.push(rects, left, right, body_top, body_bottom);
                    }
                }
            }
            return;
        }

        let mut flush = |column: Option<Column>| {
            let Some(column) = column else {
                return;
            };
            let side = usize::from(column.close < column.open);
            if bodies {
                let (top, bottom) = if chart_type == ChartType::Columns {
                    (row(column.high), plot.rows)
                } else {
                    let top = row(column.high);
                    (top, row(column.low).max(top + 1.0))
                };
                plot.push(&mut candles[side], column.at, column.at + 1.0, top, bottom);
            }
            let height = volume_height(column.volume);
            if height > 0.0 {
                let bottom = plot.rows;
                plot.push(
                    &mut volume[side],
                    column.at,
                    column.at + 1.0,
                    bottom - height,
                    bottom,
                );
            }
        };
        // The column being collected. A column can continue in the next run.
        let mut open: Option<Column> = None;
        let closes_only = chart_type == ChartType::Columns;
        for run in drawn.runs(visible) {
            let end = run.start + run.len();
            let mut index = run.start;
            while index < end {
                let at = column(index);
                // The first bar of the next column: predicted from the scale, then
                // corrected with the function that places the bars, which has the last word.
                let edge = time.x_to_index(plot.grid.css(at + 1.0)).ceil();
                let mut next = if edge.is_finite() && edge > 0.0 {
                    (edge as usize).clamp(index + 1, end)
                } else {
                    index + 1
                };
                while next > index + 1 && column(next - 1) > at {
                    next -= 1;
                }
                while next < end && column(next) <= at {
                    next += 1;
                }
                let part = index - run.start..next - run.start;
                let part_of = |values: &[f64]| fold_max(values.get(part.clone()).unwrap_or(&[]));
                let (high, low) = if closes_only {
                    (
                        part_of(run.close),
                        fold_min(run.close.get(part.clone()).unwrap_or(&[])),
                    )
                } else {
                    (
                        part_of(run.high),
                        fold_min(run.low.get(part.clone()).unwrap_or(&[])),
                    )
                };
                let part = Column {
                    at,
                    high,
                    low,
                    open: run.open.get(part.start).copied().unwrap_or(0.0),
                    close: run.close.get(part.end - 1).copied().unwrap_or(0.0),
                    volume: part_of(run.volume),
                };
                match &mut open {
                    Some(column) if column.at == at => {
                        column.high = column.high.max(part.high);
                        column.low = column.low.min(part.low);
                        column.close = part.close;
                        column.volume = column.volume.max(part.volume);
                    }
                    _ => {
                        flush(open.replace(part));
                    }
                }
                index = next;
            }
        }
        flush(open);
    }

    /// Paints layer 1: the crosshair with its labels, the readout, the legends and the
    /// feed state.
    pub(crate) fn paint_overlay(&mut self) {
        self.text.start_layer(OVERLAY);
        self.display.layer(OVERLAY as u32, true);
        if !self.layout.has_plot() {
            return;
        }
        // The feed state is shown also before any bar has arrived.
        let readout_limit = self.paint_feed_state();
        if shown(&self.base, &self.resampled, &self.derived).is_empty() {
            return;
        }
        self.paint_trading(true);
        self.paint_drawing_overlay();
        let hover = self.crosshair();
        let hovered = hover.and_then(|(x, _)| self.time.nearest_index(x - self.layout.plot_left));
        self.paint_replay_marks(hovered);
        if let (Some((x, y)), Some(index), false) = (
            hover,
            hovered,
            self.crosshair_mode == nxt_protocol::CrosshairMode::Hidden,
        ) {
            let y = self.magnet_y(index, y);
            match self.drawings.crosshair() {
                nxt_drawings::Crosshair::Lines => self.paint_crosshair(index, y),
                nxt_drawings::Crosshair::Dot => {
                    self.paint_crosshair_dot(x, y);
                }
                nxt_drawings::Crosshair::Hidden => {}
            }
        }
        // Without a hovered bar the readout shows the last one.
        let series = self.drawn();
        let index = hovered.or(series.len().checked_sub(1));
        if let Some(bar) = index.and_then(|index| series.bar(index)) {
            let previous = index
                .and_then(|index| index.checked_sub(1))
                .and_then(|index| series.close(index));
            self.paint_readout(&bar, previous, readout_limit);
        }
        if let Some(index) = index {
            self.paint_legends(index);
        }
    }

    /// The marks of replay: in pick mode a line through the bar under the pointer with the
    /// bars after it shaded; in a replay a triangle at the top of the time axis under the
    /// last bar shown.
    fn paint_replay_marks(&mut self, hovered: Option<usize>) {
        let rgba = self.palette.line;
        let layout = self.layout;
        let whole = self.whole_plot();
        let height = px(layout.plot_height);
        if let (true, Some(index)) = (self.picking, hovered) {
            let x = self.time.index_to_x(index as f64);
            if let Some(x) = whole.vertical(x) {
                let right = whole.x1();
                self.display
                    .clip_set(whole.x0(), 0.0, px(layout.plot_width), height);
                if right > x {
                    self.display
                        .rect_batch(with_alpha(rgba, PICK_SHADE), &[[x, 0.0, right - x, height]]);
                }
                self.display.lines(
                    rgba,
                    whole.line_width(),
                    Dash::Solid,
                    &[[x, 0.0, x, height]],
                );
                self.display.clip_clear();
            }
        }
        if !self.replaying {
            return;
        }
        let Some(last) = self.displayed().len().checked_sub(1) else {
            return;
        };
        if let Some(x) = whole.vertical(self.time.index_to_x(last as f64)) {
            let size = REPLAY_MARK as f32;
            self.display.polygon(
                rgba,
                &[
                    [x, height],
                    [x + size, height + size],
                    [x - size, height + size],
                ],
            );
        }
    }

    /// The feed state at the top-right corner of the plot, on the readout's line: nothing
    /// while the feed is live, a word otherwise. Returns how far right the readout may
    /// reach.
    fn paint_feed_state(&mut self) -> f64 {
        let layout = self.layout;
        let limit = layout.plot_right() - READOUT_X;
        let word = match self.feed {
            FeedState::Live => return limit,
            FeedState::Stale => "Stale",
            FeedState::Reconnecting => "Reconnecting",
            FeedState::Ended => "Ended",
        };
        if self.main_height() < READOUT_MIN_HEIGHT {
            return limit;
        }
        let palette = self.palette;
        let rgba = match self.feed {
            FeedState::Ended => palette.axis_text,
            _ => palette.feed_notice,
        };
        let width = self.text.width(&mut self.pending, OVERLAY, word);
        let left = limit - width;
        // A plot too narrow for the word and some readout goes without the word.
        if left < layout.plot_left + READOUT_X {
            return limit;
        }
        let grid = layout.grid;
        self.display.text(
            style(rgba, Align::Right),
            px(grid.snap(limit)),
            px(grid.snap(READOUT_Y)),
            word,
        );
        left - READOUT_GROUP_GAP
    }

    /// Height of the main pane in CSS pixels.
    fn main_height(&self) -> f64 {
        self.panes
            .first()
            .map_or(0.0, |pane| pane.height_css(self.layout.grid))
    }

    /// The crosshair: a vertical line through the middle of bar `index` across every
    /// pane, a horizontal one at the pointer's `y` in the pane under it, the value at `y`
    /// on that pane's price axis and the bar's time on the time axis.
    /// The `dot` tool's crosshair: a dot at the pointer.
    fn paint_crosshair_dot(&mut self, x: f64, y: f64) {
        let rgba = self.palette.crosshair | 0xFF;
        let mut g = core::mem::take(&mut self.scratch.dot);
        g.clear();
        g.ellipse(
            [x as f32, y as f32],
            [3.0, 0.0],
            [0.0, 3.0],
            rgba,
            nxt_drawings::geom::Stroke::NONE,
        );
        nxt_drawings::paint(&g, 0..g.pieces.len(), &mut self.display);
        self.scratch.dot = g;
    }

    fn paint_crosshair(&mut self, index: usize, y: f64) {
        let palette = self.palette;
        let layout = self.layout;
        let grid = layout.grid;
        let whole = self.whole_plot();
        let k = self.pane_at(y);
        let plot = self.pane_plot(k);
        let local = y - grid.css(plot.top);
        let x = self.time.index_to_x(index as f64);

        let lines = &mut self.scratch.lines;
        lines.clear();
        if let Some(x) = whole.vertical(x) {
            lines.push([x, 0.0, x, px(layout.plot_height)]);
        }
        if let Some(y) = plot.horizontal(local) {
            lines.push([whole.x0(), y, whole.x1(), y]);
        }
        self.display.clip_set(
            whole.x0(),
            0.0,
            px(layout.plot_width),
            px(layout.plot_height),
        );
        self.display
            .lines(palette.crosshair, whole.line_width(), Dash::Dashed, lines);
        self.display.clip_clear();

        let pane = &self.panes[k];
        let side = if pane.scales[RIGHT].used || !pane.scales[LEFT].used {
            RIGHT
        } else {
            LEFT
        };
        if pane.scales[side].used {
            let at = pane.scales[side].price.y_to_price(local);
            self.scratch.label.clear();
            self.write_tag_label(k, side, at);
            self.price_tag(
                k,
                side,
                local,
                palette.crosshair_label,
                palette.crosshair_label_text,
            );
        }

        // The time label, centered under the bar and kept inside the width of the plot.
        let label = &mut self.scratch.label;
        label.clear();
        let series = shown(&self.base, &self.resampled, &self.derived);
        let time = self.zone.to_local(series.time(index).unwrap_or(0));
        format_date_time_in(label, self.calendar, time, series.interval_ms());
        let text_width = self.text.width(&mut self.pending, OVERLAY, label);
        // No wider than the room right of the left price axis.
        let width = grid
            .ceil(text_width + 2.0 * TIME_LABEL_PADDING)
            .min(grid.floor((layout.width - layout.plot_left).max(0.0)));
        let left = grid
            .snap(x - width / 2.0)
            .clamped(0.0, (layout.plot_width - width).max(0.0))
            + layout.plot_left;
        let top = grid.snap(layout.plot_height + (TIME_AXIS_HEIGHT - TIME_LABEL_HEIGHT) / 2.0);
        let height = grid
            .snap(TIME_LABEL_HEIGHT)
            .min((layout.height - top).max(0.0));
        self.display.rect_batch(
            palette.crosshair_label,
            &[[px(left), px(top), px(width), px(height)]],
        );
        self.display.text(
            style(palette.crosshair_label_text, Align::Center),
            px(grid.snap(left + width / 2.0)),
            px(grid.snap(layout.plot_height + TIME_AXIS_HEIGHT / 2.0)),
            label,
        );
    }

    /// The readout in the top-left corner of the plot: the symbol and the interval when a
    /// symbol is named, open, high, low and close, the change from the previous bar's close
    /// with its percentage, and the volume. Nothing reaches beyond `limit`.
    fn paint_readout(&mut self, bar: &Bar, previous: Option<f64>, limit: f64) {
        let palette = self.palette;
        let layout = self.layout;
        if self.main_height() < READOUT_MIN_HEIGHT {
            return;
        }
        let mut row = Row {
            x: layout.plot_left + READOUT_X,
            limit,
            y: px(layout.grid.snap(READOUT_Y)),
            value_rgba: if bar.close < bar.open {
                palette.down
            } else {
                palette.up
            },
            full: false,
        };
        if !self.title.is_empty() {
            let title_rgba = palette.title_text;
            let value_rgba = std::mem::replace(&mut row.value_rgba, title_rgba);
            std::mem::swap(&mut self.scratch.label, &mut self.title);
            self.readout_group(&mut row, "", &palette);
            std::mem::swap(&mut self.scratch.label, &mut self.title);
            row.value_rgba = value_rgba;
        }
        let decimals = self.price_decimals;
        for (letter, price) in [
            ("O", bar.open),
            ("H", bar.high),
            ("L", bar.low),
            ("C", bar.close),
        ] {
            self.scratch.label.clear();
            format_price(&mut self.scratch.label, price, decimals);
            self.readout_group(&mut row, letter, &palette);
        }
        // The first bar has no bar before it to change from.
        if let Some(previous) = previous {
            let change = bar.close - previous;
            let label = &mut self.scratch.label;
            label.clear();
            push_signed(label, change, decimals);
            let percent = change / previous * 100.0;
            if previous != 0.0 && percent.is_finite() {
                label.push_str(" (");
                push_signed(label, percent, 2);
                label.push_str("%)");
            }
            self.readout_group(&mut row, "", &palette);
        }
        self.scratch.label.clear();
        format_volume(&mut self.scratch.label, bar.volume);
        self.readout_group(&mut row, "Vol", &palette);
    }

    /// One line of legend for each source: in the main pane under the readout, in the
    /// other panes from their top. Values are those drawn at bar `index`.
    fn paint_legends(&mut self, index: usize) {
        let palette = self.palette;
        let layout = self.layout;
        let grid = layout.grid;
        let limit = layout.plot_right() - READOUT_X;
        for k in 0..self.panes.len() {
            let pane = &self.panes[k];
            let (top, height, pane_id) = (pane.top_css(grid), pane.height_css(grid), pane.id);
            // The main pane's first line is the readout's.
            let mut line = usize::from(k == 0);
            for s in 0..self.sources.len() {
                if self.sources[s].pane != pane_id {
                    continue;
                }
                let y = READOUT_Y + LEGEND_STEP * line as f64;
                line += 1;
                if y + READOUT_MIN_HEIGHT - READOUT_Y > height {
                    break;
                }
                let mut row = Row {
                    x: layout.plot_left + READOUT_X,
                    limit,
                    y: px(grid.snap(top + y)),
                    value_rgba: palette.axis_text,
                    full: false,
                };
                // The title, then each value in its plot's color.
                let mut title = std::mem::take(&mut self.sources[s].title);
                std::mem::swap(&mut self.scratch.label, &mut title);
                self.readout_group(&mut row, "", &palette);
                std::mem::swap(&mut self.scratch.label, &mut title);
                self.sources[s].title = title;
                let side = self.sources[s].side;
                let decimals = self.tag_decimals(k, side);
                for o in 0..self.sources[s].outputs.len() {
                    let source = &self.sources[s];
                    if source.outputs[o].kind == PlotKind::Profile || source.outputs[o].off {
                        continue;
                    }
                    row.value_rgba = source.output_rgba(&palette.plots, o);
                    let value = source.value_at(o, index);
                    let columns = source.outputs[o].kind == PlotKind::Columns;
                    let label = &mut self.scratch.label;
                    label.clear();
                    // Columns are volumes, written as the readout writes volume.
                    if value.is_finite() && columns {
                        format_volume(label, value);
                    } else if value.is_finite() {
                        format_price(label, value, decimals);
                    } else {
                        label.push_str(NO_VALUE);
                    }
                    self.readout_group(&mut row, "", &palette);
                }
            }
        }
    }

    /// Writes one group of the readout: `letter` in the color of the axis text, then the
    /// scratch label in the color of the bar. A group that does not fit in the plot is
    /// left out, and so is everything after it.
    fn readout_group(&mut self, row: &mut Row, letter: &str, palette: &Palette) {
        if row.full {
            return;
        }
        let grid = self.layout.grid;
        let letter_width = if letter.is_empty() {
            0.0
        } else {
            self.text.width(&mut self.pending, OVERLAY, letter) + READOUT_LETTER_GAP
        };
        let value = &self.scratch.label;
        let value_width = self.text.width(&mut self.pending, OVERLAY, value);
        let end = row.x + letter_width + value_width;
        if end > row.limit {
            row.full = true;
            return;
        }
        if !letter.is_empty() {
            self.display.text(
                style(palette.axis_text, Align::Left),
                px(grid.snap(row.x)),
                row.y,
                letter,
            );
        }
        self.display.text(
            style(row.value_rgba, Align::Left),
            px(grid.snap(row.x + letter_width)),
            row.y,
            value,
        );
        row.x = end + READOUT_GROUP_GAP;
    }
}

/// Adds what a source draws over the bar positions `logical` to `extent`, in scale units.
fn source_extent(source: &Source, map: ValueMap, logical: Option<(i64, i64)>, extent: &mut Extent) {
    let Some((first, last)) = logical else {
        return;
    };
    for (k, output) in source.outputs.iter().enumerate() {
        if source.style(k).hidden || output.off {
            continue;
        }
        match output.kind {
            PlotKind::Hidden => {}
            PlotKind::Profile => {
                if let Body::Indicator { indicator, .. } = &source.body {
                    if let Some(profile) = indicator.profile() {
                        if (profile.start as i64) <= last {
                            extent.add(map.to_scale(profile.low));
                            extent.add(map.to_scale(profile.high));
                        }
                    }
                }
            }
            PlotKind::Level => {
                let value = output.values.iter().rev().copied().find(|v| v.is_finite());
                if let Some(value) = value {
                    extent.add(map.to_scale(value));
                }
            }
            kind => {
                let len = output.values.len() as i64;
                let offset = i64::from(output.offset);
                let from = (first - offset).clamp(0, len);
                let to = (last - offset + 1).clamp(0, len);
                if from < to {
                    for &value in &output.values[from as usize..to as usize] {
                        extent.add(map.to_scale(value));
                    }
                    if matches!(kind, PlotKind::Histogram | PlotKind::Columns) {
                        extent.add(map.to_scale(0.0));
                    }
                }
            }
        }
    }
    for (k, level) in source.levels.iter().enumerate() {
        if !source.styles[source.level_slot(k)].hidden {
            extent.add(map.to_scale(level.value));
        }
    }
}

/// What the painters of one source need.
struct Painter<'a> {
    place: Place<'a>,
    plot: &'a Plot,
    first: i64,
    last: i64,
    ratio: f64,
    palette: &'a Palette,
    series: &'a Series,
}

impl Painter<'_> {
    /// One output of a source.
    #[allow(clippy::too_many_arguments)]
    fn output(
        &self,
        source: &Source,
        index: usize,
        kind: PlotKind,
        rgba: u32,
        style: crate::sources::Style,
        scratch: &mut Scratch,
        display: &mut DisplayList,
    ) {
        let output = &source.outputs[index];
        let values = &output.values;
        let offset = output.offset;
        let value = |p: i64| at_position(values, offset, p);
        let stroke = Stroke {
            rgba,
            width: style.width,
            dash: style.dash,
        };
        match kind {
            PlotKind::Line | PlotKind::StepLine => {
                let trace = &mut scratch.trace;
                trace.begin();
                trace_line(
                    trace,
                    &self.place,
                    self.first,
                    self.last,
                    kind == PlotKind::StepLine,
                    self.ratio,
                    value,
                );
                trace.stroke(self.plot, stroke, display);
            }
            PlotKind::Histogram | PlotKind::Columns => {
                let columns = kind == PlotKind::Columns;
                let by_direction = columns
                    && matches!(source.body, Body::Indicator { .. })
                    && source.style(index).rgba.is_none();
                self.bars(scratch, display, value, offset, rgba, columns, by_direction);
            }
            PlotKind::Dots => self.dots(scratch, display, value, rgba, style.width),
            PlotKind::Level => {
                let last = values.iter().rev().copied().find(|v| v.is_finite());
                if let Some(y) = last.map(|v| self.place.y(v)).filter(|y| y.is_finite()) {
                    if let Some(y) = self.plot.horizontal(y) {
                        display.lines(
                            rgba,
                            stroke.width,
                            stroke.dash,
                            &[[self.plot.x0(), y, self.plot.x1(), y]],
                        );
                    }
                }
            }
            PlotKind::Profile => self.profile(source, index, scratch, display),
            PlotKind::Hidden => {}
        }
    }

    /// Bars from 0 (or, for `columns`, from the bottom of the pane) to each value, as wide
    /// as candle bodies; folded to one column per device pixel when the bars are narrower.
    /// With `by_direction`, colored like volume by the direction of the bar.
    #[allow(clippy::too_many_arguments)]
    fn bars(
        &self,
        scratch: &mut Scratch,
        display: &mut DisplayList,
        value: impl Fn(i64) -> f64,
        offset: i32,
        rgba: u32,
        columns: bool,
        by_direction: bool,
    ) {
        let [up, down, ..] = &mut scratch.rects;
        up.clear();
        down.clear();
        let plot = self.plot;
        let ratio = self.ratio;
        let slot = self.place.time.bar_spacing() * ratio;
        let row = |y: f64| (y * ratio).round().clamped(-FAR, FAR);
        let zero = self.place.y(0.0);
        let zero = if zero.is_finite() && !columns {
            row(zero)
        } else {
            plot.rows
        };
        let (half, wide) = if slot >= 1.0 {
            let body = body_width(slot);
            ((body - 1.0) / 2.0, body >= MIN_BODY)
        } else {
            (0.0, false)
        };
        let series = self.series;
        let falling = |p: i64| {
            let index = p - i64::from(offset);
            usize::try_from(index)
                .ok()
                .and_then(|i| series.bar(i))
                .is_some_and(|bar| bar.close < bar.open)
        };
        // A device column and the extremes of the values in it.
        let mut open: Option<(f64, f64, f64, bool)> = None;
        let mut flush = |column: Option<(f64, f64, f64, bool)>, width: (f64, f64)| {
            if let Some((at, low, high, down_bar)) = column {
                let top = row(self.place.y(high)).min(zero);
                let bottom = row(self.place.y(low)).max(zero);
                let bottom = bottom.max(top + 1.0);
                let out = if by_direction && down_bar {
                    &mut *down
                } else {
                    &mut *up
                };
                plot.push(out, at - width.0, at + width.1, top, bottom);
            }
        };
        for p in self.first..=self.last {
            let v = value(p);
            if !v.is_finite() {
                continue;
            }
            let at = (self.place.x(p) * ratio + EDGE_SLACK)
                .floor()
                .clamped(-FAR, FAR);
            if slot >= 1.0 {
                let width = if wide { (half, half + 1.0) } else { (0.0, 1.0) };
                flush(Some((at, v, v, falling(p))), width);
                continue;
            }
            match &mut open {
                Some(column) if column.0 == at => {
                    column.1 = column.1.min(v);
                    column.2 = column.2.max(v);
                    column.3 = falling(p);
                }
                _ => flush(open.replace((at, v, v, falling(p))), (0.0, 1.0)),
            }
        }
        flush(open, (0.0, 1.0));
        let colors = if by_direction {
            [self.palette.volume_up, self.palette.volume_down]
        } else {
            [rgba, rgba]
        };
        for (rects, rgba) in [&scratch.rects[0], &scratch.rects[1]]
            .into_iter()
            .zip(colors)
        {
            if !rects.is_empty() {
                display.rect_batch(rgba, rects);
            }
        }
    }

    /// A square dot at each value, twice the line width wide.
    fn dots(
        &self,
        scratch: &mut Scratch,
        display: &mut DisplayList,
        value: impl Fn(i64) -> f64,
        rgba: u32,
        width: f32,
    ) {
        let rects = &mut scratch.rects[0];
        rects.clear();
        let ratio = self.ratio;
        let size = (f64::from(width) * 2.0 * ratio).round().max(1.0);
        let before = (size / 2.0).floor();
        let mut last_column = f64::NAN;
        for p in self.first..=self.last {
            let y = self.place.y(value(p));
            if !y.is_finite() {
                continue;
            }
            let at = (self.place.x(p) * ratio + EDGE_SLACK)
                .floor()
                .clamped(-FAR, FAR);
            // One dot per device column is enough.
            if at == last_column {
                continue;
            }
            last_column = at;
            let row = (y * ratio).floor().clamped(-FAR, FAR);
            self.plot.push(
                rects,
                at - before,
                at - before + size,
                row - before,
                row - before + size,
            );
        }
        if !rects.is_empty() {
            display.rect_batch(rgba, rects);
        }
    }

    /// The volume profile of an indicator: one horizontal bar per price row, anchored at
    /// the start of the profile's period.
    fn profile(
        &self,
        source: &Source,
        index: usize,
        scratch: &mut Scratch,
        display: &mut DisplayList,
    ) {
        let Body::Indicator { indicator, .. } = &source.body else {
            return;
        };
        let Some(profile) = indicator.profile() else {
            return;
        };
        let rows = profile.volume.len();
        let span = profile.high - profile.low;
        let most = fold_max(profile.volume);
        // NaN fails both tests, so a profile with a NaN span or volume is left out.
        if rows == 0 || span.is_nan() || span <= 0.0 || most.is_nan() || most <= 0.0 {
            return;
        }
        for rects in &mut scratch.rects {
            rects.clear();
        }
        let ratio = self.ratio;
        let spacing = self.place.time.bar_spacing();
        let left = self.place.x(profile.start as i64) - spacing / 2.0;
        let widest = self.plot.width() * PROFILE_WIDTH;
        let device = |x: f64| (x * ratio).round().clamped(-FAR, FAR);
        for (r, (&volume, &up)) in profile.volume.iter().zip(profile.up_volume).enumerate() {
            if volume.is_nan() || volume <= 0.0 {
                continue;
            }
            let low = profile.low + span * r as f64 / rows as f64;
            let high = profile.low + span * (r + 1) as f64 / rows as f64;
            let (top, bottom) = (self.place.y(high), self.place.y(low));
            if !top.is_finite() || !bottom.is_finite() {
                continue;
            }
            let (top, mut bottom) = (device(top), device(bottom));
            if bottom - top >= 3.0 {
                bottom -= 1.0;
            }
            let bottom = bottom.max(top + 1.0);
            let width = volume / most * widest;
            let up_width = (up / volume).clamped(0.0, 1.0) * width;
            let (x0, x1, x2) = (device(left), device(left + up_width), device(left + width));
            let inside = r >= profile.value_low && r <= profile.value_high;
            let base = if inside { 0 } else { 2 };
            self.plot
                .push(&mut scratch.rects[base], x0, x1, top, bottom);
            self.plot.push(
                &mut scratch.rects[base + 1],
                x1,
                x2.max(x1 + 1.0),
                top,
                bottom,
            );
        }
        let custom = source.style(index).rgba;
        let (up, down) = (
            custom.unwrap_or(self.palette.volume_up),
            custom.unwrap_or(self.palette.volume_down),
        );
        let colors = [up, down, half_alpha(up), half_alpha(down)];
        for (rects, rgba) in scratch.rects.iter().zip(colors) {
            if !rects.is_empty() {
                display.rect_batch(rgba, rects);
            }
        }
    }

    /// The filled areas between outputs: bands in one color, clouds in the color of the
    /// output that is on top.
    fn fills(&self, source: &Source, scratch: &mut Scratch, display: &mut DisplayList) {
        for (f, fill) in source.fills.iter().enumerate() {
            let slot = source.fill_slot(f);
            let (Some(a), Some(b)) = (source.outputs.get(fill.a), source.outputs.get(fill.b))
            else {
                continue;
            };
            let plots = &self.palette.plots;
            let color = |slot: usize, output: usize, alpha: u8| {
                let style = source.styles[slot];
                (!style.hidden).then(|| {
                    style
                        .rgba
                        .unwrap_or_else(|| with_alpha(source.output_rgba(plots, output), alpha))
                })
            };
            let colors = match fill.kind {
                FillKind::Band => {
                    let rgba = color(slot, fill.a, 0x1F);
                    [rgba, rgba]
                }
                FillKind::Cloud => [color(slot, fill.a, 0x33), color(slot + 1, fill.b, 0x33)],
            };
            if colors.iter().all(Option::is_none) {
                continue;
            }
            let trace = &mut scratch.trace;
            trace.raw.clear();
            trace.other.clear();
            let split = fill.kind == FillKind::Cloud;
            let mut last_column = f64::NAN;
            let mut previous: Option<f64> = None;
            let dense = self.place.time.bar_spacing() * self.ratio < 1.0;
            for p in self.first..=self.last {
                let x = self.place.x(p);
                let ya = self.place.y(at_position(&a.values, a.offset, p));
                let yb = self.place.y(at_position(&b.values, b.offset, p));
                if !ya.is_finite() || !yb.is_finite() {
                    let side = previous.is_some_and(|d| d > 0.0);
                    trace.close_band(self.plot, colors[usize::from(side)], display);
                    previous = None;
                    continue;
                }
                if dense {
                    let column = (x * self.ratio + EDGE_SLACK).floor();
                    if column == last_column {
                        continue;
                    }
                    last_column = column;
                }
                // `a` is above `b` where its y is smaller.
                let d = yb - ya;
                if let Some(before) = previous {
                    if split && (before > 0.0) != (d > 0.0) && before != 0.0 && d != 0.0 {
                        let (xa, ya0) = trace.raw.last().map_or((x, ya), |p| (p[0], p[1]));
                        let t = before / (before - d);
                        let cross = [xa + t * (x - xa), ya0 + t * (ya - ya0)];
                        trace.raw.push(cross);
                        trace.other.push(cross);
                        trace.close_band(self.plot, colors[usize::from(before <= 0.0)], display);
                        trace.raw.push(cross);
                        trace.other.push(cross);
                    }
                }
                trace.raw.push([x, ya]);
                trace.other.push([x, yb]);
                previous = Some(d);
            }
            let side = previous.is_some_and(|d| d <= 0.0);
            trace.close_band(self.plot, colors[usize::from(side)], display);
        }
    }

    /// The fixed levels of an indicator: dashed lines across the pane.
    fn levels(&self, source: &Source, scratch: &mut Scratch, display: &mut DisplayList) {
        for (k, level) in source.levels.iter().enumerate() {
            let style = source.styles[source.level_slot(k)];
            if style.hidden {
                continue;
            }
            let y = self.place.y(level.value);
            if !y.is_finite() {
                continue;
            }
            if let Some(y) = self.plot.horizontal(y) {
                let lines = &mut scratch.lines;
                lines.clear();
                lines.push([self.plot.x0(), y, self.plot.x1(), y]);
                display.lines(
                    style.rgba.unwrap_or(self.palette.level),
                    style.width,
                    style.dash,
                    lines,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::push_signed;
    use crate::plots::body_width;

    #[test]
    fn a_body_is_odd_and_leaves_a_gap() {
        for tenths in 10..4000 {
            let slot = f64::from(tenths) / 10.0;
            let body = body_width(slot);
            assert!(body >= 1.0 && body % 2.0 == 1.0, "slot {slot}: {body}");
            if body > 1.0 {
                assert!(body <= slot.floor() - 1.0, "slot {slot}: {body}");
                assert!(body <= slot * 0.8, "slot {slot}: {body}");
                // The next odd width would break one of the two limits.
                let wider = body + 2.0;
                assert!(
                    wider > slot.floor() - 1.0 || wider > slot * 0.8,
                    "slot {slot}: {body}"
                );
            }
        }
        assert_eq!(body_width(3.9), 1.0);
        assert_eq!(body_width(4.0), 3.0);
        assert_eq!(body_width(9.8), 7.0);
    }

    #[test]
    fn a_change_gets_a_plus_sign_only_when_it_shows_as_positive() {
        let signed = |value: f64, decimals: u8| {
            let mut out = String::from("x");
            push_signed(&mut out, value, decimals);
            out
        };
        assert_eq!(signed(10.0, 2), "x+10.00");
        assert_eq!(signed(-10.0, 2), "x-10.00");
        assert_eq!(signed(0.0, 2), "x0.00");
        assert_eq!(signed(0.004, 2), "x0.00");
        assert_eq!(signed(-0.004, 2), "x0.00");
        assert_eq!(signed(0.005, 2), "x+0.01");
        assert_eq!(signed(3.0, 0), "x+3");
        assert_eq!(signed(f64::INFINITY, 2), "xinf");
    }
}
