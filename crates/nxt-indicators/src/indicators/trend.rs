//! Trend overlays: Ichimoku, SuperTrend, Parabolic SAR, pivot points.

use super::oscillators::{AtrCore, SMOOTHING};
use super::{count, streaming};
use crate::pieces::{Anchor, Extreme, Extremum, Smoothing};
use crate::{
    Bar, Fill, FillKind, Indicator, Info, OutputSpec, ParamError, ParamSpec, Placement, PlotKind,
};

const fn line(name: &'static str) -> OutputSpec {
    OutputSpec {
        name,
        plot: PlotKind::Line,
        when: None,
    }
}

/// The highest high and lowest low of a window, and their midpoint.
#[derive(Clone, Debug)]
struct Midpoint {
    high: Extremum,
    low: Extremum,
}

impl Midpoint {
    fn new(n: usize) -> Midpoint {
        Midpoint {
            high: Extremum::new(Extreme::Max, n),
            low: Extremum::new(Extreme::Min, n),
        }
    }

    fn push(&mut self, bar: &Bar) -> f64 {
        self.high.push(bar.high);
        self.low.push(bar.low);
        (self.high.value() + self.low.value()) / 2.0
    }

    fn undo(&mut self) {
        self.high.undo();
        self.low.undo();
    }

    fn clear(&mut self) {
        self.high.clear();
        self.low.clear();
    }
}

/// Ichimoku Kinko Hyo.
///
/// The conversion line (tenkan) and base line (kijun) are the midpoints of the highest high
/// and lowest low over `conversion` and `base` bars. Leading span A is the mean of those two
/// lines and leading span B the midpoint over `span_b` bars; the lagging span is the close.
///
/// The displacement is not applied to the data. Each output's value for bar `i` is the value
/// computed on bar `i`, and [`Indicator::offset`] tells the renderer to draw the leading
/// spans `displacement − 1` bars ahead and the lagging span `displacement − 1` bars back.
/// With the default 26, that is 25 bars: the current bar counts as the first of the 26, as
/// most charting platforms draw it.
#[derive(Clone, Debug)]
pub struct Ichimoku {
    conversion: Midpoint,
    base: Midpoint,
    span_b: Midpoint,
    shift: i32,
    bars: u64,
    out: [f64; 5],
    warmup: usize,
}

impl Ichimoku {
    /// Registry entry: kind 6, `ichimoku`, parameters `conversion` (9), `base` (26),
    /// `span_b` (52), `displacement` (26).
    pub const INFO: Info = Info {
        kind: 6,
        name: "ichimoku",
        title: "Ichimoku Cloud",
        params: &[
            ParamSpec::int("conversion", 9.0, 1.0, 10_000.0),
            ParamSpec::int("base", 26.0, 1.0, 10_000.0),
            ParamSpec::int("span_b", 52.0, 1.0, 10_000.0),
            ParamSpec::int("displacement", 26.0, 1.0, 10_000.0),
        ],
        outputs: &[
            line("conversion"),
            line("base"),
            line("span_a"),
            line("span_b"),
            line("lagging"),
        ],
        fills: &[Fill {
            kind: FillKind::Cloud,
            a: 2,
            b: 3,
        }],
        levels: &[],
        placement: Placement::Overlay,
    };

    /// An Ichimoku with the given lengths.
    pub fn new(conversion: usize, base: usize, span_b: usize, displacement: usize) -> Ichimoku {
        Ichimoku {
            conversion: Midpoint::new(conversion),
            base: Midpoint::new(base),
            span_b: Midpoint::new(span_b),
            shift: displacement as i32 - 1,
            bars: 0,
            out: [f64::NAN; 5],
            warmup: conversion.max(base).max(span_b) - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Ichimoku::new(
            count(p[0]),
            count(p[1]),
            count(p[2]),
            count(p[3]),
        )))
    }

    fn step(&mut self, bar: &Bar) {
        let conversion = self.conversion.push(bar);
        let base = self.base.push(bar);
        let span_b = self.span_b.push(bar);
        self.out = [
            conversion,
            base,
            (conversion + base) / 2.0,
            span_b,
            bar.close,
        ];
    }

    fn undo(&mut self) {
        self.conversion.undo();
        self.base.undo();
        self.span_b.undo();
    }

    fn clear(&mut self) {
        self.conversion.clear();
        self.base.clear();
        self.span_b.clear();
    }
}

streaming!(
    Ichimoku,
    Ichimoku::INFO,
    fn offset(&self, output: usize) -> i32 {
        match output {
            2 | 3 => self.shift,
            4 => -self.shift,
            _ => 0,
        }
    }
);

