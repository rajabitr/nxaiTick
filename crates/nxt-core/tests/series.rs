//! Candle storage against a plain `Vec<Bar>` model.

mod common;

use common::{flat_bar, gappy_bars, regular_bars, Rng};
use nxt_core::series::{
    DEFAULT_DISPLAY_PRECISION, DEFAULT_INTERVAL_MS, DISPLAY_PRECISION_BARS, MAX_AUTO_PRECISION,
    MAX_PRICE_PRECISION,
};
use nxt_core::{Bar, Field, Series, SeriesError, CHUNK_LEN};

const MINUTE: i64 = 60_000;

fn series_of(bars: &[Bar], interval: i64) -> Series {
    let mut series = Series::new();
    series
        .set_bars(bars, interval, None)
        .expect("the bars are valid");
    series
}

/// Lengths around the chunk boundaries.
fn boundary_lengths() -> [usize; 8] {
    [
        0,
        1,
        2,
        CHUNK_LEN - 1,
        CHUNK_LEN,
        CHUNK_LEN + 1,
        2 * CHUNK_LEN,
        2 * CHUNK_LEN + 1,
    ]
}

fn naive_low_high(bars: &[Bar]) -> Option<(f64, f64)> {
    if bars.is_empty() {
        return None;
    }
    let low = bars.iter().map(|b| b.low).fold(f64::INFINITY, f64::min);
    let high = bars
        .iter()
        .map(|b| b.high)
        .fold(f64::NEG_INFINITY, f64::max);
    Some((low, high))
}

fn naive_max_volume(bars: &[Bar]) -> Option<f64> {
    bars.iter().map(|b| b.volume).reduce(f64::max)
}

/// Checks every read against the model.
fn assert_matches_model(series: &Series, model: &[Bar]) {
    let n = model.len();
    assert_eq!(series.len(), n);
    assert_eq!(series.is_empty(), n == 0);
    assert_eq!(series.first(), model.first().copied());
    assert_eq!(series.last(), model.last().copied());
    for (i, bar) in model.iter().enumerate() {
        assert_eq!(series.bar(i), Some(*bar), "bar {i}");
        assert_eq!(series.time(i), Some(bar.time));
        assert_eq!(series.open(i), Some(bar.open));
        assert_eq!(series.high(i), Some(bar.high));
        assert_eq!(series.low(i), Some(bar.low));
        assert_eq!(series.close(i), Some(bar.close));
        assert_eq!(series.volume(i), Some(bar.volume));
    }
    for past in [n, n + 1, n + CHUNK_LEN, usize::MAX] {
        assert_eq!(series.bar(past), None);
        assert_eq!(series.time(past), None);
        assert_eq!(series.open(past), None);
        assert_eq!(series.high(past), None);
        assert_eq!(series.low(past), None);
        assert_eq!(series.close(past), None);
        assert_eq!(series.volume(past), None);
    }
    let collected: Vec<Bar> = series.bars(0..n).collect();
    assert_eq!(collected, model);
    assert_eq!(series.high_low(0..n), naive_low_high(model));
    assert_eq!(series.max_volume(0..n), naive_max_volume(model));
}

fn assert_lookup_matches_model(series: &Series, model: &[Bar], time: i64) {
    let lower = model.iter().filter(|b| b.time < time).count();
    assert_eq!(series.lower_bound(time), lower, "lower_bound({time})");
    assert_eq!(
        series.index_of(time),
        model.iter().position(|b| b.time == time),
        "index_of({time})"
    );
    assert_eq!(
        series.last_at_or_before(time),
        model.iter().rposition(|b| b.time <= time),
        "last_at_or_before({time})"
    );
    assert_eq!(
        series.first_at_or_after(time),
        model.iter().position(|b| b.time >= time),
        "first_at_or_after({time})"
    );
}

#[test]
fn a_new_series_is_empty() {
    let series = Series::new();
    assert_matches_model(&series, &[]);
    assert_eq!(series.interval_ms(), DEFAULT_INTERVAL_MS);
    assert_eq!(series.price_precision(), None);
    assert_eq!(series.lower_bound(0), 0);
    assert_eq!(series.index_of(0), None);
    assert_eq!(series.last_at_or_before(i64::MAX), None);
    assert_eq!(series.first_at_or_after(i64::MIN), None);
    assert_eq!(series.time_at(0), None);
    assert_eq!(series.logical_index_at(0), None);
    assert_eq!(series.first_logical_at_or_after(0), None);
    assert_eq!(series.high_low(0..10), None);
    assert_eq!(series.max_volume(0..10), None);
    assert_eq!(series.runs(0..10).count(), 0);
    assert_eq!(series.bars(0..10).count(), 0);
    assert_eq!(Series::default().len(), 0);
}

