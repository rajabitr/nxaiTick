use nxt_backtest::{parse_bars, run, RunConfig};
use nxt_sim::{Fixed, SimConfig};
use streak_strategy::Streak;

fn main() {
    let csv = std::fs::read_to_string("crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv").unwrap();
    let bars = parse_bars(&csv).unwrap();
    let mut config = RunConfig::new(SimConfig::new(Fixed::from_int(100_000).unwrap()));
    config.close_at_end = true;
    let mut strategy = Streak::new(3, 2.0, 4.0, 48, Fixed::parse("0.5").unwrap());
    let m = run(&bars, &mut strategy, &config).unwrap().metrics;
    println!("{} trades, {} won", m.trades, m.wins);
    println!("balance {} -> {}", m.initial_balance, m.final_equity);
}
