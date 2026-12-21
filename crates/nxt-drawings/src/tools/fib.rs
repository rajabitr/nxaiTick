//! Fibonacci retracement, and the level table the other level tools will share.

use core::fmt::Write as _;

use nxt_protocol::{Align, Anchor, Baseline, Clamp, Dash, PropKey};

use super::{id, Build, Count, TextBox, Tool};
use crate::geom::{self, Rect, Stroke, P};
use crate::style::{LevelLine, Style};

const PROPS: [PropKey; 10] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::Levels,
    PropKey::ExtendLeft,
    PropKey::ExtendRight,
    PropKey::ShowLabels,
    PropKey::ShowPrice,
    PropKey::Reverse,
];

/// The levels a new retracement starts with: the usual ratios, and two extensions hidden.
pub fn default_fib_levels() -> Vec<LevelLine> {
    let shown = [
        (0.0, 0x787B_86FF),
        (0.236, 0xF236_45FF),
        (0.382, 0xFF98_00FF),
        (0.5, 0x4CAF_50FF),
        (0.618, 0x0898_81FF),
        (0.786, 0x00BC_D4FF),
        (1.0, 0x787B_86FF),
    ];
    let mut levels: Vec<LevelLine> = shown
        .iter()
        .map(|(ratio, rgba)| LevelLine::new(*ratio, *rgba))
        .collect();
    for (ratio, rgba) in [(1.618, 0x2962_FFFF), (2.618, 0xF236_45FF)] {
        levels.push(LevelLine {
            visible: false,
            ..LevelLine::new(ratio, rgba)
        });
    }
    levels
}

fn defaults(style: &mut Style) {
    style.line_color = 0x787B_86FF;
    style.line_width = 1.0;
    style.fill_color = 0x0000_0014;
    style.levels = default_fib_levels();
}

const TREND_EXT_PROPS: [PropKey; 9] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::ExtendLeft,
    PropKey::ExtendRight,
    PropKey::ShowLabels,
    PropKey::Levels,
    PropKey::ShowPrice,
];

const CHANNEL_PROPS: [PropKey; 8] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::ExtendLeft,
    PropKey::ExtendRight,
    PropKey::ShowLabels,
    PropKey::Levels,
];

const TIME_PROPS: [PropKey; 5] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::ShowLabels,
    PropKey::Levels,
];

const FILLED_PROPS: [PropKey; 6] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::ShowLabels,
    PropKey::Levels,
];

const SPIRAL_PROPS: [PropKey; 3] = [PropKey::LineColor, PropKey::LineWidth, PropKey::LineDash];

/// Colors of the levels of the tools below, in the order of their ratios.
const PALETTE: [u32; 12] = [
    0x787B_86FF,
    0xF236_45FF,
    0xFF98_00FF,
    0x4CAF_50FF,
    0x0898_81FF,
    0x00BC_D4FF,
    0x787B_86FF,
    0x2962_FFFF,
    0xF236_45FF,
    0x9C27_B0FF,
    0xE91E_63FF,
    0xFF98_00FF,
];

/// A level table of `ratios` with the first `shown` visible.
fn table(ratios: &[f64], shown: usize) -> Vec<LevelLine> {
    ratios
        .iter()
        .enumerate()
        .map(|(i, ratio)| LevelLine {
            visible: i < shown,
            ..LevelLine::new(*ratio, PALETTE[i % PALETTE.len()])
        })
        .collect()
}

fn fib_style(style: &mut Style, ratios: &[f64], shown: usize, fill: u32) {
    style.line_color = 0x787B_86FF;
    style.line_width = 1.0;
    style.fill_color = fill;
    style.levels = table(ratios, shown);
}

fn trend_ext_defaults(style: &mut Style) {
    let ratios = [
        0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0, 1.618, 2.618, 3.618, 4.236,
    ];
    fib_style(style, &ratios, 7, 0x0000_0014);
}

