//! The Jalali (Solar Hijri) calendar: dates of known days, leap years, Nowruz, and the time
//! ticks and labels it gives.

mod common;

use common::Rng;
use nxt_core::calendar::{Calendar, DateTime, MS_PER_DAY};
use nxt_core::format::{format_date_time_in, format_time_tick_in};
use nxt_core::{time_ticks_in_calendar, Bar, Series, TickLevel, TimeZone};

/// Midnight UTC of a Gregorian date.
fn gregorian(year: i64, month: u8, day: u8) -> i64 {
    DateTime::date(year, month, day).to_unix_ms().unwrap()
}

fn jalali(ms: i64) -> (i64, u8, u8) {
    Calendar::Jalali.date_of(ms)
}

#[test]
fn nowruz_falls_on_the_known_days() {
    // 1 Farvardin, by the official calendar of Iran.
    let nowruz = [
        (1354, (1975, 3, 21)),
        (1375, (1996, 3, 20)),
        (1395, (2016, 3, 20)),
        (1398, (2019, 3, 21)),
        (1399, (2020, 3, 20)),
        (1400, (2021, 3, 21)),
        (1401, (2022, 3, 21)),
        (1402, (2023, 3, 21)),
        (1403, (2024, 3, 20)),
        (1404, (2025, 3, 21)),
        (1405, (2026, 3, 21)),
        (1407, (2028, 3, 20)),
    ];
    for (year, (gy, gm, gd)) in nowruz {
        let ms = gregorian(gy, gm, gd);
        assert_eq!(jalali(ms), (year, 1, 1), "Nowruz {year}");
        assert_eq!(
            Calendar::Jalali.start_of(year, 1, 1),
            Some(ms),
            "start of {year}"
        );
        // The day before is the last day of Esfand of the year before.
        let last = Calendar::Jalali.days_in_month(year - 1, 12);
        assert_eq!(jalali(ms - 1), (year - 1, 12, last), "eve of {year}");
    }
}

#[test]
fn leap_years_have_thirty_days_in_esfand() {
    for year in [1395, 1399, 1403, 1408] {
        assert_eq!(
            Calendar::Jalali.days_in_month(year, 12),
            30,
            "{year} is leap"
        );
    }
    for year in [1398, 1400, 1401, 1402, 1404, 1405] {
        assert_eq!(
            Calendar::Jalali.days_in_month(year, 12),
            29,
            "{year} is common"
        );
    }
    // 30 Esfand 1399 and 1403.
    assert_eq!(jalali(gregorian(2021, 3, 20)), (1399, 12, 30));
    assert_eq!(jalali(gregorian(2025, 3, 20)), (1403, 12, 30));
    // 29 Esfand 1402 is followed by Nowruz 1403.
    assert_eq!(jalali(gregorian(2024, 3, 19)), (1402, 12, 29));
}

#[test]
fn known_dates() {
    assert_eq!(jalali(0), (1348, 10, 11)); // 1970-01-01
    assert_eq!(jalali(gregorian(1979, 2, 11)), (1357, 11, 22));
    assert_eq!(jalali(gregorian(2000, 1, 1)), (1378, 10, 11));
    assert_eq!(jalali(gregorian(2024, 12, 21)), (1403, 10, 1)); // 1 Dey
    assert_eq!(jalali(gregorian(2025, 9, 22)), (1404, 6, 31)); // last day of Shahrivar
    assert_eq!(jalali(gregorian(2025, 9, 23)), (1404, 7, 1)); // 1 Mehr
    assert_eq!(jalali(gregorian(2026, 12, 20)), (1405, 9, 29));
}

#[test]
fn months_have_their_lengths() {
    for month in 1..=6 {
        assert_eq!(Calendar::Jalali.days_in_month(1404, month), 31);
    }
    for month in 7..=11 {
        assert_eq!(Calendar::Jalali.days_in_month(1404, month), 30);
    }
    assert_eq!(Calendar::Jalali.days_in_month(1404, 13), 0);
    assert_eq!(Calendar::Jalali.start_of(1404, 12, 30), None);
    assert_eq!(
        Calendar::Jalali.start_of(1403, 12, 30),
        Some(gregorian(2025, 3, 20))
    );
}

