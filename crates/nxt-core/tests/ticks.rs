//! Price ticks on the 1–2–2.5–5 ladder and time ticks on calendar boundaries.

mod common;

use common::{flat_bar, gappy_bars, Rng};
use nxt_core::calendar::{days_in_month, DateTime, MS_PER_DAY, MS_PER_HOUR, MS_PER_MINUTE};
use nxt_core::ticks::MAX_TICKS;
use nxt_core::{
    decimals_for_step, format_price, format_time_tick, price_ticks, time_ticks, time_ticks_in_zone,
    Bar, PriceTicks, Series, TickLevel, TimeStep, TimeTick, TimeZone, DEFAULT_PRICE_TICK_SPACING,
    DEFAULT_TIME_TICK_SPACING,
};

// ---------------------------------------------------------------------------------------
// Price ticks
// ---------------------------------------------------------------------------------------

fn values(ticks: &PriceTicks) -> Vec<f64> {
    ticks.iter().collect()
}

fn labels(ticks: &PriceTicks) -> Vec<String> {
    ticks
        .iter()
        .map(|value| {
            let mut text = String::new();
            format_price(&mut text, value, ticks.decimals());
            text
        })
        .collect()
}

#[test]
fn default_spacings() {
    assert_eq!(DEFAULT_PRICE_TICK_SPACING, 48.0);
    assert_eq!(DEFAULT_TIME_TICK_SPACING, 80.0);
}

