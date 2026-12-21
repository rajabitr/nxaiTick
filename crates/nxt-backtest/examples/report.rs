//! Runs the SMA 10/30 cross on the BTCUSDT fixture and writes the JSON and HTML reports.
//!
//! `cargo run -p nxt-backtest --example report -- OUT_DIR`

use nxt_backtest::{fnv1a64, parse_bars, run, to_html, to_json, RunConfig, SmaCross};
use nxt_sim::{Costs, Fixed, SimConfig, Slippage};

fn fx(s: &str) -> Fixed {
    Fixed::parse(s).expect("decimal")
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let bars = parse_bars(include_str!("../tests/fixtures/btcusdt-1h.csv")).expect("fixture");
    let mut sim = SimConfig::new(fx("100000"));
    sim.costs = Costs {
        maker_fee_rate: fx("0.0002"),
        taker_fee_rate: fx("0.0004"),
        fixed_fee: Fixed::ZERO,
        spread: fx("0.01"),
        slippage: Slippage::Atr {
            mult: fx("0.05"),
            length: 14,
        },
    };
    sim.instrument.tick_size = fx("0.01");
    sim.instrument.qty_step = fx("0.00001");
    let mut cfg = RunConfig::new(sim);
    cfg.close_at_end = true;
    let result = run(&bars, &mut SmaCross::new(10, 30, fx("0.5")), &cfg).expect("run");
    let json = to_json(&result);
    std::fs::write(format!("{out}/report.json"), &json).expect("write json");
    std::fs::write(format!("{out}/report.html"), to_html(&result)).expect("write html");
    println!("{:016x} {}", fnv1a64(json.as_bytes()), json.len());
}
