//! Renko, Kagi, Line Break and Point & Figure: small cases worked out by hand, the rules
//! each construction keeps on random data, and live updates that end where a rebuild
//! does.

mod common;

use common::Rng;
use nxt_core::{Bar, BoxSize, Derived, KagiPiece, Reversal, Series, Transform, MAX_DERIVED};

const MINUTE: i64 = 60_000;

/// One bar a minute from `closes`, each with a high one above and a low one below its
/// close and a volume of 1.
fn bars_of(closes: &[f64]) -> Vec<Bar> {
    closes
        .iter()
        .enumerate()
        .map(|(i, &close)| Bar {
            time: i as i64 * MINUTE,
            open: close,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume: 1.0,
        })
        .collect()
}

fn series(bars: &[Bar]) -> Series {
    let mut series = Series::new();
    series.set_bars(bars, MINUTE, None).expect("valid bars");
    series
}

fn derive(transform: Transform, bars: &[Bar]) -> Derived {
    let mut derived = Derived::new(transform);
    derived.rebuild(&series(bars));
    derived
}

fn all(series: &Series) -> Vec<Bar> {
    series.bars(0..series.len()).collect()
}

/// `(time, open, high, low, close, volume)` of every element.
fn rows(derived: &Derived) -> Vec<(i64, f64, f64, f64, f64, f64)> {
    all(derived.series())
        .into_iter()
        .map(|b| (b.time, b.open, b.high, b.low, b.close, b.volume))
        .collect()
}

/// A random walk of `n` bars around 100, one a minute.
fn walk(rng: &mut Rng, n: usize) -> Vec<Bar> {
    let mut close = 100.0;
    (0..n)
        .map(|i| {
            let open = close;
            close = (close + rng.float(-3.0, 3.0)).max(1.0);
            Bar {
                time: i as i64 * MINUTE,
                open,
                high: open.max(close) + rng.float(0.0, 2.0),
                low: (open.min(close) - rng.float(0.0, 2.0)).max(0.5),
                close,
                volume: rng.float(1.0, 100.0),
            }
        })
        .collect()
}

fn transforms() -> Vec<Transform> {
    vec![
        Transform::Renko {
            size: BoxSize::Fixed(2.0),
            wicks: false,
        },
        Transform::Renko {
            size: BoxSize::Fixed(0.5),
            wicks: true,
        },
        Transform::Renko {
            size: BoxSize::Atr(14),
            wicks: true,
        },
        Transform::Kagi {
            reversal: Reversal::Fixed(2.0),
        },
        Transform::Kagi {
            reversal: Reversal::Percent(3.0),
        },
        Transform::Kagi {
            reversal: Reversal::Atr(5),
        },
        Transform::LineBreak { lines: 3 },
        Transform::LineBreak { lines: 1 },
        Transform::PointFigure {
            size: 1.0,
            reversal: 3,
        },
        Transform::PointFigure {
            size: 0.25,
            reversal: 1,
        },
    ]
}

// --- small cases worked out by hand ---

#[test]
fn renko_bricks_by_hand() {
    let closes = [100.0, 105.0, 112.0, 125.0, 118.0, 104.0, 99.0, 131.0];
    let plain = derive(
        Transform::Renko {
            size: BoxSize::Fixed(10.0),
            wicks: false,
        },
        &bars_of(&closes),
    );
    let t = |i: i64| i * MINUTE;
    assert_eq!(
        rows(&plain),
        vec![
            (t(2), 100.0, 110.0, 100.0, 110.0, 3.0),
            (t(3), 110.0, 120.0, 110.0, 120.0, 1.0),
            (t(6), 110.0, 110.0, 100.0, 100.0, 3.0),
            (t(7), 110.0, 120.0, 110.0, 120.0, 1.0),
            // A second brick from the same bar: one millisecond later, no volume.
            (t(7) + 1, 120.0, 130.0, 120.0, 130.0, 0.0),
        ]
    );
    let wicked = derive(
        Transform::Renko {
            size: BoxSize::Fixed(10.0),
            wicks: true,
        },
        &bars_of(&closes),
    );
    let lows: Vec<f64> = all(wicked.series()).iter().map(|b| b.low).collect();
    let highs: Vec<f64> = all(wicked.series()).iter().map(|b| b.high).collect();
    // The first up brick shows the low of 99 reached before it; the down brick the high
    // of 119 reached after the brick before it.
    assert_eq!(lows, [99.0, 110.0, 100.0, 110.0, 120.0]);
    assert_eq!(highs, [110.0, 120.0, 119.0, 120.0, 130.0]);
}

