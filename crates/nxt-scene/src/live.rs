//! Live data: bars and trades from a feed, history paging, the displayed interval, the
//! time zone, the symbol and the two events that tell the host about the view.
//!
//! # Rules
//!
//! - The engine keeps the **base** series. SetBars replaces it and sets the base interval;
//!   UpdateBars, PrependBars and Tick change it at either end.
//! - SetInterval chooses the displayed interval. When it differs from the base interval
//!   the engine keeps a second series resampled from the base one and shows that; when it
//!   is the base interval there is no second copy.
//! - A buffer is checked against the data before anything in it is applied, with every
//!   earlier command of the buffer taken into account. An UpdateBars whose first bar is
//!   older than the last bar, a PrependBars whose last bar is not older than the first bar,
//!   and a SetInterval that cannot be built from the base interval make the whole buffer
//!   `BadPayload`.
//! - New bars at the end move the view along when the last bar was in view, and leave the
//!   picture where it is otherwise. A replaced last bar never moves the view. Older bars
//!   at the start leave every bar on screen where it was.
//! - NeedHistory is asked once when the first visible bar comes within one plot width of
//!   the first bar, and not again until a PrependBars answers it. A PrependBars with the
//!   "no more" flag ends the asking until the next SetBars.
//! - RangeChanged is sent after every frame whose visible bars differ from those last
//!   reported.

use crate::sources::{is_chart_command, ChartCheck};
use crate::text::LAYERS;
use crate::{shown, Engine, Fit};
use nxt_core::{
    decimals_for_bar, Bar, CandleBuilder, Clamp, Clock, Period, Resampler, TickOutcome, TimeZone,
};
use nxt_protocol::{Bars, Interval, IntervalUnit, ZoneEntries, PRICE_PRECISION_AUTO};

/// NeedHistory asks for this many screens of bars at the current zoom...
pub const HISTORY_SCREENS: f64 = 2.0;
/// ...but never for fewer base bars than this...
pub const HISTORY_MIN_BARS: u32 = 300;
/// ...nor for more than this.
pub const HISTORY_MAX_BARS: u32 = 5_000;

/// Milliseconds per second.
const MS_PER_SECOND: i64 = 1_000;

/// The state of history paging.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct History {
    /// A NeedHistory was sent and no PrependBars has answered it yet.
    asked: bool,
    /// A PrependBars said that no older bars exist.
    exhausted: bool,
}

/// What a RangeChanged reports: the times of the first and last visible bars and their
/// indexes in the displayed series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Range {
    from_ms: i64,
    to_ms: i64,
    first: i32,
    last: i32,
}

/// The period of an interval. A fixed interval of a whole number of days or weeks becomes
/// that many days or weeks, so that 24 hours is the same as one day.
pub fn period_of(interval: Interval) -> Period {
    let count = i64::from(interval.count);
    let fixed = |unit_ms: i64| Period::from_interval_ms(count.saturating_mul(unit_ms));
    match interval.unit {
        IntervalUnit::Second => fixed(MS_PER_SECOND),
        IntervalUnit::Minute => fixed(60 * MS_PER_SECOND),
        IntervalUnit::Hour => fixed(3_600 * MS_PER_SECOND),
        IntervalUnit::Day => Period::Days(interval.count),
        IntervalUnit::Week => Period::Weeks(interval.count),
        IntervalUnit::Month => Period::Months(interval.count),
    }
}

/// Appends the short name of a period: `30s`, `15m`, `4h`, `1D`, `1W`, `3M`, and `250ms`
/// for a length that is not a whole number of seconds.
pub fn interval_label(out: &mut String, period: Period) {
    use core::fmt::Write;
    // Writing to a `String` cannot fail.
    let _ = match period {
        Period::Millis(ms) if ms % 3_600_000 == 0 => write!(out, "{}h", ms / 3_600_000),
        Period::Millis(ms) if ms % 60_000 == 0 => write!(out, "{}m", ms / 60_000),
        Period::Millis(ms) if ms % 1_000 == 0 => write!(out, "{}s", ms / 1_000),
        Period::Millis(ms) => write!(out, "{ms}ms"),
        Period::Days(n) => write!(out, "{n}D"),
        Period::Weeks(n) => write!(out, "{n}W"),
        Period::Months(n) => write!(out, "{n}M"),
    };
}

#[inline]
pub(crate) fn core_bar(bar: nxt_protocol::Bar) -> Bar {
    Bar {
        time: bar.time_ms,
        open: bar.open,
        high: bar.high,
        low: bar.low,
        close: bar.close,
        volume: bar.volume,
    }
}

