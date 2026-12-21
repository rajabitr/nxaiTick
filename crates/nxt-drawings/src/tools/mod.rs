//! The tools: what each one is called, how many anchors it takes, which properties it has,
//! and how its anchors become geometry. Painting and hit-testing are not here: they work on
//! the geometry, the same for every tool.

mod annotations;
mod cycles;
mod fib;
mod lines;
mod measuring;
mod patterns;
mod pitchfork;
mod shapes;
mod trading;

use core::fmt::Write as _;

use nxt_protocol::{Align, Anchor, Baseline, Clamp, PropKey};

use crate::geom::{Geometry, Rect, Stroke, P};
use crate::model::{Chart, Drawing, Measure, MEASURE_SIZE, SCREEN_X};
use crate::style::{dash, Style};

pub use fib::default_fib_levels;

/// Tool numbers, as on the wire.
pub mod id {
    pub const CURSOR: u32 = 0;
    pub const DOT: u32 = 1;
    pub const ARROW_CURSOR: u32 = 2;
    pub const ERASER: u32 = 3;
    pub const ZOOM: u32 = 4;

    pub const TREND_LINE: u32 = 10;
    pub const RAY: u32 = 11;
    pub const EXTENDED: u32 = 12;
    pub const HORIZONTAL_LINE: u32 = 13;
    pub const HORIZONTAL_RAY: u32 = 14;
    pub const VERTICAL_LINE: u32 = 15;
    pub const CROSS_LINE: u32 = 16;
    pub const INFO_LINE: u32 = 17;
    pub const TREND_ANGLE: u32 = 18;
    pub const ARROW: u32 = 19;
    pub const PARALLEL_CHANNEL: u32 = 20;
    pub const DISJOINT_ANGLE: u32 = 21;
    pub const FLAT_BOTTOM: u32 = 22;
    pub const REGRESSION_TREND: u32 = 23;

    pub const RECTANGLE: u32 = 30;
    pub const ROTATED_RECTANGLE: u32 = 31;
    pub const CIRCLE: u32 = 32;
    pub const ELLIPSE: u32 = 33;
    pub const TRIANGLE: u32 = 34;
    pub const POLYLINE: u32 = 35;
    pub const PATH: u32 = 36;
    pub const CURVE: u32 = 37;
    pub const DOUBLE_CURVE: u32 = 38;
    pub const ARC: u32 = 39;
    pub const BRUSH: u32 = 40;
    pub const HIGHLIGHTER: u32 = 41;

    pub const TEXT: u32 = 50;
    pub const ANCHORED_TEXT: u32 = 51;
    pub const NOTE: u32 = 52;
    pub const ANCHORED_NOTE: u32 = 53;
    pub const SIGNPOST: u32 = 54;
    pub const CALLOUT: u32 = 55;
    pub const BALLOON: u32 = 56;
    pub const PRICE_LABEL: u32 = 57;
    pub const PRICE_NOTE: u32 = 58;
    pub const ARROW_MARKER: u32 = 59;
    pub const ARROW_UP: u32 = 60;
    pub const ARROW_DOWN: u32 = 61;
    pub const ARROW_LEFT: u32 = 62;
    pub const ARROW_RIGHT: u32 = 63;
    pub const FLAG: u32 = 64;
    pub const ICON: u32 = 65;

    pub const FIB_RETRACEMENT: u32 = 70;
    pub const FIB_TREND_EXT: u32 = 71;
    pub const FIB_CHANNEL: u32 = 72;
    pub const FIB_TIMEZONE: u32 = 73;
    pub const FIB_TREND_TIME: u32 = 74;
    pub const FIB_SPEED_RESIST_FAN: u32 = 75;
    pub const FIB_SPEED_RESIST_ARCS: u32 = 76;
    pub const FIB_CIRCLES: u32 = 77;
    pub const FIB_SPIRAL: u32 = 78;
    pub const FIB_WEDGE: u32 = 79;

    pub const PITCHFORK: u32 = 80;
    pub const SCHIFF_PITCHFORK: u32 = 81;
    pub const SCHIFF_PITCHFORK_MODIFIED: u32 = 82;
    pub const INSIDE_PITCHFORK: u32 = 83;
    pub const PITCHFAN: u32 = 84;
    pub const GANNBOX: u32 = 85;
    pub const GANNBOX_SQUARE: u32 = 86;
    pub const GANNBOX_FIXED: u32 = 87;
    pub const GANNBOX_FAN: u32 = 88;

