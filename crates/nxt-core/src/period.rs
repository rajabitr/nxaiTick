//! Bar periods and the buckets they cut time into.
//!
//! A [`Period`] says which bucket an instant falls in. Buckets depend on the chart's time
//! zone and on the session start, the local time of day at which a trading day begins.
//!
//! # Rules
//!
//! - The trading day `d` starts at the instant `B(d)`, the first instant whose local time
//!   is day `d` at the session start. Local time is UTC plus the zone's offset, so a day is
//!   23 or 25 hours long across a daylight-saving change. A local start time skipped by a
//!   forward jump gives the instant of the jump; one repeated by a backward jump gives its
//!   first occurrence.
//! - [`Period::Millis`]: buckets of that length aligned to the Unix epoch plus the session
//!   start, in UTC: bucket `k` starts at `session + k × length`. The time zone plays no
//!   part, so bars built from trades line up with the bars an exchange sends whatever zone
//!   the chart shows. With a session start of 0 this is plain alignment to the epoch.
//! - [`Period::Days`]: `n` trading days, counted from day 0 (1970-01-01).
//! - [`Period::Weeks`]: `n` weeks of trading days starting on Monday, counted from the
//!   week of 1969-12-29.
//! - [`Period::Months`]: `n` calendar months of trading days, counted from January of
//!   year 0.
//!
//! A bucket's bar has the bucket's start as its time. Every calculation is integer
//! arithmetic, so results are the same on every target.

use crate::calendar::{civil_from_days, days_from_civil, MS_PER_DAY};
use crate::zone::TimeZone;

/// Milliseconds in one week.
pub const MS_PER_WEEK: i64 = 7 * MS_PER_DAY;

/// Instants are clamped to this range before bucketing, about 270,000 years either side
/// of 1970, so that no step overflows.
const SAFE_MS: i64 = 8_640_000_000_000_000;

/// How long one bar lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    /// A fixed number of milliseconds, greater than zero.
    Millis(i64),
    /// A number of trading days, at least 1.
    Days(u32),
    /// A number of weeks, at least 1.
    Weeks(u32),
    /// A number of calendar months, at least 1.
    Months(u32),
}

impl Period {
    /// The period of a base series loaded with this interval: whole weeks become
    /// [`Period::Weeks`], whole days [`Period::Days`], anything else [`Period::Millis`].
    /// Values below 1 become 1 millisecond.
    pub fn from_interval_ms(interval_ms: i64) -> Period {
        let ms = interval_ms.max(1);
        if ms % MS_PER_WEEK == 0 {
            if let Ok(n) = u32::try_from(ms / MS_PER_WEEK) {
                return Period::Weeks(n);
            }
        }
        if ms % MS_PER_DAY == 0 {
            if let Ok(n) = u32::try_from(ms / MS_PER_DAY) {
                return Period::Days(n);
            }
        }
        Period::Millis(ms)
    }

    /// Typical length in milliseconds: the length for [`Period::Millis`], `n` days, `7n`
    /// days, and `30n` days for months. Used to space bars that do not exist yet.
    pub fn nominal_ms(self) -> i64 {
        match self {
            Period::Millis(ms) => ms.max(1),
            Period::Days(n) => i64::from(n.max(1)) * MS_PER_DAY,
            Period::Weeks(n) => i64::from(n.max(1)) * MS_PER_WEEK,
            Period::Months(n) => i64::from(n.max(1)) * 30 * MS_PER_DAY,
        }
    }

