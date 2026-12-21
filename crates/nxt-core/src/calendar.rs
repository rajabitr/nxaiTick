//! UTC calendar arithmetic on millisecond timestamps.
//!
//! Times are `i64` milliseconds since 1970-01-01 00:00:00 UTC. The calendar is the
//! proleptic Gregorian calendar; there are no leap seconds and no time zones.

/// Milliseconds in one second.
pub const MS_PER_SECOND: i64 = 1_000;
/// Milliseconds in one minute.
pub const MS_PER_MINUTE: i64 = 60_000;
/// Milliseconds in one hour.
pub const MS_PER_HOUR: i64 = 3_600_000;
/// Milliseconds in one day.
pub const MS_PER_DAY: i64 = 86_400_000;

/// Largest absolute year [`DateTime::to_unix_ms`] accepts. Every `i64` timestamp lies inside it.
const MAX_ABS_YEAR: i64 = 400_000_000;

/// A UTC date and time of day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    /// Calendar year; `0` is 1 BC, negative years are earlier.
    pub year: i64,
    /// Month, `1..=12`.
    pub month: u8,
    /// Day of the month, `1..=31`.
    pub day: u8,
    /// Hour, `0..=23`.
    pub hour: u8,
    /// Minute, `0..=59`.
    pub minute: u8,
    /// Second, `0..=59`.
    pub second: u8,
    /// Millisecond, `0..=999`.
    pub millisecond: u16,
}

impl DateTime {
    /// Splits a timestamp into its UTC fields. Works for every `i64`, including negative ones.
    pub fn from_unix_ms(ms: i64) -> DateTime {
        let days = ms.div_euclid(MS_PER_DAY);
        let in_day = ms.rem_euclid(MS_PER_DAY);
        let (year, month, day) = civil_from_days(days);
        DateTime {
            year,
            month,
            day,
            hour: (in_day / MS_PER_HOUR) as u8,
            minute: (in_day / MS_PER_MINUTE % 60) as u8,
            second: (in_day / MS_PER_SECOND % 60) as u8,
            millisecond: (in_day % MS_PER_SECOND) as u16,
        }
    }

    /// Midnight at the start of a calendar day.
    pub fn date(year: i64, month: u8, day: u8) -> DateTime {
        DateTime {
            year,
            month,
            day,
            hour: 0,
            minute: 0,
            second: 0,
            millisecond: 0,
        }
    }

    /// The timestamp of these fields, or `None` when a field is out of range (for example
    /// February 30) or the result does not fit in an `i64`.
    pub fn to_unix_ms(&self) -> Option<i64> {
        if !(-MAX_ABS_YEAR..=MAX_ABS_YEAR).contains(&self.year)
            || !(1..=12).contains(&self.month)
            || self.day < 1
            || self.day > days_in_month(self.year, self.month)
            || self.hour > 23
            || self.minute > 59
            || self.second > 59
            || self.millisecond > 999
        {
            return None;
        }
        let days = days_from_civil(self.year, self.month, self.day);
        let in_day = i64::from(self.hour) * MS_PER_HOUR
            + i64::from(self.minute) * MS_PER_MINUTE
            + i64::from(self.second) * MS_PER_SECOND
            + i64::from(self.millisecond);
        // The day count alone can reach below `i64::MIN` before the time of day is added.
        i64::try_from(i128::from(days) * i128::from(MS_PER_DAY) + i128::from(in_day)).ok()
    }
}

/// Whether `year` has a February 29.
pub fn is_leap_year(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

/// Number of days in a month. Returns `0` when `month` is not in `1..=12`.
pub fn days_in_month(year: i64, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Day count since 1970-01-01 of a valid calendar date with `|year| <= MAX_ABS_YEAR`.
///
/// The year is shifted to start in March, so the leap day is the last day of the shifted
/// year, and 400-year eras (146,097 days each) are counted whole.
pub(crate) fn days_from_civil(year: i64, month: u8, day: u8) -> i64 {
    let month = i64::from(month);
    let shifted_year = if month <= 2 { year - 1 } else { year };
    let era = shifted_year.div_euclid(400);
    let year_of_era = shifted_year.rem_euclid(400);
    let month_from_march = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Calendar date of a day count since 1970-01-01. The inverse of [`days_from_civil`].
///
/// `days` must come from an `i64` millisecond timestamp, which keeps every step in range.
pub(crate) fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month as u8, day as u8)
}

/// The calendar that dates are written in and that the time axis counts months and years
/// in. Times of day and time zones are the same in every calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Calendar {
    /// The proleptic Gregorian calendar.
    #[default]
    Gregorian,
    /// The Solar Hijri (Jalali, Persian) calendar of Iran: the year starts at Nowruz,
    /// months 1 to 6 have 31 days, 7 to 11 have 30, and month 12 (Esfand) has 29, or 30
    /// in a leap year.
    ///
    /// Years −61 to 3177 (Gregorian 560 to 3798) follow the leap rule of the official
    /// calendar, as the break-year algorithm of Borkowski computes it (the rule of the
    /// widely used `jalaali` libraries). Outside them every year starts
    /// `floor(k × 1,029,983 / 2,820)` days after the start of the nearest of those years,
    /// `k` years away: years of 365 or 366 days with the mean length of the 2,820-year cycle.
    Jalali,
}

