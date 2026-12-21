//! Geometry for lines and areas: a pane as a grid of device pixels, lines folded to one
//! low and one high per device-pixel column, and clipping to the pane.
//!
//! Lines and areas are worked out in CSS pixels relative to the pane (x from the left of
//! the plot, y from the top of the pane), clipped to the pane, and written with the pane's
//! origin added. Rectangles are worked out in whole device pixels, as the candles are.

use crate::layout::Grid;
use nxt_core::{Clamp, PriceScale, TimeScale, ValueMap};
use nxt_protocol::{Dash, DisplayList};

/// Added to a position in device pixels before it is rounded down to a pixel: a bar center
/// that is on a pixel edge but for the last bits of the arithmetic goes to the pixel it
/// belongs to, so that equally spaced bars are drawn equally spaced.
pub(crate) const EDGE_SLACK: f64 = 1.0e-6;

/// No device coordinate is worked with beyond this, in either direction: more than the
/// largest drawing area has at the largest ratio, and far from the limits of an `f32`.
pub(crate) const FAR: f64 = 1.0e9;

/// An `f64` coordinate as it is written. Coordinates are kept finite and small long before
/// this point; the check is the last line of defence against writing a NaN.
pub(crate) fn px(value: f64) -> f32 {
    let value = value as f32;
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// A pane as a grid of device pixels: `columns` wide and `rows` high, with its top-left
/// corner at the device pixel (`left`, `top`) of the drawing area.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Plot {
    pub(crate) grid: Grid,
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) columns: f64,
    pub(crate) rows: f64,
    /// Line width in device pixels. Odd.
    pub(crate) line: f64,
}

impl Plot {
    /// Adds the rectangle of the device pixels `x0..x1` by `y0..y1` of the pane, cut to
    /// the pane. Nothing is added when nothing of it is inside. Called for every bar painted.
    #[inline]
    pub(crate) fn push(&self, out: &mut Vec<[f32; 4]>, x0: f64, x1: f64, y0: f64, y1: f64) {
        let (x0, x1) = (x0.max(0.0), x1.min(self.columns));
        let (y0, y1) = (y0.max(0.0), y1.min(self.rows));
        if x0 < x1 && y0 < y1 {
            let css = |device: f64| px(self.grid.css(device));
            out.push([
                css(x0 + self.left),
                css(y0 + self.top),
                css(x1 - x0),
                css(y1 - y0),
            ]);
        }
    }

    /// Center of a line whose middle device pixel is the one that holds the CSS position
    /// `at`, out of `limit` pixels, written with `origin` device pixels added. `None` when
    /// that pixel is outside.
    fn stroke(&self, at: f64, limit: f64, origin: f64) -> Option<f32> {
        let pixel = (self.grid.device(at) + EDGE_SLACK).floor();
        (pixel >= 0.0 && pixel < limit).then(|| px(self.grid.css(pixel + 0.5 + origin)))
    }

    /// Center of a vertical line through the CSS position `x` of the plot.
    pub(crate) fn vertical(&self, x: f64) -> Option<f32> {
        self.stroke(x, self.columns, self.left)
    }

    /// Center of a horizontal line through the CSS position `y` of the pane.
    pub(crate) fn horizontal(&self, y: f64) -> Option<f32> {
        self.stroke(y, self.rows, self.top)
    }

    /// Line width in CSS pixels.
    pub(crate) fn line_width(&self) -> f32 {
        px(self.grid.css(self.line))
    }

    /// Left edge in CSS pixels, as written.
    pub(crate) fn x0(&self) -> f32 {
        px(self.grid.css(self.left))
    }

    /// Right edge in CSS pixels, as written.
    pub(crate) fn x1(&self) -> f32 {
        px(self.grid.css(self.left + self.columns))
    }

    /// Top edge in CSS pixels, as written.
    pub(crate) fn y0(&self) -> f32 {
        px(self.grid.css(self.top))
    }

    /// Bottom edge in CSS pixels, as written.
    pub(crate) fn y1(&self) -> f32 {
        px(self.grid.css(self.top + self.rows))
    }