/// SuperTrend: a trailing line `mult` ATRs from the middle of the bar, below the price in
/// an up-trend and above it in a down-trend.
///
/// With `hl2 = (high + low)/2`, the basic bands are `hl2 ± mult·ATR`. The final upper band
/// only moves down (it takes the new basic band when that is lower, or when the previous
/// close was above the previous final band); the final lower band only moves up, the same
/// way. The trend turns up when the close rises above the final upper band and down when it
/// falls below the final lower band. The first bar with an ATR starts in a down-trend.
///
/// Two outputs: `up` (the lower band, while the trend is up) and `down` (the upper band,
/// while the trend is down). The other is `NaN`. The warm-up is the bar of the first line.
#[derive(Clone, Debug)]
pub struct SuperTrend {
    mult: f64,
    atr: AtrCore,
    st: SuperTrendState,
    saved: SuperTrendState,
    bars: u64,
    out: [f64; 2],
    warmup: usize,
}

#[derive(Clone, Copy, Debug)]
struct SuperTrendState {
    upper: f64,
    lower: f64,
    close: f64,
    up: bool,
}

const SUPERTREND_START: SuperTrendState = SuperTrendState {
    upper: f64::NAN,
    lower: f64::NAN,
    close: f64::NAN,
    up: false,
};

impl SuperTrend {
    /// Registry entry: kind 7, `supertrend`, parameters `length` (10), `mult` (3),
    /// `smoothing` (wilder, for the ATR).
    pub const INFO: Info = Info {
        kind: 7,
        name: "supertrend",
        title: "SuperTrend",
        params: &[
            ParamSpec::int("length", 10.0, 1.0, 10_000.0),
            ParamSpec::real("mult", 3.0, 0.0, 100.0),
            SMOOTHING,
        ],
        outputs: &[line("up"), line("down")],
        fills: &[],
        levels: &[],
        placement: Placement::Overlay,
    };

    /// A SuperTrend with an ATR over `length` bars.
    pub fn new(length: usize, mult: f64, smoothing: Smoothing) -> SuperTrend {
        SuperTrend {
            mult,
            atr: AtrCore::new(length, smoothing),
            st: SUPERTREND_START,
            saved: SUPERTREND_START,
            bars: 0,
            out: [f64::NAN; 2],
            warmup: length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(SuperTrend::new(
            count(p[0]),
            p[1],
            Smoothing::from_param(p[2]),
        )))
    }

    fn step(&mut self, bar: &Bar) {
        self.saved = self.st;
        let atr = self.atr.push(bar);
        let prev = self.st;
        self.st.close = bar.close;
        if atr.is_nan() {
            self.out = [f64::NAN; 2];
            return;
        }
        let hl2 = (bar.high + bar.low) / 2.0;
        let basic_upper = hl2 + self.mult * atr;
        let basic_lower = hl2 - self.mult * atr;
        if prev.upper.is_nan() {
            self.st.upper = basic_upper;
            self.st.lower = basic_lower;
            self.st.up = false;
        } else {
            self.st.upper = if basic_upper < prev.upper || prev.close > prev.upper {
                basic_upper
            } else {
                prev.upper
            };
            self.st.lower = if basic_lower > prev.lower || prev.close < prev.lower {
                basic_lower
            } else {
                prev.lower
            };
            self.st.up = if prev.up {
                bar.close >= self.st.lower
            } else {
                bar.close > self.st.upper
            };
        }
        self.out = if self.st.up {
            [self.st.lower, f64::NAN]
        } else {
            [f64::NAN, self.st.upper]
        };
    }

    fn undo(&mut self) {
        self.atr.undo();
        self.st = self.saved;
    }

    fn clear(&mut self) {
        self.atr.clear();
        self.st = SUPERTREND_START;
        self.saved = SUPERTREND_START;
    }
}

streaming!(SuperTrend, SuperTrend::INFO);

