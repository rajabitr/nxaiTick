//! Building bars of a longer period from base bars, and base bars from ticks.
//!
//! [`Resampler`] keeps an aggregated series in step with a base series. Each bucket of the
//! [`Period`] becomes one bar: the first open, the highest high, the lowest low, the last
//! close and the volumes summed from the oldest bar to the newest. Its time is the bucket's
//! start. Buckets without base bars give no bar.
//!
//! [`CandleBuilder`] turns trades into base bars.

use crate::period::Period;
use crate::series::{Bar, Series, Update};
use crate::zone::TimeZone;

/// Where buckets fall: the time zone and the session start, in milliseconds after local
/// midnight.
#[derive(Debug, Clone, Copy)]
pub struct Clock<'a> {
    /// The chart's time zone.
    pub zone: &'a TimeZone,
    /// Local time of day at which a trading day starts, in milliseconds.
    pub session_ms: i64,
}

impl Clock<'_> {
    fn bucket(&self, period: Period, time: i64) -> (i64, i64) {
        period.bucket(time, self.zone, self.session_ms)
    }
}

/// The bar a bucket starts with.
fn opening(bar: &Bar, start: i64) -> Bar {
    Bar {
        time: start,
        ..*bar
    }
}

/// `agg` with `bar` added after it.
fn merge(agg: &Bar, bar: &Bar) -> Bar {
    Bar {
        time: agg.time,
        open: agg.open,
        high: agg.high.max(bar.high),
        low: agg.low.min(bar.low),
        close: bar.close,
        volume: agg.volume + bar.volume,
    }
}

/// An aggregated series kept in step with a base series.
///
/// The caller tells it what changed in the base series:
///
/// - [`Resampler::rebuild`] after anything else: O(n).
/// - [`Resampler::last_changed`] after the last base bar was replaced or one bar was
///   appended: O(1), touches only the last aggregated bar or adds one.
/// - [`Resampler::prepended`] after older bars were added: rebuilds the buckets of the new
///   bars and the old first bucket, O(added + bars in the old first bucket).
/// - [`Resampler::truncated`] after the newest bars were removed: drops the buckets past
///   the new last bar and builds its bucket again, O(bars in that bucket).
#[derive(Debug, Clone)]
pub struct Resampler {
    period: Period,
    bars: Series,
    /// The last bucket's aggregate without its newest base bar.
    prefix: Option<Bar>,
    /// End of the last bucket.
    last_end: i64,
    /// Number of base bars the aggregate holds.
    base_len: usize,
}

impl Resampler {
    /// An empty resampler for `period`.
    pub fn new(period: Period) -> Resampler {
        let mut bars = Series::new();
        let _ = bars.set_interval_ms(period.nominal_ms());
        Resampler {
            period,
            bars,
            prefix: None,
            last_end: i64::MIN,
            base_len: 0,
        }
    }

    /// The period of the aggregated bars.
    pub fn period(&self) -> Period {
        self.period
    }

    /// The aggregated bars. Their interval is the period's nominal length and their price
    /// precision is the base series'.
    pub fn bars(&self) -> &Series {
        &self.bars
    }

    /// Sets the price precision of the aggregated bars, as [`Series::set_price_precision`].
    /// [`Resampler::rebuild`] copies the base series' precision; this is for a change of
    /// precision alone.
    pub fn set_price_precision(&mut self, precision: Option<u8>) {
        let _ = self.bars.set_price_precision(precision);
    }

    /// Rebuilds every aggregated bar from `base`.
    pub fn rebuild(&mut self, base: &Series, clock: Clock<'_>) {
        self.bars.clear();
        let _ = self.bars.set_price_precision(base.price_precision());
        self.prefix = None;
        self.last_end = i64::MIN;
        self.base_len = 0;
        let mut current: Option<Bar> = None;
        for run in base.runs(0..base.len()) {
            for at in 0..run.len() {
                let Some(bar) = run.bar(at) else { break };
                match current {
                    Some(agg) if self.same_bucket(&agg, self.last_end, bar.time, clock) => {
                        self.prefix = Some(agg);
                        current = Some(merge(&agg, &bar));
                    }
                    _ => {
                        if let Some(done) = current {
                            let _ = self.bars.append(done);
                        }
                        let (start, end) = clock.bucket(self.period, bar.time);
                        self.prefix = None;
                        self.last_end = end;
                        current = Some(opening(&bar, start));
                    }
                }
            }
        }
        if let Some(done) = current {
            let _ = self.bars.append(done);
        }
        self.base_len = base.len();
    }

