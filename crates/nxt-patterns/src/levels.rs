//! Horizontal levels: prices where several pivots, highs and lows alike, turned.

use crate::lines::{recency, span_factor, touches};
use crate::pivots::Pivots;
use crate::series::{Series, Win};
use crate::{Candidate, Found, Geo, Kind};

/// Clusters pivot prices. The band is `2 × 1.25 × touch` units wide; the band holding the
/// most pivots not yet used (the tighter one on a tie) becomes a level at their mean, its
/// pivots are used up, and the search repeats.
///
/// Score: touches `1 − e^(−0.5·(n−3))` × respect `e^(−crossings / n)` (closes moving from
/// beyond twice the band's half-width on one side to the other, between the first and last
/// touch) × span
/// (as for lines) × recency of the last touch (as for lines) ×
/// nearness to the last close `0.8 + 0.2·e^(−distance / 20 units)` × tightness `1 − 0.2·rms` × spread `0.5 + 0.5·spread` (see the lines' touch spread).
pub(crate) fn candidates(s: &Series, win: &Win, piv: &Pivots) -> Vec<Found> {
    // A level is a zone: half a band of 1.25 touch tolerances.
    let tol = 1.25 * s.params.touch * s.unit;
    let mut pts: Vec<(f64, usize)> = piv
        .highs
        .iter()
        .chain(&piv.lows)
        .map(|p| (p.y, p.x))
        .collect();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut used = vec![false; pts.len()];
    let mut out = Vec::new();
    let last_close = s.cl[s.len - 1];
    for _ in 0..4 * s.params.max_per_kind {
        let free: Vec<usize> = (0..pts.len()).filter(|&i| !used[i]).collect();
        // Widest-count window of width 2·tol over the free pivots.
        let mut best: Option<(usize, usize)> = None;
        let mut lo = 0;
        for hi in 0..free.len() {
            while pts[free[hi]].0 - pts[free[lo]].0 > 2.0 * tol {
                lo += 1;
            }
            let better = match best {
                None => true,
                Some((a, b)) => {
                    let (n, m) = (hi - lo, b - a);
                    n > m
                        || (n == m
                            && pts[free[hi]].0 - pts[free[lo]].0 < pts[free[b]].0 - pts[free[a]].0)
                }
            };
            if better {
                best = Some((lo, hi));
            }
        }
        let Some((a, b)) = best else { break };
        let members: Vec<usize> = free[a..=b].to_vec();
        let n = members.len();
        if n < s.params.min_touches {
            break;
        }
        members.iter().for_each(|&i| used[i] = true);
        let level = members.iter().map(|&i| pts[i].0).sum::<f64>() / n as f64;
        let rms = libm::sqrt(
            members
                .iter()
                .map(|&i| (pts[i].0 - level) * (pts[i].0 - level))
                .sum::<f64>()
                / n as f64,
        ) / tol;
        let mut xs: Vec<usize> = members.iter().map(|&i| pts[i].1).collect();
        xs.sort_unstable();
        let (first, last) = (xs[0], xs[n - 1]);
        // Side changes of the close outside the band, between the first and last touch.
        let mut side = 0i8;
        let mut crossings = 0usize;
        for &c in &s.cl[first..=last] {
            let now = if c > level + 2.0 * tol {
                1
            } else if c < level - 2.0 * tol {
                -1
            } else {
                0
            };
            if now != 0 {
                if side != 0 && now != side {
                    crossings += 1;
                }
                side = now;
            }
        }
        let t = touches(&xs);
        let f_touch = (1.0 - libm::exp(-0.5 * (t.count - 3.0))).max(0.0);
        let f_respect = libm::exp(-(crossings as f64) / n as f64);
        let f_span = span_factor(s, win, last - first);
        let f_recent = recency(s, last);
        let f_near = 0.8 + 0.2 * libm::exp(-(level - last_close).abs() / (20.0 * s.unit));
        let f_tight = (1.0 - 0.2 * rms).max(0.0);
        let f_spread = 0.5 + 0.5 * t.spread;
        let score = f_touch * f_respect * f_span * f_recent * f_near * f_tight * f_spread;
        let a = s.point(first, level);
        let end = s.point(s.len - 1, level);
        out.push(Found {
            cand: Candidate {
                kind: Kind::Level,
                label: if level < last_close {
                    "support"
                } else {
                    "resistance"
                },
                tool: Kind::Level.tool(),
                anchors: vec![a],
                lines: vec![[a, end]],
                score,
                pivots: xs.iter().map(|&x| s.from + x).collect(),
                log_scale: s.log,
            },
            geo: Geo::Level(level),
        });
    }
    out
}
