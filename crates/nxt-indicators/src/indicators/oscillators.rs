//! Indicators drawn in their own pane.

use super::averages::{seed, SEED};
use super::{count, streaming};
use crate::pieces::{
    true_range, Accumulator, Average, Ema as EmaPiece, Extreme, Extremum, MovingSum, Seed,
    Smoothing, Source, SOURCE_CHOICES,
};
use crate::{
    Bar, Indicator, Info, Level, OutputSpec, ParamError, ParamSpec, Placement, PlotKind, When,
};

/// The `smoothing` parameter of ATR, RSI and the indicators built on ATR.
pub(crate) const SMOOTHING: ParamSpec =
    ParamSpec::choice("smoothing", 0.0, &["wilder", "sma", "ema"]);

const fn line(name: &'static str) -> OutputSpec {
    OutputSpec {
        name,
        plot: PlotKind::Line,
        when: None,
    }
}

/// The average true range, as a piece other indicators reuse.
#[derive(Clone, Debug)]
pub(crate) struct AtrCore {
    avg: Average,
    prev_close: f64,
    saved: f64,
}

impl AtrCore {
    pub(crate) fn new(length: usize, smoothing: Smoothing) -> AtrCore {
        AtrCore {
            avg: Average::new(smoothing, length),
            prev_close: f64::NAN,
            saved: f64::NAN,
        }
    }

    /// Applies a bar and returns the ATR (`NaN` during warm-up).
    pub(crate) fn push(&mut self, bar: &Bar) -> f64 {
        self.saved = self.prev_close;
        self.avg.push(true_range(bar, self.prev_close));
        self.prev_close = bar.close;
        self.avg.value()
    }

    pub(crate) fn undo(&mut self) {
        self.avg.undo();
        self.prev_close = self.saved;
    }

    pub(crate) fn clear(&mut self) {
        self.avg.clear();
        self.prev_close = f64::NAN;
        self.saved = f64::NAN;
    }
}

/// Average true range. The true range of the first bar is `high − low`.
///
/// The `smoothing` parameter chooses the average: `wilder` (default, Wilder's definition:
/// the first value is the mean of the first `length` true ranges, then
/// `atr ← atr + (tr − atr)/length`), `sma`, or `ema` (`α = 2/(length + 1)`, seeded with the
/// mean of the first `length`). The first value is on bar `length − 1` in every case.
#[derive(Clone, Debug)]
pub struct Atr {
    atr: AtrCore,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

impl Atr {
    /// Registry entry: kind 17, `atr`, parameters `length` (14), `smoothing` (wilder).
    pub const INFO: Info = Info {
        kind: 17,
        name: "atr",
        title: "Average True Range",
        params: &[ParamSpec::int("length", 14.0, 1.0, 10_000.0), SMOOTHING],
        outputs: &[line("atr")],
        fills: &[],
        levels: &[],
        placement: Placement::Pane,
    };

    /// An ATR over `length` bars.
    pub fn new(length: usize, smoothing: Smoothing) -> Atr {
        Atr {
            atr: AtrCore::new(length, smoothing),
            bars: 0,
            out: [f64::NAN],
            warmup: length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Atr::new(count(p[0]), Smoothing::from_param(p[1]))))
    }

    fn step(&mut self, bar: &Bar) {
        self.out[0] = self.atr.push(bar);
    }

    fn undo(&mut self) {
        self.atr.undo();
    }

    fn clear(&mut self) {
        self.atr.clear();
    }
}

streaming!(Atr, Atr::INFO);

/// The relative strength index of a price, as a piece other indicators reuse.
#[derive(Clone, Debug)]
pub(crate) struct RsiCore {
    source: Source,
    gain: Average,
    loss: Average,
    prev: f64,
    saved: f64,
}

impl RsiCore {
    pub(crate) fn new(length: usize, source: Source, smoothing: Smoothing) -> RsiCore {
        RsiCore {
            source,
            gain: Average::new(smoothing, length),
            loss: Average::new(smoothing, length),
            prev: f64::NAN,
            saved: f64::NAN,
        }
    }

