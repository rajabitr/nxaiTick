//! Candle storage: one column per field, kept in fixed-size chunks.

use core::fmt;
use core::ops::Range;
use std::borrow::Borrow;
use std::collections::VecDeque;

/// Bars per storage chunk. Every chunk except the last is full.
pub const CHUNK_LEN: usize = 1024;

/// Largest value [`Series::price_precision`] can hold.
pub const MAX_PRICE_PRECISION: u8 = 12;

/// Interval of a series that has not been given one: one minute.
pub const DEFAULT_INTERVAL_MS: i64 = 60_000;

/// How many of the newest bars [`Series::display_precision`] looks at.
pub const DISPLAY_PRECISION_BARS: usize = 1000;

/// Most decimals [`Series::display_precision`] chooses on its own.
pub const MAX_AUTO_PRECISION: u8 = 8;

/// What [`Series::display_precision`] chooses for an empty series.
pub const DEFAULT_DISPLAY_PRECISION: u8 = 2;

/// How far a price may be from itself rounded and still count as written in full, relative
/// to the price.
const DISPLAY_TOLERANCE: f64 = 1e-9;

/// One candle. `time` is the bar's opening time in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// Opening time, milliseconds since the Unix epoch.
    pub time: i64,
    /// First price.
    pub open: f64,
    /// Highest price.
    pub high: f64,
    /// Lowest price.
    pub low: f64,
    /// Last price.
    pub close: f64,
    /// Traded volume.
    pub volume: f64,
}

/// A numeric field of a [`Bar`], named in errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// [`Bar::open`].
    Open,
    /// [`Bar::high`].
    High,
    /// [`Bar::low`].
    Low,
    /// [`Bar::close`].
    Close,
    /// [`Bar::volume`].
    Volume,
}

/// Why a change to a [`Series`] was rejected. A rejected change leaves the series as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesError {
    /// Bar `index` has a NaN or infinite `field`.
    NotFinite {
        /// Position of the bar in the input (for an append, the index it would get).
        index: usize,
        /// The first offending field in the order open, high, low, close, volume.
        field: Field,
    },
    /// Bar `index` has a time that is not greater than the time of the bar before it.
    TimeNotIncreasing {
        /// Position of the bar in the input (for an append, the index it would get).
        index: usize,
    },
    /// [`Series::replace_last`] was given a bar whose time differs from the last bar's time.
    TimeMismatch,
    /// [`Series::replace_last`] was called on an empty series.
    NoLastBar,
    /// [`Series::update`] was given a bar older than the last bar.
    TooOld,
    /// [`Series::prepend`] was given bars whose newest is not older than the first bar.
    TooNew,
    /// The interval is zero or negative.
    BadInterval,
    /// The price precision is greater than [`MAX_PRICE_PRECISION`].
    BadPrecision,
}

impl fmt::Display for SeriesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            SeriesError::NotFinite { index, field } => {
                write!(f, "bar {index}: {field:?} is not a finite number")
            }
            SeriesError::TimeNotIncreasing { index } => {
                write!(f, "bar {index}: time is not after the previous bar")
            }
            SeriesError::TimeMismatch => f.write_str("the bar's time is not the last bar's time"),
            SeriesError::NoLastBar => f.write_str("the series has no last bar to replace"),
            SeriesError::TooOld => f.write_str("the bar is older than the last bar"),
            SeriesError::TooNew => f.write_str("the bars are not older than the first bar"),
            SeriesError::BadInterval => f.write_str("the interval must be greater than zero"),
            SeriesError::BadPrecision => f.write_str("the price precision must be 0 to 12"),
        }
    }
}

impl std::error::Error for SeriesError {}

/// A run of consecutive bars that lie in one chunk, as one slice per column.
///
/// All slices have the same length, which is never zero. Element `k` of each slice belongs
/// to bar `start + k`.
#[derive(Debug, Clone, Copy)]
pub struct Run<'a> {
    /// Series index of the first bar in the run.
    pub start: usize,
    /// Opening times.
    pub time: &'a [i64],
    /// Open prices.
    pub open: &'a [f64],
    /// High prices.
    pub high: &'a [f64],
    /// Low prices.
    pub low: &'a [f64],
    /// Close prices.
    pub close: &'a [f64],
    /// Volumes.
    pub volume: &'a [f64],
}

