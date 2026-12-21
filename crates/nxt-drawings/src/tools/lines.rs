//! Lines: trend lines, rays, horizontal and vertical lines, channels and the regression
//! trend.

use core::fmt::Write as _;

use nxt_protocol::{Align, Anchor, Baseline, Dash, PropKey};

use super::{
    id, to_anchor, to_px, write_change, write_span, Build, Count, Shape, TextBox, Tool, LINE,
};
use crate::geom::{self, add, extend, length, scale, sub, Stroke, P};
use crate::model::{Chart, Drawing};
use crate::style::{Style, ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT};

const EXTENDING: [PropKey; 5] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::ExtendLeft,
    PropKey::ExtendRight,
];

/// A trend line: extension, the prices of both ends and a text above the middle.
const TREND: [PropKey; 10] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::ExtendLeft,
    PropKey::ExtendRight,
    PropKey::ShowPrice,
    PropKey::Text,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::TextAlign,
];

const PRICED: [PropKey; 4] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::ShowPrice,
];

/// A horizontal line: the price and a text above the line.
const HORIZONTAL: [PropKey; 8] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::ShowPrice,
    PropKey::Text,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::TextAlign,
];

/// A vertical line: a text beside the line.
const VERTICAL: [PropKey; 7] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::Text,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::TextAlign,
];

const LABELLED: [PropKey; 5] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::TextColor,
    PropKey::FontSize,
];

const CHANNEL: [PropKey; 7] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::ExtendLeft,
    PropKey::ExtendRight,
    PropKey::ShowMiddle,
];

const FILLED: [PropKey; 4] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
];

fn none(_: &mut Style) {}

fn ray_defaults(style: &mut Style) {
    style.extend_right = true;
}

fn extended_defaults(style: &mut Style) {
    style.extend_left = true;
    style.extend_right = true;
}

/// The text of a line is the color of the line, 12 pixels, centered on a trend line and on
/// a vertical line, at the right of a horizontal one.
fn text_defaults(style: &mut Style, align: i64) {
    style.text_color = style.line_color;
    style.font_size = 12.0;
    style.text_align = align;
}

fn trend_defaults(style: &mut Style) {
    text_defaults(style, ALIGN_CENTER);
    // The prices of both ends are drawn only when asked.
    style.show_price = false;
}

fn horizontal_defaults(style: &mut Style) {
    text_defaults(style, ALIGN_RIGHT);
}

fn vertical_defaults(style: &mut Style) {
    text_defaults(style, ALIGN_CENTER);
}

fn labelled_defaults(style: &mut Style) {
    style.font_size = 12.0;
}

fn regression_defaults(style: &mut Style) {
    style.fill_color = 0x2962_FF1A;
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
        id::TREND_LINE,
        "trend_line",
        2,
        &TREND,
        trend_defaults,
        trend_line,
    ),
    tool(id::RAY, "ray", 2, &EXTENDING, ray_defaults, trend_line),
    tool(
        id::EXTENDED,
        "extended",
        2,
        &EXTENDING,
        extended_defaults,
        trend_line,
    ),
    tool(
        id::HORIZONTAL_LINE,
        "horizontal_line",
        1,
        &HORIZONTAL,
        horizontal_defaults,
        horizontal_line,
    ),
    tool(
        id::HORIZONTAL_RAY,
        "horizontal_ray",
        1,
        &PRICED,
        none,
        horizontal_ray,
    ),
    tool(
        id::VERTICAL_LINE,
        "vertical_line",
        1,
        &VERTICAL,
        vertical_defaults,
        vertical_line,
    ),
    tool(id::CROSS_LINE, "cross_line", 1, &LINE, none, cross_line),
    tool(
        id::INFO_LINE,
        "info_line",
        2,
        &LABELLED,
        labelled_defaults,
        info_line,
    ),
    tool(
        id::TREND_ANGLE,
        "trend_angle",
        2,
        &LABELLED,
        labelled_defaults,
        trend_angle,
    ),
    tool(id::ARROW, "arrow", 2, &LINE, none, arrow),
    Tool {
        handles: Some(channel_handles),
        drag: Some(channel_drag),
        ..tool(
            id::PARALLEL_CHANNEL,
            "parallel_channel",
            3,
            &CHANNEL,
            none,
            parallel_channel,
        )
    },
    tool(
        id::DISJOINT_ANGLE,
        "disjoint_angle",
        3,
        &FILLED,
        none,
        disjoint_angle,
    ),
    Tool {
        handles: Some(flat_handles),
        drag: Some(flat_drag),
        ..tool(
            id::FLAT_BOTTOM,
            "flat_bottom",
            3,
            &FILLED,
            none,
            flat_bottom,
        )
    },
    Tool {
        handles: Some(regression_handles),
        ..tool(
            id::REGRESSION_TREND,
            "regression_trend",
            2,
            &FILLED,
            regression_defaults,
            regression_trend,
        )
    },
];

