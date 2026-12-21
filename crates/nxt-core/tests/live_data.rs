//! Time zones, bucket rules, the resampler and the candle builder, against naive models.

mod common;

use common::{bar_at, Rng};
use nxt_core::calendar::{MS_PER_DAY, MS_PER_HOUR, MS_PER_MINUTE};
use nxt_core::{
    Bar, CandleBuilder, Clock, DateTime, Period, Resampler, Series, TickOutcome, TimeZone,
    ZoneError,
};

fn at(year: i64, month: u8, day: u8, hour: u8, minute: u8) -> i64 {
    DateTime {
        hour,
        minute,
        ..DateTime::date(year, month, day)
    }
    .to_unix_ms()
    .expect("a valid date")
}

/// Central European time around 2026: +1 h, +2 h from 29 March 01:00 UTC, +1 h from
/// 25 October 01:00 UTC.
fn berlin() -> TimeZone {
    TimeZone::new([
        (at(2025, 10, 26, 1, 0), 3600),
        (at(2026, 3, 29, 1, 0), 7200),
        (at(2026, 10, 25, 1, 0), 3600),
        (at(2027, 3, 28, 1, 0), 7200),
    ])
    .expect("valid")
}

/// India: +5:30 at all times.
fn india() -> TimeZone {
    TimeZone::fixed(5 * 3600 + 1800).expect("valid")
}

/// Newfoundland-like: -3:30, -2:30 in summer.
fn newfoundland() -> TimeZone {
    TimeZone::new([
        (at(2026, 3, 8, 5, 30), -9000),
        (at(2026, 11, 1, 4, 30), -12600),
    ])
    .expect("valid")
}

fn zones() -> Vec<(&'static str, TimeZone)> {
    vec![
        ("utc", TimeZone::utc()),
        ("berlin", berlin()),
        ("india", india()),
        ("newfoundland", newfoundland()),
    ]
}

// ---------------------------------------------------------------------------------------
// Time zone

#[test]
fn a_zone_table_is_validated() {
    assert_eq!(
        TimeZone::new([(10, 0), (10, 3600)]),
        Err(ZoneError::NotIncreasing { index: 1 })
    );
    assert_eq!(
        TimeZone::new([(0, 18 * 3600 + 1)]),
        Err(ZoneError::OffsetOutOfRange { index: 0 })
    );
    assert!(TimeZone::new([(0, -18 * 3600), (1, 18 * 3600)]).is_ok());
    let mut zone = berlin();
    assert!(zone.set([(5, 0), (4, 0)]).is_err());
    assert_eq!(zone, berlin(), "a refused table changes nothing");
    assert!(TimeZone::utc().is_utc() && TimeZone::utc().is_empty());
    assert!(!berlin().is_utc());
    assert!(!ZoneError::NotIncreasing { index: 3 }.to_string().is_empty());
}

#[test]
fn offsets_follow_the_table() {
    let zone = berlin();
    let jump = at(2026, 3, 29, 1, 0);
    assert_eq!(zone.offset_ms(jump - 1), MS_PER_HOUR);
    assert_eq!(zone.offset_ms(jump), 2 * MS_PER_HOUR);
    // Before the first entry, the first offset applies.
    assert_eq!(zone.offset_ms(i64::MIN), MS_PER_HOUR);
    assert_eq!(zone.to_local(i64::MAX), i64::MAX);
    let civil = zone.civil(at(2026, 7, 1, 22, 30));
    assert_eq!((civil.day, civil.hour, civil.minute), (2, 0, 30));
    let civil = india().civil(at(2026, 12, 20, 0, 0));
    assert_eq!((civil.day, civil.hour, civil.minute), (20, 5, 30));
}

