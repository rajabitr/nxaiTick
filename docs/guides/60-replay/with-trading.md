# Practice trading during a replay

Play a chart's history back bar by bar while a paper account trades it: orders, fills, a position and its stop and target, all on the chart.

## Example

<!-- example: examples/guides/replay-trading.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { connectSim, createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  chart.replay.start(history[200].time); await sim.bars(history.slice(0, 201));   // the broker trades up to the cursor
  connectSim(chart, sim);
  await sim.place({ side: 'buy', qty: 50, stopLoss: history[200].close - 6, takeProfit: history[200].close + 6 });
  let fed = 200;
  chart.on('replay', ({ index }) => { if (index > fed) { sim.bars(history.slice(fed + 1, index + 1)); fed = index; } });
  sim.on('fill', (fill) => console.log(fill.role, fill.side, fill.price.toFixed(2)));
  chart.replay.play({ speed: 20 });
</script>
```

The page starts a replay at bar 200 of 300, gives the paper broker the 201 bars up to the cursor, and places a market buy with a stop-loss 6 under and a take-profit 6 over the last close. Then it plays at 20 bars a second. Each time the replay moves to a new bar, the page hands that bar to the broker. The console shows:

```
entry buy 90.88
stop-loss sell 87.37
```

The market order filled at the open of bar 201, the first bar the broker saw after the order. The stop-loss was hit later in the replay.

## Result

The replay plays forward. A position line appears at 90.88 with its `SL` and `TP` levels when bar 201 arrives, and goes away when the stop fills. The candles after the cursor are not on the chart, and neither are fills that have not happened yet.

## Options

The chart's replay and the paper broker know nothing of each other. The page joins them with three rules:

1. **The broker follows the cursor.** Before the replay moves, give the broker every bar up to the cursor (`sim.bars(history.slice(0, cursor + 1))`). When the chart reports a new `index` ([Control a replay by code](control.md)), give the broker the bars after the last one it has: `history.slice(fed + 1, index + 1)`. The broker then fills orders on the same bars the chart shows.
2. **Orders are decided at the cursor.** A market order placed while the replay is paused fills at the open of the next bar the replay reveals, as in a live market. A limit order rests until a revealed bar reaches it.
3. **`connectSim` draws the lines** ([Trade on a simulated account](../70-trading/paper-broker.md)). A drag of an order line, a `×` and the stop or target of the position go back to the broker as usual, so the user can trade the replay with the pointer.

The replay's `index` is the index of the last bar shown in the displayed series. The page above uses it as an index into the same array it gave the chart, so the chart must show that array, bar for bar (no other interval, no older bars loaded after the start).

**Going back.** A broker cannot go back in time: it takes bars later than the last one it has seen. When the user steps back, seeks or starts again, the account of the future is wrong, so start it again. This page makes a new simulator, trades the bars up to the new cursor, and connects it:

<!-- example: examples/guides/replay-trading-reset.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { connectSim, createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart'));
  chart.setData(history, { interval: '1h' });
  let sim, stop, fed, queue = Promise.resolve();
  const reset = async (index) => {                 // a new account, with the bars up to the cursor already traded
    stop?.(); sim?.destroy(); sim = createSim(); fed = index;
    await sim.configure({ balance: 10000 }); await sim.bars(history.slice(0, index + 1)); stop = connectSim(chart, sim);
  };
  // Forward steps are traded through the broker. A broker cannot go back in time: after back, seek or start, begin again.
  const follow = (index) => (queue = queue.then(async () => {
    if (index > fed) { const next = history.slice(fed + 1, index + 1); fed = index; await sim.bars(next); }
    else if (index < fed && index >= 0) await reset(index);
  }));
  chart.on('replay', ({ index }) => follow(index));
  await reset(200);
  chart.replay.start(history[200].time);
  await sim.place({ side: 'buy', qty: 50 });       // fills at the open of the next bar
  chart.replay.step(2);
</script>
```

The page starts the replay at bar 200, places the order and steps two bars forward. Logging `sim.position.qty` then gives 50: the order filled at the open of bar 201. Calling `chart.replay.back(1)` makes a new account: the position is gone, the orders are gone, and the balance is 10000 again. To keep a record across resets, copy what you need from `sim.account` and the `fill` events before you reset.

The work goes through one promise queue (`queue`), because the `replay` event fires after each frame and the broker's calls are asynchronous: two events in quick succession must reach the broker in order.

**Lines that follow the cursor.** `connectSim` sends no `since`, so its lines are drawn whatever the cursor. This is right here, because the account is always at the cursor. If you draw lines yourself from a log of orders (for example to show a past session while the user scrubs), give each a `since` and the chart hides it until the cursor reaches it ([Show and drag order and position lines](../70-trading/order-lines.md)).

**Trades.** After a session, send the finished trades to the overlay with `chart.trading.setTrades([...])`. The paper broker has no trade list of its own: build `TradeMark` objects from its `fill` events, or run a backtest over the bars to get a report with trades ([See a backtest on the chart](../80-backtest/visual.md)).

**What is not covered.** Replays with sub-bars ([Form candles from a lower timeframe](sub-bar.md)) are not wired to the broker by these pages. They feed whole bars only.

## Events

`replay` from the chart, and `order`, `fill`, `position`, `account` from the simulator. The chart emits `order:drag`, `order:cancel` and `position:close` when the user acts on a line; `connectSim` handles them.

## Pitfalls

- **Feeding the broker from `play` with the wrong index.** `index` is −1 when the replay is off. Check it before slicing.
- **Reading the account right after `step()`.** The replay changes at the next frame and the broker follows the event. Listen to `fill` and `account`.
- **Going back without a reset.** The broker rejects the bars (`a traded bar must be later than the last bar, tick and history bar`) and the account and the chart disagree.
- **Starting the broker from nothing.** If it has no bars before the cursor, its first bar is the first it can fill on. Give it the whole history up to the cursor.
- **Looking ahead.** The broker only sees the bars you give it, so it cannot fill on a bar the replay has not shown.

## Related

- [Start a replay from a chosen bar](start.md)
- [Control a replay by code](control.md)
- [See what a replay hides after the cursor](hidden.md)
- [Trade on a simulated account](../70-trading/paper-broker.md)
- [Show and drag order and position lines](../70-trading/order-lines.md)