/// Parabolic SAR (stop and reverse), as Wilder defines it.
///
/// On the second bar the trend is up if the close rose, down otherwise; the first SAR is the
/// lowest low (up) or highest high (down) of the two bars, and the extreme point the other
/// extreme. Then each bar: `SAR ← SAR + AF·(EP − SAR)`. In an up-trend the SAR may not be
/// above either of the two previous lows; if the low goes below it, the trend reverses and
/// the SAR becomes the larger of the extreme point and the bar's high. Otherwise a new high
/// becomes the extreme point and `AF` grows by `increment`, up to `max`. A down-trend is the
/// mirror image. `AF` restarts at `start` on every reversal.
#[derive(Clone, Debug)]
pub struct ParabolicSar {
    start: f64,
    increment: f64,
    max: f64,
    st: SarState,
    saved: SarState,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

#[derive(Clone, Copy, Debug)]
struct SarState {
    seen: u64,
    up: bool,
    sar: f64,
    ep: f64,
    af: f64,
    high1: f64,
    low1: f64,
    high2: f64,
    low2: f64,
    close1: f64,
}

const SAR_START: SarState = SarState {
    seen: 0,
    up: false,
    sar: f64::NAN,
    ep: f64::NAN,
    af: 0.0,
    high1: f64::NAN,
    low1: f64::NAN,
    high2: f64::NAN,
    low2: f64::NAN,
    close1: f64::NAN,
};

impl ParabolicSar {
    /// Registry entry: kind 8, `psar`, parameters `start` (0.02), `increment` (0.02),
    /// `max` (0.2). `start` may not exceed `max`.
    pub const INFO: Info = Info {
        kind: 8,
        name: "psar",
        title: "Parabolic SAR",
        params: &[
            ParamSpec::real("start", 0.02, 0.0, 1.0),
            ParamSpec::real("increment", 0.02, 0.0, 1.0),
            ParamSpec::real("max", 0.2, 0.0, 1.0),
        ],
        outputs: &[OutputSpec {
            name: "sar",
            plot: PlotKind::Dots,
            when: None,
        }],
        fills: &[],
        levels: &[],
        placement: Placement::Overlay,
    };

    /// A Parabolic SAR with the given acceleration factors.
    pub fn new(start: f64, increment: f64, max: f64) -> ParabolicSar {
        ParabolicSar {
            start,
            increment,
            max,
            st: SAR_START,
            saved: SAR_START,
            bars: 0,
            out: [f64::NAN],
            warmup: 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        if p[0] > p[2] {
            return Err(ParamError::invalid("psar: start may not exceed max"));
        }
        Ok(Box::new(ParabolicSar::new(p[0], p[1], p[2])))
    }

    fn step(&mut self, bar: &Bar) {
        self.saved = self.st;
        let s = &mut self.st;
        match s.seen {
            0 => {}
            1 => {
                s.up = bar.close > s.close1;
                if s.up {
                    s.sar = s.low1.min(bar.low);
                    s.ep = s.high1.max(bar.high);
                } else {
                    s.sar = s.high1.max(bar.high);
                    s.ep = s.low1.min(bar.low);
                }
                s.af = self.start;
            }
            _ => {
                let mut sar = s.sar + s.af * (s.ep - s.sar);
                if s.up {
                    sar = sar.min(s.low1).min(s.low2);
                    if bar.low < sar {
                        s.up = false;
                        sar = s.ep.max(bar.high);
                        s.ep = bar.low;
                        s.af = self.start;
                    } else if bar.high > s.ep {
                        s.ep = bar.high;
                        s.af = (s.af + self.increment).min(self.max);
                    }
                } else {
                    sar = sar.max(s.high1).max(s.high2);
                    if bar.high > sar {
                        s.up = true;
                        sar = s.ep.min(bar.low);
                        s.ep = bar.high;
                        s.af = self.start;
                    } else if bar.low < s.ep {
                        s.ep = bar.low;
                        s.af = (s.af + self.increment).min(self.max);
                    }
                }
                s.sar = sar;
            }
        }
        s.seen += 1;
        s.high2 = s.high1;
        s.low2 = s.low1;
        s.high1 = bar.high;
        s.low1 = bar.low;
        s.close1 = bar.close;
        self.out[0] = s.sar;
    }

    fn undo(&mut self) {
        self.st = self.saved;
    }

    fn clear(&mut self) {
        self.st = SAR_START;
        self.saved = SAR_START;
    }
}

streaming!(ParabolicSar, ParabolicSar::INFO);

/// The formula family of [`Pivots`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PivotKind {
    /// `P = (H + L + C)/3`, `R1 = 2P − L`, `S1 = 2P − H`, `R2 = P + (H − L)`,
    /// `S2 = P − (H − L)`, `R3 = H + 2(P − L)`, `S3 = L − 2(H − P)`.
    Classic,
    /// `P = (H + L + C)/3`; `R1..R3 = P + 0.382, 0.618, 1.000 × (H − L)`, `S` the mirror.
    Fibonacci,
    /// `P = (H + L + C)/3`; `R1..R4 = C + (H − L) × 1.1/12, 1.1/6, 1.1/4, 1.1/2`, `S` the
    /// mirror.
    Camarilla,
    /// `P = (H + L + 2C)/4`, then the classic formulas for `R1..R3` and `S1..S3`.
    Woodie,
}

/// Pivot points: support and resistance levels for each day, week or month, computed from
/// the high, low and close of the previous period.
///
/// Periods come from the bars' UTC times (weeks start on Monday). When a period has no
/// bars, the levels come from the last period that had some. The first period has no
/// levels. Outputs are `P, R1, R2, R3, R4, S1, S2, S3, S4`; a level the formula family does
/// not define is `NaN` (R4 and S4 exist only for Camarilla).
#[derive(Clone, Debug)]
pub struct Pivots {
    kind: PivotKind,
    anchor: Anchor,
    st: PivotState,
    saved: PivotState,
    bars: u64,
    out: [f64; 9],
    warmup: usize,
}

#[derive(Clone, Copy, Debug)]
struct PivotState {
    started: bool,
    period: i64,
    high: f64,
    low: f64,
    close: f64,
    levels: [f64; 9],
}

const PIVOT_START: PivotState = PivotState {
    started: false,
    period: 0,
    high: f64::NAN,
    low: f64::NAN,
    close: f64::NAN,
    levels: [f64::NAN; 9],
};

impl Pivots {
    /// Registry entry: kind 11, `pivots`, parameters `type` (classic; fibonacci, camarilla,
    /// woodie), `period` (day; week, month).
    pub const INFO: Info = Info {
        kind: 11,
        name: "pivots",
        title: "Pivot Points",
        params: &[
            ParamSpec::choice(
                "type",
                0.0,
                &["classic", "fibonacci", "camarilla", "woodie"],
            ),
            ParamSpec::choice("period", 0.0, &["day", "week", "month"]),
        ],
        outputs: &[
            step_line("p"),
            step_line("r1"),
            step_line("r2"),
            step_line("r3"),
            step_line("r4"),
            step_line("s1"),
            step_line("s2"),
            step_line("s3"),
            step_line("s4"),
        ],
        fills: &[],
        levels: &[],
        placement: Placement::Overlay,
    };