    /// Width of the pane in CSS pixels.
    pub(crate) fn width(&self) -> f64 {
        self.grid.css(self.columns)
    }

    /// Height of the pane in CSS pixels.
    pub(crate) fn height(&self) -> f64 {
        self.grid.css(self.rows)
    }

    /// A point of the pane in CSS pixels, as written.
    fn point(&self, [x, y]: [f64; 2]) -> [f32; 2] {
        [
            px(x + self.grid.css(self.left)),
            px(y + self.grid.css(self.top)),
        ]
    }
}

/// Width of a candle's body in device pixels for a slot of `slot` device pixels: odd, so
/// that the wick is centered, and at least one pixel narrower than the slot rounded down,
/// so that two neighbors never touch.
pub(crate) fn body_width(slot: f64) -> f64 {
    let widest = (slot * BODY_FRACTION).min(slot.floor() - 1.0).floor();
    let odd = if widest % 2.0 == 0.0 {
        widest - 1.0
    } else {
        widest
    };
    odd.max(1.0)
}

/// Largest share of a bar's slot that the body of a candle takes.
pub(crate) const BODY_FRACTION: f64 = 0.8;

/// The part of the segment `a`–`b` inside `0..=width` × `0..=height`, or `None`.
/// Liang–Barsky: the segment as `a + t (b − a)`, cut by each of the four edges.
fn clip_segment(a: [f64; 2], b: [f64; 2], width: f64, height: f64) -> Option<([f64; 2], [f64; 2])> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let mut t0: f64 = 0.0;
    let mut t1: f64 = 1.0;
    for (p, q) in [
        (-dx, a[0]),
        (dx, width - a[0]),
        (-dy, a[1]),
        (dy, height - a[1]),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    if t0 > t1 {
        return None;
    }
    let at = |t: f64| [a[0] + t * dx, a[1] + t * dy];
    Some((
        if t0 > 0.0 { at(t0) } else { a },
        if t1 < 1.0 { at(t1) } else { b },
    ))
}

/// Cuts the polygon `input` to `0..=width` × `0..=height` (Sutherland–Hodgman), into
/// `output`. `spare` is a buffer for the passes between edges.
fn clip_polygon(
    input: &[[f64; 2]],
    width: f64,
    height: f64,
    output: &mut Vec<[f64; 2]>,
    spare: &mut Vec<[f64; 2]>,
) {
    output.clear();
    output.extend_from_slice(input);
    // Each edge keeps the points with `inside(p) >= 0`, where `inside` is linear.
    let edges: [&dyn Fn([f64; 2]) -> f64; 4] =
        [&|p| p[0], &|p| width - p[0], &|p| p[1], &|p| height - p[1]];
    for inside in edges {
        if output.is_empty() {
            return;
        }
        std::mem::swap(output, spare);
        output.clear();
        let n = spare.len();
        for k in 0..n {
            let current = spare[k];
            let previous = spare[(k + n - 1) % n];
            let (c, p) = (inside(current), inside(previous));
            if (c >= 0.0) != (p >= 0.0) {
                let t = p / (p - c);
                output.push([
                    previous[0] + t * (current[0] - previous[0]),
                    previous[1] + t * (current[1] - previous[1]),
                ]);
            }
            if c >= 0.0 {
                output.push(current);
            }
        }
    }
}

/// How a line is stroked.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stroke {
    pub(crate) rgba: u32,
    pub(crate) width: f32,
    pub(crate) dash: Dash,
}

/// Buffers for lines and areas, kept from frame to frame.
#[derive(Debug, Default)]
pub(crate) struct Trace {
    /// The points of the line being built, in CSS pixels of the pane. NaN in `y` breaks it.
    pub(crate) raw: Vec<[f64; 2]>,
    /// A second line, for areas between two lines.
    pub(crate) other: Vec<[f64; 2]>,
    /// A polygon being built.
    pub(crate) shape: Vec<[f64; 2]>,
    clipped: Vec<[f64; 2]>,
    spare: Vec<[f64; 2]>,
    out: Vec<[f32; 2]>,
    /// The device column being folded, and its lowest and highest points.
    column: f64,
    first: Option<[f64; 2]>,
    second: Option<[f64; 2]>,
}