#[test]
fn the_inverse_handles_gaps_and_repeats() {
    let zone = berlin();
    // 02:30 local does not exist on 29 March: the instant of the jump.
    let local = at(2026, 3, 29, 2, 30);
    assert_eq!(zone.first_at_or_after_local(local), at(2026, 3, 29, 1, 0));
    // 02:30 local happens twice on 25 October: the first time, at 00:30 UTC.
    let local = at(2026, 10, 25, 2, 30);
    assert_eq!(zone.first_at_or_after_local(local), at(2026, 10, 25, 0, 30));
    // An ordinary time.
    let local = at(2026, 7, 1, 0, 0);
    assert_eq!(zone.first_at_or_after_local(local), at(2026, 6, 30, 22, 0));
    assert_eq!(TimeZone::utc().first_at_or_after_local(local), local);
}

/// The inverse is the smallest instant whose local time is late enough, checked against
/// the definition: every earlier instant is too early, and local time is increasing inside
/// each entry, so only the ends of entries and the instant just before need checking.
#[test]
fn the_inverse_is_the_first_instant_late_enough() {
    let mut rng = Rng::new(31);
    for (name, zone) in zones() {
        let mut ends: Vec<i64> = Vec::new();
        for k in [
            at(2025, 10, 26, 1, 0),
            at(2026, 3, 8, 5, 30),
            at(2026, 3, 29, 1, 0),
            at(2026, 10, 25, 1, 0),
            at(2026, 11, 1, 4, 30),
            at(2027, 3, 28, 1, 0),
        ] {
            ends.push(k - 1);
        }
        let mut previous = i64::MIN;
        let mut locals: Vec<i64> = (0..3000)
            .map(|_| at(2026, 1, 1, 0, 0) + rng.int(0, 500 * MS_PER_DAY / 60_000) * 60_000)
            .collect();
        locals.sort_unstable();
        for local in locals {
            let first = zone.first_at_or_after_local(local);
            assert!(zone.to_local(first) >= local, "{name}: {local}");
            assert!(zone.to_local(first - 1) < local, "{name}: {local}");
            for &end in ends.iter().filter(|&&end| end < first) {
                assert!(zone.to_local(end) < local, "{name}: {local}");
            }
            assert!(first >= previous, "{name}: monotone");
            previous = first;
        }
    }
}

// ---------------------------------------------------------------------------------------
// Bucket rules

#[test]
fn periods_from_intervals() {
    assert_eq!(Period::from_interval_ms(60_000), Period::Millis(60_000));
    assert_eq!(Period::from_interval_ms(MS_PER_DAY), Period::Days(1));
    assert_eq!(Period::from_interval_ms(3 * MS_PER_DAY), Period::Days(3));
    assert_eq!(Period::from_interval_ms(14 * MS_PER_DAY), Period::Weeks(2));
    assert_eq!(
        Period::from_interval_ms(36 * MS_PER_HOUR),
        Period::Millis(36 * MS_PER_HOUR)
    );
    assert_eq!(Period::from_interval_ms(0), Period::Millis(1));
    assert_eq!(Period::Months(2).nominal_ms(), 60 * MS_PER_DAY);
    assert_eq!(Period::Weeks(1).nominal_ms(), 7 * MS_PER_DAY);
}

#[test]
fn which_periods_build_from_which() {
    let minute = Period::Millis(MS_PER_MINUTE);
    assert!(Period::Millis(15 * MS_PER_MINUTE).builds_from(minute));
    assert!(!Period::Millis(90_000).builds_from(minute));
    assert!(Period::Days(1).builds_from(minute));
    assert!(Period::Months(3).builds_from(minute));
    assert!(!Period::Days(1).builds_from(Period::Millis(7 * MS_PER_MINUTE)));
    assert!(Period::Weeks(1).builds_from(Period::Days(1)));
    assert!(!Period::Weeks(1).builds_from(Period::Days(2)));
    assert!(Period::Days(4).builds_from(Period::Days(2)));
    assert!(!Period::Months(1).builds_from(Period::Weeks(1)));
    assert!(Period::Months(6).builds_from(Period::Months(3)));
    assert!(!Period::Millis(MS_PER_MINUTE).builds_from(Period::Millis(MS_PER_HOUR)));
    let long = Period::Millis(36 * MS_PER_HOUR);
    assert!(long.builds_from(long));
    assert!(!Period::Days(3).builds_from(long));
}

