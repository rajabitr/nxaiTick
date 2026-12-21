//! Geometry pieces: what every tool builds, and the only things that are painted and
//! hit-tested. A tool turns its anchors into pieces; painting and hit-testing are written
//! once here, for every tool.
//!
//! Coordinates are CSS pixels of the drawing area, as `f32`, the same as the display list.

mod sine;
mod spiral;

use core::ops::Range;

use nxt_protocol::{Align, Baseline, Clamp, Dash, PathVerb};

#[allow(unused_imports)]
pub use sine::*;
#[allow(unused_imports)]
pub use spiral::*;

/// A point in CSS pixels.
pub type P = [f32; 2];

/// Magic number for a quarter circle drawn as one cubic Bézier: 4/3 (√2 − 1).
pub const KAPPA: f32 = 0.552_284_8;

/// Segments a curve is cut into for hit-testing. Fixed, so no transcendental function is
/// needed and every target finds the same answer.
pub const CURVE_STEPS: u32 = 16;

/// A rectangle by its edges.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Rect {
    /// The rectangle with corners `a` and `b`, in any order.
    pub fn spanning(a: P, b: P) -> Self {
        Self {
            x0: a[0].min(b[0]),
            y0: a[1].min(b[1]),
            x1: a[0].max(b[0]),
            y1: a[1].max(b[1]),
        }
    }

    /// An empty rectangle that any [`Rect::add`] replaces.
    /// The rectangle that holds every point.
    pub const EVERYWHERE: Self = Self {
        x0: f32::NEG_INFINITY,
        y0: f32::NEG_INFINITY,
        x1: f32::INFINITY,
        y1: f32::INFINITY,
    };

    pub const EMPTY: Self = Self {
        x0: f32::INFINITY,
        y0: f32::INFINITY,
        x1: f32::NEG_INFINITY,
        y1: f32::NEG_INFINITY,
    };

    pub fn add(&mut self, p: P) {
        self.x0 = self.x0.min(p[0]);
        self.y0 = self.y0.min(p[1]);
        self.x1 = self.x1.max(p[0]);
        self.y1 = self.y1.max(p[1]);
    }

    pub fn union(&mut self, other: Rect) {
        self.x0 = self.x0.min(other.x0);
        self.y0 = self.y0.min(other.y0);
        self.x1 = self.x1.max(other.x1);
        self.y1 = self.y1.max(other.y1);
    }

    /// Whether `p` is inside, or within `margin` of an edge.
    /// Whether the two rectangles share a point.
    pub fn meets(&self, other: &Rect) -> bool {
        self.x0 <= other.x1 && other.x0 <= self.x1 && self.y0 <= other.y1 && other.y0 <= self.y1
    }

    pub fn near(&self, p: P, margin: f32) -> bool {
        p[0] >= self.x0 - margin
            && p[0] <= self.x1 + margin
            && p[1] >= self.y0 - margin
            && p[1] <= self.y1 + margin
    }

    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f32 {
        self.y1 - self.y0
    }

    pub fn center(&self) -> P {
        [(self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0]
    }
}

/// How a line is drawn. A stroke with an alpha of 0 is not drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub rgba: u32,
    pub width: f32,
    pub dash: Dash,
}

impl Stroke {
    pub const NONE: Self = Self {
        rgba: 0,
        width: 1.0,
        dash: Dash::Solid,
    };

    pub fn solid(rgba: u32, width: f32) -> Self {
        Self {
            rgba,
            width,
            dash: Dash::Solid,
        }
    }

    pub fn dashed(self, dash: Dash) -> Self {
        Self { dash, ..self }
    }

    pub fn visible(&self) -> bool {
        self.rgba & 0xFF != 0
    }
}

/// Whether a color shows anything.
pub fn shows(rgba: u32) -> bool {
    rgba & 0xFF != 0
}

/// One piece of a drawing.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// A path of lines and curves, filled and stroked. `verbs` and `points` index the
    /// buffers of the [`Geometry`].
    Path {
        verbs: Range<u32>,
        points: Range<u32>,
        fill: u32,
        stroke: Stroke,
    },
    /// One line of text, anchored at `at`, with the box it covers.
    Text {
        at: P,
        text: Range<u32>,
        rgba: u32,
        size: f32,
        align: Align,
        baseline: Baseline,
        bounds: Rect,
    },
}

