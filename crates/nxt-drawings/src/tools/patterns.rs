//! Chart patterns: the triangle pattern that the pattern detector writes, harmonic
//! patterns, three drives, head and shoulders and the Elliott waves.

use core::fmt::Write as _;

use nxt_protocol::{Align, Baseline, Dash, PropKey};

use super::{id, Build, Count, TextBox, Tool};
use crate::geom::{Stroke, P};
use crate::style::Style;

const PATTERN: [PropKey; 5] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::ShowLabels,
];

fn pattern_defaults(style: &mut Style) {
    style.fill_color = 0x2962_FF1A;
}

const WAVE: [PropKey; 6] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::ShowLabels,
];

const WAVE_FILLED: [PropKey; 7] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::ShowLabels,
];

const BLUE: u32 = 0x2962_FFFF;
const ORANGE: u32 = 0xFF98_00FF;
const PURPLE: u32 = 0x9C27_B0FF;

fn harmonic_defaults(style: &mut Style) {
    style.line_color = BLUE;
    style.text_color = BLUE;
    style.fill_color = 0x2962_FF1A;
    style.font_size = 12.0;
}

fn shoulders_defaults(style: &mut Style) {
    style.line_color = PURPLE;
    style.text_color = PURPLE;
    style.fill_color = 0x9C27_B01F;
    style.font_size = 12.0;
}

fn elliott_defaults(style: &mut Style) {
    style.line_color = ORANGE;
    style.text_color = ORANGE;
    style.font_size = 12.0;
}