impl Run<'_> {
    /// Number of bars in the run.
    pub fn len(&self) -> usize {
        self.time.len()
    }

    /// Whether the run has no bars. Runs produced by [`Series::runs`] never are empty.
    pub fn is_empty(&self) -> bool {
        self.time.is_empty()
    }

    /// Bar `k` of the run (series index `start + k`).
    pub fn bar(&self, k: usize) -> Option<Bar> {
        Some(Bar {
            time: *self.time.get(k)?,
            open: *self.open.get(k)?,
            high: *self.high.get(k)?,
            low: *self.low.get(k)?,
            close: *self.close.get(k)?,
            volume: *self.volume.get(k)?,
        })
    }
}

/// Iterator over the [`Run`]s of an index range. Created by [`Series::runs`].
#[derive(Debug, Clone)]
pub struct Runs<'a> {
    series: &'a Series,
    pos: usize,
    end: usize,
}

impl<'a> Iterator for Runs<'a> {
    type Item = Run<'a>;

    fn next(&mut self) -> Option<Run<'a>> {
        if self.pos >= self.end {
            return None;
        }
        let (chunk, from) = self.series.locate(self.pos)?;
        let to = chunk.hi.min(from + (self.end - self.pos));
        let run = Run {
            start: self.pos,
            time: chunk.time.get(from..to)?,
            open: chunk.open.get(from..to)?,
            high: chunk.high.get(from..to)?,
            low: chunk.low.get(from..to)?,
            close: chunk.close.get(from..to)?,
            volume: chunk.volume.get(from..to)?,
        };
        if run.is_empty() {
            return None;
        }
        self.pos += run.len();
        Some(run)
    }
}

/// Iterator over the bars of an index range. Created by [`Series::bars`].
#[derive(Debug, Clone)]
pub struct Bars<'a> {
    runs: Runs<'a>,
    run: Option<Run<'a>>,
    at: usize,
}

impl Iterator for Bars<'_> {
    type Item = Bar;

    #[inline]
    fn next(&mut self) -> Option<Bar> {
        loop {
            if let Some(bar) = self.run.as_ref().and_then(|run| run.bar(self.at)) {
                self.at += 1;
                return Some(bar);
            }
            self.run = Some(self.runs.next()?);
            self.at = 0;
        }
    }
}

/// One block of column storage: room for [`CHUNK_LEN`] bars in each column, allocated once
/// and never grown, so a bar never moves after it is stored. The bars in use are the slots
/// `lo..hi`. A chunk filled by appending starts at slot 0; a chunk filled by prepending ends
/// at the last slot and grows downwards.
#[derive(Debug, Clone)]
struct Chunk {
    time: Vec<i64>,
    open: Vec<f64>,
    high: Vec<f64>,
    low: Vec<f64>,
    close: Vec<f64>,
    volume: Vec<f64>,
    lo: usize,
    hi: usize,
    /// Smallest low, largest high and largest volume of the bars in use.
    min_low: f64,
    max_high: f64,
    max_volume: f64,
}

impl Chunk {
    /// An empty chunk whose bars will start at slot `at`: 0 for appending, [`CHUNK_LEN`] for
    /// prepending.
    fn new(at: usize) -> Chunk {
        Chunk {
            time: vec![0; CHUNK_LEN],
            open: vec![0.0; CHUNK_LEN],
            high: vec![0.0; CHUNK_LEN],
            low: vec![0.0; CHUNK_LEN],
            close: vec![0.0; CHUNK_LEN],
            volume: vec![0.0; CHUNK_LEN],
            lo: at,
            hi: at,
            min_low: f64::INFINITY,
            max_high: f64::NEG_INFINITY,
            max_volume: f64::NEG_INFINITY,
        }
    }

    fn len(&self) -> usize {
        self.hi - self.lo
    }

    /// Writes `bar` into slot `at` and widens the summary to include it.
    #[inline]
    fn write(&mut self, at: usize, bar: &Bar) {
        if let (Some(time), Some(open), Some(high), Some(low), Some(close), Some(volume)) = (
            self.time.get_mut(at),
            self.open.get_mut(at),
            self.high.get_mut(at),
            self.low.get_mut(at),
            self.close.get_mut(at),
            self.volume.get_mut(at),
        ) {
            *time = bar.time;
            *open = bar.open;
            *high = bar.high;
            *low = bar.low;
            *close = bar.close;
            *volume = bar.volume;
        }
        self.min_low = self.min_low.min(bar.low);
        self.max_high = self.max_high.max(bar.high);
        self.max_volume = self.max_volume.max(bar.volume);
    }

