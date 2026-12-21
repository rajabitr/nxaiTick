//! Scale modes, Heikin Ashi bars and compare-series alignment, each against a plain model.

use nxt_core::{
    align_compare, align_compare_one, heikin_ashi_bar, log_ticks, Bar, HeikinAshi, LogTick,
    ScaleMode, Series, ValueMap,
};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

fn bar(time: i64, open: f64, high: f64, low: f64, close: f64) -> Bar {
    Bar {
        time,
        open,
        high,
        low,
        close,
        volume: 1.0,
    }
}

/// A walk of `n` bars, one a minute, from a small deterministic generator.
fn walk(n: usize, seed: u64) -> Vec<Bar> {
    let mut state = seed | 1;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % 10_000) as f64 / 10_000.0
    };
    let mut price = 100.0;
    (0..n)
        .map(|i| {
            let open = price;
            let close = open * (0.98 + 0.04 * next());
            let high = open.max(close) * (1.0 + 0.01 * next());
            let low = open.min(close) * (1.0 - 0.01 * next());
            price = close;
            bar(i as i64 * MINUTE, open, high, low, close)
        })
        .collect()
}

fn series(bars: &[Bar], interval: i64) -> Series {
    let mut series = Series::new();
    series
        .set_bars(bars.iter().copied(), interval, Some(2))
        .expect("valid bars");
    series
}

fn all(series: &Series) -> Vec<Bar> {
    series.bars(0..series.len()).collect()
}

// --- scale modes ---

#[test]
fn every_mode_round_trips_a_value() {
    let values = [0.001, 0.5, 1.0, 99.75, 100.0, 46_925.65, 1.0e9];
    for mode in [
        ScaleMode::Normal,
        ScaleMode::Log,
        ScaleMode::Percent,
        ScaleMode::Indexed,
    ] {
        let map = ValueMap::new(mode, 250.0).expect("a valid base");
        for value in values {
            let scaled = map.to_scale(value);
            assert!(scaled.is_finite(), "{mode:?} {value}");
            let back = map.from_scale(scaled);
            // A percentage near -100 holds the value relative to the base, so the error is
            // measured against the larger of the two.
            let error = (back - value).abs() / value.max(250.0);
            assert!(error < 1e-14, "{mode:?}: {value} came back as {back}");
        }
    }
}

#[test]
fn each_mode_maps_as_its_definition_says() {
    let percent = ValueMap::new(ScaleMode::Percent, 200.0).expect("base");
    assert_eq!(percent.to_scale(200.0), 0.0);
    assert_eq!(percent.to_scale(250.0), 25.0);
    assert_eq!(percent.to_scale(100.0), -50.0);

    let indexed = ValueMap::new(ScaleMode::Indexed, 200.0).expect("base");
    assert_eq!(indexed.to_scale(200.0), 100.0);
    assert_eq!(indexed.to_scale(300.0), 150.0);

    let normal = ValueMap::new(ScaleMode::Normal, f64::NAN).expect("no base needed");
    assert_eq!(normal.to_scale(-3.5), -3.5);

    let log = ValueMap::new(ScaleMode::Log, f64::NAN).expect("no base needed");
    assert_eq!(log.to_scale(1.0), 0.0);
    // Equal ratios are equal distances.
    let a = log.to_scale(10.0) - log.to_scale(1.0);
    let b = log.to_scale(1000.0) - log.to_scale(100.0);
    assert!((a - b).abs() < 1e-12);
}

#[test]
fn values_a_mode_cannot_show_are_nan() {
    let log = ValueMap::new(ScaleMode::Log, 1.0).expect("base");
    for value in [0.0, -1.0, f64::NAN, f64::NEG_INFINITY] {
        assert!(log.to_scale(value).is_nan(), "{value}");
    }
    let percent = ValueMap::new(ScaleMode::Percent, 1.0).expect("base");
    assert!(percent.to_scale(f64::NAN).is_nan());
}

#[test]
fn a_base_of_zero_or_nan_has_no_map_for_the_relative_modes() {
    for base in [0.0, -0.0, f64::NAN, f64::INFINITY] {
        assert!(ValueMap::new(ScaleMode::Percent, base).is_none(), "{base}");
        assert!(ValueMap::new(ScaleMode::Indexed, base).is_none(), "{base}");
        assert!(ValueMap::new(ScaleMode::Normal, base).is_some());
        assert!(ValueMap::new(ScaleMode::Log, base).is_some());
    }
    // A negative base is a base: a percentage of a negative value is still defined.
    assert!(ValueMap::new(ScaleMode::Percent, -5.0).is_some());
}