#[test]
fn zero_to_one_hundred() {
    // 480 px: ten 48 px gaps fit exactly.
    let ticks = price_ticks(0.0, 100.0, 480.0, 48.0);
    assert_eq!(ticks.step(), 10.0);
    assert_eq!(ticks.decimals(), 0);
    assert_eq!(ticks.len(), 11);
    assert!(!ticks.is_empty());
    assert_eq!(
        values(&ticks),
        [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0]
    );
    assert_eq!(ticks.value(0), Some(0.0));
    assert_eq!(ticks.value(10), Some(100.0));
    assert_eq!(ticks.value(11), None);
    // One pixel less and a step of 10 would be too tight.
    let ticks = price_ticks(0.0, 100.0, 479.0, 48.0);
    assert_eq!(ticks.step(), 20.0);
    assert_eq!(values(&ticks), [0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
    // Each rung of the ladder in turn.
    assert_eq!(price_ticks(0.0, 100.0, 2_400.0, 48.0).step(), 2.0);
    assert_eq!(price_ticks(0.0, 100.0, 2_000.0, 48.0).step(), 2.5);
    assert_eq!(price_ticks(0.0, 100.0, 1_000.0, 48.0).step(), 5.0);
    assert_eq!(price_ticks(0.0, 100.0, 4_800.0, 48.0).step(), 1.0);
    assert_eq!(price_ticks(0.0, 100.0, 100.0, 48.0).step(), 50.0);
    assert_eq!(price_ticks(0.0, 100.0, 48.0, 48.0).step(), 100.0);
    assert_eq!(values(&price_ticks(0.0, 100.0, 48.0, 48.0)), [0.0, 100.0]);
    assert_eq!(values(&price_ticks(0.0, 100.0, 40.0, 48.0)), [0.0]);
}

#[test]
fn a_step_of_two_and_a_half_needs_one_decimal() {
    let ticks = price_ticks(0.0, 100.0, 2_000.0, 48.0);
    assert_eq!(ticks.step(), 2.5);
    assert_eq!(ticks.decimals(), 1);
    assert_eq!(ticks.len(), 41);
    assert_eq!(labels(&ticks)[..4], ["0.0", "2.5", "5.0", "7.5"]);
    assert_eq!(ticks.value(40), Some(100.0));
    // 25 and 250 are whole numbers.
    let ticks = price_ticks(0.0, 1_000.0, 2_000.0, 48.0);
    assert_eq!((ticks.step(), ticks.decimals()), (25.0, 0));
    let ticks = price_ticks(0.0, 10.0, 2_000.0, 48.0);
    assert_eq!((ticks.step(), ticks.decimals()), (0.25, 2));
    assert_eq!(labels(&ticks)[..3], ["0.00", "0.25", "0.50"]);
}

#[test]
fn a_bitcoin_range() {
    let ticks = price_ticks(46_000.0, 47_500.0, 400.0, 48.0);
    assert_eq!(ticks.step(), 200.0);
    assert_eq!(ticks.decimals(), 0);
    assert_eq!(
        values(&ticks),
        [46_000.0, 46_200.0, 46_400.0, 46_600.0, 46_800.0, 47_000.0, 47_200.0, 47_400.0]
    );
    // Bounds that are not multiples of the step.
    let ticks = price_ticks(46_123.4, 47_456.7, 400.0, 48.0);
    assert_eq!(
        values(&ticks),
        [46_200.0, 46_400.0, 46_600.0, 46_800.0, 47_000.0, 47_200.0, 47_400.0]
    );
}

#[test]
fn a_range_of_small_prices_gives_exact_decimal_ticks() {
    let ticks = price_ticks(0.00012, 0.00019, 300.0, 48.0);
    assert_eq!(ticks.step(), 0.00002);
    assert_eq!(ticks.decimals(), 5);
    // The ticks are the very numbers a decimal literal gives: no drift, no stray digits.
    assert_eq!(values(&ticks), [0.00012, 0.00014, 0.00016, 0.00018]);
    assert_eq!(labels(&ticks), ["0.00012", "0.00014", "0.00016", "0.00018"]);

    let ticks = price_ticks(0.05, 1.05, 500.0, 48.0);
    assert_eq!(ticks.step(), 0.1);
    assert_eq!(
        values(&ticks),
        [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0]
    );
    // Repeated addition would have produced 0.30000000000000004 and 0.7999999999999999.
    assert_eq!(
        labels(&ticks),
        ["0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1.0"]
    );
}

#[test]
fn bounds_that_are_multiples_of_the_step_are_ticks() {
    // 0.3 / 0.1 is a little less than 3 in floating point, and 1.1 / 0.1 a little more
    // than 11; the ticks at the bounds must not be lost to that.
    let ticks = price_ticks(0.0, 0.3, 150.0, 48.0);
    assert_eq!(ticks.step(), 0.1);
    assert_eq!(values(&ticks), [0.0, 0.1, 0.2, 0.3]);
    let ticks = price_ticks(1.1, 1.9, 400.0, 48.0);
    assert_eq!(ticks.step(), 0.1);
    assert_eq!(
        values(&ticks),
        [1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9]
    );
    let ticks = price_ticks(-0.3, -0.1, 100.0, 48.0);
    assert_eq!(values(&ticks), [-0.3, -0.2, -0.1]);
    let ticks = price_ticks(-1.9, -1.1, 400.0, 48.0);
    assert_eq!(ticks.value(0), Some(-1.9));
    assert_eq!(ticks.value(8), Some(-1.1));
    assert_eq!(ticks.len(), 9);
    // Bounds one float inside the multiples lose exactly those two ticks.
    let ticks = price_ticks(1.1 + f64::EPSILON, 1.9 - f64::EPSILON, 400.0, 48.0);
    assert_eq!(values(&ticks), [1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8]);
}

#[test]
fn ranges_across_zero_and_below_it() {
    let ticks = price_ticks(-50.0, 50.0, 480.0, 48.0);
    assert_eq!(
        values(&ticks),
        [-50.0, -40.0, -30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0, 40.0, 50.0]
    );
    let ticks = price_ticks(-0.35, -0.05, 300.0, 48.0);
    assert_eq!(ticks.step(), 0.05);
    assert_eq!(
        values(&ticks),
        [-0.35, -0.3, -0.25, -0.2, -0.15, -0.1, -0.05]
    );
    assert_eq!(labels(&ticks)[..2], ["-0.35", "-0.30"]);
}

#[test]
fn big_and_tiny_magnitudes() {
    let ticks = price_ticks(0.0, 1.0e12, 480.0, 48.0);
    assert_eq!(ticks.step(), 1.0e11);
    assert_eq!(ticks.len(), 11);
    assert_eq!(ticks.value(10), Some(1.0e12));
    // Past 10^22 powers of ten are no longer exact, so neither is the step.
    let ticks = price_ticks(0.0, 3.0e25, 300.0, 48.0);
    assert!((ticks.step() / 5.0e24 - 1.0).abs() < 1.0e-15);
    assert_eq!(ticks.len(), 7);
    let ticks = price_ticks(1.0e-9, 9.0e-9, 400.0, 48.0);
    assert_eq!(ticks.step(), 1.0e-9);
    assert_eq!(ticks.decimals(), 9);
    assert_eq!(ticks.len(), 9);
    assert_eq!(ticks.value(8), Some(9.0e-9));
    let ticks = price_ticks(0.0, 1.0e-30, 300.0, 48.0);
    assert_eq!(ticks.decimals(), 31);
    assert_eq!(ticks.len(), 6);
}

#[test]
fn inputs_that_describe_nothing_give_no_ticks() {
    let empties = [
        price_ticks(10.0, 10.0, 400.0, 48.0),
        price_ticks(20.0, 10.0, 400.0, 48.0),
        price_ticks(f64::NAN, 10.0, 400.0, 48.0),
        price_ticks(0.0, f64::NAN, 400.0, 48.0),
        price_ticks(0.0, f64::INFINITY, 400.0, 48.0),
        price_ticks(f64::NEG_INFINITY, 0.0, 400.0, 48.0),
        price_ticks(0.0, 10.0, 0.0, 48.0),
        price_ticks(0.0, 10.0, -5.0, 48.0),
        price_ticks(0.0, 10.0, f64::NAN, 48.0),
        price_ticks(0.0, 10.0, f64::INFINITY, 48.0),
        price_ticks(-f64::MAX, f64::MAX, 400.0, 48.0),
        price_ticks(0.0, 5.0e-324, 400.0, 48.0),
        price_ticks(0.0, f64::MAX, 1.0e-300, 48.0),
        // A range too narrow for its magnitude to count multiples exactly.
        price_ticks(1.0e15, 1.0e15 + 1.0, 1.0e6, 1.0),
    ];
    for ticks in empties {
        assert!(ticks.is_empty(), "{ticks:?}");
        assert_eq!(ticks.len(), 0);
        assert_eq!(ticks.value(0), None);
        assert_eq!(ticks.iter().count(), 0);
        assert!(ticks.step().is_finite() && ticks.step() > 0.0);
    }
}

#[test]
fn odd_spacings_are_made_usable() {
    // NaN means the default; anything below one pixel means one pixel.
    assert_eq!(
        price_ticks(0.0, 100.0, 480.0, f64::NAN),
        price_ticks(0.0, 100.0, 480.0, DEFAULT_PRICE_TICK_SPACING)
    );
    let one = price_ticks(0.0, 100.0, 100.0, 1.0);
    assert_eq!(one.step(), 1.0);
    assert_eq!(price_ticks(0.0, 100.0, 100.0, 0.0), one);
    assert_eq!(price_ticks(0.0, 100.0, 100.0, -7.0), one);
    assert_eq!(price_ticks(0.0, 100.0, 100.0, f64::NEG_INFINITY), one);
    let huge = price_ticks(0.0, 100.0, 100.0, f64::INFINITY);
    assert!(huge.len() <= 1);
    // The tick count is capped.
    let many = price_ticks(0.0, 1.0e7, 1.0e7, 1.0);
    assert_eq!(many.step(), 1.0);
    assert_eq!(many.len(), MAX_TICKS);
    assert_eq!(many.iter().count(), MAX_TICKS);
}

/// The rung below a ladder step, to check that the chosen step is the smallest that fits.
fn rung_below(step: f64) -> f64 {
    let mut power = 1.0_f64;
    while power > step {
        power /= 10.0;
    }
    while power * 10.0 <= step * (1.0 + 1e-9) {
        power *= 10.0;
    }
    let mantissa = step / power;
    if mantissa < 1.5 {
        power / 2.0
    } else if mantissa < 2.25 {
        power
    } else if mantissa < 3.0 {
        power * 2.0
    } else {
        power * 2.5
    }
}

#[test]
fn rung_below_walks_down_the_ladder() {
    for (step, below) in [
        (10.0, 5.0),
        (5.0, 2.5),
        (2.5, 2.0),
        (2.0, 1.0),
        (1.0, 0.5),
        (0.5, 0.25),
    ] {
        assert!((rung_below(step) - below).abs() < 1e-12, "{step}");
    }
}

#[test]
fn random_ranges_give_well_formed_ticks() {
    let mut rng = Rng::new(41);
    for round in 0..20_000 {
        let magnitude = [1.0e-6, 1.0e-3, 1.0, 1.0e3, 1.0e6, 1.0e9][rng.below(6) as usize];
        let min = rng.float(-1.0, 1.0) * magnitude;
        let span = rng.float(1.0e-3, 2.0) * magnitude * if rng.chance(0.2) { 1.0e-3 } else { 1.0 };
        let max = min + span;
        let height = rng.float(20.0, 2_000.0);
        let spacing = rng.float(10.0, 120.0);
        let ticks = price_ticks(min, max, height, spacing);
        let step = ticks.step();
        let span = max - min;
        let context = format!("round {round}: {min}..{max} on {height} at {spacing}: {ticks:?}");

        // The step is on the ladder: 1, 2, 2.5 or 5 times a power of ten.
        let mut mantissa = step;
        while mantissa >= 10.0 {
            mantissa /= 10.0;
        }
        while mantissa < 1.0 {
            mantissa *= 10.0;
        }
        assert!(
            [1.0, 2.0, 2.5, 5.0, 10.0]
                .iter()
                .any(|m| (mantissa - m).abs() < 1e-9),
            "{context}"
        );
        // Ticks are far enough apart, and the next finer rung would not be.
        let pixels = |s: f64| s / span * height;
        assert!(pixels(step) >= spacing * (1.0 - 1e-12), "{context}");
        assert!(
            pixels(rung_below(step)) < spacing * (1.0 + 1e-12),
            "{context}"
        );
        // Every tick is inside the range, on a multiple of the step, one step after the last.
        let all = values(&ticks);
        assert_eq!(all.len(), ticks.len());
        for (i, &value) in all.iter().enumerate() {
            assert!(value >= min && value <= max, "{context}");
            let multiple = value / step;
            assert!((multiple - multiple.round()).abs() < 1e-6, "{context}");
            if i > 0 {
                assert!(
                    (value - all[i - 1] - step).abs() <= step * 1e-9,
                    "{context}"
                );
            }
        }
        // None is missing at either end.
        match (all.first(), all.last()) {
            (Some(&first), Some(&last)) => {
                assert!(first - step < min, "{context}");
                assert!(last + step > max, "{context}");
            }
            _ => assert!(span < step * (1.0 + 1e-9), "{context}"),
        }
        // The decimals print the step exactly.
        assert_eq!(ticks.decimals(), decimals_for_step(step), "{context}");
    }
}

#[test]
fn decimals_for_a_step() {
    let cases = [
        (1.0, 0),
        (10.0, 0),
        (250.0, 0),
        (2.5, 1),
        (0.5, 1),
        (0.1, 1),
        (0.25, 2),
        (0.01, 2),
        (0.05, 2),
        (0.00002, 5),
        (0.000001, 6),
        (1.0e-8, 8),
        (2.5e-8, 9),
        (1.0e-12, 12),
        (1.0e-17, 17),
        (1.0e-18, 18),
        (1.0e-30, 18),
        (1.0e15, 0),
        (0.125, 3),
        (0.3, 1),
    ];
    for (step, decimals) in cases {
        assert_eq!(decimals_for_step(step), decimals, "step {step}");
    }
    for bad in [0.0, -0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(decimals_for_step(bad), 0);
    }
}

// ---------------------------------------------------------------------------------------
// Time ticks
// ---------------------------------------------------------------------------------------

const SECOND: i64 = 1_000;
const MINUTE: i64 = MS_PER_MINUTE;
const HOUR: i64 = MS_PER_HOUR;
const DAY: i64 = MS_PER_DAY;
/// 2026-12-20 00:00 UTC, a Sunday.
const START: i64 = 1_797_724_800_000;
/// 2026-01-01 00:00 UTC.
const NEW_YEAR_2026: i64 = 1_767_225_600_000;

fn series_at(start: i64, interval: i64, count: usize) -> Series {
    let bars = (0..count).map(|i| flat_bar(start + i as i64 * interval, 100.0));
    let mut series = Series::new();
    series.set_bars(bars, interval, None).unwrap();
    series
}

fn series_of(bars: &[Bar], interval: i64) -> Series {
    let mut series = Series::new();
    series.set_bars(bars, interval, None).unwrap();
    series
}

fn ticks_for(
    series: &Series,
    visible: (i64, i64),
    spacing: f64,
) -> (Option<TimeStep>, Vec<TimeTick>) {
    let mut out = Vec::new();
    let step = time_ticks(
        series,
        visible,
        spacing,
        DEFAULT_TIME_TICK_SPACING,
        &mut out,
    );
    (step, out)
}

fn label(tick: &TimeTick) -> String {
    let mut text = String::new();
    format_time_tick(&mut text, tick.time, tick.level);
    text
}

fn tick_labels(ticks: &[TimeTick]) -> Vec<String> {
    ticks.iter().map(label).collect()
}

/// The identity of the step bucket a time falls in, written by enumerating bucket starts
/// rather than by the arithmetic the implementation uses.
fn bucket(step: TimeStep, time: i64) -> (i64, i64) {
    let date = DateTime::from_unix_ms(time);
    let month_number = date.year * 12 + i64::from(date.month) - 1;
    match step {
        TimeStep::Seconds(n) => (0, time.div_euclid(i64::from(n) * SECOND)),
        TimeStep::Minutes(n) => (0, time.div_euclid(i64::from(n) * MINUTE)),
        TimeStep::Hours(n) => (0, time.div_euclid(i64::from(n) * HOUR)),
        TimeStep::Days(1) => (0, time.div_euclid(DAY)),
        TimeStep::Days(n) => {
            let length = u32::from(days_in_month(date.year, date.month));
            // Starts: 1, 1 + n, … while a whole bucket fits in the month.
            let started = (1..=length)
                .step_by(n as usize)
                .filter(|start| start + n - 1 <= length && *start <= u32::from(date.day))
                .count();
            (month_number, started as i64)
        }
        TimeStep::Months(n) => (date.year, i64::from((date.month - 1) / n as u8)),
        TimeStep::Years(n) => (date.year.div_euclid(i64::from(n)), 0),
    }
}

fn naive_level(previous: i64, time: i64) -> TickLevel {
    let (a, b) = (
        DateTime::from_unix_ms(previous),
        DateTime::from_unix_ms(time),
    );
    if a.year != b.year {
        TickLevel::Year
    } else if a.month != b.month {
        TickLevel::Month
    } else if a.day != b.day {
        TickLevel::Day
    } else {
        TickLevel::Time
    }
}

/// Every bar of the range that is the first of its bucket, found by visiting each one.
fn naive_ticks(series: &Series, step: TimeStep, visible: (i64, i64)) -> Vec<TimeTick> {
    (visible.0..=visible.1)
        .filter_map(|index| {
            let time = series.time_at(index)?;
            let previous = series.time_at(index - 1)?;
            (bucket(step, time) != bucket(step, previous)).then_some(TimeTick {
                index,
                time,
                level: naive_level(previous, time),
            })
        })
        .collect()
}

/// What must hold for any result, with or without gaps in the data.
fn assert_well_formed(
    series: &Series,
    visible: (i64, i64),
    spacing: f64,
    min_spacing: f64,
    step: TimeStep,
    ticks: &[TimeTick],
) {
    assert!(ticks.len() <= MAX_TICKS);
    for (i, tick) in ticks.iter().enumerate() {
        assert!(
            tick.index >= visible.0 && tick.index <= visible.1,
            "{tick:?}"
        );
        assert_eq!(series.time_at(tick.index), Some(tick.time));
        let previous = series.time_at(tick.index - 1).unwrap();
        assert_ne!(
            bucket(step, tick.time),
            bucket(step, previous),
            "{step:?} {tick:?}"
        );
        assert_eq!(tick.level, naive_level(previous, tick.time), "{tick:?}");
        if i > 0 {
            let distance = (tick.index - ticks[i - 1].index) as f64 * spacing;
            assert!(tick.index > ticks[i - 1].index);
            assert!(
                distance >= min_spacing,
                "{distance} px between {:?} and {tick:?}",
                ticks[i - 1]
            );
        }
    }
}

#[test]
fn minute_bars_get_quarter_hour_ticks() {
    let series = series_at(START, MINUTE, 600);
    // 5 minutes would be 50 px apart at 10 px per bar; 15 minutes are 150 px.
    let (step, ticks) = ticks_for(&series, (0, 120), 10.0);
    assert_eq!(step, Some(TimeStep::Minutes(15)));
    let indexes: Vec<i64> = ticks.iter().map(|t| t.index).collect();
    assert_eq!(indexes, [0, 15, 30, 45, 60, 75, 90, 105, 120]);
    assert_eq!(ticks[0].time, START);
    assert_eq!(ticks[1].time, START + 15 * MINUTE);
    // The first bar starts a new day; the rest are times of that day.
    assert_eq!(ticks[0].level, TickLevel::Day);
    assert!(ticks[1..].iter().all(|t| t.level == TickLevel::Time));
    assert_eq!(
        tick_labels(&ticks),
        ["20", "00:15", "00:30", "00:45", "01:00", "01:15", "01:30", "01:45", "02:00"]
    );
    // A window that starts mid-bucket has no tick on its first bar.
    let (_, ticks) = ticks_for(&series, (7, 50), 10.0);
    assert_eq!(
        ticks.iter().map(|t| t.index).collect::<Vec<_>>(),
        [15, 30, 45]
    );
}

#[test]
fn the_step_follows_the_bar_spacing() {
    let series = series_at(START, MINUTE, 5_000);
    let cases = [
        (200.0, TimeStep::Minutes(1)),
        (80.0, TimeStep::Minutes(1)),
        (79.9, TimeStep::Minutes(5)),
        (16.0, TimeStep::Minutes(5)),
        (15.9, TimeStep::Minutes(15)),
        (5.4, TimeStep::Minutes(15)),
        (5.3, TimeStep::Minutes(30)),
        (2.7, TimeStep::Minutes(30)),
        (2.6, TimeStep::Hours(1)),
        (1.0, TimeStep::Hours(2)),
        (0.5, TimeStep::Hours(4)),
        (0.3, TimeStep::Hours(6)),
        (0.2, TimeStep::Hours(12)),
        (0.1, TimeStep::Days(1)),
        (0.05, TimeStep::Days(2)),
        (0.02, TimeStep::Days(3)),
    ];
    for (spacing, expected) in cases {
        // As many bars as a 2,000 px plot shows.
        let visible = (0, ((2_000.0 / spacing) as i64).min(4_999));
        let (step, ticks) = ticks_for(&series, visible, spacing);
        assert_eq!(step, Some(expected), "spacing {spacing}");
        assert_eq!(
            ticks,
            naive_ticks(&series, expected, visible),
            "spacing {spacing}"
        );
        assert_well_formed(&series, visible, spacing, 80.0, expected, &ticks);
    }
}

#[test]
fn an_interval_that_fits_no_step_still_gets_steps_of_at_least_one_bar() {
    // Seven-minute bars divide none of the steps. A 5-minute step would be 143 px at this
    // spacing, but it is shorter than a bar; the first step that holds a bar is 15 minutes.
    let series = series_at(START, 7 * MINUTE, 500);
    let (step, ticks) = ticks_for(&series, (0, 20), 200.0);
    assert_eq!(step, Some(TimeStep::Minutes(15)));
    assert_eq!(
        tick_labels(&ticks),
        ["20", "00:21", "00:35", "00:49", "01:03", "01:17", "01:31", "01:45", "02:06", "02:20"]
    );
    assert_well_formed(&series, (0, 20), 200.0, 80.0, TimeStep::Minutes(15), &ticks);
    // An interval longer than every intraday step leaves only the calendar steps.
    let series = series_at(START, 2 * DAY, 500);
    let (step, _) = ticks_for(&series, (0, 20), 200.0);
    assert_eq!(step, Some(TimeStep::Days(1)));
}

#[test]
fn second_bars_get_second_ticks_with_seconds_in_the_label() {
    let series = series_at(START + 9 * HOUR + 29 * MINUTE + 50 * SECOND, SECOND, 200);
    let (step, ticks) = ticks_for(&series, (0, 70), 10.0);
    assert_eq!(step, Some(TimeStep::Seconds(15)));
    assert_eq!(
        tick_labels(&ticks),
        ["09:30", "09:30:15", "09:30:30", "09:30:45", "09:31"]
    );
    assert_eq!(ticks[0].index, 10);
}

#[test]
fn four_hour_bars_get_ticks_every_third_day_of_the_month() {
    let series = series_at(START, 4 * HOUR, 300);
    // The default view of 150 bars on a 900 px plot.
    let spacing = 900.0 / 154.5;
    let (step, ticks) = ticks_for(&series, (150, 304), spacing);
    // One day is 35 px and two days are 70 px; three days are 105 px.
    assert_eq!(step, Some(TimeStep::Days(3)));
    assert_eq!(
        tick_labels(&ticks),
        ["16", "19", "22", "25", "28", "Feb", "4", "7"]
    );
    assert_eq!(ticks[5].level, TickLevel::Month);
    assert_eq!(
        ticks[5].time,
        DateTime::date(2027, 2, 1).to_unix_ms().unwrap()
    );
    assert_eq!(ticks, naive_ticks(&series, TimeStep::Days(3), (150, 304)));

    // The whole series: the year boundary gets the year.
    let (_, ticks) = ticks_for(&series, (0, 299), spacing);
    assert_eq!(
        tick_labels(&ticks),
        [
            "22", "25", "28", "2027", "4", "7", "10", "13", "16", "19", "22", "25", "28", "Feb",
            "4", "7"
        ]
    );
    assert_eq!(ticks[3].level, TickLevel::Year);
    // December has 31 days: the 31st joins the bucket that starts on the 28th.
    assert_eq!(ticks[3].index - ticks[2].index, 4 * 6);
}

#[test]
fn daily_bars_get_ticks_on_the_first_and_the_fifteenth() {
    let series = series_at(NEW_YEAR_2026, DAY, 400);
    let (step, ticks) = ticks_for(&series, (0, 399), 6.0);
    // A week is 42 px; two weeks are 84 px.
    assert_eq!(step, Some(TimeStep::Days(14)));
    assert_eq!(
        tick_labels(&ticks)[..7],
        ["2026", "15", "Feb", "15", "Mar", "15", "Apr"]
    );
    assert_eq!(ticks.len(), 27);
    assert_eq!(label(&ticks[24]), "2027");
    assert_eq!(ticks[24].index, 365);
    assert_eq!(ticks, naive_ticks(&series, TimeStep::Days(14), (0, 399)));
    for tick in &ticks {
        let day = DateTime::from_unix_ms(tick.time).day;
        assert!(day == 1 || day == 15);
    }
}

#[test]
fn weekly_ticks_fall_on_the_1st_8th_15th_and_22nd() {
    let series = series_at(NEW_YEAR_2026, DAY, 400);
    let (step, ticks) = ticks_for(&series, (0, 399), 12.0);
    assert_eq!(step, Some(TimeStep::Days(7)));
    assert_eq!(
        tick_labels(&ticks)[..9],
        ["2026", "8", "15", "22", "Feb", "8", "15", "22", "Mar"]
    );
    assert_eq!(ticks, naive_ticks(&series, TimeStep::Days(7), (0, 399)));
    let (step, ticks) = ticks_for(&series, (0, 399), 40.0);
    assert_eq!(step, Some(TimeStep::Days(2)));
    assert_eq!(tick_labels(&ticks)[..4], ["2026", "3", "5", "7"]);
    // January's last bucket starts on the 29th and takes in the 30th and 31st.
    assert_eq!(tick_labels(&ticks)[14..17], ["29", "Feb", "3"]);
}

#[test]
fn zoomed_out_daily_bars_get_months_quarters_and_years() {
    let series = series_at(NEW_YEAR_2026, DAY, 3_000);
    let (step, ticks) = ticks_for(&series, (0, 800), 3.0);
    assert_eq!(step, Some(TimeStep::Months(1)));
    assert_eq!(
        tick_labels(&ticks)[..14],
        [
            "2026", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            "2027", "Feb"
        ]
    );
    let (step, ticks) = ticks_for(&series, (0, 800), 2.0);
    assert_eq!(step, Some(TimeStep::Months(3)));
    assert_eq!(
        tick_labels(&ticks),
        ["2026", "Apr", "Jul", "Oct", "2027", "Apr", "Jul", "Oct", "2028"]
    );
    let (step, ticks) = ticks_for(&series, (0, 2_999), 0.5);
    assert_eq!(step, Some(TimeStep::Months(6)));
    assert_eq!(
        tick_labels(&ticks)[..5],
        ["2026", "Jul", "2027", "Jul", "2028"]
    );
    let (step, ticks) = ticks_for(&series, (0, 2_999), 0.25);
    assert_eq!(step, Some(TimeStep::Years(1)));
    assert_eq!(
        tick_labels(&ticks),
        ["2026", "2027", "2028", "2029", "2030", "2031", "2032", "2033", "2034"]
    );
    assert!(ticks.iter().all(|t| t.level == TickLevel::Year));
}

#[test]
fn calendar_steps_are_judged_by_their_shortest_length() {
    let series = series_at(NEW_YEAR_2026, DAY, 3_000);
    // (spacing, step): each step is taken as soon as its shortest bucket is 80 px wide.
    let cases = [
        (2.86, TimeStep::Months(1)), // February: 28 days
        (2.85, TimeStep::Months(3)),
        (0.89, TimeStep::Months(3)), // January to March: 90 days
        (0.88, TimeStep::Months(6)),
        (0.443, TimeStep::Months(6)), // January to June: 181 days
        (0.441, TimeStep::Years(1)),
        (0.22, TimeStep::Years(1)), // 365 days
        (0.219, TimeStep::Years(2)),
        (0.11, TimeStep::Years(2)),
        (0.109, TimeStep::Years(5)),
    ];
    for (spacing, expected) in cases {
        let (step, ticks) = ticks_for(&series, (0, 2_999), spacing);
        assert_eq!(step, Some(expected), "spacing {spacing}");
        assert_eq!(
            ticks,
            naive_ticks(&series, expected, (0, 2_999)),
            "spacing {spacing}"
        );
        assert_well_formed(&series, (0, 2_999), spacing, 80.0, expected, &ticks);
    }
}

#[test]
fn years_before_year_zero_keep_their_buckets() {
    // Daily bars across the start of year 0 (1 BC), far outside any chart, but the
    // arithmetic must not depend on the sign of the year.
    let start = DateTime::date(-12, 1, 1).to_unix_ms().unwrap();
    let series = series_at(start, DAY, 9_000);
    let (step, ticks) = ticks_for(&series, (0, 8_999), 0.1);
    assert_eq!(step, Some(TimeStep::Years(5)));
    assert_eq!(
        tick_labels(&ticks),
        ["-0010", "-0005", "0000", "0005", "0010"]
    );
    assert_eq!(ticks, naive_ticks(&series, TimeStep::Years(5), (0, 8_999)));
}

#[test]
fn centuries_of_daily_bars_get_multi_year_ticks() {
    let series = series_at(NEW_YEAR_2026, DAY, 100_000);
    let (step, ticks) = ticks_for(&series, (0, 99_999), 0.05);
    // One year is 18 px and two years are 37 px; five years are 91 px.
    assert_eq!(step, Some(TimeStep::Years(5)));
    assert_eq!(tick_labels(&ticks)[..4], ["2030", "2035", "2040", "2045"]);
    assert_eq!(ticks.len(), 54);
    assert_eq!(label(&ticks[53]), "2295");
    let (step, ticks) = ticks_for(&series, (0, 99_999), 0.02);
    assert_eq!(step, Some(TimeStep::Years(20)));
    assert_eq!(tick_labels(&ticks)[..3], ["2040", "2060", "2080"]);
}

#[test]
fn one_hundred_thousand_minute_bars_in_view() {
    let series = series_at(START, MINUTE, 100_000);
    let (step, ticks) = ticks_for(&series, (20_000, 99_999), 0.02);
    assert_eq!(step, Some(TimeStep::Days(3)));
    assert_eq!(
        ticks,
        naive_ticks(&series, TimeStep::Days(3), (20_000, 99_999))
    );
    assert_eq!(tick_labels(&ticks)[..4], ["4", "7", "10", "13"]);
    assert_well_formed(
        &series,
        (20_000, 99_999),
        0.02,
        80.0,
        TimeStep::Days(3),
        &ticks,
    );
}

#[test]
fn ticks_continue_into_the_empty_space_on_either_side() {
    let series = series_at(START, MINUTE, 100);
    let (step, ticks) = ticks_for(&series, (-40, 160), 10.0);
    assert_eq!(step, Some(TimeStep::Minutes(15)));
    let indexes: Vec<i64> = ticks.iter().map(|t| t.index).collect();
    assert_eq!(
        indexes,
        [-30, -15, 0, 15, 30, 45, 60, 75, 90, 105, 120, 135, 150]
    );
    assert_eq!(ticks[0].time, START - 30 * MINUTE);
    assert_eq!(label(&ticks[0]), "23:30");
    assert_eq!(label(&ticks[2]), "20");
    assert_eq!(ticks[12].time, START + 150 * MINUTE);
    assert_eq!(
        ticks,
        naive_ticks(&series, TimeStep::Minutes(15), (-40, 160))
    );
    // Entirely outside the series.
    let (_, ticks) = ticks_for(&series, (200, 260), 10.0);
    assert_eq!(
        ticks.iter().map(|t| t.index).collect::<Vec<_>>(),
        [210, 225, 240, 255]
    );
    let (_, ticks) = ticks_for(&series, (-260, -200), 10.0);
    assert_eq!(
        ticks.iter().map(|t| t.index).collect::<Vec<_>>(),
        [-255, -240, -225, -210]
    );
}

#[test]
fn times_before_1970_keep_their_buckets() {
    // Minute bars across the epoch; buckets must not be mirrored around zero.
    let series = series_at(-100 * MINUTE, MINUTE, 300);
    let (step, ticks) = ticks_for(&series, (0, 299), 10.0);
    assert_eq!(step, Some(TimeStep::Minutes(15)));
    assert_eq!(ticks, naive_ticks(&series, TimeStep::Minutes(15), (0, 299)));
    assert_eq!(
        tick_labels(&ticks)[..9],
        ["22:30", "22:45", "23:00", "23:15", "23:30", "23:45", "1970", "00:15", "00:30"]
    );
    assert_eq!(ticks[6].index, 100);
    assert_eq!(ticks[6].time, 0);
    // Daily bars across the epoch.
    let series = series_at(-400 * DAY, DAY, 800);
    let (step, ticks) = ticks_for(&series, (0, 799), 6.0);
    assert_eq!(step, Some(TimeStep::Days(14)));
    assert_eq!(ticks, naive_ticks(&series, TimeStep::Days(14), (0, 799)));
    assert!(tick_labels(&ticks).contains(&"1970".to_string()));
}

#[test]
fn a_single_bar_series_still_has_a_time_axis() {
    let series = series_at(START + 3 * HOUR, HOUR, 1);
    let (step, ticks) = ticks_for(&series, (-10, 10), 40.0);
    assert_eq!(step, Some(TimeStep::Hours(2)));
    assert_eq!(
        tick_labels(&ticks),
        ["18:00", "20:00", "22:00", "20", "02:00", "04:00", "06:00", "08:00", "10:00", "12:00"]
    );
    assert_eq!(ticks[4].index, -1);
}

/// Daily bars on weekdays only.
fn weekday_bars(start: i64, count: usize) -> Vec<Bar> {
    let mut time = start;
    let mut bars = Vec::new();
    while bars.len() < count {
        // 1970-01-01 was a Thursday: day numbers 2 and 3 (mod 7) are Saturday and Sunday.
        let weekday = time.div_euclid(DAY).rem_euclid(7);
        if weekday != 2 && weekday != 3 {
            bars.push(flat_bar(time, 100.0));
        }
        time += DAY;
    }
    bars
}

#[test]
fn data_with_weekend_gaps_is_measured_by_its_real_density() {
    let bars = weekday_bars(NEW_YEAR_2026, 600);
    let series = series_of(&bars, DAY);
    // By the interval alone a week would be 7 bars = 84 px. There are only 5 bars in a
    // week, so the step has to be two weeks.
    let (step, ticks) = ticks_for(&series, (0, 599), 12.0);
    assert_eq!(step, Some(TimeStep::Days(14)));
    assert_well_formed(&series, (0, 599), 12.0, 80.0, TimeStep::Days(14), &ticks);
    assert_eq!(ticks, naive_ticks(&series, TimeStep::Days(14), (0, 599)));
    // The tick is the first trading day of the bucket, which need not be the 1st.
    assert_eq!(
        tick_labels(&ticks)[..6],
        ["2026", "15", "Feb", "16", "Mar", "16"]
    );
    assert_eq!(DateTime::from_unix_ms(ticks[2].time).day, 2);
}

#[test]
fn intraday_sessions_keep_intraday_steps() {
    // Six and a half hours of minute bars per day, weekdays only.
    let mut bars = Vec::new();
    for day in weekday_bars(NEW_YEAR_2026, 20) {
        for minute in 0..390 {
            bars.push(flat_bar(
                day.time + 14 * HOUR + 30 * MINUTE + minute * MINUTE,
                100.0,
            ));
        }
    }
    let series = series_of(&bars, MINUTE);
    let last = bars.len() as i64 - 1;
    // Inside a session bars are a minute apart, so 15-minute labels fit at 6 px per bar.
    let (step, ticks) = ticks_for(&series, (0, 800), 6.0);
    assert_eq!(step, Some(TimeStep::Minutes(15)));
    assert_eq!(tick_labels(&ticks)[..3], ["14:30", "14:45", "15:00"]);
    assert_well_formed(&series, (0, 800), 6.0, 80.0, TimeStep::Minutes(15), &ticks);
    // The second session opens a new day.
    assert!(ticks
        .iter()
        .any(|t| t.index == 390 && t.level == TickLevel::Day));
    // Zoomed out, a 6-hour step is 90 px by the interval, but a session has a tick at its
    // open and one at 18:00, 52 px later. The 18:00 ticks give way to the day ticks, which
    // leaves one label per session.
    let (step, ticks) = ticks_for(&series, (0, last), 0.25);
    assert_eq!(step, Some(TimeStep::Hours(6)));
    assert_well_formed(&series, (0, last), 0.25, 80.0, TimeStep::Hours(6), &ticks);
    assert_eq!(ticks.len(), 19);
    assert!(ticks
        .iter()
        .all(|t| t.level >= TickLevel::Day && t.index % 390 == 0));
}

#[test]
fn of_two_ticks_that_come_too_close_the_coarser_one_stays() {
    // Hourly bars with holes: 00–03, then 07 and on; and later 22, 23, 00.
    let hours = [
        0, 1, 2, 3, 7, 8, 9, 10, 11, 12, 13, 14, 15, 22, 23, 24, 25, 26, 27, 28,
    ];
    let bars: Vec<Bar> = hours
        .iter()
        .map(|h| flat_bar(START + h * HOUR, 1.0))
        .collect();
    let series = series_of(&bars, HOUR);
    let (step, ticks) = ticks_for(&series, (0, 19), 20.0);
    assert_eq!(step, Some(TimeStep::Hours(4)));
    // Bucket firsts: 00 (0), 07 (4), 08 (5), 12 (9), 22 (13), 00 (15), 04 (19).
    // 08:00 is one bar after 07:00 and gives way to the earlier tick of the same level.
    // 22:00 is two bars before midnight and gives way to the new day.
    assert_eq!(
        ticks.iter().map(|t| t.index).collect::<Vec<_>>(),
        [0, 4, 9, 15, 19]
    );
    assert_eq!(tick_labels(&ticks), ["20", "07:00", "12:00", "21", "04:00"]);
    assert_well_formed(&series, (0, 19), 20.0, 80.0, TimeStep::Hours(4), &ticks);
}

#[test]
fn a_wrong_interval_does_not_flood_the_axis() {
    // Daily data that claims to be minute data: every bar starts a new 15-minute bucket.
    let bars: Vec<Bar> = (0..20_000)
        .map(|i| flat_bar(START + i * DAY, 1.0))
        .collect();
    let series = series_of(&bars, MINUTE);
    let (step, ticks) = ticks_for(&series, (0, 19_999), 6.0);
    assert_eq!(step, Some(TimeStep::Days(14)));
    assert!(ticks.len() < 20_000 * 6 / 80 * 2);
    assert_well_formed(&series, (0, 19_999), 6.0, 80.0, TimeStep::Days(14), &ticks);

    // Irregular data whose average says nothing useful either: one bar per year.
    let bars: Vec<Bar> = (0..3_000)
        .map(|i| flat_bar(START + i * 366 * DAY, 1.0))
        .collect();
    let mut series = series_of(&bars, MINUTE);
    series.set_interval_ms(DAY).unwrap();
    let (step, ticks) = ticks_for(&series, (0, 2_999), 1.0);
    let step = step.unwrap();
    assert!(matches!(step, TimeStep::Years(n) if n >= 50), "{step:?}");
    assert!(!ticks.is_empty());
    assert_well_formed(&series, (0, 2_999), 1.0, 80.0, step, &ticks);
}

#[test]
fn the_minimum_spacing_is_honoured() {
    let series = series_at(START, MINUTE, 5_000);
    let mut out = Vec::new();
    let step = time_ticks(&series, (0, 4_999), 10.0, 40.0, &mut out);
    assert_eq!(step, Some(TimeStep::Minutes(5)));
    let step = time_ticks(&series, (0, 4_999), 10.0, 160.0, &mut out);
    assert_eq!(step, Some(TimeStep::Minutes(30)));
    let step = time_ticks(&series, (0, 999), 10.0, 10.0, &mut out);
    assert_eq!(step, Some(TimeStep::Minutes(1)));
    assert_eq!(out.len(), 1_000);
    // NaN means the default; less than a pixel means a pixel.
    let step = time_ticks(&series, (0, 4_999), 10.0, f64::NAN, &mut out);
    assert_eq!(step, Some(TimeStep::Minutes(15)));
    let step = time_ticks(&series, (0, 99), 10.0, -3.0, &mut out);
    assert_eq!(step, Some(TimeStep::Minutes(1)));
    assert_eq!(out.len(), 100);
    // More ticks than the cap allows make the step coarser instead.
    let step = time_ticks(&series, (0, 4_999), 10.0, 10.0, &mut out);
    assert_eq!(step, Some(TimeStep::Minutes(5)));
    assert_eq!(out.len(), 1_000);
}

#[test]
fn the_output_vector_is_cleared_and_reused() {
    let series = series_at(START, MINUTE, 600);
    let mut out = Vec::with_capacity(64);
    out.push(TimeTick {
        index: 777,
        time: 0,
        level: TickLevel::Year,
    });
    time_ticks(&series, (0, 120), 10.0, 80.0, &mut out);
    assert_eq!(out.len(), 9);
    assert!(out.iter().all(|t| t.index != 777));
    let (pointer, capacity) = (out.as_ptr(), out.capacity());
    time_ticks(&series, (100, 300), 10.0, 80.0, &mut out);
    assert_eq!(out.len(), 14);
    assert_eq!((out.as_ptr(), out.capacity()), (pointer, capacity));
    // Nothing to label: the vector is emptied.
    assert_eq!(time_ticks(&series, (5, 4), 10.0, 80.0, &mut out), None);
    assert!(out.is_empty());
}

#[test]
fn inputs_that_describe_nothing_give_no_time_ticks() {
    let series = series_at(START, MINUTE, 600);
    let mut out = vec![TimeTick {
        index: 1,
        time: 1,
        level: TickLevel::Time,
    }];
    for spacing in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(time_ticks(&series, (0, 100), spacing, 80.0, &mut out), None);
        assert!(out.is_empty());
    }
    assert_eq!(time_ticks(&series, (10, 9), 10.0, 80.0, &mut out), None);
    assert_eq!(
        time_ticks(&Series::new(), (0, 100), 10.0, 80.0, &mut out),
        None
    );
    assert!(out.is_empty());
    // A one-slot window can still hold a tick.
    assert_eq!(
        time_ticks(&series, (15, 15), 10.0, 80.0, &mut out),
        Some(TimeStep::Minutes(15))
    );
    assert_eq!(out.len(), 1);
}

#[test]
fn extreme_ranges_and_times_stay_bounded() {
    let mut out = Vec::new();
    let series = series_at(START, MINUTE, 600);
    for visible in [
        (i64::MIN, i64::MAX),
        (i64::MIN, 0),
        (0, i64::MAX),
        (i64::MAX - 5, i64::MAX),
        (i64::MIN, i64::MIN + 5),
        (i64::MAX, i64::MAX),
        (i64::MIN, i64::MIN),
    ] {
        for spacing in [MIN_SPACING, 6.0, 200.0] {
            let step = time_ticks(&series, visible, spacing, 80.0, &mut out);
            assert!(out.len() <= MAX_TICKS, "{visible:?} {spacing}");
            if let Some(step) = step {
                assert_well_formed(&series, visible, spacing, 80.0, step, &out);
            } else {
                assert!(out.is_empty());
            }
        }
    }
    // Bars at the very ends of time.
    let bars = [
        flat_bar(i64::MIN, 1.0),
        flat_bar(0, 1.0),
        flat_bar(i64::MAX, 1.0),
    ];
    for interval in [1, MINUTE, DAY, i64::MAX] {
        let series = series_of(&bars, interval);
        for visible in [
            (i64::MIN, i64::MAX),
            (-5, 5),
            (0, 2),
            (2, i64::MAX),
            (i64::MIN, 0),
        ] {
            for spacing in [MIN_SPACING, 6.0, 200.0] {
                time_ticks(&series, visible, spacing, 80.0, &mut out);
                assert!(out.len() <= MAX_TICKS);
                for pair in out.windows(2) {
                    assert!(pair[0].index < pair[1].index);
                }
            }
        }
    }
}

const MIN_SPACING: f64 = 0.02;

#[test]
fn random_series_give_well_formed_ticks() {
    let mut rng = Rng::new(42);
    let intervals = [SECOND, MINUTE, 5 * MINUTE, HOUR, 4 * HOUR, DAY, 7 * DAY];
    for round in 0..300 {
        let interval = intervals[rng.below(intervals.len() as u64) as usize];
        let count = 1 + rng.below(3_000) as usize;
        let start = START + rng.int(-400 * DAY, 400 * DAY);
        let regular = round % 2 == 0;
        let series = if regular {
            // Start on a whole interval so buckets and bars line up.
            series_at(start.div_euclid(interval) * interval, interval, count)
        } else {
            series_of(&gappy_bars(&mut rng, count, start, interval), interval)
        };
        for _ in 0..6 {
            let spacing = if rng.chance(0.5) {
                rng.float(0.02, 2.0)
            } else {
                rng.float(2.0, 200.0)
            };
            let width = rng.float(100.0, 2_500.0);
            let last = rng.int(-20, count as i64 + 50);
            let first = last - (width / spacing) as i64;
            let min_spacing = rng.float(40.0, 150.0);
            let mut out = Vec::new();
            let step = time_ticks(&series, (first, last), spacing, min_spacing, &mut out);
            let step = step.expect("a non-empty series always has a step");
            assert_well_formed(&series, (first, last), spacing, min_spacing, step, &out);
            if regular && interval <= DAY {
                // Without gaps nothing is thinned out: the ticks are all the bucket firsts.
                assert_eq!(
                    out,
                    naive_ticks(&series, step, (first, last)),
                    "{step:?} at {spacing}"
                );
                // And the axis is not left bare when it is wide enough for a few steps.
                let (TimeStep::Seconds(_) | TimeStep::Minutes(_) | TimeStep::Hours(_)) = step
                else {
                    continue;
                };
                if step != TimeStep::Seconds(1) && width > 6.0 * min_spacing {
                    assert!(!out.is_empty(), "{step:?} at {spacing} on {width}");
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Panning and time zones
// ---------------------------------------------------------------------------------------

/// Slides a view of `width` bars across the series one bar at a time and checks that a
/// tick inside two consecutive views is on the same bar in both: panning never moves a
/// label to another bar.
fn assert_pan_is_stable(series: &Series, width: i64, spacing: f64) {
    let last = series.len() as i64 - 1;
    let mut previous: Option<((i64, i64), Vec<i64>)> = None;
    for first in -width / 2..=last - width / 2 {
        let visible = (first, first + width - 1);
        let (_, ticks) = ticks_for(series, visible, spacing);
        let indexes: Vec<i64> = ticks.iter().map(|tick| tick.index).collect();
        if let Some(((p_first, p_last), p_indexes)) = &previous {
            let shared = visible.0.max(*p_first)..=visible.1.min(*p_last);
            let now: Vec<i64> = indexes
                .iter()
                .copied()
                .filter(|i| shared.contains(i))
                .collect();
            let before: Vec<i64> = p_indexes
                .iter()
                .copied()
                .filter(|i| shared.contains(i))
                .collect();
            assert_eq!(now, before, "view {visible:?} at {spacing} px per bar");
        }
        previous = Some((visible, indexes));
    }
}

#[test]
fn panning_never_moves_a_label_to_another_bar() {
    let mut rng = Rng::new(77);
    for (interval, spacing) in [(MINUTE, 6.0), (MINUTE, 2.5), (HOUR, 9.0), (5 * MINUTE, 1.3)] {
        let bars = gappy_bars(&mut rng, 3_000, START, interval);
        let series = series_of(&bars, interval);
        assert_pan_is_stable(&series, (800.0 / spacing) as i64, spacing);
    }
    // Clusters of close ticks: hourly bars with holes, at a spacing where they crowd.
    let hours = [
        0, 1, 2, 3, 7, 8, 9, 10, 11, 12, 13, 14, 15, 22, 23, 24, 25, 26, 27, 28,
    ];
    let mut bars = Vec::new();
    for day in 0..60 {
        bars.extend(
            hours
                .iter()
                .map(|h| flat_bar(START + day * 2 * DAY + h * HOUR, 1.0)),
        );
    }
    let series = series_of(&bars, HOUR);
    for spacing in [20.0, 13.0, 7.0] {
        assert_pan_is_stable(&series, 40, spacing);
    }
}

#[test]
fn time_ticks_fall_on_local_boundaries() {
    // Hourly bars across two days, shown at +5:30: the local day starts at 18:30 UTC.
    let series = series_at(START, HOUR, 48);
    let india = TimeZone::fixed(5 * 3600 + 1800).unwrap();
    let mut out = Vec::new();
    let step = time_ticks_in_zone(&series, &india, (0, 47), 30.0, 80.0, &mut out);
    let Some(TimeStep::Hours(hours)) = step else {
        panic!("an hour step, not {step:?}");
    };
    // UTC hours are half past the hour locally, so no bar starts a local bucket exactly;
    // each tick is the first bar inside one: half an hour after the local boundary.
    assert!(!out.is_empty());
    for tick in &out {
        let local = india.civil(tick.time);
        assert_eq!(local.minute, 30, "{local:?}");
        assert_eq!(u32::from(local.hour) % hours, 0, "{local:?}");
    }
    // The local day starts with the bar of 19:00 UTC, 00:30 local.
    let day = out
        .iter()
        .find(|tick| tick.level == TickLevel::Day)
        .expect("a day tick");
    assert_eq!(day.time, START + 19 * HOUR);
    // In UTC the same bars get the day tick at midnight UTC.
    time_ticks(&series, (0, 47), 30.0, 80.0, &mut out);
    assert!(out
        .iter()
        .any(|tick| tick.level == TickLevel::Day && tick.time == START + DAY));
}

#[test]
fn a_daylight_saving_change_keeps_ticks_on_local_hours() {
    // Berlin: +1 h until 2026-03-29 01:00 UTC, +2 h after.
    let change = 1_774_746_000_000;
    let berlin = TimeZone::new([(i64::MIN, 3600), (change, 7200)]).unwrap();
    let series = series_at(change - 12 * HOUR, HOUR, 48);
    let mut out = Vec::new();
    let step = time_ticks_in_zone(&series, &berlin, (0, 47), 30.0, 80.0, &mut out);
    let Some(TimeStep::Hours(hours)) = step else {
        panic!("an hour step, not {step:?}");
    };
    assert!(out.len() > 4);
    for tick in &out {
        let local = berlin.civil(tick.time);
        assert_eq!(local.minute, 0);
        // 02:00 local does not exist on the 29th; its bucket starts at 03:00.
        assert!(
            u32::from(local.hour) % hours == 0 || (local.day == 29 && local.hour == 3),
            "{local:?}"
        );
    }
}