    /// Pivot points of `kind`, restarting each `anchor` period. [`Anchor::None`] gives no
    /// levels, since there is never a previous period.
    pub fn new(kind: PivotKind, anchor: Anchor) -> Pivots {
        Pivots {
            kind,
            anchor,
            st: PIVOT_START,
            saved: PIVOT_START,
            bars: 0,
            out: [f64::NAN; 9],
            warmup: 0,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        let kind = match p[0] as u32 {
            1 => PivotKind::Fibonacci,
            2 => PivotKind::Camarilla,
            3 => PivotKind::Woodie,
            _ => PivotKind::Classic,
        };
        let anchor = match p[1] as u32 {
            1 => Anchor::Week,
            2 => Anchor::Month,
            _ => Anchor::Day,
        };
        Ok(Box::new(Pivots::new(kind, anchor)))
    }

    /// The levels `P, R1..R4, S1..S4` from a period's high, low and close.
    pub fn compute(kind: PivotKind, h: f64, l: f64, c: f64) -> [f64; 9] {
        let nan = f64::NAN;
        let range = h - l;
        match kind {
            PivotKind::Classic | PivotKind::Woodie => {
                let p = if kind == PivotKind::Classic {
                    (h + l + c) / 3.0
                } else {
                    (h + l + 2.0 * c) / 4.0
                };
                [
                    p,
                    2.0 * p - l,
                    p + range,
                    h + 2.0 * (p - l),
                    nan,
                    2.0 * p - h,
                    p - range,
                    l - 2.0 * (h - p),
                    nan,
                ]
            }
            PivotKind::Fibonacci => {
                let p = (h + l + c) / 3.0;
                [
                    p,
                    p + 0.382 * range,
                    p + 0.618 * range,
                    p + range,
                    nan,
                    p - 0.382 * range,
                    p - 0.618 * range,
                    p - range,
                    nan,
                ]
            }
            PivotKind::Camarilla => {
                let p = (h + l + c) / 3.0;
                let r = range * 1.1;
                [
                    p,
                    c + r / 12.0,
                    c + r / 6.0,
                    c + r / 4.0,
                    c + r / 2.0,
                    c - r / 12.0,
                    c - r / 6.0,
                    c - r / 4.0,
                    c - r / 2.0,
                ]
            }
        }
    }

    fn step(&mut self, bar: &Bar) {
        self.saved = self.st;
        let s = &mut self.st;
        let period = self.anchor.period(bar.time);
        if !s.started || period != s.period {
            if s.started {
                s.levels = Pivots::compute(self.kind, s.high, s.low, s.close);
            }
            s.started = true;
            s.period = period;
            s.high = bar.high;
            s.low = bar.low;
        } else {
            s.high = s.high.max(bar.high);
            s.low = s.low.min(bar.low);
        }
        s.close = bar.close;
        self.out = s.levels;
    }

    fn undo(&mut self) {
        self.st = self.saved;
    }

    fn clear(&mut self) {
        self.st = PIVOT_START;
        self.saved = PIVOT_START;
    }
}

const fn step_line(name: &'static str) -> OutputSpec {
    OutputSpec {
        name,
        plot: PlotKind::StepLine,
        when: None,
    }
}

streaming!(Pivots, Pivots::INFO);
