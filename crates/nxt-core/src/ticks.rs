//! Where the axes put their labels and grid lines.

use crate::calendar::{Calendar, MS_PER_DAY, MS_PER_HOUR, MS_PER_MINUTE, MS_PER_SECOND};
use crate::num::{pow10, scale10};
use crate::series::Series;
use crate::zone::TimeZone;
use crate::Clamp;

/// Usual minimum distance between two price ticks, in CSS pixels.
pub const DEFAULT_PRICE_TICK_SPACING: f64 = 48.0;
/// Usual minimum distance between two time ticks, in CSS pixels.
pub const DEFAULT_TIME_TICK_SPACING: f64 = 80.0;
/// Most ticks either axis returns.
pub const MAX_TICKS: usize = 4096;

/// Largest number of decimals [`decimals_for_step`] reports.
const MAX_STEP_DECIMALS: u8 = 18;
/// Tick multipliers beyond this are not exact in an `f64`.
const MAX_MULTIPLIER: f64 = 4_503_599_627_370_496.0; // 2^52
/// The step ladder within one decade.
const MANTISSAS: [f64; 4] = [1.0, 2.0, 2.5, 5.0];

/// Evenly spaced price levels for labels and grid lines. Created by [`price_ticks`].
///
/// The step is `1`, `2`, `2.5` or `5` times a power of ten, and every tick is a whole
/// multiple of it. Tick `i` is computed directly from its multiplier, so ticks do not drift.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceTicks {
    mantissa: f64,
    exponent: i32,
    first: i64,
    count: usize,
}

impl PriceTicks {
    const EMPTY: PriceTicks = PriceTicks {
        mantissa: 1.0,
        exponent: 0,
        first: 0,
        count: 0,
    };

    /// Distance between two ticks, in price units.
    pub fn step(&self) -> f64 {
        scale10(self.mantissa, self.exponent)
    }

    /// Number of decimals needed to print every tick exactly: `0` for a step of `5` or
    /// `250`, `1` for `2.5`, `2` for `0.25`.
    pub fn decimals(&self) -> u8 {
        let extra = i32::from(self.mantissa == 2.5);
        (extra - self.exponent).clamp(0, i32::from(u8::MAX)) as u8
    }

    /// Number of ticks.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether there is no tick.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Price of tick `i`, counted from the lowest.
    pub fn value(&self, i: usize) -> Option<f64> {
        if i >= self.count {
            return None;
        }
        Some(self.multiple(self.first + i as i64))
    }

    /// The tick prices in ascending order.
    pub fn iter(&self) -> impl Iterator<Item = f64> + '_ {
        (0..self.count).filter_map(|i| self.value(i))
    }

    /// `k` times the step. The multiplier and the mantissa multiply exactly, so the power
    /// of ten is the only rounding step.
    fn multiple(&self, k: i64) -> f64 {
        scale10(k as f64 * self.mantissa, self.exponent)
    }
}

/// Price ticks for the range `min..=max` drawn over `height` pixels, at least `min_spacing`
/// pixels apart ([`DEFAULT_PRICE_TICK_SPACING`] is the usual value).
///
/// Returns the smallest step of the 1–2–2.5–5 ladder that keeps the spacing, and the
/// multiples of it inside the range. The result is empty when the range is empty, a value
/// is not finite, or the height is not positive. At most [`MAX_TICKS`] ticks are returned.
pub fn price_ticks(min: f64, max: f64, height: f64, min_spacing: f64) -> PriceTicks {
    if !min.is_finite() || !max.is_finite() || !height.is_finite() || min >= max || height <= 0.0 {
        return PriceTicks::EMPTY;
    }
    let spacing = sanitize_spacing(min_spacing, DEFAULT_PRICE_TICK_SPACING);
    // Smallest step that keeps the spacing, before rounding up to the ladder.
    let raw = (max - min) / height * spacing;
    if !(1e-300..=1e300).contains(&raw) {
        return PriceTicks::EMPTY;
    }
    let Some((mantissa, exponent)) = ladder_step_at_least(raw) else {
        return PriceTicks::EMPTY;
    };
    let mut ticks = PriceTicks {
        mantissa,
        exponent,
        first: 0,
        count: 0,
    };
    let step = ticks.step();
    let lowest = (min / step).ceil();
    let highest = (max / step).floor();
    if lowest.abs() >= MAX_MULTIPLIER || highest.abs() >= MAX_MULTIPLIER {
        return ticks;
    }
    let mut first = lowest as i64;
    let mut last = highest as i64;
    // The two divisions round, so each end can be off by one multiple.
    if ticks.multiple(first) < min {
        first += 1;
    } else if ticks.multiple(first - 1) >= min {
        first -= 1;
    }
    if ticks.multiple(last) > max {
        last -= 1;
    } else if ticks.multiple(last + 1) <= max {
        last += 1;
    }
    if first <= last {
        ticks.first = first;
        ticks.count = usize::try_from(last - first + 1).map_or(MAX_TICKS, |n| n.min(MAX_TICKS));
    }
    ticks
}

