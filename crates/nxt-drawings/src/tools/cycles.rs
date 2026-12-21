//! Cycles: cyclic lines, time cycles and the sine line.

use nxt_protocol::PropKey;

use super::{id, Build, Count, Tool};
use crate::geom::{self, Rect, KAPPA};
use crate::style::Style;

/// The most lines or arches one drawing makes.
const MAX_CYCLES: i64 = 500;

const LINES: [PropKey; 3] = [PropKey::LineColor, PropKey::LineWidth, PropKey::LineDash];
const ARCHES: [PropKey; 4] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
];

fn lines_defaults(style: &mut Style) {
    style.line_color = 0x2962_FFFF;
}

fn arches_defaults(style: &mut Style) {
    style.line_color = 0x2962_FFFF;
    style.fill_color = 0x2962_FF1A;
}

fn sine_defaults(style: &mut Style) {
    style.line_color = 0xFF98_00FF;
}

pub(super) static TOOLS: &[Tool] = &[
    Tool {
        id: id::CYCLIC_LINES,
        name: "cyclic_lines",
        count: Count::Exactly(2),
        screen: false,
        props: &LINES,
        defaults: lines_defaults,
        build: cyclic_lines,
        handles: None,
        drag: None,
    },
    Tool {
        id: id::TIME_CYCLES,
        name: "time_cycles",
        count: Count::Exactly(2),
        screen: false,
        props: &ARCHES,
        defaults: arches_defaults,
        build: time_cycles,
        handles: None,
        drag: None,
    },
    Tool {
        id: id::SINE_LINE,
        name: "sine_line",
        count: Count::Exactly(2),
        screen: false,
        props: &LINES,
        defaults: sine_defaults,
        build: sine_line,
        handles: None,
        drag: None,
    },
];

/// The numbers of the cycles that touch the plot's width: `x_a + k * period` for `k` from
/// the first to the last, at most [`MAX_CYCLES`] of them. A period under 2 px is no cycle:
/// only `k` 0 and 1 (A and B) are left.
fn cycle_range(x_a: f32, period: f32, plot: Rect) -> (i64, i64) {
    if period.partial_cmp(&2.0).is_none_or(|o| o.is_lt()) || !x_a.is_finite() || !period.is_finite()
    {
        return (0, 1);
    }
    let first = libm::floor(f64::from((plot.x0 - x_a) / period)) as i64;
    let last = libm::floor(f64::from((plot.x1 - x_a) / period)) as i64;
    (first, last.min(first + MAX_CYCLES))
}

/// Vertical lines every `|x_B - x_A|` pixels, from A in both directions.
fn cyclic_lines(b: &mut Build<'_>) {
    let (pa, pb) = (b.at(0), b.at(1));
    let period = (pb[0] - pa[0]).abs();
    let plot = b.plot();
    let stroke = b.stroke();
    let tiny = period.partial_cmp(&2.0).is_none_or(|o| o.is_lt());
    let (first, last) = cycle_range(pa[0], period, plot);
    for k in first..=last {
        let x = if tiny {
            if k == 0 {
                pa[0]
            } else {
                pb[0]
            }
        } else {
            pa[0] + k as f32 * period
        };
        if x < plot.x0 || x > plot.x1 {
            continue;
        }
        b.g.segment([x, plot.y0], [x, plot.y1], stroke);
    }
}

/// Half ellipses on the baseline of A, one per period, on the side of B.
fn time_cycles(b: &mut Build<'_>) {
    let (pa, pb) = (b.at(0), b.at(1));
    let period = (pb[0] - pa[0]).abs();
    let height = pb[1] - pa[1];
    let plot = b.plot();
    let stroke = b.stroke();
    let fill = b.style().fill_color;
    let tiny = period.partial_cmp(&2.0).is_none_or(|o| o.is_lt());
    // The arch is drawn from the left end, which is B's side of A in x when B is left.
    let left = if tiny { pa[0].min(pb[0]) } else { pa[0] };
    let width = if tiny { (pb[0] - pa[0]).abs() } else { period };
    let (first, last) = if tiny {
        (0, 0)
    } else {
        // One arch to the left of the plot's first line may still reach into it.
        let (f, l) = cycle_range(pa[0], period, plot);
        (f - 1, l)
    };
    for k in first..=last {
        let x0 = left + k as f32 * width;
        let x1 = x0 + width;
        if x1 < plot.x0 || x0 > plot.x1 {
            continue;
        }
        let y = pa[1];
        let top = y + height;
        let cx = (x0 + x1) / 2.0;
        b.g.begin();
        b.g.move_to([x0, y]);
        b.g.cubic_to(
            [x0, y + height * KAPPA],
            [cx - width / 2.0 * KAPPA, top],
            [cx, top],
        );
        b.g.cubic_to(
            [cx + width / 2.0 * KAPPA, top],
            [x1, y + height * KAPPA],
            [x1, y],
        );
        b.g.close();
        b.g.end(fill, stroke);
    }
}

/// A sine wave with A and B on two neighbouring extremes.
fn sine_line(b: &mut Build<'_>) {
    let (pa, pb) = (b.at(0), b.at(1));
    let plot = b.plot();
    let stroke = b.stroke();
    b.g.begin();
    geom::sine(b.g, pa, pb, plot.x0, plot.x1);
    b.g.end(0, stroke);
}