#[test]
fn buckets_in_utc() {
    let utc = TimeZone::utc();
    let t = at(2026, 12, 20, 13, 47);
    let quarter = Period::Millis(15 * MS_PER_MINUTE);
    assert_eq!(
        quarter.bucket(t, &utc, 0),
        (at(2026, 12, 20, 13, 45), at(2026, 12, 20, 14, 0))
    );
    // 7 minutes does not divide a day: buckets run on across midnight, aligned to the
    // epoch, and every one is 7 minutes long.
    let seven = Period::Millis(7 * MS_PER_MINUTE);
    let late = at(2026, 12, 20, 23, 58);
    let (start, end) = seven.bucket(late, &utc, 0);
    assert_eq!(start % (7 * MS_PER_MINUTE), 0);
    assert_eq!(end - start, 7 * MS_PER_MINUTE);
    assert!(start <= late && late < end);
    // 2026-12-20 is a Sunday: its week started on Monday the 14th.
    assert_eq!(
        Period::Weeks(1).bucket(t, &utc, 0),
        (at(2026, 12, 14, 0, 0), at(2026, 12, 21, 0, 0))
    );
    assert_eq!(
        Period::Months(1).bucket(t, &utc, 0),
        (at(2026, 12, 1, 0, 0), at(2027, 1, 1, 0, 0))
    );
    assert_eq!(
        Period::Months(3).bucket(t, &utc, 0),
        (at(2026, 10, 1, 0, 0), at(2027, 1, 1, 0, 0))
    );
    // A session that starts at 17:00: the day of 13:47 began yesterday at 17:00.
    let session = 17 * MS_PER_HOUR;
    assert_eq!(
        Period::Days(1).bucket(t, &utc, session),
        (at(2026, 12, 19, 17, 0), at(2026, 12, 20, 17, 0))
    );
    assert_eq!(
        Period::Millis(MS_PER_HOUR).bucket_start(at(2026, 12, 20, 17, 30), &utc, session),
        at(2026, 12, 20, 17, 0)
    );
    // Longer than a day: aligned to the epoch plus the session start.
    let long = Period::Millis(36 * MS_PER_HOUR);
    let (start, end) = long.bucket(t, &utc, 0);
    assert_eq!(start % (36 * MS_PER_HOUR), 0);
    assert_eq!(end - start, 36 * MS_PER_HOUR);
}

#[test]
fn buckets_across_a_daylight_saving_change() {
    let zone = berlin();
    // 29 March is 23 hours long in Berlin.
    let t = at(2026, 3, 29, 12, 0);
    assert_eq!(
        Period::Days(1).bucket(t, &zone, 0),
        (at(2026, 3, 28, 23, 0), at(2026, 3, 29, 22, 0))
    );
    // 25 October is 25 hours long.
    let t = at(2026, 10, 25, 12, 0);
    assert_eq!(
        Period::Days(1).bucket(t, &zone, 0),
        (at(2026, 10, 24, 22, 0), at(2026, 10, 25, 23, 0))
    );
    // Fixed lengths ignore the zone: hours stay on whole UTC hours across the change.
    let hour = Period::Millis(MS_PER_HOUR);
    assert_eq!(
        hour.bucket_start(at(2026, 3, 29, 1, 30), &zone, 0),
        at(2026, 3, 29, 1, 0)
    );
    let four = Period::Millis(4 * MS_PER_HOUR);
    for t in [
        at(2026, 3, 28, 22, 10),
        at(2026, 3, 29, 2, 10),
        at(2026, 3, 29, 6, 10),
    ] {
        assert_eq!(four.bucket_start(t, &zone, 0) % (4 * MS_PER_HOUR), 0);
        assert_eq!(
            four.bucket_start(t, &zone, 0),
            four.bucket_start(t, &TimeZone::utc(), 0)
        );
    }
    // A session start skipped by the jump begins the day at the jump.
    let session = 2 * MS_PER_HOUR + 30 * MS_PER_MINUTE;
    assert_eq!(
        Period::Days(1).bucket_start(at(2026, 3, 29, 5, 0), &zone, session),
        at(2026, 3, 29, 1, 0)
    );
    // A repeated one begins it at the first occurrence.
    assert_eq!(
        Period::Days(1).bucket_start(at(2026, 10, 25, 5, 0), &zone, session),
        at(2026, 10, 25, 0, 30)
    );
}

