//! Moving averages, VWAP and volume.

use super::{count, streaming};
use crate::pieces::SOURCE_CHOICES;
use crate::pieces::{two_product, Accumulator, Anchor, Ema as EmaPiece, MovingSum, Seed, Source};
use crate::{Bar, Indicator, Info, OutputSpec, ParamError, ParamSpec, Placement, PlotKind};

const LENGTH: ParamSpec = ParamSpec::int("length", 20.0, 1.0, 10_000.0);
const SOURCE: ParamSpec = ParamSpec::choice("source", 0.0, SOURCE_CHOICES);

/// Simple moving average: the mean of the last `length` prices.
#[derive(Clone, Debug)]
pub struct Sma {
    source: Source,
    sum: MovingSum,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

impl Sma {
    /// Registry entry: kind 1, `sma`, parameters `length` (20), `source` (close).
    pub const INFO: Info = Info {
        kind: 1,
        name: "sma",
        title: "Simple Moving Average",
        params: &[LENGTH, SOURCE],
        outputs: &[OutputSpec {
            name: "sma",
            plot: PlotKind::Line,
            when: None,
        }],
        fills: &[],
        levels: &[],
        placement: Placement::Overlay,
    };

    /// An SMA over `length` bars.
    pub fn new(length: usize, source: Source) -> Sma {
        Sma {
            source,
            sum: MovingSum::new(length),
            bars: 0,
            out: [f64::NAN],
            warmup: length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Sma::new(count(p[0]), Source::from_param(p[1]))))
    }

    fn step(&mut self, bar: &Bar) {
        self.sum.push(self.source.of(bar));
        self.out[0] = self.sum.mean();
    }

    fn undo(&mut self) {
        self.sum.undo();
    }

    fn clear(&mut self) {
        self.sum.clear();
    }
}

streaming!(Sma, Sma::INFO);

/// Exponential moving average with `α = 2 / (length + 1)`.
///
/// The `seed` parameter chooses the first value: `sma` (default) uses the simple average of
/// the first `length` prices, so the first output is on bar `length − 1`; `first` starts
/// from the first price and outputs from the first bar.
#[derive(Clone, Debug)]
pub struct Ema {
    source: Source,
    ema: EmaPiece,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

/// The `seed` parameter of the EMA-based indicators.
pub(crate) const SEED: ParamSpec = ParamSpec::choice("seed", 0.0, &["sma", "first"]);

pub(crate) fn seed(value: f64) -> Seed {
    if value as u32 == 1 {
        Seed::First
    } else {
        Seed::Sma
    }
}

impl Ema {
    /// Registry entry: kind 2, `ema`, parameters `length` (20), `source` (close),
    /// `seed` (sma).
    pub const INFO: Info = Info {
        kind: 2,
        name: "ema",
        title: "Exponential Moving Average",
        params: &[LENGTH, SOURCE, SEED],
        outputs: &[OutputSpec {
            name: "ema",
            plot: PlotKind::Line,
            when: None,
        }],
        fills: &[],
        levels: &[],
        placement: Placement::Overlay,
    };

    /// An EMA over `length` bars.
    pub fn new(length: usize, source: Source, seed: Seed) -> Ema {
        let ema = EmaPiece::standard(length, seed);
        Ema {
            source,
            warmup: ema.lag(),
            ema,
            bars: 0,
            out: [f64::NAN],
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Ema::new(
            count(p[0]),
            Source::from_param(p[1]),
            seed(p[2]),
        )))
    }

    fn step(&mut self, bar: &Bar) {
        self.ema.push(self.source.of(bar));
        self.out[0] = self.ema.value();
    }

    fn undo(&mut self) {
        self.ema.undo();
    }

    fn clear(&mut self) {
        self.ema.clear();
    }
}

streaming!(Ema, Ema::INFO);

/// Weighted moving average: weights `1, 2, …, length` from the oldest price to the newest,
/// divided by `length·(length + 1)/2`.
///
/// It keeps the weighted sum and the plain sum of the window. A new price `x` changes the
/// weighted sum by `length·x − (previous plain sum)`. Both sums are compensated and the
/// product is split exactly, so the result does not drift.
#[derive(Clone, Debug)]
pub struct Wma {
    source: Source,
    length: usize,
    sum: MovingSum,
    weighted: Accumulator,
    saved: Accumulator,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

impl Wma {
    /// Registry entry: kind 3, `wma`, parameters `length` (20), `source` (close).
    pub const INFO: Info = Info {
        kind: 3,
        name: "wma",
        title: "Weighted Moving Average",
        params: &[LENGTH, SOURCE],
        outputs: &[OutputSpec {
            name: "wma",
            plot: PlotKind::Line,
            when: None,
        }],
        fills: &[],
        levels: &[],
        placement: Placement::Overlay,
    };

    /// A WMA over `length` bars.
    pub fn new(length: usize, source: Source) -> Wma {
        Wma {
            source,
            length,
            sum: MovingSum::new(length),
            weighted: Accumulator::new(),
            saved: Accumulator::new(),
            bars: 0,
            out: [f64::NAN],
            warmup: length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Wma::new(count(p[0]), Source::from_param(p[1]))))
    }