/// Pieces of many drawings, in buffers that keep their capacity from frame to frame.
#[derive(Debug, Default, Clone)]
pub struct Geometry {
    pub pieces: Vec<Piece>,
    pub verbs: Vec<PathVerb>,
    pub points: Vec<P>,
    pub text: String,
    /// Where the path being built starts.
    open: Option<(u32, u32)>,
}

impl Geometry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.pieces.clear();
        self.verbs.clear();
        self.points.clear();
        self.text.clear();
        self.open = None;
    }

    /// Starts a path. Every path starts with [`Geometry::move_to`].
    pub fn begin(&mut self) {
        self.open = Some((self.verbs.len() as u32, self.points.len() as u32));
    }

    pub fn move_to(&mut self, p: P) {
        self.verbs.push(PathVerb::Move);
        self.points.push(p);
    }

    pub fn line_to(&mut self, p: P) {
        self.verbs.push(PathVerb::Line);
        self.points.push(p);
    }

    pub fn quad_to(&mut self, c: P, p: P) {
        self.verbs.push(PathVerb::Quad);
        self.points.push(c);
        self.points.push(p);
    }

    pub fn cubic_to(&mut self, c1: P, c2: P, p: P) {
        self.verbs.push(PathVerb::Cubic);
        self.points.push(c1);
        self.points.push(c2);
        self.points.push(p);
    }

    pub fn close(&mut self) {
        self.verbs.push(PathVerb::Close);
    }

    /// Ends the path begun last. A path with nothing in it is dropped.
    pub fn end(&mut self, fill: u32, stroke: Stroke) {
        let Some((verbs, points)) = self.open.take() else {
            return;
        };
        let verb_end = self.verbs.len() as u32;
        // A path with a point that is not a number is not drawn: the core never sends one.
        let finite = self.points[points as usize..]
            .iter()
            .all(|p| p[0].is_finite() && p[1].is_finite());
        if verb_end == verbs || !finite || (!shows(fill) && !stroke.visible()) {
            self.verbs.truncate(verbs as usize);
            self.points.truncate(points as usize);
            return;
        }
        self.pieces.push(Piece::Path {
            verbs: verbs..verb_end,
            points: points..self.points.len() as u32,
            fill,
            stroke,
        });
    }

    /// A straight line from `a` to `b`.
    pub fn segment(&mut self, a: P, b: P, stroke: Stroke) {
        self.begin();
        self.move_to(a);
        self.line_to(b);
        self.end(0, stroke);
    }

    /// A line through `points`, closed when `closed`.
    pub fn polyline(&mut self, points: &[P], closed: bool, fill: u32, stroke: Stroke) {
        let Some((first, rest)) = points.split_first() else {
            return;
        };
        self.begin();
        self.move_to(*first);
        for p in rest {
            self.line_to(*p);
        }
        if closed {
            self.close();
        }
        self.end(fill, stroke);
    }

    /// A rectangle.
    pub fn rect(&mut self, r: Rect, fill: u32, stroke: Stroke) {
        self.polyline(
            &[[r.x0, r.y0], [r.x1, r.y0], [r.x1, r.y1], [r.x0, r.y1]],
            true,
            fill,
            stroke,
        );
    }

    /// A rectangle with corners rounded by `radius`.
    pub fn rounded(&mut self, r: Rect, radius: f32, fill: u32, stroke: Stroke) {
        let radius = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
        let k = radius * (1.0 - KAPPA);
        self.begin();
        self.move_to([r.x0 + radius, r.y0]);
        self.line_to([r.x1 - radius, r.y0]);
        self.cubic_to([r.x1 - k, r.y0], [r.x1, r.y0 + k], [r.x1, r.y0 + radius]);
        self.line_to([r.x1, r.y1 - radius]);
        self.cubic_to([r.x1, r.y1 - k], [r.x1 - k, r.y1], [r.x1 - radius, r.y1]);
        self.line_to([r.x0 + radius, r.y1]);
        self.cubic_to([r.x0 + k, r.y1], [r.x0, r.y1 - k], [r.x0, r.y1 - radius]);
        self.line_to([r.x0, r.y0 + radius]);
        self.cubic_to([r.x0, r.y0 + k], [r.x0 + k, r.y0], [r.x0 + radius, r.y0]);
        self.close();
        self.end(fill, stroke);
    }

    /// An ellipse with center `c` and half-axes `u` and `v` (vectors), as four cubic
    /// curves. A circle has `u` and `v` of the same length at right angles.
    pub fn ellipse(&mut self, c: P, u: P, v: P, fill: u32, stroke: Stroke) {
        let at = |a: f32, b: f32| [c[0] + a * u[0] + b * v[0], c[1] + a * u[1] + b * v[1]];
        self.begin();
        self.move_to(at(1.0, 0.0));
        self.cubic_to(at(1.0, KAPPA), at(KAPPA, 1.0), at(0.0, 1.0));
        self.cubic_to(at(-KAPPA, 1.0), at(-1.0, KAPPA), at(-1.0, 0.0));
        self.cubic_to(at(-1.0, -KAPPA), at(-KAPPA, -1.0), at(0.0, -1.0));
        self.cubic_to(at(KAPPA, -1.0), at(1.0, -KAPPA), at(1.0, 0.0));
        self.close();
        self.end(fill, stroke);
    }

    /// A filled arrow head with its tip at `tip`, pointing away from `from`.
    pub fn arrow_head(&mut self, from: P, tip: P, size: f32, rgba: u32) {
        let d = sub(tip, from);
        let len = length(d);
        if len < 1e-3 {
            return;
        }
        let u = scale(d, 1.0 / len);
        let n = [-u[1], u[0]];
        let base = sub(tip, scale(u, size));
        let half = size * 0.5;
        self.polyline(
            &[tip, add(base, scale(n, half)), add(base, scale(n, -half))],
            true,
            rgba,
            Stroke::NONE,
        );
    }

    /// One line of text. `width` is its measured width in CSS pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        at: P,
        text: &str,
        width: f32,
        rgba: u32,
        size: f32,
        align: Align,
        baseline: Baseline,
    ) {
        if text.is_empty() || !shows(rgba) || !(at[0].is_finite() && at[1].is_finite()) {
            return;
        }
        let width = if width.is_finite() { width } else { 0.0 };
        let start = self.text.len() as u32;
        self.text.push_str(text);
        let x0 = match align {
            Align::Left => at[0],
            Align::Center => at[0] - width / 2.0,
            Align::Right => at[0] - width,
        };
        let y0 = match baseline {
            Baseline::Top => at[1],
            Baseline::Middle => at[1] - size / 2.0,
            Baseline::Bottom | Baseline::Alphabetic => at[1] - size,
        };
        self.pieces.push(Piece::Text {
            at,
            text: start..self.text.len() as u32,
            rgba,
            size,
            align,
            baseline,
            bounds: Rect {
                x0,
                y0,
                x1: x0 + width,
                y1: y0 + size,
            },
        });
    }

    /// The text of a text piece.
    pub fn text_of(&self, range: &Range<u32>) -> &str {
        self.text
            .get(range.start as usize..range.end as usize)
            .unwrap_or("")
    }

    /// The box around the pieces `range`.
    pub fn bounds(&self, range: Range<usize>) -> Rect {
        let mut out = Rect::EMPTY;
        for piece in self.pieces.get(range).unwrap_or(&[]) {
            out.union(self.piece_bounds(piece));
        }
        out
    }

    /// The box around one piece: its points and half its stroke, or its text box. A
    /// curve lies inside the box of its control points.
    pub fn piece_bounds(&self, piece: &Piece) -> Rect {
        match piece {
            Piece::Path { points, stroke, .. } => {
                let mut out = Rect::EMPTY;
                let pad = stroke.width / 2.0;
                for p in &self.points[points.start as usize..points.end as usize] {
                    out.add([p[0] - pad, p[1] - pad]);
                    out.add([p[0] + pad, p[1] + pad]);
                }
                out
            }
            Piece::Text { bounds, .. } => *bounds,
        }
    }

    /// Whether `p` is within `tolerance` of a piece in `range`: on a stroke, inside a
    /// visible fill, or inside a text box.
    pub fn hit(&self, range: Range<usize>, p: P, tolerance: f32) -> bool {
        self.pieces
            .get(range)
            .unwrap_or(&[])
            .iter()
            .any(|piece| self.hit_piece(piece, p, tolerance))
    }

    pub fn hit_piece(&self, piece: &Piece, p: P, tolerance: f32) -> bool {
        match piece {
            Piece::Text { bounds, .. } => bounds.near(p, tolerance.min(2.0)),
            Piece::Path {
                verbs,
                points,
                fill,
                stroke,
            } => {
                let verbs = &self.verbs[verbs.start as usize..verbs.end as usize];
                let points = &self.points[points.start as usize..points.end as usize];
                let reach = tolerance + stroke.width / 2.0;
                let mut near = false;
                let mut winding = 0i32;
                let filled = shows(*fill);
                flatten_parts(verbs, points, |a, b, closing| {
                    if !closing && distance_to_segment(p, a, b) <= reach {
                        near = true;
                    }
                    if filled {
                        winding += crossing(p, a, b);
                    }
                });
                near || (filled && winding != 0)
            }
        }
    }
}

