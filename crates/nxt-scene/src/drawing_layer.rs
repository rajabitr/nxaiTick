//! The chart as the drawing engine sees it, and the drawings layer: painting it, giving
//! the engine its commands and the pointer events that fall on a plot.

use nxt_core::{format_price, Clamp, Series, TimeScale, ValueMap};
use nxt_drawings::geom::{Rect, P};
use nxt_drawings::Measure;
use nxt_protocol::{Command, EventList, Pointer, PointerKind};

use crate::layout::Layout;
use crate::panes::{Pane, LEFT, MAX_PANES, RIGHT};
use crate::sources::Source;
use crate::text::TextCache;
use crate::{Engine, DRAWINGS, OVERLAY};

/// The chart for the drawing engine: positions of times and prices in every pane.
pub(crate) struct ChartView<'a> {
    series: &'a Series,
    time: &'a TimeScale,
    panes: &'a [Pane],
    layout: &'a Layout,
    /// The value map of the scale drawings use in each pane, and that scale.
    maps: [(Option<ValueMap>, usize); MAX_PANES],
    /// Decimals of the main series' prices.
    decimals: u8,
}

/// The scale drawings in a pane are placed on: the right one, unless only the left one
/// has something on it.
fn drawing_side(pane: &Pane) -> usize {
    if pane.scales[RIGHT].used || !pane.scales[LEFT].used {
        RIGHT
    } else {
        LEFT
    }
}

impl<'a> ChartView<'a> {
    pub(crate) fn new(
        series: &'a Series,
        time: &'a TimeScale,
        panes: &'a [Pane],
        layout: &'a Layout,
        sources: &'a [Source],
        decimals: u8,
    ) -> Self {
        let mut maps = [(None, RIGHT); MAX_PANES];
        let visible = time.visible_range();
        for (k, pane) in panes.iter().enumerate().take(MAX_PANES) {
            let side = drawing_side(pane);
            let mode = pane.scales[side].mode;
            let map = if !mode.needs_base() {
                ValueMap::new(mode, 1.0)
            } else if k == 0 && side == RIGHT {
                // As the main series: the base is the close of the first visible bar.
                ValueMap::new(mode, series.close(visible.start).unwrap_or(f64::NAN))
            } else {
                // As the pane's first source on that scale.
                sources
                    .iter()
                    .find(|s| s.pane == pane.id && s.side == side)
                    .and_then(|source| Engine::source_map(source, mode, &visible))
            };
            maps[k] = (map, side);
        }
        Self {
            series,
            time,
            panes,
            layout,
            maps,
            decimals,
        }
    }

    fn pane_index(&self, pane: u32) -> Option<usize> {
        self.panes.iter().take(MAX_PANES).position(|p| p.id == pane)
    }

    /// The plot of pane `k` in CSS pixels, as the frame writes it.
    fn rect(&self, k: usize) -> Rect {
        let grid = self.layout.grid;
        let pane = &self.panes[k];
        let left = grid.device(self.layout.plot_left).round();
        let columns = grid.device(self.layout.plot_width).round();
        Rect {
            x0: grid.css(left) as f32,
            y0: grid.css(pane.top) as f32,
            x1: grid.css(left + columns) as f32,
            y1: grid.css(pane.top + pane.rows) as f32,
        }
    }
}

