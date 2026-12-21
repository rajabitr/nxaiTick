# Run a backtest in ten lines

Run a built-in strategy over the bars of a chart and put its trades on the chart.

## Example

<!-- example: examples/guides/first-backtest.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300);
  const chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const report = await sim.backtest({
    strategy: 'sma-cross', params: { fast: 5, slow: 20, qty: 50 }, bars: history, config: { closeAtEnd: true },
  });
  const { trades, net_profit, win_rate, max_drawdown } = report.metrics;
  console.log({ trades, net_profit, win_rate, max_drawdown });
  chart.trading.setTrades(report.trades);
</script>
```

The page creates a chart and a simulator, runs the moving-average crossover (`sma-cross`) over the 300 bars of the chart, closes the position it still holds at the last close, and logs four of the metrics:

```
{
  trades: 22,
  net_profit: '1399.90269994',
  win_rate: 0.4090909090909091,
  max_drawdown: '304.7670128'
}
```

It then draws the 22 trades on the chart.

## Result

Candles with a pair of triangles for each trade: one at the entry, one at the exit, joined by a dashed line, in the profit color for a trade that won and the loss color for one that lost. Money values in a report (`net_profit`, `max_drawdown`) are strings with their exact decimals; ratios (`win_rate`) are numbers.

## Options

`sim.backtest(options)` returns a promise of a report ([Produce JSON and HTML reports](reports.md)). It runs on an engine of its own, so it never disturbs the paper broker of the same simulator ([Trade on a simulated account](../70-trading/paper-broker.md)).

| Option | Type | Default | Meaning |
|---|---|---|---|
| `strategy` | a name, or a function | none | `'sma-cross'`, `'rsi-reversion'` or `'donchian'` ([Choose a built-in strategy](strategies.md)), or a function ([Write a strategy in JavaScript](strategy-js.md)). |
| `params` | object | none | The strategy's parameters. Numbers for a built-in strategy (a decimal string is exact). |
| `name` | string | `'host'` | The strategy's name in the report, for a function. |
| `bars` | bars | none | An array of `{ time, open, high, low, close, volume }`, or columns, the same as `chart.setData`. Times are milliseconds and strictly increase. |
| `range` | `{ from, to }` | all the bars | Run only the bars with `from ≤ time ≤ to`, both ends included. |
| `config` | object | the defaults | The account, costs and fill rules ([Configure fees, spread, slippage and margin](../70-trading/costs.md)), plus the two below. |
| `config.closeAtEnd` | boolean | `false` | Close an open position at the last close, so that its trade counts. |
| `config.periodsPerYear` | whole number | the year divided by the spacing of the first two bars | The number of bars in a year, for the Sharpe and Sortino ratios. Hourly bars: 8760. |
| `onProgress` | function | none | Called with `{ requestId, done, total }`. A built-in strategy reports every 4096 bars, and at the end. The same events go to `sim.on('progress')`. |

**How it decides.** The strategy decides after a bar closes. It sees that bar and the bars before it, never a later one. The orders it places fill from the next bar on (see [Choose how orders fill inside a bar](fill-policy.md)). So a run is not "buy at the signal's close" unless the fill policy says so.

**Where it runs.** A built-in strategy runs in a Web Worker, so the page stays responsive. A function runs in the page, because it is your code. Under Node, and when `workers` is 0, everything runs in the page.

**Errors.** The promise rejects with the engine's message: `unknown strategy "bogus"; use sma-cross, rsi-reversion, donchian or host`, `parameter fast (30) must be below slow (10)`, `unknown parameter "foo"; this strategy has fast, slow, qty`, or a message about the settings. A built-in strategy named `signals` exists in the command line only.

## Events

`progress`, as above. The chart emits nothing: a backtest does not touch it until you call `chart.trading.setTrades(report.trades)`.

## Pitfalls

- **A run with no trades.** The order was bigger than the account. An order that costs more than the balance is refused when it would fill, so with a balance of 10000 and a price near 100, `qty: 200` trades nothing. Check `qty × price ÷ leverage` against `balance`.
- **Trades missing at the end.** The position still open at the last bar is not a trade yet: it is `report.open_trade`, and it is left out of `net_profit` and the win rate. Use `closeAtEnd: true`, or read `open_trade`.
- **Metrics that do not agree with the final equity.** `net_profit` sums closed trades. `final_equity` includes the open position at the last close. They differ by the open trade's result, and by nothing when `closeAtEnd` is on and the broker is flat ([Read every metric and how it is computed](metrics.md)).
- **Numbers as strings.** `net_profit`, `final_equity` and every other money value is a string. Wrap it in `Number(...)` to calculate, or keep it as is to print the exact value.
- **Bars out of order.** Times must strictly increase. A bar with `low` above `open` is refused with `bad payload`.

## Related

- [Choose a built-in strategy](strategies.md)
- [Write a strategy in JavaScript](strategy-js.md)
- [Read every metric and how it is computed](metrics.md)
- [See a backtest on the chart](visual.md)
- [Run backtests from the command line](cli.md)