/// Calls `edge` for every straight piece of the path, curves cut into [`CURVE_STEPS`]
/// pieces. The last argument is true for an edge that is not drawn but closes an open
/// sub-path for the fill: a fill always closes.
pub fn flatten_parts(verbs: &[PathVerb], points: &[P], mut edge: impl FnMut(P, P, bool)) {
    let mut at = 0usize;
    let mut start: P = [0.0, 0.0];
    let mut pen: P = [0.0, 0.0];
    let mut open = false;
    let take = |at: &mut usize| {
        let p = points.get(*at).copied().unwrap_or([0.0, 0.0]);
        *at += 1;
        p
    };
    for verb in verbs {
        match verb {
            PathVerb::Move => {
                if open && pen != start {
                    edge(pen, start, true);
                }
                pen = take(&mut at);
                start = pen;
                open = true;
            }
            PathVerb::Line => {
                let p = take(&mut at);
                edge(pen, p, false);
                pen = p;
            }
            PathVerb::Quad => {
                let c = take(&mut at);
                let p = take(&mut at);
                let mut prev = pen;
                for i in 1..=CURVE_STEPS {
                    let t = i as f32 / CURVE_STEPS as f32;
                    let q = quad_at(pen, c, p, t);
                    edge(prev, q, false);
                    prev = q;
                }
                pen = p;
            }
            PathVerb::Cubic => {
                let c1 = take(&mut at);
                let c2 = take(&mut at);
                let p = take(&mut at);
                let mut prev = pen;
                for i in 1..=CURVE_STEPS {
                    let t = i as f32 / CURVE_STEPS as f32;
                    let q = cubic_at(pen, c1, c2, p, t);
                    edge(prev, q, false);
                    prev = q;
                }
                pen = p;
            }
            PathVerb::Close => {
                if pen != start {
                    edge(pen, start, false);
                }
                pen = start;
                open = false;
            }
        }
    }
    if open && pen != start {
        edge(pen, start, true);
    }
}