fn channel_defaults(style: &mut Style) {
    let ratios = [
        0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0, 1.618, 2.618, 3.618, 4.236,
    ];
    fib_style(style, &ratios, 7, 0x0000_0014);
}

fn timezone_defaults(style: &mut Style) {
    let ratios = [0.0, 1.0, 2.0, 3.0, 5.0, 8.0, 13.0, 21.0, 34.0, 55.0, 89.0];
    fib_style(style, &ratios, ratios.len(), 0);
    style.line_color = 0x2962_FFFF;
}

fn trend_time_defaults(style: &mut Style) {
    let ratios = [
        0.0, 0.382, 0.5, 0.618, 1.0, 1.382, 1.618, 2.0, 2.382, 2.618, 3.0, 4.236,
    ];
    fib_style(style, &ratios, 8, 0);
}

fn fan_defaults(style: &mut Style) {
    let ratios = [0.0, 0.25, 0.382, 0.5, 0.618, 0.75, 1.0];
    fib_style(style, &ratios, ratios.len(), 0x0000_000C);
}

fn arcs_defaults(style: &mut Style) {
    let ratios = [0.236, 0.382, 0.5, 0.618, 0.786, 1.0, 1.618, 2.618];
    fib_style(style, &ratios, 6, 0x0000_000C);
}

fn circles_defaults(style: &mut Style) {
    let ratios = [0.236, 0.382, 0.5, 0.618, 0.786, 1.0, 1.618, 2.618, 3.618];
    fib_style(style, &ratios, 6, 0x0000_0008);
}

fn spiral_defaults(style: &mut Style) {
    style.line_color = 0xFF98_00FF;
    style.line_width = 2.0;
}

fn wedge_defaults(style: &mut Style) {
    let ratios = [0.236, 0.382, 0.5, 0.618, 0.786, 1.0];
    fib_style(style, &ratios, ratios.len(), 0x0000_000C);
}

const fn level_tool(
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
        id: id::FIB_RETRACEMENT,
        name: "fib_retracement",
        count: Count::Exactly(2),
        screen: false,
        props: &PROPS,
        defaults,
        build: fib_retracement,
        handles: None,
        drag: None,
    },
    level_tool(
        id::FIB_TREND_EXT,
        "fib_trend_ext",
        3,
        &TREND_EXT_PROPS,
        trend_ext_defaults,
        fib_trend_ext,
    ),
    level_tool(
        id::FIB_CHANNEL,
        "fib_channel",
        3,
        &CHANNEL_PROPS,
        channel_defaults,
        fib_channel,
    ),
    level_tool(
        id::FIB_TIMEZONE,
        "fib_timezone",
        2,
        &TIME_PROPS,
        timezone_defaults,
        fib_timezone,
    ),
    level_tool(
        id::FIB_TREND_TIME,
        "fib_trend_time",
        3,
        &TIME_PROPS,
        trend_time_defaults,
        fib_trend_time,
    ),
    level_tool(
        id::FIB_SPEED_RESIST_FAN,
        "fib_speed_resist_fan",
        2,
        &FILLED_PROPS,
        fan_defaults,
        fib_speed_resist_fan,
    ),
    level_tool(
        id::FIB_SPEED_RESIST_ARCS,
        "fib_speed_resist_arcs",
        2,
        &FILLED_PROPS,
        arcs_defaults,
        fib_speed_resist_arcs,
    ),
    level_tool(
        id::FIB_CIRCLES,
        "fib_circles",
        2,
        &FILLED_PROPS,
        circles_defaults,
        fib_circles,
    ),
    level_tool(
        id::FIB_SPIRAL,
        "fib_spiral",
        2,
        &SPIRAL_PROPS,
        spiral_defaults,
        fib_spiral,
    ),
    level_tool(
        id::FIB_WEDGE,
        "fib_wedge",
        3,
        &FILLED_PROPS,
        wedge_defaults,
        fib_wedge,
    ),
];