#[test]
fn identity_is_the_normal_map() {
    let map = ValueMap::IDENTITY;
    assert_eq!(map.mode(), ScaleMode::Normal);
    assert_eq!(map.to_scale(12.5), 12.5);
    assert_eq!(map.from_scale(12.5), 12.5);
}

// --- log ticks ---

fn ticks(low: f64, high: f64, height: f64) -> Vec<LogTick> {
    let map = ValueMap::new(ScaleMode::Log, 1.0).expect("base");
    let mut out = Vec::new();
    log_ticks(
        map.to_scale(low),
        map.to_scale(high),
        height,
        30.0,
        &mut out,
    );
    out
}

#[test]
fn log_ticks_over_many_decades_are_one_two_five_times_a_power_of_ten() {
    let out = ticks(0.9, 120_000.0, 800.0);
    let values: Vec<f64> = out.iter().map(|t| t.value).collect();
    assert!(values.len() >= 6, "{values:?}");
    for tick in &out {
        let decade = libm::pow(10.0, libm::floor(libm::log10(tick.value)));
        let mantissa = tick.value / decade;
        assert!(
            [1.0, 2.0, 5.0].iter().any(|m| (mantissa - m).abs() < 1e-9),
            "{}",
            tick.value
        );
        assert!(tick.value >= 0.9 && tick.value <= 120_000.0);
    }
    assert!(values.contains(&1.0) && values.contains(&100_000.0));
    // Increasing, and never closer than the spacing.
    let map = ValueMap::new(ScaleMode::Log, 1.0).expect("base");
    let per_unit = 800.0 / (map.to_scale(120_000.0) - map.to_scale(0.9));
    for pair in out.windows(2) {
        let gap = (map.to_scale(pair[1].value) - map.to_scale(pair[0].value)) * per_unit;
        assert!(gap >= 30.0 - 1e-9, "{gap} between {pair:?}");
    }
}

#[test]
fn log_ticks_give_decimals_for_small_values() {
    let out = ticks(0.0011, 0.9, 600.0);
    let first = out.first().expect("ticks");
    assert!(first.value < 0.01);
    assert!(first.decimals >= 3, "{first:?}");
    let large = ticks(1_000.0, 1_000_000.0, 600.0);
    assert!(large.iter().all(|t| t.decimals == 0));
}

#[test]
fn log_ticks_over_a_narrow_range_are_linear_ticks_spaced_for_the_compressed_end() {
    let out = ticks(100.0, 130.0, 400.0);
    assert!(out.len() >= 4, "{out:?}");
    let step = out[1].value - out[0].value;
    for pair in out.windows(2) {
        assert!(
            (pair[1].value - pair[0].value - step).abs() < 1e-9,
            "{out:?}"
        );
    }
    let map = ValueMap::new(ScaleMode::Log, 1.0).expect("base");
    let per_unit = 400.0 / (map.to_scale(130.0) - map.to_scale(100.0));
    let top = &out[out.len() - 2..];
    let gap = (map.to_scale(top[1].value) - map.to_scale(top[0].value)) * per_unit;
    assert!(gap >= 30.0 - 1e-9, "{gap}");
}

#[test]
fn log_ticks_of_a_degenerate_range_are_empty() {
    let mut out = vec![LogTick {
        value: 1.0,
        decimals: 0,
    }];
    log_ticks(f64::NAN, 1.0, 100.0, 30.0, &mut out);
    assert!(out.is_empty());
    log_ticks(2.0, 1.0, 100.0, 30.0, &mut out);
    assert!(out.is_empty());
    log_ticks(1.0, 2.0, 0.0, 30.0, &mut out);
    assert!(out.is_empty());
    log_ticks(-800.0, 800.0, 400.0, 30.0, &mut out);
    assert!(out.len() < 400);
}

#[test]
fn log_ticks_reuse_the_buffer_without_growing_it() {
    let mut out = Vec::with_capacity(64);
    let map = ValueMap::new(ScaleMode::Log, 1.0).expect("base");
    log_ticks(map.to_scale(1.0), map.to_scale(1e6), 900.0, 30.0, &mut out);
    let capacity = out.capacity();
    for _ in 0..10 {
        log_ticks(map.to_scale(1.0), map.to_scale(1e6), 900.0, 30.0, &mut out);
    }
    assert_eq!(out.capacity(), capacity);
}

// --- Heikin Ashi ---

/// The definition, written out for a whole list.
fn model_heikin_ashi(bars: &[Bar]) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::new();
    for b in bars {
        let close = (b.open + b.high + b.low + b.close) / 4.0;
        let open = match out.last() {
            Some(p) => (p.open + p.close) / 2.0,
            None => (b.open + b.close) / 2.0,
        };
        out.push(Bar {
            time: b.time,
            open,
            high: b.high.max(open).max(close),
            low: b.low.min(open).min(close),
            close,
            volume: b.volume,
        });
    }
    out
}