    #[inline]
    fn push_back(&mut self, bar: &Bar) {
        let at = self.hi;
        self.hi += 1;
        self.write(at, bar);
    }

    fn push_front(&mut self, bar: &Bar) {
        self.lo -= 1;
        self.write(self.lo, bar);
    }

    /// Overwrites the bar in slot `at`, which is in use.
    fn replace(&mut self, at: usize, bar: &Bar) {
        let old = (
            self.low.get(at).copied(),
            self.high.get(at).copied(),
            self.volume.get(at).copied(),
        );
        // The summary can only be narrowed by folding again, and that is needed only when
        // the old value was the extreme and the new one is not.
        let refold = old.0 == Some(self.min_low) && bar.low > self.min_low
            || old.1 == Some(self.max_high) && bar.high < self.max_high
            || old.2 == Some(self.max_volume) && bar.volume < self.max_volume;
        self.write(at, bar);
        if refold {
            self.summarize();
        }
    }

    /// Drops the oldest bar in use.
    fn pop_front(&mut self) {
        self.lo += 1;
        self.summarize();
    }

    /// Drops the newest bar in use.
    fn pop_back(&mut self) {
        self.hi -= 1;
        self.summarize();
    }

    fn summarize(&mut self) {
        let used = self.lo..self.hi;
        self.min_low = fold_min(self.low.get(used.clone()).unwrap_or(&[]));
        self.max_high = fold_max(self.high.get(used.clone()).unwrap_or(&[]));
        self.max_volume = fold_max(self.volume.get(used).unwrap_or(&[]));
    }

    #[inline]
    fn last_time(&self) -> Option<i64> {
        self.time.get(self.hi.checked_sub(1)?).copied()
    }
}

fn fold_min(values: &[f64]) -> f64 {
    values.iter().fold(f64::INFINITY, |acc, &v| acc.min(v))
}

fn fold_max(values: &[f64]) -> f64 {
    values.iter().fold(f64::NEG_INFINITY, |acc, &v| acc.max(v))
}

/// What [`Series::update`] did with a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update {
    /// The bar had the last bar's time and replaced it.
    Replaced,
    /// The bar was newer than the last bar and was appended.
    Appended,
}

/// Candles of one instrument at one interval, ordered by strictly increasing time.
///
/// Positions are plain indexes, `0` for the oldest bar. Methods that take an index range
/// clamp it to the series. A *logical index* is an `i64` that may also point before the
/// first bar or after the last one; the bars there do not exist, but they have a time,
/// extrapolated with the series interval.
///
/// Bars can be added at both ends ([`Series::update`], [`Series::prepend`]). Storage is a
/// deque of fixed blocks, so adding at either end never moves a stored bar, and finding a
/// bar by index is one division.
#[derive(Debug, Clone)]
pub struct Series {
    chunks: VecDeque<Chunk>,
    len: usize,
    interval_ms: i64,
    price_precision: Option<u8>,
    /// Updates refused because they were older than the last bar.
    rejected: u64,
    /// Trades ignored because they were older than the last bar.
    ignored_ticks: u64,
    /// The last chunk [`Series::truncate`] emptied, kept for the next bar appended.
    spare: Option<Chunk>,
}

impl Default for Series {
    fn default() -> Self {
        Series::new()
    }
}

impl Series {
    /// An empty series with [`DEFAULT_INTERVAL_MS`] and automatic price precision.
    pub fn new() -> Series {
        Series {
            chunks: VecDeque::new(),
            len: 0,
            interval_ms: DEFAULT_INTERVAL_MS,
            price_precision: None,
            rejected: 0,
            ignored_ticks: 0,
            spare: None,
        }
    }