#[test]
fn every_read_matches_the_model_at_chunk_boundaries() {
    let mut rng = Rng::new(1);
    for n in boundary_lengths() {
        let model = gappy_bars(&mut rng, n, 1_700_000_000_000, MINUTE);
        let series = series_of(&model, MINUTE);
        assert_matches_model(&series, &model);
    }
}

#[test]
fn appending_one_bar_at_a_time_matches_loading_them_at_once() {
    let mut rng = Rng::new(2);
    let model = gappy_bars(&mut rng, 2 * CHUNK_LEN + 1, -5_000_000, MINUTE);
    let mut series = Series::new();
    for (i, bar) in model.iter().enumerate() {
        assert_eq!(series.append(*bar), Ok(()));
        if boundary_lengths().contains(&(i + 1)) {
            assert_matches_model(&series, &model[..=i]);
        }
    }
    assert_matches_model(&series, &model);
}

#[test]
fn time_lookups_match_the_model() {
    let mut rng = Rng::new(3);
    for n in boundary_lengths() {
        let model = gappy_bars(&mut rng, n, 1_000_000, MINUTE);
        let series = series_of(&model, MINUTE);
        let mut probes = vec![i64::MIN, i64::MAX, 0, 999_999, 1_000_000];
        // Every bar near a chunk boundary and a sample of the others, with the times just
        // before and after.
        for (i, bar) in model.iter().enumerate() {
            let near_boundary = i % CHUNK_LEN < 2 || i % CHUNK_LEN > CHUNK_LEN - 3;
            if near_boundary || i % 37 == 0 || i + 2 >= n {
                probes.extend([bar.time - 1, bar.time, bar.time + 1]);
            }
        }
        for _ in 0..200 {
            probes.push(rng.int(900_000, 1_000_000 + 3 * n as i64 * MINUTE));
        }
        for time in probes {
            assert_lookup_matches_model(&series, &model, time);
        }
    }
}

#[test]
fn range_queries_match_the_model() {
    let mut rng = Rng::new(4);
    let n = 3 * CHUNK_LEN + 17;
    let model = gappy_bars(&mut rng, n, 0, MINUTE);
    let series = series_of(&model, MINUTE);
    let mut ranges = vec![
        0..0,
        0..1,
        0..n,
        n - 1..n,
        n..n,
        CHUNK_LEN..2 * CHUNK_LEN,
        CHUNK_LEN - 1..2 * CHUNK_LEN,
        CHUNK_LEN..2 * CHUNK_LEN + 1,
        CHUNK_LEN - 1..2 * CHUNK_LEN + 1,
        CHUNK_LEN + 1..2 * CHUNK_LEN - 1,
        0..CHUNK_LEN,
        3 * CHUNK_LEN..n,
        3 * CHUNK_LEN - 1..n,
    ];
    // A range that ends before it starts is empty.
    let (late, early) = (5, 3);
    ranges.push(late..early);
    for _ in 0..500 {
        let a = rng.below(n as u64 + 1) as usize;
        let b = rng.below(n as u64 + 1) as usize;
        ranges.push(a.min(b)..a.max(b));
    }
    for range in ranges {
        let slice = model.get(range.clone()).unwrap_or(&[]);
        assert_eq!(
            series.high_low(range.clone()),
            naive_low_high(slice),
            "{range:?}"
        );
        assert_eq!(series.max_volume(range.clone()), naive_max_volume(slice));
        let bars: Vec<Bar> = series.bars(range.clone()).collect();
        assert_eq!(bars, slice, "{range:?}");
    }
}

#[test]
fn ranges_are_clamped_to_the_series() {
    let mut rng = Rng::new(5);
    let n = CHUNK_LEN + 5;
    let model = regular_bars(&mut rng, n, 0, MINUTE);
    let series = series_of(&model, MINUTE);
    assert_eq!(series.high_low(0..usize::MAX), naive_low_high(&model));
    assert_eq!(
        series.max_volume(10..n + 99),
        naive_max_volume(&model[10..])
    );
    assert_eq!(series.high_low(n..usize::MAX), None);
    assert_eq!(series.high_low(n + 5..n + 9), None);
    assert_eq!(series.max_volume(usize::MAX..usize::MAX), None);
    assert_eq!(series.bars(n - 2..usize::MAX).count(), 2);
    assert_eq!(series.runs(usize::MAX - 1..usize::MAX).count(), 0);
}

