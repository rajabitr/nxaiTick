# Choose a built-in strategy

Run one of the three built-in strategies by name, set its parameters, and know exactly when it buys and sells.

## Example

<!-- example: examples/guides/strategy-builtin.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300);
  const chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  for (const [strategy, params] of [['sma-cross', { fast: 5, slow: 20 }], ['rsi-reversion', { length: 7, lower: 35, exit: 55 }], ['donchian', { entry: 20, exit: 10 }]]) {
    const { metrics, trades } = await sim.backtest({ strategy, params: { ...params, qty: 50 }, bars: history });
    console.log(strategy.padEnd(14), String(metrics.trades).padStart(3), 'trades, net', metrics.net_profit);
    if (strategy === 'donchian') chart.trading.setTrades(trades);
  }
</script>
```

The page runs the three strategies over the same 300 bars, each with 50 units and its own parameters, and prints:

```
sma-cross       21 trades, net 844.14929247
rsi-reversion   13 trades, net -524.61520064
donchian         2 trades, net 864.32210145
```

It draws the trades of the last one, `donchian`.

## Result

The chart shows the two Donchian trades. (The 300 bars are made-up data, so the numbers say nothing about the strategies.)

## Options

A strategy is a name and a set of numeric parameters: `sim.backtest({ strategy: 'sma-cross', params: { fast: 5, slow: 20, qty: 50 }, bars })`. A parameter you leave out has its default. A name that does not exist, or a parameter the strategy does not have, rejects the promise.

| Strategy | Parameters (default) | What it does |
|---|---|---|
| `sma-cross` | `fast` (10), `slow` (30), `qty` (1) | Always in the market once started. Two simple moving averages of the close. When the fast one crosses above the slow one and the account is not long, it buys at market `qty` plus the size of any short, so it ends long by `qty`. When the fast one crosses below and the account is not short, it does the same on the other side. The first order comes after both averages exist and have a previous value. |
| `rsi-reversion` | `length` (14), `lower` (30), `exit` (50), `qty` (1) | Long only. When the RSI of the close is below `lower`, it is flat and no order is working, it buys `qty` at market. When the RSI is above `exit`, it holds a position and no order is working, it closes the position at market. |
| `donchian` | `entry` (20), `exit` (10), `qty` (1) | A breakout with stop orders, replaced on every bar. When flat: a buy stop at the highest high and a sell stop at the lowest low of the last `entry` bars, in one one-cancels-other pair. In a position: a reduce-only stop at the opposite side of the last `exit` bars' channel (the lowest low for a long, the highest high for a short). |

Checks, each with a message that names the parameter: `fast`, `slow`, `length`, `entry` and `exit` are whole numbers from 1 to 1,000,000,000; `fast` is below `slow`; `lower` and `exit` of `rsi-reversion` are between 0 and 100; `qty` is above 0.

**In the report.** The strategy's name is written with underscores (`sma_cross`, `rsi_reversion`, `donchian_breakout`), and its parameters, including the defaults you did not set, appear under `strategy.params` as strings, in the order of the table.

**What the strategies use.** The indicators are the chart's own (the same engine as `chart.addIndicator`), so `sma-cross` with `fast: 5` sees the same averages as an SMA of length 5 on the chart. Orders are market orders (`sma-cross`, `rsi-reversion`) or stops (`donchian`), and they follow the fill policy ([Choose how orders fill inside a bar](fill-policy.md)).

**The signal list.** The command line has a fourth strategy, `signals`, that replays a CSV of recorded entries with their stops and targets ([Run backtests from the command line](cli.md)). The in-page simulator does not have it: its `strategy` is one of the three names or a function, and `sim.backtest({ strategy: 'signals' })` is refused with `unknown strategy "signals"`. To replay entries in a page, write a function ([Write a strategy in JavaScript](strategy-js.md)).

## Pitfalls

- **A quantity that is too large.** Every built-in strategy trades `qty` units. `sma-cross` reverses with `qty` plus the open size, so its largest order is twice `qty`. With a balance of 10000, 100 units at a price of 100 does nothing at leverage 1.
- **`rsi-reversion` and `exit`.** It is the RSI level above which the position is closed, not a number of bars. Choose it above `lower`; with `exit` at or below `lower`, a position can be closed on the bar after it opens.
- **`donchian` and few trades.** It places a stop order every bar and fills only on a breakout. On a range-bound series there may be few or none: two trades in 300 bars above.
- **Parameters as strings.** A decimal string is allowed (`{ qty: '0.5' }`) and is exact. Any other string is rejected with a message such as `parameter qty "abc" is not a number`.
- **The `host` name.** A function's report is named `host` unless you give `name`. Do not use it for built-in strategies.

## Related

- [Run a backtest in ten lines](first-backtest.md)
- [Write a strategy in JavaScript](strategy-js.md)
- [Sweep parameters](sweeps.md)
- [Read every metric and how it is computed](metrics.md)