/// The price of `ratio` between `start` and `end`: 0 at the end of the move and 1 at its
/// start, or the other way round when reversed.
pub fn level_price(start: f64, end: f64, ratio: f64, reverse: bool) -> f64 {
    if reverse {
        start + (end - start) * ratio
    } else {
        end + (start - end) * ratio
    }
}

fn fib_retracement(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let anchors = &b.shape.drawing.anchors;
    let (Some(a0), Some(a1)) = (anchors.first().copied(), anchors.get(1).copied()) else {
        return;
    };
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let plot = b.plot();
    let x0 = if style.extend_left {
        plot.x0
    } else {
        p0[0].min(p1[0])
    };
    let x1 = if style.extend_right {
        plot.x1
    } else {
        p0[0].max(p1[0])
    };
    let stroke = Stroke::solid(style.line_color, 1.0).dashed(Dash::Dashed);
    b.g.segment(p0, p1, stroke);
    let width = style.line_width as f32;
    let dash = crate::style::dash(style.line_dash);
    let alpha = style.fill_color & 0xFF;
    // Bands between neighbouring visible levels, in the colour of the upper one.
    let mut previous: Option<f32> = None;
    for level in style.levels.iter().filter(|l| l.visible) {
        let y = b
            .shape
            .y(level_price(a0.price, a1.price, level.ratio, style.reverse));
        if let Some(prev) = previous {
            if alpha != 0 && y.is_finite() && prev.is_finite() {
                let band = Rect::spanning([x0, prev], [x1, y]);
                b.g.rect(band, (level.rgba & 0xFFFF_FF00) | alpha, Stroke::NONE);
            }
        }
        previous = Some(y);
    }
    for level in style.levels.iter().filter(|l| l.visible) {
        let price = level_price(a0.price, a1.price, level.ratio, style.reverse);
        let y = b.shape.y(price);
        if !y.is_finite() {
            continue;
        }
        b.g.segment(
            [x0, y],
            [x1, y],
            Stroke {
                rgba: level.rgba,
                width,
                dash,
            },
        );
        if !style.show_labels && !style.show_price {
            continue;
        }
        let tb = TextBox {
            size: 11.0,
            color: level.rgba,
            background: 0,
            border: 0,
            pad: 2.0,
            radius: 0.0,
            align: Align::Left,
        };
        let (origin, h) = if style.extend_left {
            ([plot.x0 + 2.0, y], Align::Left)
        } else {
            ([x0 - 4.0, y], Align::Right)
        };
        let v = if style.extend_left {
            Baseline::Bottom
        } else {
            Baseline::Middle
        };
        let (labels, prices) = (style.show_labels, style.show_price);
        b.format_box(origin, h, v, tb, |out, chart, pane| {
            if labels {
                match &level.label {
                    Some(label) => out.push_str(label),
                    None => {
                        let _ = write!(out, "{}", level.ratio);
                    }
                }
            }
            if prices {
                out.push_str(if labels { " (" } else { "(" });
                chart.format_price(pane, price, out);
                out.push(')');
            }
        });
    }
}

/// Most levels a tool draws, whatever the table holds.
const MAX_LEVELS: usize = 64;

/// The visible levels of a drawing, at most [`MAX_LEVELS`].
fn visible(style: &Style) -> impl Iterator<Item = &LevelLine> {
    style.levels.iter().filter(|l| l.visible).take(MAX_LEVELS)
}

/// The dashed guide line the tools draw through their anchors.
fn guide(b: &mut Build<'_>, points: &[P]) {
    let stroke = Stroke::solid(b.style().line_color, 1.0).dashed(Dash::Dashed);
    b.g.polyline(points, false, 0, stroke);
}

/// The stroke of a level line.
fn level_stroke(style: &Style, level: &LevelLine) -> Stroke {
    Stroke {
        rgba: level.rgba,
        width: style.line_width as f32,
        dash: crate::style::dash(style.line_dash),
    }
}

