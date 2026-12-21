//! Single rules of the detector, each on a series built to trip it.

mod common;

use nxt_patterns::{detect_with, Bar, Kind, Params, COMPRESSION, SWING, TREND_LINE};

fn all_scores() -> Params {
    Params {
        min_score: 0.0,
        ..Params::default()
    }
}

fn case(name: &str, seed: u64) -> common::Case {
    common::cases(seed)
        .into_iter()
        .find(|c| c.name == name)
        .unwrap()
}

fn shift(bars: &mut [Bar], by: f64) {
    for b in bars {
        b.open += by;
        b.high += by;
        b.low += by;
        b.close += by;
    }
}

/// A move the price has since undone entirely is no longer a swing to measure.
#[test]
fn an_undone_swing_is_dropped() {
    let mut rng = common::Rng::new(7);
    let mut path = common::bridge(&mut rng, 150, 112.0, 100.0, 0.3);
    path.extend(common::bridge(&mut rng, 80, 100.0, 150.0, 0.3));
    path.extend(common::bridge(&mut rng, 100, 150.0, 90.0, 0.3));
    path.extend(common::bridge(&mut rng, 40, 90.0, 97.0, 0.3));
    let bars = common::bars_from(&path, 0.35, 7);
    let found = detect_with(&bars, 0..bars.len(), SWING, &all_scores());
    let top = &found[0];
    assert_eq!(top.label, "downswing", "{top:?}");
    for c in &found {
        let up_from_100 = c.label == "upswing" && (c.anchors[0].price - 100.0).abs() < 3.0;
        assert!(!up_from_100, "undone upswing kept: {c:?}");
    }
}

/// Closes held through a line for longer than the allowed share split it: the support line of
/// the synthetic case loses its touches on one side of a 40-bar sag below it.
#[test]
fn a_sag_through_a_line_splits_it() {
    let mut case = case("trend line", 1);
    let range = common::mean_range(&case.bars);
    let (from, to) = (common::LEAD + 120, common::LEAD + 160);
    shift(&mut case.bars[from..to], -1.2 * range);
    let found = detect_with(&case.bars, 0..case.bars.len(), TREND_LINE, &all_scores());
    for c in found.iter().filter(|c| c.label == "support") {
        let before = c.pivots.iter().any(|&p| p < from - 10);
        let after = c.pivots.iter().any(|&p| p >= to + 10);
        assert!(!(before && after), "line runs across the sag: {c:?}");
    }
}

/// A spike far through a compression's line ends the compression there: no compression
/// spans the spike with its lower line far above the spike's low.
#[test]
fn a_spike_through_a_shape_breaks_it() {
    let mut case = case("rising wedge", 1);
    let range = common::mean_range(&case.bars);
    let x = common::LEAD + 150;
    let lower = case.lower.unwrap();
    let floor = lower.a + lower.b * (x as f64 - lower.x0 as f64);
    case.bars[x].low = floor - 6.0 * range;
    let spike = case.bars[x].low;
    let found = detect_with(&case.bars, 0..case.bars.len(), COMPRESSION, &all_scores());
    assert!(!found.is_empty());
    for c in found.iter().filter(|c| c.kind == Kind::Compression) {
        let [p, q] = c.lines[1];
        let (a, b) = (
            common::index_of(&case.bars, p.time),
            common::index_of(&case.bars, q.time),
        );
        if a < x && x < b {
            let at = p.price + (q.price - p.price) * (x - a) as f64 / (b - a) as f64;
            assert!(spike > at - 2.0 * range, "shape spans the spike: {c:?}");
        }
    }
}
