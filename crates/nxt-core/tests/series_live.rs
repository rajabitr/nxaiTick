//! A series that grows at both ends: prepend, update, removal at either end, against a plain
//! `Vec<Bar>` model after every step.

mod common;

use common::{bar_at, flat_bar, Rng};
use nxt_core::{Bar, Series, SeriesError, Update, CHUNK_LEN};

const MINUTE: i64 = 60_000;

/// Every read the engine uses, compared with the model, including range queries over
/// random ranges and lookups by time.
fn check(series: &Series, model: &[Bar], rng: &mut Rng) {
    let n = model.len();
    assert_eq!(series.len(), n);
    assert_eq!(series.first(), model.first().copied());
    assert_eq!(series.last(), model.last().copied());
    let all: Vec<Bar> = series.bars(0..n).collect();
    assert_eq!(all, model);
    // Runs cover the range in order, with slices of equal length.
    let mut next = 0;
    for run in series.runs(0..n) {
        assert_eq!(run.start, next);
        assert!(!run.is_empty() && run.len() <= CHUNK_LEN);
        assert_eq!(run.time.len(), run.volume.len());
        next += run.len();
    }
    assert_eq!(next, n);
    for _ in 0..6 {
        let a = rng.below(n as u64 + 2) as usize;
        let b = rng.below(n as u64 + 2) as usize;
        let range = a.min(b)..a.max(b);
        let clamped = range.start.min(n)..range.end.min(n);
        let part = &model[clamped.clone()];
        let low_high = (!part.is_empty()).then(|| {
            (
                part.iter().map(|b| b.low).fold(f64::INFINITY, f64::min),
                part.iter()
                    .map(|b| b.high)
                    .fold(f64::NEG_INFINITY, f64::max),
            )
        });
        assert_eq!(series.high_low(range.clone()), low_high, "{range:?}");
        let volume = part.iter().map(|b| b.volume).reduce(f64::max);
        assert_eq!(series.max_volume(range.clone()), volume, "{range:?}");
        let collected: Vec<Bar> = series.bars(range.clone()).collect();
        assert_eq!(collected, part);
        if let Some(bar) = model.get(a) {
            for time in [bar.time - 1, bar.time, bar.time + 1] {
                let lower = model.iter().filter(|b| b.time < time).count();
                assert_eq!(series.lower_bound(time), lower, "lower_bound({time})");
                assert_eq!(
                    series.index_of(time),
                    model.iter().position(|b| b.time == time)
                );
            }
        }
    }
}

#[test]
fn prepending_puts_older_bars_in_front() {
    let mut rng = Rng::new(7);
    let mut series = Series::new();
    let mut model: Vec<Bar> = (0..10).map(|i| flat_bar(1_000 + i, i as f64)).collect();
    series.set_bars(&model, 1, Some(2)).expect("valid");
    let older: Vec<Bar> = (0..5).map(|i| flat_bar(990 + i, 50.0 + i as f64)).collect();
    series.prepend(&older).expect("older bars");
    model.splice(0..0, older.iter().copied());
    check(&series, &model, &mut rng);
    assert_eq!(series.interval_ms(), 1);
    assert_eq!(series.price_precision(), Some(2));
}

#[test]
fn a_prepend_that_is_not_older_changes_nothing() {
    let mut rng = Rng::new(8);
    let mut series = Series::new();
    let model: Vec<Bar> = (0..3).map(|i| flat_bar(100 + i, 1.0)).collect();
    series.set_bars(&model, 1, None).expect("valid");
    // The newest prepended bar has the first bar's time.
    assert_eq!(
        series.prepend([flat_bar(90, 1.0), flat_bar(100, 1.0)]),
        Err(SeriesError::TooNew)
    );
    // Out of order inside: refused after some were written, and they are taken out again.
    assert_eq!(
        series.prepend([flat_bar(95, 1.0), flat_bar(94, 1.0), flat_bar(96, 1.0)]),
        Err(SeriesError::TimeNotIncreasing { index: 1 })
    );
    let mut nan = flat_bar(50, 1.0);
    nan.volume = f64::NAN;
    assert!(matches!(
        series.prepend([nan, flat_bar(60, 1.0)]),
        Err(SeriesError::NotFinite { index: 0, .. })
    ));
    check(&series, &model, &mut rng);
    // Prepending nothing is fine, also to an empty series.
    series.prepend(&[] as &[Bar]).expect("nothing");
    check(&series, &model, &mut rng);
    let mut empty = Series::new();
    empty.prepend(&model).expect("into an empty series");
    check(&empty, &model, &mut rng);
}

