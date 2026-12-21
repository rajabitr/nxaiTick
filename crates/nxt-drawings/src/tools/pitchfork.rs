//! Pitchforks and Gann tools.
//!
//! A pitchfork has three anchors: P0 starts the handle, P1 and P2 are the two pivots. M is
//! the midpoint of P1 and P2, and the median runs from an origin O through M. The levels
//! are pairs of lines parallel to the median, through M + r*(P1 - M) and M - r*(P1 - M).

use core::fmt::Write as _;

use nxt_protocol::{Align, Baseline, Clamp, Dash, PropKey};

use super::{id, Build, Count, Shape, TextBox, Tool};
use crate::geom::{add, dot, extend, mid, scale, sub, Rect, Stroke, P};
use crate::style::{dash, LevelLine, Style};

/// Most levels a tool draws, however many the table holds.
const MAX_LEVELS: usize = 24;

const FORK: [PropKey; 5] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::Levels,
];

const GANN: [PropKey; 6] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::ShowLabels,
    PropKey::Levels,
];

const GANN_FIXED: [PropKey; 7] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::ShowLabels,
    PropKey::Levels,
    PropKey::ScaleRatio,
];

/// Distinct colors for levels: grey, red, orange, green, teal, cyan, blue, purple.
const PALETTE: [u32; 8] = [
    0x787B_86FF,
    0xF236_45FF,
    0xFF98_00FF,
    0x4CAF_50FF,
    0x0898_81FF,
    0x00BC_D4FF,
    0x2962_FFFF,
    0x9C27_B0FF,
];

fn level(ratio: f64, color: usize, visible: bool) -> LevelLine {
    LevelLine {
        visible,
        ..LevelLine::new(ratio, PALETTE[color % PALETTE.len()])
    }
}

/// The levels of a new pitchfork: 0.5 and 1 show, the others are there to switch on.
fn fork_levels() -> Vec<LevelLine> {
    vec![
        level(0.25, 0, false),
        level(0.382, 1, false),
        level(0.5, 2, true),
        level(0.618, 3, false),
        level(0.75, 4, false),
        level(1.0, 5, true),
        level(1.5, 6, false),
        level(1.75, 7, false),
        level(2.0, 0, false),
    ]
}

fn fork_defaults(style: &mut Style) {
    style.line_width = 1.0;
    style.line_color = 0x2962_FFFF;
    style.fill_color = 0x0000_001A;
    style.levels = fork_levels();
}

/// The levels of a new Gann box: every ratio shows.
fn box_levels() -> Vec<LevelLine> {
    [0.0, 0.25, 0.382, 0.5, 0.618, 0.75, 1.0]
        .iter()
        .enumerate()
        .map(|(i, r)| level(*r, i, true))
        .collect()
}

fn box_defaults(style: &mut Style) {
    style.line_width = 1.0;
    style.line_color = 0x787B_86FF;
    style.fill_color = 0x0000_001A;
    style.levels = box_levels();
}

fn fixed_defaults(style: &mut Style) {
    box_defaults(style);
    // Price units per bar: a quarter of a unit suits a chart with prices near 100.
    style.scale_ratio = 0.25;
}

/// The Gann angles: the labels are `price x bars` as traders write them.
const FAN: [(f64, &str); 9] = [
    (0.125, "1x8"),
    (0.25, "1x4"),
    (1.0 / 3.0, "1x3"),
    (0.5, "1x2"),
    (1.0, "1x1"),
    (2.0, "2x1"),
    (3.0, "3x1"),
    (4.0, "4x1"),
    (8.0, "8x1"),
];

