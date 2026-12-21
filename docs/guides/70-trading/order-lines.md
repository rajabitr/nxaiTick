# Show and drag order and position lines

Draw the orders, the position and the finished trades of an account on the chart, and learn what the user does with them. The chart only draws and reports: it never changes an order.

## Example

<!-- example: examples/guides/trading-lines.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), last = history.at(-1).close;
  const chart = createChart(document.getElementById('chart')), t = chart.trading;
  chart.setData(history, { interval: '1h' });
  t.setOrder({ id: 1, side: 'buy', kind: 'limit', price: last - 3, qty: 0.5, label: 'Buy' });
  t.setPosition({ id: 1, side: 'long', price: last - 6, qty: 1, pnl: 6, stop: last - 10, target: last + 4 });
  const [a, b] = [history[250], history[270]];
  t.setTrades([{ entryTime: a.time, entryPrice: a.close, exitTime: b.time, exitPrice: b.close, side: 'long', result: 1 }]);
  chart.on('order:drag', ({ id, price, phase }) => phase === 'done' && t.setOrder({ id, side: 'buy', kind: 'limit', price, qty: 0.5, label: 'Buy' }));
  chart.on('order:cancel', ({ id }) => t.removeOrder(id));
</script>
```

The page draws a buy limit order a few points under the last close, a long position with a stop-loss and a take-profit, and one finished trade. When the user drops the order line at a new price, the page draws it again there. When the user presses the order's `×`, the page removes it.

## Result

Over the candles, a dashed blue line with a `Buy` box and a `×` button; a solid line for the position with its quantity, `+6.00` in the profit color and a `×` button; a dashed `SL` line in the loss color under it and a dashed `TP` line in the profit color over it; and two triangles joined by a dashed line for the trade (bars 250 to 270).

## Options

`chart.trading` has six methods. A chart loads the trading module the first time you use it. A mistake (a bad id, a price that is not a number, a text over 64 bytes) throws a `TypeError` or `RangeError` at the call, and nothing is sent ([Handle errors](../00-start/errors.md)).

| Call | Meaning |
|---|---|
| `setOrder(line)` | Draw an order line, or replace the one with the same `id`. |
| `removeOrder(id)` | Remove it. An id that is not there is ignored. |
| `setPosition(line)` | Draw a position line, or replace the one with the same `id`. |
| `removePosition(id)` | Remove it. |
| `setTrades(trades, { append })` | Replace the trades, or with `append: true` add to them. At most 100,000. |
| `clear({ orders, positions, trades })` | Remove the kinds you set to `true`. With no argument, remove all three. |

**An order line.**

| Field | Type | Default | Meaning |
|---|---|---|---|
| `id` | whole number, 1 to 4294967294 | none | A line replaces the one with its id. |
| `side` | `'buy'` or `'sell'` | none | Sets the color: buy or sell. |
| `kind` | `'limit'`, `'stop'`, `'stop-limit'`, `'market'`, `'take-profit'` | none | Limit: dashed. Stop: dotted. Stop-limit: dashed, with a dotted second price. Market (not filled yet): solid. Take-profit: dashed, in the profit color. |
| `price` | number | none | The level. |
| `price2` | number | none | A second level, such as the trigger of a stop-limit: a dotted line with no box. |
| `qty` | string or number | none | The quantity as shown. |
| `label` | string | none | The text in the box. |
| `draggable` | boolean | `true`, except for `'market'` | The user can drag the levels. |
| `cancellable` | boolean | `true` | The box has a `×` button. |
| `since` | milliseconds or `Date` | always shown | When the order was placed. A replay before this time hides the line. |
| `color`, `lineStyle`, `lineWidth`, `bodyColor`, `textColor`, `extendLeft`, `confirmDrag` | | by kind and theme | The line's own look, where it starts, and whether a drag waits for your answer. See [Style order lines and confirm a drag](order-line-styles.md). |

`label` and `qty` are at most 64 bytes of UTF-8.

**A position line.**

| Field | Type | Default | Meaning |
|---|---|---|---|
| `id` | whole number | none | As for orders. |
| `side` | `'long'` or `'short'` (`'buy'` and `'sell'` also work) | none | Sets the color. |
| `price` | number | none | The average entry price. |
| `qty` | string or number | none | The quantity as shown. |
| `pnl` | string or number | none | The result as shown. A number is shown with two decimals and a sign. |
| `pnlSign` | `-1`, `0`, `1` | the sign of a numeric `pnl`, else 0 | The color of the result: loss, none, profit. |
| `stop`, `target` | number | none | The stop-loss and take-profit levels. Each draws a dashed line with a box `SL` or `TP`. |
| `stopDraggable`, `targetDraggable` | boolean | `true` | The user can drag that level. |
| `closable` | boolean | `true` | The box has a `×` button. |
| `since` | milliseconds or `Date` | always shown | As for orders. |

**A trade.** Give `entryTime`, `entryPrice` and `side`. Add `exitTime` and `exitPrice` for a closed trade; without them the trade is open. `result` is `-1`, `0` or `1` and colors the exit triangle and the dashed line (default `0`); `label` is drawn beside the entry when the bars are at least 6 pixels apart. A trade of a backtest report goes in as it is, with no conversion: `chart.trading.setTrades(report.trades)` ([See a backtest on the chart](../80-backtest/visual.md)).

**Colors.** Four keys of `chart.setStyle` color everything here: `buy` and `sell` (order lines, positions and the entry triangles of their side), `profit` and `loss` (results, take-profit and stop-loss lines, exit triangles). Defaults, dark theme: buy `#3b82f6`, sell `#ef5350`, profit `#34c98e`, loss `#f2637e`. Light theme: `#2563eb`, `#dc2626`, `#0a8f66`, `#d63a57`. `chart.setStyle({ buy: '#22c55e', sell: '#ef4444' })` changes them, as in [Switch themes](../20-chart/themes.md).

