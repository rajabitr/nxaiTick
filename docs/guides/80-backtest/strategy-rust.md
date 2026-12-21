# Write a strategy in Rust

A strategy in Rust is a type that implements `nxt_backtest::Strategy`. It runs on the same engine as the command-line tool `nxt` and as the page's `sim.backtest`, at native speed, and its result is the same report.

## Example

<!-- example: examples/guides/strategy-rust-run.rs -->
```rust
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
```

This runs a strategy called `Streak` (written below) on the 999 hourly BTCUSDT bars of the repository's test data and prints the metrics. I built it as a crate of its own in a scratch folder with path dependencies on `nxt-backtest` and `nxt-sim` of this repository, and ran it from the repository root (the file path is relative to it). The output:

```
54 trades, 16 won
balance 100000 -> 91889.2149
```

That is a bad result: the strategy buys dips and the data is a falling market. The guide is about the API, not about a good strategy.

## The strategy

<!-- example: examples/guides/strategy-rust-streak.rs -->
```rust
//! Buy after a run of falling closes, with a stop-loss and a take-profit, and give up on
//! a trade that is still open after a number of bars.

use nxt_backtest::{BacktestError, Context, Strategy};
use nxt_sim::{Fixed, OrderRequest, Qty, Rounding, Side};

/// Long only. After `streak` closes in a row below the close before, buy `qty` at the
/// market, with a stop `stop_pct` percent below the close and a target `target_pct`
/// percent above it. A trade open for `max_bars` bars is closed.
#[derive(Clone, Debug)]
pub struct Streak {
    streak: usize,
    stop_pct: f64,
    target_pct: f64,
    max_bars: u64,
    qty: Qty,
}

impl Streak {
    pub fn new(streak: usize, stop_pct: f64, target_pct: f64, max_bars: u64, qty: Qty) -> Streak {
        Streak {
            streak,
            stop_pct,
            target_pct,
            max_bars,
            qty,
        }
    }
}

impl Strategy for Streak {
    fn name(&self) -> &str {
        "streak"
    }

    // The parameters the report shows, in a fixed order.
    fn params(&self) -> Vec<(String, String)> {
        vec![
            ("streak".into(), self.streak.to_string()),
            ("stop_pct".into(), self.stop_pct.to_string()),
            ("target_pct".into(), self.target_pct.to_string()),
            ("max_bars".into(), self.max_bars.to_string()),
            ("qty".into(), self.qty.to_string()),
        ]
    }

    fn on_bar(&mut self, ctx: &mut Context<'_>) -> Result<(), BacktestError> {
        let i = ctx.index();

        // A trade that has been open too long is closed.
        if let Some(open) = ctx.broker().trades().open() {
            if i as u64 - open.entry_bar >= self.max_bars {
                ctx.close_position()?;
            }
            return Ok(());
        }
        // One trade at a time: wait for an order that is still working.
        if ctx.working_orders().next().is_some() {
            return Ok(());
        }
        if i < self.streak {
            return Ok(());
        }
        let bars = ctx.bars();
        let falling = (i - self.streak + 1..=i).all(|k| bars[k].close < bars[k - 1].close);
        if !falling {
            return Ok(());
        }

        let close = ctx.bar().close;
        let price = |pct: f64| {
            Fixed::from_f64(1.0 + pct / 100.0)
                .and_then(|factor| close.mul(factor, Rounding::HalfEven))
                .ok_or(BacktestError::Param("a price is out of range".into()))
        };
        let order = OrderRequest::market(Side::Buy, self.qty)
            .with_stop_loss(price(-self.stop_pct)?)
            .with_take_profit(price(self.target_pct)?);
        ctx.place(order)?;
        Ok(())
    }
}
```

`Streak` buys after three closes in a row below the one before, with a stop-loss 2 % below and a take-profit 4 % above that close, and closes a trade that has been open for 48 bars. Line by line:

