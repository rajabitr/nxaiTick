//! Measuring and projecting: price and date ranges, forecast, projection, and the tools
//! that read bars: bars pattern, ghost feed and the fixed range volume profile.

use core::fmt::Write as _;

use nxt_protocol::{Align, Anchor, Baseline, Clamp, Dash, PropKey};

use super::{id, write_change, write_span, Build, Count, TextBox, Tool};
use crate::geom::{Rect, Stroke};
use crate::model::Chart;
use crate::style::Style;

const RANGE: [PropKey; 4] = [
    PropKey::LineColor,
    PropKey::FillColor,
    PropKey::TextColor,
    PropKey::FontSize,
];

const FORECAST: [PropKey; 5] = [
    PropKey::LineColor,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::TargetColor,
    PropKey::StopColor,
];

const PROJECTION: [PropKey; 6] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::TextColor,
    PropKey::FontSize,
];

const CANDLES: [PropKey; 3] = [PropKey::LineColor, PropKey::TargetColor, PropKey::StopColor];

const PROFILE: [PropKey; 4] = [
    PropKey::LineColor,
    PropKey::FillColor,
    PropKey::BackgroundColor,
    PropKey::BorderColor,
];

/// Rows of the volume profile.
const ROWS: usize = 24;
/// The most bars a bars pattern copies.
const MAX_COPIED: usize = 500;
/// The most candles a ghost feed makes.
const MAX_GHOSTS: i64 = 1000;
/// Bars before the first anchor that set the size of the ghost wicks.
const WICK_BARS: usize = 50;

fn range_defaults(style: &mut Style) {
    style.line_color = 0x2962_FFFF;
    style.fill_color = 0x2962_FF26;
    style.text_color = 0xFFFF_FFFF;
    style.font_size = 12.0;
}

fn forecast_defaults(style: &mut Style) {
    style.line_color = 0x2962_FFFF;
    style.text_color = 0xFFFF_FFFF;
    style.font_size = 12.0;
    style.target_color = 0x0898_81FF;
    style.stop_color = 0xF236_45FF;
}

fn projection_defaults(style: &mut Style) {
    style.line_color = 0x2962_FFFF;
    style.line_width = 1.0;
    style.fill_color = 0x2962_FF1F;
    style.text_color = 0xFFFF_FFFF;
    style.font_size = 12.0;
}

fn candle_defaults(style: &mut Style) {
    style.line_color = 0x787B_86FF;
    style.target_color = 0x0898_81B3;
    style.stop_color = 0xF236_45B3;
}

fn profile_defaults(style: &mut Style) {
    style.line_color = 0xFF98_00FF;
    style.fill_color = 0x787B_8680;
    style.background_color = 0x2962_FFB3;
    style.border_color = 0x787B_86FF;
}

pub(super) static TOOLS: &[Tool] = &[
    Tool {
        id: id::PRICE_RANGE,
        name: "price_range",
        count: Count::Exactly(2),
        screen: false,
        props: &RANGE,
        defaults: range_defaults,
        build: price_range,
        handles: None,
        drag: None,
    },
    Tool {
        id: id::DATE_RANGE,
        name: "date_range",
        count: Count::Exactly(2),
        screen: false,
        props: &RANGE,
        defaults: range_defaults,
        build: date_range,
        handles: None,
        drag: None,
    },
    Tool {
        id: id::DATE_AND_PRICE_RANGE,
        name: "date_and_price_range",
        count: Count::Exactly(2),
        screen: false,
        props: &RANGE,
        defaults: range_defaults,
        build: date_and_price_range,
        handles: None,
        drag: None,
    },
    Tool {
        id: id::FORECAST,
        name: "forecast",
        count: Count::Exactly(2),
        screen: false,
        props: &FORECAST,
        defaults: forecast_defaults,
        build: forecast,
        handles: None,
        drag: None,
    },
    Tool {
        id: id::PROJECTION,
        name: "projection",
        count: Count::Exactly(3),
        screen: false,
        props: &PROJECTION,
        defaults: projection_defaults,
        build: projection,
        handles: None,
        drag: None,
    },
    Tool {
        id: id::BARS_PATTERN,
        name: "bars_pattern",
        count: Count::Exactly(2),
        screen: false,
        props: &CANDLES,
        defaults: candle_defaults,
        build: bars_pattern,
        handles: None,
        drag: None,
    },
    Tool {
        id: id::GHOST_FEED,
        name: "ghost_feed",
        count: Count::AtLeast(2),
        screen: false,
        props: &CANDLES,
        defaults: candle_defaults,
        build: ghost_feed,
        handles: None,
        drag: None,
    },
    Tool {
        id: id::FIXED_RANGE_VOLUME_PROFILE,
        name: "fixed_range_volume_profile",
        count: Count::Exactly(2),
        screen: false,
        props: &PROFILE,
        defaults: profile_defaults,
        build: volume_profile,
        handles: None,
        drag: None,
    },
];