    /// Applies a bar and returns the RSI (`NaN` during warm-up).
    pub(crate) fn push(&mut self, bar: &Bar) -> f64 {
        self.saved = self.prev;
        let x = self.source.of(bar);
        let change = x - self.prev;
        // No change on the first bar: push "no value" (`max` would turn NaN into 0).
        let (up, down) = if change.is_nan() {
            (f64::NAN, f64::NAN)
        } else {
            (change.max(0.0), (-change).max(0.0))
        };
        self.gain.push(up);
        self.loss.push(down);
        self.prev = x;
        let (g, l) = (self.gain.value(), self.loss.value());
        if g.is_nan() || l.is_nan() {
            f64::NAN
        } else if g + l == 0.0 {
            50.0
        } else {
            100.0 * g / (g + l)
        }
    }

    pub(crate) fn undo(&mut self) {
        self.gain.undo();
        self.loss.undo();
        self.prev = self.saved;
    }

    pub(crate) fn clear(&mut self) {
        self.gain.clear();
        self.loss.clear();
        self.prev = f64::NAN;
        self.saved = f64::NAN;
    }
}

/// The choices of the `ma` parameter of RSI, in parameter order.
pub(crate) const MA_CHOICES: &[&str] = &["none", "sma", "ema", "wilder"];

/// Relative strength index: `100 · gain / (gain + loss)`, where gain and loss are averages
/// of the upward and downward price changes. This equals `100 − 100/(1 + RS)`. When both
/// averages are zero (a flat window) the value is 50.
///
/// The `smoothing` parameter chooses the averages: `wilder` (default, Wilder's original),
/// `sma` (Cutler's RSI) or `ema` (`α = 2/(length + 1)`). Each is seeded with the mean of
/// the first `length` changes, so the first value is on bar `length`.
///
/// The optional second output `ma` is a moving average of the RSI over `ma_length` values:
/// `sma`, `ema` (`α = 2/(n + 1)`) or `wilder` (`α = 1/n`), the last two seeded with the mean
/// of the first `ma_length` RSI values. Its first value is on bar `length + ma_length − 1`.
/// With the default `ma` of `none` it is switched off: it is `NaN`, and a host draws
/// nothing for it (see [`crate::When`]).
#[derive(Clone, Debug)]
pub struct Rsi {
    core: RsiCore,
    ma: Option<Average>,
    bars: u64,
    out: [f64; 2],
    warmup: usize,
}

impl Rsi {
    /// Registry entry: kind 14, `rsi`, parameters `length` (14), `source` (close),
    /// `smoothing` (wilder), `ma` (none), `ma_length` (14). Outputs `rsi` and the optional
    /// `ma`, which is off while `ma` is `none`. Levels 70 and 30.
    pub const INFO: Info = Info {
        kind: 14,
        name: "rsi",
        title: "Relative Strength Index",
        params: &[
            ParamSpec::int("length", 14.0, 1.0, 10_000.0),
            ParamSpec::choice("source", 0.0, SOURCE_CHOICES),
            SMOOTHING,
            ParamSpec::choice("ma", 0.0, MA_CHOICES),
            ParamSpec::int("ma_length", 14.0, 1.0, 10_000.0),
        ],
        outputs: &[
            line("rsi"),
            OutputSpec {
                name: "ma",
                plot: PlotKind::Line,
                when: Some(When {
                    param: 3,
                    off: 0.0,
                    only: &[4],
                }),
            },
        ],
        fills: &[],
        levels: &[
            Level {
                name: "overbought",
                value: 70.0,
            },
            Level {
                name: "oversold",
                value: 30.0,
            },
        ],
        placement: Placement::Pane,
    };

    /// An RSI over `length` changes, without a moving average of it.
    pub fn new(length: usize, source: Source, smoothing: Smoothing) -> Rsi {
        Rsi::with_ma(length, source, smoothing, None)
    }