fn trend_line(b: &mut Build<'_>) {
    let style = b.style();
    let (a, c) = extend(
        b.at(0),
        b.at(1),
        style.extend_left,
        style.extend_right,
        b.plot(),
    );
    b.g.segment(a, c, b.stroke());
    // The text is above the middle of the segment between the anchors.
    let (p0, p1) = (b.at(0), b.at(1));
    let mid = [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0 - 4.0];
    b.own_text(mid, Align::Center, Baseline::Bottom, 2.0, 0.0);
    // Only a plain trend line has the prices of its ends.
    if b.shape.drawing.tool == id::TREND_LINE && b.style().show_price {
        for (i, y) in [p0[1], p1[1]].into_iter().enumerate() {
            let price = b.shape.drawing.anchors.get(i).map_or(0.0, |a| a.price);
            price_box(b, y, price);
        }
    }
}

/// The price of a horizontal line in a box at the right edge of the plot.
fn price_box(b: &mut Build<'_>, y: f32, price: f64) {
    let tb = TextBox {
        size: 12.0,
        color: 0xFFFF_FFFF,
        background: b.style().line_color,
        border: 0,
        pad: 3.0,
        radius: 2.0,
        align: Align::Left,
    };
    let x = b.plot().x1 - 2.0;
    b.format_box(
        [x, y],
        Align::Right,
        Baseline::Middle,
        tb,
        |out, chart, pane| chart.format_price(pane, price, out),
    );
}

fn horizontal_line(b: &mut Build<'_>) {
    let y = b.at(0)[1];
    let plot = b.plot();
    b.g.segment([plot.x0, y], [plot.x1, y], b.stroke());
    if b.style().show_price {
        let price = b.shape.drawing.anchors.first().map_or(0.0, |a| a.price);
        price_box(b, y, price);
    }
    // The text is above the line, at the left, the center or the right of the plot.
    let (x, h) = match b.style().text_align {
        ALIGN_LEFT => (plot.x0 + 4.0, Align::Left),
        ALIGN_CENTER => ((plot.x0 + plot.x1) / 2.0, Align::Center),
        _ => (plot.x1 - 4.0, Align::Right),
    };
    b.own_text([x, y - 3.0], h, Baseline::Bottom, 2.0, 0.0);
}

fn horizontal_ray(b: &mut Build<'_>) {
    let [x, y] = b.at(0);
    let plot = b.plot();
    b.g.segment([x, y], [plot.x1.max(x), y], b.stroke());
    if b.style().show_price {
        let price = b.shape.drawing.anchors.first().map_or(0.0, |a| a.price);
        price_box(b, y, price);
    }
}

fn vertical_line(b: &mut Build<'_>) {
    let x = b.at(0)[0];
    let plot = b.plot();
    b.g.segment([x, plot.y0], [x, plot.y1], b.stroke());
    // The text is near the top of the pane: right of the line, or left of it when aligned
    // right, or centered on it.
    let (ox, h) = match b.style().text_align {
        ALIGN_CENTER => (x, Align::Center),
        ALIGN_RIGHT => (x - 4.0, Align::Right),
        _ => (x + 4.0, Align::Left),
    };
    b.own_text([ox, plot.y0 + 4.0], h, Baseline::Top, 2.0, 0.0);
}