#[test]
fn a_close_exactly_one_box_away_makes_a_brick() {
    // 110 is exactly one box above 100; 90 exactly two below 110, the turn.
    let closes = [100.0, 110.0, 90.0];
    let bricks = derive(
        Transform::Renko {
            size: BoxSize::Fixed(10.0),
            wicks: false,
        },
        &bars_of(&closes),
    );
    let t = |i: i64| i * MINUTE;
    assert_eq!(
        rows(&bricks),
        vec![
            (t(1), 100.0, 110.0, 100.0, 110.0, 2.0),
            (t(2), 100.0, 100.0, 90.0, 90.0, 1.0),
        ]
    );
}

#[test]
fn line_break_by_hand() {
    let closes = [100.0, 105.0, 103.0, 108.0, 110.0, 104.0, 101.0, 99.0, 112.0];
    let t = |i: i64| i * MINUTE;
    let three = derive(Transform::LineBreak { lines: 3 }, &bars_of(&closes));
    assert_eq!(
        rows(&three),
        vec![
            (t(1), 100.0, 105.0, 100.0, 105.0, 2.0),
            (t(3), 105.0, 108.0, 105.0, 108.0, 2.0),
            (t(4), 108.0, 110.0, 108.0, 110.0, 1.0),
            // 104 and 101 stay above the lowest of the last three lines, 100; 99 breaks it.
            (t(7), 108.0, 108.0, 99.0, 99.0, 3.0),
            // 112 is above the highest of the last three lines, 110.
            (t(8), 108.0, 112.0, 108.0, 112.0, 1.0),
        ]
    );
    // With one line, 104 already breaks the low of the last line.
    let one = derive(Transform::LineBreak { lines: 1 }, &bars_of(&closes));
    let closes_of: Vec<f64> = all(one.series()).iter().map(|b| b.close).collect();
    assert_eq!(closes_of, [105.0, 108.0, 110.0, 104.0, 101.0, 99.0, 112.0]);
}

#[test]
fn kagi_by_hand() {
    let closes = [
        100.0, 103.0, 106.0, 104.0, 101.0, 99.0, 103.0, 108.0, 102.0, 97.0,
    ];
    let kagi = derive(
        Transform::Kagi {
            reversal: Reversal::Fixed(5.0),
        },
        &bars_of(&closes),
    );
    let t = |i: i64| i * MINUTE;
    assert_eq!(
        rows(&kagi),
        vec![
            // Every bar's volume goes to the line it belongs to.
            (t(2), 100.0, 106.0, 100.0, 106.0, 4.0),
            (t(4), 106.0, 106.0, 99.0, 99.0, 3.0),
            (t(7), 99.0, 108.0, 99.0, 108.0, 1.0),
            (t(8), 108.0, 108.0, 97.0, 97.0, 2.0),
        ]
    );
    let pieces: Vec<KagiPiece> = (0..4).filter_map(|i| kagi.kagi(i)).collect();
    let thick = |p: &KagiPiece| (p.start_yang, p.end_yang);
    assert_eq!(
        pieces.iter().map(thick).collect::<Vec<_>>(),
        [(true, true), (true, false), (false, true), (true, false)]
    );
    // Yang turns to yin below the waist before it, yin to yang above the shoulder.
    assert!(pieces[0].switch.is_nan());
    assert_eq!(pieces[1].switch, 100.0);
    assert_eq!(pieces[2].switch, 106.0);
    assert_eq!(pieces[3].switch, 99.0);
}

#[test]
fn point_and_figure_by_hand() {
    let closes = [
        10.5, 11.2, 12.7, 13.1, 11.9, 10.4, 8.7, 7.6, 10.9, 12.3, 13.4,
    ];
    let pf = derive(
        Transform::PointFigure {
            size: 1.0,
            reversal: 3,
        },
        &bars_of(&closes),
    );
    let t = |i: i64| i * MINUTE;
    assert_eq!(
        rows(&pf),
        vec![
            // X in boxes 11 and 12: from 11 to 13.
            (t(2), 11.0, 13.0, 11.0, 13.0, 3.0 + 1.0 + 1.0 + 1.0),
            // O in boxes 11 down to 8.
            (t(6), 12.0, 12.0, 8.0, 8.0, 3.0),
            // X in boxes 9 to 12.
            (t(9), 9.0, 13.0, 9.0, 13.0, 2.0),
        ]
    );
}