    /// An RSI with a moving average of it over `ma.1` values, if `ma` is given.
    pub fn with_ma(
        length: usize,
        source: Source,
        smoothing: Smoothing,
        ma: Option<(Smoothing, usize)>,
    ) -> Rsi {
        Rsi {
            core: RsiCore::new(length, source, smoothing),
            ma: ma.map(|(smoothing, n)| Average::new(smoothing, n)),
            bars: 0,
            out: [f64::NAN; 2],
            warmup: length + ma.map_or(0, |(_, n)| n - 1),
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        let ma = match p[3] as u32 {
            1 => Some(Smoothing::Sma),
            2 => Some(Smoothing::Ema),
            3 => Some(Smoothing::Wilder),
            _ => None,
        };
        Ok(Box::new(Rsi::with_ma(
            count(p[0]),
            Source::from_param(p[1]),
            Smoothing::from_param(p[2]),
            ma.map(|m| (m, count(p[4]))),
        )))
    }

    fn step(&mut self, bar: &Bar) {
        let rsi = self.core.push(bar);
        self.out[0] = rsi;
        if let Some(ma) = &mut self.ma {
            ma.push(rsi);
            self.out[1] = ma.value();
        }
    }

    fn undo(&mut self) {
        self.core.undo();
        if let Some(ma) = &mut self.ma {
            ma.undo();
        }
    }

    fn clear(&mut self) {
        self.core.clear();
        if let Some(ma) = &mut self.ma {
            ma.clear();
        }
    }
}

streaming!(Rsi, Rsi::INFO);

/// A range of RSI values this small or smaller (in RSI points) counts as zero. Over a flat
/// price the RSI is constant in exact arithmetic but wanders by rounding error, and dividing
/// by that error would swing the oscillator between 0 and 100.
const FLAT_RSI: f64 = 1e-9;

/// Stochastic RSI: the stochastic oscillator applied to the RSI instead of the price.
///
/// The RSI is Wilder's, as [`Rsi`] with its default `smoothing`, over `rsi_length` changes
/// of `source`. The raw value is `100 · (RSI − lowest RSI) / (highest RSI − lowest RSI)` over
/// the last `stoch_length` RSI values. A zero range (the highest equals the lowest) gives 50,
/// as in [`Stochastic`]; a range of 1e-9 RSI points or less counts as zero, so that the
/// rounding error of a flat price does not show. %K is the simple average of the raw value over `k_smooth`
/// values and %D the simple average of %K over `d_length` values. The first value is on bar
/// `rsi_length + stoch_length + k_smooth + d_length − 3` for %D, and `rsi_length +
/// stoch_length + k_smooth − 2` for %K.
#[derive(Clone, Debug)]
pub struct StochRsi {
    rsi: RsiCore,
    high: Extremum,
    low: Extremum,
    k: MovingSum,
    d: MovingSum,
    bars: u64,
    out: [f64; 2],
    warmup: usize,
}

impl StochRsi {
    /// Registry entry: kind 23, `stochrsi`, parameters `k_smooth` (3), `d_length` (3),
    /// `rsi_length` (14), `stoch_length` (14), `source` (close). Outputs `k` and `d`.
    /// Levels 80 and 20.
    pub const INFO: Info = Info {
        kind: 23,
        name: "stochrsi",
        title: "Stochastic RSI",
        params: &[
            ParamSpec::int("k_smooth", 3.0, 1.0, 10_000.0),
            ParamSpec::int("d_length", 3.0, 1.0, 10_000.0),
            ParamSpec::int("rsi_length", 14.0, 1.0, 10_000.0),
            ParamSpec::int("stoch_length", 14.0, 1.0, 10_000.0),
            ParamSpec::choice("source", 0.0, SOURCE_CHOICES),
        ],
        outputs: &[line("k"), line("d")],
        fills: &[],
        levels: &[
            Level {
                name: "overbought",
                value: 80.0,
            },
            Level {
                name: "oversold",
                value: 20.0,
            },
        ],
        placement: Placement::Pane,
    };