    /// Replaces every bar, the interval and the price precision, or changes nothing.
    ///
    /// `bars` yields [`Bar`]s by value or by reference, so a slice, a vector and an iterator
    /// all work. Times must strictly increase and every price and volume must be finite.
    /// `interval_ms` must be greater than zero. `price_precision` is the number of decimals
    /// to print, `0..=12`, or `None` to let the axis decide. An empty input clears the bars.
    /// The counts of rejected updates and ignored trades are kept.
    pub fn set_bars<I>(
        &mut self,
        bars: I,
        interval_ms: i64,
        price_precision: Option<u8>,
    ) -> Result<(), SeriesError>
    where
        I: IntoIterator,
        I::Item: Borrow<Bar>,
    {
        check_interval(interval_ms)?;
        check_precision(price_precision)?;
        let mut next = Series {
            chunks: VecDeque::new(),
            len: 0,
            interval_ms,
            price_precision,
            rejected: self.rejected,
            ignored_ticks: self.ignored_ticks,
            spare: None,
        };
        for bar in bars {
            let bar = bar.borrow();
            check_bar(bar, next.len, next.last_time())?;
            next.push(bar);
        }
        *self = next;
        Ok(())
    }

    /// Adds one bar after the last one. Its time must be greater than the last bar's time.
    pub fn append(&mut self, bar: Bar) -> Result<(), SeriesError> {
        check_bar(&bar, self.len, self.last_time())?;
        self.push(&bar);
        Ok(())
    }

    /// Overwrites the last bar. The new bar must have the same time as the bar it replaces.
    pub fn replace_last(&mut self, bar: Bar) -> Result<(), SeriesError> {
        let Some(last_time) = self.last_time() else {
            return Err(SeriesError::NoLastBar);
        };
        check_finite(&bar, self.len - 1)?;
        if bar.time != last_time {
            return Err(SeriesError::TimeMismatch);
        }
        if let Some(chunk) = self.chunks.back_mut() {
            let at = chunk.hi - 1;
            chunk.replace(at, &bar);
        }
        Ok(())
    }

    /// A bar from a live feed: with the last bar's time it replaces the last bar, with a
    /// later time it is appended. An older bar is refused with [`SeriesError::TooOld`] and
    /// counted in [`Series::rejected_updates`]. An empty series takes any bar.
    pub fn update(&mut self, bar: Bar) -> Result<Update, SeriesError> {
        match self.last_time() {
            Some(last) if bar.time == last => self.replace_last(bar).map(|()| Update::Replaced),
            Some(last) if bar.time < last => {
                self.rejected = self.rejected.saturating_add(1);
                Err(SeriesError::TooOld)
            }
            _ => self.append(bar).map(|()| Update::Appended),
        }
    }

    /// Adds older bars before the first one, or changes nothing.
    ///
    /// The bars come oldest first. Their times must strictly increase and the last must be
    /// older than the current first bar; every price and volume must be finite. Bars
    /// already stored do not move, but every index grows by the number of bars added.
    pub fn prepend<I>(&mut self, bars: I) -> Result<(), SeriesError>
    where
        I: IntoIterator,
        I::IntoIter: DoubleEndedIterator + ExactSizeIterator,
        I::Item: Borrow<Bar>,
    {
        let bars = bars.into_iter();
        let count = bars.len();
        let mut added = 0;
        let mut result = Ok(());
        // Written from the newest down, each bar checked against the one stored after it.
        for (k, bar) in bars.rev().enumerate() {
            let bar = bar.borrow();
            let index = count - 1 - k;
            if let Err(error) = check_finite(bar, index) {
                result = Err(error);
                break;
            }
            if self.first_time().is_some_and(|first| bar.time >= first) {
                result = Err(if k == 0 {
                    SeriesError::TooNew
                } else {
                    SeriesError::TimeNotIncreasing { index: index + 1 }
                });
                break;
            }
            self.push_first(bar);
            added += 1;
        }
        if result.is_err() {
            for _ in 0..added {
                self.remove_first();
            }
        }
        result
    }

    /// Removes the oldest bar and returns it. Every other index goes down by one.
    pub fn remove_first(&mut self) -> Option<Bar> {
        let bar = self.first()?;
        if let Some(chunk) = self.chunks.front_mut() {
            chunk.pop_front();
            if chunk.len() == 0 {
                self.chunks.pop_front();
            }
        }
        self.len -= 1;
        Some(bar)
    }

    /// Removes the newest bar and returns it.
    pub fn remove_last(&mut self) -> Option<Bar> {
        let bar = self.last()?;
        if let Some(chunk) = self.chunks.back_mut() {
            chunk.pop_back();
            if chunk.len() == 0 {
                self.chunks.pop_back();
            }
        }
        self.len -= 1;
        Some(bar)
    }