#[test]
fn nothing_comes_of_a_series_that_does_not_move_enough() {
    let flat = bars_of(&[100.0; 50]);
    for transform in transforms() {
        let derived = derive(transform, &flat);
        assert!(derived.series().is_empty(), "{transform:?}");
    }
    let empty = derive(Transform::LineBreak { lines: 3 }, &[]);
    assert!(empty.series().is_empty());
}

#[test]
fn a_box_that_cannot_be_used_makes_nothing_and_never_hangs() {
    let bars = bars_of(&[100.0, 300.0, 50.0, 1e300, -1e300]);
    for size in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let renko = derive(
            Transform::Renko {
                size: BoxSize::Fixed(size),
                wicks: true,
            },
            &bars,
        );
        assert!(renko.series().is_empty(), "renko {size}");
        let pf = derive(Transform::PointFigure { size, reversal: 3 }, &bars);
        assert!(pf.series().is_empty(), "p&f {size}");
        let kagi = derive(
            Transform::Kagi {
                reversal: Reversal::Fixed(size),
            },
            &bars,
        );
        assert!(kagi.series().is_empty(), "kagi {size}");
    }
}

#[test]
fn a_tiny_box_stops_at_the_limit() {
    let bars = bars_of(&[100.0, 1100.0]);
    let renko = derive(
        Transform::Renko {
            size: BoxSize::Fixed(1e-4),
            wicks: false,
        },
        &bars,
    );
    assert_eq!(renko.series().len(), MAX_DERIVED);
    // Point & Figure keeps one element per column, however many boxes it holds.
    let pf = derive(
        Transform::PointFigure {
            size: 1e-9,
            reversal: 3,
        },
        &bars,
    );
    assert_eq!(pf.series().len(), 1);
}

// --- rules on random data ---

#[test]
fn a_renko_brick_is_never_smaller_than_the_box_and_bricks_touch() {
    let mut rng = Rng::new(41);
    for size in [0.5, 2.0, 4.0] {
        for wicks in [false, true] {
            let bars = walk(&mut rng, 2_000);
            let renko = derive(
                Transform::Renko {
                    size: BoxSize::Fixed(size),
                    wicks,
                },
                &bars,
            );
            let bricks = all(renko.series());
            assert!(bricks.len() > 30, "{size}: {}", bricks.len());
            for (k, brick) in bricks.iter().enumerate() {
                let body = (brick.close - brick.open).abs();
                assert!(
                    (body - size).abs() <= 1e-9 * size.max(1.0),
                    "{k}: {brick:?}"
                );
                assert!(brick.high - brick.low >= body, "{k}: {brick:?}");
                if k > 0 {
                    let before = bricks[k - 1];
                    // A brick starts at the top or the bottom of the one before it.
                    let start = brick.open;
                    let top = before.open.max(before.close);
                    let bottom = before.open.min(before.close);
                    assert!(start == top || start == bottom, "{k}: {before:?} {brick:?}");
                    // A turn starts from the far side: it takes two boxes.
                    let up = brick.close > brick.open;
                    let was_up = before.close > before.open;
                    if up != was_up {
                        assert_eq!(start, if up { top } else { bottom }, "{k}");
                    }
                }
            }
        }
    }
}

#[test]
fn atr_renko_bricks_are_the_atr_of_their_bar() {
    let mut rng = Rng::new(5);
    let bars = walk(&mut rng, 1_000);
    let renko = derive(
        Transform::Renko {
            size: BoxSize::Atr(14),
            wicks: false,
        },
        &bars,
    );
    // The model: Wilder's average true range.
    let mut atr = Vec::new();
    let mut value = f64::NAN;
    let mut sum = 0.0;
    for (i, bar) in bars.iter().enumerate() {
        let range = match i {
            0 => bar.high - bar.low,
            _ => {
                let previous = bars[i - 1].close;
                (bar.high - bar.low)
                    .max((bar.high - previous).abs())
                    .max((bar.low - previous).abs())
            }
        };
        if i < 14 {
            sum += range;
            if i == 13 {
                value = sum / 14.0;
            }
        } else {
            value = (value * 13.0 + range) / 14.0;
        }
        atr.push(value);
    }
    let bricks = all(renko.series());
    assert!(bricks.len() > 20);
    for brick in bricks {
        let bar = (brick.time / MINUTE) as usize;
        let size = atr[bar];
        let body = (brick.close - brick.open).abs();
        assert!((body - size).abs() <= 1e-9 * size, "{brick:?} {size}");
    }
}