#[test]
fn runs_are_column_slices_split_at_chunk_boundaries() {
    let mut rng = Rng::new(6);
    let n = 2 * CHUNK_LEN + 1;
    let model = regular_bars(&mut rng, n, 0, MINUTE);
    let series = series_of(&model, MINUTE);

    let starts: Vec<(usize, usize)> = series.runs(0..n).map(|r| (r.start, r.len())).collect();
    assert_eq!(
        starts,
        [(0, CHUNK_LEN), (CHUNK_LEN, CHUNK_LEN), (2 * CHUNK_LEN, 1)]
    );
    let inner: Vec<(usize, usize)> = series
        .runs(CHUNK_LEN - 1..CHUNK_LEN + 1)
        .map(|r| (r.start, r.len()))
        .collect();
    assert_eq!(inner, [(CHUNK_LEN - 1, 1), (CHUNK_LEN, 1)]);
    assert_eq!(series.runs(7..7).count(), 0);

    for range in [0..n, 3..CHUNK_LEN, CHUNK_LEN - 3..2 * CHUNK_LEN + 1, 10..20] {
        let mut next = range.start;
        for run in series.runs(range.clone()) {
            assert!(!run.is_empty());
            assert_eq!(run.start, next);
            for column in [run.open, run.high, run.low, run.close, run.volume] {
                assert_eq!(column.len(), run.time.len());
            }
            for k in 0..run.len() {
                let bar = model[run.start + k];
                assert_eq!(run.bar(k), Some(bar));
                assert_eq!(run.time[k], bar.time);
                assert_eq!(run.open[k], bar.open);
                assert_eq!(run.high[k], bar.high);
                assert_eq!(run.low[k], bar.low);
                assert_eq!(run.close[k], bar.close);
                assert_eq!(run.volume[k], bar.volume);
            }
            assert_eq!(run.bar(run.len()), None);
            next += run.len();
        }
        assert_eq!(next, range.end);
    }
}

#[test]
fn appending_never_moves_stored_bars() {
    let mut rng = Rng::new(7);
    let model = regular_bars(&mut rng, 3 * CHUNK_LEN + 2, 0, MINUTE);
    let mut series = Series::new();
    series.append(model[0]).unwrap();
    let first_chunk = series.runs(0..1).next().unwrap().time.as_ptr();
    let mut second_chunk = None;
    for (i, bar) in model.iter().enumerate().skip(1) {
        series.append(*bar).unwrap();
        if i == CHUNK_LEN {
            second_chunk = Some(
                series
                    .runs(CHUNK_LEN..CHUNK_LEN + 1)
                    .next()
                    .unwrap()
                    .close
                    .as_ptr(),
            );
        }
    }
    assert_eq!(series.runs(0..1).next().unwrap().time.as_ptr(), first_chunk);
    assert_eq!(
        series
            .runs(CHUNK_LEN..CHUNK_LEN + 1)
            .next()
            .map(|r| r.close.as_ptr()),
        second_chunk
    );
    assert_matches_model(&series, &model);
}

#[test]
fn a_clone_is_independent_and_does_not_move_its_bars_either() {
    let mut rng = Rng::new(18);
    let model = regular_bars(&mut rng, CHUNK_LEN + 10, 0, MINUTE);
    let original = series_of(&model, MINUTE);
    let mut copy = original.clone();
    assert_matches_model(&copy, &model);
    let last_chunk = copy
        .runs(CHUNK_LEN..CHUNK_LEN + 1)
        .next()
        .unwrap()
        .low
        .as_ptr();
    let mut grown = model.clone();
    for i in 0..CHUNK_LEN as i64 {
        let bar = flat_bar(
            model[model.len() - 1].time + (i + 1) * MINUTE,
            50_000.0 + i as f64,
        );
        copy.append(bar).unwrap();
        grown.push(bar);
    }
    assert_eq!(
        copy.runs(CHUNK_LEN..CHUNK_LEN + 1)
            .next()
            .unwrap()
            .low
            .as_ptr(),
        last_chunk
    );
    assert_matches_model(&copy, &grown);
    // The original did not change.
    assert_matches_model(&original, &model);
}