impl Trace {
    /// Starts a new line in `raw`.
    pub(crate) fn begin(&mut self) {
        self.raw.clear();
        self.column = f64::NAN;
        self.first = None;
        self.second = None;
    }

    /// Adds a point. With `dense`, points that share a device column are folded into
    /// their lowest and highest, so that a line over more bars than pixels keeps every
    /// spike and has at most two points per column.
    #[inline(always)]
    pub(crate) fn point(&mut self, x: f64, y: f64, dense: bool, ratio: f64) {
        if !y.is_finite() {
            self.flush_column();
            self.raw.push([x, f64::NAN]);
            return;
        }
        let y = y.clamped(-FAR, FAR);
        if !dense {
            self.raw.push([x, y]);
            return;
        }
        let column = (x * ratio + EDGE_SLACK).floor();
        let point = [x, y];
        match (self.first, self.second) {
            (Some(low), Some(high)) if column == self.column => {
                if y < low[1] {
                    self.first = Some(point);
                }
                if y > high[1] {
                    self.second = Some(point);
                }
            }
            _ => {
                self.flush_column();
                self.column = column;
                self.first = Some(point);
                self.second = Some(point);
            }
        }
    }

    /// Writes the folded column: its lowest and highest points in the order they came.
    fn flush_column(&mut self) {
        if let (Some(low), Some(high)) = (self.first.take(), self.second.take()) {
            if low == high {
                self.raw.push(low);
            } else if low[0] <= high[0] {
                self.raw.push(low);
                self.raw.push(high);
            } else {
                self.raw.push(high);
                self.raw.push(low);
            }
        }
        self.column = f64::NAN;
    }

    /// Ends the line: writes the column being folded.
    pub(crate) fn finish(&mut self) {
        self.flush_column();
    }

    /// Ends the line and writes it, cut to the pane, as one Polyline for each stretch
    /// without a break that is inside the pane.
    pub(crate) fn stroke(&mut self, plot: &Plot, stroke: Stroke, display: &mut DisplayList) {
        self.flush_column();
        stroke_points(&self.raw, &mut self.out, plot, stroke, display);
    }

    /// Writes the polygon in `shape`, cut to the pane.
    pub(crate) fn fill(&mut self, plot: &Plot, rgba: u32, display: &mut DisplayList) {
        fill_points(
            &self.shape,
            [&mut self.clipped, &mut self.spare],
            &mut self.out,
            plot,
            rgba,
            display,
        );
    }

    /// Makes `shape` the area between the line and the height `bottom`.
    pub(crate) fn close_to(&mut self, bottom: f64) {
        self.flush_column();
        self.shape.clear();
        self.shape.extend(
            self.raw
                .iter()
                .copied()
                .filter(|point| point[1].is_finite()),
        );
        let (Some(first), Some(last)) = (self.shape.first().copied(), self.shape.last().copied())
        else {
            return;
        };
        self.shape.push([last[0], bottom]);
        self.shape.push([first[0], bottom]);
    }

    /// Draws the line in two colors, the `up` pair above the height `middle` and the
    /// `down` pair below it: each part of the line in its line color and the area between
    /// it and `middle` in its fill color.
    pub(crate) fn baseline(
        &mut self,
        plot: &Plot,
        middle: f64,
        [up, down]: [(u32, u32); 2],
        width: f32,
        display: &mut DisplayList,
    ) {
        self.flush_column();
        self.other.clear();
        let mut above: Option<bool> = None;
        for k in 0..self.raw.len() {
            let point = self.raw[k];
            if !point[1].is_finite() {
                self.baseline_part(plot, middle, above, [up, down], width, display);
                above = None;
                continue;
            }
            let side = point[1] <= middle;
            if let (Some(was), Some(&previous)) = (above, self.other.last()) {
                if was != side {
                    // Where the segment crosses `middle`: it ends one part and starts the
                    // next.
                    let t = (middle - previous[1]) / (point[1] - previous[1]);
                    let cross = [previous[0] + t * (point[0] - previous[0]), middle];
                    self.other.push(cross);
                    self.baseline_part(plot, middle, above, [up, down], width, display);
                    self.other.push(cross);
                }
            }
            above = Some(side);
            self.other.push(point);
        }
        self.baseline_part(plot, middle, above, [up, down], width, display);
    }

