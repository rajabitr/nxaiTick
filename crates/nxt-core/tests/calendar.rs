//! UTC calendar fields from millisecond timestamps.

mod common;

use common::Rng;
use nxt_core::calendar::{
    days_in_month, is_leap_year, DateTime, MS_PER_DAY, MS_PER_HOUR, MS_PER_MINUTE, MS_PER_SECOND,
};

fn fields(ms: i64) -> (i64, u8, u8, u8, u8, u8, u16) {
    let d = DateTime::from_unix_ms(ms);
    (
        d.year,
        d.month,
        d.day,
        d.hour,
        d.minute,
        d.second,
        d.millisecond,
    )
}

#[test]
fn the_epoch_is_midnight_on_the_first_of_january_1970() {
    assert_eq!(fields(0), (1970, 1, 1, 0, 0, 0, 0));
}

#[test]
fn known_dates() {
    assert_eq!(fields(951_782_400_000), (2000, 2, 29, 0, 0, 0, 0));
    assert_eq!(fields(1_735_689_540_000), (2024, 12, 31, 23, 59, 0, 0));
    assert_eq!(fields(1_797_777_005_000), (2026, 12, 20, 14, 30, 5, 0));
    assert_eq!(fields(4_107_542_400_000), (2100, 3, 1, 0, 0, 0, 0));
    assert_eq!(fields(253_402_300_799_000), (9999, 12, 31, 23, 59, 59, 0));
    assert_eq!(fields(1_799_919_015_123), (2027, 1, 14, 9, 30, 15, 123));
}

#[test]
fn negative_timestamps() {
    assert_eq!(fields(-1), (1969, 12, 31, 23, 59, 59, 999));
    assert_eq!(fields(-MS_PER_DAY), (1969, 12, 31, 0, 0, 0, 0));
    assert_eq!(fields(-14_182_980_000), (1969, 7, 20, 20, 17, 0, 0));
    assert_eq!(fields(-11_670_912_000_000), (1600, 3, 1, 0, 0, 0, 0));
}

#[test]
fn far_future_and_far_past() {
    // The largest date a JavaScript `Date` holds.
    assert_eq!(fields(8_640_000_000_000_000), (275_760, 9, 13, 0, 0, 0, 0));
    assert_eq!(fields(i64::MAX), (292_278_994, 8, 17, 7, 12, 55, 807));
    assert_eq!(fields(i64::MIN), (-292_275_055, 5, 16, 16, 47, 4, 192));
}

#[test]
fn leap_years_follow_the_gregorian_rule() {
    for (year, leap) in [
        (1900, false),
        (2000, true),
        (2023, false),
        (2024, true),
        (2100, false),
        (2400, true),
        (0, true),
        (-4, true),
        (-100, false),
        (-400, true),
        (-1, false),
    ] {
        assert_eq!(is_leap_year(year), leap, "year {year}");
        assert_eq!(days_in_month(year, 2), if leap { 29 } else { 28 });
    }
}

#[test]
fn month_lengths() {
    let lengths: Vec<u8> = (1..=12).map(|m| days_in_month(2025, m)).collect();
    assert_eq!(lengths, [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
    assert_eq!(days_in_month(2025, 0), 0);
    assert_eq!(days_in_month(2025, 13), 0);
}

/// Walks eight centuries one day at a time with a calendar written the slow, obvious way.
#[test]
fn every_day_from_1600_to_2400_matches_a_naive_calendar() {
    let mut ms = -11_676_096_000_000; // 1600-01-01
    assert_eq!(fields(ms), (1600, 1, 1, 0, 0, 0, 0));
    let (mut year, mut month, mut day) = (1600_i64, 1_u8, 1_u8);
    while year < 2400 {
        let date = DateTime::from_unix_ms(ms);
        assert_eq!((date.year, date.month, date.day), (year, month, day));
        assert_eq!(DateTime::date(year, month, day).to_unix_ms(), Some(ms));
        // The last millisecond of the day is still the same day.
        let late = DateTime::from_unix_ms(ms + MS_PER_DAY - 1);
        assert_eq!((late.year, late.month, late.day), (year, month, day));
        assert_eq!((late.hour, late.minute, late.second), (23, 59, 59));

        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let length = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        day += 1;
        if day > length {
            day = 1;
            month += 1;
            if month > 12 {
                month = 1;
                year += 1;
            }
        }
        ms += MS_PER_DAY;
    }
    assert_eq!(fields(ms), (2400, 1, 1, 0, 0, 0, 0));
}

#[test]
fn fields_and_timestamp_round_trip() {
    let mut rng = Rng::new(11);
    let mut samples = vec![0, -1, 1, i64::MAX, i64::MIN, i64::MAX - 1, i64::MIN + 1];
    for _ in 0..20_000 {
        samples.push(rng.next_u64() as i64);
        samples.push(rng.int(-4_000_000_000_000, 8_000_000_000_000));
    }
    for ms in samples {
        let date = DateTime::from_unix_ms(ms);
        assert!((1..=12).contains(&date.month), "{ms}");
        assert!(date.day >= 1 && date.day <= days_in_month(date.year, date.month));
        assert!(date.hour < 24 && date.minute < 60 && date.second < 60);
        assert!(date.millisecond < 1000);
        assert_eq!(date.to_unix_ms(), Some(ms), "{date:?}");
    }
}

#[test]
fn time_of_day_fields() {
    let ms = 3 * MS_PER_HOUR + 4 * MS_PER_MINUTE + 5 * MS_PER_SECOND + 6;
    assert_eq!(fields(ms), (1970, 1, 1, 3, 4, 5, 6));
    assert_eq!(fields(ms - MS_PER_DAY), (1969, 12, 31, 3, 4, 5, 6));
}

#[test]
fn to_unix_ms_rejects_fields_out_of_range() {
    let good = DateTime::date(2025, 2, 28);
    assert!(good.to_unix_ms().is_some());
    let bad = [
        DateTime { day: 29, ..good },
        DateTime { day: 0, ..good },
        DateTime { month: 0, ..good },
        DateTime { month: 13, ..good },
        DateTime { hour: 24, ..good },
        DateTime { minute: 60, ..good },
        DateTime { second: 60, ..good },
        DateTime {
            millisecond: 1000,
            ..good
        },
        DateTime {
            year: i64::MAX,
            ..good
        },
        DateTime {
            year: i64::MIN,
            ..good
        },
        // Inside the accepted years but past the end of `i64` milliseconds.
        DateTime {
            year: 300_000_000,
            ..good
        },
        DateTime {
            year: -300_000_000,
            ..good
        },
    ];
    for date in bad {
        assert_eq!(date.to_unix_ms(), None, "{date:?}");
    }
    assert!(DateTime {
        day: 29,
        ..DateTime::date(2024, 2, 1)
    }
    .to_unix_ms()
    .is_some());
}