fn fan_defaults(style: &mut Style) {
    style.line_width = 1.0;
    style.line_color = 0x787B_86FF;
    style.fill_color = 0x0000_001A;
    style.levels = FAN
        .iter()
        .enumerate()
        .map(|(i, (ratio, label))| LevelLine {
            label: Some((*label).to_string()),
            ..level(*ratio, i, true)
        })
        .collect();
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
    tool(
        id::PITCHFORK,
        "pitchfork",
        3,
        &FORK,
        fork_defaults,
        pitchfork,
    ),
    tool(
        id::SCHIFF_PITCHFORK,
        "schiff_pitchfork",
        3,
        &FORK,
        fork_defaults,
        schiff_pitchfork,
    ),
    tool(
        id::SCHIFF_PITCHFORK_MODIFIED,
        "schiff_pitchfork_modified",
        3,
        &FORK,
        fork_defaults,
        schiff_modified,
    ),
    tool(
        id::INSIDE_PITCHFORK,
        "inside_pitchfork",
        3,
        &FORK,
        fork_defaults,
        inside_pitchfork,
    ),
    tool(id::PITCHFAN, "pitchfan", 3, &FORK, fork_defaults, pitchfan),
    tool(id::GANNBOX, "gannbox", 2, &GANN, box_defaults, gannbox),
    Tool {
        handles: Some(square_handles),
        ..tool(
            id::GANNBOX_SQUARE,
            "gannbox_square",
            2,
            &GANN,
            box_defaults,
            gannbox_square,
        )
    },
    Tool {
        handles: Some(fixed_handles),
        ..tool(
            id::GANNBOX_FIXED,
            "gannbox_fixed",
            2,
            &GANN_FIXED,
            fixed_defaults,
            gannbox_fixed,
        )
    },
    tool(
        id::GANNBOX_FAN,
        "gannbox_fan",
        2,
        &GANN,
        fan_defaults,
        gannbox_fan,
    ),
];

/// `rgba` with the alpha of `fill`.
fn with_alpha(rgba: u32, fill: u32) -> u32 {
    (rgba & 0xFFFF_FF00) | (fill & 0xFF)
}

/// Fills the region between two rays that each end at the edge of `plot`: `from` (the
/// ray's start, or the two starts of a band) then the two ends, with the corner of the
/// plot between them when they are on different edges.
fn band(b: &mut Build<'_>, head: &[P], e0: P, e1: P, tail: &[P], fill: u32) {
    let plot = b.plot();
    let near = |v: f32, edge: f32| (v - edge).abs() <= 5.0;
    let side = |p: P| near(p[0], plot.x0) || near(p[0], plot.x1);
    let flat = |p: P| near(p[1], plot.y0) || near(p[1], plot.y1);
    let corner = if side(e0) && !flat(e0) && flat(e1) && !side(e1) {
        Some([e0[0], e1[1]])
    } else if side(e1) && !flat(e1) && flat(e0) && !side(e0) {
        Some([e1[0], e0[1]])
    } else {
        None
    };
    let mut points = [[0.0f32; 2]; 6];
    let mut n = 0;
    let mut push = |p: P| {
        if let Some(slot) = points.get_mut(n) {
            *slot = p;
            n += 1;
        }
    };
    head.iter().for_each(|p| push(*p));
    push(e0);
    if let Some(c) = corner {
        push(c);
    }
    push(e1);
    tail.iter().for_each(|p| push(*p));
    b.g.polyline(&points[..n], true, fill, Stroke::NONE);
}

// --- pitchforks ---

fn pitchfork(b: &mut Build<'_>) {
    let origin = b.at(0);
    fork(b, origin, 1.0, false);
}

/// The Schiff fork starts at the x of P0, halfway in price between P0 and P1.
fn schiff_pitchfork(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    fork(b, [p0[0], (p0[1] + p1[1]) / 2.0], 1.0, false);
}

/// The modified Schiff fork starts at the midpoint of P0 and P1.
fn schiff_modified(b: &mut Build<'_>) {
    let origin = mid(b.at(0), b.at(1));
    fork(b, origin, 1.0, false);
}

/// The inside fork has the Andrews median, but its tines are at half the Andrews spacing
/// (level r is at r/2 of the way from M to P1), so it sits inside the Andrews fork. The
/// Andrews tines through P1 and P2 are drawn dashed for comparison.
fn inside_pitchfork(b: &mut Build<'_>) {
    let origin = b.at(0);
    fork(b, origin, 0.5, true);
}