**Where a level is drawn.** A level is a horizontal line over the main pane's plot, a box at the right edge of the plot, and a tag on the price axis. A level whose price is outside the main pane is not drawn. The lines are painted over the signals and under the user's drawings.

## Events

| Event | Value | When |
|---|---|---|
| `order:moving` | `{ id, which, price, phase: 'moving' }` | A level of an order line is being dragged: where it is now, on every pointer move. `which` is `'price'` or `'price2'`. |
| `order:drag` | `{ id, which, price, phase }` | The drag of an order line ended: `phase` is `'done'` or `'cancelled'`. |
| `position:moving` | `{ id, which, price, phase: 'moving' }` | The stop-loss or take-profit of a position line is being dragged. `which` is `'stop'` or `'target'`. |
| `position:drag` | `{ id, which, price, phase }` | That drag ended: `'done'` or `'cancelled'`. |
| `order:cancel` | `{ id }` | The `×` of an order line was pressed. |
| `position:close` | `{ id }` | The `×` of a position line was pressed. |
| `trade:click` | `{ index }` | The entry triangle of a trade was pressed. `index` counts from 0 in the order the trades were sent. |

A drag reports `*:moving` on every move, then one `*:drag`: `'done'` on release with the final price, or `'cancelled'` (the user pressed Escape or the pointer was cancelled) with the price the level had before the drag. The price under the pointer is rounded to the decimals of the series' prices.

**The chart never changes an order.** After `'done'` the line stays at the price where it was dropped, and nothing else happens. After `'cancelled'` it goes back. Your code decides: it sends the order to a broker, a simulator ([Trade on a simulated account](paper-broker.md)) or nowhere, and then sets the line again with the price that is really in force. Pressing `×` does not remove the line either; call `removeOrder`.

**Presses.** These work while a cursor tool is armed (the default) and no drawing is in progress. A press on a `×` button is used by the overlay and goes no further. A press within 4 pixels of a level that can be dragged, or on its box, starts a drag. A press on a box that cannot be dragged does nothing. A press on a trade's entry triangle sends `trade:click` and the chart still pans with it. The pointer is `ns-resize` over a level that can be dragged.

## The replay

The overlay follows the replay cursor ([Start a replay from a chosen bar](../60-replay/start.md)):

<!-- example: examples/guides/trading-replay.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart'));
  const trade = (from, to, side) => ({ entryTime: history[from].time, entryPrice: history[from].close, exitTime: history[to].time, exitPrice: history[to].close, side, result: 1 });
  chart.setData(history, { interval: '1h' });
  chart.replay.start(history[200].time);
  chart.trading.setTrades([trade(150, 190, 'long'), trade(180, 250, 'short'), trade(220, 240, 'long')]);
  chart.trading.setOrder({ id: 1, side: 'sell', kind: 'limit', price: history[200].close + 3, since: history[210].time });
  chart.on('replay', ({ index }) => console.log('cursor at bar', index));
  chart.replay.step(10); // the order line appears when the cursor reaches bar 210
</script>
```

- An order line or a position line whose `since` is after the cursor is not drawn. Here the order appears after `step(10)`.
- A trade whose entry is after the cursor is not drawn.
- A trade whose exit is after the cursor is drawn as open: its entry triangle only, with no exit and no dashed line.

The page starts a replay at bar 200 and sends three trades. The first (bars 150 to 190) is closed. The second (180 to 250) is open at bar 200. The third (220 to 240) is hidden. After ten steps the cursor is at bar 210 and the order line appears. See [Practice trading during a replay](../60-replay/with-trading.md) for a paper account that follows the cursor.

## Pitfalls

- **Expecting the line to move the order.** A drag changes only the line, and only until you set it again. Handle `'done'`.
- **Handling `order:moving` as if it were final.** It fires on every pointer move. Send an order change on `order:drag` with `'done'`.
- **A line that never appears.** Its price is outside the main pane, or its `since` is after the replay cursor. An id of 0 or over 4294967294 throws. A line past the 1,024th of its kind is ignored.
- **Order ids from a simulator.** The simulator numbers orders from 0, and a line id cannot be 0. `connectSim` adds 1 ([Trade on a simulated account](paper-broker.md)); if you draw lines yourself, do the same.
- **A drawing tool is armed.** Presses then go to the drawing, not to the lines.

## Related

- [Trade on a simulated account](paper-broker.md)
- [Practice trading during a replay](../60-replay/with-trading.md)
- [See a backtest on the chart](../80-backtest/visual.md)
- [Style order lines and confirm a drag](order-line-styles.md)
- [Switch themes](../20-chart/themes.md)
- [Show entry, stop-loss and take-profit levels](../50-signals/levels.md)
