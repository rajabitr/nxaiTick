//! The bars of the range in the detector's working space (prices or log prices), their true
//! ranges, and the windows ("scales") the line search runs in.

use core::ops::Range;

use nxt_core::Bar;

use crate::{Params, Point, Scale};

/// Fewest bars the detector works on.
const MIN_BARS: usize = 30;

pub(crate) struct Series<'a> {
    pub bars: &'a [Bar],
    pub params: &'a Params,
    /// Index of the range's first bar in `bars`.
    pub from: usize,
    /// Number of bars in the range.
    pub len: usize,
    /// Whether `hi`, `lo` and `cl` are in log price.
    pub log: bool,
    pub hi: Vec<f64>,
    pub lo: Vec<f64>,
    pub cl: Vec<f64>,
    /// True range per bar, in the same space as the prices.
    pub tr: Vec<f64>,
    /// The unit of distance of the whole range: the median true range.
    pub unit: f64,
}

/// One window the lines are searched in: the last `len` bars of the range.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Win {
    /// First bar of the window (relative to the range).
    pub start: usize,
    /// Bars in the window.
    pub len: usize,
    /// Pivot half-window at this scale: `max(2, round(√len / 4))`.
    pub w: usize,
    /// The window's unit of distance: the median true range of its bars.
    pub unit: f64,
}

impl Win {
    /// A pivot touches a line when it is within this distance of it.
    pub fn tol(&self, p: &Params) -> f64 {
        p.touch * self.unit
    }
}

/// The median of `v` (its upper middle value), or 0 for an empty slice.
pub(crate) fn median(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut sorted = v.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[sorted.len() / 2]
}

impl<'a> Series<'a> {
    pub fn new(bars: &'a [Bar], range: Range<usize>, params: &'a Params) -> Option<Series<'a>> {
        let to = range.end.min(bars.len());
        let from = range.start.min(to);
        let len = to - from;
        if len < MIN_BARS {
            return None;
        }
        let slice = &bars[from..to];
        let finite = |b: &Bar| {
            b.open.is_finite() && b.high.is_finite() && b.low.is_finite() && b.close.is_finite()
        };
        if !slice.iter().all(finite) {
            return None;
        }
        let max = slice.iter().map(|b| b.high).fold(f64::MIN, f64::max);
        let min = slice.iter().map(|b| b.low).fold(f64::MAX, f64::min);
        let log = min > 0.0
            && match params.scale {
                Scale::Linear => false,
                Scale::Log => true,
                Scale::Auto => max > params.log_ratio * min,
            };
        let y = |p: f64| if log { libm::log(p) } else { p };
        let hi: Vec<f64> = slice.iter().map(|b| y(b.high)).collect();
        let lo: Vec<f64> = slice.iter().map(|b| y(b.low)).collect();
        let cl: Vec<f64> = slice.iter().map(|b| y(b.close)).collect();
        // The first bar's true range reaches to the close before the range when there is one.
        let before = (from > 0)
            .then(|| bars[from - 1].close)
            .filter(|c| c.is_finite() && (!log || *c > 0.0))
            .map(y);
        let tr: Vec<f64> = (0..len)
            .map(|x| {
                let prev = if x == 0 { before } else { Some(cl[x - 1]) };
                let r = hi[x] - lo[x];
                prev.map_or(r, |c| r.max((hi[x] - c).abs()).max((lo[x] - c).abs()))
            })
            .collect();
        let unit = median(&tr);
        if unit.is_nan() || unit <= 0.0 {
            return None;
        }
        Some(Series {
            bars,
            params,
            from,
            len,
            log,
            hi,
            lo,
            cl,
            tr,
            unit,
        })
    }

    /// The windows the lines are searched in: the last `min_scale × 2^k` bars while that is
    /// at most three quarters of the range, then the whole range. A window whose median true
    /// range is zero is skipped; one far quieter than the range gets a floor of a quarter of
    /// the range's unit, so tolerances cannot vanish.
    pub fn windows(&self) -> Vec<Win> {
        let mut out = Vec::new();
        let mut l = self.params.min_scale.max(MIN_BARS).max(self.len / 8);
        let mut lens = Vec::new();
        while 4 * l <= 3 * self.len {
            lens.push(l);
            l *= 2;
        }
        lens.push(self.len);
        for len in lens {
            let start = self.len - len;
            let unit = median(&self.tr[start..]).max(0.25 * self.unit);
            let w = ((libm::sqrt(len as f64) / 4.0).round() as usize).max(2);
            out.push(Win {
                start,
                len,
                w,
                unit,
            });
        }
        out
    }

    /// A working-space value back to a price.
    pub fn price(&self, y: f64) -> f64 {
        if self.log {
            libm::exp(y)
        } else {
            y
        }
    }

    /// A point at relative bar `x` and working-space value `y`.
    pub fn point(&self, x: usize, y: f64) -> Point {
        Point {
            time: self.bars[self.from + x].time,
            price: self.price(y),
        }
    }
}