#[test]
fn point_and_figure_columns_alternate() {
    let mut rng = Rng::new(17);
    for (size, reversal) in [(1.0, 3), (0.5, 1), (2.0, 2)] {
        let bars = walk(&mut rng, 3_000);
        let pf = derive(Transform::PointFigure { size, reversal }, &bars);
        let columns = all(pf.series());
        assert!(columns.len() > 20, "{size} {reversal}");
        for (k, column) in columns.iter().enumerate() {
            let boxes = ((column.high - column.low) / size).round();
            assert_eq!(boxes * size, column.high - column.low, "{column:?}");
            // On the grid of the box size.
            assert_eq!((column.low / size).round() * size, column.low);
            if k > 0 {
                let before = columns[k - 1];
                let up = column.close > column.open;
                assert_ne!(up, before.close > before.open, "{k}: columns alternate");
                assert!(
                    boxes >= f64::from(reversal),
                    "{k}: a reversal of {boxes} boxes"
                );
                // A new column starts one box beyond the end of the one before it.
                if up {
                    assert_eq!(column.low, before.low + size, "{k}");
                } else {
                    assert_eq!(column.high, before.high - size, "{k}");
                }
            }
        }
    }
}

#[test]
fn line_break_reverses_only_beyond_n_lines() {
    let mut rng = Rng::new(23);
    for lines in [1_usize, 2, 3, 5] {
        let bars = walk(&mut rng, 2_000);
        let lb = derive(
            Transform::LineBreak {
                lines: lines as u32,
            },
            &bars,
        );
        let all = all(lb.series());
        assert!(all.len() > 50);
        for k in 1..all.len() {
            let line = all[k];
            let before = all[k - 1];
            let up = line.close > line.open;
            if up == (before.close > before.open) {
                // The same way: beyond the close of the line before.
                assert!(if up {
                    line.close > before.close
                } else {
                    line.close < before.close
                });
                assert_eq!(line.open, before.close, "{k}");
            } else {
                let window = &all[k.saturating_sub(lines)..k];
                if up {
                    let high = window.iter().map(|l| l.high).fold(f64::MIN, f64::max);
                    assert!(line.close > high, "{k}: {line:?} not above {high}");
                } else {
                    let low = window.iter().map(|l| l.low).fold(f64::MAX, f64::min);
                    assert!(line.close < low, "{k}: {line:?} not below {low}");
                }
                assert_eq!(line.open, before.open, "{k}: a turn starts at the far end");
            }
        }
    }
}

#[test]
fn kagi_lines_alternate_and_join() {
    let mut rng = Rng::new(29);
    for reversal in [
        Reversal::Fixed(2.0),
        Reversal::Percent(2.0),
        Reversal::Atr(14),
    ] {
        let bars = walk(&mut rng, 2_000);
        let kagi = derive(Transform::Kagi { reversal }, &bars);
        let lines = all(kagi.series());
        assert!(lines.len() > 20, "{reversal:?}");
        for k in 1..lines.len() {
            let (line, before) = (lines[k], lines[k - 1]);
            assert_eq!(line.open, before.close, "{k}");
            assert_ne!(line.close > line.open, before.close > before.open, "{k}");
            let piece = kagi.kagi(k).expect("a piece per line");
            let previous = kagi.kagi(k - 1).expect("a piece per line");
            assert_eq!(piece.start_yang, previous.end_yang, "{k}");
            if piece.start_yang != piece.end_yang {
                // The thickness changes where the line passes the start of the line
                // before it.
                assert_eq!(piece.switch, before.open, "{k}");
                assert_eq!(piece.end_yang, line.close > line.open, "{k}");
            }
        }
    }
}

