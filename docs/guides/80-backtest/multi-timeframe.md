# Use several timeframes and symbols

Say plainly what a backtest can use of other timeframes and symbols today, and how to get a higher timeframe inside a strategy by building it yourself.

## Example

<!-- example: examples/guides/multi-timeframe.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const filtered = ({ state, time, close, position }) => {
    const four = (state.four ??= []); if ((time + 3_600_000) % 14_400_000 === 0) four.push(close); // the last hour of a 4-hour bar completes it
    const up = four.length >= 5 && close > four.slice(-5).reduce((a, v) => a + v, 0) / 5;
    return up === position.qty > 0 ? [] : [up ? { action: 'place', side: 'buy', qty: 50 } : { action: 'close' }];
  };
  const report = await sim.backtest({ strategy: filtered, name: 'trend-filter', bars: history, config: { closeAtEnd: true } });
  chart.trading.setTrades(report.trades); console.log(report.metrics.trades, report.metrics.net_profit);
</script>
```

The strategy runs on 300 hourly bars. It builds 4-hour bars from them, as they complete, and keeps their closes in `state`. It is long when the hourly close is above the average of the last five 4-hour closes, and flat otherwise. The page prints `45 534.97312451`: 45 trades and a net result of 534.97.

## Result

The chart shows 45 trades, entered and left as the hourly close crosses the 4-hour average.

## What is supported

| You want | Supported? |
|---|---|
| A strategy that sees one series of bars at one interval | Yes. This is every backtest. |
| A strategy that asks the engine for a higher interval of the same symbol | **No.** There is no such call: a built-in strategy and a function see the bars you gave, at their interval, and nothing else. |
| A function that builds a higher interval from the bars it is given | Yes, as in the example, in `ctx.state`. |
| Several symbols in one run, or an account that holds several positions | **No.** A run has one set of bars, and the simulator has one netted position (version 0). |
| The same strategy over several symbols | Yes: one `sim.backtest` per symbol, in a loop, and compare the reports. |
| Running the same strategy on several intervals | Yes: one run per interval, on bars you resampled yourself. The chart's resampling ([Switch and resample timeframes](../10-data/timeframes.md)) is for display; the simulator takes the bars you pass it. |

Multi-timeframe strategies were planned for this milestone and are not in it. If you need the engine's own indicators on a higher timeframe, the built-in strategies cannot take them either: their indicators are computed on the one series they run on.

## Options

**Building a higher timeframe.** The strategy sees the hourly bars one at a time, the bar's `time` being its open. A 4-hour bar that starts at a multiple of 4 hours is complete when its last hourly bar closes, that is, when `(time + 1 hour) % 4 hours === 0`. Push the close of that bar into `state`, and use the list only. The 4-hour bar in progress is never used, so the strategy cannot see a bar that has not closed. This is the rule that keeps a multi-timeframe backtest honest: a higher bar enters the strategy at the moment it would have closed live, not before.

- The example assumes bars with no gaps, and 4-hour bars that start at 00:00, 04:00, … UTC, which is how most exchanges cut them. If your bars have holes, or your higher bars start at another hour, count by time (`Math.floor(time / interval)`) and keep the last close of each bucket.
- To keep all four prices of a higher bar, keep `open` of the first hour, the maximum `high`, the minimum `low` and `close` of the last, in `state`.
- A higher interval needs many hours of history. The example waits for five 4-hour closes, that is, 20 hours, before it does anything.
- The example's last line of the function compares what it wants (`up`) with what it holds (`position.qty > 0`). If they agree it returns an empty list; if not, it buys or closes.

**Many symbols.** One run is one symbol:

```js
const reports = {};
for (const [symbol, bars] of Object.entries(barsBySymbol)) {
  reports[symbol] = await sim.backtest({ strategy: 'sma-cross', params: { qty: 1 }, bars });
}
```

Compare `reports[symbol].metrics`. The runs are independent: each has the full balance, and nothing is shared. A portfolio, with one balance across symbols, is not supported.

## Pitfalls

- **Peeking.** Using the higher bar that contains the current hour, before it closes, sees the future. Push the higher close only when its last lower bar has closed.
- **Time zones.** The bucket rule uses UTC times in milliseconds. A 4-hour bar cut at another offset needs the offset in the formula.
- **Expecting `ctx` to have `ctx.bars`.** It does not. Keep what you need in `state`.
- **Different start times.** If two runs begin at different bars, `index` differs. Use `time`, not `index`, to line them up.

## Related

- [Write a strategy in JavaScript](strategy-js.md)
- [Switch and resample timeframes](../10-data/timeframes.md)
- [Run a backtest in ten lines](first-backtest.md)
- [Sweep parameters](sweeps.md)