/// The text box of a level label: the ratio, and the `price` when it is asked for.
fn level_label(b: &mut Build<'_>, at: (P, Align, Baseline), level: &LevelLine, price: Option<f64>) {
    let style = &b.shape.drawing.style;
    let (labels, prices) = (style.show_labels, style.show_price && price.is_some());
    if !labels && !prices {
        return;
    }
    let tb = TextBox {
        size: 11.0,
        color: level.rgba,
        background: 0,
        border: 0,
        pad: 2.0,
        radius: 0.0,
        align: Align::Left,
    };
    let price = price.unwrap_or(0.0);
    b.format_box(at.0, at.1, at.2, tb, |out, chart, pane| {
        if labels {
            match &level.label {
                Some(label) => out.push_str(label),
                None => {
                    let _ = write!(out, "{}", level.ratio);
                }
            }
        }
        if prices {
            out.push_str(if labels { " (" } else { "(" });
            chart.format_price(pane, price, out);
            out.push(')');
        }
    });
}

/// Horizontal level lines from `x0` to `x1` at `price_of(ratio)`, with bands between
/// neighbouring levels and labels, as the retracement draws them.
fn horizontal_levels(b: &mut Build<'_>, x0: f32, x1: f32, price_of: &dyn Fn(f64) -> f64) {
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let plot = b.plot();
    let alpha = style.fill_color & 0xFF;
    let mut previous: Option<f32> = None;
    for level in visible(style) {
        let y = b.shape.y(price_of(level.ratio));
        if let Some(prev) = previous {
            if alpha != 0 && y.is_finite() && prev.is_finite() {
                let band = Rect::spanning([x0, prev], [x1, y]);
                b.g.rect(band, (level.rgba & 0xFFFF_FF00) | alpha, Stroke::NONE);
            }
        }
        previous = Some(y);
    }
    for level in visible(style) {
        let price = price_of(level.ratio);
        let y = b.shape.y(price);
        if !y.is_finite() {
            continue;
        }
        b.g.segment([x0, y], [x1, y], level_stroke(style, level));
        let at = if style.extend_left {
            ([plot.x0 + 2.0, y], Align::Left, Baseline::Bottom)
        } else {
            ([x0 - 4.0, y], Align::Right, Baseline::Middle)
        };
        level_label(b, at, level, Some(price));
    }
}

/// The three anchors of the tools that take a move and a point, as data.
fn three(b: &Build<'_>) -> Option<[Anchor; 3]> {
    let anchors = &b.shape.drawing.anchors;
    Some([
        anchors.first().copied()?,
        anchors.get(1).copied()?,
        anchors.get(2).copied()?,
    ])
}

fn fib_trend_ext(b: &mut Build<'_>) {
    let (pa, pb, pc) = (b.at(0), b.at(1), b.at(2));
    let Some([a, e, c]) = three(b) else {
        return;
    };
    let style = b.style();
    let plot = b.plot();
    let x0 = if style.extend_left { plot.x0 } else { pc[0] };
    let x1 = if style.extend_right {
        plot.x1
    } else {
        pc[0] + (pb[0] - pa[0]).abs()
    };
    guide(b, &[pa, pb, pc]);
    let reach = e.price - a.price;
    horizontal_levels(b, x0, x1, &|ratio| c.price + reach * ratio);
}

/// The height, in pixels, of the point `c` above the line `a`–`b` at the same x.
fn offset_of(a: P, b: P, c: P) -> f32 {
    let run = b[0] - a[0];
    let on_line = if run.abs() < 1e-3 {
        a[1]
    } else {
        a[1] + (b[1] - a[1]) * (c[0] - a[0]) / run
    };
    c[1] - on_line
}