#[test]
fn set_bars_accepts_slices_vectors_and_iterators() {
    let mut rng = Rng::new(8);
    let model = regular_bars(&mut rng, 10, 0, MINUTE);
    let mut series = Series::new();
    series.set_bars(&model, MINUTE, Some(2)).unwrap();
    assert_matches_model(&series, &model);
    series.set_bars(model.clone(), MINUTE, Some(2)).unwrap();
    assert_matches_model(&series, &model);
    series
        .set_bars(model.iter().rev().rev().copied(), MINUTE, Some(2))
        .unwrap();
    assert_matches_model(&series, &model);
    series.set_bars(&model[..3], 5 * MINUTE, None).unwrap();
    assert_matches_model(&series, &model[..3]);
    assert_eq!(series.interval_ms(), 5 * MINUTE);
    assert_eq!(series.price_precision(), None);
}

#[test]
fn an_empty_set_clears_the_bars_and_still_sets_the_metadata() {
    let mut rng = Rng::new(9);
    let model = regular_bars(&mut rng, CHUNK_LEN + 1, 0, MINUTE);
    let mut series = series_of(&model, MINUTE);
    let none: [Bar; 0] = [];
    series.set_bars(none, 3_600_000, Some(4)).unwrap();
    assert_matches_model(&series, &[]);
    assert_eq!(series.interval_ms(), 3_600_000);
    assert_eq!(series.price_precision(), Some(4));

    let mut series = series_of(&model, MINUTE);
    series.clear();
    assert_matches_model(&series, &[]);
    assert_eq!(series.interval_ms(), MINUTE);
    // A cleared series accepts any first time again.
    series.append(flat_bar(-5, 1.0)).unwrap();
    assert_eq!(series.len(), 1);
}

#[test]
fn interval_and_precision_are_validated() {
    let mut series = Series::new();
    let bars = [flat_bar(0, 1.0)];
    for interval in [0, -1, i64::MIN] {
        assert_eq!(
            series.set_bars(bars, interval, None),
            Err(SeriesError::BadInterval)
        );
        assert_eq!(
            series.set_interval_ms(interval),
            Err(SeriesError::BadInterval)
        );
    }
    assert_eq!(
        series.set_bars(bars, MINUTE, Some(MAX_PRICE_PRECISION + 1)),
        Err(SeriesError::BadPrecision)
    );
    assert_eq!(
        series.set_price_precision(Some(255)),
        Err(SeriesError::BadPrecision)
    );
    assert_eq!(series.len(), 0);
    assert_eq!(series.interval_ms(), DEFAULT_INTERVAL_MS);
    assert_eq!(series.price_precision(), None);

    assert_eq!(series.set_bars(bars, 1, Some(MAX_PRICE_PRECISION)), Ok(()));
    assert_eq!(series.interval_ms(), 1);
    assert_eq!(series.price_precision(), Some(12));
    assert_eq!(series.set_interval_ms(i64::MAX), Ok(()));
    assert_eq!(series.interval_ms(), i64::MAX);
    assert_eq!(series.set_price_precision(Some(0)), Ok(()));
    assert_eq!(series.price_precision(), Some(0));
    assert_eq!(series.set_price_precision(None), Ok(()));
    assert_eq!(series.price_precision(), None);
}

/// Every way a single bar can be bad, with the field the error must name.
fn bad_values() -> Vec<(f64, &'static str)> {
    vec![
        (f64::NAN, "NaN"),
        (f64::INFINITY, "+inf"),
        (f64::NEG_INFINITY, "-inf"),
    ]
}

fn with_field(mut bar: Bar, field: Field, value: f64) -> Bar {
    match field {
        Field::Open => bar.open = value,
        Field::High => bar.high = value,
        Field::Low => bar.low = value,
        Field::Close => bar.close = value,
        Field::Volume => bar.volume = value,
    }
    bar
}

const FIELDS: [Field; 5] = [
    Field::Open,
    Field::High,
    Field::Low,
    Field::Close,
    Field::Volume,
];

