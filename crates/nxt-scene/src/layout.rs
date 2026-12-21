//! Where things are: the device-pixel grid and the four regions of the drawing area.

use nxt_core::Clamp;

/// Height of the time axis in CSS pixels.
pub const TIME_AXIS_HEIGHT: f64 = 28.0;

/// Narrowest price axis in CSS pixels.
pub const MIN_PRICE_AXIS_WIDTH: f64 = 48.0;

/// Space left and right of a price label on the price axis, in CSS pixels.
pub const AXIS_PADDING: f64 = 8.0;

/// Largest drawing area the layout works with, in CSS pixels per side. A larger area is
/// laid out as if it had this size.
pub const MAX_SIDE: f64 = 10_000_000.0;

/// Device pixel ratios outside this range are treated as the nearest end of it.
pub const MIN_RATIO: f64 = 0.1;
/// See [`MIN_RATIO`].
pub const MAX_RATIO: f64 = 32.0;

/// The grid of device pixels: converts between CSS pixels and whole device pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    ratio: f64,
}

impl Grid {
    /// The grid of a device pixel ratio.
    pub fn new(dpr: f32) -> Grid {
        let ratio = f64::from(dpr);
        Grid {
            ratio: if ratio.is_finite() {
                ratio.clamped(MIN_RATIO, MAX_RATIO)
            } else {
                1.0
            },
        }
    }

    /// Device pixels per CSS pixel.
    pub fn ratio(self) -> f64 {
        self.ratio
    }

    /// A CSS position in device pixels, not rounded.
    pub fn device(self, css: f64) -> f64 {
        css * self.ratio
    }

    /// A number of device pixels in CSS pixels.
    pub fn css(self, device: f64) -> f64 {
        device / self.ratio
    }

    /// The nearest CSS position that lies on a device pixel edge.
    pub fn snap(self, css: f64) -> f64 {
        (css * self.ratio).round() / self.ratio
    }

    /// The last device pixel edge at or before a CSS position.
    pub fn floor(self, css: f64) -> f64 {
        (css * self.ratio).floor() / self.ratio
    }

    /// The first device pixel edge at or after a CSS position.
    pub fn ceil(self, css: f64) -> f64 {
        (css * self.ratio).ceil() / self.ratio
    }

    /// Width of every line and of a candle's wick in device pixels: the ratio rounded down
    /// to an odd number, so that a line can be centered on a device pixel. One at ratios
    /// below 3, three from 3 to below 5.
    pub fn line_width(self) -> f64 {
        let whole = self.ratio.floor().max(1.0);
        if whole % 2.0 == 0.0 {
            whole - 1.0
        } else {
            whole
        }
    }
}

/// One of the regions of the drawing area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    /// The plot area of a pane, by its index from the top.
    Plot(usize),
    /// A price axis beside a pane: the pane's index and the side, 0 right or 1 left.
    PriceAxis(usize, usize),
    /// The separator below pane `i`, between it and pane `i + 1`.
    Separator(usize),
    /// The time axis, below the panes.
    TimeAxis,
    /// A corner beside the time axis, under a price axis.
    Corner,
}

/// The regions of the drawing area. Every edge lies on a device pixel.
///
/// From left to right: the left price axis (`plot_left` wide, 0 when no scale on the left
/// is in use), the plot and the right price axis. From top to bottom: the panes, which
/// share the plot's height, and the time axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The device-pixel grid.
    pub grid: Grid,
    /// Width of the drawing area, rounded down to a device pixel.
    pub width: f64,
    /// Height of the drawing area, rounded down to a device pixel.
    pub height: f64,
    /// Left edge of the plot: the width of the left price axis.
    pub plot_left: f64,
    /// Width of the plot. The price axes take the rest of the width.
    pub plot_width: f64,
    /// Height of the plot. The time axis takes the rest of the height.
    pub plot_height: f64,
}

impl Layout {
    /// The layout of a `width` × `height` area whose right price axis wants `axis_width`
    /// and whose left one wants `left_width`.
    pub fn new(width: f32, height: f32, dpr: f32, axis_width: f64, left_width: f64) -> Layout {
        let grid = Grid::new(dpr);
        let side = |value: f32| {
            let value = f64::from(value);
            if value.is_finite() {
                grid.floor(value.clamped(0.0, MAX_SIDE))
            } else {
                0.0
            }
        };
        let width = side(width);
        let height = side(height);
        let plot_left = grid.floor(left_width.clamped(0.0, width));
        Layout {
            grid,
            width,
            height,
            plot_left,
            plot_width: grid.floor((width - axis_width - plot_left).max(0.0)),
            plot_height: grid.floor((height - TIME_AXIS_HEIGHT).max(0.0)),
        }
    }

    /// Right edge of the plot, where the right price axis starts.
    pub fn plot_right(&self) -> f64 {
        self.plot_left + self.plot_width
    }

    /// Whether the plot has room for anything.
    pub fn has_plot(&self) -> bool {
        self.plot_width > 0.0 && self.plot_height > 0.0
    }

    /// Whether a point is inside the drawing area.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= 0.0 && y >= 0.0 && x < self.width && y < self.height
    }

    /// Whether a point is inside the plot.
    pub fn in_plot(&self, x: f64, y: f64) -> bool {
        x >= self.plot_left && y >= 0.0 && x < self.plot_right() && y < self.plot_height
    }
}