/// The first two anchors.
fn ends(b: &Build<'_>) -> Option<(Anchor, Anchor)> {
    let anchors = &b.shape.drawing.anchors;
    Some((anchors.first().copied()?, anchors.get(1).copied()?))
}

/// The box of the labels: `color` behind the text of the drawing.
fn label_box(b: &Build<'_>, color: u32) -> TextBox {
    let style = b.style();
    TextBox {
        size: style.font_size as f32,
        color: style.text_color,
        background: color | 0xFF,
        border: 0,
        pad: 5.0,
        radius: 4.0,
        align: Align::Center,
    }
}

/// Writes a volume as `Vol 12.3K`.
fn write_volume(out: &mut String, volume: f64) {
    out.push_str("Vol ");
    let _ = if volume >= 1e9 {
        write!(out, "{:.1}B", volume / 1e9)
    } else if volume >= 1e6 {
        write!(out, "{:.1}M", volume / 1e6)
    } else if volume >= 1e3 {
        write!(out, "{:.1}K", volume / 1e3)
    } else {
        write!(out, "{volume:.0}")
    };
}

/// The total volume of the bars from time `a` to time `b`, either way round.
fn volume_between(chart: &dyn Chart, a: i64, b: i64) -> f64 {
    let mut total = 0.0;
    chart.bars(a.min(b), a.max(b), &mut |_, _, volume| total += volume);
    total
}

/// The number of bars from `a` to `b`, rounded.
fn bars_between(chart: &dyn Chart, a: i64, b: i64) -> i64 {
    libm::round(chart.index(b) - chart.index(a)) as i64
}

/// The band between two prices across the two times, with an arrow and the change.
fn price_range(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let Some((a0, a1)) = ends(b) else { return };
    let style = b.style();
    let (fill, line) = (style.fill_color, style.line_color);
    let r = Rect::spanning(p0, p1);
    b.g.rect(r, fill, Stroke::solid(line, 1.0));
    let cx = r.center()[0];
    b.g.segment([cx, p0[1]], [cx, p1[1]], Stroke::solid(line, 1.0));
    b.g.arrow_head([cx, p0[1]], [cx, p1[1]], 8.0, line);
    let tb = label_box(b, line);
    let (at, v) = if p1[1] <= p0[1] {
        ([cx, r.y0 - 4.0], Baseline::Bottom)
    } else {
        ([cx, r.y1 + 4.0], Baseline::Top)
    };
    b.format_box(at, Align::Center, v, tb, |out, chart, pane| {
        write_change(out, chart, pane, a0.price, a1.price);
    });
}

/// The band between two times over the whole plot, with an arrow across and the bars,
/// the span and the volume.
fn date_range(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let Some((a0, a1)) = ends(b) else { return };
    let style = b.style();
    let (fill, line) = (style.fill_color, style.line_color);
    let plot = b.plot();
    let (x0, x1) = (p0[0].min(p1[0]), p0[0].max(p1[0]));
    b.g.rect(
        Rect {
            x0,
            y0: plot.y0,
            x1,
            y1: plot.y1,
        },
        fill,
        Stroke::NONE,
    );
    let stroke = Stroke::solid(line, 1.0);
    b.g.segment([x0, plot.y0], [x0, plot.y1], stroke);
    b.g.segment([x1, plot.y0], [x1, plot.y1], stroke);
    let y = (p0[1] + p1[1]) / 2.0;
    b.g.segment([p0[0], y], [p1[0], y], stroke);
    b.g.arrow_head([p0[0], y], [p1[0], y], 8.0, line);
    let bars = bars_between(b.shape.chart, a0.time_ms, a1.time_ms);
    let volume = volume_between(b.shape.chart, a0.time_ms, a1.time_ms);
    let tb = label_box(b, line);
    b.format_box(
        [(x0 + x1) / 2.0, y - 4.0],
        Align::Center,
        Baseline::Bottom,
        tb,
        |out, _, _| {
            let _ = write!(out, "{bars} bars, ");
            write_span(out, a1.time_ms.saturating_sub(a0.time_ms));
            out.push('\n');
            write_volume(out, volume);
        },
    );
}