fn cross_line(b: &mut Build<'_>) {
    let [x, y] = b.at(0);
    let plot = b.plot();
    b.g.segment([plot.x0, y], [plot.x1, y], b.stroke());
    b.g.segment([x, plot.y0], [x, plot.y1], b.stroke());
}

/// The angle of the line from `a` to `b` on screen, in degrees, counterclockwise from
/// the right.
pub(crate) fn screen_angle(a: P, b: P) -> f64 {
    let (dx, dy) = (f64::from(b[0] - a[0]), f64::from(a[1] - b[1]));
    libm::atan2(dy, dx).to_degrees()
}

fn info_line(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    b.g.segment(p0, p1, b.stroke());
    let anchors = &b.shape.drawing.anchors;
    let (Some(a0), Some(a1)) = (anchors.first().copied(), anchors.get(1).copied()) else {
        return;
    };
    let bars = libm::round(b.shape.chart.index(a1.time_ms) - b.shape.chart.index(a0.time_ms));
    let angle = screen_angle(p0, p1);
    let tb = TextBox {
        size: b.style().font_size as f32,
        color: b.style().text_color,
        background: 0x1E22_2DE6,
        border: 0,
        pad: 6.0,
        radius: 4.0,
        align: Align::Left,
    };
    let below = p1[1] >= p0[1];
    let origin = [p1[0] + 8.0, p1[1]];
    let v = if below {
        Baseline::Top
    } else {
        Baseline::Bottom
    };
    b.format_box(origin, Align::Left, v, tb, |out, chart, pane| {
        write_change(out, chart, pane, a0.price, a1.price);
        let _ = write!(out, "\n{bars} bars, ");
        write_span(out, a1.time_ms.saturating_sub(a0.time_ms));
        let _ = write!(out, "\n{angle:.1}°");
    });
}

fn trend_angle(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let stroke = b.stroke();
    b.g.segment(p0, p1, stroke);
    let len = length(sub(p1, p0));
    if len < 1.0 {
        return;
    }
    let radius = len.min(40.0);
    // The level line the angle is measured from, and the arc between it and the line.
    b.g.segment(
        p0,
        [p0[0] + len.max(radius), p0[1]],
        Stroke {
            dash: Dash::Dashed,
            width: 1.0,
            ..stroke
        },
    );
    let u = scale(sub(p1, p0), 1.0 / len);
    let start = [p0[0] + radius, p0[1]];
    let end = add(p0, scale(u, radius));
    let half = add([1.0, 0.0], u);
    let half_len = length(half);
    b.g.begin();
    b.g.move_to(start);
    if half_len > 1e-3 {
        let through = add(p0, scale(half, radius / half_len));
        geom::arc_through(b.g, start, through, end);
    } else {
        b.g.line_to(end);
    }
    b.g.end(
        0,
        Stroke {
            width: 1.0,
            ..stroke
        },
    );
    let angle = screen_angle(p0, p1);
    let tb = TextBox {
        size: b.style().font_size as f32,
        color: b.style().text_color,
        background: 0,
        border: 0,
        pad: 2.0,
        radius: 0.0,
        align: Align::Left,
    };
    let origin = [p0[0] + radius + 6.0, p0[1]];
    let v = if angle >= 0.0 {
        Baseline::Bottom
    } else {
        Baseline::Top
    };
    b.format_box(origin, Align::Left, v, tb, |out, _, _| {
        let _ = write!(out, "{angle:.1}°");
    });
}

fn arrow(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let stroke = b.stroke();
    let size = (stroke.width * 4.0).max(10.0);
    let len = length(sub(p1, p0));
    // The line stops where the head starts, so a wide line does not show past the tip.
    let end = if len > size {
        add(p0, scale(sub(p1, p0), (len - size * 0.8) / len))
    } else {
        p0
    };
    b.g.segment(p0, end, stroke);
    b.g.arrow_head(p0, p1, size, stroke.rgba);
}