#[test]
fn update_replaces_the_last_bar_appends_a_newer_one_and_counts_an_older_one() {
    let mut series = Series::new();
    assert_eq!(series.update(flat_bar(10, 1.0)), Ok(Update::Appended));
    assert_eq!(series.update(flat_bar(10, 2.0)), Ok(Update::Replaced));
    assert_eq!(series.update(flat_bar(11, 3.0)), Ok(Update::Appended));
    assert_eq!(series.rejected_updates(), 0);
    assert_eq!(series.update(flat_bar(10, 9.0)), Err(SeriesError::TooOld));
    assert_eq!(series.update(flat_bar(-5, 9.0)), Err(SeriesError::TooOld));
    assert_eq!(series.rejected_updates(), 2);
    series.count_rejected();
    assert_eq!(series.rejected_updates(), 3);
    let mut nan = flat_bar(11, 1.0);
    nan.close = f64::INFINITY;
    assert!(series.update(nan).is_err());
    assert_eq!(
        series.bars(0..9).collect::<Vec<_>>(),
        [flat_bar(10, 2.0), flat_bar(11, 3.0)]
    );
    // The count survives a reload.
    series.set_bars([flat_bar(1, 1.0)], 1, None).expect("valid");
    assert_eq!(series.rejected_updates(), 3);
}

#[test]
fn replacing_the_last_bar_keeps_the_summaries_right() {
    let mut series = Series::new();
    let mut model: Vec<Bar> = (0..5)
        .map(|i| Bar {
            time: i,
            open: 10.0,
            high: 20.0 + i as f64,
            low: 5.0 - i as f64,
            close: 10.0,
            volume: 100.0 + i as f64,
        })
        .collect();
    series.set_bars(&model, 1, None).expect("valid");
    // The last bar held every extreme; a calmer bar takes its place.
    let calm = Bar {
        time: 4,
        open: 10.0,
        high: 11.0,
        low: 9.0,
        close: 10.0,
        volume: 1.0,
    };
    series.replace_last(calm).expect("same time");
    model[4] = calm;
    let mut rng = Rng::new(3);
    check(&series, &model, &mut rng);
    assert_eq!(series.high_low(0..5), Some((2.0, 23.0)));
    assert_eq!(series.max_volume(0..5), Some(103.0));
}

#[test]
fn removing_at_either_end_matches_the_model() {
    let mut rng = Rng::new(4);
    let mut series = Series::new();
    let mut model: Vec<Bar> = (0..(2 * CHUNK_LEN as i64 + 5))
        .map(|i| flat_bar(i * 10, i as f64))
        .collect();
    series.set_bars(&model, 10, None).expect("valid");
    for step in 0..CHUNK_LEN + 20 {
        if step % 3 == 0 {
            assert_eq!(series.remove_last(), model.pop());
        } else {
            assert_eq!(series.remove_first(), Some(model.remove(0)));
        }
    }
    check(&series, &model, &mut rng);
    while series.remove_first().is_some() {}
    assert!(series.is_empty());
    assert_eq!(series.remove_last(), None);
    check(&series, &[], &mut rng);
}