    /// Whether bars of this period can be built from bars of `base`: every bucket of
    /// `self` is a whole number of buckets of `base`.
    ///
    /// - Equal periods always are.
    /// - Milliseconds from milliseconds: a multiple of the base.
    /// - Days, weeks or months from milliseconds: the base divides a day.
    /// - Days from days, weeks from weeks, months from months: a multiple of the base.
    /// - Weeks or months from single days.
    pub fn builds_from(self, base: Period) -> bool {
        if self == base {
            return true;
        }
        match (base, self) {
            (Period::Millis(b), Period::Millis(l)) => b > 0 && l > 0 && l % b == 0,
            (Period::Millis(b), _) => b > 0 && MS_PER_DAY % b == 0,
            (Period::Days(n), Period::Days(m)) => n > 0 && m % n == 0,
            (Period::Days(1), Period::Weeks(_) | Period::Months(_)) => true,
            (Period::Weeks(n), Period::Weeks(m)) => n > 0 && m % n == 0,
            (Period::Months(n), Period::Months(m)) => n > 0 && m % n == 0,
            _ => false,
        }
    }

    /// The bucket that holds the instant `time`, as `(start, end)` with
    /// `start <= time < end` (time clamped to a safe range of about ±270,000 years).
    pub fn bucket(self, time: i64, zone: &TimeZone, session_ms: i64) -> (i64, i64) {
        let t = time.clamp(-SAFE_MS, SAFE_MS);
        let session = session_ms.rem_euclid(MS_PER_DAY);
        match self {
            Period::Millis(length) => {
                let length = length.max(1);
                let start = (t - session).div_euclid(length) * length + session;
                (start, start.saturating_add(length))
            }
            Period::Days(n) => {
                let n = i64::from(n.max(1));
                let (day, _) = trading_day(t, zone, session);
                let first = day.div_euclid(n) * n;
                days_bucket(first, first + n, zone, session)
            }
            Period::Weeks(n) => {
                let n = i64::from(n.max(1));
                let (day, _) = trading_day(t, zone, session);
                // Day 0 is a Thursday, so Monday-based weeks start on day 7k - 3.
                let week = (day + 3).div_euclid(7);
                let first = week.div_euclid(n) * n * 7 - 3;
                days_bucket(first, first + 7 * n, zone, session)
            }
            Period::Months(n) => {
                let n = i64::from(n.max(1));
                let (day, _) = trading_day(t, zone, session);
                let (year, month, _) = civil_from_days(day);
                let index = year * 12 + i64::from(month) - 1;
                let first = index.div_euclid(n) * n;
                days_bucket(
                    month_first_day(first),
                    month_first_day(first + n),
                    zone,
                    session,
                )
            }
        }
    }

    /// The start of the bucket that holds `time`. See [`Period::bucket`].
    pub fn bucket_start(self, time: i64, zone: &TimeZone, session_ms: i64) -> i64 {
        self.bucket(time, zone, session_ms).0
    }
}

/// The instants at which trading days `first` and `last` start.
fn days_bucket(first: i64, last: i64, zone: &TimeZone, session: i64) -> (i64, i64) {
    (
        day_start_at(first, zone, session),
        day_start_at(last, zone, session),
    )
}

/// Day count of the first day of month `index` (`year * 12 + month - 1`).
fn month_first_day(index: i64) -> i64 {
    let year = index.div_euclid(12);
    let month = index.rem_euclid(12) as u8 + 1;
    days_from_civil(year, month, 1)
}

/// The instant trading day `day` starts.
fn day_start_at(day: i64, zone: &TimeZone, session: i64) -> i64 {
    zone.first_at_or_after_local(day * MS_PER_DAY + session)
}

/// The trading day that holds `t`, and its start.
fn trading_day(t: i64, zone: &TimeZone, session: i64) -> (i64, i64) {
    let mut day = (zone.to_local(t) - session).div_euclid(MS_PER_DAY);
    let mut start = day_start_at(day, zone, session);
    // The local guess is at most a day off; offsets never exceed 18 hours.
    for _ in 0..4 {
        if start > t {
            day -= 1;
            start = day_start_at(day, zone, session);
        } else {
            let next = day_start_at(day + 1, zone, session);
            if next <= t {
                day += 1;
                start = next;
            } else {
                break;
            }
        }
    }
    (day, start)
}