const fn tool(
    id: u32,
    name: &'static str,
    count: usize,
    props: &'static [PropKey],
    defaults: fn(&mut Style),
    build: fn(&mut Build<'_>),
) -> Tool {
    Tool {
        id,
        name,
        count: Count::Exactly(count),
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
        id: id::TRIANGLE_PATTERN,
        name: "triangle_pattern",
        count: Count::Exactly(4),
        screen: false,
        props: &PATTERN,
        defaults: pattern_defaults,
        build: triangle_pattern,
        handles: None,
        drag: None,
    },
    tool(
        id::ABCD_PATTERN,
        "abcd_pattern",
        4,
        &WAVE,
        harmonic_defaults,
        abcd_pattern,
    ),
    tool(
        id::XABCD_PATTERN,
        "xabcd_pattern",
        5,
        &WAVE_FILLED,
        harmonic_defaults,
        xabcd_pattern,
    ),
    tool(
        id::CYPHER_PATTERN,
        "cypher_pattern",
        5,
        &WAVE_FILLED,
        harmonic_defaults,
        cypher_pattern,
    ),
    tool(
        id::THREE_DRIVES_PATTERN,
        "3divers_pattern",
        7,
        &WAVE,
        harmonic_defaults,
        three_drives,
    ),
    tool(
        id::HEAD_AND_SHOULDERS,
        "head_and_shoulders",
        7,
        &WAVE_FILLED,
        shoulders_defaults,
        head_and_shoulders,
    ),
    tool(
        id::ELLIOTT_IMPULSE_WAVE,
        "elliott_impulse_wave",
        6,
        &WAVE,
        elliott_defaults,
        elliott_impulse,
    ),
    tool(
        id::ELLIOTT_CORRECTION,
        "elliott_correction",
        4,
        &WAVE,
        elliott_defaults,
        elliott_correction,
    ),
    tool(
        id::ELLIOTT_TRIANGLE_WAVE,
        "elliott_triangle_wave",
        6,
        &WAVE,
        elliott_defaults,
        elliott_triangle,
    ),
    tool(
        id::ELLIOTT_DOUBLE_COMBO,
        "elliott_double_combo",
        4,
        &WAVE,
        elliott_defaults,
        elliott_double,
    ),
    tool(
        id::ELLIOTT_TRIPLE_COMBO,
        "elliott_triple_combo",
        6,
        &WAVE,
        elliott_defaults,
        elliott_triple,
    ),
];

/// A, C on one line and B, D on the other, as the detector writes them: the two edges,
/// the area between them, and the zigzag through the four touches.
fn triangle_pattern(b: &mut Build<'_>) {
    let [a, pb, c, d] = [b.at(0), b.at(1), b.at(2), b.at(3)];
    let stroke = b.stroke();
    let fill = b.style().fill_color;
    b.g.polyline(&[a, c, d, pb], true, fill, Stroke::NONE);
    b.g.segment(a, c, stroke);
    b.g.segment(pb, d, stroke);
    b.g.polyline(
        &[a, pb, c, d],
        false,
        0,
        Stroke {
            width: 1.0,
            dash: Dash::Dashed,
            ..stroke
        },
    );
    if !b.style().show_labels {
        return;
    }
    let tb = TextBox {
        size: 12.0,
        color: stroke.rgba,
        background: 0,
        border: 0,
        pad: 2.0,
        radius: 0.0,
        align: Align::Left,
    };
    // Each label goes on the outer side of its point: above the upper touches.
    for (i, (p, name)) in [(a, "A"), (pb, "B"), (c, "C"), (d, "D")]
        .into_iter()
        .enumerate()
    {
        let other = [pb, a, d, c][i];
        let (v, dy) = if p[1] <= other[1] {
            (Baseline::Bottom, -4.0)
        } else {
            (Baseline::Top, 4.0)
        };
        b.text_box([p[0], p[1] + dy], Align::Center, v, name, tb);
    }
}

/// The text box of point labels and ratios: the drawing's text color and size.
fn label_box(b: &Build<'_>) -> TextBox {
    let style = b.style();
    TextBox {
        size: style.font_size as f32,
        color: style.text_color,
        background: 0,
        border: 0,
        pad: 2.0,
        radius: 0.0,
        align: Align::Left,
    }
}

/// The points of the drawing in pixels.
fn points<const N: usize>(b: &Build<'_>) -> [P; N] {
    core::array::from_fn(|i| b.at(i))
}

/// The prices of the anchors; NaN for a missing one.
fn prices<const N: usize>(b: &Build<'_>) -> [f64; N] {
    let anchors = &b.shape.drawing.anchors;
    core::array::from_fn(|i| anchors.get(i).map_or(f64::NAN, |a| a.price))
}

/// The distance in price between points `i` and `j`.
fn rise(p: &[f64], i: usize, j: usize) -> f64 {
    (p[i] - p[j]).abs()
}

/// A dashed stroke of width 1 in the line color.
fn thin_dashed(b: &Build<'_>) -> Stroke {
    Stroke {
        width: 1.0,
        dash: Dash::Dashed,
        ..b.stroke()
    }
}

/// The zigzag through the points, in order.
fn zigzag(b: &mut Build<'_>, pts: &[P]) {
    let stroke = b.stroke();
    b.g.polyline(pts, false, 0, stroke);
}

/// A label for each point that has a name, on the outer side of the zigzag: above a point
/// that is higher than its neighbours, below one that is lower.
fn name_points(b: &mut Build<'_>, pts: &[P], names: &[&str]) {
    if !b.style().show_labels {
        return;
    }
    let tb = label_box(b);
    for (i, (p, name)) in pts.iter().zip(names).enumerate() {
        let before = i.checked_sub(1).and_then(|j| pts.get(j));
        let after = pts.get(i + 1);
        let around = match (before, after) {
            (Some(x), Some(y)) => (x[1] + y[1]) / 2.0,
            (Some(x), None) | (None, Some(x)) => x[1],
            (None, None) => p[1],
        };
        let (v, dy) = if p[1] <= around {
            (Baseline::Bottom, -4.0)
        } else {
            (Baseline::Top, 4.0)
        };
        b.text_box([p[0], p[1] + dy], Align::Center, v, name, tb);
    }
}

/// The ratio `num / den` of two price distances, in the middle of the line from `from` to
/// `to`.
fn ratio(b: &mut Build<'_>, from: P, to: P, num: f64, den: f64) {
    if !b.style().show_labels
        || den.partial_cmp(&1e-12) != Some(core::cmp::Ordering::Greater)
        || !num.is_finite()
        || !den.is_finite()
    {
        return;
    }
    let tb = label_box(b);
    let mid = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0 - 2.0];
    let value = num / den;
    b.format_box(mid, Align::Center, Baseline::Bottom, tb, |out, _, _| {
        let _ = write!(out, "{value:.2}");
    });
}

/// A zigzag through `N` points with the given names, for the Elliott waves.
fn wave<const N: usize>(b: &mut Build<'_>, names: &[&str; N]) {
    let pts: [P; N] = points(b);
    zigzag(b, &pts);
    name_points(b, &pts, names);
}

fn abcd_pattern(b: &mut Build<'_>) {
    let [a, pb, c, d] = points::<4>(b);
    let p = prices::<4>(b);
    zigzag(b, &[a, pb, c, d]);
    let dashed = thin_dashed(b);
    b.g.segment(a, c, dashed);
    b.g.segment(pb, d, dashed);
    name_points(b, &[a, pb, c, d], &["A", "B", "C", "D"]);
    ratio(b, a, c, rise(&p, 2, 1), rise(&p, 1, 0));
    ratio(b, pb, d, rise(&p, 3, 2), rise(&p, 2, 1));
}