pub fn quad_at(a: P, c: P, b: P, t: f32) -> P {
    let u = 1.0 - t;
    [
        u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0],
        u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1],
    ]
}

pub fn cubic_at(a: P, c1: P, c2: P, b: P, t: f32) -> P {
    let u = 1.0 - t;
    let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    [
        w0 * a[0] + w1 * c1[0] + w2 * c2[0] + w3 * b[0],
        w0 * a[1] + w1 * c1[1] + w2 * c2[1] + w3 * b[1],
    ]
}

/// +1 or -1 when the edge `a`→`b` crosses the horizontal ray from `p` to the right going
/// up or down, else 0. The sum over a closed outline is the winding number.
fn crossing(p: P, a: P, b: P) -> i32 {
    let side = (b[0] - a[0]) * (p[1] - a[1]) - (p[0] - a[0]) * (b[1] - a[1]);
    if a[1] <= p[1] {
        if b[1] > p[1] && side > 0.0 {
            return 1;
        }
    } else if b[1] <= p[1] && side < 0.0 {
        return -1;
    }
    0
}

pub fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn scale(a: P, k: f32) -> P {
    [a[0] * k, a[1] * k]
}

pub fn mid(a: P, b: P) -> P {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

pub fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

pub fn length(a: P) -> f32 {
    libm::sqrtf(dot(a, a))
}

pub fn distance(a: P, b: P) -> f32 {
    length(sub(a, b))
}

/// Distance from `p` to the segment `a`–`b`.
pub fn distance_to_segment(p: P, a: P, b: P) -> f32 {
    let d = sub(b, a);
    let len2 = dot(d, d);
    let t = if len2 > 0.0 {
        (dot(sub(p, a), d) / len2).clamped(0.0, 1.0)
    } else {
        0.0
    };
    distance(p, add(a, scale(d, t)))
}

/// The part of the line through `a` and `b` that goes from `a` to `b`, continued past `a`
/// when `back` and past `b` when `forward`, as far as the rectangle `r` (with some room).
/// A line that misses the rectangle is not continued.
pub fn extend(a: P, b: P, back: bool, forward: bool, r: Rect) -> (P, P) {
    let d = sub(b, a);
    if dot(d, d) < 1e-6 || (!back && !forward) {
        return (a, b);
    }
    // Clip the infinite line to the rectangle grown by a margin (Liang–Barsky).
    let margin = 4.0;
    let (mut t0, mut t1) = (f32::NEG_INFINITY, f32::INFINITY);
    let bounds = [
        (-d[0], a[0] - (r.x0 - margin)),
        (d[0], (r.x1 + margin) - a[0]),
        (-d[1], a[1] - (r.y0 - margin)),
        (d[1], (r.y1 + margin) - a[1]),
    ];
    for (q, s) in bounds {
        if q == 0.0 {
            if s < 0.0 {
                return (a, b);
            }
            continue;
        }
        let t = s / q;
        if q < 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
    }
    if t0 > t1 {
        return (a, b);
    }
    let start = if back { t0.min(0.0) } else { 0.0 };
    let end = if forward { t1.max(1.0) } else { 1.0 };
    let (p, q) = (add(a, scale(d, start)), add(a, scale(d, end)));
    // A line so nearly level or upright that the far ends overflow is left as it is.
    if p.iter().chain(&q).all(|v| v.is_finite()) {
        (p, q)
    } else {
        (a, b)
    }
}

/// The point of a quadratic curve's control so that the curve from `a` to `b` passes
/// through `through` halfway.
pub fn quad_control_through(a: P, b: P, through: P) -> P {
    [
        2.0 * through[0] - (a[0] + b[0]) / 2.0,
        2.0 * through[1] - (a[1] + b[1]) / 2.0,
    ]
}

/// The two controls of a cubic curve from `a` to `b` that passes through `c` at a third
/// and `d` at two thirds of the way.
pub fn cubic_controls_through(a: P, b: P, c: P, d: P) -> (P, P) {
    let k = |i: usize| {
        let cc = 27.0 * c[i] - 8.0 * a[i] - b[i];
        let dd = 27.0 * d[i] - a[i] - 8.0 * b[i];
        ((2.0 * cc - dd) / 18.0, (2.0 * dd - cc) / 18.0)
    };
    let (x1, x2) = k(0);
    let (y1, y2) = k(1);
    ([x1, y1], [x2, y2])
}

/// Adds the arc of the circle through `a`, `through` and `b`, from `a` to `b`, as cubic
/// curves of at most a quarter turn each, to the open path. Three points on one line give
/// a straight line.
pub fn arc_through(g: &mut Geometry, a: P, through: P, b: P) {
    let (ax, ay) = (f64::from(a[0]), f64::from(a[1]));
    let (bx, by) = (f64::from(b[0]), f64::from(b[1]));
    let (cx, cy) = (f64::from(through[0]), f64::from(through[1]));
    let det = 2.0 * (ax * (cy - by) + cx * (by - ay) + bx * (ay - cy));
    if det.abs() < 1e-6 {
        g.line_to(b);
        return;
    }
    let (a2, b2, c2) = (ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy);
    let ox = (a2 * (cy - by) + c2 * (by - ay) + b2 * (ay - cy)) / det;
    let oy = (a2 * (bx - cx) + c2 * (ax - bx) + b2 * (cx - ax)) / det;
    let radius = libm::sqrt((ax - ox) * (ax - ox) + (ay - oy) * (ay - oy));
    let angle = |x: f64, y: f64| libm::atan2(y - oy, x - ox);
    let tau = 2.0 * core::f64::consts::PI;
    let (start, mid_angle, end) = (angle(ax, ay), angle(cx, cy), angle(bx, by));
    // Turning from start in the positive direction, does `through` come before `end`?
    let positive = |x: f64| (x - start).rem_euclid(tau);
    let sweep = if positive(mid_angle) <= positive(end) {
        positive(end)
    } else {
        positive(end) - tau
    };
    let parts = libm::ceil(sweep.abs() / (tau / 4.0)).max(1.0);
    let step = sweep / parts;
    let k = 4.0 / 3.0 * libm::tan(step / 4.0);
    let point = |t: f64| (ox + radius * libm::cos(t), oy + radius * libm::sin(t));
    let mut t = start;
    for _ in 0..parts as u32 {
        let (x0, y0) = point(t);
        let (x1, y1) = point(t + step);
        let c1 = [
            (x0 - k * radius * libm::sin(t)) as f32,
            (y0 + k * radius * libm::cos(t)) as f32,
        ];
        let c2 = [
            (x1 + k * radius * libm::sin(t + step)) as f32,
            (y1 - k * radius * libm::cos(t + step)) as f32,
        ];
        g.cubic_to(c1, c2, [x1 as f32, y1 as f32]);
        t += step;
    }
}