fn fib_channel(b: &mut Build<'_>) {
    let (pa, pb, pc) = (b.at(0), b.at(1), b.at(2));
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let plot = b.plot();
    let height = offset_of(pa, pb, pc);
    let (left, right) = (style.extend_left, style.extend_right);
    let line = |ratio: f64| {
        let shift = height * ratio as f32;
        geom::extend(
            [pa[0], pa[1] + shift],
            [pb[0], pb[1] + shift],
            left,
            right,
            plot,
        )
    };
    let alpha = style.fill_color & 0xFF;
    let mut previous: Option<(P, P)> = None;
    for level in visible(style) {
        let now = line(level.ratio);
        if let Some(prev) = previous {
            if alpha != 0 {
                let band = [prev.0, prev.1, now.1, now.0];
                b.g.polyline(
                    &band,
                    true,
                    (level.rgba & 0xFFFF_FF00) | alpha,
                    Stroke::NONE,
                );
            }
        }
        previous = Some(now);
    }
    for level in visible(style) {
        let (p, q) = line(level.ratio);
        b.g.segment(p, q, level_stroke(style, level));
        let at = if left {
            ([p[0] + 2.0, p[1]], Align::Left, Baseline::Bottom)
        } else {
            ([p[0] - 4.0, p[1]], Align::Right, Baseline::Middle)
        };
        level_label(b, at, level, None);
    }
}

/// Vertical lines across the plot at `x_of(ratio)`, with labels at the bottom. Lines
/// outside the plot are skipped.
fn vertical_levels(b: &mut Build<'_>, x_of: &dyn Fn(f64) -> f32) {
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let plot = b.plot();
    for level in visible(style) {
        let x = x_of(level.ratio);
        if !x.is_finite() || x < plot.x0 - 1.0 || x > plot.x1 + 1.0 {
            continue;
        }
        b.g.segment([x, plot.y0], [x, plot.y1], level_stroke(style, level));
        level_label(
            b,
            ([x + 2.0, plot.y1 - 2.0], Align::Left, Baseline::Bottom),
            level,
            None,
        );
    }
}

fn fib_timezone(b: &mut Build<'_>) {
    let (pa, pb) = (b.at(0), b.at(1));
    guide(b, &[pa, pb]);
    let run = pb[0] - pa[0];
    vertical_levels(b, &|ratio| pa[0] + ratio as f32 * run);
}

fn fib_trend_time(b: &mut Build<'_>) {
    let (pa, pb, pc) = (b.at(0), b.at(1), b.at(2));
    guide(b, &[pa, pb, pc]);
    let run = pb[0] - pa[0];
    vertical_levels(b, &|ratio| pc[0] + ratio as f32 * run);
}

fn fib_speed_resist_fan(b: &mut Build<'_>) {
    let (pa, pb) = (b.at(0), b.at(1));
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let plot = b.plot();
    let alpha = style.fill_color & 0xFF;
    let price_end = |r: f64| [pb[0], pa[1] + r as f32 * (pb[1] - pa[1])];
    let time_end = |r: f64| [pa[0] + r as f32 * (pb[0] - pa[0]), pb[1]];
    // Fills between neighbouring rays, of both fans, up to the box.
    if alpha != 0 {
        let mut previous: Option<f64> = None;
        for level in visible(style) {
            if let Some(prev) = previous {
                let fill = (level.rgba & 0xFFFF_FF00) | alpha;
                b.g.polyline(
                    &[pa, price_end(prev), price_end(level.ratio)],
                    true,
                    fill,
                    Stroke::NONE,
                );
                b.g.polyline(
                    &[pa, time_end(prev), time_end(level.ratio)],
                    true,
                    fill,
                    Stroke::NONE,
                );
            }
            previous = Some(level.ratio);
        }
    }
    let dashed = Stroke::solid(style.line_color, 1.0).dashed(Dash::Dashed);
    b.g.rect(Rect::spanning(pa, pb), 0, dashed);
    let right = pb[0] >= pa[0];
    let below = pb[1] >= pa[1];
    for level in visible(style) {
        let stroke = level_stroke(style, level);
        let end = price_end(level.ratio);
        let (p, q) = geom::extend(pa, end, false, true, plot);
        b.g.segment(p, q, stroke);
        let at = if right {
            ([end[0] + 4.0, end[1]], Align::Left, Baseline::Middle)
        } else {
            ([end[0] - 4.0, end[1]], Align::Right, Baseline::Middle)
        };
        level_label(b, at, level, None);
        // The time fan's ray to the corner is the price fan's: draw it once.
        if level.ratio == 1.0 {
            continue;
        }
        let end = time_end(level.ratio);
        let (p, q) = geom::extend(pa, end, false, true, plot);
        b.g.segment(p, q, stroke);
        let at = if below {
            ([end[0], end[1] + 3.0], Align::Center, Baseline::Top)
        } else {
            ([end[0], end[1] - 3.0], Align::Center, Baseline::Bottom)
        };
        level_label(b, at, level, None);
    }
}

