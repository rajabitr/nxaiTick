//! Metrics checked against values worked out by hand.

use nxt_backtest::{
    compare_trades, compute, parse_bars, parse_expected_trades, parse_signals, run, RunConfig,
    SignalList,
};
use nxt_sim::{FillPolicy, Fixed, Role, Side, SimConfig, Trade};

fn fx(s: &str) -> Fixed {
    Fixed::parse(s).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

fn trade(id: u32, net: &str) -> Trade {
    Trade {
        id,
        side: Side::Buy,
        qty: Fixed::ONE,
        entry_bar: 0,
        entry_time: 0,
        entry_price: fx("100"),
        exit_bar: 1,
        exit_time: 1,
        exit_price: fx("100"),
        gross: fx(net),
        fees: Fixed::ZERO,
        net: fx(net),
        exit_reason: Role::Entry,
        initial_stop: None,
        entry_tag: 0,
    }
}

#[test]
fn trade_statistics() {
    // Nets +10, −5, −5, 0, −2, +3.
    let trades: Vec<Trade> = ["10", "-5", "-5", "0", "-2", "3"]
        .iter()
        .enumerate()
        .map(|(i, n)| trade(i as u32 + 1, n))
        .collect();
    let m = compute(fx("1000"), &[fx("1001")], &trades, 0, 1, Fixed::ZERO, 0).unwrap();
    assert_eq!((m.trades, m.wins, m.losses, m.breakeven), (6, 2, 3, 1));
    assert_eq!(m.net_profit, fx("1"));
    assert_eq!(m.gross_profit, fx("13"));
    assert_eq!(m.gross_loss, fx("12"));
    assert_eq!(m.profit_factor, Some(13.0 / 12.0));
    assert_eq!(m.win_rate, Some(2.0 / 6.0));
    assert_eq!(m.avg_win, Some(fx("6.5")));
    assert_eq!(m.avg_loss, Some(fx("4")));
    // 1 / 6 = 0.1666666666… → 0.16666667 (half to even).
    assert_eq!(m.expectancy, Some(fx("0.16666667")));
    // −5, −5 then the break-even trade ends the streak; −2 starts a new one.
    assert_eq!(m.longest_losing_streak, 2);
    assert_eq!(m.longest_winning_streak, 1);
    assert_eq!(m.final_equity, fx("1001"));
    assert!(close(m.return_pct, 0.1));
}

#[test]
fn no_trades_no_ratios() {
    let m = compute(fx("1000"), &[], &[], 0, 1, Fixed::ZERO, 0).unwrap();
    assert_eq!(m.trades, 0);
    assert_eq!(m.profit_factor, None);
    assert_eq!(m.win_rate, None);
    assert_eq!(m.expectancy, None);
    assert_eq!(m.sharpe, None);
    assert_eq!(m.exposure, None);
    assert_eq!(m.final_equity, fx("1000"));
    // Only wins: no profit factor.
    let m = compute(
        fx("1000"),
        &[fx("1000")],
        &[trade(1, "5")],
        0,
        1,
        Fixed::ZERO,
        0,
    )
    .unwrap();
    assert_eq!(m.profit_factor, None);
    assert_eq!(m.avg_loss, None);
}

#[test]
fn drawdown_sharpe_sortino() {
    // Curve 100 → 110 → 99 → 108.9: returns +10 %, −10 %, +10 %.
    let eq = [fx("110"), fx("99"), fx("108.9")];
    let m = compute(fx("100"), &eq, &[], 2, 4, Fixed::ZERO, 0).unwrap();
    assert_eq!(m.max_drawdown, fx("11"));
    assert!(close(m.max_drawdown_pct, 10.0));
    assert_eq!(m.max_drawdown_bars, 2);
    // mean = 1/30, sample sd = √3/15: Sharpe per bar = 1/(2√3); × √4.
    let sharpe = 1.0 / (2.0 * libm::sqrt(3.0)) * 2.0;
    assert!(close(m.sharpe.unwrap(), sharpe), "{:?}", m.sharpe);
    // Downside deviation √(0.01/3) = 0.1/√3: Sortino per bar = √3/3; × √4.
    let sortino = libm::sqrt(3.0) / 3.0 * 2.0;
    assert!(close(m.sortino.unwrap(), sortino), "{:?}", m.sortino);
    assert!(close(m.exposure.unwrap(), 2.0 / 3.0));
    // A curve without losses has no downside deviation.
    let m = compute(
        fx("100"),
        &[fx("101"), fx("103")],
        &[],
        0,
        1,
        Fixed::ZERO,
        0,
    )
    .unwrap();
    assert_eq!(m.sortino, None);
    assert!(m.sharpe.is_some());
    assert_eq!(m.max_drawdown, Fixed::ZERO);
}

fn hand_run(policy: FillPolicy) -> nxt_backtest::RunResult {
    let bars = parse_bars(include_str!("fixtures/hand-bars.csv")).unwrap();
    let signals = parse_signals(include_str!("fixtures/hand-signals.csv")).unwrap();
    let mut cfg = SimConfig::new(fx("1000"));
    cfg.policy = policy;
    run(&bars, &mut SignalList::new(signals), &RunConfig::new(cfg)).unwrap()
}

#[test]
fn hand_made_series_trades_and_metrics() {
    // Worked out on paper (tests/fixtures/hand-*.csv): long +3, short 2 × −2 = −4,
    // limit long +2.5.
    let r = hand_run(FillPolicy::NEXT_OPEN);
    let expected =
        parse_expected_trades(include_str!("fixtures/hand-expected-trades.csv")).unwrap();
    assert_eq!(compare_trades(&r.trades, &expected), vec![]);
    let nets: Vec<String> = r.trades.iter().map(|t| t.net.to_string()).collect();
    assert_eq!(nets, ["3", "-4", "2.5"]);
    let m = &r.metrics;
    assert_eq!(m.net_profit, fx("1.5"));
    assert_eq!(m.gross_profit, fx("5.5"));
    assert_eq!(m.gross_loss, fx("4"));
    assert_eq!(m.profit_factor, Some(1.375));
    assert_eq!(m.win_rate, Some(2.0 / 3.0));
    assert_eq!(m.avg_win, Some(fx("2.75")));
    assert_eq!(m.avg_loss, Some(fx("4")));
    assert_eq!(m.expectancy, Some(fx("0.5")));
    // Equity at the closes: 1000 1000 1001 1003 1003 999 999 1000 1001.5 1001.5.
    let eq: Vec<String> = r.equity.iter().map(|e| e.to_string()).collect();
    assert_eq!(
        eq,
        ["1000", "1000", "1001", "1003", "1003", "999", "999", "1000", "1001.5", "1001.5"]
    );
    assert_eq!(m.max_drawdown, fx("4"));
    assert!(close(m.max_drawdown_pct, 400.0 / 1003.0));
    // The peak 1003 is last reached at bar 4; bars 5 to 9 are below it.
    assert_eq!(m.max_drawdown_bars, 5);
    assert_eq!(r.exposure_bars, 2);
    assert_eq!(m.exposure, Some(0.2));
    assert_eq!(r.periods_per_year, 8760);
    assert_eq!(m.longest_losing_streak, 1);
    // Reference values from the same formulas evaluated separately.
    assert!(close(m.sharpe.unwrap(), 8.674_539_540_855_115));
    assert!(close(m.sortino.unwrap(), 11.213_676_025_955_198));
    assert!(close(m.return_pct, 0.15));
}

#[test]
fn hand_series_under_other_policies() {
    // The same three trades under the production-style and conservative rules.
    for policy in [FillPolicy::SIGNAL_CLOSE, FillPolicy::CONSERVATIVE] {
        let r = hand_run(policy);
        let nets: Vec<String> = r.trades.iter().map(|t| t.net.to_string()).collect();
        assert_eq!(nets, ["3", "-4", "2.5"], "{}", policy.name);
    }
    // Signal-close enters at the signal bar's close: the first entry is bar 1's close.
    let r = hand_run(FillPolicy::SIGNAL_CLOSE);
    assert_eq!(r.trades[0].entry_time, 3_600_000);
    assert_eq!(r.trades[0].entry_price, fx("101"));
    // Strict trade-through: the limit at 98.5 fills (low 98 < 98.5), exits wait a bar.
    let r = hand_run(FillPolicy::STRICT_TRADE_THROUGH);
    assert_eq!(r.trades.len(), 3);
    assert_eq!(r.trades[2].exit_price, fx("101"));
}
