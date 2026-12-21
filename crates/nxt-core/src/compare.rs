//! Compare series: a second instrument aligned by time to the bars of the chart.

use crate::series::Series;
use std::borrow::Borrow;

/// The compare value for the bucket `start..end` of the chart: the close of the last bar of
/// `compare` that starts before `end` and ends (its time plus the series' interval) after
/// `start`, or NaN when no bar does.
///
/// Compare bars have one length, so if the last bar that starts before `end` ended before
/// `start`, every earlier bar did too: one binary search answers.
pub fn align_compare_one(start: i64, end: i64, compare: &Series) -> f64 {
    let before_end = compare.lower_bound(end);
    let Some(index) = before_end.checked_sub(1) else {
        return f64::NAN;
    };
    value_at(compare, index, start)
}

fn value_at(compare: &Series, index: usize, start: i64) -> f64 {
    match (compare.time(index), compare.close(index)) {
        (Some(time), Some(close)) if time.saturating_add(compare.interval_ms()) > start => close,
        _ => f64::NAN,
    }
}

/// [`align_compare_one`] for each bucket, written to `out` (cleared first). The buckets
/// must come in increasing order, as the bars of a series do; the work is one pass over
/// both series.
pub fn align_compare<I>(buckets: I, compare: &Series, out: &mut Vec<f64>)
where
    I: IntoIterator,
    I::Item: Borrow<(i64, i64)>,
{
    out.clear();
    let len = compare.len();
    // The number of compare bars that start before the current bucket's end.
    let mut before_end = 0;
    for bucket in buckets {
        let (start, end) = *bucket.borrow();
        while before_end < len && compare.time(before_end).is_some_and(|t| t < end) {
            before_end += 1;
        }
        out.push(match before_end.checked_sub(1) {
            Some(index) => value_at(compare, index, start),
            None => f64::NAN,
        });
    }
}
