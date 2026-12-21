//! Time of `detect` with every kind at the highest sensitivity on 1,000 bars: the BTCUSDT
//! fixtures and random walks. A higher sensitivity finds more pivots, so more lines and more
//! pairs of lines; this guards against that search growing out of hand.
//!
//! The always-on test only catches a blow-up (seconds instead of milliseconds) and holds in a
//! debug build. The ignored one is the real bound and only means something in release mode:
//!
//! ```text
//! cargo test -p nxt-patterns --release --test perf -- --ignored --nocapture
//! ```

mod common;

use std::hint::black_box;
use std::time::Instant;

use nxt_patterns::{detect, Bar, ALL};

/// The 1,000-bar series: the three BTCUSDT fixtures and five random walks.
fn series() -> Vec<(String, Vec<Bar>)> {
    let mut out: Vec<(String, Vec<Bar>)> = ["btcusdt_1h.csv", "btcusdt_4h.csv", "btcusdt_1d.csv"]
        .iter()
        .map(|name| (name.to_string(), common::load_csv(name)))
        .collect();
    for seed in 0..5 {
        out.push((
            format!("random walk {seed}"),
            common::random_walk(1_000, seed),
        ));
    }
    out
}

/// The median time of `runs` calls, in milliseconds.
fn median_ms(bars: &[Bar], sensitivity: f64, runs: usize) -> f64 {
    let mut times: Vec<f64> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            black_box(detect(black_box(bars), 0..bars.len(), ALL, sensitivity));
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

#[test]
fn highest_sensitivity_does_not_blow_up() {
    // About 30 ms per series in a debug build today; seconds would mean the search became
    // super-linear in the number of pivots.
    for (name, bars) in series() {
        let ms = median_ms(&bars, 1.0, 1);
        assert!(ms < 2_000.0, "{name}: {ms:.0} ms at sensitivity 1");
    }
}

#[test]
#[ignore = "timing; run in release mode"]
fn highest_sensitivity_is_fast_in_release() {
    // About 7 ms per series today on an Apple M-series core, with this crate at the
    // workspace's opt-level "z" (3 ms at opt-level 3). WebAssembly runs a few times slower,
    // so 25 ms here keeps a browser well under 100 ms.
    for (name, bars) in series() {
        let low = median_ms(&bars, 0.5, 9);
        let high = median_ms(&bars, 1.0, 9);
        println!("{name}: {low:.2} ms at 0.5, {high:.2} ms at 1.0");
        assert!(high < 25.0, "{name}: {high:.2} ms at sensitivity 1");
    }
}