    /// Keeps the first `len` bars and drops the newer ones; a series of `len` bars or fewer
    /// is left as it is. Costs one pass over each chunk it shortens. The last chunk it empties
    /// is kept and used again by the next bar appended, so going back and forth over a chunk
    /// boundary allocates once.
    pub fn truncate(&mut self, len: usize) {
        while self.len > len {
            let Some(chunk) = self.chunks.back_mut() else {
                break;
            };
            let drop = (self.len - len).min(chunk.len());
            chunk.hi -= drop;
            self.len -= drop;
            if chunk.len() == 0 {
                if let Some(mut empty) = self.chunks.pop_back() {
                    empty.lo = 0;
                    empty.hi = 0;
                    empty.summarize();
                    self.spare = Some(empty);
                }
            } else {
                chunk.summarize();
            }
        }
    }

    /// Removes every bar. The interval, the price precision and the counts of rejected
    /// updates and ignored trades stay.
    pub fn clear(&mut self) {
        self.chunks.clear();
        self.len = 0;
    }

    /// How many bars [`Series::update`] refused for being older than the last bar, plus
    /// those counted with [`Series::count_rejected`].
    pub fn rejected_updates(&self) -> u64 {
        self.rejected
    }

    /// Counts one update that was refused before it reached the series.
    pub fn count_rejected(&mut self) {
        self.rejected = self.rejected.saturating_add(1);
    }

    /// How many trades were ignored because they were older than the last bar. Counted by
    /// [`crate::CandleBuilder::tick`] and [`Series::count_ignored_tick`].
    pub fn ignored_ticks(&self) -> u64 {
        self.ignored_ticks
    }

    /// Counts one ignored trade.
    pub fn count_ignored_tick(&mut self) {
        self.ignored_ticks = self.ignored_ticks.saturating_add(1);
    }

    /// Sets the nominal time between two bars, in milliseconds. Must be greater than zero.
    pub fn set_interval_ms(&mut self, interval_ms: i64) -> Result<(), SeriesError> {
        check_interval(interval_ms)?;
        self.interval_ms = interval_ms;
        Ok(())
    }

    /// Sets the number of decimals to print, `0..=12`, or `None` for automatic.
    pub fn set_price_precision(&mut self, precision: Option<u8>) -> Result<(), SeriesError> {
        check_precision(precision)?;
        self.price_precision = precision;
        Ok(())
    }

    /// Nominal time between two bars, in milliseconds. Always greater than zero.
    pub fn interval_ms(&self) -> i64 {
        self.interval_ms
    }

    /// Number of decimals to print, or `None` when the axis decides.
    pub fn price_precision(&self) -> Option<u8> {
        self.price_precision
    }

    /// Number of decimals that shows the prices of this series as they are: the price
    /// precision when there is one. Otherwise the smallest `d` in `0..=`[`MAX_AUTO_PRECISION`]
    /// such that the open, high, low and close of each of the last
    /// [`DISPLAY_PRECISION_BARS`] bars equals itself rounded to `d` decimals, within a
    /// relative tolerance of 1e-9; [`MAX_AUTO_PRECISION`] when no `d` does, and
    /// [`DEFAULT_DISPLAY_PRECISION`] for an empty series.
    ///
    /// Reads up to [`DISPLAY_PRECISION_BARS`] bars, so a caller computes it once per change
    /// of the data rather than once per frame.
    pub fn display_precision(&self) -> u8 {
        if let Some(precision) = self.price_precision {
            return precision;
        }
        if self.is_empty() {
            return DEFAULT_DISPLAY_PRECISION;
        }
        let recent = self.len.saturating_sub(DISPLAY_PRECISION_BARS)..self.len;
        let mut decimals = 0;
        for bar in self.bars(recent) {
            decimals = decimals_for_bar(&bar, decimals);
        }
        decimals
    }

    /// Number of bars.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the series has no bars.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Bar at `index`, or `None` past the end.
    pub fn bar(&self, index: usize) -> Option<Bar> {
        let (chunk, at) = self.locate(index)?;
        Some(Bar {
            time: *chunk.time.get(at)?,
            open: *chunk.open.get(at)?,
            high: *chunk.high.get(at)?,
            low: *chunk.low.get(at)?,
            close: *chunk.close.get(at)?,
            volume: *chunk.volume.get(at)?,
        })
    }