#[test]
fn a_rejected_replacement_names_the_bar_and_leaves_the_old_data() {
    let mut rng = Rng::new(10);
    let old = regular_bars(&mut rng, CHUNK_LEN + 3, 0, MINUTE);
    let new = regular_bars(&mut rng, CHUNK_LEN + 9, 5_000, MINUTE);
    let mut series = Series::new();
    series.set_bars(&old, MINUTE, Some(3)).unwrap();

    let check_unchanged = |series: &Series| {
        assert_matches_model(series, &old);
        assert_eq!(series.interval_ms(), MINUTE);
        assert_eq!(series.price_precision(), Some(3));
    };

    for at in [0, 1, CHUNK_LEN - 1, CHUNK_LEN, CHUNK_LEN + 8] {
        for field in FIELDS {
            for (value, name) in bad_values() {
                let mut bars = new.clone();
                bars[at] = with_field(bars[at], field, value);
                assert_eq!(
                    series.set_bars(&bars, 2 * MINUTE, Some(5)),
                    Err(SeriesError::NotFinite { index: at, field }),
                    "{name} in {field:?} of bar {at}"
                );
                check_unchanged(&series);
            }
        }
    }
    for at in [1, CHUNK_LEN - 1, CHUNK_LEN, CHUNK_LEN + 8] {
        // A duplicate time.
        let mut bars = new.clone();
        bars[at].time = bars[at - 1].time;
        assert_eq!(
            series.set_bars(&bars, 2 * MINUTE, Some(5)),
            Err(SeriesError::TimeNotIncreasing { index: at })
        );
        check_unchanged(&series);
        // A time that goes back.
        bars[at].time = bars[at - 1].time - 1;
        assert_eq!(
            series.set_bars(&bars, 2 * MINUTE, Some(5)),
            Err(SeriesError::TimeNotIncreasing { index: at })
        );
        check_unchanged(&series);
    }
    // Bad metadata is reported before any bar is looked at.
    assert_eq!(
        series.set_bars(&new, 0, None),
        Err(SeriesError::BadInterval)
    );
    assert_eq!(
        series.set_bars(&new, MINUTE, Some(13)),
        Err(SeriesError::BadPrecision)
    );
    check_unchanged(&series);

    // The first bad field in the order open, high, low, close, volume is the one named,
    // and a field error is reported before a time error on the same bar.
    let mut bars = new.clone();
    bars[4].volume = f64::NAN;
    bars[4].low = f64::INFINITY;
    bars[4].time = bars[3].time;
    assert_eq!(
        series.set_bars(&bars, MINUTE, None),
        Err(SeriesError::NotFinite {
            index: 4,
            field: Field::Low
        })
    );
    check_unchanged(&series);

    // The good set still goes in.
    assert_eq!(series.set_bars(&new, 2 * MINUTE, Some(5)), Ok(()));
    assert_matches_model(&series, &new);
}

#[test]
fn append_is_validated_and_leaves_the_series_on_error() {
    let mut rng = Rng::new(12);
    for n in [1, CHUNK_LEN - 1, CHUNK_LEN, CHUNK_LEN + 1] {
        let model = regular_bars(&mut rng, n, 0, MINUTE);
        let mut series = series_of(&model, MINUTE);
        let last_time = model[n - 1].time;
        let good = flat_bar(last_time + MINUTE, 7.0);

        assert_eq!(
            series.append(Bar {
                time: last_time,
                ..good
            }),
            Err(SeriesError::TimeNotIncreasing { index: n })
        );
        assert_eq!(
            series.append(Bar {
                time: last_time - 1,
                ..good
            }),
            Err(SeriesError::TimeNotIncreasing { index: n })
        );
        assert_eq!(
            series.append(Bar {
                time: i64::MIN,
                ..good
            }),
            Err(SeriesError::TimeNotIncreasing { index: n })
        );
        for field in FIELDS {
            for (value, _) in bad_values() {
                assert_eq!(
                    series.append(with_field(good, field, value)),
                    Err(SeriesError::NotFinite { index: n, field })
                );
            }
        }
        assert_matches_model(&series, &model);

        // One millisecond later is enough.
        let next = Bar {
            time: last_time + 1,
            ..good
        };
        assert_eq!(series.append(next), Ok(()));
        let mut grown = model.clone();
        grown.push(next);
        assert_matches_model(&series, &grown);
    }
    // The first bar of a series may have any time.
    let mut series = Series::new();
    assert_eq!(series.append(flat_bar(i64::MIN, 1.0)), Ok(()));
    assert_eq!(series.append(flat_bar(i64::MAX, 1.0)), Ok(()));
    assert_eq!(
        series.append(flat_bar(i64::MAX, 1.0)),
        Err(SeriesError::TimeNotIncreasing { index: 2 })
    );
}

