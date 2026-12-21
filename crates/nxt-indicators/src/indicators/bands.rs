//! Bands around price: Bollinger, Donchian, Keltner.

use super::oscillators::{AtrCore, SMOOTHING};
use super::{count, streaming};
use crate::pieces::{
    Ema as EmaPiece, Extreme, Extremum, MovingVariance, Seed, Smoothing, Source, SOURCE_CHOICES,
};
use crate::{
    Bar, Fill, FillKind, Indicator, Info, OutputSpec, ParamError, ParamSpec, Placement, PlotKind,
};

const BAND_OUTPUTS: &[OutputSpec] = &[
    OutputSpec {
        name: "middle",
        plot: PlotKind::Line,
        when: None,
    },
    OutputSpec {
        name: "upper",
        plot: PlotKind::Line,
        when: None,
    },
    OutputSpec {
        name: "lower",
        plot: PlotKind::Line,
        when: None,
    },
];

const BAND_FILL: &[Fill] = &[Fill {
    kind: FillKind::Band,
    a: 1,
    b: 2,
}];

/// Bollinger Bands: the simple moving average of the price, plus and minus `mult` standard
/// deviations of the same window.
///
/// The `deviation` parameter chooses the standard deviation: `population` (default; divide
/// by `length`, as John Bollinger defines it) or `sample` (divide by `length − 1`).
#[derive(Clone, Debug)]
pub struct Bollinger {
    source: Source,
    mult: f64,
    ddof: usize,
    var: MovingVariance,
    bars: u64,
    out: [f64; 3],
    warmup: usize,
}

impl Bollinger {
    /// Registry entry: kind 5, `bb`, parameters `length` (20), `mult` (2), `source`
    /// (close), `deviation` (population).
    pub const INFO: Info = Info {
        kind: 5,
        name: "bb",
        title: "Bollinger Bands",
        params: &[
            ParamSpec::int("length", 20.0, 1.0, 10_000.0),
            ParamSpec::real("mult", 2.0, 0.0, 100.0),
            ParamSpec::choice("source", 0.0, SOURCE_CHOICES),
            ParamSpec::choice("deviation", 0.0, &["population", "sample"]),
        ],
        outputs: BAND_OUTPUTS,
        fills: BAND_FILL,
        levels: &[],
        placement: Placement::Overlay,
    };

    /// Bands over `length` bars; `sample` divides the variance by `length − 1`.
    pub fn new(length: usize, mult: f64, source: Source, sample: bool) -> Bollinger {
        Bollinger {
            source,
            mult,
            ddof: usize::from(sample),
            var: MovingVariance::new(length),
            bars: 0,
            out: [f64::NAN; 3],
            warmup: length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        if p[3] == 1.0 && p[0] < 2.0 {
            return Err(ParamError::invalid(
                "bb: the sample deviation needs a length of at least 2",
            ));
        }
        Ok(Box::new(Bollinger::new(
            count(p[0]),
            p[1],
            Source::from_param(p[2]),
            p[3] == 1.0,
        )))
    }

    fn step(&mut self, bar: &Bar) {
        self.var.push(self.source.of(bar));
        let mid = self.var.mean();
        let dev = self.mult * libm::sqrt(self.var.variance(self.ddof));
        self.out = [mid, mid + dev, mid - dev];
    }

    fn undo(&mut self) {
        self.var.undo();
    }

    fn clear(&mut self) {
        self.var.clear();
    }
}

streaming!(Bollinger, Bollinger::INFO);

/// Donchian Channels: the highest high and the lowest low of the last `length` bars, and
/// their midpoint.
#[derive(Clone, Debug)]
pub struct Donchian {
    high: Extremum,
    low: Extremum,
    bars: u64,
    out: [f64; 3],
    warmup: usize,
}

impl Donchian {
    /// Registry entry: kind 9, `donchian`, parameter `length` (20).
    pub const INFO: Info = Info {
        kind: 9,
        name: "donchian",
        title: "Donchian Channels",
        params: &[ParamSpec::int("length", 20.0, 1.0, 10_000.0)],
        outputs: BAND_OUTPUTS,
        fills: BAND_FILL,
        levels: &[],
        placement: Placement::Overlay,
    };

    /// Channels over `length` bars.
    pub fn new(length: usize) -> Donchian {
        Donchian {
            high: Extremum::new(Extreme::Max, length),
            low: Extremum::new(Extreme::Min, length),
            bars: 0,
            out: [f64::NAN; 3],
            warmup: length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Donchian::new(count(p[0]))))
    }

    fn step(&mut self, bar: &Bar) {
        self.high.push(bar.high);
        self.low.push(bar.low);
        let (hi, lo) = (self.high.value(), self.low.value());
        self.out = [(hi + lo) / 2.0, hi, lo];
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

streaming!(Donchian, Donchian::INFO);

/// Keltner Channels: an EMA of the close, plus and minus `mult` times the average true
/// range.
///
/// This is the modern form (EMA 20, ATR 10, multiplier 2). The EMA is seeded with the simple
/// average of its first `length` closes; the ATR uses `smoothing` (Wilder by default).
#[derive(Clone, Debug)]
pub struct Keltner {
    mult: f64,
    ema: EmaPiece,
    atr: AtrCore,
    bars: u64,
    out: [f64; 3],
    warmup: usize,
}

impl Keltner {
    /// Registry entry: kind 10, `keltner`, parameters `length` (20), `mult` (2),
    /// `atr_length` (10), `smoothing` (wilder).
    pub const INFO: Info = Info {
        kind: 10,
        name: "keltner",
        title: "Keltner Channels",
        params: &[
            ParamSpec::int("length", 20.0, 1.0, 10_000.0),
            ParamSpec::real("mult", 2.0, 0.0, 100.0),
            ParamSpec::int("atr_length", 10.0, 1.0, 10_000.0),
            SMOOTHING,
        ],
        outputs: BAND_OUTPUTS,
        fills: BAND_FILL,
        levels: &[],
        placement: Placement::Overlay,
    };

    /// Channels with an EMA over `length` bars and an ATR over `atr_length` bars.
    pub fn new(length: usize, mult: f64, atr_length: usize, smoothing: Smoothing) -> Keltner {
        Keltner {
            mult,
            ema: EmaPiece::standard(length, Seed::Sma),
            atr: AtrCore::new(atr_length, smoothing),
            bars: 0,
            out: [f64::NAN; 3],
            warmup: length.max(atr_length) - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Keltner::new(
            count(p[0]),
            p[1],
            count(p[2]),
            Smoothing::from_param(p[3]),
        )))
    }

    fn step(&mut self, bar: &Bar) {
        self.ema.push(bar.close);
        let atr = self.atr.push(bar);
        let mid = self.ema.value();
        let dev = self.mult * atr;
        self.out = [mid, mid + dev, mid - dev];
    }

    fn undo(&mut self) {
        self.ema.undo();
        self.atr.undo();
    }

    fn clear(&mut self) {
        self.ema.clear();
        self.atr.clear();
    }
}

streaming!(Keltner, Keltner::INFO);
