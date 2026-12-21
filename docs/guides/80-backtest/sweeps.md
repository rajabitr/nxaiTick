# Sweep parameters

Run one strategy over every point of a grid of parameters and read the metrics of each run side by side.

## Example

<!-- example: examples/guides/sweep.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const rows = await sim.sweep({ fast: [5, 10], slow: [20, 30, 40] }, { strategy: 'sma-cross', params: { qty: 50 }, bars: history });
  for (const row of rows) console.log(row.index, row.params, row.metrics.trades, row.metrics.net_profit);
  const best = rows.reduce((a, b) => (Number(b.metrics.net_profit) > Number(a.metrics.net_profit) ? b : a));
  chart.trading.setTrades(best.report.trades);
</script>
```

The page runs `sma-cross` for every pair of two values of `fast` and three of `slow`: six backtests. It logs one line for each (the number of the point, its parameters, its trades and its net profit) and draws the trades of the best one:

```
0 { fast: 5, slow: 20 } 21 844.14929247
1 { fast: 5, slow: 30 } 9 897.5712024
2 { fast: 5, slow: 40 } 7 906.42654185
3 { fast: 10, slow: 20 } 21 860.87609189
4 { fast: 10, slow: 30 } 9 892.25181952
5 { fast: 10, slow: 40 } 5 874.31690021
```

## Result

The chart shows the seven trades of `{ fast: 5, slow: 40 }`, the row with the highest net profit.

## Options

`sim.sweep(grid, options)` returns a promise of a list of rows.

| Argument | Meaning |
|---|---|
| `grid` | An object: the name of a parameter and the list of its values (`{ fast: [5, 10], slow: [20, 30, 40] }`). The values are numbers or decimal strings. |
| `options` | The options of `sim.backtest` ([Run a backtest in ten lines](first-backtest.md)): `strategy`, `params`, `bars`, `range`, `config`, `name`, `onProgress`. `params` holds the parameters that stay fixed; a parameter on an axis overrides the same one in `params`. Plus `workers`. |
| `options.workers` | The most workers to use for this sweep. Default: the simulator's own (`createSim({ workers })`). |

**A row.** `{ index, params, metrics, report }`:

| Field | Meaning |
|---|---|
| `index` | The number of the point, from 0. |
| `params` | The values of the axes at this point, in the order of the grid's keys. |
| `metrics` | The same object as `report.metrics` ([Read every metric and how it is computed](metrics.md)). |
| `report` | The whole report of that run ([Produce JSON and HTML reports](reports.md)), trades and equity included. |

**The order of the rows.** The rows come back **in grid order**, whatever the number of workers and whichever run finished first. The point's number is counted like an odometer: **the last axis changes fastest**. With `{ fast: [5, 10], slow: [20, 30, 40] }` the points are (5, 20), (5, 30), (5, 40), (10, 20), (10, 30), (10, 40), numbered 0 to 5, as above. The number of rows is the product of the lengths of the lists. An empty grid `{}` is one run with `params` alone; a list with no value gives no rows. The command line writes its rows in the same order.

**Workers.** A page runs the built-in strategies of a sweep on Web Workers: up to four by default, one fewer than the number of cores (`createSim({ workers })` or `options.workers` change that; 0 runs them in the page, one after another). Each worker takes the next point as it finishes the last one, so a sweep of 100 points on 4 workers keeps all 4 busy. A **function** strategy runs in the page, so its points run one after another and `workers` does nothing. Under Node there are no Web Workers, and everything runs in the same thread.

**The best row.** The sweep does not rank. You pick the metric: `rows.reduce(...)` as in the example, or `rows.sort((a, b) => b.metrics.sharpe - a.metrics.sharpe)`. Remember that `metrics.net_profit` is a string, and that `sharpe` can be `null`.

**Progress.** Each run of the sweep reports through `onProgress` and `sim.on('progress')`, with its own `requestId`.

**The command line.** `nxt sweep` takes a range as well as a list: `--grid fast=5:20:5` is 5, 10, 15, 20 (the end is included), `--grid slow=30,50,80` is a list. It prints the best rows, sorted by `--sort` (`net`, `sharpe`, `pf` or `dd`), and `--json` writes every row, in grid order ([Run backtests from the command line](cli.md)). Its JSON rows give `params` as a list of values in the order of `axes`, and `metrics`; it has no equity and no trades.

## Pitfalls

- **One bad point stops the sweep.** `{ fast: [5, 30], slow: [20] }` makes the point (30, 20), which is refused (`parameter fast (30) must be below slow (20)`), and the whole call rejects. Keep the grid inside what the strategy accepts.
- **Memory.** Each row keeps its full report, equity curve included. A grid of 10,000 points over 100,000 bars holds a billion equity values. Keep only what you need and drop `row.report` as you go, or use the command line, which keeps the metrics.
- **Picking the best of many.** The best row of a large grid is partly luck. A result that exists at one point and not at its neighbors is noise. Look at a table of neighbors, or test the winner on bars the sweep did not see (`range`).
- **Strings and numbers.** `row.params` gives back the values you put in the grid. `row.report.strategy.params` has them as strings.
- **Sorting `null`.** A metric such as `sharpe` is `null` for a run with no trades. `b.metrics.sharpe - a.metrics.sharpe` is then `NaN` and the sort is unreliable. Filter first.

## Related

- [Run a backtest in ten lines](first-backtest.md)
- [Choose a built-in strategy](strategies.md)
- [Read every metric and how it is computed](metrics.md)
- [Run backtests from the command line](cli.md)
