# Trade on a simulated account

Place orders against a paper broker that fills them on the bars and ticks you send, with fees, margin and the same fill rules as a backtest. `connectSim` shows its orders and position on the chart.

## Example

<!-- example: examples/guides/paper-broker.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { connectSim, createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300).slice(0, 251), last = history[249].close;
  const chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  await sim.configure({ balance: 10000, currency: 'USDT' });
  await sim.bars(history.slice(0, 250));                 // the broker trades the first 250 bars
  connectSim(chart, sim);                                // its orders and position become lines
  await sim.place({ side: 'buy', qty: 10, stopLoss: last - 8, takeProfit: last + 10 });
  await sim.bars(history.slice(250));                    // the next bar fills the market order at its open
  console.log(sim.position.qty, sim.position.avgPrice, sim.account.equity);
</script>
```

The page shows 251 hourly bars. It gives the paper broker the first 250, connects the broker to the chart, and places a market buy with a stop-loss and a take-profit. It then sends bar 251, which fills the order at its open. The console shows `10 93.04518184 10017.83870747`: ten units long at an average of 93.045, with equity of 10017.84.

## Result

A position line at 93.05 with the `TP` line above it and the `SL` line below it. While the market order was waiting for the next bar it was a solid `MKT` line.

## Options

`createSim(options?)` makes a simulator. It is in its own entry, `@nxai/tick/sim`, with its own WebAssembly file, `nxt-sim.wasm`, which loads in the background; every call waits for it.

| Option | Type | Default | Meaning |
|---|---|---|---|
| `wasm` | bytes, `Response`, compiled module or URL | `nxt-sim.wasm` next to `sim.js` | Where the simulator is. |
| `workers` | number | up to 4, one less than the cores | The most Web Workers a sweep uses. 0 runs everything in the page. In Node there are no workers. |

The paper broker is the object itself. Every call is queued in order and returns a promise; a command the broker refuses rejects its promise with the broker's message.

| Call | Meaning |
|---|---|
| `configure(config?)` | Account, costs and fill rules ([Configure fees, spread, slippage and margin](costs.md)). Resets orders, position and account. |
| `bars(bars)` | Trades these bars, in order. |
| `tick({ time, price, size? })` | Trades one price. `time` is milliseconds or a `Date`. |
| `place(order)` | Places an order. Resolves with its first state (`working`, or `filled` at once under a `decision-close` policy). |
| `modify(id, changes)` | Changes a working order. |
| `cancel(id)` | Cancels a working order; `'all'` cancels every one. |
| `close(positionId?, qty?)` | Closes the position, or `qty` of it, with a reduce-only market order. |
| `orders`, `position`, `account` | The working orders (a `Map` by id), the position, and the account (`null` before the first event). |
| `on(name, handler)` | Listens; returns a function that stops. |
| `destroy()` | Stops the workers and frees the engines. |

**Feeding the broker.** `bars` sends each bar through the broker in order; a bar fills the orders that its prices reach (see [Choose how orders fill inside a bar](../80-backtest/fill-policy.md)). Bars must come in strictly increasing time, and each must be later than the last bar or tick the broker has seen. A bar that is not is refused with a `rejected` event, and the call rejects. A bar that is malformed (a price at or under 0, a `low` above the `open` or `close`, a `high` below them) rejects the call with `nxt-sim.wasm refused the commands (bad payload)`, and none of the bars in that call is traded. `tick` is the same for one price: the broker treats it as a bar with that price for open, high, low and close, and does not keep it in the bar history.

**An order.** `place({ side, type, qty, price, trigger, stopLoss, takeProfit, reduceOnly, oco, tag })`:

| Field | Meaning |
|---|---|
| `side` | `'buy'` or `'sell'`. |
| `type` | `'market'` (default), `'limit'`, `'stop'` or `'stop-limit'`. |
| `qty` | A number, or a decimal string for an exact value (at most 8 decimals). Rounded down to the `qtyStep`. |
| `price` | The limit price of a limit or stop-limit; the trigger of a stop. Not for a market order. |
| `trigger` | The trigger of a stop-limit. |
| `stopLoss`, `takeProfit` | Exits attached to the order. When it fills, the broker places a reduce-only stop and a reduce-only limit on the other side, in one one-cancels-other pair. They are orders of their own, with role `stop-loss` and `take-profit`. |
| `reduceOnly` | The order can only shrink the position. |
| `oco` | A group number, 1 or more. When one order of a group fills, the others are cancelled. |
| `tag` | A whole number copied into fills and into the report. |

A market order placed between bars fills at the open of the next bar (under `decision-close` it fills at once). Version 0 has **one position**: every fill is netted into it, so a sell larger than a long position turns it into a short. `close()` places a reduce-only market order for the whole position and, once it fills, cancels the position's exits.

**What an order is.** `place` and `modify` give a `SimOrder`: `id` (the broker's number, from 0; `null` for a refused order), `clientId`, `status` (`'working'`, `'filled'`, `'cancelled'`, `'rejected'`), `cancelReason` (`'none'`, `'host'`, `'oco'`, `'flat'`, `'margin'`), `role` (`'entry'`, `'stop-loss'`, `'take-profit'`, `'liquidation'`, `'end-of-data'`), `side`, `type`, `qty`, `price`, `trigger`, `stopLoss`, `takeProfit`, `reduceOnly`, `triggered`, `tag`.

**Changing an order.** `modify(id, { price, trigger, qty, stopLoss, takeProfit })`. The order keeps its number and its place in the queue. `stopLoss` and `takeProfit` on an entry change what it will attach when it fills; `null` removes one. To move the stop of an open position, modify its stop-loss order: its number is `sim.position.stopLossOrder` (`takeProfitOrder` for the target).

**Numbers.** Prices, quantities and amounts you give are numbers or decimal strings. The broker computes in fixed point with 8 decimals and no floating point; what it reports comes back as numbers.

## Events

`sim.on(name, handler)`; each handler gets the value below. An event fires after the call that caused it has been applied, in the order the broker produced them (a fill comes before the update of its order).

| Name | Value | When |
|---|---|---|
| `order` | `SimOrder` | An order is placed, changed, filled, cancelled or refused. |
| `fill` | `{ orderId, time, side, role, liquidity, tag, qty, price, fee, realized }` | A fill. `price` is after spread and slippage. `liquidity` is `'maker'` or `'taker'`. `realized` is the result the fill closed, before its fee. `orderId` is `null` for a liquidation. |
| `position` | `{ id: 1, qty, avgPrice, unrealized, mark, stopLossOrder, stopLoss, takeProfitOrder, takeProfit }` | The position changed or was marked at a new price. `qty` is negative for a short, 0 when flat. |
| `account` | `{ balance, equity, realized, fees, initialMargin, freeMargin, available, currency }` | The account changed. |
| `rejected` | `{ tag, code, ref, message }` | The broker refused a command. `tag` is the command's wire tag (such as 0x63 for placing an order). Codes: 1 bad settings, 2 bad order, 3 bad bar, 4 unknown order, 5 overflow, 6 unexpected reply, 7 unknown strategy, 8 bad parameters, 9 not supported. |
| `progress` | `{ requestId, done, total }` | A backtest moved on ([Run a backtest in ten lines](../80-backtest/first-backtest.md)). |
| `error` | `Error` | A handler of yours threw. |

An example of all of them, with a limit order moved, a refused order, ticks, and a close:

<!-- example: examples/guides/paper-orders.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { connectSim, createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300).slice(0, 250), last = history.at(-1);
  const chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  sim.on('order', (o) => console.log('order', o.id, o.type, o.role, o.status, o.cancelReason));
  sim.on('fill', (f) => console.log('fill', f.role, f.side, f.qty, f.price, f.fee));
  sim.on('rejected', (r) => console.log('rejected', r.code, r.message));
  await sim.configure({ balance: 10000, takerFee: 0.0004, makerFee: 0.0002 });
  await sim.bars(history);
  connectSim(chart, sim);
  const limit = await sim.place({ side: 'buy', type: 'limit', qty: 10, price: last.close - 6, stopLoss: last.close - 12 });
  await sim.modify(limit.id, { price: last.close - 4 });             // move it, as a dragged line does
  await sim.place({ side: 'buy', type: 'limit', qty: 10, price: -1 }).catch((e) => console.log(e.message)); // refused
  await sim.tick({ time: last.time + 60_000, price: last.close - 4 }); // a trade at the limit
  await sim.tick({ time: last.time + 120_000, price: last.close - 3 });
  console.log([...sim.orders.keys()], sim.position.qty, sim.position.stopLoss);
  await sim.close();                                                   // a reduce-only market order
  await sim.tick({ time: last.time + 180_000, price: last.close - 3 });
  console.log(sim.position.qty, sim.account.realized, sim.account.fees);
</script>
```

