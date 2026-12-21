# Replay recorded signals against history

Take the entries your system wrote down (time, side, stop, target) and see what they would have made on the bars: the `signals` strategy of the backtester replays a CSV file of them.

## Example

<!-- example: examples/guides/signal-list.sh -->
```bash
# Build once: cargo build --release -p nxt-cli   (the program is target/release/nxt)
nxt backtest --bars crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv \
  --strategy signals --signals examples/guides/signals.csv \
  --balance 100000 --close-at-end --json signals.json
```

The command reads the 999 hourly BTCUSDT bars of the repository's test data and the four signals below, with a balance of 100000, and writes the report to `signals.json`. I built `nxt` with `cargo build --release -p nxt-cli` and ran it from the repository root. The output:

```
strategy      signals (signals=4)
data          999 bars, 2026-11-08 19:00 to 2026-12-20 09:00 UTC
policy        conservative
balance       100000 -> 102079.868592 (2.08 %)
trades        2 (2 won, 0 lost, 0 even)
net profit    2079.868592
fees          51.651408
profit factor n/a
win rate      100.00 %
max drawdown  817.075 (0.80 %)
sharpe        4.70
sortino       12.98
exposure      2.80 %
liquidations  0
open trade    none
wrote signals.json
```

Four signals gave two trades. Why, signal by signal, is under Result.

## The signals file

<!-- example: examples/guides/signals.csv -->
```csv
time_ms,side,entry,entry_price,stop,target,qty,max_bars,expiry_bars
1794524400000,sell,market,,72500,69000,0.5,,
1794884400000,buy,limit,64000,62500,67000,0.5,,5
1795244400000,buy,market,,55000,62000,0.5,24,
1795248000000,sell,market,,,,0.5,,
```

One signal per line, with this header. Numbers are plain decimals with up to 8 decimal places. An empty field means none.

| Column | Meaning |
|---|---|
| `time_ms` | The **open time of the bar on whose close the signal was decided**, in milliseconds since 1970. It must be the open time of a bar of the data. |
| `side` | `buy` (long) or `sell` (short). |
| `entry` | `market`, `limit` or `stop`. |
| `entry_price` | The price of a `limit` or `stop` entry. Required for those two, ignored for `market`. |
| `stop`, `target` | Stop-loss and take-profit prices. Both are optional. They are placed with the entry. |
| `qty` | The quantity. |
| `max_bars` | Close the position at the close of the bar this many bars after the entry filled. |
| `expiry_bars` | Cancel a `limit` or `stop` entry that has not filled after this many bars. |

The file is sorted by `time_ms` when it is read. A bad line stops the run with the line number and exit code 3: a `limit` without a price gives `nxt: bad.csv: line 3: limit and stop need entry_price`.

## Result

What each of the four signals did, read from `signals.json` and the bars:

| Signal | What happened |
|---|---|
| `sell market`, bar 100 | Entered at 71460 on bar 101 (the open that follows the signal's close) and hit its target at 69000 on bar 104: net 1201.908. |
| `buy limit 64000`, bar 200, `expiry_bars` 5 | **Never filled.** The price did not trade down to 64000 in the five bars after it (their lows are 64303 and above), so the entry was cancelled. No trade. |
| `buy market`, bar 300, `max_bars` 24 | Entered at 57997 on bar 301 and was closed by the 24-bar limit on bar 326 at 59800.04: net 877.960592 (exit reason `signal`). |
| `sell market`, bar 301 | **Skipped**: the buy of bar 300 was open. |

How it works, from `crates/nxt-backtest/src/strategies.rs`:

- A signal is acted on at the close of its bar: the entry order is placed then, with its stop and target attached. When it fills depends on the fill policy ([Choose how orders fill inside a bar](fill-policy.md)): a market order fills at the next open under `conservative` and at that close under `signal-close`.
- **One trade at a time.** A signal that arrives while a position is open or an entry order is working is skipped. A signal whose `time_ms` is not the open time of a bar is skipped too (I tried one a millisecond off a bar's open: no trade). `nxt` counts them and says so on stderr, after the run, for example `nxt: 4 of 5 signals skipped: 1 at a time with no bar, 1 while a trade or entry order was open, 2 after the last bar` (a signal after the last bar is never reached). Nothing is printed when none were skipped, and stdout is the same either way. A host that uses `SignalList` directly reads the counts from `Strategy::skipped_signals()`.
- `max_bars` counts bars from the **fill**, not from the signal.

To see how much the order of fills matters, run it again with another policy. With `--policy signal-close` the same file ends at 101764.984596 (2 trades, 2 won), not 102079.868592.

To see what `expiry_bars` did, I made the second signal wait for 300 bars instead of 5 (a copy of the file in a scratch folder). The limit order then filled later, the trade lost, and the run ended at 101304.568592 with 3 trades (2 won, 1 lost).

## Compare with the trades of another engine

`nxt compare` takes the same arguments plus `--expected trades.csv` and exits with 0 when the trades are the same as the expected ones, 1 when not. It is how the repository checks the backtester against other engines on the same bars and signals. See [Run backtests from the command line](cli.md).

## From signals the page shows

The chart's own signals ([Detect patterns and signals](../50-signals/detect.md)) are objects of the page, not this CSV. To replay them, write one line per signal: `time_ms` is the signal's bar time, `side` from its direction, and the stop and target from its levels ([Show entry, stop-loss and take-profit levels](../50-signals/levels.md)). I did not build that conversion; it is a few lines of JavaScript that join the lines with commas, like the one for bars in the command-line guide.

## Pitfalls

- **A signal time that is not a bar's open time.** It is skipped, with no message. Use the `time` of the bar the signal was decided on.
- **Reading `time_ms` as the entry time.** It is the bar of the *decision*. The entry is on the next bar.
- **Overlapping signals.** Only one trade runs at a time, so a dense list gives fewer trades than lines.
- **A quantity that costs more than the balance.** The order is refused and nothing trades ([cli.md](cli.md) shows the note).

## Related

- [Run backtests from the command line](cli.md)
- [Choose a built-in strategy](strategies.md)
- [Choose how orders fill inside a bar](fill-policy.md)
- [Write a strategy in Rust](strategy-rust.md)
- [Write a strategy in JavaScript](strategy-js.md)
