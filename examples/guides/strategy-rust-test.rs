use nxt_backtest::{parse_bars, run, RunConfig};
use nxt_sim::{Fixed, Role, SimConfig};
use streak_strategy::Streak;

fn config() -> RunConfig {
    RunConfig::new(SimConfig::new(Fixed::from_int(10_000).unwrap()))
}

fn strategy() -> Streak {
    Streak::new(3, 2.0, 4.0, 10, Fixed::ONE)
}

// Three falling closes (bars 1 to 3), then a climb that reaches the target of 4 %.
const CLIMB: &str = "time_ms,open,high,low,close,volume
0,100,101,99,100,1
1,100,100,98,99,1
2,99,99,97,98,1
3,98,98,96,97,1
4,97,99,97,98,1
5,98,102,98,101,1
6,101,102,100,101,1
";

#[test]
fn it_buys_after_three_falling_closes_and_sells_at_the_target() {
    let bars = parse_bars(CLIMB).unwrap();
    let result = run(&bars, &mut strategy(), &config()).unwrap();
    assert_eq!(result.trades.len(), 1);
    let trade = &result.trades[0];
    // Decided on the close of bar 3 (97), filled at the open of bar 4 (97): the target is
    // 4 % above the decision price, 100.88.
    assert_eq!(trade.entry_bar, 4);
    assert_eq!(trade.exit_reason, Role::TakeProfit);
    assert_eq!(trade.exit_price, Fixed::parse("100.88").unwrap());
}

#[test]
fn it_does_nothing_on_a_rising_series() {
    let rising = "time_ms,open,high,low,close,volume
0,100,101,99,100,1
1,100,102,100,101,1
2,101,103,101,102,1
3,102,104,102,103,1
4,103,105,103,104,1
";
    let bars = parse_bars(rising).unwrap();
    let result = run(&bars, &mut strategy(), &config()).unwrap();
    assert!(result.trades.is_empty());
}

#[test]
fn the_same_input_gives_the_same_trades() {
    let bars = parse_bars(CLIMB).unwrap();
    let a = run(&bars, &mut strategy(), &config()).unwrap();
    let b = run(&bars, &mut strategy(), &config()).unwrap();
    assert_eq!(a.trades, b.trades);
}