    /// Brings the aggregate up to date after the last base bar was replaced or one bar was
    /// appended. Anything else falls back to [`Resampler::rebuild`].
    pub fn last_changed(&mut self, base: &Series, clock: Clock<'_>) {
        let (Some(last_agg), Some(bar)) = (self.bars.last(), base.last()) else {
            return self.rebuild(base, clock);
        };
        if base.len() == self.base_len {
            let agg = match self.prefix {
                Some(prefix) => merge(&prefix, &bar),
                None => opening(&bar, last_agg.time),
            };
            if self.bars.replace_last(agg).is_err() {
                self.rebuild(base, clock);
            }
        } else if base.len() == self.base_len + 1 {
            if self.same_bucket(&last_agg, self.last_end, bar.time, clock) {
                // The previous newest bar joins the prefix: the prefix becomes the old
                // aggregate, which summed the volumes in the same order.
                self.prefix = Some(last_agg);
                let replaced = self.bars.replace_last(merge(&last_agg, &bar));
                if replaced.is_err() {
                    return self.rebuild(base, clock);
                }
            } else {
                let (start, end) = clock.bucket(self.period, bar.time);
                if self.bars.append(opening(&bar, start)).is_err() {
                    return self.rebuild(base, clock);
                }
                self.prefix = None;
                self.last_end = end;
            }
            self.base_len += 1;
        } else {
            self.rebuild(base, clock);
        }
    }

    /// Brings the aggregate up to date after `added` older bars were put in front of the
    /// base series.
    pub fn prepended(&mut self, base: &Series, added: usize, clock: Clock<'_>) {
        if added == 0 {
            return;
        }
        if self.bars.len() < 2 || self.base_len + added != base.len() {
            return self.rebuild(base, clock);
        }
        let Some(old_first) = base.time(added) else {
            return self.rebuild(base, clock);
        };
        // Base bars up to the end of the old first bucket are aggregated again.
        let (_, end) = clock.bucket(self.period, old_first);
        let redo = base.lower_bound(end).max(added + 1);
        let mut head: Vec<Bar> = Vec::new();
        let mut current: Option<Bar> = None;
        let mut current_end = i64::MIN;
        for bar in base.bars(0..redo) {
            match current {
                Some(agg) if self.same_bucket(&agg, current_end, bar.time, clock) => {
                    current = Some(merge(&agg, &bar));
                }
                _ => {
                    head.extend(current);
                    let (start, end) = clock.bucket(self.period, bar.time);
                    current_end = end;
                    current = Some(opening(&bar, start));
                }
            }
        }
        head.extend(current);
        self.bars.remove_first();
        if self.bars.prepend(&head).is_err() {
            return self.rebuild(base, clock);
        }
        self.base_len = base.len();
    }

    /// Brings the aggregate up to date after the newest base bars were removed, as
    /// [`Series::truncate`] does. The aggregated bars of the buckets past the base series'
    /// new last bar go, and the bucket of that bar is aggregated again from its base bars, in
    /// the order [`Resampler::rebuild`] adds them. Anything but fewer base bars than before
    /// falls back to [`Resampler::rebuild`].
    pub fn truncated(&mut self, base: &Series, clock: Clock<'_>) {
        if base.len() >= self.base_len {
            return self.rebuild(base, clock);
        }
        let Some(last) = base.last() else {
            return self.rebuild(base, clock);
        };
        let (start, end) = clock.bucket(self.period, last.time);
        self.bars.truncate(self.bars.lower_bound(start));
        let first = base.lower_bound(start);
        let mut current: Option<Bar> = None;
        self.prefix = None;
        for bar in base.bars(first..base.len()) {
            current = Some(match current {
                Some(agg) => {
                    self.prefix = Some(agg);
                    merge(&agg, &bar)
                }
                None => opening(&bar, start),
            });
        }
        let Some(agg) = current else {
            return self.rebuild(base, clock);
        };
        if self.bars.append(agg).is_err() {
            return self.rebuild(base, clock);
        }
        self.last_end = end;
        self.base_len = base.len();
    }

