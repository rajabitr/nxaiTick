# Read every metric and how it is computed

Know what each number of a report means, down to the formula, so that you can check it or compute it yourself.

## Example

<!-- example: examples/guides/metrics.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const { metrics: m, trades } = await sim.backtest({ strategy: 'sma-cross', params: { fast: 5, slow: 20, qty: 50 }, bars: history });
  const net = trades.map((t) => Number(t.net)), sum = (a) => a.reduce((x, y) => x + y, 0);
  console.log('win rate      ', m.win_rate, net.filter((n) => n > 0).length / net.length);
  console.log('expectancy    ', m.expectancy, sum(net) / net.length);
  console.log('profit factor ', m.profit_factor, sum(net.filter((n) => n > 0)) / -sum(net.filter((n) => n < 0)));
  console.log(m); // every metric of the report
</script>
```

The page runs a backtest, then computes the win rate, the expectancy and the profit factor from the trades of the report, and logs them beside the report's own values:

```
win rate       0.38095238095238093 0.38095238095238093
expectancy     40.19758536 40.19758535571428
profit factor  7.81670185795416 7.816701857954159
```

The values match (the expectancy of the report is rounded to 8 decimals, the profit factor differs in the last digit because JavaScript adds in a different order). `console.log(m)` prints all of `report.metrics`.

## Result

Twenty-five metrics, listed below. Money values are strings with exact decimals; ratios and percentages are numbers, or `null` when they are not defined.

## Options

There are no options: the metrics follow from the trades and the equity curve. These are the words used.

- A **trade** is a position's life from flat to flat, or from one side to the other. A fill that turns a long into a short closes one trade and opens the next; its fee is split between them in proportion to quantity. Only **closed** trades count. A trade that is still open at the end is `report.open_trade`, and it is not in any trade metric (use `closeAtEnd` to close it).
- A trade **wins** when its net result, after fees, is above 0; **loses** when it is below 0; and is **break-even** at exactly 0.
- The **equity curve** has one point per bar: the cash balance plus the open position's result at that bar's close. It starts from the initial balance (that first point is not in `report.equity`, but every ratio below uses it).

| Metric | Type | Definition |
|---|---|---|
| `initial_balance` | money | The starting balance. |
| `final_equity` | money | The equity at the last close. It includes an open position, marked to the last close. |
| `return_pct` | number | `(final_equity − initial_balance) ÷ initial_balance × 100`. |
| `trades` | number | Closed trades. |
| `wins`, `losses`, `breakeven` | number | Closed trades with a net result above, below and at 0. |
| `net_profit` | money | The sum of the net results of closed trades. |
| `gross_profit` | money | The sum of the net results of winning trades. |
| `gross_loss` | money | Minus the sum of the net results of losing trades: a positive number. |
| `fees` | money | All fees paid, including those of an open trade. |
| `win_rate` | number or `null` | `wins ÷ trades`, between 0 and 1. `null` with no trades. |
| `profit_factor` | number or `null` | `gross_profit ÷ gross_loss`. `null` when there is no loss. |
| `avg_win` | money or `null` | `gross_profit ÷ wins`, rounded half to even. `null` with no win. |
| `avg_loss` | money or `null` | `gross_loss ÷ losses`, a positive number. `null` with no loss. |
| `expectancy` | money or `null` | `net_profit ÷ trades`, rounded half to even. The average result of a trade. |
| `max_drawdown` | money | The largest fall of equity from its running peak, over the curve that starts at `initial_balance`. |
| `max_drawdown_pct` | number | The largest `(peak − equity) ÷ peak × 100` over the same curve. A percentage (2.77 is 2.77 %). |
| `max_drawdown_bars` | number | The most bars the equity spent below a previous peak. A bar at or above the peak ends the stretch. |
| `sharpe` | number or `null` | `mean(r) ÷ sd(r) × √periods_per_year`. |
| `sortino` | number or `null` | `mean(r) ÷ dd × √periods_per_year`. |
| `exposure` | number or `null` | The bars that ended with a position, divided by the bars. Between 0 and 1. |
| `longest_losing_streak` | number | The most losing trades in a row, in the order the trades closed. A break-even trade ends a streak. |
| `longest_winning_streak` | number | The same for winning trades. |
| `liquidations` | number | How many times the position was liquidated ([Configure fees, spread, slippage and margin](../70-trading/costs.md)). |

**The ratios.** `r` is the list of per-bar simple returns of the equity curve: `r[0] = equity[0] ÷ initial_balance − 1`, `r[i] = equity[i] ÷ equity[i − 1] − 1`, for every bar, so there are as many returns as bars. The risk-free rate is 0.

- `mean(r)` is the sum divided by the number of bars.
- `sd(r)` is the **sample** deviation: the square root of the sum of squared differences from the mean, divided by `n − 1`.
- `dd` is the downside deviation: the square root of the sum of `min(r, 0)²`, divided by `n` (not `n − 1`, and not around the mean).
- `periods_per_year` is `config.periods_per_year` of the report: your `periodsPerYear`, or 365 days in milliseconds divided by the spacing of the first two bars, at least 1 (hourly bars give 8760, daily bars 365). Set it yourself for markets that do not trade every day.

`sharpe` and `sortino` are `null` with fewer than two bars, when the deviation is 0 (for `sortino`: when no bar fell), or when the equity before some bar is 0 or less.

**Why the arithmetic can be trusted.** Money is fixed point with 8 decimals and every sum is exact. The ratios are computed in `f64` from those values, in a fixed order, with a square root that does not depend on the platform, so the same run gives the same JSON, byte for byte, in the browser and in the command line.

A second page checks the harder ones, `sharpe`, `sortino`, `max_drawdown`, `max_drawdown_pct`, `max_drawdown_bars` and `return_pct`, by computing them again from `report.equity`:

<!-- example: examples/guides/metrics-check.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const { metrics: m, trades, equity, config } = await sim.backtest({ strategy: 'sma-cross', params: { fast: 5, slow: 20, qty: 50 }, bars: history });
  const sum = (a) => a.reduce((x, y) => x + y, 0), curve = equity.map(Number), start = Number(m.initial_balance);
  // One return per bar, from the curve that starts at the initial balance.
  const r = curve.map((e, i) => e / (i ? curve[i - 1] : start) - 1), mean = sum(r) / r.length;
  const sd = Math.sqrt(sum(r.map((x) => (x - mean) ** 2)) / (r.length - 1));          // sample deviation
  const down = Math.sqrt(sum(r.map((x) => Math.min(x, 0) ** 2)) / r.length);            // downside deviation
  const scale = Math.sqrt(config.periods_per_year);
  let peak = start, fall = 0, pct = 0, since = 0, bars_below = 0;
  curve.forEach((e, i) => {
    if (e >= peak) { peak = e; since = i + 1; return; }
    fall = Math.max(fall, peak - e); pct = Math.max(pct, ((peak - e) / peak) * 100); bars_below = Math.max(bars_below, i + 1 - since);
  });
  console.log('sharpe', m.sharpe, (mean / sd) * scale);
  console.log('sortino', m.sortino, (mean / down) * scale);
  console.log('max_drawdown', m.max_drawdown, fall, 'pct', m.max_drawdown_pct, pct, 'bars', m.max_drawdown_bars, bars_below);
  console.log('return_pct', m.return_pct, ((curve.at(-1) - start) / start) * 100);
  console.log('trades', trades.length, m.trades, 'fees', m.fees);
</script>
```

