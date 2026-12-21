//! Pivots: highs and lows that dominate a window of bars on each side and stand out by a
//! move of a few units. They depend on the window they are seen in, never on the sensitivity.

use crate::series::{Series, Win};

/// A pivot in working space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct P {
    /// Relative bar index.
    pub x: usize,
    /// High (pivot high) or low (pivot low), in working space.
    pub y: f64,
    /// Touch tolerance at this scale.
    pub tol: f64,
    /// The smaller of the two side moves, in the window's units.
    pub prom: f64,
}

pub(crate) struct Pivots {
    pub highs: Vec<P>,
    pub lows: Vec<P>,
}

/// For each bar, how many bars on each side its high dominates (`high`) and its low
/// dominates (`low`): the smaller of the two counts. On the left a bar must be strictly
/// beyond, on the right not behind, so the first of equal highs is the one that counts.
pub(crate) struct Dominance {
    pub high: Vec<usize>,
    pub low: Vec<usize>,
}

pub(crate) fn dominance(s: &Series) -> Dominance {
    Dominance {
        high: dominate(&s.hi),
        low: dominate(&s.lo.iter().map(|v| -v).collect::<Vec<f64>>()),
    }
}

/// Monotonic stacks: the nearest bar on the left with a value `>=` and on the right with a
/// value `>` the bar's own.
fn dominate(v: &[f64]) -> Vec<usize> {
    let n = v.len();
    let mut left = vec![0usize; n];
    let mut stack: Vec<usize> = Vec::new();
    for x in 0..n {
        while stack.last().is_some_and(|&j| v[j] < v[x]) {
            stack.pop();
        }
        left[x] = stack.last().map_or(x, |&j| x - j - 1);
        stack.push(x);
    }
    stack.clear();
    let mut out = vec![0usize; n];
    for x in (0..n).rev() {
        while stack.last().is_some_and(|&j| v[j] <= v[x]) {
            stack.pop();
        }
        let right = stack.last().map_or(n - 1 - x, |&j| j - x - 1);
        out[x] = left[x].min(right);
        stack.push(x);
    }
    out
}

/// The pivots of window `win`: bars from the window's start whose high (low) dominates
/// `win.w` bars on each side, with a move of at least `prominence` units of the window on
/// each side before the price passes that high (low) again, looking at most `5·w` bars away.
pub(crate) fn find(s: &Series, dom: &Dominance, win: &Win) -> Pivots {
    let w = win.w;
    let need = s.params.prominence * win.unit;
    let reach = 5 * w;
    let tol = win.tol(s.params);
    let mut highs = Vec::new();
    let mut lows = Vec::new();
    for x in win.start..s.len {
        for high in [true, false] {
            let d = if high { dom.high[x] } else { dom.low[x] };
            if d < w {
                continue;
            }
            let left = drop(s, x, high, reach, false);
            let right = drop(s, x, high, reach, true);
            if left >= need && right >= need {
                let p = P {
                    x,
                    y: if high { s.hi[x] } else { s.lo[x] },
                    tol,
                    prom: left.min(right) / win.unit,
                };
                if high {
                    highs.push(p);
                } else {
                    lows.push(p);
                }
            }
        }
    }
    Pivots { highs, lows }
}

/// The largest move away from bar `x`'s high (or low) on one side, before the price passes
/// that high (or low) again or `reach` bars go by.
fn drop(s: &Series, x: usize, high: bool, reach: usize, forward: bool) -> f64 {
    let mut best: f64 = 0.0;
    let mut j = x;
    for _ in 0..reach {
        if forward {
            if j + 1 >= s.len {
                break;
            }
            j += 1;
        } else {
            if j == 0 {
                break;
            }
            j -= 1;
        }
        if high {
            if s.hi[j] > s.hi[x] {
                break;
            }
            best = best.max(s.hi[x] - s.lo[j]);
        } else {
            if s.lo[j] < s.lo[x] {
                break;
            }
            best = best.max(s.hi[j] - s.lo[x]);
        }
    }
    best
}