/// Number of decimals needed to print multiples of `step`: `2` for `0.01`, `1` for `2.5`,
/// `0` for `10`. At most 18. Returns `0` when `step` is not a positive finite number.
pub fn decimals_for_step(step: f64) -> u8 {
    if !step.is_finite() || step <= 0.0 {
        return 0;
    }
    for decimals in 0..MAX_STEP_DECIMALS {
        let shifted = step * pow10(u32::from(decimals));
        // Below one half this compares the value with itself, which fails as it should.
        if (shifted - shifted.round()).abs() <= shifted * 1e-9 {
            return decimals;
        }
    }
    MAX_STEP_DECIMALS
}

/// The smallest ladder value at or above `raw`, as `(mantissa, decimal exponent)`.
fn ladder_step_at_least(raw: f64) -> Option<(f64, i32)> {
    // 2^b lies between 10^floor(0.30103 b) and ten times that, so the binary exponent gives
    // the decimal one to within a step. Starting one decade lower can only cost a few
    // extra comparisons.
    let binary_exponent = ((raw.to_bits() >> 52) & 0x7ff) as i32 - 1023;
    let start = (binary_exponent * 30_103).div_euclid(100_000) - 1;
    (start..start + 4)
        .flat_map(|exponent| MANTISSAS.iter().map(move |&mantissa| (mantissa, exponent)))
        .find(|&(mantissa, exponent)| scale10(mantissa, exponent) >= raw)
}

/// A usable minimum spacing: the default when the value is NaN, and at least one pixel.
fn sanitize_spacing(min_spacing: f64, default: f64) -> f64 {
    if min_spacing.is_nan() {
        default
    } else {
        min_spacing.clamped(1.0, 1.0e7)
    }
}

/// How much of the calendar a time tick starts. Later variants are coarser and win when
/// two ticks compete for the same space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TickLevel {
    /// A time of day inside a day. Labelled like `09:30`.
    Time,
    /// The first bar of a new day. Labelled with the day of the month, like `14`.
    Day,
    /// The first bar of a new month. Labelled like `Jan`.
    Month,
    /// The first bar of a new year. Labelled like `2027`.
    Year,
}

/// A label position on the time axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeTick {
    /// Logical index of the bar the tick sits on.
    pub index: i64,
    /// Time of that bar, milliseconds since the Unix epoch.
    pub time: i64,
    /// What the bar starts; selects the label form.
    pub level: TickLevel,
}

/// The calendar step between two time ticks.
///
/// Sub-day steps and single days are counted from midnight UTC. Steps of several days are
/// counted from the first of the month (a 7-day step ticks on the 1st, 8th, 15th and 22nd),
/// steps of several months from January, and steps of several years from year 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeStep {
    /// A number of seconds: 1, 5, 15 or 30.
    Seconds(u32),
    /// A number of minutes: 1, 5, 15 or 30.
    Minutes(u32),
    /// A number of hours: 1, 2, 4, 6 or 12.
    Hours(u32),
    /// A number of days: 1, 2, 3, 7 or 14.
    Days(u32),
    /// A number of months: 1, 3 or 6.
    Months(u32),
    /// A number of years: 1, 2 or 5 times a power of ten.
    Years(u32),
}

