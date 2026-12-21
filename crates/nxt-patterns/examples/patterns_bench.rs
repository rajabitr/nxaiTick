//! Time of one `detect` call with every kind at the default sensitivity, on a random walk of
//! 1,000 and 10,000 bars and on the fixtures.
//!
//! Run: `cargo run --release -p nxt-patterns --example patterns_bench`

#[path = "../tests/common/mod.rs"]
mod common;

use std::hint::black_box;
use std::time::Instant;

use nxt_patterns::{detect, Bar, ALL};

fn time(bars: &[Bar], sensitivity: f64) -> (f64, f64, usize) {
    let mut runs = Vec::new();
    let mut found = 0;
    for _ in 0..15 {
        let start = Instant::now();
        found = black_box(detect(black_box(bars), 0..bars.len(), ALL, sensitivity)).len();
        runs.push(start.elapsed().as_secs_f64() * 1e3);
    }
    runs.sort_by(f64::total_cmp);
    (runs[runs.len() / 2], runs[runs.len() - 1], found)
}

fn main() {
    println!("| Series | bars | sensitivity | median (ms) | worst (ms) | candidates |");
    println!("|---|---:|---:|---:|---:|---:|");
    for sensitivity in [0.5, 1.0] {
        for n in [1_000usize, 10_000] {
            let mut slowest = (0.0, 0.0, 0);
            for seed in 0..5 {
                let (median, worst, found) = time(&common::random_walk(n, seed), sensitivity);
                if median > slowest.0 {
                    slowest = (median, worst, found);
                }
            }
            println!(
                "| random walk (slowest of 5 seeds) | {n} | {sensitivity} | {:.2} | {:.2} | {} |",
                slowest.0, slowest.1, slowest.2
            );
        }
    }
    for name in ["btcusdt_1h.csv", "btcusdt_4h.csv", "btcusdt_1d.csv"] {
        let bars = common::load_csv(name);
        let (median, worst, found) = time(&bars, 0.5);
        println!(
            "| {name} | {} | 0.5 | {median:.2} | {worst:.2} | {found} |",
            bars.len()
        );
    }
}
