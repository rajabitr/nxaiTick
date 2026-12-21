//! Strategies, the engine contract, reports, determinism and sweeps.

use nxt_backtest::{
    fnv1a64, parse_bars, parse_signals, run, run_parallel, run_range, split, sweep_json, to_html,
    to_json, BacktestError, Context, DonchianBreakout, Grid, IndicatorId, RsiReversion, RunConfig,
    Setup, Signal, SignalEntry, SignalList, SmaCross, Strategy,
};
use nxt_sim::{Costs, FillPolicy, Fixed, Role, Side, SimBar, SimConfig, Slippage};

fn fx(s: &str) -> Fixed {
    Fixed::parse(s).unwrap()
}

fn btc() -> Vec<SimBar> {
    parse_bars(include_str!("fixtures/btcusdt-1h.csv")).unwrap()
}

/// The fixed run whose JSON is compared across builds and targets: SMA 10/30 cross on the
/// BTCUSDT fixture, conservative fills, taker 0.04 %, maker 0.02 %, spread 0.01, ATR
/// slippage 0.05 × ATR 14, tick 0.01, step 0.00001.
pub fn reference_config() -> RunConfig {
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
    cfg
}

/// FNV-1a 64 of the reference JSON. The same value must come out of debug and release
/// builds and of the WebAssembly build under Node.
const REFERENCE_HASH: u64 = 0x661e_76d1_b8a8_80c4;

#[test]
fn reference_json_is_stable() {
    let bars = btc();
    let cfg = reference_config();
    let a = to_json(&run(&bars, &mut SmaCross::new(10, 30, fx("0.5")), &cfg).unwrap());
    let b = to_json(&run(&bars, &mut SmaCross::new(10, 30, fx("0.5")), &cfg).unwrap());
    assert_eq!(a, b);
    let hash = fnv1a64(a.as_bytes());
    println!("reference hash {hash:016x}, {} bytes", a.len());
    assert_eq!(hash, REFERENCE_HASH, "reference JSON changed");
}

#[test]
fn example_strategies_trade_the_fixture() {
    let bars = btc();
    assert_eq!(bars.len(), 999);
    let cfg = reference_config();
    let sma = run(&bars, &mut SmaCross::new(10, 30, fx("0.5")), &cfg).unwrap();
    let rsi = run(
        &bars,
        &mut RsiReversion::new(14, 30.0, 50.0, fx("0.5")),
        &cfg,
    )
    .unwrap();
    let don = run(&bars, &mut DonchianBreakout::new(20, 10, fx("0.5")), &cfg).unwrap();
    for r in [&sma, &rsi, &don] {
        assert!(
            r.metrics.trades >= 5,
            "{}: {}",
            r.strategy,
            r.metrics.trades
        );
        assert_eq!(r.open_trade, None);
        // Closed trades plus nothing open: balance = initial + net profit.
        assert_eq!(
            r.balance,
            fx("100000").checked_add(r.metrics.net_profit).unwrap()
        );
        assert_eq!(r.metrics.final_equity, r.balance);
    }
    // SMA cross is always in the market after the first cross and alternates sides.
    for w in sma.trades.windows(2) {
        assert_ne!(w[0].side, w[1].side);
    }
    // RSI reversion is long only.
    assert!(rsi.trades.iter().all(|t| t.side == Side::Buy));
    // Donchian exits are stops.
    assert!(don
        .trades
        .iter()
        .take(don.trades.len() - 1)
        .all(|t| t.exit_reason == Role::Entry));
}

/// Checks on every bar that the context shows exactly the bars so far and that the SMA it
/// reports is the mean of the last `n` closes seen so far.
struct Peek {
    n: usize,
    sma: Option<IndicatorId>,
    seen: usize,
}

impl Strategy for Peek {
    fn name(&self) -> &str {
        "peek"
    }

    fn init(&mut self, setup: &mut Setup) -> Result<(), BacktestError> {
        self.sma = Some(setup.indicator("sma", &[self.n as f64])?);
        Ok(())
    }

    fn on_bar(&mut self, ctx: &mut Context<'_>) -> Result<(), BacktestError> {
        assert_eq!(ctx.index(), self.seen);
        assert_eq!(ctx.bars().len(), self.seen + 1);
        assert_eq!(ctx.bar(), ctx.bars().last().unwrap());
        let v = ctx.value(self.sma.unwrap(), 0);
        if self.seen + 1 >= self.n {
            let closes = &ctx.bars()[self.seen + 1 - self.n..];
            let mean = closes.iter().map(|b| b.close.to_f64()).sum::<f64>() / self.n as f64;
            assert!((v - mean).abs() < 1e-6 * mean, "{v} vs {mean}");
        } else {
            assert!(v.is_nan());
        }
        self.seen += 1;
        Ok(())
    }
}