    pub const TRIANGLE_PATTERN: u32 = 90;
    pub const ABCD_PATTERN: u32 = 91;
    pub const XABCD_PATTERN: u32 = 92;
    pub const CYPHER_PATTERN: u32 = 93;
    pub const THREE_DRIVES_PATTERN: u32 = 94;
    pub const HEAD_AND_SHOULDERS: u32 = 95;
    pub const ELLIOTT_IMPULSE_WAVE: u32 = 96;
    pub const ELLIOTT_CORRECTION: u32 = 97;
    pub const ELLIOTT_TRIANGLE_WAVE: u32 = 98;
    pub const ELLIOTT_DOUBLE_COMBO: u32 = 99;
    pub const ELLIOTT_TRIPLE_COMBO: u32 = 100;

    pub const CYCLIC_LINES: u32 = 105;
    pub const TIME_CYCLES: u32 = 106;
    pub const SINE_LINE: u32 = 107;

    pub const LONG_POSITION: u32 = 110;
    pub const SHORT_POSITION: u32 = 111;
    pub const MEASURE: u32 = 112;
    pub const PRICE_RANGE: u32 = 113;
    pub const DATE_RANGE: u32 = 114;
    pub const DATE_AND_PRICE_RANGE: u32 = 115;
    pub const FORECAST: u32 = 116;
    pub const PROJECTION: u32 = 117;
    pub const BARS_PATTERN: u32 = 118;
    pub const GHOST_FEED: u32 = 119;
    pub const FIXED_RANGE_VOLUME_PROFILE: u32 = 120;
}

/// Tools that make no drawing: they change what the pointer does.
pub const CURSOR_TOOLS: [(u32, &str); 5] = [
    (id::CURSOR, "cursor"),
    (id::DOT, "dot"),
    (id::ARROW_CURSOR, "arrow_cursor"),
    (id::ERASER, "eraser"),
    (id::ZOOM, "zoom"),
];

/// How many anchors a tool takes, and so how it is drawn with the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// Exactly this many, one click each (or one drag for the first two).
    Exactly(usize),
    /// At least this many; a double click or Enter finishes.
    AtLeast(usize),
    /// A freehand stroke: one drag records every point.
    Stroke,
}

impl Count {
    /// Whether `n` anchors are right for a finished drawing.
    pub fn accepts(self, n: usize) -> bool {
        match self {
            Count::Exactly(k) => n == k,
            Count::AtLeast(k) => (k..=nxt_protocol::MAX_ANCHORS as usize).contains(&n),
            Count::Stroke => (2..=nxt_protocol::MAX_ANCHORS as usize).contains(&n),
        }
    }
}

/// Where the handle of a tool goes and what dragging it does.
pub type Handles = fn(&Shape<'_>, &mut Vec<P>);
/// Moves the anchors of `drawing` for handle `handle` dragged to `to` (data space, and
/// `px` in pixels). `before` is the drawing as it was when the drag began.
pub type Drag = fn(&dyn Chart, &Drawing, &mut Drawing, usize, Anchor, P);

/// One tool.
pub struct Tool {
    pub id: u32,
    pub name: &'static str,
    pub count: Count,
    /// Anchors are fractions of the plot, not time and price.
    pub screen: bool,
    /// The properties it has, in the order events and documents list them.
    pub props: &'static [PropKey],
    /// Sets the tool's own defaults over [`Style::default`].
    pub defaults: fn(&mut Style),
    /// Anchors to geometry.
    pub build: fn(&mut Build<'_>),
    /// Handles other than one per anchor.
    pub handles: Option<Handles>,
    pub drag: Option<Drag>,
}

impl Tool {
    pub fn style(&self) -> Style {
        let mut style = Style::default();
        (self.defaults)(&mut style);
        style
    }

    pub fn has(&self, key: PropKey) -> bool {
        self.props.contains(&key)
    }

    /// Whether the text of the tool has the color of its line until it is given one: a
    /// line or a box that can carry a text.
    pub fn text_follows_line(&self) -> bool {
        let style = self.style();
        self.has(PropKey::TextColor) && style.text_color == style.line_color
    }
}

/// Every tool that makes a drawing, ordered by number.
pub fn all() -> impl Iterator<Item = &'static Tool> {
    lines::TOOLS
        .iter()
        .chain(shapes::TOOLS)
        .chain(annotations::TOOLS)
        .chain(fib::TOOLS)
        .chain(pitchfork::TOOLS)
        .chain(patterns::TOOLS)
        .chain(cycles::TOOLS)
        .chain(trading::TOOLS)
        .chain(measuring::TOOLS)
}

/// The tool numbered `id`.
pub fn find(id: u32) -> Option<&'static Tool> {
    all().find(|tool| tool.id == id)
}

