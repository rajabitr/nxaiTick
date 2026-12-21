//! Heikin Ashi bars: smoothed candles computed from a series.

use crate::series::{Bar, Series};

/// The Heikin Ashi bar for `bar`, given the Heikin Ashi bar before it (`None` for the
/// first bar).
///
/// - close: the mean of open, high, low and close;
/// - open: the mean of the previous Heikin Ashi open and close, or of the bar's own open
///   and close for the first bar;
/// - high and low: the bar's high and low, widened to take in the new open and close.
///
/// Means are taken as sums of halves and quarters, so finite values never overflow.
pub fn heikin_ashi_bar(previous: Option<&Bar>, bar: &Bar) -> Bar {
    let close = bar.open * 0.25 + bar.high * 0.25 + bar.low * 0.25 + bar.close * 0.25;
    let open = match previous {
        Some(p) => p.open * 0.5 + p.close * 0.5,
        None => bar.open * 0.5 + bar.close * 0.5,
    };
    Bar {
        time: bar.time,
        open,
        high: bar.high.max(open).max(close),
        low: bar.low.min(open).min(close),
        close,
        volume: bar.volume,
    }
}

/// The Heikin Ashi bars of a source series, kept in step with it.
#[derive(Debug, Clone, Default)]
pub struct HeikinAshi {
    series: Series,
}

impl HeikinAshi {
    /// No bars.
    pub fn new() -> HeikinAshi {
        HeikinAshi::default()
    }

    /// The Heikin Ashi bars, one per bar of the source and with the same times.
    pub fn series(&self) -> &Series {
        &self.series
    }

    /// Computes every bar again from `source`.
    pub fn rebuild(&mut self, source: &Series) {
        let mut previous: Option<Bar> = None;
        let bars = source.bars(0..source.len()).map(|bar| {
            let ha = heikin_ashi_bar(previous.as_ref(), &bar);
            previous = Some(ha);
            ha
        });
        // The source's bars are valid, and so are their Heikin Ashi bars: the same times
        // and finite values. On the impossible error the bars are cleared.
        if self
            .series
            .set_bars(bars, source.interval_ms(), source.price_precision())
            .is_err()
        {
            self.series.clear();
        }
    }

    /// Keeps the first `len` Heikin Ashi bars, after the source lost its newer bars.
    /// [`HeikinAshi::follow_end`] then brings it up to date from there.
    pub fn truncate(&mut self, len: usize) {
        self.series.truncate(len);
    }

    /// Follows a change at the end of `source`: the bars from index `changed_from` on are
    /// new or replaced, the bars before it are as they were. A replaced last bar and new
    /// bars cost one step each; anything else rebuilds.
    pub fn follow_end(&mut self, source: &Series, changed_from: usize) {
        let built = self.series.len();
        let start = changed_from.min(built).min(source.len());
        if built > source.len()
            || start + 1 < built
            || self.series.interval_ms() != source.interval_ms()
        {
            self.rebuild(source);
            return;
        }
        let mut index = start;
        if index + 1 == built {
            let previous = index.checked_sub(1).and_then(|i| self.series.bar(i));
            let Some(bar) = source.bar(index) else {
                return;
            };
            if self
                .series
                .replace_last(heikin_ashi_bar(previous.as_ref(), &bar))
                .is_err()
            {
                self.rebuild(source);
                return;
            }
            index += 1;
        }
        while let Some(bar) = source.bar(index) {
            let ha = heikin_ashi_bar(self.series.last().as_ref(), &bar);
            if self.series.append(ha).is_err() {
                self.rebuild(source);
                return;
            }
            index += 1;
        }
    }
}
