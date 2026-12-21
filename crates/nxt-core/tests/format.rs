//! Label text: prices, volumes, dates and times.
//!
//! The reference values here are worked out with `powi`, which the crate's `clippy.toml`
//! forbids in library code for determinism; a test runs on one target only.
#![allow(clippy::disallowed_methods)]

mod common;

use common::Rng;
use nxt_core::calendar::{DateTime, MS_PER_DAY, MS_PER_HOUR, MS_PER_MINUTE};
use nxt_core::format::MAX_DECIMALS;
use nxt_core::{format_date_time, format_price, format_time_tick, format_volume, TickLevel};

fn price(value: f64, decimals: u8) -> String {
    let mut out = String::new();
    format_price(&mut out, value, decimals);
    out
}

fn volume(value: f64) -> String {
    let mut out = String::new();
    format_volume(&mut out, value);
    out
}

fn tick(time: i64, level: TickLevel) -> String {
    let mut out = String::new();
    format_time_tick(&mut out, time, level);
    out
}

fn date_time(time: i64, interval: i64) -> String {
    let mut out = String::new();
    format_date_time(&mut out, time, interval);
    out
}

fn at(year: i64, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> i64 {
    DateTime {
        hour,
        minute,
        second,
        ..DateTime::date(year, month, day)
    }
    .to_unix_ms()
    .expect("a valid date")
}

#[test]
fn prices_have_exactly_the_requested_decimals() {
    assert_eq!(price(1234.5, 2), "1234.50");
    assert_eq!(price(1234.5, 0), "1235");
    assert_eq!(price(46_123.456, 1), "46123.5");
    assert_eq!(price(46_123.456, 3), "46123.456");
    assert_eq!(price(7.0, 0), "7");
    assert_eq!(price(7.0, 4), "7.0000");
    assert_eq!(price(0.00012, 5), "0.00012");
    assert_eq!(price(0.00012, 4), "0.0001");
    assert_eq!(price(0.00012, 3), "0.000");
    assert_eq!(price(1.0e-7, 8), "0.00000010");
    assert_eq!(price(123_456.789, 12), "123456.789000000004");
    assert_eq!(price(-1234.5, 2), "-1234.50");
    assert_eq!(price(-0.25, 1), "-0.3");
}

#[test]
fn zero_never_has_a_minus_sign() {
    assert_eq!(price(0.0, 2), "0.00");
    assert_eq!(price(-0.0, 2), "0.00");
    assert_eq!(price(-0.0, 0), "0");
    assert_eq!(price(-0.001, 2), "0.00");
    assert_eq!(price(-0.004999, 2), "0.00");
    assert_eq!(price(-0.4, 0), "0");
    assert_eq!(price(-5.0e-324, 18), "0.000000000000000000");
    // As soon as a digit survives, the sign does too.
    assert_eq!(price(-0.005, 2), "-0.01");
    assert_eq!(price(-0.5, 0), "-1");
}

#[test]
fn rounding_is_to_nearest_with_exact_halves_away_from_zero() {
    // Exact halves.
    assert_eq!(price(0.125, 2), "0.13");
    assert_eq!(price(-0.125, 2), "-0.13");
    assert_eq!(price(0.5, 0), "1");
    assert_eq!(price(1.5, 0), "2");
    assert_eq!(price(2.5, 0), "3");
    assert_eq!(price(0.375, 2), "0.38");
    // Decimal literals that are stored a little below or above the half.
    assert_eq!(price(1.005, 2), "1.00"); // 1.00499999999999989…
    assert_eq!(price(1.115, 2), "1.11"); // 1.11499999999999999…
    assert_eq!(price(0.285, 2), "0.28"); // 0.28499999999999997…
    assert_eq!(price(12.345, 2), "12.35"); // 12.34500000000000063…
    assert_eq!(price(0.005, 2), "0.01"); // 0.00500000000000000010…
                                         // A carry into the whole part.
    assert_eq!(price(999.995, 2), "1000.00"); // 999.99500000000000454…
    assert_eq!(price(0.999, 2), "1.00");
    assert_eq!(price(9.9999, 3), "10.000");
    assert_eq!(price(99.5, 0), "100");
    assert_eq!(price(0.99, 1), "1.0");
    assert_eq!(price(0.94, 1), "0.9");
}

#[test]
fn all_eighteen_decimals_are_exact() {
    assert_eq!(MAX_DECIMALS, 18);
    assert_eq!(price(0.1, 18), "0.100000000000000006");
    assert_eq!(price(0.5, 18), "0.500000000000000000");
    assert_eq!(price(1.0e-18, 18), "0.000000000000000001");
    assert_eq!(price(4.0e-19, 18), "0.000000000000000000");
    assert_eq!(price(6.0e-19, 18), "0.000000000000000001");
    assert_eq!(price(5.0e-324, 18), "0.000000000000000000");
    assert_eq!(price(f64::MIN_POSITIVE, 18), "0.000000000000000000");
    assert_eq!(price(1.0 - f64::EPSILON / 2.0, 18), "0.999999999999999889");
    assert_eq!(price(1.0 - f64::EPSILON / 2.0, 15), "1.000000000000000");
    assert_eq!(price(1.0 - f64::EPSILON / 2.0, 16), "0.9999999999999999");
    // More decimals than the maximum are cut to the maximum.
    assert_eq!(price(1.5, 19), "1.500000000000000000");
    assert_eq!(price(1.5, 255), "1.500000000000000000");
}

#[test]
fn large_prices_keep_plain_digits_up_to_1e18() {
    assert_eq!(price(1.0e15, 2), "1000000000000000.00");
    assert_eq!(price(123_456_789_012_345_680.0, 0), "123456789012345680");
    assert_eq!(price(9.0e17, 1), "900000000000000000.0");
    assert_eq!(price(999_999_999_999_999_900.0, 2), "999999999999999872.00");
    assert_eq!(price(9_007_199_254_740_993.0, 0), "9007199254740992");
    // The largest magnitude that still has a half: 2^51 + 0.5.
    assert_eq!(price(2_251_799_813_685_248.5, 1), "2251799813685248.5");
    assert_eq!(price(2_251_799_813_685_248.5, 0), "2251799813685249");
}

#[test]
fn huge_prices_fall_back_to_an_exponent() {
    assert_eq!(price(1.0e18, 2), "1.00e18");
    assert_eq!(price(1.0e18, 0), "1.00e18");
    assert_eq!(price(-1.0e18, 2), "-1.00e18");
    assert_eq!(price(1.234e19, 2), "1.23e19");
    assert_eq!(price(1.0e19, 2), "1.00e19");
    assert_eq!(price(1.0e22, 2), "1.00e22");
    assert_eq!(price(9.999e20, 2), "1.00e21");
    assert_eq!(price(9.994e20, 2), "9.99e20");
    assert_eq!(price(1.5e300, 2), "1.50e300");
    assert_eq!(price(f64::MAX, 2), "1.80e308");
    assert_eq!(price(-f64::MAX, 8), "-1.80e308");
    assert_eq!(price(1.0e308, 2), "1.00e308");
    assert_eq!(price(2.0e22, 2), "2.00e22");
}

#[test]
fn values_that_are_not_numbers_print_as_words() {
    assert_eq!(price(f64::NAN, 2), "NaN");
    assert_eq!(price(f64::INFINITY, 2), "inf");
    assert_eq!(price(f64::NEG_INFINITY, 2), "-inf");
    assert_eq!(volume(f64::NAN), "NaN");
    assert_eq!(volume(f64::INFINITY), "inf");
    assert_eq!(volume(f64::NEG_INFINITY), "-inf");
}

/// The digits after position `decimals` of the exact value, to tell exact halves apart.
fn is_exact_half(value: f64, decimals: usize) -> bool {
    let long = format!("{:.*}", decimals + 60, value.abs());
    let tail = &long[long.len() - 60..];
    tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0')
}

#[test]
fn prices_agree_with_the_standard_library_except_on_exact_halves() {
    let mut rng = Rng::new(51);
    let mut compared = 0;
    for round in 0..60_000 {
        let decimals = rng.below(19) as u8;
        let magnitude =
            [1.0e-9, 1.0e-4, 1.0, 100.0, 50_000.0, 1.0e9, 1.0e15][rng.below(7) as usize];
        let mut value = rng.float(-1.0, 1.0) * magnitude;
        if round % 4 == 0 {
            // Short decimal fractions, where halves and carries live.
            let digits = rng.below(6) as i32;
            value = (value * 10f64.powi(digits)).round() / 10f64.powi(digits);
        }
        if round % 16 == 0 {
            // Dyadic fractions are stored exactly, so they hit exact halves often.
            value = (value * 64.0).round() / 64.0;
        }
        let ours = price(value, decimals);
        let mut standard = format!("{:.*}", usize::from(decimals), value);
        if standard.bytes().all(|b| matches!(b, b'-' | b'0' | b'.')) {
            standard = standard.trim_start_matches('-').to_string();
        }
        if is_exact_half(value, usize::from(decimals)) {
            // The standard library rounds halves to even; this crate rounds them away
            // from zero, so the last digit is never smaller in magnitude.
            let ours_number: f64 = ours.parse().unwrap();
            let standard_number: f64 = standard.parse().unwrap();
            assert!(
                ours_number.abs() >= standard_number.abs(),
                "{value} at {decimals}"
            );
        } else {
            assert_eq!(ours, standard, "{value} at {decimals}");
            compared += 1;
        }
    }
    assert!(compared > 55_000);
}

#[test]
fn formatting_appends_and_reuses_the_buffer() {
    let mut out = String::with_capacity(128);
    let pointer = out.as_ptr();
    out.push_str("O ");
    format_price(&mut out, 46_250.5, 2);
    out.push_str(" V ");
    format_volume(&mut out, 1_234_567.0);
    out.push(' ');
    format_time_tick(&mut out, at(2027, 1, 14, 9, 30, 0), TickLevel::Time);
    out.push(' ');
    format_date_time(&mut out, at(2026, 12, 20, 14, 30, 0), MS_PER_HOUR);
    assert_eq!(out, "O 46250.50 V 1.23M 09:30 2026-12-20 14:30");
    assert_eq!(out.as_ptr(), pointer);
    assert_eq!(out.capacity(), 128);
    // The longest outputs still fit without growing a modest buffer.
    out.clear();
    format_price(&mut out, -999_999_999_999_999_900.0, 18);
    assert_eq!(out.len(), 38);
    format_date_time(&mut out, i64::MIN, 1);
    assert_eq!(out.as_ptr(), pointer);
}

#[test]
fn volumes_below_a_thousand_drop_trailing_zeros() {
    assert_eq!(volume(0.0), "0");
    assert_eq!(volume(-0.0), "0");
    assert_eq!(volume(532.0), "532");
    assert_eq!(volume(12.5), "12.5");
    assert_eq!(volume(0.12), "0.12");
    assert_eq!(volume(12.345), "12.35");
    assert_eq!(volume(7.10), "7.1");
    assert_eq!(volume(7.01), "7.01");
    assert_eq!(volume(999.0), "999");
    assert_eq!(volume(999.99), "999.99");
    assert_eq!(volume(999.994), "999.99");
    assert_eq!(volume(0.004), "0");
    assert_eq!(volume(0.006), "0.01");
    assert_eq!(volume(-0.001), "0");
    assert_eq!(volume(-12.5), "-12.5");
}

#[test]
fn volumes_from_a_thousand_get_a_suffix_and_two_decimals() {
    assert_eq!(volume(1_000.0), "1.00K");
    assert_eq!(volume(1_234.0), "1.23K");
    assert_eq!(volume(1_235.0), "1.24K");
    assert_eq!(volume(12_345.0), "12.35K");
    assert_eq!(volume(999_990.0), "999.99K");
    assert_eq!(volume(1.0e6), "1.00M");
    assert_eq!(volume(4_560_000.0), "4.56M");
    assert_eq!(volume(7.89e9), "7.89B");
    assert_eq!(volume(1.2e12), "1.20T");
    assert_eq!(volume(-1_234.0), "-1.23K");
    assert_eq!(volume(-4.56e6), "-4.56M");
}

#[test]
fn a_volume_that_rounds_up_to_a_thousand_moves_to_the_next_suffix() {
    assert_eq!(volume(999.995), "1.00K");
    assert_eq!(volume(999.999), "1.00K");
    assert_eq!(volume(999_994.0), "999.99K");
    assert_eq!(volume(999_995.0), "1.00M");
    assert_eq!(volume(999_999.0), "1.00M");
    assert_eq!(volume(999_999_999.0), "1.00B");
    assert_eq!(volume(999_999_999_999.0), "1.00T");
    // Trillions are the last suffix.
    assert_eq!(volume(1.0e15), "1000.00T");
    assert_eq!(volume(9.99e17), "999000.00T");
    assert_eq!(volume(1.0e18), "1.00e18");
    assert_eq!(volume(-2.5e20), "-2.50e20");
    assert_eq!(volume(f64::MAX), "1.80e308");
}

#[test]
fn random_volumes_are_short_and_close_to_the_value() {
    let mut rng = Rng::new(52);
    for _ in 0..20_000 {
        let exponent = rng.below(17) as i32;
        let value = rng.float(0.0, 10.0) * 10f64.powi(exponent - 2);
        let text = volume(value);
        assert!(text.len() <= 9, "{value} -> {text}");
        let (digits, scale) = match text.as_bytes().last() {
            Some(b'K') => (&text[..text.len() - 1], 1.0e3),
            Some(b'M') => (&text[..text.len() - 1], 1.0e6),
            Some(b'B') => (&text[..text.len() - 1], 1.0e9),
            Some(b'T') => (&text[..text.len() - 1], 1.0e12),
            _ => (text.as_str(), 1.0),
        };
        let shown: f64 = digits.parse().unwrap();
        assert!(
            (1.0..1000.0).contains(&shown) || scale == 1.0 || shown < 1.0e6,
            "{text}"
        );
        if scale > 1.0 && scale < 1.0e12 {
            assert!((1.0..1000.0).contains(&shown), "{value} -> {text}");
        }
        // Half of the last printed digit, plus the rounding of the division.
        assert!(
            (shown * scale - value).abs() <= 0.005 * scale * 1.000_001,
            "{value} -> {text}"
        );
    }
}

#[test]
fn a_time_tick_is_labelled_by_its_level() {
    let time = at(2027, 1, 14, 9, 30, 0);
    assert_eq!(tick(time, TickLevel::Year), "2027");
    assert_eq!(tick(time, TickLevel::Month), "Jan");
    assert_eq!(tick(time, TickLevel::Day), "14");
    assert_eq!(tick(time, TickLevel::Time), "09:30");
    // Seconds appear only when there are some.
    assert_eq!(
        tick(at(2027, 1, 14, 9, 30, 15), TickLevel::Time),
        "09:30:15"
    );
    assert_eq!(tick(at(2027, 1, 14, 0, 0, 0), TickLevel::Time), "00:00");
    assert_eq!(
        tick(at(2027, 1, 14, 23, 59, 59), TickLevel::Time),
        "23:59:59"
    );
    // Milliseconds never show.
    assert_eq!(
        tick(at(2027, 1, 14, 9, 30, 0) + 999, TickLevel::Time),
        "09:30"
    );
    // Days have no leading zero.
    assert_eq!(tick(at(2027, 3, 1, 0, 0, 0), TickLevel::Day), "1");
    assert_eq!(tick(at(2027, 3, 31, 0, 0, 0), TickLevel::Day), "31");
}

#[test]
fn every_month_has_its_name() {
    let names: Vec<String> = (1..=12)
        .map(|month| tick(at(2026, month, 1, 0, 0, 0), TickLevel::Month))
        .collect();
    assert_eq!(
        names,
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
    );
}

#[test]
fn years_far_from_today() {
    assert_eq!(tick(0, TickLevel::Year), "1970");
    assert_eq!(tick(-1, TickLevel::Year), "1969");
    assert_eq!(tick(at(999, 6, 1, 0, 0, 0), TickLevel::Year), "0999");
    assert_eq!(tick(at(0, 6, 1, 0, 0, 0), TickLevel::Year), "0000");
    assert_eq!(tick(at(-44, 3, 15, 0, 0, 0), TickLevel::Year), "-0044");
    assert_eq!(tick(at(12_345, 6, 1, 0, 0, 0), TickLevel::Year), "12345");
    assert_eq!(tick(i64::MAX, TickLevel::Year), "292278994");
    assert_eq!(tick(i64::MIN, TickLevel::Year), "-292275055");
    assert_eq!(tick(i64::MAX, TickLevel::Time), "07:12:55");
    assert_eq!(tick(i64::MIN, TickLevel::Month), "May");
    assert_eq!(tick(i64::MIN, TickLevel::Day), "16");
}

#[test]
fn the_crosshair_label_follows_the_interval() {
    let time = at(2026, 12, 20, 14, 30, 5);
    assert_eq!(date_time(time, 4 * MS_PER_HOUR), "2026-12-20 14:30");
    assert_eq!(date_time(time, MS_PER_MINUTE), "2026-12-20 14:30");
    assert_eq!(date_time(time, MS_PER_DAY - 1), "2026-12-20 14:30");
    // A day or longer: the date alone.
    assert_eq!(date_time(time, MS_PER_DAY), "2026-12-20");
    assert_eq!(date_time(time, 7 * MS_PER_DAY), "2026-12-20");
    assert_eq!(date_time(time, i64::MAX), "2026-12-20");
    // Shorter than a minute: with seconds.
    assert_eq!(date_time(time, MS_PER_MINUTE - 1), "2026-12-20 14:30:05");
    assert_eq!(date_time(time, 1_000), "2026-12-20 14:30:05");
    assert_eq!(date_time(time, 0), "2026-12-20 14:30:05");
    assert_eq!(date_time(time, -5), "2026-12-20 14:30:05");
}

#[test]
fn crosshair_labels_for_known_and_extreme_times() {
    assert_eq!(date_time(0, MS_PER_HOUR), "1970-01-01 00:00");
    assert_eq!(date_time(951_782_400_000, MS_PER_DAY), "2000-02-29");
    assert_eq!(
        date_time(1_735_689_540_000, MS_PER_MINUTE),
        "2024-12-31 23:59"
    );
    assert_eq!(date_time(-1, MS_PER_MINUTE), "1969-12-31 23:59");
    assert_eq!(date_time(-1, 1), "1969-12-31 23:59:59");
    assert_eq!(date_time(at(7, 3, 4, 5, 6, 7), 1), "0007-03-04 05:06:07");
    assert_eq!(date_time(8_640_000_000_000_000, MS_PER_DAY), "275760-09-13");
    assert_eq!(date_time(i64::MAX, 1), "292278994-08-17 07:12:55");
    assert_eq!(date_time(i64::MIN, 1), "-292275055-05-16 16:47:04");
    assert_eq!(
        date_time(at(-44, 3, 15, 12, 0, 0), MS_PER_HOUR),
        "-0044-03-15 12:00"
    );
}