#[test]
fn strategies_see_only_the_past() {
    let bars = btc();
    let mut p = Peek {
        n: 5,
        sma: None,
        seen: 0,
    };
    run(&bars, &mut p, &reference_config()).unwrap();
    assert_eq!(p.seen, bars.len());
}

#[test]
fn html_report_is_self_contained() {
    let bars = btc();
    let r = run(
        &bars,
        &mut SmaCross::new(10, 30, fx("0.5")),
        &reference_config(),
    )
    .unwrap();
    let html = to_html(&r);
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<svg") && html.contains("<polyline"));
    assert!(!html.contains("<script"));
    assert!(!html.contains("src="));
    assert!(!html.contains("href="));
    // The only URL is the SVG namespace.
    assert_eq!(html.matches("http").count(), 1);
    assert_eq!(html.matches("<tr>").count(), 1 + 21 + r.trades.len());
}

#[test]
fn json_shape() {
    let bars = btc();
    let r = run(
        &bars,
        &mut SmaCross::new(10, 30, fx("0.5")),
        &reference_config(),
    )
    .unwrap();
    let j = to_json(&r);
    for key in [
        "\"format\":\"nxaitick-backtest/1\"",
        "\"strategy\":{\"name\":\"sma_cross\",\"params\":{\"fast\":\"10\",\"slow\":\"30\",\"qty\":\"0.5\"}}",
        "\"policy\":\"conservative\"",
        "\"slippage\":\"atr:0.05x14\"",
        "\"periods_per_year\":8760",
        "\"bars\":999",
        "\"open_trade\":null",
    ] {
        assert!(j.contains(key), "missing {key}");
    }
    assert!(j.ends_with("]}\n"));
    assert_eq!(j.matches("\"exit_reason\"").count(), r.trades.len());
}

fn signal(time: i64, side: Side, entry: SignalEntry) -> Signal {
    Signal {
        time,
        side,
        entry,
        stop: None,
        target: None,
        qty: Fixed::ONE,
        max_bars: None,
        expiry_bars: None,
    }
}

#[test]
fn signal_list_rules() {
    let bars = parse_bars(include_str!("fixtures/hand-bars.csv")).unwrap();
    let h = 3_600_000;
    let mut cfg = SimConfig::new(fx("1000"));
    cfg.policy = FillPolicy::SIGNAL_CLOSE;
    let cfg = RunConfig::new(cfg);
    // A market long with a two-bar time exit: in at bar 1's close (101), out at bar 3's
    // close (104). The second signal comes while the trade is open and is skipped.
    let mut first = signal(h, Side::Buy, SignalEntry::Market);
    first.max_bars = Some(2);
    let second = signal(2 * h, Side::Sell, SignalEntry::Market);
    // A limit that never fills expires after two bars; then a signal at bar 9 fills.
    let mut third = signal(4 * h, Side::Buy, SignalEntry::Limit(fx("50")));
    third.expiry_bars = Some(2);
    let fourth = signal(7 * h, Side::Sell, SignalEntry::Stop(fx("98.5")));
    // A signal for a time not in the data is skipped too.
    let fifth = signal(7 * h + 1, Side::Buy, SignalEntry::Market);
    let mut s = SignalList::new(vec![fifth, fourth, third, second, first]);
    let r = run(&bars, &mut s, &cfg).unwrap();
    assert_eq!(s.skipped(), 2);
    let t = &r.trades[0];
    assert_eq!((t.entry_time, t.entry_price), (h, fx("101")));
    assert_eq!((t.exit_time, t.exit_price), (3 * h, fx("104")));
    assert_eq!(t.exit_reason, Role::Entry);
    // The sell stop at 98.5 placed at bar 7's close triggers on bar 8? Bar 8's low is 99:
    // no. Bar 9's low is 100: no. So it is still waiting at the end.
    assert_eq!(r.trades.len(), 1);
    assert!(r.open_trade.is_none());
}

#[test]
fn csv_errors_name_the_line() {
    let e = parse_bars("time_ms,open,high,low,close,volume\n0,1,2,0.5,1,1\n1,1,2,3,1,1\n");
    assert!(
        matches!(e, Err(BacktestError::Data { line: 3, .. })),
        "{e:?}"
    );
    let e = parse_bars("h\n0,1,2,0.5,1\n");
    assert!(matches!(e, Err(BacktestError::Data { line: 2, .. })));
    let e = parse_bars("h\n5,1,2,0.5,1,1\n5,1,2,0.5,1,1\n");
    assert!(matches!(e, Err(BacktestError::Data { line: 3, .. })));
    let e = parse_signals("h\n0,buy,limit,,1,2,1,,\n");
    assert!(matches!(e, Err(BacktestError::Data { line: 2, .. })));
    let e = parse_signals("h\n0,hold,market,,,,1,,\n");
    assert!(matches!(e, Err(BacktestError::Data { line: 2, .. })));
}

