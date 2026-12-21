//! A drawing, and what the engine needs to know about the chart it is drawn on.

pub use nxt_protocol::Anchor;
use nxt_protocol::{drawing_flag, DrawingHeader};

use crate::geom::{Rect, P};
use crate::style::Style;

/// The x of a screen anchor is in millionths of the plot's width.
pub const SCREEN_X: f64 = 1_000_000.0;

/// One drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub id: u32,
    pub tool: u32,
    pub pane: u32,
    pub locked: bool,
    pub hidden: bool,
    /// The user cannot hover, select, move, edit or delete it by pointer, key or eraser.
    pub unselectable: bool,
    /// Left out of the saved document.
    pub no_export: bool,
    /// Not a step of the undo history, and not touched by undo and redo.
    pub no_undo: bool,
    /// Paint order: higher is on top. Equal `z` paints in the order of `seq`.
    pub z: i32,
    /// Order among drawings of the same `z`. Not saved: rebuilt from the order of a
    /// document.
    pub seq: u64,
    pub anchors: Vec<Anchor>,
    pub style: Style,
    /// Properties of a saved document that this version does not know: the key and the
    /// raw JSON text of the value, written back unchanged.
    pub extra: Vec<(String, String)>,
}

impl Drawing {
    /// The header of the wire, with `selected` as the selection flag.
    pub fn header(&self, selected: bool) -> DrawingHeader {
        let mut flags = 0;
        if self.locked {
            flags |= drawing_flag::LOCKED;
        }
        if self.hidden {
            flags |= drawing_flag::HIDDEN;
        }
        if selected {
            flags |= drawing_flag::SELECTED;
        }
        if self.unselectable {
            flags |= drawing_flag::UNSELECTABLE;
        }
        if self.no_export {
            flags |= drawing_flag::NO_EXPORT;
        }
        if self.no_undo {
            flags |= drawing_flag::NO_UNDO;
        }
        DrawingHeader {
            id: self.id,
            tool: self.tool,
            pane: self.pane,
            flags,
            z: self.z,
        }
    }

    /// The paint order key.
    pub fn order(&self) -> (i32, u64) {
        (self.z, self.seq)
    }
}

/// The chart a drawing is drawn on, as the engine sees it. The scene implements it.
///
/// Positions are CSS pixels of the drawing area. Times are milliseconds; a time between
/// bars, or before the first or after the last, has a place found from the interval.
pub trait Chart {
    /// x of `time`.
    fn x(&self, time: i64) -> f32;
    /// The time at `x`.
    fn time(&self, x: f32) -> i64;
    /// Bar position of `time` (0 for the first bar), fractional between bars.
    fn index(&self, time: i64) -> f64;
    /// y of `price` in `pane`; NaN when the pane's scale cannot show it.
    fn y(&self, pane: u32, price: f64) -> f32;
    /// The price at `y` in `pane`.
    fn price(&self, pane: u32, y: f32) -> f64;
    /// The plot of `pane`, `None` when there is no such pane.
    fn plot(&self, pane: u32) -> Option<Rect>;
    /// The pane whose plot holds `p`.
    fn pane_at(&self, p: P) -> Option<u32>;
    /// Appends `price` as the price scale of `pane` writes it.
    fn format_price(&self, pane: u32, price: f64, out: &mut String);
    /// The bar nearest to `x` with its open, high, low and close, when `pane` shows the
    /// main series.
    fn bar_near(&self, pane: u32, x: f32) -> Option<(i64, [f64; 4])>;
    /// The series, for the tools that read bars: calls `each` with the time, the open,
    /// high, low and close, and the volume of every bar of the displayed series whose time
    /// is from `from` to `to`, oldest first. The one way a tool reads the data, so a tool
    /// works on any interval and during replay.
    fn bars(&self, from: i64, to: i64, each: &mut dyn FnMut(i64, [f64; 4], f64));

    /// As [`Chart::bars`], for the newest `count` bars whose time is before `before`,
    /// oldest first. A chart that can find a bar by time overrides it, so that the cost
    /// does not grow with the bars before them; `bars_before(i64::MAX, 1, …)` is the last
    /// bar.
    fn bars_before(&self, before: i64, count: usize, each: &mut dyn FnMut(i64, [f64; 4], f64)) {
        let end = before.saturating_sub(1);
        let mut total = 0usize;
        self.bars(i64::MIN, end, &mut |_, _, _| total += 1);
        let mut skip = total.saturating_sub(count);
        self.bars(i64::MIN, end, &mut |time, ohlc, volume| {
            if skip == 0 {
                each(time, ohlc, volume);
            } else {
                skip -= 1;
            }
        });
    }

    /// Calls `each` with the time and close of every bar from `from` to `to`.
    fn closes(&self, from: i64, to: i64, each: &mut dyn FnMut(i64, f64)) {
        self.bars(from, to, &mut |time, ohlc, _| each(time, ohlc[3]));
    }

    /// The time one bar after `time`: the same place in the next bar, extrapolated with the
    /// interval after the last bar. A chart that cannot say gives `time`.
    fn bar_after(&self, time: i64) -> i64 {
        time
    }

    /// Whether the price scale of `pane` is logarithmic: a line between two prices is
    /// straight in log price.
    fn log_scale(&self, _pane: u32) -> bool {
        false
    }
}

/// Widths of text, measured by the host.
pub trait Measure {
    /// Width of `text` at 12 CSS pixels, the interface size.
    fn width(&mut self, text: &str) -> f32;
}

/// The size [`Measure::width`] measures at.
pub const MEASURE_SIZE: f32 = 12.0;