impl nxt_drawings::Chart for ChartView<'_> {
    fn x(&self, time: i64) -> f32 {
        let Some(index) = self.series.logical_index_at(time) else {
            return f32::NAN;
        };
        let left = self
            .layout
            .grid
            .css(self.layout.grid.device(self.layout.plot_left).round());
        (left + self.time.index_to_x(index)).clamped(-crate::plots::FAR, crate::plots::FAR) as f32
    }

    fn time(&self, x: f32) -> i64 {
        let left = self
            .layout
            .grid
            .css(self.layout.grid.device(self.layout.plot_left).round());
        let index = self.time.x_to_index(f64::from(x) - left);
        if !index.is_finite() {
            return 0;
        }
        // Times between bars are interpolated; before and after the series, extrapolated
        // with the interval (saturating at the ends of i64).
        let floor = index.floor();
        let at = floor as i64;
        let (Some(t0), Some(t1)) = (
            self.series.time_at(at),
            self.series.time_at(at.saturating_add(1)),
        ) else {
            return 0;
        };
        let step = t1.saturating_sub(t0) as f64 * (index - floor);
        t0.saturating_add(step.round() as i64)
    }

    fn index(&self, time: i64) -> f64 {
        self.series.logical_index_at(time).unwrap_or(0.0)
    }

    fn bar_after(&self, time: i64) -> i64 {
        let Some(index) = self.series.logical_index_at(time) else {
            return time;
        };
        let index = index + 1.0;
        let floor = index.floor();
        let at = floor as i64;
        let (Some(t0), Some(t1)) = (
            self.series.time_at(at),
            self.series.time_at(at.saturating_add(1)),
        ) else {
            return time;
        };
        let step = t1.saturating_sub(t0) as f64 * (index - floor);
        t0.saturating_add(step.round() as i64)
    }

    fn y(&self, pane: u32, price: f64) -> f32 {
        let Some(k) = self.pane_index(pane) else {
            return f32::NAN;
        };
        let (Some(map), side) = self.maps[k] else {
            return f32::NAN;
        };
        let scaled = map.to_scale(price);
        if !scaled.is_finite() {
            return f32::NAN;
        }
        let local = self.panes[k].scales[side].price.price_to_y(scaled);
        (f64::from(self.rect(k).y0) + local).clamped(-crate::plots::FAR, crate::plots::FAR) as f32
    }

    fn price(&self, pane: u32, y: f32) -> f64 {
        let Some(k) = self.pane_index(pane) else {
            return 0.0;
        };
        let (Some(map), side) = self.maps[k] else {
            return 0.0;
        };
        let local = f64::from(y) - f64::from(self.rect(k).y0);
        let price = map.from_scale(self.panes[k].scales[side].price.y_to_price(local));
        if price.is_finite() {
            price
        } else {
            0.0
        }
    }

    fn plot(&self, pane: u32) -> Option<Rect> {
        self.pane_index(pane).map(|k| self.rect(k))
    }

    fn pane_at(&self, p: P) -> Option<u32> {
        (0..self.panes.len().min(MAX_PANES))
            .find(|k| {
                let r = self.rect(*k);
                p[0] >= r.x0 && p[0] < r.x1 && p[1] >= r.y0 && p[1] < r.y1
            })
            .map(|k| self.panes[k].id)
    }

    fn format_price(&self, pane: u32, price: f64, out: &mut String) {
        let decimals = match self.pane_index(pane) {
            Some(0) | None => self.decimals,
            Some(k) => {
                let (_, side) = self.maps[k];
                self.panes[k].scales[side].decimals
            }
        };
        format_price(out, price, decimals);
    }

    fn bar_near(&self, pane: u32, x: f32) -> Option<(i64, [f64; 4])> {
        if pane != 0 || self.maps[0].1 != RIGHT {
            return None;
        }
        let rect = self.rect(0);
        let index = self.time.nearest_index(f64::from(x - rect.x0))?;
        let bar = self.series.bar(index)?;
        Some((bar.time, [bar.open, bar.high, bar.low, bar.close]))
    }

    fn bars(&self, from: i64, to: i64, each: &mut dyn FnMut(i64, [f64; 4], f64)) {
        let mut index = self.series.lower_bound(from);
        while let Some(bar) = self.series.bar(index) {
            if bar.time > to {
                break;
            }
            each(
                bar.time,
                [bar.open, bar.high, bar.low, bar.close],
                bar.volume,
            );
            index += 1;
        }
    }

    fn bars_before(&self, before: i64, count: usize, each: &mut dyn FnMut(i64, [f64; 4], f64)) {
        let end = self.series.lower_bound(before);
        for index in end.saturating_sub(count)..end {
            if let Some(bar) = self.series.bar(index) {
                each(
                    bar.time,
                    [bar.open, bar.high, bar.low, bar.close],
                    bar.volume,
                );
            }
        }
    }

    fn log_scale(&self, pane: u32) -> bool {
        self.pane_index(pane).is_some_and(|k| {
            let (_, side) = self.maps[k];
            self.panes[k].scales[side].mode == nxt_core::ScaleMode::Log
        })
    }
}

/// Text widths from the text cache, for the picture of one layer.
pub(crate) struct Measurer<'a> {
    pub(crate) text: &'a mut TextCache,
    pub(crate) events: &'a mut EventList,
    pub(crate) layer: usize,
}

impl Measure for Measurer<'_> {
    fn width(&mut self, text: &str) -> f32 {
        self.text.width(self.events, self.layer, text) as f32
    }
}

/// Text widths from the text cache between frames: what is held, estimates for the rest,
/// and no question to the host.
pub(crate) struct QuietMeasurer<'a> {
    pub(crate) text: &'a TextCache,
}

impl Measure for QuietMeasurer<'_> {
    fn width(&mut self, text: &str) -> f32 {
        self.text.quiet_width(text) as f32
    }
}