/// The parts of the engine's data that decide whether a command fits, as a buffer would
/// leave them. Built from the engine and moved along command by command.
struct Check {
    first: Option<i64>,
    last: Option<i64>,
    base: Period,
    /// A time zone set earlier in the buffer.
    zone: Option<TimeZone>,
    session_ms: i64,
}

impl Engine {
    /// Whether every command of a decoded buffer fits the data as the commands before it
    /// in the buffer leave it. Allocates nothing unless the buffer sets a time zone or has
    /// a command about panes or sources.
    pub(crate) fn accepts(&self, commands: nxt_protocol::Commands<'_>) -> bool {
        use nxt_protocol::Command;
        // In a replay the data is the history, the bars after the cursor included.
        let data = self.history();
        let mut check = Check {
            first: data.first().map(|bar| bar.time),
            last: data.last().map(|bar| bar.time),
            base: self.base_period,
            zone: None,
            session_ms: self.session_ms,
        };
        // Panes and sources are checked only when the buffer has a command about them.
        let mut chart: Option<ChartCheck> = None;
        for command in commands {
            if is_chart_command(&command) {
                let chart = chart.get_or_insert_with(|| ChartCheck::of(self));
                if !chart.command(&command, &self.registry) {
                    return false;
                }
                continue;
            }
            match command {
                Command::SetBars {
                    interval_ms, bars, ..
                } => {
                    check.first = bars.first().map(|bar| bar.time_ms);
                    check.last = bars.last().map(|bar| bar.time_ms);
                    check.base = Period::from_interval_ms(interval_ms);
                }
                Command::UpdateBars { bars } => {
                    let (Some(first), Some(last)) = (bars.first(), bars.last()) else {
                        continue;
                    };
                    if check.last.is_some_and(|newest| first.time_ms < newest) {
                        return false;
                    }
                    check.first = check.first.or(Some(first.time_ms));
                    check.last = Some(last.time_ms);
                }
                Command::PrependBars { bars, .. } => {
                    let (Some(first), Some(last)) = (bars.first(), bars.last()) else {
                        continue;
                    };
                    if check.first.is_some_and(|oldest| last.time_ms >= oldest) {
                        return false;
                    }
                    check.first = Some(first.time_ms);
                    check.last = check.last.or(Some(last.time_ms));
                }
                Command::Tick { time_ms, .. } => {
                    let zone = check.zone.as_ref().unwrap_or(&self.zone);
                    let clock = Clock {
                        zone,
                        session_ms: check.session_ms,
                    };
                    let builder = CandleBuilder::new(check.base);
                    if builder.classify(check.last, time_ms, clock) == TickOutcome::Opened {
                        let start = builder.bar_start(time_ms, clock);
                        check.first = check.first.or(Some(start));
                        check.last = Some(start);
                    }
                }
                Command::SetInterval { interval } => {
                    if !period_of(interval).builds_from(check.base) {
                        return false;
                    }
                }
                Command::SetTimeZone { entries } => {
                    check.zone = Some(zone_of(entries).unwrap_or_default());
                }
                Command::SetSymbol {
                    session_start_seconds,
                    ..
                } => check.session_ms = i64::from(session_start_seconds) * MS_PER_SECOND,
                // A replay needs bars, and sub-bars shorter than the base bars.
                Command::ReplayStart {
                    sub_interval_ms, ..
                } if check.last.is_none()
                    || (sub_interval_ms > 0 && sub_interval_ms >= check.base.nominal_ms()) =>
                {
                    return false;
                }
                _ => {}
            }
        }
        true
    }