    /// A stochastic RSI with the given lengths.
    pub fn new(
        k_smooth: usize,
        d_length: usize,
        rsi_length: usize,
        stoch_length: usize,
        source: Source,
    ) -> StochRsi {
        StochRsi {
            rsi: RsiCore::new(rsi_length, source, Smoothing::Wilder),
            high: Extremum::new(Extreme::Max, stoch_length),
            low: Extremum::new(Extreme::Min, stoch_length),
            k: MovingSum::new(k_smooth),
            d: MovingSum::new(d_length),
            bars: 0,
            out: [f64::NAN; 2],
            warmup: rsi_length + stoch_length + k_smooth + d_length - 3,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(StochRsi::new(
            count(p[0]),
            count(p[1]),
            count(p[2]),
            count(p[3]),
            Source::from_param(p[4]),
        )))
    }

    fn step(&mut self, bar: &Bar) {
        let rsi = self.rsi.push(bar);
        self.high.push(rsi);
        self.low.push(rsi);
        let (hh, ll) = (self.high.value(), self.low.value());
        let raw = if hh.is_nan() {
            f64::NAN
        } else if hh - ll > FLAT_RSI {
            100.0 * (rsi - ll) / (hh - ll)
        } else {
            50.0
        };
        self.k.push(raw);
        let k = self.k.mean();
        self.d.push(k);
        self.out = [k, self.d.mean()];
    }

    fn undo(&mut self) {
        self.rsi.undo();
        self.high.undo();
        self.low.undo();
        self.k.undo();
        self.d.undo();
    }

    fn clear(&mut self) {
        self.rsi.clear();
        self.high.clear();
        self.low.clear();
        self.k.clear();
        self.d.clear();
    }
}

streaming!(StochRsi, StochRsi::INFO);

/// Moving average convergence/divergence: `EMA(fast) − EMA(slow)` of the price, its EMA
/// (the signal line), and their difference (the histogram).
///
/// Every EMA uses `α = 2/(length + 1)`. With `seed` `sma` (default) each EMA starts from the
/// mean of its first `length` inputs, so the MACD line starts on bar `slow − 1` and the
/// signal on bar `slow + signal − 2`.
#[derive(Clone, Debug)]
pub struct Macd {
    source: Source,
    fast: EmaPiece,
    slow: EmaPiece,
    signal: EmaPiece,
    bars: u64,
    out: [f64; 3],
    warmup: usize,
}

impl Macd {
    /// Registry entry: kind 15, `macd`, parameters `fast` (12), `slow` (26), `signal` (9),
    /// `source` (close), `seed` (sma). `fast` must be less than `slow`.
    pub const INFO: Info = Info {
        kind: 15,
        name: "macd",
        title: "MACD",
        params: &[
            ParamSpec::int("fast", 12.0, 1.0, 10_000.0),
            ParamSpec::int("slow", 26.0, 1.0, 10_000.0),
            ParamSpec::int("signal", 9.0, 1.0, 10_000.0),
            ParamSpec::choice("source", 0.0, SOURCE_CHOICES),
            SEED,
        ],
        outputs: &[
            line("macd"),
            line("signal"),
            OutputSpec {
                name: "histogram",
                plot: PlotKind::Histogram,
                when: None,
            },
        ],
        fills: &[],
        levels: &[Level {
            name: "zero",
            value: 0.0,
        }],
        placement: Placement::Pane,
    };

