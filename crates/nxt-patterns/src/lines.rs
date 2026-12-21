//! Lines through pivots: seeds from pivot pairs, least-squares refits, touches and breaks.

use crate::pivots::P;
use crate::series::{Series, Win};

/// How many later pivots each pivot is paired with when seeding lines. A long line is found
/// from any two of its touches, so near pairs are enough.
const AHEAD: usize = 24;

/// A line `y = m·x + c` fitted through pivots of one side.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fit {
    pub m: f64,
    pub c: f64,
    /// Indexes into the side's pivot list, ascending.
    pub touches: Vec<usize>,
    /// Relative bar index of the first and last touch.
    pub first: usize,
    pub last: usize,
    /// Closes through the line between the first and last touch.
    pub breaks: usize,
    /// Root mean square distance of the touches from the line, in touch tolerances.
    pub rms: f64,
}

impl Fit {
    pub fn at(&self, x: f64) -> f64 {
        self.m * x + self.c
    }
}

/// How far bar `x`'s close and its high (upper line) or low (lower line) are beyond the line,
/// in units of `win`. Negative: on the right side of it.
fn beyond(s: &Series, win: &Win, upper: bool, m: f64, c: f64, x: usize) -> (f64, f64) {
    let line = m * x as f64 + c;
    let (close, wick) = if upper {
        (s.cl[x] - line, s.hi[x] - line)
    } else {
        (line - s.cl[x], line - s.lo[x])
    };
    (close / win.unit, wick / win.unit)
}

/// Whether bar `x` closes through the line by more than `break_margin` units.
pub(crate) fn broken(s: &Series, win: &Win, upper: bool, m: f64, c: f64, x: usize) -> bool {
    beyond(s, win, upper, m, c, x).0 > s.params.break_margin
}

/// Closes through the line on bars `a..=b`, counting at most `cap`.
pub(crate) fn count_broken(
    s: &Series,
    win: &Win,
    upper: bool,
    line: (f64, f64),
    a: usize,
    b: usize,
    cap: usize,
) -> usize {
    let mut n = 0;
    for x in a..=b.min(s.len - 1) {
        if broken(s, win, upper, line.0, line.1, x) {
            n += 1;
            if n >= cap {
                break;
            }
        }
    }
    n
}

/// Whether the price respects the line on bars `a..=b`: at most [`allowed`] closes through it
/// by `break_margin` units, none by `decisive` units, and no high (low) beyond it by `pierce`
/// units.
pub(crate) fn respected(
    s: &Series,
    win: &Win,
    upper: bool,
    line: (f64, f64),
    a: usize,
    b: usize,
) -> bool {
    let p = s.params;
    let allow = allowed(s, b.saturating_sub(a));
    let mut n = 0;
    for x in a..=b.min(s.len - 1) {
        let (close, wick) = beyond(s, win, upper, line.0, line.1, x);
        if close > p.decisive || wick > p.pierce {
            return false;
        }
        if close > p.break_margin {
            n += 1;
            if n > allow {
                return false;
            }
        }
    }
    true
}

/// Breaks tolerated on a stretch of `bars` bars between two touches.
pub(crate) fn allowed(s: &Series, bars: usize) -> usize {
    1 + (s.params.violation_share * bars as f64) as usize
}

/// Recency of a pattern ending at bar `end`: `0.5 + 0.5·e^(−(d / 0.3·len)²)` with `d` the bars
/// after it and `len` the whole range. Flat near the end of the range; a pattern far back
/// keeps half its score. Whether the price still respects it is scored separately by
/// [`alive`].
pub(crate) fn recency(s: &Series, end: usize) -> f64 {
    let d = (s.len - 1 - end) as f64 / (0.3 * s.len as f64);
    0.5 + 0.5 * libm::exp(-d * d)
}

/// How much of its window a pattern spanning `span` bars covers, and how large it is on the
/// whole range: `√min(1, span / 0.35·L) × (0.85 + 0.15·min(1, span / 0.7·L)) ×
/// (0.9 + 0.1·min(1, span / 0.5·len))`, with `L` the window's bars and `len` the range's. Full
/// credit within a window from about a third of it, so a short pattern found in a short
/// recent window scores like a long one found in the whole range, less up to a tenth for its
/// size.
pub(crate) fn span_factor(s: &Series, win: &Win, span: usize) -> f64 {
    let r = span as f64 / win.len as f64;
    let size = span as f64 / (0.5 * s.len as f64);
    libm::sqrt((r / 0.35).min(1.0))
        * (0.85 + 0.15 * (r / 0.7).min(1.0))
        * (0.9 + 0.1 * size.min(1.0))
}

