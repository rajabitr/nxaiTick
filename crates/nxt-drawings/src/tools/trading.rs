//! Trading: long and short positions and the measure tool.

use core::fmt::Write as _;

use nxt_protocol::{Align, Anchor, Baseline, Clamp, PropKey};

use super::{id, write_change, write_span, Build, Count, Shape, TextBox, Tool};
use crate::geom::{Rect, Stroke, P};
use crate::model::{Chart, Drawing};
use crate::style::Style;

const POSITION: [PropKey; 7] = [
    PropKey::LineColor,
    PropKey::TargetColor,
    PropKey::StopColor,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::ShowStats,
    PropKey::StopRatio,
];

const MEASURE: [PropKey; 4] = [
    PropKey::LineColor,
    PropKey::FillColor,
    PropKey::TextColor,
    PropKey::FontSize,
];

fn position_defaults(style: &mut Style) {
    style.line_color = 0x787B_86FF;
    style.text_color = 0xFFFF_FFFF;
    style.font_size = 12.0;
}

fn measure_defaults(style: &mut Style) {
    style.fill_color = 0x2962_FF26;
    style.text_color = 0xFFFF_FFFF;
    style.font_size = 12.0;
}

pub(super) static TOOLS: &[Tool] = &[
    Tool {
        id: id::LONG_POSITION,
        name: "long_position",
        count: Count::Exactly(2),
        screen: false,
        props: &POSITION,
        defaults: position_defaults,
        build: position,
        handles: Some(position_handles),
        drag: Some(position_drag),
    },
    Tool {
        id: id::SHORT_POSITION,
        name: "short_position",
        count: Count::Exactly(2),
        screen: false,
        props: &POSITION,
        defaults: position_defaults,
        build: position,
        handles: Some(position_handles),
        drag: Some(position_drag),
    },
    Tool {
        id: id::MEASURE,
        name: "measure",
        count: Count::Exactly(2),
        screen: false,
        props: &MEASURE,
        defaults: measure_defaults,
        build: measure,
        handles: None,
        drag: None,
    },
];

/// The stop price of a position.
pub fn stop_price(entry: f64, target: f64, ratio: f64) -> f64 {
    entry - (target - entry) * ratio
}

/// Left and right x, and the entry, target and stop y.
fn position_frame(s: &Shape<'_>) -> Option<(f32, f32, f32, f32, f32, [f64; 3])> {
    let anchors = &s.drawing.anchors;
    let (entry, target) = (anchors.first()?, anchors.get(1)?);
    let stop = stop_price(entry.price, target.price, s.style().stop_ratio);
    let (x0, x1) = (s.at(0)[0], s.at(1)[0]);
    let (x0, x1) = (x0.min(x1), x0.max(x1).max(x0.min(x1) + 1.0));
    Some((
        x0,
        x1,
        s.at(0)[1],
        s.at(1)[1],
        s.y(stop),
        [entry.price, target.price, stop],
    ))
}