#[test]
fn replace_last_overwrites_the_newest_bar_only() {
    let mut rng = Rng::new(13);
    for n in [1, 2, CHUNK_LEN - 1, CHUNK_LEN, CHUNK_LEN + 1, 2 * CHUNK_LEN] {
        let mut model = regular_bars(&mut rng, n, 0, MINUTE);
        let mut series = series_of(&model, MINUTE);
        let last_time = model[n - 1].time;

        let replacement = Bar {
            time: last_time,
            open: 1.0,
            high: 9_999.0,
            low: -9_999.0,
            close: 2.0,
            volume: 1.0e9,
        };
        assert_eq!(series.replace_last(replacement), Ok(()));
        model[n - 1] = replacement;
        assert_matches_model(&series, &model);

        // Taking the extremes away again must lower the range results.
        let calm = flat_bar(last_time, 1_000.0);
        assert_eq!(series.replace_last(calm), Ok(()));
        model[n - 1] = calm;
        assert_matches_model(&series, &model);
        let from = n.saturating_sub(CHUNK_LEN + 1);
        assert_eq!(series.high_low(from..n), naive_low_high(&model[from..]));
        assert_eq!(series.max_volume(from..n), naive_max_volume(&model[from..]));

        assert_eq!(
            series.replace_last(Bar {
                time: last_time + 1,
                ..calm
            }),
            Err(SeriesError::TimeMismatch)
        );
        assert_eq!(
            series.replace_last(Bar {
                time: last_time - 1,
                ..calm
            }),
            Err(SeriesError::TimeMismatch)
        );
        for field in FIELDS {
            assert_eq!(
                series.replace_last(with_field(calm, field, f64::NAN)),
                Err(SeriesError::NotFinite {
                    index: n - 1,
                    field
                })
            );
        }
        assert_matches_model(&series, &model);

        // An append after a replace continues normally.
        let next = flat_bar(last_time + MINUTE, 3.0);
        assert_eq!(series.append(next), Ok(()));
        model.push(next);
        assert_matches_model(&series, &model);
    }
    assert_eq!(
        Series::new().replace_last(flat_bar(0, 1.0)),
        Err(SeriesError::NoLastBar)
    );
}

#[test]
fn errors_describe_themselves() {
    let errors = [
        SeriesError::NotFinite {
            index: 7,
            field: Field::High,
        },
        SeriesError::TimeNotIncreasing { index: 9 },
        SeriesError::TimeMismatch,
        SeriesError::NoLastBar,
        SeriesError::BadInterval,
        SeriesError::BadPrecision,
    ];
    let texts: Vec<String> = errors.iter().map(|e| e.to_string()).collect();
    assert_eq!(texts[0], "bar 7: High is not a finite number");
    assert_eq!(texts[1], "bar 9: time is not after the previous bar");
    for (i, text) in texts.iter().enumerate() {
        assert!(!text.is_empty());
        assert!(texts.iter().skip(i + 1).all(|other| other != text));
    }
    let boxed: Box<dyn std::error::Error> = Box::new(SeriesError::NoLastBar);
    assert!(boxed.source().is_none());
}

#[test]
fn time_at_gives_bar_times_inside_and_extrapolates_outside() {
    let mut rng = Rng::new(14);
    let n = CHUNK_LEN + 2;
    let model = gappy_bars(&mut rng, n, 1_000_000, MINUTE);
    let series = series_of(&model, MINUTE);
    let first = model[0].time;
    let last = model[n - 1].time;
    for (i, bar) in model.iter().enumerate() {
        assert_eq!(series.time_at(i as i64), Some(bar.time));
    }
    assert_eq!(series.time_at(-1), Some(first - MINUTE));
    assert_eq!(series.time_at(-250), Some(first - 250 * MINUTE));
    assert_eq!(series.time_at(n as i64), Some(last + MINUTE));
    assert_eq!(series.time_at(n as i64 + 99), Some(last + 100 * MINUTE));
    // Far outside, the time saturates instead of overflowing.
    assert_eq!(series.time_at(i64::MAX), Some(i64::MAX));
    assert_eq!(series.time_at(i64::MIN), Some(i64::MIN));
}

#[test]
fn logical_index_at_inverts_time_at() {
    let mut rng = Rng::new(15);
    let n = CHUNK_LEN + 2;
    let model = gappy_bars(&mut rng, n, 1_000_000, MINUTE);
    let series = series_of(&model, MINUTE);
    for logical in (-300..n as i64 + 300).step_by(7).chain([0, n as i64 - 1]) {
        let time = series.time_at(logical).unwrap();
        assert_eq!(
            series.logical_index_at(time),
            Some(logical as f64),
            "{logical}"
        );
    }
    // Between two bars the index is interpolated.
    let series = series_of(
        &[
            flat_bar(1_000, 1.0),
            flat_bar(1_400, 1.0),
            flat_bar(1_500, 1.0),
        ],
        100,
    );
    assert_eq!(series.logical_index_at(1_100), Some(0.25));
    assert_eq!(series.logical_index_at(1_200), Some(0.5));
    assert_eq!(series.logical_index_at(1_450), Some(1.5));
    // Outside, it follows the interval.
    assert_eq!(series.logical_index_at(950), Some(-0.5));
    assert_eq!(series.logical_index_at(800), Some(-2.0));
    assert_eq!(series.logical_index_at(1_550), Some(2.5));
    assert_eq!(series.logical_index_at(1_800), Some(5.0));
    // It never decreases and never fails at the extremes.
    let mut previous = f64::NEG_INFINITY;
    for time in [
        i64::MIN,
        -5,
        800,
        999,
        1_000,
        1_001,
        1_399,
        1_400,
        1_499,
        1_500,
        1_501,
        i64::MAX,
    ] {
        let index = series.logical_index_at(time).unwrap();
        assert!(index.is_finite());
        assert!(index >= previous, "{time}");
        previous = index;
    }
}

