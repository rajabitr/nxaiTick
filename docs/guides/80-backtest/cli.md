# Run backtests from the command line

Run a backtest, a sweep, a comparison, an indicator or a pattern search on a CSV file of bars, and get the same numbers the page gets.

## Example

<!-- example: examples/guides/cli-backtest.sh -->
```bash
# Build once: cargo build --release -p nxt-cli   (the program is target/release/nxt)
nxt backtest --bars crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv --strategy sma-cross \
  --param fast=10 --param slow=30 --param qty=0.5 --balance 100000 \
  --json report.json --html report.html
```

The command reads 999 hourly bars of BTCUSDT, runs `sma-cross` with 0.5 BTC per trade from a balance of 100000, prints a summary and writes the JSON and the HTML report. The output:

```
strategy      sma_cross (fast=10 slow=30 qty=0.5)
data          999 bars, 2026-11-08 19:00 to 2026-12-20 09:00 UTC
policy        conservative
balance       100000 -> 110581.47451 (10.58 %)
trades        32 (13 won, 19 lost, 0 even)
net profit    10629.274308
fees          743.29549
profit factor 2.46
win rate      40.62 %
max drawdown  5367.189308 (5.09 %)
sharpe        4.70
sortino       7.25
exposure      96.00 %
liquidations  0
open trade    yes (left out of the trade metrics; use --close-at-end to close it)
wrote report.json
wrote report.html
```

## Result

Two files. `report.json` is the canonical report ([Produce JSON and HTML reports](reports.md)): the same bytes that `report.raw` holds when a page runs the same bars and settings through `sim.backtest`. `report.html` is one page with the metrics, the equity curve and the trades.

## Options

`nxt` is a Rust program with no dependencies besides the nxaiTick crates. It uses the same engines as the chart, so a run here matches a run in the page. Build it with `cargo build --release -p nxt-cli`.

**Bars.** Every command reads a CSV file with this header and one bar per line, times increasing. `time_ms` is the open time in milliseconds since 1970, and prices have at most 8 decimals:

```
time_ms,open,high,low,close,volume
1794164400000,75943.12,75943.13,75838,75929.03,112.56116
```

To write one from the bars of a page: `'time_ms,open,high,low,close,volume\n' + bars.map((b) => [b.time, b.open, b.high, b.low, b.close, b.volume ?? 0].join(',')).join('\n')`.

**Exit codes.**

| Code | Meaning |
|---|---|
| 0 | Done. For `compare`: the trades are equal. |
| 1 | `compare` found differences. |
| 2 | The command line is wrong: an unknown option, a missing value, a bad number, a parameter the strategy does not accept. |
| 3 | The work failed: a file cannot be read or written, the data is bad, or the broker refused the settings. |

An error is one line on standard error that starts with `nxt:`:

```
nxt: cannot read nope.csv: No such file or directory (os error 2)                 (exit 3)
nxt: nxt backtest: unknown option --bogus (see 'nxt backtest --help')              (exit 2)
nxt: parameter fast (30) must be below slow (10)                                   (exit 2)
nxt: the signals strategy needs --signals <csv>                                    (exit 2)
```

`nxt help`, `nxt help <command>`, `nxt <command> --help` and `nxt --version` give help and the version (`nxt 0.0.0`).

### backtest

`nxt backtest --bars FILE --strategy NAME [options]`. The strategies and their parameters are those of [Choose a built-in strategy](strategies.md), plus `signals`, which replays the file given with `--signals`. Set parameters with `--param name=value`, as many times as you need.

| Flag | Meaning | Default |
|---|---|---|
| `--policy` | `conservative`, `optimistic`, `path`, `next-open`, `signal-close` or `strict-trade-through` ([Choose how orders fill inside a bar](fill-policy.md)) | `conservative` |
| `--balance` | Starting balance | 10000 |
| `--leverage` | Leverage, 1 or more | 1 |
| `--maintenance` | Maintenance margin rate | 0 |
| `--fee` | Taker fee rate (0.0004 is 0.04 %) | 0.0004 |
| `--maker-fee` | Maker fee rate | the same as `--fee` |
| `--spread` | The full bid-ask spread in price units | 0 |
| `--slippage` | `none`, `ticks:N` or `atr:MULT:LEN` | `none` |
| `--tick-size`, `--qty-step` | Price and quantity grids | none |
| `--close-at-end` | Close an open position at the last close | off |
| `--json FILE`, `--html FILE` | Write the reports | none |
| `--signals FILE` | The signals for `--strategy signals` | none |

These are the fields of [Configure fees, spread, slippage and margin](../70-trading/costs.md), by their command-line names (`--fee` is `takerFee`). Bars are not cut by time: to run a part, cut the file.

An order that costs more than the balance is refused, so a strategy that trades one BTC at a price near 75000 does nothing with the default balance. The summary then says so:

```
trades        0 (0 won, 0 lost, 0 even)
...
note: no trades. An order that costs more than the balance is refused; check --balance against quantity times price.
```

**A signals file** is CSV with the header `time_ms,side,entry,entry_price,stop,target,qty,max_bars,expiry_bars`. It replays recorded entries: on the close of the signal's bar it places the entry (`market` or `limit` at `entry_price`) with its stop-loss and take-profit. One trade at a time: a signal that arrives while a position or an entry order is open is skipped; the skipped signals are counted on stderr, by reason. `max_bars` closes the position that many bars after the entry fill; `expiry_bars` cancels an entry that has not filled after that many bars.