/// A fork from `origin`: the median through M, a pair of tines for each visible level at
/// `spread` times the level's ratio, bands between neighbours, and the segment P1-P2.
/// `andrews` adds dashed tines through P1 and P2.
fn fork(b: &mut Build<'_>, origin: P, spread: f32, andrews: bool) {
    let (p1, p2) = (b.at(1), b.at(2));
    let m = mid(p1, p2);
    let dir = sub(m, origin);
    if dot(dir, dir) < 1e-6 {
        return;
    }
    let half = sub(p1, m);
    let plot = b.plot();
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    // Slot 0 is the median. The two tines of a level are `up[i]` and `down[i]`: each is
    // where the line starts and where it leaves the plot.
    let mut up = [[[0.0f32; 2]; 2]; MAX_LEVELS + 1];
    let mut down = up;
    let mut colors = [0u32; MAX_LEVELS + 1];
    let (_, end) = extend(m, add(m, dir), false, true, plot);
    up[0] = [m, end];
    down[0] = [m, end];
    colors[0] = style.line_color;
    let mut n = 1;
    for l in style.levels.iter().filter(|l| l.visible).take(MAX_LEVELS) {
        let off = scale(half, l.ratio as f32 * spread);
        for (sign, out) in [(1.0, &mut up), (-1.0, &mut down)] {
            let base = add(m, scale(off, sign));
            let (a, e) = extend(base, add(base, dir), false, true, plot);
            out[n] = [a, e];
        }
        colors[n] = l.rgba;
        n += 1;
    }
    if style.fill_color & 0xFF != 0 {
        for i in 1..n {
            for side in [&up, &down] {
                let (inner, outer) = (side[i - 1], side[i]);
                let fill = with_alpha(colors[i], style.fill_color);
                band(b, &[inner[0]], inner[1], outer[1], &[outer[0]], fill);
            }
        }
    }
    let line = b.stroke();
    b.g.segment(origin, end, line);
    b.g.segment(p1, p2, line);
    let (width, dash) = (style.line_width as f32, dash(style.line_dash));
    for i in 1..n {
        let stroke = Stroke {
            rgba: colors[i],
            width,
            dash,
        };
        b.g.segment(up[i][0], up[i][1], stroke);
        b.g.segment(down[i][0], down[i][1], stroke);
    }
    if andrews {
        let dashed = Stroke {
            width: 1.0,
            dash: Dash::Dashed,
            ..line
        };
        for p in [p1, p2] {
            let (a, e) = extend(p, add(p, dir), false, true, plot);
            b.g.segment(a, e, dashed);
        }
    }
}

/// Rays from P0 through M and through M ± r*(P1 - M), to the edge of the plot.
fn pitchfan(b: &mut Build<'_>) {
    let (p0, p1, p2) = (b.at(0), b.at(1), b.at(2));
    let m = mid(p1, p2);
    let half = sub(p1, m);
    let plot = b.plot();
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let mut up = [[0.0f32; 2]; MAX_LEVELS + 1];
    let mut down = up;
    let mut colors = [0u32; MAX_LEVELS + 1];
    let ray = |through: P| extend(p0, through, false, true, plot).1;
    up[0] = ray(m);
    down[0] = up[0];
    colors[0] = style.line_color;
    let mut n = 1;
    for l in style.levels.iter().filter(|l| l.visible).take(MAX_LEVELS) {
        let off = scale(half, l.ratio as f32);
        up[n] = ray(add(m, off));
        down[n] = ray(sub(m, off));
        colors[n] = l.rgba;
        n += 1;
    }
    if style.fill_color & 0xFF != 0 {
        for i in 1..n {
            for side in [&up, &down] {
                let fill = with_alpha(colors[i], style.fill_color);
                band(b, &[p0], side[i - 1], side[i], &[], fill);
            }
        }
    }
    let line = b.stroke();
    b.g.segment(p0, up[0], line);
    b.g.segment(p1, p2, line);
    let (width, dash) = (style.line_width as f32, dash(style.line_dash));
    for i in 1..n {
        let stroke = Stroke {
            rgba: colors[i],
            width,
            dash,
        };
        b.g.segment(p0, up[i], stroke);
        b.g.segment(p0, down[i], stroke);
    }
}

// --- Gann boxes ---

/// Writes a level's label, or its ratio.
fn write_level(out: &mut String, l: &LevelLine) {
    match &l.label {
        Some(label) => out.push_str(label),
        None => {
            let _ = write!(out, "{}", l.ratio);
        }
    }
}

fn label_box(color: u32) -> TextBox {
    TextBox {
        size: 11.0,
        color,
        background: 0,
        border: 0,
        pad: 1.0,
        radius: 0.0,
        align: Align::Left,
    }
}