/// Both ranges at once: the box, both arrows, and the change, bars, span and volume.
fn date_and_price_range(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let Some((a0, a1)) = ends(b) else { return };
    let style = b.style();
    let (fill, line) = (style.fill_color, style.line_color);
    let r = Rect::spanning(p0, p1);
    let stroke = Stroke::solid(line, 1.0);
    b.g.rect(r, fill, stroke);
    let [cx, cy] = r.center();
    b.g.segment([cx, p0[1]], [cx, p1[1]], stroke);
    b.g.arrow_head([cx, p0[1]], [cx, p1[1]], 8.0, line);
    b.g.segment([p0[0], cy], [p1[0], cy], stroke);
    b.g.arrow_head([p0[0], cy], [p1[0], cy], 8.0, line);
    let bars = bars_between(b.shape.chart, a0.time_ms, a1.time_ms);
    let volume = volume_between(b.shape.chart, a0.time_ms, a1.time_ms);
    let tb = label_box(b, line);
    let (at, v) = if p1[1] <= p0[1] {
        ([cx, r.y0 - 4.0], Baseline::Bottom)
    } else {
        ([cx, r.y1 + 4.0], Baseline::Top)
    };
    b.format_box(at, Align::Center, v, tb, |out, chart, pane| {
        write_change(out, chart, pane, a0.price, a1.price);
        let _ = write!(out, "\n{bars} bars, ");
        write_span(out, a1.time_ms.saturating_sub(a0.time_ms));
        out.push('\n');
        write_volume(out, volume);
    });
}

/// How a forecast came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Hit,
    Missed,
    Pending,
}

/// Reads the bars after `source`'s time: `Hit` when a bar up to `target`'s time reached
/// the target price (its high when the target is above the source, else its low),
/// `Missed` when the last bar is past the target's time and none did, else `Pending`.
fn forecast_outcome(chart: &dyn Chart, source: Anchor, target: Anchor) -> Outcome {
    let up = target.price >= source.price;
    let (mut hit, mut last) = (false, i64::MIN);
    chart.bars(
        source.time_ms.saturating_add(1),
        target.time_ms,
        &mut |_, ohlc, _| {
            hit |= if up {
                ohlc[1] >= target.price
            } else {
                ohlc[2] <= target.price
            };
        },
    );
    chart.bars_before(i64::MAX, 1, &mut |time, _, _| last = time);
    if hit {
        Outcome::Hit
    } else if last > target.time_ms {
        Outcome::Missed
    } else {
        Outcome::Pending
    }
}

/// A line from the source to the target with an arrow head; at the target, the change,
/// the span and whether the bars reached it.
fn forecast(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let Some((a0, a1)) = ends(b) else { return };
    let style = b.style();
    let (line, target_color, stop_color) = (style.line_color, style.target_color, style.stop_color);
    b.g.segment(p0, p1, Stroke::solid(line, 2.0));
    b.g.arrow_head(p0, p1, 10.0, line);
    let outcome = forecast_outcome(b.shape.chart, a0, a1);
    let (word, color) = match outcome {
        Outcome::Hit => ("Hit", target_color),
        Outcome::Missed => ("Missed", stop_color),
        Outcome::Pending => ("Pending", line),
    };
    let tb = label_box(b, color);
    b.format_box(
        [p1[0] + 6.0, p1[1]],
        Align::Left,
        Baseline::Middle,
        tb,
        |out, chart, pane| {
            write_change(out, chart, pane, a0.price, a1.price);
            out.push('\n');
            write_span(out, a1.time_ms.saturating_sub(a0.time_ms));
            out.push('\n');
            out.push_str(word);
        },
    );
}

