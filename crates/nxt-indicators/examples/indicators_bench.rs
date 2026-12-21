//! Time per update of every built-in indicator over 100,000 bars.
//!
//! Run: `cargo run --release -p nxt-indicators --example indicators_bench`
//!
//! `new` is a pass of new bars. `replace` is the extra cost of one `ReplaceLast` per bar:
//! the time of a pass where each bar is first fed in another version and then replaced,
//! minus the `new` pass.

use nxt_indicators::{Bar, Registry, UpdateKind};
use std::hint::black_box;
use std::time::Instant;

const BARS: usize = 100_000;

fn series() -> Vec<Bar> {
    // A deterministic walk; xorshift for the noise.
    let mut s: u64 = 0x2545_F491_4F6C_DD1D;
    let mut unit = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut price = 100.0;
    (0..BARS)
        .map(|i| {
            let open = price;
            let close = open * (1.0 + (unit() - 0.5) * 0.02);
            price = close;
            Bar {
                time: 1_767_571_200_000 + i as i64 * 60_000,
                open,
                high: open.max(close) * (1.0 + unit() * 0.005),
                low: open.min(close) * (1.0 - unit() * 0.005),
                close,
                volume: unit() * 1000.0,
            }
        })
        .collect()
}

fn main() {
    let bars = series();
    let live: Vec<Bar> = bars
        .iter()
        .map(|b| Bar {
            close: b.open,
            ..*b
        })
        .collect();
    let registry = Registry::new();
    println!("| Indicator | new (ns/bar) | replace (ns/bar) |");
    println!("|---|---:|---:|");
    for entry in registry.entries() {
        let mut best_new = f64::INFINITY;
        let mut best_both = f64::INFINITY;
        for _ in 0..5 {
            let mut ind = registry.create(entry.info.kind, &[]).unwrap();
            let start = Instant::now();
            for bar in &bars {
                black_box(ind.update(black_box(bar), UpdateKind::New));
            }
            best_new = best_new.min(start.elapsed().as_nanos() as f64 / BARS as f64);

            let mut ind = registry.create(entry.info.kind, &[]).unwrap();
            let start = Instant::now();
            for (bar, live) in bars.iter().zip(&live) {
                black_box(ind.update(black_box(live), UpdateKind::New));
                black_box(ind.update(black_box(bar), UpdateKind::ReplaceLast));
            }
            best_both = best_both.min(start.elapsed().as_nanos() as f64 / BARS as f64);
        }
        println!(
            "| {} | {:.1} | {:.1} |",
            entry.info.name,
            best_new,
            (best_both - best_new).max(0.0)
        );
    }
}
