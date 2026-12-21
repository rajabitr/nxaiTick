# Produce JSON and HTML reports

Get a backtest as one exact JSON document to keep, diff and share, and as a single HTML page to read.

## Example

<!-- example: examples/guides/report.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const report = await sim.backtest({ strategy: 'sma-cross', params: { fast: 5, slow: 20, qty: 50 }, bars: history });
  console.log(Object.keys(report), report.format);
  console.log(report.config, report.data, report.summary);
  console.log(report.trades[0]);
  console.log(report.open_trade);                       // the trade still open at the end, or null
  console.log(report.equity.length, report.raw.length); // one equity value per bar; the exact JSON text
</script>
```

The page runs a backtest and prints the parts of the report object. The first line is the names of its fields and the format:

```
[ 'format', 'strategy', 'config', 'data', 'metrics', 'summary', 'trades', 'open_trade', 'equity' ] nxaitick-backtest/1
```

Then `config`, `data` and `summary`, the first trade, the open trade, and finally `300 12115`: 300 equity points and a JSON text of 12,115 characters. (The console prints the first line over several lines.)

## Result

Nothing on the chart. This guide is about the data.

## Options

**The report.** `sim.backtest` resolves with `JSON.parse` of the report text, plus the text itself as `report.raw`. `raw` is not enumerable, so it does not show in `Object.keys` or `JSON.stringify(report)`. It is the same bytes that `nxt backtest --json` writes for the same bars and settings: fields in a fixed order, no spaces, one line, a newline at the end. To keep a report, keep `raw`:

```js
const file = new Blob([report.raw], { type: 'application/json' }); // save it, upload it, hash it
```

**Numbers in the JSON.** A money value, a price or a quantity is a string with its exact decimals (`"75943.12"`). A ratio is a number in the shortest form that reads back the same, or `null` when it is not defined. Counts and times (milliseconds since 1970, UTC) are numbers.

**The fields.**

| Field | Holds |
|---|---|
| `format` | `"nxaitick-backtest/1"`. A reader checks it first. |
| `strategy` | `{ name, params }`. The names of built-in strategies are `sma_cross`, `rsi_reversion`, `donchian_breakout`; a function is `host` or the `name` you gave. `params` are strings. |
| `config` | The settings that were in force: `policy` (the general preset name), `initial_balance`, `leverage`, `maintenance_rate`, `maker_fee_rate`, `taker_fee_rate`, `fixed_fee`, `spread`, `slippage` (`"none"`, `"ticks:2"`, `"atr:0.1x14"`), `tick_size`, `qty_step`, `close_at_end` (`"yes"` or `"no"`), `periods_per_year`. |
| `data` | `bars` (the bars that ran), `first_time`, `last_time`, `interval_ms` (the spacing of the first two bars). |
| `metrics` | The 25 metrics of [Read every metric and how it is computed](metrics.md). |
| `summary` | `fills` (the number of fills, including the exits), `exposure_bars`, `balance` (the cash balance at the end, without the open position). |
| `trades` | The closed trades, in closing order (below). |
| `open_trade` | The trade still open at the end: `{ id, side, entry_qty, exit_qty, entry_bar, entry_time, entry_price, gross, fees }`. `null` when flat. |
| `equity` | The equity at the close of each bar: strings, as many as `data.bars`. |

**A trade.** `{ id, side, qty, entry_bar, entry_time, entry_price, exit_bar, exit_time, exit_price, bars_held, gross, fees, net, exit_reason, initial_stop, r_multiple }`. `side` is `'long'` or `'short'`. `entry_bar` and `exit_bar` are indexes in the bars that ran. `exit_reason` is `signal` (an order of the strategy), `stop_loss`, `take_profit`, `liquidation` or `end_of_data` (the position closed by `closeAtEnd`). `initial_stop` and `r_multiple` are `null` when the entry had no stop-loss.

**The same run, the same bytes.** Native and WebAssembly runs give identical JSON: the broker uses fixed-point integers, and the ratios are computed in a fixed order. So `report.raw` can be hashed and compared across machines, and kept in a repository as a regression test.

**The HTML report.** One self-contained page: a heading with the strategy, a table of metrics, the equity curve as an inline SVG (at most 1,200 points) and a table of the trades. No scripts and no other files, so it can be mailed or opened from a folder. The command line writes it:

```bash
nxt backtest --bars btc.csv --strategy sma-cross --json report.json --html report.html
```

The simulator in the page does not produce HTML. Build your own page from the report object, or run the same bars through `nxt` ([Run backtests from the command line](cli.md)).

**A sweep's JSON.** `nxt sweep --json` writes `{ "format": "nxaitick-sweep/1", "axes": [...], "rows": [...] }`: one row per grid point, with `index`, `params` and `metrics` ([Sweep parameters](sweeps.md)).

## Pitfalls

- **Adding strings.** `report.metrics.net_profit + 1` is `"1399.902699941"`. Convert with `Number(...)` first.
- **`JSON.stringify(report)` is not `report.raw`.** It has the same data but a different text (it has no `raw`, and the numbers may be written differently). Hash and save `raw`.
- **Equity has no starting point.** `equity[0]` is the equity at the first bar's close. The initial balance is `config.initial_balance`.
- **`trades` with an open position.** The open position is `open_trade`, not a trade. Use `closeAtEnd` for a complete list.
- **Comparing reports of different settings.** Compare `config` first. A different policy, fee or spread is a different experiment.
- **A very large report.** A million bars give an equity array of a million strings. Pass `range` to run a part, or keep only the metrics.

## Related

- [Read every metric and how it is computed](metrics.md)
- [See a backtest on the chart](visual.md)
- [Run backtests from the command line](cli.md)
- [Sweep parameters](sweeps.md)