### sweep

```bash
nxt sweep --bars crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv --strategy sma-cross \
  --grid fast=5:20:5 --grid slow=30,50,80 --param qty=0.5 --balance 100000 \
  --sort sharpe --top 5 --workers 4 --json sweep.json
```

```
12 points, sorted by Sharpe ratio, highest first; top 5:
rank  point       fast       slow  trades            net  return %  sharpe     pf     dd %
   1      0          5         30      40    11978.13391     11.98    5.31   2.58     4.99
   2      4         10         50      20   11202.452066     11.54    5.25   3.49     4.81
   3      3         10         30      32   10629.274308     10.58    4.70   2.46     5.09
   4      6         15         30      34     9562.52189      9.55    4.29   2.28     5.35
   5      7         15         50      20     8087.613604      8.45    3.90   2.27     5.13
wrote sweep.json
```

An axis is a list (`slow=30,50,80`) or a range `start:end:step` with the end included. `--sort` is `net` (default), `sharpe`, `pf` (profit factor) or `dd` (lowest drawdown first); `--top` is the number of rows printed (10). `--json` writes **every** row in grid order, whatever the sort and the number of workers. `--workers` defaults to one thread per core. The `point` column is the row's number in grid order ([Sweep parameters](sweeps.md)).

### compare

```bash
nxt compare --bars bars.csv --strategy signals --signals signals.csv \
  --expected trades.csv --policy next-open
```

Runs the signals and checks the trades against the trades of another engine, field by field. The expected file has the header `entry_time_ms,side,entry_price,exit_time_ms,exit_price,exit_reason`. Equal trades print `equal: 3 trades match` and exit with 0. A difference prints the first ten and exits with 1:

```
different: 3 trades run, 3 expected, 2 differences
  trade 1: entry_time: 3600000 != 7200000
  trade 2: entry_time: 14400000 != 18000000
```

(That is the repository's hand-computed fixture, `crates/nxt-backtest/tests/fixtures/hand-*.csv`, run under `signal-close` instead of `next-open`: the entries are at a different bar.)

### indicator

```bash
nxt indicator --bars crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv --name rsi --param length=14 --rows 3
```

```
time_ms,rsi
1797750000000,45.44229347461054
1797753600000,46.567482060275246
1797757200000,43.29924111838891
```

`--name` is one of `sma`, `ema`, `wma`, `vwap`, `bb`, `ichimoku`, `supertrend`, `psar`, `donchian`, `keltner`, `pivots`, `vp`, `volume`, `rsi`, `macd`, `stoch`, `atr`, `adx`, `cci`, `obv`, `mfi`, `willr`. Parameters are set with `--param`. Without `--csv` it prints the last `--rows` rows (10 by default); with `--csv FILE` it writes every row, with an empty cell for a value that is not defined yet, and prints `rsi: 999 rows, columns rsi; wrote FILE`. A name that does not exist is refused with the list of names and exit code 2.

### detect

```bash
nxt detect --bars crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv --sensitivity 0.9 --json found.json
```

Finds drawing candidates, the same as `chart.detect` ([Find patterns in the bars](../50-signals/detect.md)): `trend`, `channel`, `compression`, `swing` and `level` (all by default). `--sensitivity` goes from 0 to 1 (0.5 by default); higher finds more. `--kinds` takes a list, such as `--kinds trend,level`. It prints one line per candidate, best first, with its kind, label, score, number of pivots and the UTC time range:

```
6 candidates in 999 bars:
  # kind         label                score  pivots  from (UTC)       to (UTC)        
  1 swing        downswing             0.69       2  2026-11-08 20:00 2026-12-05 13:00
  2 compression  descending triangle   0.63       9  2026-12-04 13:00 2026-12-19 21:00
  3 level        support               0.48       9  2026-12-07 14:00 2026-12-20 09:00
  4 level        resistance            0.46      13  2026-12-06 12:00 2026-12-20 09:00
  5 level        support               0.42       7  2026-12-05 08:00 2026-12-20 09:00
  6 trend_line   resistance            0.39       6  2026-12-04 13:00 2026-12-19 21:00
```

`--json` writes `{ "format": …, "candidates": [{ kind, label, tool, score, log_scale, anchors, lines, pivots }] }`.

## Pitfalls

- **Strategy parameters in the wrong place.** `--fast 10` is an unknown option (exit code 2). Write `--param fast=10`.
- **No trades.** Almost always the order is bigger than the balance. See the note the summary prints.
- **An open trade.** The summary says `open trade yes (left out of the trade metrics; use --close-at-end to close it)`. Add `--close-at-end` for a complete list of trades.
- **Different results from a page.** The page and `nxt` must have the same bars, strategy, parameters and settings. Compare `config` in the two reports first. Under the same ones, the JSON is identical byte for byte.
- **Piping into `head`.** `nxt` writes to standard output and does not catch a closed pipe: `nxt detect … | head -3` ends with a "failed printing to stdout: Broken pipe" panic message on standard error. Write to a file with `--json` or `--csv` instead.

## Related

- [Run a backtest in ten lines](first-backtest.md)
- [Produce JSON and HTML reports](reports.md)
- [Sweep parameters](sweeps.md)
- [Choose how orders fill inside a bar](fill-policy.md)
- [Find patterns in the bars](../50-signals/detect.md)