/// The triangle A, B, C and the leg C to D that repeats A to B from C.
fn projection(b: &mut Build<'_>) {
    let (pa, pb, pc) = (b.at(0), b.at(1), b.at(2));
    let anchors = &b.shape.drawing.anchors;
    let (Some(a), Some(bb), Some(c)) = (
        anchors.first().copied(),
        anchors.get(1).copied(),
        anchors.get(2).copied(),
    ) else {
        return;
    };
    let style = b.style();
    let (line, fill) = (style.line_color, style.fill_color);
    let stroke = b.stroke();
    b.g.polyline(&[pa, pb, pc], true, fill, stroke);
    let d = Anchor {
        time_ms: c
            .time_ms
            .saturating_add(bb.time_ms.saturating_sub(a.time_ms)),
        price: c.price + (bb.price - a.price),
    };
    let pd = [b.shape.chart.x(d.time_ms), b.shape.y(d.price)];
    b.g.segment(pc, pd, stroke.dashed(Dash::Dashed));
    b.g.arrow_head(pc, pd, 9.0, line);
    let tb = label_box(b, line);
    let mid = [(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0];
    b.format_box(
        mid,
        Align::Center,
        Baseline::Bottom,
        tb,
        |out, chart, pane| {
            write_change(out, chart, pane, a.price, bb.price);
        },
    );
    b.format_box(
        [pd[0] + 6.0, pd[1]],
        Align::Left,
        Baseline::Middle,
        tb,
        |out, chart, pane| write_change(out, chart, pane, c.price, d.price),
    );
}

/// One candle: wick from `high` to `low` at `x`, body from `open` to `close`.
#[allow(clippy::too_many_arguments)]
fn candle(b: &mut Build<'_>, x: f32, half: f32, ohlc: [f64; 4], up: u32, down: u32, line: u32) {
    let [open, high, low, close] = ohlc;
    let wick = Stroke::solid(line, 1.0);
    let (y_high, y_low) = (b.shape.y(high), b.shape.y(low));
    b.g.segment([x, y_high], [x, y_low], wick);
    let body = Rect::spanning([x - half, b.shape.y(open)], [x + half, b.shape.y(close)]);
    b.g.rect(body, if close >= open { up } else { down }, wick);
}

/// The half width of a candle when bars are `spacing` pixels apart.
fn half_width(spacing: f32) -> f32 {
    if spacing.is_finite() {
        (spacing.abs() * 0.35).clamped(0.5, 20.0)
    } else {
        3.0
    }
}

/// Copies the bars from A's time to B's time and draws them from B on, shifted in price
/// so that the first copied bar opens at B's price. The copy follows its source: dragging
/// the body moves both anchors.
fn bars_pattern(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let Some((a0, a1)) = ends(b) else { return };
    let style = b.style();
    let (up, down, line) = (style.target_color, style.stop_color, style.line_color);
    b.g.segment(p0, p1, Stroke::solid(line, 1.0).dashed(Dash::Dashed));
    let chart = b.shape.chart;
    let span = chart.index(a1.time_ms) - chart.index(a0.time_ms);
    let spacing = if span.abs() > 1e-9 {
        ((p1[0] - p0[0]) as f64 / span) as f32
    } else {
        6.0
    };
    let half = half_width(spacing);
    let mut shift: Option<f64> = None;
    let mut copied = 0usize;
    chart.bars(a0.time_ms, a1.time_ms, &mut |time, ohlc, _| {
        if copied >= MAX_COPIED {
            return;
        }
        copied += 1;
        let shift = *shift.get_or_insert(a1.price - ohlc[0]);
        let x = p1[0] + (chart.x(time) - p0[0]);
        let moved = [
            ohlc[0] + shift,
            ohlc[1] + shift,
            ohlc[2] + shift,
            ohlc[3] + shift,
        ];
        candle(b, x, half, moved, up, down, line);
    });
}

/// Synthetic candles that follow the path of the anchors, one per bar position from the
/// first anchor to the last. Each opens at the previous close and closes on the path; the
/// wicks reach a fixed share of the mean range of the bars before the path, or of the
/// path's price span when there are none. No randomness: the same path, the same candles.
fn ghost_feed(b: &mut Build<'_>) {
    let chart = b.shape.chart;
    let anchors = &b.shape.drawing.anchors;
    let n = anchors.len().min(b.shape.px.len());
    let (Some(first), Some(last)) = (anchors.first().copied(), anchors.get(n.wrapping_sub(1)))
    else {
        return;
    };
    let style = b.style();
    let (up, down, line) = (style.target_color, style.stop_color, style.line_color);
    b.g.polyline(
        b.shape.px,
        false,
        0,
        Stroke::solid(line, 1.0).dashed(Dash::Dotted),
    );
    let (i_first, i_last) = (chart.index(first.time_ms), chart.index(last.time_ms));
    let from = libm::ceil(i_first.min(i_last)) as i64;
    let to = libm::floor(i_first.max(i_last)) as i64;
    if to < from || n < 2 {
        return;
    }
    // The size of the wicks: the mean range of the bars before the first anchor.
    let (mut sum, mut seen) = (0.0f64, 0usize);
    chart.bars_before(first.time_ms, WICK_BARS, &mut |_, ohlc, _| {
        sum += ohlc[1] - ohlc[2];
        seen += 1;
    });
    let mut reference = if seen == 0 {
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for a in anchors.iter().take(n) {
            low = low.min(a.price);
            high = high.max(a.price);
        }
        (high - low) * 0.2
    } else {
        sum / seen as f64
    };
    if !reference.is_finite() || reference < 0.0 {
        reference = 0.0;
    }
    let wick = reference * 0.25;
    // Pixels and price of the path at bar position `p`.
    let px = b.shape.px;
    let at = |p: f64| -> (f32, f64) {
        for j in 0..n.saturating_sub(1) {
            let (Some(a0), Some(a1), Some(q0), Some(q1)) =
                (anchors.get(j), anchors.get(j + 1), px.get(j), px.get(j + 1))
            else {
                break;
            };
            let (i0, i1) = (chart.index(a0.time_ms), chart.index(a1.time_ms));
            if p >= i0.min(i1) - 1e-9 && p <= i0.max(i1) + 1e-9 {
                let t = if (i1 - i0).abs() < 1e-9 {
                    0.0
                } else {
                    (p - i0) / (i1 - i0)
                };
                return (
                    q0[0] + (q1[0] - q0[0]) * t as f32,
                    a0.price + (a1.price - a0.price) * t,
                );
            }
        }
        (px.last().map_or(0.0, |q| q[0]), last.price)
    };
    let spacing = if (i_last - i_first).abs() > 1e-9 {
        let (x0, x1) = (
            px.first().map_or(0.0, |q| q[0]),
            px.get(n - 1).map_or(0.0, |q| q[0]),
        );
        ((x1 - x0) as f64 / (i_last - i_first)) as f32
    } else {
        6.0
    };
    let half = half_width(spacing);
    let mut open = first.price;
    for p in from..(from + MAX_GHOSTS).min(to + 1) {
        let (x, close) = at(p as f64);
        let high = open.max(close) + wick;
        let low = open.min(close) - wick;
        candle(b, x, half, [open, high, low, close], up, down, line);
        open = close;
    }
}

/// The volume of the bars from A's time to B's time over 24 price rows, as horizontal
/// bars from A to the right (the longest 30% of the width), the point of control as a
/// line, and the value area (70% of the volume around it) in another color.
fn volume_profile(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let Some((a0, a1)) = ends(b) else { return };
    let style = b.style();
    let (line, fill, area, border) = (
        style.line_color,
        style.fill_color,
        style.background_color,
        style.border_color,
    );
    let chart = b.shape.chart;
    let (t0, t1) = (a0.time_ms.min(a1.time_ms), a0.time_ms.max(a1.time_ms));
    let (x0, x1) = (p0[0].min(p1[0]), p0[0].max(p1[0]));
    let profile = Profile::read(chart, t0, t1);
    let Some(profile) = profile else {
        b.g.rect(Rect::spanning(p0, p1), 0, Stroke::solid(border, 1.0));
        return;
    };
    let longest = (x1 - x0) * 0.3;
    let (poc, value_low, value_high) = profile.value_area(0.7);
    let max = profile.rows.get(poc).copied().unwrap_or(0.0);
    for (i, volume) in profile.rows.iter().enumerate() {
        if *volume <= 0.0 || max <= 0.0 {
            continue;
        }
        let y_top = b.shape.y(profile.low + profile.step * (i + 1) as f64);
        let y_bottom = b.shape.y(profile.low + profile.step * i as f64);
        let w = longest * (*volume / max) as f32;
        let color = if (value_low..=value_high).contains(&i) {
            area
        } else {
            fill
        };
        b.g.rect(
            Rect::spanning([x0, y_top], [x0 + w, y_bottom]),
            color,
            Stroke::NONE,
        );
    }
    let y_poc = b.shape.y(profile.low + profile.step * (poc as f64 + 0.5));
    b.g.segment([x0, y_poc], [x1, y_poc], Stroke::solid(line, 1.0));
    let (y_high, y_low) = (b.shape.y(profile.high), b.shape.y(profile.low));
    b.g.rect(
        Rect::spanning([x0, y_high], [x1, y_low]),
        0,
        Stroke::solid(border, 1.0),
    );
}

/// The volume of a range of bars by price row.
#[derive(Debug, Clone, PartialEq)]
struct Profile {
    low: f64,
    high: f64,
    step: f64,
    rows: [f64; ROWS],
}

impl Profile {
    /// Reads the bars from `from` to `to`; `None` when there are none or they span no
    /// price.
    fn read(chart: &dyn Chart, from: i64, to: i64) -> Option<Self> {
        let (mut low, mut high, mut count) = (f64::MAX, f64::MIN, 0usize);
        chart.bars(from, to, &mut |_, ohlc, _| {
            low = low.min(ohlc[2]);
            high = high.max(ohlc[1]);
            count += 1;
        });
        if count == 0 || !low.is_finite() || !high.is_finite() || high <= low {
            return None;
        }
        let step = (high - low) / ROWS as f64;
        let mut rows = [0.0f64; ROWS];
        chart.bars(from, to, &mut |_, ohlc, volume| {
            let (bar_low, bar_high) = (ohlc[2].min(ohlc[1]), ohlc[1].max(ohlc[2]));
            let row_of = |price: f64| (((price - low) / step) as usize).min(ROWS - 1);
            let (first, last) = (row_of(bar_low), row_of(bar_high));
            if bar_high <= bar_low {
                rows[first] += volume;
                return;
            }
            for (i, row) in rows.iter_mut().enumerate().take(last + 1).skip(first) {
                let (r_low, r_high) = (low + step * i as f64, low + step * (i + 1) as f64);
                let overlap = (bar_high.min(r_high) - bar_low.max(r_low)).max(0.0);
                *row += volume * overlap / (bar_high - bar_low);
            }
        });
        Some(Self {
            low,
            high,
            step,
            rows,
        })
    }

    /// The row with the most volume (the first of equals).
    fn point_of_control(&self) -> usize {
        let mut best = 0;
        for (i, volume) in self.rows.iter().enumerate() {
            if *volume > self.rows.get(best).copied().unwrap_or(0.0) {
                best = i;
            }
        }
        best
    }

    /// The point of control and the first and last row of the rows holding `share` of the
    /// volume, grown from the point of control toward the fuller neighbour.
    fn value_area(&self, share: f64) -> (usize, usize, usize) {
        let poc = self.point_of_control();
        let total: f64 = self.rows.iter().sum();
        let (mut low, mut high) = (poc, poc);
        let mut sum = self.rows.get(poc).copied().unwrap_or(0.0);
        for _ in 0..ROWS {
            if sum >= total * share {
                break;
            }
            let below = low.checked_sub(1).and_then(|i| self.rows.get(i)).copied();
            let above = self.rows.get(high + 1).copied();
            match (below, above) {
                (Some(d), Some(u)) if d >= u => {
                    low -= 1;
                    sum += d;
                }
                (_, Some(u)) => {
                    high += 1;
                    sum += u;
                }
                (Some(d), None) => {
                    low -= 1;
                    sum += d;
                }
                (None, None) => break,
            }
        }
        (poc, low, high)
    }
}