#[test]
fn first_logical_at_or_after_is_the_ceiling_of_the_time_axis() {
    let series = series_of(
        &[
            flat_bar(1_000, 1.0),
            flat_bar(1_400, 1.0),
            flat_bar(1_500, 1.0),
        ],
        100,
    );
    let cases = [
        (1_000, 0),
        (1_001, 1),
        (1_400, 1),
        (1_401, 2),
        (1_500, 2),
        (1_501, 3),
        (1_600, 3),
        (1_601, 4),
        (1_700, 4),
        (999, 0),
        (901, 0),
        (900, -1),
        (899, -1),
        (801, -1),
        (800, -2),
        (700, -3),
    ];
    for (time, expected) in cases {
        assert_eq!(
            series.first_logical_at_or_after(time),
            Some(expected),
            "{time}"
        );
    }
    assert_eq!(
        series.first_logical_at_or_after(i64::MAX),
        Some(92_233_720_368_547_746)
    );
    assert_eq!(
        series.first_logical_at_or_after(i64::MIN),
        Some(-92_233_720_368_547_768)
    );

    // The defining property, against time_at, on a larger gappy series.
    let mut rng = Rng::new(16);
    let n = CHUNK_LEN + 2;
    let model = gappy_bars(&mut rng, n, 1_000_000, MINUTE);
    let series = series_of(&model, MINUTE);
    let last = model[n - 1].time;
    for _ in 0..2_000 {
        let time = rng.int(1_000_000 - 50 * MINUTE, last + 50 * MINUTE);
        let logical = series.first_logical_at_or_after(time).unwrap();
        assert!(series.time_at(logical).unwrap() >= time);
        assert!(series.time_at(logical - 1).unwrap() < time);
    }
    for (i, bar) in model.iter().enumerate().step_by(13) {
        assert_eq!(series.first_logical_at_or_after(bar.time), Some(i as i64));
    }
}

#[test]
fn extreme_times_and_intervals_do_not_overflow() {
    let bars = [
        flat_bar(i64::MIN, 1.0),
        flat_bar(-1, 2.0),
        flat_bar(i64::MAX, 3.0),
    ];
    let mut series = Series::new();
    series.set_bars(bars, i64::MAX, None).unwrap();
    for logical in [i64::MIN, -2, -1, 0, 1, 2, 3, 4, i64::MAX] {
        assert!(series.time_at(logical).is_some());
    }
    assert_eq!(series.time_at(3), Some(i64::MAX));
    assert_eq!(series.time_at(-1), Some(i64::MIN));
    for time in [i64::MIN, i64::MIN + 1, -2, -1, 0, i64::MAX - 1, i64::MAX] {
        assert_lookup_matches_model(&series, &bars, time);
        assert!(series.logical_index_at(time).unwrap().is_finite());
        assert!(series.first_logical_at_or_after(time).is_some());
    }
    assert_eq!(series.logical_index_at(i64::MAX), Some(2.0));
    assert_eq!(series.first_logical_at_or_after(i64::MAX), Some(2));

    series.set_interval_ms(1).unwrap();
    assert_eq!(series.time_at(i64::MAX), Some(i64::MAX));
    assert_eq!(series.time_at(i64::MIN), Some(i64::MIN));
    assert_eq!(series.first_logical_at_or_after(i64::MIN), Some(0));
}