/// A half circle of radius `r` around `c`, on the side of `down`: its two ends and the
/// point halfway.
fn half_circle(c: P, r: f32, down: bool) -> [P; 3] {
    let apex = if down { c[1] + r } else { c[1] - r };
    [[c[0] - r, c[1]], [c[0], apex], [c[0] + r, c[1]]]
}

fn fib_speed_resist_arcs(b: &mut Build<'_>) {
    let (pa, pb) = (b.at(0), b.at(1));
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let size = geom::distance(pa, pb);
    let down = pb[1] >= pa[1];
    guide(b, &[pa, pb]);
    let alpha = style.fill_color & 0xFF;
    let mut previous: Option<f32> = None;
    for level in visible(style) {
        let r = size * level.ratio as f32;
        if let Some(prev) = previous {
            if alpha != 0 && prev > 0.5 && r.is_finite() {
                let (o, i) = (half_circle(pa, r, down), half_circle(pa, prev, down));
                b.g.begin();
                b.g.move_to(o[0]);
                geom::arc_through(b.g, o[0], o[1], o[2]);
                b.g.line_to(i[2]);
                geom::arc_through(b.g, i[2], i[1], i[0]);
                b.g.close();
                b.g.end((level.rgba & 0xFFFF_FF00) | alpha, Stroke::NONE);
            }
        }
        previous = Some(r);
    }
    for level in visible(style) {
        let r = size * level.ratio as f32;
        if !(r > 0.5 && r.is_finite()) {
            continue;
        }
        let h = half_circle(pa, r, down);
        b.g.begin();
        b.g.move_to(h[0]);
        geom::arc_through(b.g, h[0], h[1], h[2]);
        b.g.end(0, level_stroke(style, level));
        let at = if down {
            ([h[1][0], h[1][1] + 2.0], Align::Center, Baseline::Top)
        } else {
            ([h[1][0], h[1][1] - 2.0], Align::Center, Baseline::Bottom)
        };
        level_label(b, at, level, None);
    }
}

fn fib_circles(b: &mut Build<'_>) {
    let (pa, pb) = (b.at(0), b.at(1));
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let size = geom::distance(pa, pb);
    guide(b, &[pa, pb]);
    let alpha = style.fill_color & 0xFF;
    for level in visible(style) {
        let r = size * level.ratio as f32;
        if !(r > 0.5 && r.is_finite()) {
            continue;
        }
        let fill = if alpha == 0 {
            0
        } else {
            (level.rgba & 0xFFFF_FF00) | alpha
        };
        b.g.ellipse(pa, [r, 0.0], [0.0, r], fill, level_stroke(style, level));
        level_label(
            b,
            ([pa[0], pa[1] - r - 2.0], Align::Center, Baseline::Bottom),
            level,
            None,
        );
    }
}

