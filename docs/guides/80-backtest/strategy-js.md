# Write a strategy in JavaScript

Give `sim.backtest` a function that is called after every bar and returns the orders to place, cancel or close.

## Example

<!-- example: examples/guides/strategy-js.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const breakout = ({ state, params, high, close, position, orders }) => {
    const highs = (state.highs ??= []), n = Number(params.length);
    if (highs.push(high) > n && !position.qty && !orders.length && close > Math.max(...highs.slice(-n - 1, -1)))
      return [{ action: 'place', side: 'buy', qty: 50, stopLoss: close * 0.97, takeProfit: close * 1.05 }];
  };
  const report = await sim.backtest({ strategy: breakout, name: 'breakout', params: { length: 20 }, bars: history });
  chart.trading.setTrades(report.trades); console.log(report.strategy.name, report.metrics.trades, report.metrics.net_profit);
</script>
```

The strategy keeps the highs of the bars it has seen in `state`. After the first 20 bars, when it has no position and no working order, it buys at market whenever the close is above the highest high of the previous 20 bars, with a stop-loss 3 % under the close and a take-profit 5 % over it. (`highs.push(high)` returns the new length, so the first test also skips the first `n` bars.) The page runs it and logs `breakout 13 -354.46441761`: 13 trades and a net result of −354.46 on the made-up bars.

## Result

The chart shows 13 trades: entries at breakouts, exits at the stop or at the target.

## Options

**The function.** `strategy: (ctx) => actions`. It is called once per bar, after the bar closes and after the broker has filled what that bar filled. It returns a list of actions, or nothing. The orders it places can fill from the next bar on.

**`ctx`.** What the function sees:

| Field | Meaning |
|---|---|
| `index` | The number of the bar in the run, from 0. With `range`, the first bar of the range is 0. |
| `time`, `open`, `high`, `low`, `close`, `volume` | The bar that just closed. |
| `position` | `{ qty, avgPrice }`. `qty` is negative for a short and 0 when flat. |
| `balance`, `equity` | The cash balance and the equity at this bar's close. |
| `orders` | The working orders: `{ id, clientId, side, type, role, qty, price }`. `role` is `'entry'`, `'stop-loss'` or `'take-profit'`; the stop and target of a filled entry are orders of their own. |
| `params` | The `params` of the run, as strings (`{ length: 20 }` arrives as `{ length: '20' }`): use `Number(ctx.params.length)`. |
| `state` | An object of the run's own, empty at the first bar and kept from bar to bar. Keep your indicators and your counters here. |

There is no list of earlier bars and no indicator values in `ctx`. A strategy that needs the last 20 highs keeps them in `state`, as above. Every run starts with a new `state`, so two runs never share one.

**The actions.** An action is an object with `action`. The list is applied in order.

| Action | Fields | Meaning |
|---|---|---|
| `'place'` | The fields of an order: `side`, `type`, `qty`, `price`, `trigger`, `stopLoss`, `takeProfit`, `reduceOnly`, `oco`, `tag`, and `clientId` | Place an order ([Trade on a simulated account](../70-trading/paper-broker.md) lists them). |
| `'cancel'` | `id` | Cancel the working order with that id (from `ctx.orders`). |
| `'cancelAll'` | none | Cancel every working order, the exits of an open position too. |
| `'close'` | `qty?` | Close the position, or `qty` of it, with a reduce-only market order. |

`stopLoss` and `takeProfit` on an entry attach exits that become orders of their own when it fills. Prices of an order are numbers or decimal strings.

A longer one that uses all of them:

<!-- example: examples/guides/strategy-js-orders.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  // Every 10 bars: a limit buy one point under the close, with a stop and a target. Cancel it after 5 bars, close the position after 12.
  const patient = ({ index, close, position, orders, state }) => {
    state.since = position.qty ? (state.since ?? index) : undefined;
    const entry = orders.find((order) => order.role === 'entry');
    if (state.since !== undefined && index - state.since >= 12) return [{ action: 'close' }];
    if (entry && index - state.placed >= 5) return [{ action: 'cancel', id: entry.id }];
    if (!position.qty && !entry && index % 10 === 0) {
      state.placed = index;
      return [{ action: 'place', side: 'buy', type: 'limit', qty: 50, price: close - 1, stopLoss: close - 6, takeProfit: close + 6 }];
    }
  };
  const { trades } = await sim.backtest({ strategy: patient, name: 'patient', bars: history, config: { closeAtEnd: true } });
  const reasons = {};
  for (const trade of trades) reasons[trade.exit_reason] = (reasons[trade.exit_reason] ?? 0) + 1;
  console.log(trades.length, 'trades', reasons);
  chart.trading.setTrades(trades);
</script>
```

It places a limit buy a point under the close every 10 bars, with a stop-loss and a take-profit 6 under and over the close. It cancels the entry if it has not filled after 5 bars and closes the position after 12 bars. The console shows `18 trades { stop_loss: 10, take_profit: 4, signal: 3, end_of_data: 1 }`. A trade closed by the strategy's own order has the exit reason `signal`; `end_of_data` is the position that `closeAtEnd` closed at the last bar.

**The report.** `report.strategy.name` is `name` (default `'host'`) and `report.strategy.params` holds your `params` as strings.

**Where it runs.** In the page, on the main thread: the broker calls your function once per bar and waits for the actions. Every 24 milliseconds the run gives the page a turn, so the page does not freeze, but 100,000 bars with a heavy function still take a while. The built-in strategies run in a worker and are much faster. The same function and bars always give the same report: the broker is deterministic, and so is your function if it is.

## Events

`rejected`: when the broker refuses an order that the strategy placed, or a cancel or close that does not apply, `sim.on('rejected')` gets `{ tag: 0x68, code, ref, message }` (for example `quantity must be positive after rounding`, `there is no position to close`). The run goes on. The report is the only other sign.

An error your function throws rejects the promise of `sim.backtest` with that same error. A function that returns something that is not a list rejects it with `the strategy returned x on bar 0, not a list of actions`, and an action with another name with `an action is place, cancel, cancelAll or close`.

## Pitfalls

- **Reading the future.** There is nothing past `ctx` to read, but a function that looks at `history[ctx.index + 1]` of an array of its own does. The result would not be reproducible live.
- **Returning an object.** `return { action: 'close' }` is an error. Return a list: `[{ action: 'close' }]`.
- **`params` as numbers.** They arrive as strings. `ctx.params.length + 1` is `'201'`.
- **Placing every bar.** A function that places an entry on every bar piles up orders. Check `ctx.orders` and `ctx.position`, as the examples do.
- **`close` with no position.** It is refused with `there is no position to close` (a `rejected` event), not an error.
- **A cancel by the wrong id.** `id` is the broker's number from `ctx.orders`, not your `clientId`.
- **`cancelAll` and the exits.** It also cancels the stop-loss and take-profit of an open position, which then has no exits.

## Related

- [Run a backtest in ten lines](first-backtest.md)
- [Choose a built-in strategy](strategies.md)
- [Use several timeframes and symbols](multi-timeframe.md)
- [Choose how orders fill inside a bar](fill-policy.md)
- [Sweep parameters](sweeps.md)
