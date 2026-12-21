//! Trend lines: single fitted lines through pivot highs (resistance) or lows (support).

use crate::lines::{alive, count_broken, recency, span_factor, touches, Fit};
use crate::pivots::P;
use crate::series::{Series, Win};
use crate::{Candidate, Found, Geo, Kind};

/// Scores every fit of window `win` with enough touches.
///
/// The score multiplies seven factors in `0..=1`:
/// touches `1 − e^(−0.75·(n−2))` with `n` counted by [`touches`]; span (see [`span_factor`]);
/// recency of the last touch (see [`recency`]); life after the last touch
/// `e^(−closes through / 4)`; fit `1 − 0.3·rms` (rms in touch tolerances); breaks between
/// touches `e^(−breaks / (1 + 0.02·span))`; spread of the touches (see [`touches`]).
pub(crate) fn candidates(
    s: &Series,
    win: &Win,
    piv: &[P],
    fits: &[Fit],
    upper: bool,
) -> Vec<Found> {
    let mut out = Vec::new();
    for f in fits {
        let n = f.touches.len();
        if n < s.params.min_touches {
            continue;
        }
        let span = (f.last - f.first) as f64;
        let after = if f.last + 1 < s.len {
            count_broken(s, win, upper, (f.m, f.c), f.last + 1, s.len - 1, 40)
        } else {
            0
        };
        let xs: Vec<usize> = f.touches.iter().map(|&k| piv[k].x).collect();
        let t = touches(&xs);
        let f_touch = 1.0 - libm::exp(-0.75 * (t.count - 2.0));
        let f_span = span_factor(s, win, f.last - f.first);
        let f_recent = recency(s, f.last);
        let f_alive = alive(after, 4.0);
        let f_fit = (1.0 - 0.3 * f.rms).max(0.0);
        let f_breaks = libm::exp(-(f.breaks as f64) / (1.0 + 0.02 * span));
        let f_spread = t.spread;
        let score = f_touch * f_span * f_recent * f_alive * f_fit * f_breaks * f_spread;
        let (y0, y1) = (f.at(f.first as f64), f.at(f.last as f64));
        let a = s.point(f.first, y0);
        let b = s.point(f.last, y1);
        out.push(Found {
            cand: Candidate {
                kind: Kind::TrendLine,
                label: if upper { "resistance" } else { "support" },
                tool: Kind::TrendLine.tool(),
                anchors: vec![a, b],
                lines: vec![[a, b]],
                score,
                pivots: xs.iter().map(|&x| s.from + x).collect(),
                log_scale: s.log,
            },
            geo: Geo::Lines(vec![[f.first as f64, y0, f.last as f64, y1]]),
        });
    }
    out
}