#[test]
fn random_edit_sequences_match_the_model() {
    let mut rng = Rng::new(17);
    for round in 0..6 {
        let mut model: Vec<Bar> = Vec::new();
        let mut series = Series::new();
        let mut time = rng.int(-1_000_000, 1_000_000);
        let steps = if round == 0 { 3 * CHUNK_LEN } else { 700 };
        for _ in 0..steps {
            match rng.below(20) {
                0 if !model.is_empty() => {
                    let bar = common::bar_at(&mut rng, model[model.len() - 1].time, 500.0);
                    series.replace_last(bar).unwrap();
                    let last = model.len() - 1;
                    model[last] = bar;
                }
                1 => {
                    // A bad append changes nothing.
                    let bad = flat_bar(time - 1, f64::NAN);
                    assert!(series.append(bad).is_err());
                    if let Some(last) = model.last() {
                        assert!(series.append(flat_bar(last.time, 1.0)).is_err());
                    }
                }
                _ => {
                    time += rng.int(1, 3 * MINUTE);
                    let bar = common::bar_at(&mut rng, time, 500.0);
                    series.append(bar).unwrap();
                    model.push(bar);
                }
            }
            if rng.chance(0.02) {
                assert_matches_model(&series, &model);
            }
        }
        assert_matches_model(&series, &model);
        for _ in 0..200 {
            let probe = rng.int(time - 4 * steps as i64 * MINUTE, time + MINUTE);
            assert_lookup_matches_model(&series, &model, probe);
            let a = rng.below(model.len() as u64 + 1) as usize;
            let b = rng.below(model.len() as u64 + 1) as usize;
            let range = a.min(b)..a.max(b);
            assert_eq!(
                series.high_low(range.clone()),
                naive_low_high(&model[range.clone()])
            );
            assert_eq!(
                series.max_volume(range.clone()),
                naive_max_volume(&model[range])
            );
        }
    }
}

// --- display precision ---

/// A series of one-minute bars with these closes, each bar flat at its close.
fn closes(prices: &[f64], precision: Option<u8>) -> Series {
    let bars: Vec<Bar> = prices
        .iter()
        .enumerate()
        .map(|(i, &price)| flat_bar(i as i64 * MINUTE, price))
        .collect();
    let mut series = Series::new();
    series
        .set_bars(&bars, MINUTE, precision)
        .expect("the bars are valid");
    series
}

#[test]
fn the_display_precision_is_the_given_one_when_there_is_one() {
    for precision in [0, 2, 5, 12] {
        assert_eq!(
            closes(&[1.23456789], Some(precision)).display_precision(),
            precision
        );
        assert_eq!(closes(&[], Some(precision)).display_precision(), precision);
    }
}

#[test]
fn the_automatic_display_precision_is_the_fewest_decimals_that_show_every_price() {
    let cases: [(&[f64], u8); 12] = [
        (&[], DEFAULT_DISPLAY_PRECISION),
        (&[100.0, 102.0, 99.0], 0),
        (&[0.0, -5.0, 1e15], 0),
        (&[102.5, 101.0], 1),
        (&[0.1 + 0.2], 1),
        (&[46925.65, 46925.0], 2),
        (&[46925.65, 46925.651], 3),
        (&[1.0000001], 7),
        (&[1.5e-7, 2.25e-7], 8),
        (&[1.23e-7], 8),
        // More decimals than the largest automatic precision: the largest.
        (&[1.23456789012], MAX_AUTO_PRECISION),
        (&[1e-12], MAX_AUTO_PRECISION),
    ];
    for (prices, expected) in cases {
        assert_eq!(
            closes(prices, None).display_precision(),
            expected,
            "{prices:?}"
        );
    }
    assert_eq!(DEFAULT_DISPLAY_PRECISION, 2);
    assert_eq!(MAX_AUTO_PRECISION, 8);
}

#[test]
fn every_one_of_open_high_low_and_close_counts() {
    for field in 0..4 {
        let mut values = [10.0; 4];
        values[field] = 10.125;
        let bar = Bar {
            time: 0,
            open: values[0],
            high: values[1],
            low: values[2],
            close: values[3],
            volume: 1.5,
        };
        let mut series = Series::new();
        series.set_bars([bar], MINUTE, None).expect("valid");
        assert_eq!(series.display_precision(), 3, "field {field}");
    }
    // Volume does not.
    let bar = Bar {
        time: 0,
        open: 1.0,
        high: 1.0,
        low: 1.0,
        close: 1.0,
        volume: 0.123,
    };
    let mut series = Series::new();
    series.set_bars([bar], MINUTE, None).expect("valid");
    assert_eq!(series.display_precision(), 0);
}

#[test]
fn only_the_last_bars_decide_the_display_precision() {
    // An old bar with four decimals, then exactly the last DISPLAY_PRECISION_BARS with one.
    let mut prices = vec![1.2345];
    prices.extend((0..DISPLAY_PRECISION_BARS).map(|i| 100.5 + i as f64));
    assert_eq!(closes(&prices, None).display_precision(), 1);
    // One more old bar inside the window and it counts.
    prices.remove(1);
    assert_eq!(closes(&prices, None).display_precision(), 4);
}