/// Quarter turns of the spiral that bring `from` to `to`, rounded up and kept to 40.
fn quarters_between(from: f64, to: f64) -> u32 {
    if !(from > 0.0 && to > from) {
        return 0;
    }
    let turns = libm::ceil(libm::log(to / from) / libm::log(geom::GOLDEN));
    turns.clamped(0.0, 40.0) as u32
}

fn fib_spiral(b: &mut Build<'_>) {
    let (pa, pb) = (b.at(0), b.at(1));
    let plot = b.plot();
    guide(b, &[pa, pb]);
    let r0 = f64::from(geom::distance(pa, pb));
    // In to under a pixel, out to farther than every corner of the plot.
    let quarters_in = quarters_between(0.5, r0);
    let corners = [
        [plot.x0, plot.y0],
        [plot.x1, plot.y0],
        [plot.x1, plot.y1],
        [plot.x0, plot.y1],
    ];
    let far = corners
        .iter()
        .map(|c| geom::distance(pa, *c))
        .fold(0.0f32, f32::max);
    let quarters_out = quarters_between(r0, f64::from(far));
    b.g.begin();
    geom::spiral(b.g, pa, pb, quarters_in, quarters_out);
    b.g.end(0, b.shape.stroke());
}

/// The three points that make the arc of radius `r` around `apex` between the directions
/// of `b` and `c`, through the direction halfway between them.
fn wedge_arc(apex: P, b: P, c: P, r: f32) -> [P; 3] {
    let angle = |p: P| libm::atan2(f64::from(p[1] - apex[1]), f64::from(p[0] - apex[0]));
    let (ab, ac) = (angle(b), angle(c));
    let tau = 2.0 * core::f64::consts::PI;
    let mut turn = (ac - ab).rem_euclid(tau);
    if turn > core::f64::consts::PI {
        turn -= tau;
    }
    let at = |a: f64| {
        [
            apex[0] + r * libm::cos(a) as f32,
            apex[1] + r * libm::sin(a) as f32,
        ]
    };
    [at(ab), at(ab + turn / 2.0), at(ab + turn)]
}

fn fib_wedge(b: &mut Build<'_>) {
    let (pa, pb, pc) = (b.at(0), b.at(1), b.at(2));
    let drawing = b.shape.drawing;
    let style = &drawing.style;
    let plot = b.plot();
    let size = geom::distance(pa, pb);
    let alpha = style.fill_color & 0xFF;
    let mut previous: Option<[P; 3]> = None;
    for level in visible(style) {
        let r = size * level.ratio as f32;
        if !(r > 0.5 && r.is_finite()) {
            continue;
        }
        let outer = wedge_arc(pa, pb, pc, r);
        if let Some(inner) = previous {
            if alpha != 0 {
                b.g.begin();
                b.g.move_to(outer[0]);
                geom::arc_through(b.g, outer[0], outer[1], outer[2]);
                b.g.line_to(inner[2]);
                geom::arc_through(b.g, inner[2], inner[1], inner[0]);
                b.g.close();
                b.g.end((level.rgba & 0xFFFF_FF00) | alpha, Stroke::NONE);
            }
        }
        previous = Some(outer);
    }
    let sides = Stroke::solid(style.line_color, style.line_width as f32)
        .dashed(crate::style::dash(style.line_dash));
    for end in [pb, pc] {
        let (p, q) = geom::extend(pa, end, false, true, plot);
        b.g.segment(p, q, sides);
    }
    for level in visible(style) {
        let r = size * level.ratio as f32;
        if !(r > 0.5 && r.is_finite()) {
            continue;
        }
        let arc = wedge_arc(pa, pb, pc, r);
        b.g.begin();
        b.g.move_to(arc[0]);
        geom::arc_through(b.g, arc[0], arc[1], arc[2]);
        b.g.end(0, level_stroke(style, level));
        level_label(b, (arc[1], Align::Center, Baseline::Middle), level, None);
    }
}