/// The grid of a box with opposite corners `a` and `c`: bands, lines at each visible
/// ratio of the width and the height, the two diagonals and the labels along the top and
/// the left edge.
fn grid(b: &mut Build<'_>, a: P, c: P) {
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let (width, dash) = (style.line_width as f32, dash(style.line_dash));
    let (x_at, y_at) = (
        |r: f64| a[0] + r as f32 * (c[0] - a[0]),
        |r: f64| a[1] + r as f32 * (c[1] - a[1]),
    );
    if style.fill_color & 0xFF != 0 {
        let mut previous: Option<f64> = None;
        for l in style.levels.iter().filter(|l| l.visible).take(MAX_LEVELS) {
            if let Some(p) = previous {
                let fill = with_alpha(l.rgba, style.fill_color);
                b.g.rect(
                    Rect::spanning([a[0], y_at(p)], [c[0], y_at(l.ratio)]),
                    fill,
                    Stroke::NONE,
                );
                b.g.rect(
                    Rect::spanning([x_at(p), a[1]], [x_at(l.ratio), c[1]]),
                    fill,
                    Stroke::NONE,
                );
            }
            previous = Some(l.ratio);
        }
    }
    for l in style.levels.iter().filter(|l| l.visible).take(MAX_LEVELS) {
        let stroke = Stroke {
            rgba: l.rgba,
            width,
            dash,
        };
        b.g.segment([a[0], y_at(l.ratio)], [c[0], y_at(l.ratio)], stroke);
        b.g.segment([x_at(l.ratio), a[1]], [x_at(l.ratio), c[1]], stroke);
    }
    let diagonal = Stroke {
        rgba: style.line_color,
        width: 1.0,
        dash: Dash::Dashed,
    };
    b.g.segment(a, c, diagonal);
    b.g.segment([a[0], c[1]], [c[0], a[1]], diagonal);
    if !style.show_labels {
        return;
    }
    let (top, left) = (a[1].min(c[1]), a[0].min(c[0]));
    for l in style.levels.iter().filter(|l| l.visible).take(MAX_LEVELS) {
        let tb = label_box(l.rgba);
        b.format_box(
            [x_at(l.ratio), top - 2.0],
            Align::Center,
            Baseline::Bottom,
            tb,
            |out, _, _| write_level(out, l),
        );
        b.format_box(
            [left - 3.0, y_at(l.ratio)],
            Align::Right,
            Baseline::Middle,
            tb,
            |out, _, _| write_level(out, l),
        );
    }
}

fn gannbox(b: &mut Build<'_>) {
    let (a, c) = (b.at(0), b.at(1));
    grid(b, a, c);
}

