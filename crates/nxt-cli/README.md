# nxt

The `nxt` command line for nxaiTick. It runs backtests and parameter sweeps, computes indicators and
finds chart patterns, all on CSV files of bars. It uses the same engines as the chart, so results
match what the library gives. It has no dependencies besides the nxaiTick crates.

Build it with `cargo build --release -p nxt-cli`; the binary is `target/release/nxt`.

## Bars

Every command reads a CSV file with this header and one bar per line, times increasing:

```
time_ms,open,high,low,close,volume
1794164400000,75943.12,75943.13,75838,75929.03,112.56116
```

`time_ms` is the open time in milliseconds since 1970. Prices have at most 8 decimal places.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Done (for `compare`: the trades are equal) |
| 1 | `compare` found differences |
| 2 | The command line is wrong (unknown option, missing value, bad number) |
| 3 | The work failed: a file cannot be read or written, the data is bad, or the broker refused the settings |

Errors are one line on stderr that starts with `nxt:`.

## Strategies

`--strategy` takes one of these. Set a parameter with `--param name=value`; the defaults are shown.

| Strategy | Parameters |
|---|---|
| `sma-cross` | `fast=10 slow=30 qty=1`: always in the market; long when the fast average crosses above the slow one |
| `rsi-reversion` | `length=14 lower=30 exit=50 qty=1`: long only; buy below `lower`, sell above `exit` |
| `donchian` | `entry=20 exit=10 qty=1`: breakout with stop orders |
| `signals` | none; replays the file given with `--signals` |

A signals file is CSV with the header
`time_ms,side,entry,entry_price,stop,target,qty,max_bars,expiry_bars`.

## backtest

```
nxt backtest --bars btc.csv --strategy sma-cross --param fast=10 --param slow=30 --param qty=0.5 \
    --balance 100000 --json out.json --html out.html
```

Prints a summary and writes the reports you ask for. The JSON is the canonical report: the same
run always gives the same bytes. The HTML is one self-contained page.

Broker flags (shared with `sweep` and `compare`):

| Flag | Meaning | Default |
|---|---|---|
| `--policy` | `conservative`, `optimistic`, `path`, `next-open`, `signal-close`, `strict-trade-through` | `conservative` |
| `--balance` | Starting balance | 10000 |
| `--leverage` | Leverage, 1 or more | 1 |
| `--maintenance` | Maintenance margin rate | 0 |
| `--fee` | Taker fee rate (0.0004 is 0.04 %) | 0.0004 |
| `--maker-fee` | Maker fee rate | same as `--fee` |
| `--spread` | Full bid-ask spread in price units | 0 |
| `--slippage` | `none`, `ticks:N` or `atr:MULT:LEN` | `none` |
| `--tick-size`, `--qty-step` | Price and quantity grids | none |
| `--close-at-end` | Close an open position at the last close | off |

An order that costs more than the balance is refused, so a strategy that trades one BTC at a price
near 75000 does nothing with the default balance. When a run has no trades the summary says so.

Example output:

```
strategy      sma_cross (fast=10 slow=30 qty=0.5)
data          999 bars, 2026-11-08 19:00 to 2026-12-20 09:00 UTC
policy        conservative
balance       100000 -> 109669.268006 (9.67 %)
trades        33 (13 won, 20 lost, 0 even)
net profit    9669.268006
fees          752.606994
profit factor 2.23
win rate      39.39 %
max drawdown  5870.086688 (5.57 %)
sharpe        4.31
sortino       6.62
exposure      96.00 %
liquidations  0
open trade    none
```

(That run used `--fee 0.0004 --maker-fee 0.0002 --spread 0.01 --slippage atr:0.05:14 --tick-size 0.01
--qty-step 0.00001 --close-at-end`.)

## sweep

```
nxt sweep --bars btc.csv --strategy sma-cross --grid fast=5:20:5 --grid slow=30,50,80 \
    --param qty=0.5 --balance 100000 --sort sharpe --top 5 --workers 4 --json sweep.json
```

Runs every point of the grid and prints the best ones. An axis is a list (`slow=30,50,80`) or a
range `start:end:step` with the end included. `--sort` is `net` (default), `sharpe`, `pf` (profit
factor) or `dd` (lowest drawdown first). `--json` writes every row, in grid order, whatever the
sort and the number of workers. `--workers` defaults to one thread per core.

## compare

```
nxt compare --bars bars.csv --strategy signals --signals signals.csv \
    --expected trades.csv --policy next-open
```

Runs the signals and checks the trades against another engine's trades, field by field. Exit code 0
and `equal: N trades match` when they are equal; exit code 1 and the first ten differences
otherwise. The expected file has the header
`entry_time_ms,side,entry_price,exit_time_ms,exit_price,exit_reason`.

## indicator

```
nxt indicator --bars btc.csv --name rsi --param length=14 --csv rsi.csv
nxt indicator --bars btc.csv --name macd --rows 5
```

Computes a built-in indicator (`sma`, `ema`, `wma`, `vwap`, `bb`, `ichimoku`, `supertrend`, `psar`,
`donchian`, `keltner`, `pivots`, `vp`, `volume`, `rsi`, `macd`, `stoch`, `atr`, `adx`, `cci`, `obv`,
`mfi`, `willr`). With `--csv` it writes `time_ms` and one column per output; values that are not
defined yet are empty. Without it, it prints the last `--rows` rows (default 10).

## detect

```
nxt detect --bars btc.csv --kinds trend,level --sensitivity 0.7 --json found.json
```

Finds drawing candidates: `trend`, `channel`, `compression`, `swing`, `level` (default all). Higher
`--sensitivity` (0 to 1, default 0.5) finds more. Prints one line per candidate, best first; `--json`
writes the anchors, lines and pivots of each.

## Help

`nxt help`, `nxt help <command>`, `nxt <command> --help` and `nxt --version`.