/// Runs `$body` with `$view`, the chart view, and `$drawings`, `$text`, `$pending`,
/// `$display` borrowed from the engine's fields.
macro_rules! with_view {
    ($engine:expr, |$view:ident, $drawings:ident, $text:ident, $pending:ident, $display:ident| $body:expr) => {{
        let Engine {
            base,
            resampled,
            derived,
            heikin,
            chart_type,
            time,
            panes,
            layout,
            sources,
            price_decimals,
            drawings: $drawings,
            text: $text,
            pending: $pending,
            display: $display,
            ..
        } = $engine;
        let series = if *chart_type == nxt_protocol::ChartType::HeikinAshi {
            heikin.series()
        } else {
            crate::shown(base, resampled, derived)
        };
        let $view = ChartView::new(series, time, panes, layout, sources, *price_decimals);
        $body
    }};
}

impl Engine {
    /// Gives a drawing command to the drawing engine.
    pub(crate) fn drawing_command(&mut self, command: &Command<'_>) {
        with_view!(self, |view, drawings, _text, pending, _display| {
            drawings.command(command, &view, pending);
        });
        self.take_drawing_dirty();
    }

    /// Marks the layers the drawing engine changed.
    pub(crate) fn take_drawing_dirty(&mut self) {
        let dirty = self.drawings.take_dirty();
        self.dirty[DRAWINGS] |= dirty.drawings;
        self.dirty[OVERLAY] |= dirty.overlay;
    }

    /// Offers a pointer event to the drawing engine. Returns whether it used it: then the
    /// chart neither pans nor zooms with it.
    pub(crate) fn drawing_pointer(&mut self, pointer: &Pointer) -> bool {
        // A gesture of the chart's own goes on without the drawings.
        if self.input_dragging() {
            return false;
        }
        let (x, y) = (f64::from(pointer.x), f64::from(pointer.y));
        let in_plot = self.layout.in_plot(x, y);
        // A press starts something only on a plot; the rest of a gesture follows the
        // pointer wherever it goes.
        let offered = match pointer.kind {
            PointerKind::Down | PointerKind::DoubleClick => in_plot,
            _ => in_plot || self.drawings.busy(),
        };
        if !offered {
            self.draw_cursor = None;
            return false;
        }
        if self.dirty[crate::BASE] {
            // The view changed since the last frame: the geometry hit-tests use is stale.
            self.drawings.invalidate();
        }
        // Hit-testing between frames measures without asking: a question now would be
        // answered to no frame's account.
        let reply = with_view!(self, |view, drawings, text, pending, _display| {
            let mut measure = QuietMeasurer { text };
            drawings.pointer(pointer, &view, &mut measure, pending)
        });
        self.draw_cursor = reply.cursor;
        if let Some((x0, x1)) = reply.zoom {
            self.zoom_to(f64::from(x0), f64::from(x1));
        }
        self.take_drawing_dirty();
        reply.consumed
    }

    /// Paints the drawings layer.
    pub(crate) fn paint_drawings(&mut self) {
        self.text.start_layer(DRAWINGS);
        self.display.layer(DRAWINGS as u32, true);
        if !self.layout.has_plot() {
            return;
        }
        // Signals and the trading overlay lie under the user's drawings.
        self.paint_signals();
        self.paint_trading(false);
        with_view!(self, |view, drawings, text, pending, display| {
            let mut measure = Measurer {
                text,
                events: pending,
                layer: DRAWINGS,
            };
            drawings.paint_drawings(&view, &mut measure, display);
        });
    }

    /// Paints the drawing engine's part of the overlay: the drawing being placed or
    /// dragged and the selected drawing's handles.
    pub(crate) fn paint_drawing_overlay(&mut self) {
        with_view!(self, |view, drawings, text, pending, display| {
            let mut measure = Measurer {
                text,
                events: pending,
                layer: OVERLAY,
            };
            drawings.paint_overlay(&view, &mut measure, display);
        });
    }

    /// Shows the bars between the CSS x `x0` and `x1` of the plot across its width.
    fn zoom_to(&mut self, x0: f64, x1: f64) {
        let left = self.layout.plot_left;
        let (i0, i1) = (
            self.time.x_to_index(x0 - left),
            self.time.x_to_index(x1 - left),
        );
        // A range that is empty, backwards or not a number zooms nothing.
        if i1.partial_cmp(&i0) != Some(core::cmp::Ordering::Greater) {
            return;
        }
        let width = self.time.width();
        self.time.set_bar_spacing(width / (i1 - i0));
        // Place the right end of the range at the right edge of the plot.
        let last = self.time.bar_count() as f64 - 1.0;
        self.time.set_right_offset(i1 - last);
        self.sticky = None;
        self.dirty = [true; crate::text::LAYERS];
    }
}
