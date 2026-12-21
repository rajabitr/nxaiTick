# See a backtest on the chart

Draw a finished backtest on the chart: a pair of triangles for every trade, the equity curve in a pane of its own, and a replay that opens at any trade.

## Example

<!-- example: examples/guides/visual-backtest.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart, registerIndicator } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const report = await sim.backtest({ strategy: 'sma-cross', params: { fast: 5, slow: 20, qty: 50 }, bars: history, config: { closeAtEnd: true } });
  const equity = new Map(report.equity.map((value, i) => [history[i].time, Number(value)]));
  registerIndicator({ name: 'equity', title: 'Equity', plots: [{ name: 'equity', color: '#eab308' }], compute: (shown) => [shown.map((bar) => equity.get(bar.time) ?? NaN)] });
  chart.addIndicator('equity');                    // a pane of its own, under the price
  chart.trading.setTrades(report.trades);          // triangles at every entry and exit
  chart.on('trade:click', ({ index }) => console.log(report.trades[index]));
</script>
```

The page runs a backtest over the bars of the chart. It then makes an indicator named `equity` whose values are the equity of the report, puts it in a pane under the price, and draws the trades. When the user presses a trade's entry triangle, the page logs that trade.

## Result

The candles with, for each trade, an up triangle (a buy) or a down triangle (a sell) at its entry, another triangle at its exit pointing the other way, and a dashed line between them. A trade that won is joined in the profit color, one that lost in the loss color. Under the price, a pane called `Equity` with a yellow line that follows the equity at each bar.

## Options

**The trades.** `chart.trading.setTrades(report.trades)` takes the trades of a report as they are: it reads `entry_time`, `entry_price`, `exit_time`, `exit_price`, `side` and `net`, and colors the exit by the sign of `net`. Each trade is labelled `#` and its `id`. See [Show and drag order and position lines](../70-trading/order-lines.md) for what the chart draws and for the colors (`chart.setStyle({ buy, sell, profit, loss })`).

- `{ append: true }` adds to the trades already drawn, for example the trades of a second run.
- The trade that was still open at the end is not in `report.trades`. To draw it, convert it: `{ entryTime: open.entry_time, entryPrice: Number(open.entry_price), side: open.side }` with `open = report.open_trade`. A trade with no exit is drawn with only its entry triangle.
- At most 100,000 trades.
- The index in `trade:click` is the position in the list you sent, so `report.trades[index]` is the trade, as long as you sent the report's trades first and without `append`.

**The equity pane.** The chart has no equity series, but an indicator can be any function of the bars, so register one that looks the equity up by time:

```js
const equity = new Map(report.equity.map((value, i) => [bars[i].time, Number(value)]));
registerIndicator({ name: 'equity', title: 'Equity', plots: [{ name: 'equity', color: '#eab308' }],
  compute: (shown) => [shown.map((bar) => equity.get(bar.time) ?? NaN)] });
chart.addIndicator('equity');
```

`report.equity[i]` is the equity at the close of the `i`-th bar that ran, so with `range` use that range's bars, not all of them. A time with no entry gives `NaN`, which the chart draws as a gap. `registerIndicator` is a function of the package: it registers the name for every chart on the page, once ([Write a custom indicator in JavaScript](../30-indicators/custom-js.md)).

To show a later run in the same pane, change the map and give the indicator a parameter that changes, so that the chart computes it again:

```js
registerIndicator({ name: 'equity', title: 'Equity', params: { run: 0 }, /* plots and compute as above */ });
const curve = chart.addIndicator('equity');
// after each backtest: replace `equity`, then
curve.set({ run: ++runs });
```

**A replay at a trade.** The trades follow the replay cursor, so a run can be replayed from any trade ([Practice trading during a replay](../60-replay/with-trading.md)):

<!-- example: examples/guides/visual-replay.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const report = await sim.backtest({ strategy: 'sma-cross', params: { fast: 5, slow: 20, qty: 50 }, bars: history, config: { closeAtEnd: true } });
  chart.trading.setTrades(report.trades);
  chart.on('trade:click', ({ index }) => chart.replay.start(report.trades[index].entry_time)); // open the replay at a trade
  chart.on('replay', ({ mode, index }) => console.log(mode, index));
  chart.replay.start(report.trades[5].entry_time);  // the cursor is on the entry bar of the sixth trade
  chart.replay.play({ speed: 5 });                  // the trade's exit appears when the cursor reaches it
</script>
```

The page draws the trades, starts a replay at the entry bar of the sixth trade (`entry_time` is the time of the bar on which the entry filled) and plays at 5 bars a second. The chart shows only the bars up to the cursor. A trade whose exit is after the cursor is drawn as open, and its exit triangle appears when the cursor reaches it. Pressing a trade's entry triangle starts the replay there. Played forward, the replay shows the trades as a live account would have seen them.

## Events

`trade:click` with `{ index }`, as above. `replay` as in [Control a replay by code](../60-replay/control.md).

## Pitfalls

- **Trades drawn at the wrong place.** Times are milliseconds. A report made from bars in seconds draws its trades at 1970.
- **An equity line of one color all over.** A map keyed by time must use the time of the bar as the chart has it. If the chart shows another interval than the bars of the backtest, most lookups return `NaN`. Run the backtest on the bars the chart shows.
- **Equity from the wrong run.** The pane shows the map as it was when the indicator was computed. After a new run, change the `run` parameter as above.
- **Removing the trades.** Call `chart.trading.clear({ trades: true })`, or `setTrades([])`.
- **Many pairs of triangles.** With 10,000 trades the chart is full of triangles. Zoom in, or draw only the trades of a range.

## Related

- [Show and drag order and position lines](../70-trading/order-lines.md)
- [Run a backtest in ten lines](first-backtest.md)
- [Practice trading during a replay](../60-replay/with-trading.md)
- [Write a custom indicator in JavaScript](../30-indicators/custom-js.md)