fn assert_close(a: &[Bar], b: &[Bar]) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        assert_eq!(x.time, y.time);
        for (p, q) in [
            (x.open, y.open),
            (x.high, y.high),
            (x.low, y.low),
            (x.close, y.close),
        ] {
            assert!((p - q).abs() <= 1e-12 * q.abs(), "{x:?} {y:?}");
        }
        assert_eq!(x.volume, y.volume);
    }
}

#[test]
fn heikin_ashi_follows_its_definition() {
    let bars = walk(500, 7);
    let mut ha = HeikinAshi::new();
    ha.rebuild(&series(&bars, MINUTE));
    assert_close(&all(ha.series()), &model_heikin_ashi(&bars));

    let first = heikin_ashi_bar(None, &bars[0]);
    assert_eq!(first.open, (bars[0].open + bars[0].close) / 2.0);
}

#[test]
fn heikin_ashi_of_huge_values_stays_finite() {
    let big = f64::MAX / 2.0;
    let b = bar(0, big, big * 1.5, big, big * 1.5);
    let ha = heikin_ashi_bar(None, &b);
    assert!(ha.open.is_finite() && ha.close.is_finite() && ha.high.is_finite());
    let next = heikin_ashi_bar(Some(&ha), &b);
    assert!(next.open.is_finite());
}

#[test]
fn heikin_ashi_follows_live_updates_as_a_rebuild_would() {
    let bars = walk(300, 11);
    let mut source = series(&bars[..100], MINUTE);
    let mut ha = HeikinAshi::new();
    ha.rebuild(&source);
    let mut live = bars[99];
    for (step, b) in bars[100..].iter().enumerate() {
        // A few versions of the last bar, then a new one.
        for k in 0..3 {
            live.close *= 1.0 + 0.001 * (k as f64 - 1.0);
            live.high = live.high.max(live.close);
            live.low = live.low.min(live.close);
            source.replace_last(live).expect("replace");
            ha.follow_end(&source, source.len() - 1);
        }
        source.append(*b).expect("append");
        ha.follow_end(&source, source.len() - 1);
        live = *b;
        if step % 50 == 0 {
            let mut rebuilt = HeikinAshi::new();
            rebuilt.rebuild(&source);
            assert_eq!(all(ha.series()), all(rebuilt.series()), "step {step}");
        }
    }
    let mut rebuilt = HeikinAshi::new();
    rebuilt.rebuild(&source);
    assert_eq!(all(ha.series()), all(rebuilt.series()));
}

#[test]
fn heikin_ashi_follows_several_appended_bars_at_once() {
    let bars = walk(50, 3);
    let mut source = series(&bars[..20], MINUTE);
    let mut ha = HeikinAshi::new();
    ha.rebuild(&source);
    let changed_from = source.len() - 1;
    let mut last = bars[19];
    last.close += 1.0;
    last.high += 1.0;
    source.replace_last(last).expect("replace");
    for b in &bars[20..30] {
        source.append(*b).expect("append");
    }
    ha.follow_end(&source, changed_from);
    let mut rebuilt = HeikinAshi::new();
    rebuilt.rebuild(&source);
    assert_eq!(all(ha.series()), all(rebuilt.series()));
}

#[test]
fn heikin_ashi_of_no_bars_is_empty_and_follows_a_shrunk_source() {
    let mut ha = HeikinAshi::new();
    ha.rebuild(&Series::new());
    assert!(ha.series().is_empty());
    let bars = walk(10, 5);
    ha.rebuild(&series(&bars, MINUTE));
    // A source that is shorter than what was built: the end is rebuilt from it.
    let shorter = series(&bars[..4], MINUTE);
    ha.follow_end(&shorter, 3);
    assert_eq!(all(ha.series()), model_heikin_ashi(&bars[..4]));
    // A change index past the end does nothing harmful.
    ha.follow_end(&shorter, 99);
    assert_eq!(ha.series().len(), 4);
}

// --- compare alignment ---

/// The definition: for a bucket `[start, end)`, the close of the last compare bar that
/// starts before `end` and ends after `start`.
fn model_align(buckets: &[(i64, i64)], compare: &[Bar], interval: i64) -> Vec<f64> {
    buckets
        .iter()
        .map(|&(start, end)| {
            compare
                .iter()
                .rfind(|b| b.time < end && b.time + interval > start)
                .map_or(f64::NAN, |b| b.close)
        })
        .collect()
}

fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()))
}