#[test]
fn grid_points_and_splits() {
    let g = Grid::new()
        .axis("fast", &[5.0, 10.0])
        .axis("slow", &[20.0, 30.0, 40.0]);
    assert_eq!(g.len(), 6);
    assert_eq!(g.point(0), Some(vec![5.0, 20.0]));
    assert_eq!(g.point(1), Some(vec![5.0, 30.0]));
    assert_eq!(g.point(5), Some(vec![10.0, 40.0]));
    assert_eq!(g.point(6), None);
    // Ranges cover 0..len without gaps or overlaps, whatever the number of parts.
    for len in [0, 1, 6, 7, 100] {
        for parts in 1..9 {
            let mut next = 0;
            for p in 0..parts {
                let r = split(len, parts, p);
                assert_eq!(r.start, next);
                next = r.end;
            }
            assert_eq!(next, len);
        }
    }
}

#[test]
fn sweeps_do_not_depend_on_the_split() {
    let bars = btc();
    let cfg = reference_config();
    let g = Grid::new()
        .axis("fast", &[5.0, 10.0, 20.0])
        .axis("slow", &[30.0, 50.0]);
    let make = |p: &[f64]| -> Result<Box<dyn Strategy>, BacktestError> {
        Ok(Box::new(SmaCross::new(
            p[0] as usize,
            p[1] as usize,
            fx("0.5"),
        )))
    };
    let whole = run_range(&bars, &g, 0..g.len(), &cfg, make).unwrap();
    assert_eq!(whole.len(), 6);
    let parallel = run_parallel(&bars, &g, &cfg, 4, make).unwrap();
    assert_eq!(whole, parallel);
    let mut joined = Vec::new();
    for part in 0..3 {
        joined.extend(run_range(&bars, &g, split(g.len(), 3, part), &cfg, make).unwrap());
    }
    assert_eq!(sweep_json(&g, &whole), sweep_json(&g, &joined));
    // The point of the reference run gives the reference metrics.
    let single = run(&bars, &mut SmaCross::new(10, 30, fx("0.5")), &cfg).unwrap();
    assert_eq!(whole[2].params, vec![10.0, 30.0]);
    assert_eq!(whole[2].metrics, single.metrics);
}

#[test]
fn a_runner_in_slices_gives_the_same_report_as_run() {
    let bars = btc();
    let cfg = reference_config();
    let whole = to_json(&run(&bars, &mut SmaCross::new(10, 30, fx("0.5")), &cfg).unwrap());
    // In slices of 7 bars.
    let mut strategy = SmaCross::new(10, 30, fx("0.5"));
    let mut runner = nxt_backtest::Runner::new(&bars[..], &mut strategy, &cfg).unwrap();
    let mut slices = 0;
    while !runner.step(&mut strategy, 7).unwrap() {
        slices += 1;
        assert_eq!(runner.done(), slices * 7);
    }
    assert_eq!(to_json(&runner.finish(&strategy).unwrap()), whole);
    // Bar by bar, with the decision made through the context, as a host strategy does.
    let mut strategy = SmaCross::new(10, 30, fx("0.5"));
    let mut runner = nxt_backtest::Runner::new(bars.clone(), &mut strategy, &cfg).unwrap();
    while let Some(i) = runner.begin_bar().unwrap() {
        assert_eq!(runner.context().index(), i);
        strategy.on_bar(&mut runner.context()).unwrap();
        runner.end_bar().unwrap();
    }
    assert!(runner.is_finished());
    assert_eq!(to_json(&runner.finish(&strategy).unwrap()), whole);
}

#[test]
fn a_runner_stopped_early_reports_the_bars_it_ran() {
    let bars = btc();
    let cfg = reference_config();
    let mut strategy = SmaCross::new(10, 30, fx("0.5"));
    let mut runner = nxt_backtest::Runner::new(&bars[..], &mut strategy, &cfg).unwrap();
    runner.step(&mut strategy, 500).unwrap();
    let early = runner.finish(&strategy).unwrap();
    let short = run(&bars[..500], &mut SmaCross::new(10, 30, fx("0.5")), &cfg).unwrap();
    assert_eq!(to_json(&early), to_json(&short));
}