/// The fourth corner of a channel: the lower edge's end.
/// The lower edge of a channel: the upper edge `a`–`c` moved up or down until it passes
/// through the third anchor. The third anchor may be at any time; the detector puts it at
/// the time of the first.
fn lower_edge(a: P, c: P, third: P) -> (P, P) {
    let run = c[0] - a[0];
    let on_upper = if run.abs() < 1e-3 {
        a[1]
    } else {
        a[1] + (c[1] - a[1]) * (third[0] - a[0]) / run
    };
    let height = third[1] - on_upper;
    ([a[0], a[1] + height], [c[0], c[1] + height])
}

fn parallel_channel(b: &mut Build<'_>) {
    let (a, c) = (b.at(0), b.at(1));
    let (lower, d) = lower_edge(a, c, b.at(2));
    let style = b.style();
    let (left, right, fill, middle) = (
        style.extend_left,
        style.extend_right,
        style.fill_color,
        style.show_middle,
    );
    let plot = b.plot();
    let (a, c) = extend(a, c, left, right, plot);
    let (lower, d) = extend(lower, d, left, right, plot);
    b.g.polyline(&[a, c, d, lower], true, fill, Stroke::NONE);
    let stroke = b.stroke();
    b.g.segment(a, c, stroke);
    b.g.segment(lower, d, stroke);
    if middle {
        b.g.segment(
            geom::mid(a, lower),
            geom::mid(c, d),
            Stroke {
                dash: Dash::Dashed,
                width: 1.0,
                ..stroke
            },
        );
    }
}

/// The two ends of the upper edge, then the two ends of the lower edge.
fn channel_handles(s: &Shape<'_>, out: &mut Vec<P>) {
    let (a, c) = (s.at(0), s.at(1));
    let (lower, d) = lower_edge(a, c, s.at(2));
    out.extend_from_slice(&[a, c, lower, d]);
}

/// Anchors of a drawing in pixels, written to a small array: the tools with derived
/// handles have at most four anchors.
fn pixels(chart: &dyn Chart, d: &Drawing) -> [P; 4] {
    let mut out = [[0.0; 2]; 4];
    let plot = chart.plot(d.pane).unwrap_or_default();
    for (slot, a) in out.iter_mut().zip(&d.anchors) {
        *slot = to_px(chart, d.pane, false, plot, *a);
    }
    out
}

/// The upper edge's handles move its ends. The lower edge's handles move it up or down:
/// the third anchor goes to the end that is dragged, at the pointer's height.
fn channel_drag(
    chart: &dyn Chart,
    before: &Drawing,
    d: &mut Drawing,
    handle: usize,
    to: Anchor,
    p: P,
) {
    if handle < 2 {
        if let Some(slot) = d.anchors.get_mut(handle) {
            *slot = to;
        }
        return;
    }
    let px = pixels(chart, before);
    let end = px[handle - 2];
    let plot = chart.plot(d.pane).unwrap_or_default();
    let moved = to_anchor(chart, d.pane, false, plot, [end[0], p[1]]);
    let time = before
        .anchors
        .get(handle - 2)
        .map_or(moved.time_ms, |a| a.time_ms);
    if let Some(slot) = d.anchors.get_mut(2) {
        *slot = Anchor {
            time_ms: time,
            price: to.price,
        };
    }
}

fn disjoint_angle(b: &mut Build<'_>) {
    let (a, c, lower) = (b.at(0), b.at(1), b.at(2));
    let d = sub(c, a);
    let e = add(lower, [d[0], -d[1]]);
    let fill = b.style().fill_color;
    b.g.polyline(&[a, c, e, lower], true, fill, Stroke::NONE);
    let stroke = b.stroke();
    b.g.segment(a, c, stroke);
    b.g.segment(lower, e, stroke);
}

/// The two ends of the flat bottom.
fn flat_ends(s: &Shape<'_>) -> (P, P) {
    let y = s.at(2)[1];
    ([s.at(0)[0], y], [s.at(1)[0], y])
}