    /// A MACD with the given EMA lengths.
    pub fn new(fast: usize, slow: usize, signal: usize, source: Source, seed: Seed) -> Macd {
        let fast = EmaPiece::standard(fast, seed);
        let slow = EmaPiece::standard(slow, seed);
        let signal = EmaPiece::standard(signal, seed);
        Macd {
            source,
            warmup: fast.lag().max(slow.lag()) + signal.lag(),
            fast,
            slow,
            signal,
            bars: 0,
            out: [f64::NAN; 3],
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        if p[0] >= p[1] {
            return Err(ParamError::invalid("macd: fast must be less than slow"));
        }
        Ok(Box::new(Macd::new(
            count(p[0]),
            count(p[1]),
            count(p[2]),
            Source::from_param(p[3]),
            seed(p[4]),
        )))
    }

    fn step(&mut self, bar: &Bar) {
        let x = self.source.of(bar);
        self.fast.push(x);
        self.slow.push(x);
        let macd = self.fast.value() - self.slow.value();
        self.signal.push(macd);
        let signal = self.signal.value();
        self.out = [macd, signal, macd - signal];
    }

    fn undo(&mut self) {
        self.fast.undo();
        self.slow.undo();
        self.signal.undo();
    }

    fn clear(&mut self) {
        self.fast.clear();
        self.slow.clear();
        self.signal.clear();
    }
}

streaming!(Macd, Macd::INFO);

/// Stochastic oscillator. The raw %K is `100 · (close − lowest low) / (highest high − lowest
/// low)` over `k_length` bars (50 when the range is zero). %K is its simple average over
/// `k_smooth` bars and %D the simple average of %K over `d_length` bars.
#[derive(Clone, Debug)]
pub struct Stochastic {
    high: Extremum,
    low: Extremum,
    k: MovingSum,
    d: MovingSum,
    bars: u64,
    out: [f64; 2],
    warmup: usize,
}

impl Stochastic {
    /// Registry entry: kind 16, `stoch`, parameters `k_length` (14), `k_smooth` (1),
    /// `d_length` (3). Levels 80 and 20.
    pub const INFO: Info = Info {
        kind: 16,
        name: "stoch",
        title: "Stochastic",
        params: &[
            ParamSpec::int("k_length", 14.0, 1.0, 10_000.0),
            ParamSpec::int("k_smooth", 1.0, 1.0, 10_000.0),
            ParamSpec::int("d_length", 3.0, 1.0, 10_000.0),
        ],
        outputs: &[line("k"), line("d")],
        fills: &[],
        levels: &[
            Level {
                name: "overbought",
                value: 80.0,
            },
            Level {
                name: "oversold",
                value: 20.0,
            },
        ],
        placement: Placement::Pane,
    };

    /// A stochastic with the given lengths.
    pub fn new(k_length: usize, k_smooth: usize, d_length: usize) -> Stochastic {
        Stochastic {
            high: Extremum::new(Extreme::Max, k_length),
            low: Extremum::new(Extreme::Min, k_length),
            k: MovingSum::new(k_smooth),
            d: MovingSum::new(d_length),
            bars: 0,
            out: [f64::NAN; 2],
            warmup: k_length + k_smooth + d_length - 3,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Stochastic::new(
            count(p[0]),
            count(p[1]),
            count(p[2]),
        )))
    }

    fn step(&mut self, bar: &Bar) {
        self.high.push(bar.high);
        self.low.push(bar.low);
        let (hh, ll) = (self.high.value(), self.low.value());
        let raw = if hh.is_nan() {
            f64::NAN
        } else if hh > ll {
            100.0 * (bar.close - ll) / (hh - ll)
        } else {
            50.0
        };
        self.k.push(raw);
        let k = self.k.mean();
        self.d.push(k);
        self.out = [k, self.d.mean()];
    }

    fn undo(&mut self) {
        self.high.undo();
        self.low.undo();
        self.k.undo();
        self.d.undo();
    }

