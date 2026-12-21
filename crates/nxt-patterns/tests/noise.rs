//! Random walks have no pattern, but over a few hundred bars they draw short channels, trend
//! lines and the odd triangle as clean as the ones on real charts: the detector searches
//! recent windows of the range (down to an eighth of it), and the score measures how clearly
//! the geometry holds, not whether it predicts anything. So noise is not expected to come out
//! empty. What is checked:
//!
//! - a clean synthetic pattern of each kind outscores nine noise series in ten (the score
//!   ranks a drawn pattern above chance geometry);
//! - how often noise passes the default threshold stays near the measured rates.
//!
//! Swings are left out: every series has a largest recent move, and the Fibonacci tool
//! measures it rather than claiming a pattern.

mod common;

use nxt_patterns::{detect, Kind, ALL, DEFAULT_SENSITIVITY, SWING};

/// The best score of each kind on each of 100 random walks of 1000 bars, at the most
/// sensitive setting (every candidate kept).
fn noise_best() -> Vec<[f64; 5]> {
    (0..100)
        .map(|seed| {
            let bars = common::random_walk(1000, seed);
            let mut best = [0.0f64; 5];
            for c in detect(&bars, 0..bars.len(), ALL & !SWING, 1.0) {
                let k = c.kind as usize;
                best[k] = best[k].max(c.score);
            }
            best
        })
        .collect()
}

fn quantile(mut v: Vec<f64>, q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q) as usize]
}

#[test]
fn clean_patterns_outscore_noise() {
    let noise = noise_best();
    for kind in [
        Kind::TrendLine,
        Kind::Channel,
        Kind::Compression,
        Kind::Level,
    ] {
        let p90 = quantile(noise.iter().map(|b| b[kind as usize]).collect(), 0.9);
        let lowest = (1..=10)
            .flat_map(common::cases)
            .filter(|c| c.kind == kind)
            .map(|c| {
                detect(&c.bars, 0..c.bars.len(), ALL, DEFAULT_SENSITIVITY)
                    .iter()
                    .find(|f| f.kind == kind)
                    .map_or(0.0, |f| f.score)
            })
            .fold(f64::INFINITY, f64::min);
        println!("{kind:?}: noise p90 {p90:.3}, lowest synthetic {lowest:.3}");
        assert!(
            lowest > p90,
            "{kind:?}: noise p90 {p90:.3} ≥ synthetic {lowest:.3}"
        );
    }
}

#[test]
fn noise_passes_the_default_threshold_at_the_measured_rates() {
    let seeds = 100;
    let mut any = 0;
    let mut per_kind = [0usize; 5];
    for seed in 0..seeds {
        let bars = common::random_walk(1000, seed);
        let found = detect(&bars, 0..bars.len(), ALL & !SWING, DEFAULT_SENSITIVITY);
        if !found.is_empty() {
            any += 1;
        }
        for (k, kind) in Kind::ALL.iter().enumerate() {
            if found.iter().any(|c| c.kind == *kind) {
                per_kind[k] += 1;
            }
        }
    }
    println!("seeds with any candidate: {any} of {seeds}; per kind {per_kind:?}");
    // Measured: 94 of 100 (trend lines 75, channels 81, compressions 28, levels 7). Mostly
    // short channels and trend lines in the recent windows; levels and compressions stay rare.
    assert!(per_kind[Kind::TrendLine as usize] <= 85);
    assert!(per_kind[Kind::Channel as usize] <= 90);
    assert!(per_kind[Kind::Compression as usize] <= 38);
    assert!(per_kind[Kind::Level as usize] <= 15);
}
