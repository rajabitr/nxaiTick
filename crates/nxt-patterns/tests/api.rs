//! The public contract: masks, ranges, ordering, limits, determinism and bad input.

mod common;

use nxt_patterns::{
    detect, detect_with, find_pivots, Bar, Kind, Params, Scale, ALL, CHANNEL, COMPRESSION, LEVEL,
    SWING, TREND_LINE,
};

fn sample() -> Vec<Bar> {
    common::load_csv("btcusdt_1h.csv")
}

#[test]
fn same_input_same_output() {
    let bars = sample();
    let a = detect(&bars, 0..bars.len(), ALL, 0.7);
    let b = detect(&bars.clone(), 0..bars.len(), ALL, 0.7);
    assert_eq!(a, b);
    assert!(!a.is_empty());
}

#[test]
fn kinds_mask_is_respected() {
    let bars = sample();
    let params = Params {
        min_score: 0.0,
        ..Params::default()
    };
    for kind in Kind::ALL {
        let found = detect_with(&bars, 0..bars.len(), kind.bit(), &params);
        assert!(!found.is_empty(), "{}", kind.name());
        assert!(found.iter().all(|c| c.kind == kind));
    }
    assert!(detect_with(&bars, 0..bars.len(), 0, &params).is_empty());
    let two = detect_with(&bars, 0..bars.len(), SWING | LEVEL, &params);
    assert!(two
        .iter()
        .all(|c| c.kind == Kind::Swing || c.kind == Kind::Level));
    assert_eq!(ALL, TREND_LINE | CHANNEL | COMPRESSION | SWING | LEVEL);
}

#[test]
fn sorted_limited_and_above_the_floor() {
    let bars = sample();
    let params = Params {
        min_score: 0.1,
        max_per_kind: 2,
        ..Params::default()
    };
    let found = detect_with(&bars, 0..bars.len(), ALL, &params);
    assert!(found.windows(2).all(|w| w[0].score >= w[1].score));
    assert!(found.iter().all(|c| c.score >= 0.1 && c.score <= 1.0));
    for kind in Kind::ALL {
        assert!(found.iter().filter(|c| c.kind == kind).count() <= 2);
    }
    // No two kept candidates of one kind share most of their pivots.
    for (i, a) in found.iter().enumerate() {
        for b in &found[i + 1..] {
            if a.kind == b.kind && a.label == b.label {
                let shared = a.pivots.iter().filter(|p| b.pivots.contains(p)).count();
                assert!(
                    shared * 2 < a.pivots.len().min(b.pivots.len()),
                    "{a:?} {b:?}"
                );
            }
        }
    }
}

#[test]
fn results_stay_inside_the_range() {
    let bars = sample();
    let params = Params {
        min_score: 0.0,
        ..Params::default()
    };
    let range = 300..700;
    let found = detect_with(&bars, range.clone(), ALL, &params);
    assert!(!found.is_empty());
    let (t0, t1) = (bars[range.start].time, bars[range.end - 1].time);
    for c in &found {
        assert!(c.pivots.iter().all(|p| range.contains(p)), "{c:?}");
        assert!(
            c.anchors.iter().all(|a| a.time >= t0 && a.time <= t1),
            "{c:?}"
        );
    }
    for p in find_pivots(&bars, range.clone(), &params) {
        assert!(range.contains(&p.index));
    }
}

#[test]
fn bad_or_short_input_gives_nothing() {
    let bars = sample();
    assert!(detect(&[], 0..0, ALL, 0.5).is_empty());
    assert!(detect(&bars, 0..20, ALL, 0.5).is_empty());
    let (from, to) = (500, 400);
    assert!(detect(&bars, from..to, ALL, 0.5).is_empty());
    // A range past the end is cut to the data.
    assert_eq!(
        detect(&bars, 0..5000, ALL, 0.5),
        detect(&bars, 0..bars.len(), ALL, 0.5)
    );
    let mut broken = bars.clone();
    broken[500].close = f64::NAN;
    assert!(detect(&broken, 0..bars.len(), ALL, 0.5).is_empty());
    let flat: Vec<Bar> = (0..200)
        .map(|i| Bar {
            time: i,
            open: 1.0,
            high: 1.0,
            low: 1.0,
            close: 1.0,
            volume: 0.0,
        })
        .collect();
    assert!(detect(&flat, 0..200, ALL, 0.5).is_empty());
}