    /// The oldest bar.
    pub fn first(&self) -> Option<Bar> {
        self.bar(0)
    }

    /// The newest bar.
    pub fn last(&self) -> Option<Bar> {
        self.bar(self.len.checked_sub(1)?)
    }

    /// Opening time of the bar at `index`.
    pub fn time(&self, index: usize) -> Option<i64> {
        let (chunk, at) = self.locate(index)?;
        chunk.time.get(at).copied()
    }

    /// Open price of the bar at `index`.
    pub fn open(&self, index: usize) -> Option<f64> {
        let (chunk, at) = self.locate(index)?;
        chunk.open.get(at).copied()
    }

    /// High price of the bar at `index`.
    pub fn high(&self, index: usize) -> Option<f64> {
        let (chunk, at) = self.locate(index)?;
        chunk.high.get(at).copied()
    }

    /// Low price of the bar at `index`.
    pub fn low(&self, index: usize) -> Option<f64> {
        let (chunk, at) = self.locate(index)?;
        chunk.low.get(at).copied()
    }

    /// Close price of the bar at `index`.
    pub fn close(&self, index: usize) -> Option<f64> {
        let (chunk, at) = self.locate(index)?;
        chunk.close.get(at).copied()
    }

    /// Volume of the bar at `index`.
    pub fn volume(&self, index: usize) -> Option<f64> {
        let (chunk, at) = self.locate(index)?;
        chunk.volume.get(at).copied()
    }

