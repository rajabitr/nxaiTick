//! The Fibonacci swing: the most significant recent move between two turning points.

use crate::lines::recency;
use crate::pivots::{Pivots, P};
use crate::series::Series;
use crate::{Candidate, Found, Geo, Kind};

/// Moves smaller than this many units are not swings.
const MIN_UNITS: f64 = 8.0;

/// One candidate per pivot that the price has not passed since: for a pivot high, the move
/// up to it from the lowest low since the last higher high; for a pivot low, the move down
/// to it from the highest high since the last lower low. The swing is dropped when the price
/// has since retraced all of it.
///
/// Score: size `1 − e^(−size/20 units)` × size against the range's full height
/// `(0.4 + 0.6·share)` × recency of its end `0.2 + 0.8·r` (`r` as for lines: a swing stays
/// the reference move longer than a line stays news).
pub(crate) fn candidates(s: &Series, piv: &Pivots) -> Vec<Found> {
    let n = s.len;
    // Highest high and lowest low from each bar to the end.
    let mut max_after = vec![f64::MIN; n + 1];
    let mut min_after = vec![f64::MAX; n + 1];
    for x in (0..n).rev() {
        max_after[x] = max_after[x + 1].max(s.hi[x]);
        min_after[x] = min_after[x + 1].min(s.lo[x]);
    }
    let height = max_after[0] - min_after[0];
    let mut out = Vec::new();
    for (list, high) in [(&piv.highs, true), (&piv.lows, false)] {
        for &P { x: end, y, .. } in list {
            let passed = if high {
                max_after[end + 1] > y
            } else {
                min_after[end + 1] < y
            };
            if passed {
                continue;
            }
            // Walk back to the move's origin.
            let (mut start, mut origin) = (end, y);
            let mut j = end;
            while j > 0 {
                j -= 1;
                if high {
                    if s.hi[j] > y {
                        break;
                    }
                    if s.lo[j] < origin {
                        origin = s.lo[j];
                        start = j;
                    }
                } else {
                    if s.lo[j] < y {
                        break;
                    }
                    if s.hi[j] > origin {
                        origin = s.hi[j];
                        start = j;
                    }
                }
            }
            let size = (y - origin).abs();
            if start == end || size < MIN_UNITS * s.unit {
                continue;
            }
            // Retraced beyond the origin since?
            let undone = if high {
                min_after[end + 1] < origin
            } else {
                max_after[end + 1] > origin
            };
            if undone {
                continue;
            }
            let units = size / s.unit;
            let f_size = 1.0 - libm::exp(-units / 20.0);
            let f_share = 0.4 + 0.6 * (size / height).min(1.0);
            let f_recent = 0.2 + 0.8 * recency(s, end);
            let score = f_size * f_share * f_recent;
            let (a, b) = (s.point(start, origin), s.point(end, y));
            out.push(Found {
                cand: Candidate {
                    kind: Kind::Swing,
                    label: if high { "upswing" } else { "downswing" },
                    tool: Kind::Swing.tool(),
                    anchors: vec![a, b],
                    lines: Vec::new(),
                    score,
                    pivots: vec![s.from + start, s.from + end],
                    log_scale: s.log,
                },
                geo: Geo::Span(start, end),
            });
        }
    }
    out
}