#[test]
fn log_price_for_wide_ranges() {
    let mut params = Params {
        min_score: 0.0,
        ..Params::default()
    };
    let daily = common::load_csv("btcusdt_1d.csv"); // high / low ≈ 3.1
    let hourly = sample(); // ≈ 1.9
    assert!(detect_with(&daily, 0..daily.len(), ALL, &params)
        .iter()
        .all(|c| c.log_scale));
    assert!(detect_with(&hourly, 0..hourly.len(), ALL, &params)
        .iter()
        .all(|c| !c.log_scale));
    params.scale = Scale::Linear;
    assert!(detect_with(&daily, 0..daily.len(), ALL, &params)
        .iter()
        .all(|c| !c.log_scale));
    params.scale = Scale::Log;
    assert!(detect_with(&hourly, 0..hourly.len(), ALL, &params)
        .iter()
        .all(|c| c.log_scale));
}

#[test]
fn sensitivity_is_clamped_and_only_sets_the_threshold() {
    assert_eq!(Params::from_sensitivity(f64::NAN), Params::default());
    assert_eq!(
        Params::from_sensitivity(-3.0),
        Params::from_sensitivity(0.0)
    );
    assert_eq!(Params::from_sensitivity(7.0), Params::from_sensitivity(1.0));
    for s in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let p = Params::from_sensitivity(s);
        assert!((p.min_score - (0.65 - 0.3 * s)).abs() < 1e-12);
        assert_eq!(
            p,
            Params {
                min_score: p.min_score,
                ..Params::default()
            }
        );
    }
    let bars = sample();
    let low = find_pivots(&bars, 0..bars.len(), &Params::from_sensitivity(0.0));
    let high = find_pivots(&bars, 0..bars.len(), &Params::from_sensitivity(1.0));
    assert_eq!(high, low);
    let p = Params::default();
    for piv in find_pivots(&bars, 0..bars.len(), &p) {
        assert!(piv.prominence >= p.prominence - 1e-9);
        assert!(piv.window <= bars.len());
        let b = bars[piv.index];
        assert_eq!(piv.price, if piv.high { b.high } else { b.low });
    }
}

/// A higher sensitivity never loses a candidate a lower one returns: every candidate found at
/// `s1` is found, identical, at every `s2 > s1`. Checked on the fixtures, the recordings of the
/// example page, random walks and the synthetic cases, over several ranges.
#[test]
fn higher_sensitivity_keeps_every_candidate() {
    let mut series: Vec<Vec<Bar>> = ["btcusdt_1h.csv", "btcusdt_4h.csv", "btcusdt_1d.csv"]
        .iter()
        .map(|n| common::load_csv(n))
        .collect();
    for interval in ["15m", "1h", "4h", "1d"] {
        series.push(common::load_recording(interval));
    }
    for seed in 0..6 {
        series.push(common::random_walk(600, seed));
    }
    series.extend(common::cases(4).into_iter().map(|c| c.bars));
    let levels = [0.0, 0.2, 0.4, 0.5, 0.6, 0.75, 0.9, 1.0];
    let mut checked = 0;
    for bars in &series {
        let n = bars.len();
        for range in [
            0..n,
            n.saturating_sub(400)..n,
            n / 3..n.saturating_sub(n / 5),
        ] {
            let found: Vec<_> = levels
                .iter()
                .map(|&s| detect(bars, range.clone(), ALL, s))
                .collect();
            for (i, lower) in found.iter().enumerate() {
                for higher in &found[i + 1..] {
                    for c in lower {
                        assert!(higher.contains(c), "lost at a higher sensitivity: {c:?}");
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 100, "{checked}");
}