    fn clear(&mut self) {
        self.high.clear();
        self.low.clear();
        self.k.clear();
        self.d.clear();
    }
}

streaming!(Stochastic, Stochastic::INFO);

/// Average directional index with the directional indicators +DI and −DI, as Wilder defines
/// them.
///
/// From the second bar: `up = high − previous high`, `down = previous low − low`;
/// `+DM = up` if `up > down` and `up > 0`, else 0; `−DM` the same the other way. The true
/// range, +DM and −DM are smoothed with Wilder's average over `di_length`;
/// `±DI = 100 · DM / TR`. `DX = 100 · |+DI − −DI| / (+DI + −DI)` (0 when both are 0), and ADX
/// is Wilder's average of DX over `adx_length`. The first ADX is on bar
/// `di_length + adx_length − 1`.
#[derive(Clone, Debug)]
pub struct Adx {
    tr: EmaPiece,
    plus: EmaPiece,
    minus: EmaPiece,
    dx: EmaPiece,
    prev: Option<Bar>,
    saved: Option<Bar>,
    bars: u64,
    out: [f64; 3],
    warmup: usize,
}

impl Adx {
    /// Registry entry: kind 18, `adx`, parameters `di_length` (14), `adx_length` (14).
    pub const INFO: Info = Info {
        kind: 18,
        name: "adx",
        title: "Average Directional Index",
        params: &[
            ParamSpec::int("di_length", 14.0, 1.0, 10_000.0),
            ParamSpec::int("adx_length", 14.0, 1.0, 10_000.0),
        ],
        outputs: &[line("adx"), line("plus_di"), line("minus_di")],
        fills: &[],
        levels: &[],
        placement: Placement::Pane,
    };

    /// An ADX with the given lengths.
    pub fn new(di_length: usize, adx_length: usize) -> Adx {
        Adx {
            tr: EmaPiece::wilder(di_length),
            plus: EmaPiece::wilder(di_length),
            minus: EmaPiece::wilder(di_length),
            dx: EmaPiece::wilder(adx_length),
            prev: None,
            saved: None,
            bars: 0,
            out: [f64::NAN; 3],
            warmup: di_length + adx_length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Adx::new(count(p[0]), count(p[1]))))
    }

    fn step(&mut self, bar: &Bar) {
        self.saved = self.prev;
        let (tr, pdm, mdm) = match self.prev {
            Some(p) => {
                let up = bar.high - p.high;
                let down = p.low - bar.low;
                let pdm = if up > down && up > 0.0 { up } else { 0.0 };
                let mdm = if down > up && down > 0.0 { down } else { 0.0 };
                (true_range(bar, p.close), pdm, mdm)
            }
            None => (f64::NAN, f64::NAN, f64::NAN),
        };
        self.prev = Some(*bar);
        self.tr.push(tr);
        self.plus.push(pdm);
        self.minus.push(mdm);
        let atr = self.tr.value();
        let (pdi, mdi) = if atr.is_nan() {
            (f64::NAN, f64::NAN)
        } else if atr > 0.0 {
            (
                100.0 * self.plus.value() / atr,
                100.0 * self.minus.value() / atr,
            )
        } else {
            (0.0, 0.0)
        };
        let dx = if pdi.is_nan() {
            f64::NAN
        } else if pdi + mdi > 0.0 {
            100.0 * (pdi - mdi).abs() / (pdi + mdi)
        } else {
            0.0
        };
        self.dx.push(dx);
        self.out = [self.dx.value(), pdi, mdi];
    }

    fn undo(&mut self) {
        self.tr.undo();
        self.plus.undo();
        self.minus.undo();
        self.dx.undo();
        self.prev = self.saved;
    }

    fn clear(&mut self) {
        self.tr.clear();
        self.plus.clear();
        self.minus.clear();
        self.dx.clear();
        self.prev = None;
        self.saved = None;
    }
}

streaming!(Adx, Adx::INFO);