fn buckets(times: &[i64], length: i64) -> Vec<(i64, i64)> {
    times.iter().map(|&t| (t, t + length)).collect()
}

#[test]
fn equal_intervals_align_bar_for_bar() {
    let main: Vec<i64> = (0..50).map(|i| i * MINUTE).collect();
    let compare = walk(50, 9);
    let b = buckets(&main, MINUTE);
    let mut out = Vec::new();
    align_compare(&b, &series(&compare, MINUTE), &mut out);
    assert!(same(&out, &model_align(&b, &compare, MINUTE)));
    assert_eq!(out[10], compare[10].close);
}

#[test]
fn gaps_in_either_series_leave_gaps() {
    // The compare series misses minutes 10 to 19; the main series misses 30 to 34.
    let compare: Vec<Bar> = walk(60, 13)
        .into_iter()
        .filter(|b| !(10 * MINUTE..20 * MINUTE).contains(&b.time))
        .collect();
    let main: Vec<i64> = (0..60)
        .filter(|i| !(30..35).contains(i))
        .map(|i| i * MINUTE)
        .collect();
    let b = buckets(&main, MINUTE);
    let mut out = Vec::new();
    align_compare(&b, &series(&compare, MINUTE), &mut out);
    let model = model_align(&b, &compare, MINUTE);
    assert!(same(&out, &model), "{out:?}\n{model:?}");
    assert!(out[12].is_nan());
    assert!(!out[9].is_nan() && !out[20].is_nan());
}

#[test]
fn a_longer_compare_interval_gives_each_bar_the_close_of_its_period() {
    // Hourly compare bars against one-minute bars over three hours.
    let compare: Vec<Bar> = (0..3)
        .map(|h| bar(h * HOUR, 10.0, 11.0, 9.0, 10.0 + h as f64))
        .collect();
    let main: Vec<i64> = (0..180).map(|i| i * MINUTE).collect();
    let b = buckets(&main, MINUTE);
    let mut out = Vec::new();
    align_compare(&b, &series(&compare, HOUR), &mut out);
    assert!(same(&out, &model_align(&b, &compare, HOUR)));
    assert_eq!(out[0], 10.0);
    assert_eq!(out[59], 10.0);
    assert_eq!(out[60], 11.0);
    assert_eq!(out[179], 12.0);
}

#[test]
fn a_shorter_compare_interval_gives_each_bar_its_last_close() {
    // One-minute compare bars against hourly bars, with the last minutes of hour 1 missing.
    let compare: Vec<Bar> = walk(180, 17)
        .into_iter()
        .filter(|b| !(100 * MINUTE..120 * MINUTE).contains(&b.time))
        .collect();
    let main = [0, HOUR, 2 * HOUR];
    let b = buckets(&main, HOUR);
    let mut out = Vec::new();
    align_compare(&b, &series(&compare, MINUTE), &mut out);
    assert!(same(&out, &model_align(&b, &compare, MINUTE)));
    assert_eq!(out[0], compare[59].close);
    assert_eq!(out[1], compare[99].close);
}

#[test]
fn bars_before_and_after_the_compare_series_have_no_value() {
    let compare: Vec<Bar> = (10..20)
        .map(|i| bar(i * MINUTE, 1.0, 1.0, 1.0, i as f64))
        .collect();
    let main: Vec<i64> = (0..30).map(|i| i * MINUTE).collect();
    let b = buckets(&main, MINUTE);
    let mut out = Vec::new();
    align_compare(&b, &series(&compare, MINUTE), &mut out);
    assert!(same(&out, &model_align(&b, &compare, MINUTE)));
    assert!(out[9].is_nan() && out[20].is_nan());
    assert_eq!(out[19], 19.0);

    let mut none = Vec::new();
    align_compare(&b, &Series::new(), &mut none);
    assert_eq!(none.len(), 30);
    assert!(none.iter().all(|v| v.is_nan()));
}

#[test]
fn one_bucket_aligns_as_the_batch_does() {
    let compare: Vec<Bar> = walk(400, 23)
        .into_iter()
        .filter(|b| b.time % (7 * MINUTE) != 0)
        .collect();
    let compare_series = series(&compare, MINUTE);
    let main: Vec<i64> = (0..140).map(|i| i * 3 * MINUTE - 2 * MINUTE).collect();
    let b = buckets(&main, 3 * MINUTE);
    let mut out = Vec::new();
    align_compare(&b, &compare_series, &mut out);
    assert!(same(&out, &model_align(&b, &compare, MINUTE)));
    for (k, &(start, end)) in b.iter().enumerate() {
        let one = align_compare_one(start, end, &compare_series);
        assert!(same(&[one], &[out[k]]), "bucket {k}");
    }
}