fn flat_bottom(b: &mut Build<'_>) {
    let (a, c) = (b.at(0), b.at(1));
    let (l0, l1) = flat_ends(&b.shape);
    let fill = b.style().fill_color;
    b.g.polyline(&[a, c, l1, l0], true, fill, Stroke::NONE);
    let stroke = b.stroke();
    b.g.segment(a, c, stroke);
    b.g.segment(l0, l1, stroke);
}

fn flat_handles(s: &Shape<'_>, out: &mut Vec<P>) {
    let (l0, l1) = flat_ends(s);
    out.extend_from_slice(&[s.at(0), s.at(1), l0, l1]);
}

/// The bottom's handles change only its price.
fn flat_drag(_: &dyn Chart, _: &Drawing, d: &mut Drawing, handle: usize, to: Anchor, _: P) {
    match handle {
        0 | 1 => {
            if let Some(slot) = d.anchors.get_mut(handle) {
                *slot = to;
            }
        }
        _ => {
            if let Some(slot) = d.anchors.get_mut(2) {
                slot.price = to.price;
            }
        }
    }
}

/// Least-squares line through the closes from `from` to `to`, in bar positions: the
/// price at position 0, the slope, and the standard deviation of the closes about it.
fn regression(chart: &dyn Chart, from: i64, to: i64) -> Option<(f64, f64, f64)> {
    let (from, to) = (from.min(to), from.max(to));
    let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0.0f64, 0.0, 0.0, 0.0, 0.0);
    chart.closes(from, to, &mut |time, close| {
        let x = chart.index(time);
        n += 1.0;
        sx += x;
        sy += close;
        sxx += x * x;
        sxy += x * close;
    });
    if n < 2.0 {
        return None;
    }
    let denominator = n * sxx - sx * sx;
    if denominator.abs() < 1e-12 {
        return None;
    }
    let slope = (n * sxy - sx * sy) / denominator;
    let intercept = (sy - slope * sx) / n;
    let mut squares = 0.0;
    chart.closes(from, to, &mut |time, close| {
        let residual = close - (intercept + slope * chart.index(time));
        squares += residual * residual;
    });
    Some((intercept, slope, libm::sqrt(squares / n)))
}

/// The ends of the regression line in pixels, and the deviation as a price.
fn regression_ends(s: &Shape<'_>) -> Option<([P; 2], [f64; 2], f64)> {
    let anchors = &s.drawing.anchors;
    let (a0, a1) = (anchors.first()?, anchors.get(1)?);
    let (intercept, slope, deviation) = regression(s.chart, a0.time_ms, a1.time_ms)?;
    let price = |time: i64| intercept + slope * s.chart.index(time);
    let prices = [price(a0.time_ms), price(a1.time_ms)];
    let ends = [
        [s.chart.x(a0.time_ms), s.y(prices[0])],
        [s.chart.x(a1.time_ms), s.y(prices[1])],
    ];
    Some((ends, prices, deviation))
}

fn regression_trend(b: &mut Build<'_>) {
    let Some((ends, prices, deviation)) = regression_ends(&b.shape) else {
        // Too few bars between the anchors: the line between them shows where it goes.
        b.g.segment(b.at(0), b.at(1), b.stroke());
        return;
    };
    let shift = |k: f64| {
        [
            [ends[0][0], b.shape.y(prices[0] + k * deviation)],
            [ends[1][0], b.shape.y(prices[1] + k * deviation)],
        ]
    };
    let (upper, lower) = (shift(2.0), shift(-2.0));
    let fill = b.style().fill_color;
    let stroke = b.stroke();
    b.g.polyline(
        &[upper[0], upper[1], lower[1], lower[0]],
        true,
        fill,
        Stroke::NONE,
    );
    b.g.segment(upper[0], upper[1], stroke);
    b.g.segment(lower[0], lower[1], stroke);
    b.g.segment(
        ends[0],
        ends[1],
        Stroke {
            dash: Dash::Dashed,
            ..stroke
        },
    );
}

fn regression_handles(s: &Shape<'_>, out: &mut Vec<P>) {
    match regression_ends(s) {
        Some((ends, _, _)) => out.extend_from_slice(&ends),
        None => out.extend_from_slice(&[s.at(0), s.at(1)]),
    }
}