/// The tool called `name`.
pub fn by_name(name: &str) -> Option<&'static Tool> {
    all().find(|tool| tool.name == name)
}

/// The name of any tool, cursor tools included.
pub fn name(id: u32) -> Option<&'static str> {
    find(id).map(|tool| tool.name).or_else(|| {
        CURSOR_TOOLS
            .iter()
            .find(|(number, _)| *number == id)
            .map(|(_, name)| *name)
    })
}

/// Line properties most tools share.
pub(crate) const LINE: [PropKey; 3] = [PropKey::LineColor, PropKey::LineWidth, PropKey::LineDash];

/// A drawing placed on the chart: its anchors in pixels, read by handles and builders.
pub struct Shape<'a> {
    pub chart: &'a dyn Chart,
    pub drawing: &'a Drawing,
    pub px: &'a [P],
    pub plot: Rect,
}

impl Shape<'_> {
    /// Anchor `i` in pixels; the last one when there are fewer.
    pub fn at(&self, i: usize) -> P {
        self.px
            .get(i)
            .or(self.px.last())
            .copied()
            .unwrap_or([0.0, 0.0])
    }

    pub fn style(&self) -> &Style {
        &self.drawing.style
    }

    pub fn stroke(&self) -> Stroke {
        let style = self.style();
        Stroke::solid(style.line_color, style.line_width as f32).dashed(dash(style.line_dash))
    }

    /// The y of `price` in the drawing's pane.
    pub fn y(&self, price: f64) -> f32 {
        self.chart.y(self.drawing.pane, price)
    }
}

/// Anchor `a` of a drawing of `pane` in pixels.
pub fn to_px(chart: &dyn Chart, pane: u32, screen: bool, plot: Rect, a: Anchor) -> P {
    if screen {
        [
            plot.x0 + (a.time_ms as f64 / SCREEN_X) as f32 * plot.width(),
            plot.y0 + a.price as f32 * plot.height(),
        ]
    } else {
        [chart.x(a.time_ms), chart.y(pane, a.price)]
    }
}

/// The anchor at pixel `p` for a drawing of `pane`.
pub fn to_anchor(chart: &dyn Chart, pane: u32, screen: bool, plot: Rect, p: P) -> Anchor {
    if screen {
        let fx = ((p[0] - plot.x0) / plot.width().max(1.0)).clamped(0.0, 1.0);
        let fy = ((p[1] - plot.y0) / plot.height().max(1.0)).clamped(0.0, 1.0);
        Anchor {
            time_ms: libm::round(f64::from(fx) * SCREEN_X) as i64,
            price: f64::from(fy),
        }
    } else {
        Anchor {
            time_ms: chart.time(p[0]),
            price: chart.price(pane, p[1]),
        }
    }
}

/// How a block of text is boxed.
#[derive(Debug, Clone, Copy)]
pub struct TextBox {
    pub size: f32,
    pub color: u32,
    pub background: u32,
    pub border: u32,
    pub pad: f32,
    pub radius: f32,
    /// Alignment of the lines inside the box.
    pub align: Align,
}

/// What a tool builds with: the shape, the geometry it adds to, and text measuring.
pub struct Build<'a> {
    pub shape: Shape<'a>,
    pub g: &'a mut Geometry,
    pub measure: &'a mut dyn Measure,
    /// A string to format labels in, kept between frames.
    pub scratch: &'a mut String,
}

