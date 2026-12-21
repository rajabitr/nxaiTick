//! The recordings of the BTCUSDT example page (`examples/btcusdt/data`): what the page asks
//! for, the last 400 bars at sensitivity 0.75, finds a channel and a trend line on 1h and
//! 15m, and every line it draws bounds price: no close far through it and no wick far past
//! it inside its span, measured against the bars' own typical range.

mod common;

use nxt_patterns::{detect, Bar, Candidate, Kind, Point, ALL, CHANNEL, COMPRESSION, TREND_LINE};

const WINDOW: usize = 400;
const SENSITIVITY: f64 = 0.75;

fn last(interval: &str) -> Vec<Bar> {
    let bars = common::load_recording(interval);
    bars[bars.len() - WINDOW..].to_vec()
}

fn true_range(bars: &[Bar], i: usize) -> f64 {
    let prev = if i > 0 {
        bars[i - 1].close
    } else {
        bars[i].open
    };
    bars[i].high.max(prev) - bars[i].low.min(prev)
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// The largest median true range over the recent windows the detector searches: the most
/// lenient unit any of its lines was measured with.
fn widest_unit(bars: &[Bar]) -> f64 {
    let n = bars.len();
    (1..=8)
        .map(|k| median((n - n * k / 8..n).map(|i| true_range(bars, i)).collect()))
        .fold(0.0, f64::max)
}

/// The line `[a, b]` at bar `i`, straight in log price when the candidate is.
fn line_at(bars: &[Bar], c: &Candidate, line: &[Point; 2], i: usize) -> f64 {
    let (xa, xb) = (
        common::index_of(bars, line[0].time) as f64,
        common::index_of(bars, line[1].time) as f64,
    );
    let t = (i as f64 - xa) / (xb - xa);
    if c.log_scale {
        libm::exp(
            libm::log(line[0].price) + t * (libm::log(line[1].price) - libm::log(line[0].price)),
        )
    } else {
        line[0].price + t * (line[1].price - line[0].price)
    }
}

/// Worst close and worst wick beyond the candidate's lines inside their span, in units.
fn worst(bars: &[Bar], c: &Candidate, unit: f64) -> (f64, f64) {
    let (mut close, mut wick) = (0.0f64, 0.0f64);
    for (k, line) in c.lines.iter().enumerate() {
        // A trend line's side comes from its label; a channel or compression lists the
        // upper edge first.
        let upper = match c.kind {
            Kind::TrendLine => c.label == "resistance",
            _ => k == 0,
        };
        let a = common::index_of(bars, line[0].time);
        let b = common::index_of(bars, line[1].time);
        for i in a..=b {
            let y = line_at(bars, c, line, i);
            let bar = bars[i];
            let (cl, wk) = if upper {
                (bar.close - y, bar.high - y)
            } else {
                (y - bar.close, y - bar.low)
            };
            close = close.max(cl / unit);
            wick = wick.max(wk / unit);
        }
    }
    (close, wick)
}

#[test]
fn one_hour_and_fifteen_minutes_have_a_channel_and_a_trend_line() {
    for interval in ["15m", "1h"] {
        let bars = last(interval);
        let found = detect(&bars, 0..bars.len(), ALL, SENSITIVITY);
        for kind in [Kind::Channel, Kind::TrendLine] {
            let c = found.iter().find(|c| c.kind == kind);
            assert!(c.is_some(), "{interval}: no {kind:?} in {found:#?}");
            let c = c.unwrap();
            println!("{interval} {} {:.3} {:?}", c.label, c.score, c.pivots);
            // At least two touches on each line of a channel, three on a trend line.
            assert!(c.pivots.len() >= if kind == Kind::Channel { 5 } else { 3 });
        }
    }
}

#[test]
fn lines_bound_price_on_every_recording() {
    for interval in ["15m", "1h", "4h", "1d"] {
        let bars = last(interval);
        let unit = widest_unit(&bars);
        for c in detect(
            &bars,
            0..bars.len(),
            TREND_LINE | CHANNEL | COMPRESSION,
            1.0,
        ) {
            let (close, wick) = worst(&bars, &c, unit);
            assert!(
                close <= 1.5 && wick <= 3.0,
                "{interval} {} {:.3} {:?}: close {close:.2}, wick {wick:.2} units beyond",
                c.label,
                c.score,
                c.pivots
            );
        }
    }
}

/// The problem that started this: on 1h a descending triangle's lower line ran 1,428 USD
/// above the 2026-12-05 crash low inside its span. Every compression and channel now either
/// starts after the crash or holds it.
#[test]
fn the_1h_crash_low_is_not_below_a_lower_line() {
    let bars = last("1h");
    let crash = (0..bars.len())
        .min_by(|&a, &b| bars[a].low.total_cmp(&bars[b].low))
        .unwrap();
    assert!((bars[crash].low - 40_832.87).abs() < 0.01);
    let unit = widest_unit(&bars);
    for c in detect(&bars, 0..bars.len(), CHANNEL | COMPRESSION, 1.0) {
        let lower = &c.lines[1];
        let (a, b) = (
            common::index_of(&bars, lower[0].time),
            common::index_of(&bars, lower[1].time),
        );
        if (a..=b).contains(&crash) {
            let y = line_at(&bars, &c, lower, crash);
            assert!(
                y - bars[crash].low <= 3.0 * unit,
                "{} {:?}: lower line {y:.0} over the crash low",
                c.label,
                c.pivots
            );
        }
    }
}

/// A crash inside an orderly series: a line under the lows before it does not count the
/// crash bar as a touch, nor survive the closes below it.
#[test]
fn a_crash_does_not_widen_the_tolerance() {
    let mut bars = common::random_walk(600, 7);
    let at = 450;
    let drop = 40.0 * median((0..600).map(|i| true_range(&bars, i)).collect());
    for (i, bar) in bars.iter_mut().enumerate().skip(at) {
        let d = if i == at { drop * 0.6 } else { drop };
        bar.open -= d;
        bar.close -= d;
        bar.high -= d;
        bar.low -= d;
    }
    bars[at].low -= 0.4 * drop;
    let unit = widest_unit(&bars);
    for c in detect(
        &bars,
        0..bars.len(),
        TREND_LINE | CHANNEL | COMPRESSION,
        1.0,
    ) {
        let (close, wick) = worst(&bars, &c, unit);
        assert!(
            close <= 1.5 && wick <= 3.0,
            "{} {:?}: close {close:.2}, wick {wick:.2} units beyond",
            c.label,
            c.pivots
        );
    }
}

/// One bar that closes far through a clean pattern's line (6 typical ranges, then back):
/// no line is drawn across it, though one break of small size is allowed.
#[test]
fn one_decisive_close_breaks_a_line() {
    for seed in 1..=4 {
        for case in common::cases(seed) {
            if !matches!(
                case.kind,
                Kind::TrendLine | Kind::Channel | Kind::Compression
            ) {
                continue;
            }
            let mut bars = case.bars.clone();
            let unit = median((0..bars.len()).map(|i| true_range(&bars, i)).collect());
            let mid = (case.start + case.end) / 2;
            for k in [mid, mid + 1] {
                bars[k].low -= 6.0 * unit;
                bars[k].close = bars[k].low;
            }
            for c in detect(
                &bars,
                0..bars.len(),
                TREND_LINE | CHANNEL | COMPRESSION,
                1.0,
            ) {
                let (close, _) = worst(&bars, &c, unit);
                assert!(
                    close <= 1.5,
                    "seed {seed} {}: {} {:?} closes {close:.2} units through",
                    case.name,
                    c.label,
                    c.pivots
                );
            }
        }
    }
}