    /// The bars of `range` as column slices, one [`Run`] per chunk touched.
    ///
    /// This is the fast way to walk many bars: the inner loop runs over plain slices.
    pub fn runs(&self, range: Range<usize>) -> Runs<'_> {
        let (start, end) = self.clamp(range);
        Runs {
            series: self,
            pos: start,
            end,
        }
    }

    /// The bars of `range`, one at a time. Prefer [`Series::runs`] in hot loops.
    pub fn bars(&self, range: Range<usize>) -> Bars<'_> {
        Bars {
            runs: self.runs(range),
            run: None,
            at: 0,
        }
    }

    /// Number of bars whose time is less than `time`; equally, the index of the first bar at
    /// or after `time`, or `len()` when there is none.
    pub fn lower_bound(&self, time: i64) -> usize {
        let chunk_index = self
            .chunks
            .partition_point(|chunk| chunk.last_time().is_some_and(|last| last < time));
        match self.chunks.get(chunk_index) {
            Some(chunk) => {
                let used = chunk.time.get(chunk.lo..chunk.hi).unwrap_or(&[]);
                let at = chunk.lo + used.partition_point(|&t| t < time);
                (chunk_index * CHUNK_LEN + at).saturating_sub(self.head())
            }
            None => self.len,
        }
    }

    /// Index of the bar whose time is exactly `time`.
    pub fn index_of(&self, time: i64) -> Option<usize> {
        let index = self.lower_bound(time);
        (self.time(index)? == time).then_some(index)
    }

    /// Index of the newest bar whose time is at or before `time`.
    pub fn last_at_or_before(&self, time: i64) -> Option<usize> {
        let index = self.lower_bound(time);
        if self.time(index) == Some(time) {
            Some(index)
        } else {
            index.checked_sub(1)
        }
    }

    /// Index of the oldest bar whose time is at or after `time`.
    pub fn first_at_or_after(&self, time: i64) -> Option<usize> {
        let index = self.lower_bound(time);
        (index < self.len).then_some(index)
    }

    /// Time at a logical index, or `None` when the series is empty.
    ///
    /// Inside the series this is the bar's time. Before the first bar and after the last one
    /// it is extrapolated in steps of the interval, and saturates at the limits of `i64`.
    pub fn time_at(&self, logical: i64) -> Option<i64> {
        let last_index = i64::try_from(self.len.checked_sub(1)?).ok()?;
        if logical < 0 {
            let first = self.time(0)?;
            Some(extrapolate(first, i128::from(logical), self.interval_ms))
        } else if logical > last_index {
            let last = self.time(self.len - 1)?;
            let steps = i128::from(logical) - i128::from(last_index);
            Some(extrapolate(last, steps, self.interval_ms))
        } else {
            self.time(usize::try_from(logical).ok()?)
        }
    }

    /// Fractional logical index of a time, or `None` when the series is empty.
    ///
    /// The inverse of [`Series::time_at`]: a bar's time gives its index, a time between two
    /// bars is interpolated linearly, and a time outside the series is extrapolated with the
    /// interval.
    pub fn logical_index_at(&self, time: i64) -> Option<f64> {
        let first = self.time(0)?;
        let last = self.time(self.len - 1)?;
        let interval = self.interval_ms as f64;
        if time <= first {
            return Some(difference(time, first) / interval);
        }
        if time >= last {
            return Some((self.len - 1) as f64 + difference(time, last) / interval);
        }
        let before = self.last_at_or_before(time)?;
        let t0 = self.time(before)?;
        let t1 = self.time(before + 1)?;
        Some(before as f64 + difference(time, t0) / difference(t1, t0))
    }

    /// The smallest logical index whose time is at or after `time`, or `None` when the
    /// series is empty. Inside the series this is [`Series::lower_bound`].
    pub fn first_logical_at_or_after(&self, time: i64) -> Option<i64> {
        let first = self.time(0)?;
        let last = self.time(self.len - 1)?;
        let interval = i128::from(self.interval_ms);
        if time <= first {
            // Whole intervals that fit between `time` and the first bar.
            let steps = (i128::from(first) - i128::from(time)) / interval;
            return Some(saturate(-steps));
        }
        if time > last {
            let gap = i128::from(time) - i128::from(last);
            let steps = (gap + interval - 1) / interval;
            return Some(saturate(self.len as i128 - 1 + steps));
        }
        i64::try_from(self.lower_bound(time)).ok()
    }

    /// Lowest low and highest high over `range`, as `(low, high)`. `None` when the clamped
    /// range is empty.
    pub fn high_low(&self, range: Range<usize>) -> Option<(f64, f64)> {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        self.fold_chunks(range, |chunk, part| match part {
            None => {
                low = low.min(chunk.min_low);
                high = high.max(chunk.max_high);
            }
            Some(part) => {
                low = low.min(fold_min(chunk.low.get(part.clone()).unwrap_or(&[])));
                high = high.max(fold_max(chunk.high.get(part).unwrap_or(&[])));
            }
        })
        .then_some((low, high))
    }

    /// Largest volume over `range`. `None` when the clamped range is empty.
    pub fn max_volume(&self, range: Range<usize>) -> Option<f64> {
        let mut max = f64::NEG_INFINITY;
        self.fold_chunks(range, |chunk, part| match part {
            None => max = max.max(chunk.max_volume),
            Some(part) => max = max.max(fold_max(chunk.volume.get(part).unwrap_or(&[]))),
        })
        .then_some(max)
    }

    /// Visits every chunk that `range` touches. The callback gets `None` when the range
    /// covers every bar of the chunk (so its summary can be used) and the covered slots
    /// otherwise. Returns whether the clamped range had any bar.
    fn fold_chunks(
        &self,
        range: Range<usize>,
        mut visit: impl FnMut(&Chunk, Option<Range<usize>>),
    ) -> bool {
        let (start, end) = self.clamp(range);
        if start >= end {
            return false;
        }
        // Positions counted from slot 0 of the first chunk.
        let (start, end) = (start + self.head(), end + self.head());
        let first_chunk = start / CHUNK_LEN;
        let last_chunk = (end - 1) / CHUNK_LEN;
        for (offset, chunk) in self
            .chunks
            .iter()
            .enumerate()
            .skip(first_chunk)
            .take(last_chunk - first_chunk + 1)
        {
            let base = offset * CHUNK_LEN;
            let from = start.max(base + chunk.lo) - base;
            let to = end.min(base + chunk.hi) - base;
            if from == chunk.lo && to == chunk.hi {
                visit(chunk, None);
            } else {
                visit(chunk, Some(from..to));
            }
        }
        true
    }

    fn clamp(&self, range: Range<usize>) -> (usize, usize) {
        let end = range.end.min(self.len);
        (range.start.min(end), end)
    }

    /// Empty slots before the first bar in the first chunk.
    fn head(&self) -> usize {
        self.chunks.front().map_or(0, |chunk| chunk.lo)
    }

    /// The chunk that holds the bar at `index` and the bar's slot in it.
    fn locate(&self, index: usize) -> Option<(&Chunk, usize)> {
        if index >= self.len {
            return None;
        }
        let position = index + self.head();
        Some((self.chunks.get(position / CHUNK_LEN)?, position % CHUNK_LEN))
    }

    #[inline]
    fn last_time(&self) -> Option<i64> {
        self.chunks.back()?.last_time()
    }

    fn first_time(&self) -> Option<i64> {
        let chunk = self.chunks.front()?;
        chunk
            .time
            .get(chunk.lo)
            .copied()
            .filter(|_| chunk.len() > 0)
    }

    /// Stores a bar that has already been checked after the last one.
    #[inline]
    fn push(&mut self, bar: &Bar) {
        if self.chunks.back().is_none_or(|c| c.hi >= CHUNK_LEN) {
            let chunk = self.spare.take().unwrap_or_else(|| Chunk::new(0));
            self.chunks.push_back(chunk);
        }
        if let Some(chunk) = self.chunks.back_mut() {
            chunk.push_back(bar);
            self.len += 1;
        }
    }

    /// Stores a bar that has already been checked before the first one.
    fn push_first(&mut self, bar: &Bar) {
        if self.chunks.front().is_none_or(|c| c.lo == 0) {
            self.chunks.push_front(Chunk::new(CHUNK_LEN));
        }
        if let Some(chunk) = self.chunks.front_mut() {
            chunk.push_front(bar);
            self.len += 1;
        }
    }
}

