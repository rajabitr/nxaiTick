//! Throughput of a backtest through the simulator's commands and events, natively: the SMA
//! 10/30 cross over 100,000 one-minute bars (the seeded random walk of `backtest_bench`),
//! conservative fills, taker 0.04 %. Prints one JSON line. With a path argument it also
//! writes the bars there as CSV, for comparing with the WebAssembly build and the CLI.
//!
//! `cargo run --release -p nxt-sim-abi --example sim_bench [bars.csv]`

use std::time::Instant;

use nxt_sim::{Fixed, SimBar};
use nxt_sim_abi::commands::{encode_backtest_run, encode_sim_bars};
use nxt_sim_abi::events::{decode_events, Event};
use nxt_sim_abi::{Engine, Status};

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
    let n = 100_000;
    let data = bars(n);
    if let Some(path) = std::env::args().nth(1) {
        let mut csv = String::from("time_ms,open,high,low,close,volume\n");
        for b in &data {
            csv += &format!(
                "{},{},{},{},{},{}\n",
                b.time, b.open, b.high, b.low, b.close, b.volume
            );
        }
        std::fs::write(path, csv).expect("write the bars");
    }
    let mut engine = Engine::new();
    let mut load = Vec::new();
    encode_sim_bars(&mut load, false, &data);
    assert_eq!(engine.submit(&load), Status::Ok);
    let mut best = f64::MAX;
    for k in 0..5 {
        let mut run = Vec::new();
        encode_backtest_run(&mut run, k, true, i64::MIN, i64::MAX, 0, "sma-cross", "{}");
        let t = Instant::now();
        assert_eq!(engine.submit(&run), Status::Ok);
        assert_eq!(engine.step(0), Status::Ok);
        best = best.min(t.elapsed().as_secs_f64());
        let events = decode_events(engine.events_bytes()).expect("events");
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::BacktestResult { status: 0, .. })));
    }
    println!(
        "{{\"bench\":\"sim_native_backtest_100k_bars\",\"bars\":{n},\"seconds\":{best:.4},\"bars_per_second\":{:.0}}}",
        n as f64 / best
    );
}