    /// Whether a bar at `time`, not older than the bars of `agg`, belongs in the bucket
    /// that `agg` aggregates and that ends at `end`. Bucketing clamps far times, so the
    /// bucket of `time` is compared too when `time` is past the end.
    fn same_bucket(&self, agg: &Bar, end: i64, time: i64, clock: Clock<'_>) -> bool {
        time < end || clock.bucket(self.period, time).0 == agg.time
    }
}

/// What [`CandleBuilder::tick`] did with a trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickOutcome {
    /// The trade fell in the last bar's bucket and updated it.
    Updated,
    /// The trade opened a new bar.
    Opened,
    /// The trade was older than the last bar, or its price or size was not usable, and
    /// was counted in [`Series::ignored_ticks`].
    Ignored,
}

/// Builds base bars from trades.
///
/// A trade at or after the last bar's time whose bucket starts at or before that time
/// updates the last bar: the high and low widen, the close becomes the price and the size
/// is added to the volume. A trade in a later bucket opens a bar at the bucket's start with
/// the price as open, high, low and close and the size as volume. Buckets with no trade
/// give no bar. A trade older than the last bar is ignored and counted.
#[derive(Debug, Clone, Copy)]
pub struct CandleBuilder {
    period: Period,
}

impl CandleBuilder {
    /// A builder for bars of `period`.
    pub fn new(period: Period) -> CandleBuilder {
        CandleBuilder { period }
    }

    /// The period of the bars it builds.
    pub fn period(&self) -> Period {
        self.period
    }

    /// What a trade would do to a series whose last bar has time `last`, without changing
    /// anything.
    pub fn classify(&self, last: Option<i64>, time: i64, clock: Clock<'_>) -> TickOutcome {
        match last {
            None => TickOutcome::Opened,
            Some(last) if time < last => TickOutcome::Ignored,
            Some(last) if clock.bucket(self.period, time).0 <= last => TickOutcome::Updated,
            Some(_) => TickOutcome::Opened,
        }
    }

    /// The start of the bar a trade at `time` opens.
    pub fn bar_start(&self, time: i64, clock: Clock<'_>) -> i64 {
        clock.bucket(self.period, time).0
    }

    /// Applies one trade of `size` at `price` to `series`.
    pub fn tick(
        &self,
        series: &mut Series,
        time: i64,
        price: f64,
        size: f64,
        clock: Clock<'_>,
    ) -> TickOutcome {
        if !price.is_finite() || !size.is_finite() || size < 0.0 {
            series.count_ignored_tick();
            return TickOutcome::Ignored;
        }
        let last = series.last();
        let outcome = self.classify(last.map(|bar| bar.time), time, clock);
        let result = match (outcome, last) {
            (TickOutcome::Updated, Some(last)) => series
                .update(Bar {
                    time: last.time,
                    open: last.open,
                    high: last.high.max(price),
                    low: last.low.min(price),
                    close: price,
                    volume: last.volume + size,
                })
                .map(|_| outcome),
            (TickOutcome::Opened, _) => series
                .update(Bar {
                    time: self.bar_start(time, clock),
                    open: price,
                    high: price,
                    low: price,
                    close: price,
                    volume: size,
                })
                .map(|update| {
                    debug_assert_eq!(update, Update::Appended);
                    outcome
                }),
            _ => Err(crate::SeriesError::TooOld),
        };
        result.unwrap_or_else(|_| {
            series.count_ignored_tick();
            TickOutcome::Ignored
        })
    }
}