/// The steps below one year, finest first.
const SUB_YEAR_STEPS: [TimeStep; 21] = [
    TimeStep::Seconds(1),
    TimeStep::Seconds(5),
    TimeStep::Seconds(15),
    TimeStep::Seconds(30),
    TimeStep::Minutes(1),
    TimeStep::Minutes(5),
    TimeStep::Minutes(15),
    TimeStep::Minutes(30),
    TimeStep::Hours(1),
    TimeStep::Hours(2),
    TimeStep::Hours(4),
    TimeStep::Hours(6),
    TimeStep::Hours(12),
    TimeStep::Days(1),
    TimeStep::Days(2),
    TimeStep::Days(3),
    TimeStep::Days(7),
    TimeStep::Days(14),
    TimeStep::Months(1),
    TimeStep::Months(3),
    TimeStep::Months(6),
];

impl TimeStep {
    /// Candidate step number `n`, finest first: the sub-year steps, then 1, 2, 5, 10, 20, …
    /// years up to 500 million.
    fn candidate(n: usize) -> Option<TimeStep> {
        if let Some(&step) = SUB_YEAR_STEPS.get(n) {
            return Some(step);
        }
        let n = n - SUB_YEAR_STEPS.len();
        let decade = u32::try_from(n / 3).ok().filter(|&d| d <= 8)?;
        let mantissa = [1, 2, 5].get(n % 3)?;
        Some(TimeStep::Years(mantissa * 10u32.pow(decade)))
    }

    /// Shortest duration of one step in milliseconds, for estimating label distance.
    fn nominal_ms(self) -> f64 {
        let day = MS_PER_DAY as f64;
        match self {
            TimeStep::Seconds(n) => f64::from(n) * MS_PER_SECOND as f64,
            TimeStep::Minutes(n) => f64::from(n) * MS_PER_MINUTE as f64,
            TimeStep::Hours(n) => f64::from(n) * MS_PER_HOUR as f64,
            TimeStep::Days(n) => f64::from(n) * day,
            TimeStep::Months(3) => 90.0 * day,
            TimeStep::Months(6) => 181.0 * day,
            TimeStep::Months(n) => f64::from(n) * 28.0 * day,
            TimeStep::Years(n) => f64::from(n) * 365.0 * day,
        }
    }

    /// Length in milliseconds of a step shorter than a day; `None` for the calendar steps.
    fn intraday_ms(self) -> Option<i64> {
        match self {
            TimeStep::Seconds(n) => Some(i64::from(n) * MS_PER_SECOND),
            TimeStep::Minutes(n) => Some(i64::from(n) * MS_PER_MINUTE),
            TimeStep::Hours(n) => Some(i64::from(n) * MS_PER_HOUR),
            _ => None,
        }
    }

    /// Start of the step bucket after the one that contains `time`. `None` when it does not
    /// fit in an `i64`.
    fn next_boundary(self, calendar: Calendar, time: i64) -> Option<i64> {
        let (year, month, day) = calendar.date_of(time);
        match self {
            TimeStep::Seconds(n) => next_multiple(time, i64::from(n) * MS_PER_SECOND),
            TimeStep::Minutes(n) => next_multiple(time, i64::from(n) * MS_PER_MINUTE),
            TimeStep::Hours(n) => next_multiple(time, i64::from(n) * MS_PER_HOUR),
            TimeStep::Days(1) => next_multiple(time, MS_PER_DAY),
            TimeStep::Days(n) => {
                // Buckets start on day 1, 1 + n, 1 + 2n, … as long as a whole bucket still
                // fits in the month; the days left over join the month's last bucket.
                let n = n.max(1);
                let length = u32::from(calendar.days_in_month(year, month));
                let day = u32::from(day);
                let mut start = day.saturating_sub(1) / n * n + 1;
                if start + n - 1 > length {
                    start = start.saturating_sub(n).max(1);
                }
                let next = start + n;
                if next + n - 1 > length {
                    first_of_next_month(calendar, year, month)
                } else {
                    calendar.start_of(year, month, next as u8)
                }
            }
            TimeStep::Months(n) => {
                let n = n.max(1);
                let next = (u32::from(month).saturating_sub(1) / n + 1) * n;
                if next >= 12 {
                    calendar.start_of(year.checked_add(1)?, 1, 1)
                } else {
                    calendar.start_of(year, next as u8 + 1, 1)
                }
            }
            TimeStep::Years(n) => {
                let n = i64::from(n.max(1));
                let next = year.div_euclid(n).checked_mul(n)?.checked_add(n)?;
                calendar.start_of(next, 1, 1)
            }
        }
    }
}