/// Random sequences of every change, checked against the model after each step. Lengths
/// pass several chunk boundaries in both directions.
#[test]
fn any_sequence_of_changes_matches_the_model() {
    for seed in 0..6 {
        let mut rng = Rng::new(100 + seed);
        let mut series = Series::new();
        let mut model: Vec<Bar> = Vec::new();
        let mut base = 1_000.0;
        for _ in 0..60 {
            let choice = rng.below(10);
            if choice < 3 {
                // Prepend up to two chunks' worth.
                let count = rng.below(2 * CHUNK_LEN as u64 + 3) as i64;
                let first = model.first().map_or(1_000_000 * MINUTE, |b| b.time);
                let older: Vec<Bar> = (0..count)
                    .map(|i| bar_at(&mut rng, first - (count - i) * MINUTE, base))
                    .collect();
                series.prepend(&older).expect("older bars");
                model.splice(0..0, older);
            } else if choice < 7 {
                // Updates: replace, append, or refuse.
                for _ in 0..rng.below(300) {
                    let last = model.last().map_or(1_000_000 * MINUTE, |b| b.time);
                    base += rng.float(-2.0, 2.0);
                    let time = match rng.below(5) {
                        0 => last,
                        1 if !model.is_empty() => last - 1 - rng.int(0, 5) * MINUTE,
                        _ => last + MINUTE * rng.int(1, 3),
                    };
                    let bar = bar_at(&mut rng, time, base);
                    let expected = match model.last() {
                        Some(previous) if time == previous.time => {
                            *model.last_mut().unwrap() = bar;
                            Ok(Update::Replaced)
                        }
                        Some(previous) if time < previous.time => Err(SeriesError::TooOld),
                        _ => {
                            model.push(bar);
                            Ok(Update::Appended)
                        }
                    };
                    assert_eq!(series.update(bar), expected);
                }
            } else if choice < 8 {
                for _ in 0..rng.below(CHUNK_LEN as u64) {
                    assert_eq!(
                        series.remove_first(),
                        (!model.is_empty()).then(|| model.remove(0))
                    );
                }
            } else if choice < 9 {
                for _ in 0..rng.below(CHUNK_LEN as u64) {
                    assert_eq!(series.remove_last(), model.pop());
                }
            } else {
                let mut clone = series.clone();
                check(&clone, &model, &mut rng);
                clone.clear();
                assert!(clone.is_empty());
            }
            check(&series, &model, &mut rng);
        }
    }
}

/// A prepend does not move a bar already stored: the slices of a run read before it hold
/// the same addresses after it.
#[test]
fn a_prepend_moves_no_stored_bar() {
    let mut series = Series::new();
    let bars: Vec<Bar> = (0..3000).map(|i| flat_bar(100_000 + i, 1.0)).collect();
    series.set_bars(&bars, 1, None).expect("valid");
    let before: Vec<usize> = series
        .runs(0..3000)
        .map(|run| run.time.as_ptr() as usize)
        .collect();
    let older: Vec<Bar> = (0..5000).map(|i| flat_bar(i, 1.0)).collect();
    series.prepend(&older).expect("older");
    let after: Vec<usize> = series
        .runs(5000..8000)
        .map(|run| run.time.as_ptr() as usize)
        .collect();
    assert_eq!(before, after);
}

#[test]
fn truncate_keeps_the_oldest_bars_and_reuses_the_emptied_chunk() {
    let mut rng = Rng::new(11);
    let mut series = Series::new();
    let mut model: Vec<Bar> = (0..3_000)
        .map(|i| bar_at(&mut rng, 1_000 + i * MINUTE, 100.0))
        .collect();
    series.set_bars(&model, MINUTE, None).expect("valid");
    // Older bars in a chunk filled downwards, so the first chunk does not start at slot 0.
    let older: Vec<Bar> = (1..=50)
        .rev()
        .map(|i| bar_at(&mut rng, 1_000 - i * MINUTE, 90.0))
        .collect();
    series.prepend(&older).expect("older");
    model.splice(0..0, older);
    for keep in [3_040, 3_050, 2_048, 1_100, 1_024, 1_023, 40, 1, 0] {
        series.truncate(keep);
        model.truncate(keep);
        check(&series, &model, &mut rng);
        // Growing again from there gives the same series as never having shrunk.
        let again: Vec<Bar> = (0..30)
            .map(|k| {
                bar_at(
                    &mut rng,
                    1_000 + (4_000 + keep as i64 * 2 + k) * MINUTE,
                    80.0,
                )
            })
            .collect();
        for bar in &again {
            series.append(*bar).expect("newer");
        }
        model.extend(again);
        check(&series, &model, &mut rng);
    }
}