/// The smallest number of decimals, at least `decimals`, that shows the four prices of
/// `bar` in full; [`MAX_AUTO_PRECISION`] when none does.
pub fn decimals_for_bar(bar: &Bar, decimals: u8) -> u8 {
    let mut decimals = decimals;
    for price in [bar.open, bar.high, bar.low, bar.close] {
        while decimals < MAX_AUTO_PRECISION && !shows_in_full(price, decimals) {
            decimals += 1;
        }
    }
    decimals
}

fn check_interval(interval_ms: i64) -> Result<(), SeriesError> {
    if interval_ms > 0 {
        Ok(())
    } else {
        Err(SeriesError::BadInterval)
    }
}

/// Whether `price` printed with `decimals` decimals is `price`, within
/// [`DISPLAY_TOLERANCE`].
fn shows_in_full(price: f64, decimals: u8) -> bool {
    let scaled = crate::num::scale10(price, i32::from(decimals));
    (scaled.round() - scaled).abs() <= DISPLAY_TOLERANCE * scaled.abs()
}

fn check_precision(precision: Option<u8>) -> Result<(), SeriesError> {
    match precision {
        Some(p) if p > MAX_PRICE_PRECISION => Err(SeriesError::BadPrecision),
        _ => Ok(()),
    }
}

#[inline]
fn check_finite(bar: &Bar, index: usize) -> Result<(), SeriesError> {
    let fields = [
        (bar.open, Field::Open),
        (bar.high, Field::High),
        (bar.low, Field::Low),
        (bar.close, Field::Close),
        (bar.volume, Field::Volume),
    ];
    match fields.iter().find(|(value, _)| !value.is_finite()) {
        Some(&(_, field)) => Err(SeriesError::NotFinite { index, field }),
        None => Ok(()),
    }
}

#[inline]
fn check_bar(bar: &Bar, index: usize, previous_time: Option<i64>) -> Result<(), SeriesError> {
    check_finite(bar, index)?;
    match previous_time {
        Some(previous) if bar.time <= previous => Err(SeriesError::TimeNotIncreasing { index }),
        _ => Ok(()),
    }
}

/// `origin + steps * interval`, saturating at the limits of `i64`.
fn extrapolate(origin: i64, steps: i128, interval_ms: i64) -> i64 {
    saturate(i128::from(origin).saturating_add(steps.saturating_mul(i128::from(interval_ms))))
}

fn saturate(value: i128) -> i64 {
    i64::try_from(value).unwrap_or(if value < 0 { i64::MIN } else { i64::MAX })
}

/// `a - b` as a float, without overflow.
fn difference(a: i64, b: i64) -> f64 {
    (i128::from(a) - i128::from(b)) as f64
}