The console shows:

```
order 0 limit entry working none
order 0 limit entry working none
order null limit entry rejected none
rejected 2 prices must be positive
nxaiTick: prices must be positive
fill entry buy 10 87.84557788 0.17569116
order 0 limit entry filled none
order 1 stop stop-loss working none
[ 1 ] 10 79.84557788
order 2 market entry working none
fill entry sell 10 88.84557788 0.35538232
order 1 stop stop-loss cancelled flat
order 2 market entry filled none
0 10 0.53107348
```

Read it from the top. The limit order is placed, then moved by `modify` (two `working` updates). The refused order gives an `order` event with `id` `null` and status `rejected`, then a `rejected` event, and `place` rejects with the same message. The first tick trades at the limit price: a fill of ten at 87.84557788, as a maker (fee 0.0002 × 878.5 = 0.1757); the order is `filled` and its stop-loss `working`. Then `close()` places a market order that the next tick fills; the stop-loss is cancelled because the position is flat. The last line is the position size (0), the realized result (10) and the fees paid.

## Connect the broker to the chart

`connectSim(chart, sim)` draws the simulator's state with `chart.trading` ([Show and drag order and position lines](order-lines.md)) and sends the user's actions back to it. It returns a function that disconnects and removes the lines.

- Each working **entry order** becomes an order line: `MKT`, `LMT`, `STP` or `STP LMT`, with its quantity, in the color of its side. A stop-limit also draws its trigger as the second price. A market order is not draggable.
- The **position** becomes one position line with its average price, quantity and unrealized result. Its stop-loss and take-profit are the `SL` and `TP` levels of that line. Attached exits are not drawn as order lines of their own.
- **Dragging** an order line calls `modify` with the new price (the trigger, for the second price of a stop-limit). Dragging `SL` or `TP` modifies the exit order. Pressing an order's `×` calls `cancel`. Pressing the position's `×` calls `close`.
- **The id.** The broker numbers orders from 0, and a line cannot have id 0, so order *n* is line *n* + 1. If you draw your own lines for a simulator's order, use the same rule.
- If the broker refuses a change (a price at 0, for example), `connectSim` draws the order again where it was. A change or a cancel that fails also puts its message in `console.warn`.

