//! Throughput of the SMA 10/30 cross over 1,000,000 one-minute bars (a seeded random walk),
//! conservative fills, taker 0.04 %. Prints one JSON line.
//!
//! `cargo run --release -p nxt-backtest --example backtest_bench`

use std::time::Instant;

use nxt_backtest::{run, RunConfig, SmaCross};
use nxt_sim::{Fixed, SimBar, SimConfig};

fn bars(n: usize) -> Vec<SimBar> {
    let mut x: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut close: i64 = 50_000 * 100_000_000;
    (0..n)
        .map(|i| {
            let open = close;
            close = (open + (next() % 4_000_000_000) as i64 - 2_000_000_000).max(1_000_000_000_000);
            let high = open.max(close) + (next() % 1_000_000_000) as i64;
            let low = open.min(close) - (next() % 1_000_000_000) as i64;
            SimBar {
                time: i as i64 * 60_000,
                open: Fixed::from_units(open),
                high: Fixed::from_units(high),
                low: Fixed::from_units(low),
                close: Fixed::from_units(close),
                volume: Fixed::ONE,
            }
        })
        .collect()
}

fn main() {
    let n = 1_000_000;
    let data = bars(n);
    let mut sim = SimConfig::new(Fixed::from_int(1_000_000).expect("balance"));
    sim.costs.taker_fee_rate = Fixed::from_units(40_000);
    let cfg = RunConfig::new(sim);
    let mut best = f64::MAX;
    let mut trades = 0;
    for _ in 0..5 {
        let t = Instant::now();
        let r = run(&data, &mut SmaCross::new(10, 30, Fixed::ONE), &cfg).expect("run");
        best = best.min(t.elapsed().as_secs_f64());
        trades = r.metrics.trades;
    }
    println!(
        "{{\"bench\":\"backtest_sma_cross_1m\",\"bars\":{n},\"trades\":{trades},\"seconds\":{best:.4},\"bars_per_second\":{:.0}}}",
        n as f64 / best
    );
}