fn next_multiple(time: i64, step_ms: i64) -> Option<i64> {
    time.div_euclid(step_ms)
        .checked_mul(step_ms)?
        .checked_add(step_ms)
}

fn first_of_next_month(calendar: Calendar, year: i64, month: u8) -> Option<i64> {
    if month >= 12 {
        calendar.start_of(year.checked_add(1)?, 1, 1)
    } else {
        calendar.start_of(year, month + 1, 1)
    }
}

/// The coarsest calendar field that differs between a bar and the bar before it, both
/// given in local time.
fn level_between(calendar: Calendar, previous: i64, time: i64) -> TickLevel {
    let a = calendar.date_of(previous);
    let b = calendar.date_of(time);
    if a.0 != b.0 {
        TickLevel::Year
    } else if a.1 != b.1 {
        TickLevel::Month
    } else if a.2 != b.2 {
        TickLevel::Day
    } else {
        TickLevel::Time
    }
}

/// Time ticks for the logical index range `visible` in UTC. See [`time_ticks_in_zone`].
pub fn time_ticks(
    series: &Series,
    visible: (i64, i64),
    bar_spacing: f64,
    min_spacing: f64,
    out: &mut Vec<TimeTick>,
) -> Option<TimeStep> {
    time_ticks_in_zone(
        series,
        &TimeZone::utc(),
        visible,
        bar_spacing,
        min_spacing,
        out,
    )
}

/// Time ticks for the logical index range `visible` (first and last index, as returned by
/// [`crate::TimeScale::visible_logical_range`]), at least `min_spacing` pixels apart
/// ([`DEFAULT_TIME_TICK_SPACING`] is the usual value), with calendar boundaries in `zone`.
///
/// `out` is cleared and filled with the ticks in ascending index order; passing the same
/// vector every frame avoids allocation once it is large enough. Returns the calendar step
/// that was chosen, or `None` (and no ticks) when the series is empty or the arguments
/// describe nothing to label.
///
/// The step is the finest one whose labels keep the spacing, judged by the bar spacing and
/// the series interval. Steps shorter than a day are used only when they hold a whole
/// number of bars. A bar gets a tick when it is the first bar of a step bucket in local
/// time; the indexes may lie past either end of the series, where times are extrapolated.
/// The tick's [`TickLevel`] says what the bar starts compared with the bar before it, in
/// local time. [`TimeTick::time`] stays in UTC.
///
/// Where data has gaps and ticks come closer than `min_spacing`, the ticks are thinned:
/// of close ticks the one with the higher level stays, and of equals the earlier, decided
/// in cells of a fixed number of bars counted from index 0 (see `thin`). Which bars carry
/// labels depends on the bars and the zoom, not on where the view starts: panning never
/// moves a label to another bar. The cost depends on the number of ticks, not on the
/// number of bars.
pub fn time_ticks_in_zone(
    series: &Series,
    zone: &TimeZone,
    visible: (i64, i64),
    bar_spacing: f64,
    min_spacing: f64,
    out: &mut Vec<TimeTick>,
) -> Option<TimeStep> {
    time_ticks_in_calendar(
        series,
        zone,
        Calendar::Gregorian,
        visible,
        bar_spacing,
        min_spacing,
        out,
    )
}