- **`name` and `params`** are what the report shows. `params` is a list of name and text pairs in a fixed order.
- **`on_bar`** is called after each bar *closes*. The broker has already filled whatever that bar filled. `ctx.bars()` holds the bars up to and including this one and **no later bar**, so the strategy cannot look ahead.
- **`ctx.broker().trades().open()`** is the open trade, if any; `entry_bar` is the index of the bar it was filled on.
- **`ctx.working_orders()`** lists orders that have not filled yet. The strategy waits for them, so it never has two entries at once.
- **`OrderRequest::market(Side::Buy, qty)`** with `.with_stop_loss(price)` and `.with_take_profit(price)` places the entry and its two exits as one order. Prices are `Fixed` (a whole number scaled by 10⁸), so `close.mul(factor, Rounding::HalfEven)` and not `close * 1.02`.
- **`ctx.place(order)?`** hands it to the broker. The error type is `BacktestError`; `?` works because `place` returns it.

The same trait has two more hooks:

- `fn init(&mut self, setup: &mut Setup)` runs once before the first bar. `setup.indicator("sma", &[20.0])?` adds an indicator by its registry name and gives an `IndicatorId`; on each bar `ctx.value(id, output)` reads it and `ctx.previous(id, output)` reads the bar before (NaN during warm-up). The built-in `SmaCross` in `crates/nxt-backtest/src/strategies.rs` is a short example that uses it for a crossover.
- `ctx.cancel(id)`, `ctx.cancel_all()`, `ctx.close_position()`, `ctx.position()`, `ctx.balance()` and `ctx.equity()` do what their names say.

## Test it

<!-- example: examples/guides/strategy-rust-test.rs -->
```rust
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
```

The tests use seven made-up bars so that the answer is known by hand. The first one: the closes fall on bars 1, 2 and 3, so the decision is on the close of bar 3 (97). Under the default `conservative` policy a market order fills on the next bar's open, bar 4, at 97; the target is 4 % above the *decision* price (97 × 1.04 = 100.88), and bar 5 trades up to 102, so the trade ends at 100.88 with exit reason `Role::TakeProfit`. The three tests pass (`cargo test` in the scratch crate), and `cargo clippy --all-targets` has no warnings.

## Options

**Costs and fills.** `RunConfig::new(SimConfig::new(balance))` is a cash account with no fees and the conservative fill policy. Set `config.sim.costs`, `.policy`, `.leverage` and `.instrument` for the rest ([Configure fees, spread, slippage and margin](../70-trading/costs.md), [Choose how orders fill inside a bar](fill-policy.md)). `config.close_at_end = true` books an open trade at the last close; without it the open trade is left out of the metrics.

**Reports.** `nxt_backtest::to_json(&result)` is the canonical report and `to_html(&result)` a page ([Produce JSON and HTML reports](reports.md)).  The result is deterministic: running it twice gives the same trades (the third test checks it).

**Sweeps.** `Grid`, `run_range` and `run_parallel` run many parameter sets ([Sweep parameters](sweeps.md) is the command-line view).

**One bar at a time.** `Runner` has `begin_bar`, `context` and `end_bar`, so a host can decide each bar itself. `crates/nxt-sim-abi` uses it, and I take that to be how a strategy written in JavaScript is run ([Write a strategy in JavaScript](strategy-js.md)); I did not trace it.

## Pitfalls

- **The `nxt` program does not know your strategy.** `StrategyKind` is a closed list (`sma-cross`, `rsi-reversion`, `donchian`, `signals`), and `nxt-cli` and the wasm module use that list. To run `Streak` from a command line you write a `main` like the example, or add it to `StrategyKind` in the repository, which is a change of `crates/**`. I did not do that.
- **Decimal types.** `Fixed` has no operators. Use `checked_add`, `mul` and `div` with a `Rounding`; they return `Option`, and an overflow is a `BacktestError`.
- **Reading the future.** The context cannot show it, but an indicator you compute yourself from another source can. Keep to `ctx.bars()`.
- **A signal's bar and its fill.** What you decide on bar *i* fills from bar *i + 1* on (or at bar *i*'s close under `signal-close`). A target computed from the decision price, as here, is not the entry price.
- **Two kinds of bar.** The chart's `nxt_core::Bar` holds `f64` prices; the backtester's `SimBar` holds `Fixed` ones. `ctx.bar()` and `ctx.bars()` give `SimBar`, and `parse_bars` reads CSV into them.

## Related

- [Choose a built-in strategy](strategies.md)
- [Replay recorded signals against history](signal-list.md)
- [Write a strategy in JavaScript](strategy-js.md)
- [Run backtests from the command line](cli.md)
- [Produce JSON and HTML reports](reports.md)
