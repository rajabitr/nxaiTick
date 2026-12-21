//! Shapes: rectangles, circles and ellipses, triangles, polylines, curves, arcs and
//! freehand strokes.

use nxt_protocol::{Align, Anchor, Baseline, PropKey};

use super::{id, Build, Count, Shape, Tool, LINE};
use crate::geom::{self, add, dot, length, mid, scale, sub, Stroke, P};
use crate::model::{Chart, Drawing};
use crate::style::{Style, ALIGN_CENTER, ALIGN_LEFT};

const FILLED: [PropKey; 4] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
];

/// A rectangle: the fill, the reach to the edges of the plot and a text at the top.
const BOX: [PropKey; 10] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::ExtendLeft,
    PropKey::ExtendRight,
    PropKey::Text,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::TextAlign,
];

const MARKER: [PropKey; 2] = [PropKey::LineColor, PropKey::LineWidth];

fn none(_: &mut Style) {}

fn hollow(style: &mut Style) {
    style.fill_color = 0;
}

/// A rectangle's text is the color of its line, 12 pixels, centered.
fn box_defaults(style: &mut Style) {
    style.text_color = style.line_color;
    style.font_size = 12.0;
    style.text_align = ALIGN_CENTER;
}

fn highlighter_defaults(style: &mut Style) {
    style.line_color = 0xFFEB_3B59;
    style.line_width = 12.0;
}