#[test]
fn buckets_with_a_half_hour_offset() {
    let zone = india();
    let t = at(2026, 12, 20, 0, 0); // 05:30 local
    assert_eq!(
        Period::Days(1).bucket(t, &zone, 0),
        (at(2026, 12, 19, 18, 30), at(2026, 12, 20, 18, 30))
    );
    // Hours are UTC hours, so they start at half past the hour in local time.
    assert_eq!(
        Period::Millis(MS_PER_HOUR).bucket_start(at(2026, 12, 20, 0, 10), &zone, 0),
        at(2026, 12, 20, 0, 0)
    );
    // The session start shifts fixed buckets: a 09:15 session gives hours at a quarter
    // past in UTC.
    assert_eq!(
        Period::Millis(MS_PER_HOUR).bucket_start(
            at(2026, 12, 20, 0, 10),
            &zone,
            9 * MS_PER_HOUR + 15 * MS_PER_MINUTE
        ),
        at(2026, 12, 19, 23, 15)
    );
    // Market hours: a session starting at 09:15 local.
    let session = 9 * MS_PER_HOUR + 15 * MS_PER_MINUTE;
    assert_eq!(
        Period::Days(1).bucket_start(at(2026, 12, 20, 3, 0), &zone, session),
        at(2026, 12, 19, 3, 45)
    );
}

/// For random instants, every period's bucket holds the instant, its start and end are
/// bucket starts, buckets never overlap and the start moves forward with time.
#[test]
fn buckets_tile_time() {
    let periods = [
        Period::Millis(MS_PER_MINUTE),
        Period::Millis(7 * MS_PER_MINUTE),
        Period::Millis(4 * MS_PER_HOUR),
        Period::Millis(MS_PER_DAY),
        Period::Millis(36 * MS_PER_HOUR),
        Period::Days(1),
        Period::Days(3),
        Period::Weeks(1),
        Period::Weeks(2),
        Period::Months(1),
        Period::Months(3),
    ];
    let mut rng = Rng::new(32);
    for (name, zone) in zones() {
        for session in [0, 9 * MS_PER_HOUR + 30 * MS_PER_MINUTE, 17 * MS_PER_HOUR] {
            for period in periods {
                let mut times: Vec<i64> = (0..400)
                    .map(|_| at(2025, 6, 1, 0, 0) + rng.int(0, 700 * MS_PER_DAY))
                    .collect();
                times.sort_unstable();
                let mut previous: Option<(i64, i64)> = None;
                for t in times {
                    let (start, end) = period.bucket(t, &zone, session);
                    let what = format!("{name} {session} {period:?} {t}");
                    assert!(start <= t && t < end, "{what}");
                    assert_eq!(period.bucket(start, &zone, session), (start, end), "{what}");
                    assert_eq!(period.bucket_start(end, &zone, session), end, "{what}");
                    if let Some((p_start, p_end)) = previous {
                        assert!(start == p_start || start >= p_end, "{what}");
                    }
                    if let Period::Millis(length) = period {
                        assert!(end - start <= length, "{what}");
                    }
                    previous = Some((start, end));
                }
            }
        }
    }
}