The console shows each metric of the report next to the value the page computed:

```
sharpe 5.356327422124967 5.356327422124967
sortino 8.06202213710573 8.06202213710573
max_drawdown 304.7670128 304.76701279999907 pct 2.769731106417431 2.7697311064174226 bars 40 40
return_pct 14.019562282799999 14.019562282799997
trades 21 21 fees 85.73447572
```

The money and ratios agree up to the last digits of floating-point addition.

**Per trade.** Each trade in `report.trades` has its own numbers: `gross` (the result before fees), `fees`, `net` (gross minus fees), `bars_held`, and `r_multiple`: `net ÷ (|entry_price − initial_stop| × qty)` when the entry carried a stop-loss, otherwise `null`.

## Pitfalls

- **`net_profit` against `final_equity`.** In the page above, `net_profit` is 844.15 and `final_equity` is 11401.96, a gain of 1401.96. The difference is the open trade, marked to the last close and not yet in the trade metrics. With `closeAtEnd: true` and no open position the two agree: `final_equity = initial_balance + net_profit`.
- **A win rate of 0.38 is not 38 %.** It is a fraction. The command line prints a percentage; the report has the fraction. `max_drawdown_pct` and `return_pct` are percentages.
- **Averages that look wrong.** `avg_loss` is positive. `expectancy` is the average of all trades, not the average win times the win rate.
- **A Sharpe ratio of 5.** It is annualized from per-bar returns of a made-up series, with a risk-free rate of 0. Few real strategies have one. Check `periods_per_year`: for bars that are not hourly it must be right, or the ratio is off by a square root.
- **Profit factor `null`.** No losing trade, so the ratio is undefined. It is `null` in the report and `n/a` in the command line.
- **`exposure` with `closeAtEnd`.** The last bar counts as exposed or not by the position at its close, before `closeAtEnd` acts on it.

## Related

- [Run a backtest in ten lines](first-backtest.md)
- [Produce JSON and HTML reports](reports.md)
- [Configure fees, spread, slippage and margin](../70-trading/costs.md)
- [Sweep parameters](sweeps.md)