    /// Writes the part of a baseline line held in `other`, and empties it.
    fn baseline_part(
        &mut self,
        plot: &Plot,
        middle: f64,
        above: Option<bool>,
        [up, down]: [(u32, u32); 2],
        width: f32,
        display: &mut DisplayList,
    ) {
        if let Some(above) = above {
            let (fill, line) = if above { up } else { down };
            if let (Some(first), Some(last)) =
                (self.other.first().copied(), self.other.last().copied())
            {
                self.shape.clear();
                self.shape.extend_from_slice(&self.other);
                self.shape.push([last[0], middle]);
                self.shape.push([first[0], middle]);
                self.fill(plot, fill, display);
            }
            let stroke = Stroke {
                rgba: line,
                width,
                dash: Dash::Solid,
            };
            stroke_points(&self.other, &mut self.out, plot, stroke, display);
        }
        self.other.clear();
    }

    /// Writes the area between the line in `raw` and the one in `other`, in `rgba` when
    /// it is given, and empties both.
    pub(crate) fn close_band(&mut self, plot: &Plot, rgba: Option<u32>, display: &mut DisplayList) {
        if let Some(rgba) = rgba {
            self.shape.clear();
            self.shape.extend_from_slice(&self.raw);
            self.shape.extend(self.other.iter().rev());
            self.fill(plot, rgba, display);
        }
        self.raw.clear();
        self.other.clear();
    }
}

/// Writes a line through `points`, cut to the pane, as one Polyline for each stretch that
/// has no break (a NaN `y`) and stays inside the pane.
fn stroke_points(
    points: &[[f64; 2]],
    out: &mut Vec<[f32; 2]>,
    plot: &Plot,
    stroke: Stroke,
    display: &mut DisplayList,
) {
    let (width, height) = (plot.width(), plot.height());
    out.clear();
    let mut last: Option<[f64; 2]> = None;
    for &point in points {
        let Some(previous) = last else {
            last = point[1].is_finite().then_some(point);
            continue;
        };
        if !point[1].is_finite() {
            emit_line(out, stroke, display);
            last = None;
            continue;
        }
        last = Some(point);
        let Some((a, b)) = clip_segment(previous, point, width, height) else {
            emit_line(out, stroke, display);
            continue;
        };
        let a = plot.point(a);
        if out.last() != Some(&a) {
            emit_line(out, stroke, display);
            out.push(a);
        }
        out.push(plot.point(b));
    }
    emit_line(out, stroke, display);
}

/// Writes the polygon `points`, cut to the pane.
fn fill_points(
    points: &[[f64; 2]],
    [clipped, spare]: [&mut Vec<[f64; 2]>; 2],
    out: &mut Vec<[f32; 2]>,
    plot: &Plot,
    rgba: u32,
    display: &mut DisplayList,
) {
    if points.len() < 3 {
        return;
    }
    clip_polygon(points, plot.width(), plot.height(), clipped, spare);
    if clipped.len() < 3 {
        return;
    }
    out.clear();
    out.extend(clipped.iter().map(|&point| plot.point(point)));
    display.polygon(rgba, out);
}

fn emit_line(out: &mut Vec<[f32; 2]>, stroke: Stroke, display: &mut DisplayList) {
    if out.len() >= 2 {
        display.polyline(stroke.rgba, stroke.width, stroke.dash, out);
    }
    out.clear();
}

/// What places a value: the time scale for x, a price scale and a mode for y.
#[derive(Clone, Copy)]
pub(crate) struct Place<'a> {
    pub(crate) time: &'a TimeScale,
    pub(crate) price: &'a PriceScale,
    pub(crate) map: ValueMap,
}