#[test]
fn far_times_do_not_overflow() {
    for (_, zone) in zones() {
        for period in [
            Period::Millis(MS_PER_MINUTE),
            Period::Millis(36 * MS_PER_HOUR),
            Period::Days(5),
            Period::Weeks(3),
            Period::Months(7),
        ] {
            for t in [i64::MIN, i64::MIN + 1, -1, 0, i64::MAX - 1, i64::MAX] {
                let (start, end) = period.bucket(t, &zone, 17 * MS_PER_HOUR);
                assert!(start < end);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Resampler

/// The aggregation written plainly: group the bars by bucket start, in order.
fn aggregate(base: &Series, period: Period, zone: &TimeZone, session: i64) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::new();
    for bar in base.bars(0..base.len()) {
        let start = period.bucket_start(bar.time, zone, session);
        match out.last_mut() {
            Some(agg) if agg.time == start => {
                agg.high = agg.high.max(bar.high);
                agg.low = agg.low.min(bar.low);
                agg.close = bar.close;
                agg.volume += bar.volume;
            }
            _ => out.push(Bar { time: start, ..bar }),
        }
    }
    out
}

fn check_resampled(resampler: &Resampler, base: &Series, zone: &TimeZone, session: i64) {
    let expected = aggregate(base, resampler.period(), zone, session);
    let got: Vec<Bar> = resampler.bars().bars(0..usize::MAX).collect();
    assert_eq!(got.len(), expected.len());
    for (i, (got, expected)) in got.iter().zip(&expected).enumerate() {
        assert_eq!(got, expected, "aggregated bar {i}");
        assert_eq!(got.volume.to_bits(), expected.volume.to_bits());
    }
}

/// Random sequences of every change a live chart sees, with the aggregate checked against
/// a fresh aggregation after each one.
fn run_scenario(seed: u64, period: Period, step: i64, start: i64, zone: &TimeZone, session: i64) {
    let mut rng = Rng::new(seed);
    let clock = Clock {
        zone,
        session_ms: session,
    };
    let base_period = Period::Millis(step);
    let builder = CandleBuilder::new(base_period);
    let mut base = Series::new();
    let mut resampler = Resampler::new(period);
    let mut price = 100.0;
    let next_time = |rng: &mut Rng, after: i64| after + step * rng.int(1, 4);
    for _ in 0..60 {
        match rng.below(10) {
            0 => {
                // Load: SetBars.
                let mut time = start + step * rng.int(0, 50);
                let bars: Vec<Bar> = (0..rng.int(0, 400))
                    .map(|_| {
                        time = next_time(&mut rng, time);
                        bar_at(&mut rng, time, price)
                    })
                    .collect();
                base.set_bars(&bars, step, None).expect("valid");
                resampler.rebuild(&base, clock);
            }
            1 | 2 => {
                // History: PrependBars.
                let count = rng.int(0, 300);
                let mut time = base.first().map_or(start, |bar| bar.time);
                let mut older: Vec<Bar> = (0..count)
                    .map(|_| {
                        time -= step * rng.int(1, 4);
                        bar_at(&mut rng, time, price)
                    })
                    .collect();
                older.reverse();
                base.prepend(&older).expect("older");
                resampler.prepended(&base, older.len(), clock);
            }
            3..=5 => {
                // Bars from the feed: UpdateBars.
                for _ in 0..rng.int(1, 30) {
                    price += rng.float(-1.0, 1.0);
                    let last = base.last().map_or(start, |bar| bar.time);
                    let time = if rng.chance(0.5) {
                        last
                    } else {
                        next_time(&mut rng, last)
                    };
                    let bar = bar_at(&mut rng, time, price);
                    base.update(bar).expect("not older");
                    resampler.last_changed(&base, clock);
                }
            }
            6 => {
                // Replay going back: the newest bars removed.
                let keep = rng.below(base.len() as u64 + 1) as usize;
                if keep < base.len() {
                    base.truncate(keep);
                    resampler.truncated(&base, clock);
                }
            }
            _ => {
                // Trades: Tick, some of them late.
                for _ in 0..rng.int(1, 200) {
                    price += rng.float(-0.5, 0.5);
                    let last = base.last().map_or(start, |bar| bar.time);
                    let time = last + rng.int(-step, 2 * step);
                    let size = rng.float(0.0, 3.0);
                    if builder.tick(&mut base, time, price, size, clock) != TickOutcome::Ignored {
                        resampler.last_changed(&base, clock);
                    }
                }
            }
        }
        check_resampled(&resampler, &base, zone, session);
    }
}

/// Times beyond about 270,000 years all fall in the last bucket that can be computed, so
/// bars there are one aggregated bar, not one each.
#[test]
fn bars_beyond_the_safe_range_share_one_bucket() {
    let far = 8_640_000_000_000_000;
    let mut base = Series::new();
    let bars = (1..=4).map(|k| Bar {
        // Each past the end of the bucket the one before it was put in.
        time: far + k * 2 * MS_PER_HOUR,
        open: k as f64,
        high: k as f64,
        low: k as f64,
        close: k as f64,
        volume: 1.0,
    });
    base.set_bars(bars, 2 * MS_PER_HOUR, None).expect("valid");
    let zone = TimeZone::utc();
    let clock = Clock {
        zone: &zone,
        session_ms: 0,
    };
    let mut resampler = Resampler::new(Period::Millis(MS_PER_HOUR));
    resampler.rebuild(&base, clock);
    check_resampled(&resampler, &base, &zone, 0);
    assert_eq!(resampler.bars().len(), 1);
    assert_eq!(resampler.bars().last().map(|bar| bar.volume), Some(4.0));
}

#[test]
fn the_resampled_series_equals_a_fresh_aggregation_for_fixed_periods() {
    let start = at(2026, 3, 28, 12, 0);
    let five = 5 * MS_PER_MINUTE;
    let mut seed = 0;
    for (_, zone) in zones() {
        for session in [0, 9 * MS_PER_HOUR + 30 * MS_PER_MINUTE] {
            for period in [
                Period::Millis(15 * MS_PER_MINUTE),
                Period::Millis(MS_PER_HOUR),
                Period::Millis(35 * MS_PER_MINUTE),
                Period::Days(1),
            ] {
                seed += 1;
                run_scenario(seed, period, five, start, &zone, session);
            }
        }
    }
}

#[test]
fn the_resampled_series_equals_a_fresh_aggregation_for_calendar_periods() {
    let start = at(2026, 10, 1, 0, 0);
    let mut seed = 100;
    for (_, zone) in zones() {
        for session in [0, 17 * MS_PER_HOUR] {
            for period in [
                Period::Days(1),
                Period::Days(3),
                Period::Weeks(1),
                Period::Weeks(2),
                Period::Months(1),
                Period::Months(3),
            ] {
                seed += 1;
                run_scenario(seed, period, MS_PER_HOUR, start, &zone, session);
            }
        }
    }
}

#[test]
fn an_update_of_the_last_base_bar_touches_only_the_last_aggregated_bar() {
    let zone = TimeZone::utc();
    let clock = Clock {
        zone: &zone,
        session_ms: 0,
    };
    let mut rng = Rng::new(9);
    let bars: Vec<Bar> = (0..600)
        .map(|i| bar_at(&mut rng, i * MS_PER_MINUTE, 100.0))
        .collect();
    let mut base = Series::new();
    base.set_bars(&bars, MS_PER_MINUTE, Some(2)).expect("valid");
    let mut resampler = Resampler::new(Period::Millis(MS_PER_HOUR));
    resampler.rebuild(&base, clock);
    assert_eq!(resampler.bars().len(), 10);
    assert_eq!(resampler.bars().price_precision(), Some(2));
    assert_eq!(resampler.bars().interval_ms(), MS_PER_HOUR);
    let before: Vec<Bar> = resampler.bars().bars(0..9).collect();
    let mut last = base.last().expect("bars");
    last.high += 50.0;
    last.close = last.high;
    base.update(last).expect("same time");
    resampler.last_changed(&base, clock);
    let after: Vec<Bar> = resampler.bars().bars(0..9).collect();
    assert_eq!(before, after);
    assert_eq!(
        resampler.bars().last().map(|bar| bar.close),
        Some(last.close)
    );
    check_resampled(&resampler, &base, &zone, 0);
}

// ---------------------------------------------------------------------------------------
// Candle builder

/// The candles written plainly: a trade counts when it is not older than the bucket of
/// the last counted trade, and counted trades are grouped by bucket.
fn candles_from(
    trades: &[(i64, f64, f64)],
    period: Period,
    zone: &TimeZone,
    session: i64,
) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::new();
    for &(time, price, size) in trades {
        let start = period.bucket_start(time, zone, session);
        match out.last_mut() {
            Some(last) if time < last.time => {}
            Some(last) if start == last.time => {
                last.high = last.high.max(price);
                last.low = last.low.min(price);
                last.close = price;
                last.volume += size;
            }
            _ => out.push(Bar {
                time: start,
                open: price,
                high: price,
                low: price,
                close: price,
                volume: size,
            }),
        }
    }
    out
}

#[test]
fn candles_from_trades_match_the_model() {
    let mut seed = 200;
    for (name, zone) in zones() {
        for period in [
            Period::Millis(MS_PER_MINUTE),
            Period::Millis(15 * MS_PER_MINUTE),
            Period::Days(1),
        ] {
            seed += 1;
            let mut rng = Rng::new(seed);
            let clock = Clock {
                zone: &zone,
                session_ms: 0,
            };
            let builder = CandleBuilder::new(period);
            assert_eq!(builder.period(), period);
            let mut series = Series::new();
            let mut trades = Vec::new();
            let mut time = at(2026, 3, 28, 20, 0);
            let mut price = 50.0;
            let mut ignored = 0;
            for _ in 0..5000 {
                // Mostly forward, sometimes late, sometimes a long gap.
                time += match rng.below(20) {
                    0 => -rng.int(0, 2 * period.nominal_ms()),
                    1 => rng.int(0, 5 * period.nominal_ms()),
                    _ => rng.int(0, period.nominal_ms() / 20),
                };
                price += rng.float(-0.1, 0.1);
                let size = rng.float(0.0, 2.0);
                trades.push((time, price, size));
                if builder.tick(&mut series, time, price, size, clock) == TickOutcome::Ignored {
                    ignored += 1;
                }
            }
            let expected = candles_from(&trades, period, &zone, 0);
            let got: Vec<Bar> = series.bars(0..usize::MAX).collect();
            assert_eq!(got, expected, "{name} {period:?}");
            assert_eq!(series.ignored_ticks(), ignored);
            assert!(ignored > 0, "late trades were tried");
        }
    }
}

#[test]
fn a_trade_updates_the_last_candle_or_opens_one() {
    let zone = TimeZone::utc();
    let clock = Clock {
        zone: &zone,
        session_ms: 0,
    };
    let builder = CandleBuilder::new(Period::Millis(MS_PER_MINUTE));
    let mut series = Series::new();
    let t = at(2026, 12, 20, 10, 0);
    assert_eq!(
        builder.tick(&mut series, t + 5_000, 10.0, 1.0, clock),
        TickOutcome::Opened
    );
    assert_eq!(
        builder.tick(&mut series, t + 9_000, 12.0, 2.0, clock),
        TickOutcome::Updated
    );
    assert_eq!(
        builder.tick(&mut series, t + 7_000, 8.0, 1.0, clock),
        TickOutcome::Updated
    );
    // Older than the candle's start.
    assert_eq!(
        builder.tick(&mut series, t - 1, 99.0, 1.0, clock),
        TickOutcome::Ignored
    );
    // Not usable.
    assert_eq!(
        builder.tick(&mut series, t + 9_000, f64::NAN, 1.0, clock),
        TickOutcome::Ignored
    );
    assert_eq!(
        builder.tick(&mut series, t + 9_000, 1.0, -1.0, clock),
        TickOutcome::Ignored
    );
    assert_eq!(series.ignored_ticks(), 3);
    assert_eq!(
        series.last(),
        Some(Bar {
            time: t,
            open: 10.0,
            high: 12.0,
            low: 8.0,
            close: 8.0,
            volume: 4.0
        })
    );
    // Three minutes later: one new candle, no empty ones between.
    assert_eq!(
        builder.tick(&mut series, t + 185_000, 9.0, 0.5, clock),
        TickOutcome::Opened
    );
    assert_eq!(series.len(), 2);
    assert_eq!(series.time(1), Some(t + 180_000));
    assert_eq!(
        builder.classify(series.last().map(|b| b.time), t, clock),
        TickOutcome::Ignored
    );
    assert_eq!(builder.bar_start(t + 59_999, clock), t);
}