/// Commodity channel index: `(tp − SMA(tp)) / (constant · mean deviation)`, where `tp` is
/// the price (`hlc3` by default) and the mean deviation is the average of `|tp − SMA(tp)|`
/// over the window. The value is 0 when the mean deviation is 0.
///
/// The mean deviation around a moving mean has no exact constant-time update, so each bar
/// costs `O(length)`: about 20 subtractions with the default length.
#[derive(Clone, Debug)]
pub struct Cci {
    source: Source,
    constant: f64,
    sum: MovingSum,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

impl Cci {
    /// Registry entry: kind 19, `cci`, parameters `length` (20), `constant` (0.015),
    /// `source` (hlc3). Levels 100 and −100.
    pub const INFO: Info = Info {
        kind: 19,
        name: "cci",
        title: "Commodity Channel Index",
        params: &[
            ParamSpec::int("length", 20.0, 1.0, 10_000.0),
            ParamSpec::real("constant", 0.015, 1e-6, 1.0),
            ParamSpec::choice("source", 5.0, SOURCE_CHOICES),
        ],
        outputs: &[line("cci")],
        fills: &[],
        levels: &[
            Level {
                name: "upper",
                value: 100.0,
            },
            Level {
                name: "lower",
                value: -100.0,
            },
        ],
        placement: Placement::Pane,
    };

    /// A CCI over `length` bars.
    pub fn new(length: usize, constant: f64, source: Source) -> Cci {
        Cci {
            source,
            constant,
            sum: MovingSum::new(length),
            bars: 0,
            out: [f64::NAN],
            warmup: length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Cci::new(
            count(p[0]),
            p[1],
            Source::from_param(p[2]),
        )))
    }

    fn step(&mut self, bar: &Bar) {
        let tp = self.source.of(bar);
        self.sum.push(tp);
        let mean = self.sum.mean();
        self.out[0] = if mean.is_nan() {
            f64::NAN
        } else {
            let mut dev = 0.0;
            for x in self.sum.values().iter() {
                dev += (x - mean).abs();
            }
            let md = dev / self.sum.len() as f64;
            if md > 0.0 {
                (tp - mean) / (self.constant * md)
            } else {
                0.0
            }
        };
    }

    fn undo(&mut self) {
        self.sum.undo();
    }

    fn clear(&mut self) {
        self.sum.clear();
    }
}

streaming!(Cci, Cci::INFO);

/// On-balance volume: a running total that adds the bar's volume when the close rises,
/// subtracts it when the close falls, and keeps it when the close is unchanged. It starts
/// at 0 on the first bar. The total is compensated, so it does not drift.
#[derive(Clone, Debug)]
pub struct Obv {
    st: ObvState,
    saved: ObvState,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

#[derive(Clone, Copy, Debug)]
struct ObvState {
    prev_close: f64,
    total: Accumulator,
}

const OBV_START: ObvState = ObvState {
    prev_close: f64::NAN,
    total: Accumulator::new(),
};

impl Obv {
    /// Registry entry: kind 20, `obv`, no parameters.
    pub const INFO: Info = Info {
        kind: 20,
        name: "obv",
        title: "On-Balance Volume",
        params: &[],
        outputs: &[line("obv")],
        fills: &[],
        levels: &[],
        placement: Placement::Pane,
    };

    /// An OBV starting at 0.
    pub fn new() -> Obv {
        Obv {
            st: OBV_START,
            saved: OBV_START,
            bars: 0,
            out: [f64::NAN],
            warmup: 0,
        }
    }

    pub(crate) fn make(_: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Obv::new()))
    }

    fn step(&mut self, bar: &Bar) {
        self.saved = self.st;
        if bar.close > self.st.prev_close {
            self.st.total.add(bar.volume);
        } else if bar.close < self.st.prev_close {
            self.st.total.add(-bar.volume);
        }
        self.st.prev_close = bar.close;
        self.out[0] = self.st.total.value();
    }

    fn undo(&mut self) {
        self.st = self.saved;
    }

    fn clear(&mut self) {
        self.st = OBV_START;
        self.saved = OBV_START;
    }
}

impl Default for Obv {
    fn default() -> Obv {
        Obv::new()
    }
}

streaming!(Obv, Obv::INFO);