/// `e^(−closes / per)`: how much a pattern survives `closes` bars through it after its end.
pub(crate) fn alive(closes: usize, per: f64) -> f64 {
    libm::exp(-(closes as f64) / per)
}

/// Touches at bars `xs` (ascending), as scoring sees them.
pub(crate) struct Touches {
    /// Touches closer together than 5% of the span count as one test of the line; each
    /// extra touch inside such a group adds 0.3.
    pub count: f64,
    /// How evenly they cover their span: 1 while the largest gap between neighbours is at
    /// most half the span, falling linearly to 0 at 85%.
    pub spread: f64,
}

pub(crate) fn touches(xs: &[usize]) -> Touches {
    let (Some(&first), Some(&last)) = (xs.first(), xs.last()) else {
        return Touches {
            count: 0.0,
            spread: 0.0,
        };
    };
    let span = last - first;
    let merge = span as f64 * 0.05;
    let mut groups = 1;
    let mut gap = 0;
    for w in xs.windows(2) {
        let d = w[1] - w[0];
        gap = gap.max(d);
        if d as f64 > merge {
            groups += 1;
        }
    }
    let spread = if span == 0 {
        0.0
    } else {
        ((0.85 - gap as f64 / span as f64) / 0.35).clamp(0.0, 1.0)
    };
    Touches {
        count: groups as f64 + 0.3 * (xs.len() - groups) as f64,
        spread,
    }
}

/// Least-squares line through points `(x, y)`.
pub(crate) fn lsq(points: impl Iterator<Item = (f64, f64)> + Clone) -> (f64, f64) {
    let (mut n, mut sx, mut sy) = (0.0, 0.0, 0.0);
    for (x, y) in points.clone() {
        n += 1.0;
        sx += x;
        sy += y;
    }
    let (mx, my) = (sx / n, sy / n);
    let (mut sxx, mut sxy) = (0.0, 0.0);
    for (x, y) in points {
        sxx += (x - mx) * (x - mx);
        sxy += (x - mx) * (y - my);
    }
    let m = if sxx > 0.0 { sxy / sxx } else { 0.0 };
    (m, my - m * mx)
}

/// Every distinct line through two or more pivots of one side that the price respects
/// between its touches.
///
/// Each pivot is paired with the next [`AHEAD`] pivots. The line through a pair collects the
/// pivots within their touch tolerance, keeps the longest chain of them not broken in
/// between, and is refitted by least squares through that chain until the chain stops
/// changing (at most three times).
pub(crate) fn fits(s: &Series, win: &Win, piv: &[P], upper: bool) -> Vec<Fit> {
    let mut out: Vec<Fit> = Vec::new();
    // Pivots already on a line found from a seed with pivot `i`: seeding with them again
    // finds the same line.
    let mut seen = vec![false; piv.len()];
    for i in 0..piv.len() {
        seen.iter_mut().for_each(|v| *v = false);
        for j in i + 1..(i + 1 + AHEAD).min(piv.len()) {
            if seen[j] {
                continue;
            }
            let (a, b) = (piv[i], piv[j]);
            let m = (b.y - a.y) / (b.x - a.x) as f64;
            let c = a.y - m * a.x as f64;
            if !respected(s, win, upper, (m, c), a.x, b.x) {
                continue;
            }
            let mut set = chain(s, win, piv, upper, m, c);
            for _ in 0..3 {
                if set.len() < 2 {
                    break;
                }
                let (m, c) = fit_set(piv, &set);
                let next = chain(s, win, piv, upper, m, c);
                if next == set {
                    break;
                }
                set = next;
            }
            if set.len() < 2 {
                continue;
            }
            if set.contains(&i) {
                set.iter().for_each(|&k| seen[k] = true);
            }
            let f = make(s, win, piv, upper, set);
            // The refit may lean into bars the seed respected: check the whole stretch.
            if respected(s, win, upper, (f.m, f.c), f.first, f.last) {
                out.push(f);
            }
        }
    }
    out.sort_by(|a, b| a.touches.cmp(&b.touches));
    out.dedup_by(|a, b| a.touches == b.touches);
    out
}