#[test]
fn elements_carry_the_time_of_the_bar_that_made_them() {
    let mut rng = Rng::new(31);
    let bars = walk(&mut rng, 1_000);
    for transform in transforms() {
        let derived = derive(transform, &bars);
        let mut previous = i64::MIN;
        for element in all(derived.series()) {
            assert!(element.time > previous);
            // Within the minute of a source bar.
            let bar = (element.time / MINUTE) as usize;
            assert!(bar < bars.len(), "{transform:?}");
            previous = element.time;
        }
        // Volume is neither lost nor made: every bar's volume is in some element, except
        // what came after the last element of Renko and Line Break.
        let total: f64 = bars.iter().map(|b| b.volume).sum();
        let kept: f64 = all(derived.series()).iter().map(|b| b.volume).sum();
        assert!(kept <= total * (1.0 + 1e-12), "{transform:?}");
    }
}

// --- live data ---

/// Feeds `bars` after the first `start` as a live feed would: each bar arrives as a few
/// versions of itself, then the next bar starts. Checks after each step that the result
/// is what a rebuild gives and that nothing before the index `follow_end` returned changed.
fn follow_live(transform: Transform, bars: &[Bar], start: usize) {
    let mut source = series(&bars[..start]);
    let mut derived = Derived::new(transform);
    derived.rebuild(&source);
    for (step, bar) in bars[start..].iter().enumerate() {
        let mut live = Bar {
            high: bar.open,
            low: bar.open,
            close: bar.open,
            volume: 0.0,
            ..*bar
        };
        let before = all(derived.series());
        source.append(live).expect("append");
        let from = derived.follow_end(&source, source.len() - 1);
        assert_eq!(
            all(derived.series())[..from],
            before[..from.min(before.len())]
        );
        for k in 1..=4 {
            let f = f64::from(k) / 4.0;
            live.close = bar.open + (bar.close - bar.open) * f;
            live.high = live
                .high
                .max(live.close)
                .max(if k == 2 { bar.high } else { live.close });
            live.low = live
                .low
                .min(live.close)
                .min(if k == 3 { bar.low } else { live.close });
            live.volume = bar.volume * f;
            let before = all(derived.series());
            source.replace_last(live).expect("replace");
            let from = derived.follow_end(&source, source.len() - 1);
            let now = all(derived.series());
            let same = from.min(before.len()).min(now.len());
            assert_eq!(now[..same], before[..same], "{transform:?} step {step}");
            assert!(from <= now.len());
        }
        if step % 97 == 0 {
            let rebuilt = derive(transform, &all(&source));
            assert_eq!(
                all(derived.series()),
                all(rebuilt.series()),
                "{transform:?} {step}"
            );
        }
    }
    let rebuilt = derive(transform, &all(&source));
    assert_eq!(
        all(derived.series()),
        all(rebuilt.series()),
        "{transform:?}"
    );
    for k in 0..derived.series().len() {
        assert_eq!(
            derived.kagi(k).map(|p| (p.start_yang, p.end_yang)),
            rebuilt.kagi(k).map(|p| (p.start_yang, p.end_yang))
        );
    }
}

#[test]
fn live_updates_end_where_a_rebuild_does() {
    let mut rng = Rng::new(3);
    for transform in transforms() {
        let bars = walk(&mut rng, 700);
        follow_live(transform, &bars, 100);
        follow_live(transform, &bars[..60], 0);
    }
}

#[test]
fn a_shorter_source_and_a_change_further_back_are_followed() {
    let mut rng = Rng::new(13);
    for transform in transforms() {
        let bars = walk(&mut rng, 400);
        let mut derived = derive(transform, &bars);
        // The source lost its last bar.
        let shorter = series(&bars[..399]);
        derived.follow_end(&shorter, 399);
        assert_eq!(
            all(derived.series()),
            all(derive(transform, &bars[..399]).series())
        );
        // Lost many, then a change in the middle.
        let shorter = series(&bars[..250]);
        assert_eq!(derived.follow_end(&shorter, 250), 0);
        assert_eq!(
            all(derived.series()),
            all(derive(transform, &bars[..250]).series())
        );
        let mut changed = bars.clone();
        changed[120].close += 30.0;
        changed[120].high += 30.0;
        let changed_series = series(&changed);
        derived.follow_end(&changed_series, 120);
        assert_eq!(
            all(derived.series()),
            all(derive(transform, &changed).series())
        );
    }
}