    fn step(&mut self, bar: &Bar) {
        self.saved = self.weighted;
        let x = self.source.of(bar);
        if self.sum.is_full() {
            // Every older price loses one unit of weight; the oldest drops to zero.
            let previous = *self.sum.accumulator();
            self.weighted.sub_exact(&previous);
        }
        let weight = (self.sum.len() + 1).min(self.length) as f64;
        let (hi, lo) = two_product(weight, x);
        self.weighted.add(hi);
        self.weighted.add(lo);
        self.sum.push(x);
        self.out[0] = if self.sum.is_full() {
            let n = self.length as f64;
            self.weighted.value() / (n * (n + 1.0) / 2.0)
        } else {
            f64::NAN
        };
    }

    fn undo(&mut self) {
        self.sum.undo();
        self.weighted = self.saved;
    }

    fn clear(&mut self) {
        self.sum.clear();
        self.weighted = Accumulator::new();
        self.saved = Accumulator::new();
    }
}

streaming!(Wma, Wma::INFO);

/// The `anchor` parameter of the period-anchored indicators.
pub(crate) const ANCHOR_CHOICES: &[&str] = &["none", "day", "week", "month"];

pub(crate) fn anchor(value: f64) -> Anchor {
    match value as u32 {
        1 => Anchor::Day,
        2 => Anchor::Week,
        3 => Anchor::Month,
        _ => Anchor::None,
    }
}

/// Volume-weighted average price: `Σ price·volume / Σ volume` since the start of the
/// current period.
///
/// The `anchor` parameter chooses the period: `day` (default; a UTC day), `week` (from
/// Monday 00:00 UTC), `month` (UTC), or `none` (the whole series). The price is `hlc3` by
/// default. While the period has no volume, the output is `NaN`.
#[derive(Clone, Debug)]
pub struct Vwap {
    source: Source,
    anchor: Anchor,
    st: VwapState,
    saved: VwapState,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct VwapState {
    period: i64,
    pv: Accumulator,
    v: Accumulator,
}

impl Vwap {
    /// Registry entry: kind 4, `vwap`, parameters `anchor` (day), `source` (hlc3).
    pub const INFO: Info = Info {
        kind: 4,
        name: "vwap",
        title: "Volume-Weighted Average Price",
        params: &[
            ParamSpec::choice("anchor", 1.0, ANCHOR_CHOICES),
            ParamSpec::choice("source", 5.0, SOURCE_CHOICES),
        ],
        outputs: &[OutputSpec {
            name: "vwap",
            plot: PlotKind::Line,
            when: None,
        }],
        fills: &[],
        levels: &[],
        placement: Placement::Overlay,
    };

    /// A VWAP that restarts at each `anchor` period.
    pub fn new(anchor: Anchor, source: Source) -> Vwap {
        Vwap {
            source,
            anchor,
            st: VwapState::default(),
            saved: VwapState::default(),
            bars: 0,
            out: [f64::NAN],
            warmup: 0,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Vwap::new(anchor(p[0]), Source::from_param(p[1]))))
    }

    fn step(&mut self, bar: &Bar) {
        self.saved = self.st;
        let period = self.anchor.period(bar.time);
        if self.bars == 1 || period != self.st.period {
            self.st = VwapState {
                period,
                ..VwapState::default()
            };
        }
        let (hi, lo) = two_product(self.source.of(bar), bar.volume);
        self.st.pv.add(hi);
        self.st.pv.add(lo);
        self.st.v.add(bar.volume);
        let v = self.st.v.value();
        self.out[0] = if v > 0.0 {
            self.st.pv.value() / v
        } else {
            f64::NAN
        };
    }

    fn undo(&mut self) {
        self.st = self.saved;
    }

    fn clear(&mut self) {
        self.st = VwapState::default();
        self.saved = VwapState::default();
    }
}

streaming!(Vwap, Vwap::INFO);

/// Volume as columns, with its simple moving average.
#[derive(Clone, Debug)]
pub struct Volume {
    sum: MovingSum,
    bars: u64,
    out: [f64; 2],
    warmup: usize,
}

impl Volume {
    /// Registry entry: kind 13, `volume`, parameter `ma_length` (20).
    pub const INFO: Info = Info {
        kind: 13,
        name: "volume",
        title: "Volume",
        params: &[ParamSpec::int("ma_length", 20.0, 1.0, 10_000.0)],
        outputs: &[
            OutputSpec {
                name: "volume",
                plot: PlotKind::Columns,
                when: None,
            },
            OutputSpec {
                name: "ma",
                plot: PlotKind::Line,
                when: None,
            },
        ],
        fills: &[],
        levels: &[],
        placement: Placement::Pane,
    };

    /// Volume with a `ma_length`-bar average.
    pub fn new(ma_length: usize) -> Volume {
        Volume {
            sum: MovingSum::new(ma_length),
            bars: 0,
            out: [f64::NAN; 2],
            warmup: ma_length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Volume::new(count(p[0]))))
    }

    fn step(&mut self, bar: &Bar) {
        self.sum.push(bar.volume);
        self.out = [bar.volume, self.sum.mean()];
    }

    fn undo(&mut self) {
        self.sum.undo();
    }

    fn clear(&mut self) {
        self.sum.clear();
    }
}

streaming!(Volume, Volume::INFO);