fn fit_set(piv: &[P], set: &[usize]) -> (f64, f64) {
    lsq(set.iter().map(|&k| (piv[k].x as f64, piv[k].y)))
}

/// A fit through the pivots `set`.
pub(crate) fn make(s: &Series, win: &Win, piv: &[P], upper: bool, set: Vec<usize>) -> Fit {
    let (m, c) = fit_set(piv, &set);
    let first = piv[set[0]].x;
    let last = piv[set[set.len() - 1]].x;
    let breaks = count_broken(s, win, upper, (m, c), first, last, usize::MAX);
    let mut sq = 0.0;
    for &k in &set {
        let r = (piv[k].y - (m * piv[k].x as f64 + c)) / piv[k].tol;
        sq += r * r;
    }
    let rms = libm::sqrt(sq / set.len() as f64);
    Fit {
        m,
        c,
        touches: set,
        first,
        last,
        breaks,
        rms,
    }
}

/// The pivots touching the line, cut into runs wherever the price does not respect the line
/// between two touches (see [`respected`]) or a pivot of the same side pokes through it by
/// twice the touch tolerance; the longest run (the latest one on a tie).
pub(crate) fn chain(s: &Series, win: &Win, piv: &[P], upper: bool, m: f64, c: f64) -> Vec<usize> {
    let line = |x: usize| m * x as f64 + c;
    let touches: Vec<usize> = (0..piv.len())
        .filter(|&k| (piv[k].y - line(piv[k].x)).abs() <= piv[k].tol)
        .collect();
    let mut best: (usize, usize) = (0, 0);
    let mut start = 0;
    for n in 0..touches.len() {
        let end_run = if n + 1 == touches.len() {
            true
        } else {
            let (k0, k1) = (touches[n], touches[n + 1]);
            let (x0, x1) = (piv[k0].x, piv[k1].x);
            let pierced = piv[k0 + 1..k1].iter().any(|p| {
                let beyond = if upper {
                    p.y - line(p.x)
                } else {
                    line(p.x) - p.y
                };
                beyond > 2.0 * p.tol
            });
            pierced || !respected(s, win, upper, (m, c), x0, x1)
        };
        if end_run {
            if n + 1 - start >= best.1 - best.0 {
                best = (start, n + 1);
            }
            start = n + 1;
        }
    }
    touches[best.0..best.1].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bar, Params};

    /// A flat series of bars 1 apart in range, at 100.
    fn flat(n: usize) -> Vec<Bar> {
        (0..n)
            .map(|i| Bar {
                time: i as i64 * 60_000,
                open: 100.0,
                high: 100.5,
                low: 99.5,
                close: 100.0,
                volume: 1.0,
            })
            .collect()
    }

    /// The close rule on its own (on real series the pivot rule usually rejects such a line
    /// first): one close far through a support line rejects it, small breaks up to the
    /// allowance do not.
    #[test]
    fn closes_through_a_line_reject_it() {
        let p = Params::default();
        let mut bars = flat(200);
        let s = Series::new(&bars, 0..200, &p).unwrap();
        let win = *s.windows().last().unwrap();
        let unit = win.unit;
        // The support at 99.5 (the lows), in the series' own price scale.
        let y = s.lo[0];
        assert!(respected(&s, &win, false, (0.0, y), 0, 199));

        // Two closes just through (0.5 units below): within the allowance of 1 + 3%·199 = 6.
        for k in [50, 120] {
            bars[k].close = 99.5 - 0.5 * unit;
            bars[k].low = bars[k].close;
        }
        let s = Series::new(&bars, 0..200, &p).unwrap();
        assert!(respected(&s, &win, false, (0.0, y), 0, 199));

        // One close 2 units through, its low no lower than the close: rejected by the close.
        bars[80].close = 99.5 - 2.0 * unit;
        bars[80].low = bars[80].close;
        let s = Series::new(&bars, 0..200, &p).unwrap();
        assert!(!respected(&s, &win, false, (0.0, y), 0, 199));

        // Seven small breaks: more than the allowance.
        let mut bars = flat(200);
        for k in (20..160).step_by(20) {
            bars[k].close = 99.5 - 0.5 * unit;
            bars[k].low = bars[k].close;
        }
        let s = Series::new(&bars, 0..200, &p).unwrap();
        assert!(!respected(&s, &win, false, (0.0, y), 0, 199));
    }
}