/// The first and the last Jalali year of the exact leap rule.
pub const JALALI_EXACT_YEARS: (i64, i64) = (-61, 3177);

/// The years at which the leap pattern of the Jalali calendar changes.
const JALALI_BREAKS: [i64; 20] = [
    -61, 9, 38, 199, 426, 686, 756, 818, 1111, 1181, 1210, 1635, 2060, 2097, 2192, 2262, 2324,
    2394, 2456, 3178,
];

/// Days of a 2,820-year Jalali cycle.
const JALALI_CYCLE_DAYS: i128 = 1_029_983;
/// Years of that cycle.
const JALALI_CYCLE_YEARS: i128 = 2_820;

/// The day of March of the Gregorian year `jy + 621` on which Jalali year `jy` starts. `jy`
/// must be in [`JALALI_EXACT_YEARS`].
fn jalali_march_day(jy: i64) -> i64 {
    let gy = jy + 621;
    let mut leap_j: i64 = -14;
    let mut jp = JALALI_BREAKS[0];
    let mut jump = 0;
    for &jm in &JALALI_BREAKS[1..] {
        jump = jm - jp;
        if jy < jm {
            break;
        }
        leap_j += jump / 33 * 8 + jump % 33 / 4;
        jp = jm;
    }
    let n = jy - jp;
    leap_j += n / 33 * 8 + (n % 33 + 3) / 4;
    if jump % 33 == 4 && jump - n == 4 {
        leap_j += 1;
    }
    let leap_g = gy / 4 - (gy / 100 + 1) * 3 / 4 - 150;
    20 + leap_j - leap_g
}

/// Day number (since 1970-01-01) of 1 Farvardin of Jalali year `jy`.
fn nowruz(jy: i64) -> i64 {
    let (first, last) = JALALI_EXACT_YEARS;
    let edge = jy.clamp(first, last);
    let start = days_from_civil(edge + 621, 3, 1) + jalali_march_day(edge) - 1;
    if edge == jy {
        return start;
    }
    let k = i128::from(jy) - i128::from(edge);
    let offset = (k * JALALI_CYCLE_DAYS).div_euclid(JALALI_CYCLE_YEARS);
    (i128::from(start) + offset) as i64
}

/// The Jalali year that day number `days` is in.
fn jalali_year_of(days: i64) -> i64 {
    let (first, last) = JALALI_EXACT_YEARS;
    let mut jy = if days < nowruz(first) {
        let back = i128::from(nowruz(first)) - i128::from(days);
        first - ((back * JALALI_CYCLE_YEARS).div_euclid(JALALI_CYCLE_DAYS) as i64)
    } else if days >= nowruz(last) {
        let ahead = i128::from(days) - i128::from(nowruz(last));
        last + ((ahead * JALALI_CYCLE_YEARS).div_euclid(JALALI_CYCLE_DAYS) as i64)
    } else {
        civil_from_days(days).0 - 621
    };
    // The estimate is at most a year or two off.
    while nowruz(jy) > days {
        jy -= 1;
    }
    while nowruz(jy + 1) <= days {
        jy += 1;
    }
    jy
}

impl Calendar {
    /// Year, month and day of the day (in UTC) that the timestamp `ms` falls on. Pass a
    /// local time to get a local date.
    pub fn date_of(self, ms: i64) -> (i64, u8, u8) {
        let days = ms.div_euclid(MS_PER_DAY);
        match self {
            Calendar::Gregorian => civil_from_days(days),
            Calendar::Jalali => {
                let year = jalali_year_of(days);
                let day_of_year = days - nowruz(year);
                let (month, day) = if day_of_year < 186 {
                    (day_of_year / 31 + 1, day_of_year % 31 + 1)
                } else {
                    let rest = day_of_year - 186;
                    ((rest / 30 + 7).min(12), rest - (rest / 30).min(5) * 30 + 1)
                };
                (year, month as u8, day as u8)
            }
        }
    }

    /// Number of days in a month of this calendar; 0 when `month` is not in `1..=12`.
    pub fn days_in_month(self, year: i64, month: u8) -> u8 {
        match self {
            Calendar::Gregorian => days_in_month(year, month),
            Calendar::Jalali => match month {
                1..=6 => 31,
                7..=11 => 30,
                12 => (nowruz(year.saturating_add(1)) - nowruz(year) - 336) as u8,
                _ => 0,
            },
        }
    }

    /// Midnight UTC at the start of a day of this calendar, or `None` when the date does not
    /// exist or is out of the range of an `i64` timestamp.
    pub fn start_of(self, year: i64, month: u8, day: u8) -> Option<i64> {
        match self {
            Calendar::Gregorian => DateTime::date(year, month, day).to_unix_ms(),
            Calendar::Jalali => {
                if !(-MAX_ABS_YEAR..=MAX_ABS_YEAR).contains(&year)
                    || day < 1
                    || day > self.days_in_month(year, month)
                {
                    return None;
                }
                let month = i64::from(month);
                let day_of_year = if month <= 7 {
                    (month - 1) * 31
                } else {
                    186 + (month - 7) * 30
                } + i64::from(day)
                    - 1;
                let days = i128::from(nowruz(year)) + i128::from(day_of_year);
                i64::try_from(days * i128::from(MS_PER_DAY)).ok()
            }
        }
    }
}