#[test]
fn a_date_and_its_start_agree_for_every_day_and_far_away() {
    // Every day from 1900 to 2100, one after the other.
    let mut previous = jalali(gregorian(1899, 12, 31));
    let mut day = gregorian(1900, 1, 1);
    while day < gregorian(2100, 1, 1) {
        let date = jalali(day + 13 * 3_600_000);
        let (y, m, d) = date;
        assert_eq!(Calendar::Jalali.start_of(y, m, d), Some(day));
        let next = if previous.2 == Calendar::Jalali.days_in_month(previous.0, previous.1) {
            if previous.1 == 12 {
                (previous.0 + 1, 1, 1)
            } else {
                (previous.0, previous.1 + 1, 1)
            }
        } else {
            (previous.0, previous.1, previous.2 + 1)
        };
        assert_eq!(date, next);
        previous = date;
        day += MS_PER_DAY;
    }
    // Far outside the years of the exact rule the calendar still counts days one by one.
    let mut rng = Rng::new(7);
    for _ in 0..2_000 {
        let ms = (rng.next_u64() as i64) / 4;
        let (y, m, d) = jalali(ms);
        assert!((1..=12).contains(&m) && d >= 1 && d <= Calendar::Jalali.days_in_month(y, m));
        let start = Calendar::Jalali.start_of(y, m, d).expect("a date in range");
        assert!(start <= ms && ms - start < MS_PER_DAY, "{ms}: {y}-{m}-{d}");
    }
}

#[test]
fn gregorian_is_what_it_was() {
    assert_eq!(
        Calendar::Gregorian.date_of(gregorian(2024, 2, 29)),
        (2024, 2, 29)
    );
    assert_eq!(Calendar::Gregorian.days_in_month(2023, 2), 28);
    assert_eq!(
        Calendar::Gregorian.start_of(2026, 12, 20),
        Some(gregorian(2026, 12, 20))
    );
}

#[test]
fn labels_use_jalali_months_and_numbers() {
    let mut out = String::new();
    format_time_tick_in(
        &mut out,
        Calendar::Jalali,
        gregorian(2024, 3, 20),
        TickLevel::Year,
    );
    assert_eq!(out, "1403");
    out.clear();
    format_time_tick_in(
        &mut out,
        Calendar::Jalali,
        gregorian(2024, 4, 20),
        TickLevel::Month,
    );
    assert_eq!(out, "Ord");
    out.clear();
    format_time_tick_in(
        &mut out,
        Calendar::Jalali,
        gregorian(2024, 12, 21),
        TickLevel::Day,
    );
    assert_eq!(out, "1");
    out.clear();
    format_date_time_in(
        &mut out,
        Calendar::Jalali,
        gregorian(2025, 3, 20) + 9 * 3_600_000 + 30 * 60_000,
        60_000,
    );
    assert_eq!(out, "1403-12-30 09:30");
    out.clear();
    format_date_time_in(
        &mut out,
        Calendar::Jalali,
        gregorian(2025, 3, 21),
        MS_PER_DAY,
    );
    assert_eq!(out, "1404-01-01");
}

#[test]
fn ticks_start_jalali_months_and_years() {
    // Daily bars from 1402-12-01 to 1404-02-10: the Jalali month and year boundaries get
    // the ticks.
    let start = gregorian(2024, 2, 20);
    let bars: Vec<Bar> = (0..450)
        .map(|i| Bar {
            time: start + i * MS_PER_DAY,
            open: 1.0,
            high: 1.0,
            low: 1.0,
            close: 1.0,
            volume: 0.0,
        })
        .collect();
    let mut series = Series::new();
    series.set_bars(bars, MS_PER_DAY, None).unwrap();
    let mut ticks = Vec::new();
    time_ticks_in_calendar(
        &series,
        &TimeZone::utc(),
        Calendar::Jalali,
        (0, 449),
        2.0,
        50.0,
        &mut ticks,
    );
    assert!(!ticks.is_empty());
    for tick in &ticks {
        let (_, _, day) = jalali(tick.time);
        assert_eq!(day, 1, "a month tick on the first of a Jalali month");
    }
    let year = ticks
        .iter()
        .find(|tick| tick.level == TickLevel::Year)
        .expect("Nowruz 1403 is in view");
    assert_eq!(year.time, gregorian(2024, 3, 20));
}