impl Place<'_> {
    /// x of bar position `p`, in CSS pixels of the plot.
    #[inline]
    pub(crate) fn x(&self, position: i64) -> f64 {
        self.time.index_to_x(position as f64)
    }

    /// y of a value, in CSS pixels of the pane; NaN when the mode cannot show it.
    #[inline(always)]
    pub(crate) fn y(&self, value: f64) -> f64 {
        let scaled = self.map.to_scale(value);
        if scaled.is_finite() {
            self.price.price_to_y(scaled).clamped(-FAR, FAR)
        } else {
            f64::NAN
        }
    }
}

/// Adds the points of a line through `value(p)` for the bar positions `first..=last` to
/// `trace`. With `step`, each value holds across its bar's slot.
pub(crate) fn trace_line(
    trace: &mut Trace,
    place: &Place<'_>,
    first: i64,
    last: i64,
    step: bool,
    ratio: f64,
    value: impl Fn(i64) -> f64,
) {
    let spacing = place.time.bar_spacing();
    let dense = spacing * ratio < 1.0;
    let half = spacing / 2.0;
    for position in first..=last {
        let x = place.x(position);
        let y = place.y(value(position));
        if step && !dense && y.is_finite() {
            trace.point(x - half, y, false, ratio);
            trace.point(x + half, y, false, ratio);
        } else {
            trace.point(x, y, dense, ratio);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_segment_inside_is_kept_and_one_outside_is_dropped() {
        let inside = clip_segment([1.0, 1.0], [5.0, 5.0], 10.0, 10.0);
        assert_eq!(inside, Some(([1.0, 1.0], [5.0, 5.0])));
        assert_eq!(clip_segment([-5.0, 1.0], [-1.0, 9.0], 10.0, 10.0), None);
        assert_eq!(clip_segment([1.0, 11.0], [9.0, 12.0], 10.0, 10.0), None);
    }

    #[test]
    fn a_segment_across_an_edge_is_cut_there_and_keeps_its_slope() {
        let (a, b) = clip_segment([-10.0, 0.0], [10.0, 20.0], 10.0, 10.0).expect("crosses");
        assert_eq!(a, [0.0, 10.0]);
        assert_eq!(b, [0.0, 10.0]);
        let (a, b) = clip_segment([-5.0, 5.0], [15.0, 5.0], 10.0, 10.0).expect("crosses");
        assert_eq!((a, b), ([0.0, 5.0], [10.0, 5.0]));
    }

    #[test]
    fn a_polygon_is_cut_to_the_rectangle() {
        let mut out = Vec::new();
        let mut spare = Vec::new();
        let square = [[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
        clip_polygon(&square, 10.0, 10.0, &mut out, &mut spare);
        let mut area = 0.0;
        for k in 0..out.len() {
            let (a, b) = (out[k], out[(k + 1) % out.len()]);
            area += a[0] * b[1] - b[0] * a[1];
        }
        assert_eq!((area / 2.0f64).abs(), 25.0, "{out:?}");
        assert!(out
            .iter()
            .all(|p| (0.0..=10.0).contains(&p[0]) && (0.0..=10.0).contains(&p[1])));
        let outside = [[20.0, 20.0], [30.0, 20.0], [30.0, 30.0]];
        clip_polygon(&outside, 10.0, 10.0, &mut out, &mut spare);
        assert!(out.is_empty());
    }

    #[test]
    fn a_dense_line_keeps_the_low_and_the_high_of_each_column_in_order() {
        let mut trace = Trace::default();
        trace.begin();
        // One device column (ratio 1): x from 3.0 to 3.9.
        for (k, y) in [5.0, 9.0, 1.0, 4.0].into_iter().enumerate() {
            trace.point(3.0 + k as f64 / 10.0, y, true, 1.0);
        }
        trace.point(4.0, 2.0, true, 1.0);
        trace.flush_column();
        let ys: Vec<f64> = trace.raw.iter().map(|p| p[1]).collect();
        assert_eq!(ys, [9.0, 1.0, 2.0]);
    }
}