const fn tool(
    id: u32,
    name: &'static str,
    count: Count,
    props: &'static [PropKey],
    defaults: fn(&mut Style),
    build: fn(&mut Build<'_>),
) -> Tool {
    Tool {
        id,
        name,
        count,
        screen: false,
        props,
        defaults,
        build,
        handles: None,
        drag: None,
    }
}

pub(super) static TOOLS: &[Tool] = &[
    Tool {
        handles: Some(rectangle_handles),
        drag: Some(rectangle_drag),
        ..tool(
            id::RECTANGLE,
            "rectangle",
            Count::Exactly(2),
            &BOX,
            box_defaults,
            rectangle,
        )
    },
    Tool {
        handles: Some(rotated_handles),
        ..tool(
            id::ROTATED_RECTANGLE,
            "rotated_rectangle",
            Count::Exactly(3),
            &FILLED,
            none,
            rotated_rectangle,
        )
    },
    tool(
        id::CIRCLE,
        "circle",
        Count::Exactly(2),
        &FILLED,
        none,
        circle,
    ),
    tool(
        id::ELLIPSE,
        "ellipse",
        Count::Exactly(3),
        &FILLED,
        none,
        ellipse,
    ),
    tool(
        id::TRIANGLE,
        "triangle",
        Count::Exactly(3),
        &FILLED,
        none,
        triangle,
    ),
    tool(
        id::POLYLINE,
        "polyline",
        Count::AtLeast(2),
        &FILLED,
        hollow,
        polyline,
    ),
    tool(id::PATH, "path", Count::AtLeast(2), &LINE, none, path),
    tool(id::CURVE, "curve", Count::Exactly(3), &LINE, none, curve),
    tool(
        id::DOUBLE_CURVE,
        "double_curve",
        Count::Exactly(4),
        &LINE,
        none,
        double_curve,
    ),
    tool(id::ARC, "arc", Count::Exactly(3), &FILLED, hollow, arc),
    tool(id::BRUSH, "brush", Count::Stroke, &FILLED, hollow, brush),
    tool(
        id::HIGHLIGHTER,
        "highlighter",
        Count::Stroke,
        &MARKER,
        highlighter_defaults,
        brush,
    ),
];

fn rectangle(b: &mut Build<'_>) {
    let mut r = geom::Rect::spanning(b.at(0), b.at(1));
    let plot = b.plot();
    if b.style().extend_left {
        r.x0 = plot.x0;
    }
    if b.style().extend_right {
        r.x1 = plot.x1;
    }
    b.g.rect(r, b.style().fill_color, b.stroke());
    // The text is inside the box at the top, at its left, center or right.
    let (x, h) = match b.style().text_align {
        ALIGN_LEFT => (r.x0 + 4.0, Align::Left),
        ALIGN_CENTER => ((r.x0 + r.x1) / 2.0, Align::Center),
        _ => (r.x1 - 4.0, Align::Right),
    };
    b.own_text([x, r.y0 + 4.0], h, Baseline::Top, 2.0, 0.0);
}

/// Corners first (the anchors, then the other two), then the middles of the edges.
fn rectangle_handles(s: &Shape<'_>, out: &mut Vec<P>) {
    let ([x0, y0], [x1, y1]) = (s.at(0), s.at(1));
    let (xm, ym) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    out.extend_from_slice(&[
        [x0, y0],
        [x1, y1],
        [x1, y0],
        [x0, y1],
        [xm, y0],
        [xm, y1],
        [x0, ym],
        [x1, ym],
    ]);
}

/// Each handle moves the time, the price or both of the anchors its edges belong to.
fn rectangle_drag(_: &dyn Chart, _: &Drawing, d: &mut Drawing, handle: usize, to: Anchor, _: P) {
    let [a, b] = match d.anchors.as_mut_slice() {
        [a, b] => [a, b],
        _ => return,
    };
    match handle {
        0 => *a = to,
        1 => *b = to,
        2 => {
            b.time_ms = to.time_ms;
            a.price = to.price;
        }
        3 => {
            a.time_ms = to.time_ms;
            b.price = to.price;
        }
        4 => a.price = to.price,
        5 => b.price = to.price,
        6 => a.time_ms = to.time_ms,
        _ => b.time_ms = to.time_ms,
    }
}

/// The unit vector at a right angle to `a`→`b`, and the signed distance of `c` from that
/// line along it.
fn across(a: P, b: P, c: P) -> (P, f32) {
    let d = sub(b, a);
    let len = length(d);
    if len < 1e-3 {
        return ([0.0, 1.0], c[1] - a[1]);
    }
    let n = [-d[1] / len, d[0] / len];
    (n, dot(sub(c, a), n))
}

fn rotated_corners(s: &Shape<'_>) -> [P; 4] {
    let (a, b) = (s.at(0), s.at(1));
    let (n, w) = across(a, b, s.at(2));
    let offset = scale(n, w);
    [a, b, add(b, offset), add(a, offset)]
}

fn rotated_rectangle(b: &mut Build<'_>) {
    let corners = rotated_corners(&b.shape);
    b.g.polyline(&corners, true, b.style().fill_color, b.stroke());
}

/// The two anchors, and the width handle where the third anchor is.
fn rotated_handles(s: &Shape<'_>, out: &mut Vec<P>) {
    out.extend_from_slice(&[s.at(0), s.at(1), s.at(2)]);
}

fn circle(b: &mut Build<'_>) {
    let (c, edge) = (b.at(0), b.at(1));
    let r = length(sub(edge, c));
    b.g.ellipse(c, [r, 0.0], [0.0, r], b.style().fill_color, b.stroke());
}

fn ellipse(b: &mut Build<'_>) {
    let (a, c) = (b.at(0), b.at(1));
    let (n, w) = across(a, c, b.at(2));
    let center = mid(a, c);
    let u = scale(sub(c, a), 0.5);
    b.g.ellipse(center, u, scale(n, w), b.style().fill_color, b.stroke());
}

fn triangle(b: &mut Build<'_>) {
    let corners = [b.at(0), b.at(1), b.at(2)];
    b.g.polyline(&corners, true, b.style().fill_color, b.stroke());
}

fn polyline(b: &mut Build<'_>) {
    let fill = b.style().fill_color;
    let stroke = b.stroke();
    b.g.polyline(b.shape.px, false, fill, stroke);
}

fn path(b: &mut Build<'_>) {
    let stroke = b.stroke();
    let n = b.shape.px.len();
    b.g.polyline(b.shape.px, false, 0, stroke);
    if n >= 2 {
        let size = (stroke.width * 4.0).max(10.0);
        b.g.arrow_head(b.at(n - 2), b.at(n - 1), size, stroke.rgba);
    }
}

fn curve(b: &mut Build<'_>) {
    let (a, end, through) = (b.at(0), b.at(1), b.at(2));
    let c = geom::quad_control_through(a, end, through);
    b.g.begin();
    b.g.move_to(a);
    b.g.quad_to(c, end);
    b.g.end(0, b.stroke());
}

fn double_curve(b: &mut Build<'_>) {
    let (a, end) = (b.at(0), b.at(1));
    let (c1, c2) = geom::cubic_controls_through(a, end, b.at(2), b.at(3));
    b.g.begin();
    b.g.move_to(a);
    b.g.cubic_to(c1, c2, end);
    b.g.end(0, b.stroke());
}

fn arc(b: &mut Build<'_>) {
    let (a, end, through) = (b.at(0), b.at(1), b.at(2));
    b.g.begin();
    b.g.move_to(a);
    geom::arc_through(b.g, a, through, end);
    b.g.end(b.style().fill_color, b.stroke());
}

fn brush(b: &mut Build<'_>) {
    let fill = if b.shape.drawing.tool == id::BRUSH {
        b.style().fill_color
    } else {
        0
    };
    let stroke = b.stroke();
    b.g.polyline(b.shape.px, false, fill, Stroke { ..stroke });
}