    /// The bucket rules of the chart: its time zone and session start.
    fn clock(&self) -> Clock<'_> {
        Clock {
            zone: &self.zone,
            session_ms: self.session_ms,
        }
    }

    /// The period shown: the displayed interval's, or the base period.
    pub(crate) fn shown_period(&self) -> Period {
        self.resampled
            .as_ref()
            .map_or(self.base_period, Resampler::period)
    }

    pub(crate) fn set_bars(&mut self, price_precision: u32, interval_ms: i64, bars: Bars<'_>) {
        // The automatic precision is a number no `u8` holds.
        let precision = u8::try_from(price_precision).ok();
        let effective = self
            .forced_precision
            .or(precision)
            .or(self.symbol_precision);
        // The decoder has checked everything the series checks, so this succeeds.
        if self
            .base
            .set_bars(bars.iter().map(core_bar), interval_ms, effective)
            .is_err()
        {
            return;
        }
        self.bars_precision = precision;
        self.base_period = Period::from_interval_ms(interval_ms);
        // A displayed interval that the new base cannot build gives way to the base.
        if self
            .interval
            .is_some_and(|interval| !period_of(interval).builds_from(self.base_period))
        {
            self.interval = None;
        }
        self.history = History::default();
        self.reset_alerts();
        self.rebuild_shown();
        self.default_view();
        self.apply_wanted_range();
    }

    pub(crate) fn update_bars(&mut self, bars: Bars<'_>) {
        if self.replaying {
            return self.replay_update_bars(bars);
        }
        // `accepts` has checked that no bar is older than the last one.
        nxt_replay::BarSink::feed(self, bars.iter().map(core_bar));
    }

    pub(crate) fn tick(&mut self, time_ms: i64, price: f64, size: f64) {
        if self.replaying {
            return self.replay_tick(time_ms, price, size);
        }
        let before = self.displayed().len();
        let interval_before = self.interval_series().len();
        let clock = Clock {
            zone: &self.zone,
            session_ms: self.session_ms,
        };
        let outcome =
            CandleBuilder::new(self.base_period).tick(&mut self.base, time_ms, price, size, clock);
        if outcome != TickOutcome::Ignored {
            self.base_changed_at_end();
            self.observe_alerts(time_ms, price);
            self.shown_changed_at_end(interval_before, before);
        }
    }

    pub(crate) fn prepend_bars(&mut self, no_more: bool, bars: Bars<'_>) {
        self.history.asked = false;
        self.history.exhausted |= no_more;
        if bars.is_empty() {
            return;
        }
        if self.replaying {
            self.replay_prepended(bars);
        }
        let was_empty = self.base.is_empty();
        let before = self.displayed().len();
        // `accepts` has checked that the bars are older than the first one.
        if self.base.prepend(bars.iter().map(core_bar)).is_err() {
            return;
        }
        let clock = Clock {
            zone: &self.zone,
            session_ms: self.session_ms,
        };
        if let Some(resampled) = &mut self.resampled {
            resampled.prepended(&self.base, bars.len(), clock);
        }
        if let Some(derived) = &mut self.derived {
            // Older bars move the first close every element is measured from.
            derived.rebuild(crate::interval_bars(&self.base, &self.resampled));
        }
        if self.base.price_precision().is_none() {
            self.price_decimals = self
                .price_decimals
                .max(self.displayed().display_precision());
        }
        let added = self.displayed().len().saturating_sub(before);
        self.sources_prepended(added);
        if was_empty {
            self.default_view();
        } else {
            // The bars on screen keep their places: positions count from the last bar.
            self.time.set_bar_count(self.displayed().len());
            self.dirty = [true; LAYERS];
        }
    }

    pub(crate) fn set_interval(&mut self, interval: Interval) {
        self.interval = Some(interval);
        self.rebuild_shown();
        self.default_view();
    }

    pub(crate) fn set_time_zone(&mut self, entries: ZoneEntries<'_>) {
        // The decoder has checked the entries, so this succeeds.
        let Ok(zone) = zone_of(entries) else {
            return;
        };
        if zone == self.zone {
            return;
        }
        self.zone = zone;
        if self.resampled.is_some() {
            self.rebuild_keeping_view();
        } else {
            self.sources_replaced();
        }
        self.dirty = [true; LAYERS];
    }

    pub(crate) fn set_symbol(&mut self, price_precision: u32, session_start: u32, name: &str) {
        self.symbol_precision = if price_precision == PRICE_PRECISION_AUTO {
            None
        } else {
            u8::try_from(price_precision).ok()
        };
        // The decoder has checked the precision, so this succeeds.
        let _ = self.base.set_price_precision(self.effective_precision());
        self.symbol.clear();
        self.symbol.push_str(name);
        let session_ms = i64::from(session_start) * MS_PER_SECOND;
        if session_ms != self.session_ms {
            self.session_ms = session_ms;
            if self.resampled.is_some() {
                self.rebuild_keeping_view();
            } else {
                self.sources_replaced();
            }
        }
        if let Some(resampled) = &mut self.resampled {
            resampled.set_price_precision(self.base.price_precision());
        }
        self.derived_precision();
        self.price_decimals = self.displayed().display_precision();
        self.write_title();
        self.dirty = [true; LAYERS];
    }

    /// Brings the displayed series up to date after the last base bar was replaced or one
    /// bar was appended, and widens the precision of the prices for it.
    pub(crate) fn base_changed_at_end(&mut self) {
        let clock = Clock {
            zone: &self.zone,
            session_ms: self.session_ms,
        };
        if let Some(resampled) = &mut self.resampled {
            resampled.last_changed(&self.base, clock);
        }
        if self.base.price_precision().is_none() {
            if let Some(bar) = self.base.last() {
                self.price_decimals = decimals_for_bar(&bar, self.price_decimals);
            }
        }
    }

    /// Moves the view along for the bars that the displayed series gained at its end since
    /// it had `before` bars.
    pub(crate) fn bars_added_at_end(&mut self, before: usize) {
        let after = self.displayed().len();
        if before == 0 && after > 0 {
            self.default_view();
            return;
        }
        self.time.bars_appended(after.saturating_sub(before));
        self.dirty = [true; LAYERS];
    }

    /// Builds the displayed series again from the base series.
    fn rebuild_shown(&mut self) {
        let wanted = self
            .interval
            .map(period_of)
            .filter(|&period| period != self.base_period);
        self.resampled = match wanted {
            None => None,
            Some(period) => {
                let mut resampled = self
                    .resampled
                    .take()
                    .filter(|resampled| resampled.period() == period)
                    .unwrap_or_else(|| Resampler::new(period));
                resampled.rebuild(&self.base, self.clock());
                Some(resampled)
            }
        };
        self.derived_rebuild();
        self.price_decimals = self.displayed().display_precision();
        self.write_title();
        self.sources_replaced();
        self.signals_interval_changed();
    }

    /// Rebuilds the displayed series after its buckets moved, keeping the right offset.
    fn rebuild_keeping_view(&mut self) {
        self.rebuild_shown();
        self.time.set_bar_count(self.displayed().len());
    }

    /// The view of new data: the last bars, with an automatic price scale.
    pub(crate) fn default_view(&mut self) {
        self.time.set_bar_count(self.displayed().len());
        self.time.fit_default();
        self.sticky = Some(Fit::Default);
        self.set_all_auto();
        self.dirty = [true; LAYERS];
    }

    /// Writes the readout's title: the symbol's name and the displayed interval, or
    /// nothing while no symbol has a name.
    fn write_title(&mut self) {
        self.title.clear();
        if self.symbol.is_empty() {
            return;
        }
        self.title.push_str(&self.symbol);
        self.title.push_str(" \u{b7} ");
        let period = self.shown_period();
        interval_label(&mut self.title, period);
    }

    /// Sends a NeedHistory when the view has come within one plot width of the first bar
    /// and no request is open.
    pub(crate) fn ask_for_history(&mut self) {
        if self.history.asked || self.history.exhausted || !self.layout.has_plot() {
            return;
        }
        let Some(first_time) = self.base.first().map(|bar| bar.time) else {
            return;
        };
        let Some((first, _)) = self.time.visible_logical_range() else {
            return;
        };
        let screen = self.time.width() / self.time.bar_spacing();
        if first as f64 > screen {
            return;
        }
        // Base bars per displayed bar, by their nominal lengths.
        let ratio = (self.shown_period().nominal_ms() as f64
            / self.base_period.nominal_ms() as f64)
            .max(1.0);
        let count = (HISTORY_SCREENS * screen * ratio)
            .round()
            .clamped(f64::from(HISTORY_MIN_BARS), f64::from(HISTORY_MAX_BARS))
            as u32;
        self.pending.need_history(first_time, count);
        self.history.asked = true;
    }

    /// Sends a RangeChanged when the visible bars differ from those last reported.
    pub(crate) fn report_range(&mut self) {
        let series = shown(&self.base, &self.resampled, &self.derived);
        let visible = self.time.visible_range();
        let Some(last) = visible.end.checked_sub(1).filter(|_| !visible.is_empty()) else {
            return;
        };
        let (Some(from_ms), Some(to_ms)) = (series.time(visible.start), series.time(last)) else {
            return;
        };
        let range = Range {
            from_ms,
            to_ms,
            first: i32::try_from(visible.start).unwrap_or(i32::MAX),
            last: i32::try_from(last).unwrap_or(i32::MAX),
        };
        if self.range != Some(range) {
            self.range = Some(range);
            self.pending
                .range_changed(range.from_ms, range.to_ms, range.first, range.last);
        }
    }
}

/// The time zone of a SetTimeZone's entries.
fn zone_of(entries: ZoneEntries<'_>) -> Result<TimeZone, nxt_core::ZoneError> {
    TimeZone::new(
        entries
            .iter()
            .map(|entry| (entry.from_ms, entry.offset_seconds)),
    )
}
