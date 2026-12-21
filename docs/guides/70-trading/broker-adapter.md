# Connect a broker to the order lines

Draw a real broker's orders and position on the chart, and send what the user does with the lines (move, cancel, close) back to the broker. The chart shows the broker's state; the broker keeps it.

## Example

<!-- example: examples/guides/broker-adapter.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  import { fakeBroker } from './fake-broker.js';
  import { connectBroker } from './broker-adapter.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), last = history.at(-1).close;
  const chart = createChart(document.getElementById('chart')), broker = fakeBroker(last);
  chart.setData(history, { interval: '1h' });
  connectBroker(chart, broker, { onError: (error) => console.log('broker said:', error.message) });
</script>
```

The page draws a chart of made-up bars and connects it to `fakeBroker`, an object that lives in memory and has the calls a real broker has (listed below). It holds one buy limit order and one long position with a stop-loss and a take-profit. `connectBroker` draws them and handles what the user does. There are no keys and no network: swap `fakeBroker` for an object with the same calls on top of a real API, and nothing else changes.

## Result

A dashed `limit` order line with a `0.5` quantity under the last close, and a solid position line with `SL` under it and `TP` over it, as in [Show and drag order and position lines](order-lines.md). Nothing moves until the user does something.

**What I ran.** The checker runs the page up to its first frame: that shows the lines are drawn. To test the rest I ran the same page in the package's fake browser (the one the package's own tests use, with the real WebAssembly core) and sent it pointer events at the lines. Here is what happened, with the broker's answers shown by a listener I added (the fake browser has no screen, so I read where the label was painted):

| What the user did | What the broker saw | What the chart did |
|---|---|---|
| Dragged the order from the line at price 99.68 (y 125.5) to y 100 | `modifyOrder('A-1001', { price: 101.95 })`; accepted after 20 ms | The line stayed where it was dropped; its label is at y 100.5 |
| Dragged the stop-loss from y 205.5 to y 230 | `setProtection({ stop: 90.51 })`; accepted | The stop line is where it was dropped |
| Dragged the order up to y 20 (price 108.94), with a broker that accepts only prices within 1 % of the market | `modifyOrder` refused: `price 108.94 is more than 1% from the market` | `rejectDrag` was called and the line came back to y 100.5; `onError` got the message |
| Pressed the `×` of the order | `cancelOrder('A-1001')` | The line is gone after the broker's next update; the position's `SL` line was still there |
| Pressed the `×` of the position | `closePosition()` | The broker's state has no position, and so no line |

All of this was in a fake browser, with synthetic pointer events: I did not try it in a real browser with a mouse, and I did not connect any real broker.

## The adapter

<!-- example: examples/guides/broker-adapter.js -->
```js
// Draws a broker's orders and position on a chart and sends the user's edits back to it.
// The broker keeps the truth; the chart only shows it, so every change comes back through
// `subscribe` and is drawn from there.
export function connectBroker(chart, broker, { onError = console.error } = {}) {
  const trading = chart.trading;
  const chartId = new Map(), brokerId = new Map(); // broker ids can be any text; lines need 1, 2, 3, …
  const lineId = (id) => {
    if (!chartId.has(id)) {
      const line = chartId.size + 1;
      chartId.set(id, line);
      brokerId.set(line, id);
    }
    return chartId.get(id);
  };
  let state = { orders: [], position: null };
  let drawn = new Set();

  const draw = (next) => {
    state = next;
    const now = new Set(next.orders.map((order) => lineId(order.id)));
    for (const id of drawn) if (!now.has(id)) trading.removeOrder(id);
    for (const o of next.orders) {
      trading.setOrder({ id: lineId(o.id), side: o.side, kind: o.type, price: o.price, qty: o.qty, label: o.type, confirmDrag: true });
    }
    drawn = now;
    const p = next.position;
    if (p) trading.setPosition({ id: 1, side: p.side, price: p.entry, qty: p.qty, pnl: p.pnl, stop: p.stop, target: p.target });
    else trading.removePosition(1);
  };

  // A dropped order line stays where it was dropped until the broker has answered.
  const settle = (promise, id) => promise.then(
    () => trading.acceptDrag(id),
    (error) => { trading.rejectDrag(id); onError(error); },
  );
  const stops = [
    broker.subscribe(draw),
    chart.on('order:drag', ({ id, which, price, phase }) => {
      if (phase === 'done' && which === 'price') settle(broker.modifyOrder(brokerId.get(id), { price }), id);
    }),
    chart.on('order:cancel', ({ id }) => broker.cancelOrder(brokerId.get(id)).catch(onError)),
    chart.on('position:close', () => broker.closePosition().catch(onError)),
    chart.on('position:drag', ({ which, price, phase }) => {
      if (phase === 'done') broker.setProtection({ [which]: price }).catch((error) => { onError(error); draw(state); });
    }),
  ];
  return () => stops.forEach((stop) => stop());
}
```

The idea is one-way: **the broker's state is drawn, and the user's actions are requests.**

- **Drawing.** `broker.subscribe(draw)` gives the whole state, now and on every change. `draw` sets a line for every order and the position, and removes the lines of orders that are gone. Setting a line with an `id` replaces it, so drawing again is cheap and safe ([Show and drag order and position lines](order-lines.md)).
- **Ids.** A line's `id` is a whole number from 1 to 4294967294. Brokers use text ids (`A-1001`), so `lineId` hands out numbers and `brokerId` maps back. A position has its own number space: the example has one position and uses id 1.
- **Moving an order.** The orders are set with `confirmDrag: true`. When the user lets go, `order:drag` arrives with `phase: 'done'` and the dropped price, and the line **stays at that price** while you ask the broker. When the broker agrees, call `trading.acceptDrag(id)` (the line is set at the new price); when it refuses or fails, call `rejectDrag(id)` and the line goes back to the price it had. Answer in both cases. See [Style order lines and confirm a drag](order-line-styles.md).
- **While dragging.** `order:moving` and `position:moving` fire on every pointer move. Use them to show a number; never send them to a broker. `order:drag` and `position:drag` come once, at the end.
- **Cancel and close.** `order:cancel` and `position:close` mean the user pressed a `×`. The chart does not remove the line; it waits for the broker, which then publishes a state without that order.
- **Stop-loss and take-profit of a position.** `position:drag` has `which: 'stop'` or `'target'`. The example sets the position line without `confirmDrag`, so the line stays where it was dropped; if the broker refuses, the adapter draws the last state again, which puts the line back. A position line can take `confirmDrag: true` as orders do, answered with `acceptDrag(id, 'position')` or `rejectDrag(id, 'position')`.
- **Errors.** Every broker call that can fail is followed by `onError`. A request that was refused must not leave a line at a price that is not in force.

## The broker object

<!-- example: examples/guides/fake-broker.js -->
```js
// A broker that lives in memory and has the calls a real one has. Each call answers after
// `latency` ms, and `modifyOrder` can refuse a price. No network, no keys.
export function fakeBroker(last, { latency = 20, band = 0.1 } = {}) {
  const orders = new Map([['A-1001', { id: 'A-1001', side: 'buy', type: 'limit', price: last - 3, qty: 0.5 }]]);
  let position = { side: 'long', entry: last - 6, qty: 1, stop: last - 10, target: last + 4 };
  const listeners = new Set();
  const snapshot = () => ({ orders: [...orders.values()].map((o) => ({ ...o })), position: position && { ...position, pnl: last - position.entry } });
  const publish = () => listeners.forEach((listener) => listener(snapshot()));
  const later = (work) => new Promise((resolve, reject) => setTimeout(() => { try { resolve(work()); publish(); } catch (error) { reject(error); } }, latency));
  return {
    subscribe(listener) { listeners.add(listener); listener(snapshot()); return () => listeners.delete(listener); },
    modifyOrder: (id, { price }) => later(() => {
      if (!orders.has(id)) throw new Error(`order ${id} is not open`);
      if (Math.abs(price - last) > last * band) throw new Error(`price ${price.toFixed(2)} is more than ${band * 100}% from the market`);
      orders.get(id).price = price;
    }),
    cancelOrder: (id) => later(() => { if (!orders.delete(id)) throw new Error(`order ${id} is not open`); }),
    closePosition: () => later(() => { position = null; }),
    setProtection: (changes) => later(() => { if (!position) throw new Error('no position'); Object.assign(position, changes); }),
  };
}
```

This is the contract the adapter needs, and nothing more:

| Call | Meaning |
|---|---|
| `subscribe(listener)` | Calls `listener({ orders, position })` now and on every change; returns a function that stops it. An order is `{ id, side, type, price, qty }` and a position `{ side, entry, qty, stop, target, pnl }`. |
| `modifyOrder(id, { price })` | Moves an order; the promise rejects if the broker refuses. |
| `cancelOrder(id)` | Cancels an order. |
| `closePosition()` | Closes the position at the market. |
| `setProtection({ stop, target })` | Sets one or both levels of the position. |

For a real broker, write this object on top of its REST and WebSocket API: `subscribe` merges the account stream (order updates, fills, positions) into one state, and the other calls send requests. Keep the keys on a server, not in the page.

## Pitfalls

- **Treating a drop as done.** After `'done'` the chart has only moved a line. The order is still at the old price on the broker until it answers.
- **Not answering a `confirmDrag` drop.** The line stays at a price the broker never accepted. Answer on success, on refusal and on a network error.
- **Updating the chart from the request instead of from the broker.** Draw from `subscribe`. If you set the line when you *send* the change, a refusal leaves the chart wrong.
- **Hand-made ids.** A line id of 0, a negative one, a text, or one past 4294967294 throws at the call. Map text ids as above.
- **Several positions.** The example draws one. For an account with many, give each a line id and remove the ones that went.
- **Stop-limit orders.** Their second level reports `which: 'price2'`. The adapter handles only the main price; add the second the same way.
- **Redrawing while the user drags.** A broker update arrives and `draw` sets every line again, including the one under the user's pointer. I did not test what that looks like with a real mouse; if you see a jump, skip `setOrder` for an id that is being dragged until `'done'`.
- **Orders with a quantity in the label.** `label` and `qty` are at most 64 bytes of text each.

## Related

- [Show and drag order and position lines](order-lines.md)
- [Style order lines and confirm a drag](order-line-styles.md)
- [Trade on a simulated account](paper-broker.md)
- [Write an adapter for your own broker](../10-data/write-an-adapter.md)