impl Build<'_> {
    pub fn at(&self, i: usize) -> P {
        self.shape.at(i)
    }

    pub fn style(&self) -> &Style {
        self.shape.style()
    }

    pub fn stroke(&self) -> Stroke {
        self.shape.stroke()
    }

    pub fn plot(&self) -> Rect {
        self.shape.plot
    }

    /// Width of one line of `text` at `size`.
    pub fn width(&mut self, text: &str, size: f32) -> f32 {
        self.measure.width(text) * size / MEASURE_SIZE
    }

    /// A box of text, one line per `\n`, placed so that its point at (`h`, `v`) is at
    /// `origin`. Returns the box. Empty text makes no box.
    pub fn text_box(&mut self, origin: P, h: Align, v: Baseline, text: &str, tb: TextBox) -> Rect {
        if text.is_empty() {
            return Rect {
                x0: origin[0],
                y0: origin[1],
                x1: origin[0],
                y1: origin[1],
            };
        }
        let line_height = tb.size * 1.3;
        let mut widest = 0.0f32;
        let mut lines = 0usize;
        for line in text.split('\n') {
            widest = widest.max(self.width(line, tb.size));
            lines += 1;
        }
        let w = widest + 2.0 * tb.pad;
        let h_box = lines as f32 * line_height + 2.0 * tb.pad;
        let x0 = match h {
            Align::Left => origin[0],
            Align::Center => origin[0] - w / 2.0,
            Align::Right => origin[0] - w,
        };
        let y0 = match v {
            Baseline::Top => origin[1],
            Baseline::Middle => origin[1] - h_box / 2.0,
            Baseline::Bottom | Baseline::Alphabetic => origin[1] - h_box,
        };
        let r = Rect {
            x0,
            y0,
            x1: x0 + w,
            y1: y0 + h_box,
        };
        if crate::geom::shows(tb.background) || crate::geom::shows(tb.border) {
            self.g
                .rounded(r, tb.radius, tb.background, Stroke::solid(tb.border, 1.0));
        }
        let x = match tb.align {
            Align::Left => r.x0 + tb.pad,
            Align::Center => (r.x0 + r.x1) / 2.0,
            Align::Right => r.x1 - tb.pad,
        };
        for (i, line) in text.split('\n').enumerate() {
            let width = self.width(line, tb.size);
            let y = r.y0 + tb.pad + line_height * (i as f32 + 0.5);
            self.g.text(
                [x, y],
                line,
                width,
                tb.color,
                tb.size,
                tb.align,
                Baseline::Middle,
            );
        }
        r
    }

    /// A box of text formatted by `write`, as [`Build::text_box`].
    pub fn format_box(
        &mut self,
        origin: P,
        h: Align,
        v: Baseline,
        tb: TextBox,
        write: impl FnOnce(&mut String, &dyn Chart, u32),
    ) -> Rect {
        let mut text = core::mem::take(self.scratch);
        text.clear();
        write(&mut text, self.shape.chart, self.shape.drawing.pane);
        let r = self.text_box(origin, h, v, &text, tb);
        *self.scratch = text;
        r
    }

    /// The drawing's own text, boxed with its own colors.
    pub fn own_text(&mut self, origin: P, h: Align, v: Baseline, pad: f32, radius: f32) -> Rect {
        let drawing = self.shape.drawing;
        let tb = drawing.style.text_box(pad, radius);
        self.text_box(origin, h, v, &drawing.style.text, tb)
    }
}

impl Style {
    /// The text box of a drawing's own text.
    pub fn text_box(&self, pad: f32, radius: f32) -> TextBox {
        TextBox {
            size: self.font_size as f32,
            color: self.text_color,
            background: self.background_color,
            border: self.border_color,
            pad,
            radius,
            align: match self.text_align {
                1 => Align::Center,
                2 => Align::Right,
                _ => Align::Left,
            },
        }
    }
}

/// Writes a price change as `+1.25 (+2.50%)`.
pub(crate) fn write_change(out: &mut String, chart: &dyn Chart, pane: u32, from: f64, to: f64) {
    let change = to - from;
    if change >= 0.0 {
        out.push('+');
    } else {
        out.push('-');
    }
    chart.format_price(pane, change.abs(), out);
    if from != 0.0 {
        let _ = write!(out, " ({:+.2}%)", change / from.abs() * 100.0);
    }
}

/// Writes a span of time as `3d 4h`, `5h 10m` or `45m`.
pub(crate) fn write_span(out: &mut String, ms: i64) {
    let minutes = ms.unsigned_abs() / 60_000;
    let (days, hours, mins) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    let _ = if days > 0 {
        write!(out, "{days}d {hours}h")
    } else if hours > 0 {
        write!(out, "{hours}h {mins}m")
    } else {
        write!(out, "{mins}m")
    };
}