fn sign(v: f32) -> f32 {
    if v < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// The far corner of the square box that starts at `a` and reaches toward `c`: its side is
/// the larger of the two distances.
fn square_corner(a: P, c: P) -> P {
    let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
    let side = dx.abs().max(dy.abs());
    [a[0] + sign(dx) * side, a[1] + sign(dy) * side]
}

fn square_handles(s: &Shape<'_>, out: &mut Vec<P>) {
    let a = s.at(0);
    out.extend_from_slice(&[a, square_corner(a, s.at(1))]);
}

/// A square box with quarter circles around A.
fn gannbox_square(b: &mut Build<'_>) {
    let a = b.at(0);
    let far = square_corner(a, b.at(1));
    grid(b, a, far);
    let (sx, sy) = (sign(far[0] - a[0]), sign(far[1] - a[1]));
    let side = (far[0] - a[0]).abs();
    // A quarter circle as a cubic curve: the control distance is 0.5523 of the radius.
    const K: f32 = 0.5523;
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let (width, dash) = (style.line_width as f32, dash(style.line_dash));
    for l in style.levels.iter().filter(|l| l.visible).take(MAX_LEVELS) {
        let r = l.ratio as f32 * side;
        if l.ratio > 1.0 || r < 1.0 {
            continue;
        }
        let stroke = Stroke {
            rgba: l.rgba,
            width,
            dash,
        };
        b.g.begin();
        b.g.move_to([a[0] + sx * r, a[1]]);
        b.g.cubic_to(
            [a[0] + sx * r, a[1] + sy * K * r],
            [a[0] + sx * K * r, a[1] + sy * r],
            [a[0], a[1] + sy * r],
        );
        b.g.end(0, stroke);
    }
}

/// The far corner of the fixed-scale box: B's time, and a height of `scale_ratio` price
/// units for each bar from A to B, up or down as B lies.
fn fixed_corner(s: &Shape<'_>) -> Option<P> {
    let anchors = &s.drawing.anchors;
    let (a0, a1) = (anchors.first()?, anchors.get(1)?);
    let bars = (s.chart.index(a1.time_ms) - s.chart.index(a0.time_ms)).abs();
    let up = a1.price >= a0.price;
    let height = s.style().scale_ratio * bars;
    let price = if up {
        a0.price + height
    } else {
        a0.price - height
    };
    Some([s.at(1)[0], s.y(price)])
}

fn fixed_handles(s: &Shape<'_>, out: &mut Vec<P>) {
    out.push(s.at(0));
    out.push(fixed_corner(s).unwrap_or_else(|| s.at(1)));
}

/// A box of fixed price per bar, with the Gann fan inside it.
fn gannbox_fixed(b: &mut Build<'_>) {
    let a = b.at(0);
    let Some(c) = fixed_corner(&b.shape) else {
        return;
    };
    if !c[1].is_finite() {
        return;
    }
    grid(b, a, c);
    let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
    let inside = Rect::spanning(a, c);
    let width = b.style().line_width as f32;
    for (i, (k, _)) in FAN.iter().enumerate() {
        let through = [a[0] + dx, a[1] + *k as f32 * dy];
        let end = clip_ray(a, sub(through, a), inside);
        let stroke = Stroke::solid(PALETTE[i % PALETTE.len()], width);
        b.g.segment(a, end, stroke);
    }
}

/// Where the ray from `a` (on the border of `r`) in direction `d` leaves `r`.
fn clip_ray(a: P, d: P, r: Rect) -> P {
    let mut t = f32::INFINITY;
    for (v, o, lo, hi) in [(d[0], a[0], r.x0, r.x1), (d[1], a[1], r.y0, r.y1)] {
        if v > 1e-6 {
            t = t.min((hi - o) / v);
        } else if v < -1e-6 {
            t = t.min((lo - o) / v);
        }
    }
    if t.is_finite() {
        add(a, scale(d, t.max(0.0)))
    } else {
        a
    }
}

/// Rays from A at the Gann angles. B lies on the 1x1 ray; the ray of ratio k goes through
/// (x_A + dx, y_A + k*dy).
fn gannbox_fan(b: &mut Build<'_>) {
    let (a, c) = (b.at(0), b.at(1));
    let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
    let plot = b.plot();
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let mut ends = [[0.0f32; 2]; MAX_LEVELS];
    let mut colors = [0u32; MAX_LEVELS];
    let mut n = 0;
    for l in style.levels.iter().filter(|l| l.visible).take(MAX_LEVELS) {
        let through = [a[0] + dx, a[1] + l.ratio as f32 * dy];
        ends[n] = extend(a, through, false, true, plot).1;
        colors[n] = l.rgba;
        n += 1;
    }
    if style.fill_color & 0xFF != 0 {
        for i in 1..n {
            let fill = with_alpha(colors[i], style.fill_color);
            band(b, &[a], ends[i - 1], ends[i], &[], fill);
        }
    }
    let (width, dash) = (style.line_width as f32, dash(style.line_dash));
    for (i, l) in style
        .levels
        .iter()
        .filter(|l| l.visible)
        .take(MAX_LEVELS)
        .enumerate()
    {
        let stroke = Stroke {
            rgba: l.rgba,
            width,
            dash,
        };
        b.g.segment(a, ends[i], stroke);
        // A pane too small to keep a label inside it gets none (and `clamp` would panic).
        let room = plot.x1 - plot.x0 >= 4.0 && plot.y1 - plot.y0 >= 16.0;
        if style.show_labels && room {
            let end = ends[i];
            let origin = [
                end[0].clamped(plot.x0 + 2.0, plot.x1 - 2.0),
                end[1].clamped(plot.y0 + 8.0, plot.y1 - 8.0),
            ];
            let h = if end[0] >= a[0] {
                Align::Right
            } else {
                Align::Left
            };
            b.format_box(
                origin,
                h,
                Baseline::Middle,
                label_box(l.rgba),
                |out, _, _| write_level(out, l),
            );
        }
    }
}