/// [`time_ticks_in_zone`] with the days, months and years of `calendar`: steps of days
/// count from the first of its months, steps of months from its first month, years are
/// its years, and the levels compare its fields.
pub fn time_ticks_in_calendar(
    series: &Series,
    zone: &TimeZone,
    calendar: Calendar,
    visible: (i64, i64),
    bar_spacing: f64,
    min_spacing: f64,
    out: &mut Vec<TimeTick>,
) -> Option<TimeStep> {
    out.clear();
    let (first, last) = visible;
    if first > last || series.is_empty() || !bar_spacing.is_finite() || bar_spacing <= 0.0 {
        return None;
    }
    let min_spacing = sanitize_spacing(min_spacing, DEFAULT_TIME_TICK_SPACING);
    let interval_ms = series.interval_ms();
    let interval = interval_ms as f64;
    // A step inside the day must hold a whole number of bars, or its ticks would land
    // unevenly (4-hour bars under a 6-hour step). Only an interval that fits none of the
    // steps is exempt, and then the step must still be at least one bar long.
    let fits = |ms: i64| ms % interval_ms == 0;
    let some_step_fits = SUB_YEAR_STEPS
        .iter()
        .any(|step| step.intraday_ms().is_some_and(fits));
    // Inside a day, bars follow each other at the interval. Across days, sessions and
    // weekends can leave gaps, so longer steps hold fewer bars than the interval suggests;
    // the average over the whole series accounts for that and does not change on scroll.
    let average = average_ms_per_bar(series).max(interval);
    // Ticks are collected beyond both ends, far enough that thinning sees every tick the
    // ticks in view depend on: two cells and a partial one on either side.
    let margin = cell_bars(bar_spacing, min_spacing).saturating_mul(3);
    let from = first.saturating_sub(margin);
    let to = last.saturating_add(margin);
    let collected_bars = (i128::from(to) - i128::from(from) + 1) as f64;
    // Twice as many ticks as the spacing allows means the estimate was wrong for this data.
    let expected = collected_bars * bar_spacing / min_spacing;
    let cap = ((2.0 * expected) as usize)
        .saturating_add(16)
        .min(MAX_TICKS);

    let mut candidate = 0;
    let step = loop {
        let Some(step) = TimeStep::candidate(candidate) else {
            out.clear();
            return None;
        };
        candidate += 1;
        let ms_per_bar = match step.intraday_ms() {
            Some(ms) if ms < interval_ms || (some_step_fits && !fits(ms)) => continue,
            Some(_) => interval,
            None => average,
        };
        if step.nominal_ms() / ms_per_bar * bar_spacing < min_spacing {
            continue;
        }
        if collect_ticks(series, zone, calendar, step, from, to, cap, out) {
            break step;
        }
    };
    thin(out, bar_spacing, min_spacing);
    out.retain(|tick| (first..=last).contains(&tick.index));
    Some(step)
}

/// Thins ticks that are closer than `min_spacing` pixels with a rule that looks only at
/// nearby ticks, so that the result for a tick does not depend on where collection began.
///
/// The index axis is cut into cells of `w` bars, the fewest that are `min_spacing` wide,
/// counted from index 0. Two ticks two cells apart are never too close.
///
/// 1. Each cell keeps its best tick: the highest level, and of equals the earliest.
/// 2. A tick in an even cell stays unless a tick in a neighbouring cell is too close and
///    has a higher level.
/// 3. A tick in an odd cell stays unless a tick in a neighbouring cell is too close and
///    stays by rule 2.
///
/// Whether a tick stays depends on the ticks of the two cells on either side of its own,
/// and on nothing else.
fn thin(ticks: &mut Vec<TimeTick>, bar_spacing: f64, min_spacing: f64) {
    let cells = Cells {
        w: cell_bars(bar_spacing, min_spacing),
        bar_spacing,
        min_spacing,
    };
    // Rule 1. `ticks` is in increasing index order, so a cell's ticks are adjacent.
    ticks.dedup_by(|later, earlier| {
        if cells.cell(later) != cells.cell(earlier) {
            return false;
        }
        if later.level > earlier.level {
            *earlier = *later;
        }
        true
    });
    // Decisions read the ticks as they were before any was removed. The list is compacted
    // in place, so the two ticks before the one being decided are kept aside.
    let len = ticks.len();
    let mut kept = 0;
    let mut previous: [Option<TimeTick>; 2] = [None, None];
    for at in 0..len {
        let Some(&tick) = ticks.get(at) else { break };
        let [before2, before1] = previous;
        let after1 = ticks.get(at + 1).copied();
        let after2 = ticks.get(at + 2).copied();
        let stays = if cells.cell(&tick).rem_euclid(2) == 0 {
            cells.even_stays(&tick, before1, after1)
        } else {
            let left = cells
                .rival(&tick, before1)
                .is_some_and(|other| cells.even_stays(&other, before2, Some(tick)));
            let right = cells
                .rival(&tick, after1)
                .is_some_and(|other| cells.even_stays(&other, Some(tick), after2));
            !left && !right
        };
        previous = [before1, Some(tick)];
        if stays {
            if let Some(slot) = ticks.get_mut(kept) {
                *slot = tick;
            }
            kept += 1;
        }
    }
    ticks.truncate(kept);
}

/// The cells of [`thin`].
#[derive(Clone, Copy)]
struct Cells {
    /// Bars per cell.
    w: i64,
    bar_spacing: f64,
    min_spacing: f64,
}