fn position(b: &mut Build<'_>) {
    let Some((x0, x1, entry_y, target_y, stop_y, prices)) = position_frame(&b.shape) else {
        return;
    };
    let style = b.style();
    let (target_color, stop_color, line_color, stats) = (
        style.target_color,
        style.stop_color,
        style.line_color,
        style.show_stats,
    );
    let tb = TextBox {
        size: style.font_size as f32,
        color: style.text_color,
        background: 0,
        border: 0,
        pad: 4.0,
        radius: 3.0,
        align: Align::Left,
    };
    let stop_ratio = style.stop_ratio;
    b.g.rect(
        Rect::spanning([x0, entry_y], [x1, target_y]),
        target_color,
        Stroke::NONE,
    );
    b.g.rect(
        Rect::spanning([x0, entry_y], [x1, stop_y]),
        stop_color,
        Stroke::NONE,
    );
    b.g.segment([x0, entry_y], [x1, entry_y], Stroke::solid(line_color, 1.0));
    if !stats {
        return;
    }
    let [entry, target, stop] = prices;
    let center = (x0 + x1) / 2.0;
    let label = |y: f32, from: f32| {
        if y <= from {
            ([center, y - 2.0], Baseline::Bottom)
        } else {
            ([center, y + 2.0], Baseline::Top)
        }
    };
    let solid = |rgba: u32| TextBox {
        background: rgba | 0xFF,
        ..tb
    };
    let (at, v) = label(target_y, entry_y);
    b.format_box(
        at,
        Align::Center,
        v,
        solid(target_color),
        |out, chart, pane| {
            out.push_str("Target ");
            chart.format_price(pane, target, out);
            out.push_str("  ");
            write_change(out, chart, pane, entry, target);
        },
    );
    let (at, v) = label(stop_y, entry_y);
    b.format_box(
        at,
        Align::Center,
        v,
        solid(stop_color),
        |out, chart, pane| {
            out.push_str("Stop ");
            chart.format_price(pane, stop, out);
            out.push_str("  ");
            write_change(out, chart, pane, entry, stop);
        },
    );
    let tb_entry = TextBox {
        background: line_color,
        ..tb
    };
    b.format_box(
        [x1 + 4.0, entry_y],
        Align::Left,
        Baseline::Middle,
        tb_entry,
        |out, _, _| {
            let _ = write!(out, "R/R {:.2}", 1.0 / stop_ratio);
        },
    );
}

/// Entry, target, and the stop at the right edge.
fn position_handles(s: &Shape<'_>, out: &mut Vec<P>) {
    match position_frame(s) {
        Some((_, x1, _, target_y, stop_y, _)) => {
            out.extend_from_slice(&[s.at(0), [x1, target_y], [x1, stop_y]]);
        }
        None => out.extend_from_slice(s.px),
    }
}

/// The stop handle changes the stop ratio; it cannot cross the entry.
fn position_drag(_: &dyn Chart, _: &Drawing, d: &mut Drawing, handle: usize, to: Anchor, _: P) {
    match handle {
        0 | 1 => {
            if let Some(slot) = d.anchors.get_mut(handle) {
                *slot = to;
            }
        }
        _ => {
            let (Some(entry), Some(target)) = (d.anchors.first(), d.anchors.get(1)) else {
                return;
            };
            let reward = target.price - entry.price;
            if reward != 0.0 {
                d.style.stop_ratio = ((entry.price - to.price) / reward).clamped(0.01, 100.0);
            }
        }
    }
}

/// A box from one anchor to the other with arrows along both sides, and the change in
/// price, the number of bars and the time between them.
fn measure(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let anchors = &b.shape.drawing.anchors;
    let (Some(a0), Some(a1)) = (anchors.first().copied(), anchors.get(1).copied()) else {
        return;
    };
    let style = b.style();
    let (fill, line, size, color) = (
        style.fill_color,
        style.line_color,
        style.font_size as f32,
        style.text_color,
    );
    let r = Rect::spanning(p0, p1);
    b.g.rect(r, fill, Stroke::NONE);
    let stroke = Stroke::solid(line, 1.0);
    let (cx, cy) = (r.center()[0], r.center()[1]);
    b.g.segment([cx, p0[1]], [cx, p1[1]], stroke);
    b.g.segment([p0[0], cy], [p1[0], cy], stroke);
    b.g.arrow_head([cx, p0[1]], [cx, p1[1]], 8.0, line);
    b.g.arrow_head([p0[0], cy], [p1[0], cy], 8.0, line);
    let bars = libm::round(b.shape.chart.index(a1.time_ms) - b.shape.chart.index(a0.time_ms));
    let tb = TextBox {
        size,
        color,
        background: line,
        border: 0,
        pad: 6.0,
        radius: 4.0,
        align: Align::Center,
    };
    let (at, v) = if p1[1] <= p0[1] {
        ([cx, r.y0 - 4.0], Baseline::Bottom)
    } else {
        ([cx, r.y1 + 4.0], Baseline::Top)
    };
    b.format_box(at, Align::Center, v, tb, |out, chart, pane| {
        write_change(out, chart, pane, a0.price, a1.price);
        let _ = write!(out, "\n{bars} bars, ");
        write_span(out, a1.time_ms.saturating_sub(a0.time_ms));
    });
}