/// Money flow index: the RSI of money flow. With `tp = hlc3` and `flow = tp · volume`, a
/// bar's flow is positive when `tp` rose from the previous bar, negative when it fell, and
/// neither when unchanged. `MFI = 100 · Σpositive / (Σpositive + Σnegative)` over `length`
/// bars, 50 when both sums are 0. The first value is on bar `length`.
#[derive(Clone, Debug)]
pub struct Mfi {
    pos: MovingSum,
    neg: MovingSum,
    prev: f64,
    saved: f64,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

impl Mfi {
    /// Registry entry: kind 21, `mfi`, parameter `length` (14). Levels 80 and 20.
    pub const INFO: Info = Info {
        kind: 21,
        name: "mfi",
        title: "Money Flow Index",
        params: &[ParamSpec::int("length", 14.0, 1.0, 10_000.0)],
        outputs: &[line("mfi")],
        fills: &[],
        levels: &[
            Level {
                name: "overbought",
                value: 80.0,
            },
            Level {
                name: "oversold",
                value: 20.0,
            },
        ],
        placement: Placement::Pane,
    };

    /// An MFI over `length` bars.
    pub fn new(length: usize) -> Mfi {
        Mfi {
            pos: MovingSum::new(length),
            neg: MovingSum::new(length),
            prev: f64::NAN,
            saved: f64::NAN,
            bars: 0,
            out: [f64::NAN],
            warmup: length,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Mfi::new(count(p[0]))))
    }

    fn step(&mut self, bar: &Bar) {
        self.saved = self.prev;
        let tp = Source::Hlc3.of(bar);
        let flow = tp * bar.volume;
        let (p, n) = if self.prev.is_nan() {
            (f64::NAN, f64::NAN)
        } else if tp > self.prev {
            (flow, 0.0)
        } else if tp < self.prev {
            (0.0, flow)
        } else {
            (0.0, 0.0)
        };
        self.prev = tp;
        self.pos.push(p);
        self.neg.push(n);
        self.out[0] = if !self.pos.is_full() {
            f64::NAN
        } else {
            let (p, n) = (self.pos.sum(), self.neg.sum());
            if p + n > 0.0 {
                100.0 * p / (p + n)
            } else {
                50.0
            }
        };
    }

    fn undo(&mut self) {
        self.pos.undo();
        self.neg.undo();
        self.prev = self.saved;
    }

    fn clear(&mut self) {
        self.pos.clear();
        self.neg.clear();
        self.prev = f64::NAN;
        self.saved = f64::NAN;
    }
}

streaming!(Mfi, Mfi::INFO);

/// Williams %R: `−100 · (highest high − close) / (highest high − lowest low)` over `length`
/// bars, from 0 (at the high) to −100 (at the low); −50 when the range is zero.
#[derive(Clone, Debug)]
pub struct WilliamsR {
    high: Extremum,
    low: Extremum,
    bars: u64,
    out: [f64; 1],
    warmup: usize,
}

impl WilliamsR {
    /// Registry entry: kind 22, `willr`, parameter `length` (14). Levels −20 and −80.
    pub const INFO: Info = Info {
        kind: 22,
        name: "willr",
        title: "Williams %R",
        params: &[ParamSpec::int("length", 14.0, 1.0, 10_000.0)],
        outputs: &[line("r")],
        fills: &[],
        levels: &[
            Level {
                name: "overbought",
                value: -20.0,
            },
            Level {
                name: "oversold",
                value: -80.0,
            },
        ],
        placement: Placement::Pane,
    };

    /// A Williams %R over `length` bars.
    pub fn new(length: usize) -> WilliamsR {
        WilliamsR {
            high: Extremum::new(Extreme::Max, length),
            low: Extremum::new(Extreme::Min, length),
            bars: 0,
            out: [f64::NAN],
            warmup: length - 1,
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(WilliamsR::new(count(p[0]))))
    }

    fn step(&mut self, bar: &Bar) {
        self.high.push(bar.high);
        self.low.push(bar.low);
        let (hh, ll) = (self.high.value(), self.low.value());
        self.out[0] = if hh.is_nan() {
            f64::NAN
        } else if hh > ll {
            -100.0 * (hh - bar.close) / (hh - ll)
        } else {
            -50.0
        };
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

streaming!(WilliamsR, WilliamsR::INFO);