impl Cells {
    fn cell(&self, tick: &TimeTick) -> i64 {
        tick.index.div_euclid(self.w)
    }

    fn close(&self, a: &TimeTick, b: &TimeTick) -> bool {
        let bars = b.index.saturating_sub(a.index).saturating_abs();
        (bars as f64 * self.bar_spacing) < self.min_spacing
    }

    /// `other`, when it is the tick of a cell next to `tick`'s and too close to it.
    fn rival(&self, tick: &TimeTick, other: Option<TimeTick>) -> Option<TimeTick> {
        other.filter(|other| {
            (self.cell(other) - self.cell(tick)).abs() == 1 && self.close(tick, other)
        })
    }

    /// Rule 2, for a tick in an even cell given its two neighbours in the list.
    fn even_stays(
        &self,
        tick: &TimeTick,
        before: Option<TimeTick>,
        after: Option<TimeTick>,
    ) -> bool {
        ![self.rival(tick, before), self.rival(tick, after)]
            .into_iter()
            .flatten()
            .any(|other| other.level > tick.level)
    }
}

/// The fewest bars that are at least `min_spacing` pixels wide at `bar_spacing` pixels per
/// bar; at least 1.
fn cell_bars(bar_spacing: f64, min_spacing: f64) -> i64 {
    let mut w = (min_spacing / bar_spacing).ceil().clamped(1.0, 1e12) as i64;
    // The division may be off by one in the last bit; the comparison is what `close` uses.
    while w > 1 && ((w - 1) as f64 * bar_spacing) >= min_spacing {
        w -= 1;
    }
    while (w as f64 * bar_spacing) < min_spacing && w < 1_000_000_000_000 {
        w += 1;
    }
    w
}

/// The start of the next step bucket after `time`, in UTC, with buckets cut in local time.
fn next_boundary_in(step: TimeStep, zone: &TimeZone, calendar: Calendar, time: i64) -> Option<i64> {
    let boundary = step.next_boundary(calendar, zone.to_local(time))?;
    Some(zone.first_local_from(time.saturating_add(1), boundary))
}

/// Fills `out` with one tick per step bucket that starts inside `first..=last`. Returns
/// `false` when there would be more than `cap` ticks.
#[allow(clippy::too_many_arguments)]
fn collect_ticks(
    series: &Series,
    zone: &TimeZone,
    calendar: Calendar,
    step: TimeStep,
    first: i64,
    last: i64,
    cap: usize,
    out: &mut Vec<TimeTick>,
) -> bool {
    out.clear();
    let Some(mut time) = series.time_at(first) else {
        return true;
    };
    let mut index = first;
    // The first bar is a tick only when it starts a bucket itself.
    let before = first.checked_sub(1).and_then(|i| series.time_at(i));
    if let Some(previous) = before.filter(|&previous| previous < time) {
        if next_boundary_in(step, zone, calendar, previous).is_some_and(|b| b <= time) {
            out.push(TimeTick {
                index,
                time,
                level: level_between(calendar, zone.to_local(previous), zone.to_local(time)),
            });
        }
    }
    // Jump from bucket to bucket with the time lookup instead of visiting every bar.
    while let Some(boundary) = next_boundary_in(step, zone, calendar, time) {
        let Some(next) = series.first_logical_at_or_after(boundary) else {
            break;
        };
        if next > last || next <= index {
            break;
        }
        let Some(next_time) = series.time_at(next).filter(|&t| t >= boundary) else {
            break; // Extrapolated times have run into the end of `i64`.
        };
        if out.len() >= cap {
            return false;
        }
        out.push(TimeTick {
            index: next,
            time: next_time,
            // `time` is in the same bucket as the bar just before `next`, and a bucket
            // never spans two days, months or years unless the step itself is coarser, so
            // it gives the same level as that bar would.
            level: level_between(calendar, zone.to_local(time), zone.to_local(next_time)),
        });
        index = next;
        time = next_time;
    }
    true
}

/// Average time from one bar to the next over the whole series; zero for fewer than two bars.
fn average_ms_per_bar(series: &Series) -> f64 {
    let (Some(first), Some(last)) = (series.time_at(0), series.last()) else {
        return 0.0;
    };
    if series.len() < 2 {
        return 0.0;
    }
    (i128::from(last.time) - i128::from(first)) as f64 / (series.len() - 1) as f64
}