Ticks and bars you send later move the lines by themselves. Give the broker the same bars the chart shows, or the lines will not match the candles. The chart does not read the broker's bars: show new candles through the chart's feed ([Feed raw ticks and let the chart build candles](../10-data/ticks-to-candles.md)) or, for a replay, see [Practice trading during a replay](../60-replay/with-trading.md).

## Pitfalls

- **Configure first.** `configure()` resets the orders, position and account. Call it before you trade, not in the middle of a session. Without it the broker has a balance of 10000, leverage 1, no costs and the `conservative` policy. `configure()` with nothing in it is not the same: it sets the defaults of the command line, including a taker fee of 0.04 %.
- **A market order is not filled when `place` resolves.** It fills when the next bar or tick arrives. `place` resolves with status `working`.
- **An order bigger than the account.** It is not refused when placed. When it would fill, the broker finds that equity would be below the initial margin, cancels it, and the order update says `cancelled` with reason `margin`. With a balance of 1000, a market buy of 100 at about 90 ends that way.
- **Going back in time.** The broker cannot rewind: bars and ticks must be later than all it has seen, and `configure` does not forget its bar history. To start again from an earlier time, make a new simulator with `createSim()`.
- **Bars with the wrong spacing.** The broker does not care how far apart bars are, only that time increases. A fill price and an order's age depend only on the bars you send.
- **Forgetting `destroy()`.** A simulator in workers keeps them until you call it. A page that makes simulators again and again should destroy the old ones.

## Related

- [Show and drag order and position lines](order-lines.md)
- [Configure fees, spread, slippage and margin](costs.md)
- [Choose how orders fill inside a bar](../80-backtest/fill-policy.md)
- [Practice trading during a replay](../60-replay/with-trading.md)
- [Run a backtest in ten lines](../80-backtest/first-backtest.md)