/// The two filled triangles X-A-B and B-C-D, the zigzag and the dashed cross lines of the
/// five-point harmonics.
fn five_points(b: &mut Build<'_>, pts: &[P; 5], lines: &[(usize, usize)]) {
    let fill = b.style().fill_color;
    let [x, a, pb, c, d] = *pts;
    b.g.polyline(&[x, a, pb], true, fill, Stroke::NONE);
    b.g.polyline(&[pb, c, d], true, fill, Stroke::NONE);
    zigzag(b, pts);
    let dashed = thin_dashed(b);
    for (i, j) in lines {
        if let (Some(from), Some(to)) = (pts.get(*i), pts.get(*j)) {
            b.g.segment(*from, *to, dashed);
        }
    }
    name_points(b, pts, &["X", "A", "B", "C", "D"]);
}

fn xabcd_pattern(b: &mut Build<'_>) {
    let pts = points::<5>(b);
    let p = prices::<5>(b);
    five_points(b, &pts, &[(0, 2), (1, 3), (2, 4), (0, 4)]);
    ratio(b, pts[0], pts[2], rise(&p, 2, 1), rise(&p, 1, 0));
    ratio(b, pts[1], pts[3], rise(&p, 3, 2), rise(&p, 2, 1));
    ratio(b, pts[2], pts[4], rise(&p, 4, 3), rise(&p, 3, 2));
    ratio(b, pts[1], pts[4], rise(&p, 4, 1), rise(&p, 1, 0));
}

/// The cypher: C is an extension of X-A and D a retracement of X-C.
fn cypher_pattern(b: &mut Build<'_>) {
    let pts = points::<5>(b);
    let p = prices::<5>(b);
    five_points(b, &pts, &[(0, 2), (1, 3), (0, 4)]);
    ratio(b, pts[0], pts[2], rise(&p, 2, 1), rise(&p, 1, 0));
    ratio(b, pts[1], pts[3], rise(&p, 3, 0), rise(&p, 1, 0));
    ratio(b, pts[0], pts[4], rise(&p, 4, 3), rise(&p, 3, 0));
}

fn three_drives(b: &mut Build<'_>) {
    let pts = points::<7>(b);
    zigzag(b, &pts);
    let dashed = thin_dashed(b);
    b.g.polyline(&[pts[1], pts[3], pts[5]], false, 0, dashed);
    name_points(b, &pts, &["", "1", "A", "2", "B", "3", ""]);
}

/// The neckline through neck 1 and neck 2 reaches the times of the first and last point;
/// the area between the zigzag and the neckline is filled.
fn head_and_shoulders(b: &mut Build<'_>) {
    let pts = points::<7>(b);
    let (n1, n2) = (pts[2], pts[4]);
    let dx = n2[0] - n1[0];
    let slope = if dx.abs() > 1e-6 {
        (n2[1] - n1[1]) / dx
    } else {
        0.0
    };
    let on_neck = |x: f32| [x, n1[1] + slope * (x - n1[0])];
    let (start, end) = (on_neck(pts[0][0]), on_neck(pts[6][0]));
    let fill = b.style().fill_color;
    b.g.polyline(
        &[
            pts[0], pts[1], pts[2], pts[3], pts[4], pts[5], pts[6], end, start,
        ],
        true,
        fill,
        Stroke::NONE,
    );
    zigzag(b, &pts);
    let dashed = thin_dashed(b);
    b.g.segment(start, end, dashed);
    name_points(
        b,
        &pts,
        &["", "Left Shoulder", "", "Head", "", "Right Shoulder", ""],
    );
}

fn elliott_impulse(b: &mut Build<'_>) {
    wave(b, &["0", "1", "2", "3", "4", "5"]);
}

fn elliott_correction(b: &mut Build<'_>) {
    wave(b, &["0", "A", "B", "C"]);
}

fn elliott_triangle(b: &mut Build<'_>) {
    wave(b, &["0", "A", "B", "C", "D", "E"]);
}

fn elliott_double(b: &mut Build<'_>) {
    wave(b, &["0", "W", "X", "Y"]);
}

fn elliott_triple(b: &mut Build<'_>) {
    wave(b, &["0", "W", "X", "Y", "X", "Z"]);
}
