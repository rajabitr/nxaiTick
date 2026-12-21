# Style order lines and confirm a drag

Give an order line its own colors, dash and width, draw a take-profit, report a drag as it goes, and ask before a dragged line is kept.

## Example

<!-- example: examples/guides/order-line-styles.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), last = history.at(-1).close;
  const chart = createChart(document.getElementById('chart')), t = chart.trading;
  chart.setData(history, { interval: '1h' });
  t.setOrder({ id: 1, side: 'buy', kind: 'limit', price: last - 3, qty: '0.5', label: 'Buy', color: '#8b5cf6',
    lineStyle: 'dotted', lineWidth: 2, bodyColor: '#1e1b4b', textColor: '#ddd6fe', confirmDrag: true });
  t.setOrder({ id: 2, side: 'sell', kind: 'take-profit', price: last + 5, label: 'TP', extendLeft: false, since: history[250].time });
  chart.on('order:moving', ({ id, price }) => console.log('order', id, 'is at', price.toFixed(2)));
  chart.on('order:drag', ({ id, price, phase }) => phase === 'done' && id === 1 && (confirm(`Move to ${price.toFixed(2)}?`) ? t.acceptDrag : t.rejectDrag)(id));
</script>
```

The page draws two order lines. Order 1 is a buy limit in violet, dotted and 2 pixels wide, with a dark violet label box; when the user drops it at a new price, the page asks with `confirm`, then keeps the price (`acceptDrag`) or puts the line back (`rejectDrag`). Order 2 is a take-profit that starts at bar 250 (`since`); it has no `confirmDrag`, so it simply stays where it is dropped. While any order line is dragged, the console logs where it is (`order:moving`).

## Result

Over the candles: a dotted violet line with a box that reads `Buy` and `0.5`, under the last close; and a dashed green `TP` line over it that begins at bar 250 and not at the left edge. Drag the buy line: the console shows `order 1 is at …` on every move, and on release a question appears. Answer OK and the line stays where you dropped it; Cancel and it jumps back to where it was.

Run in the checker, nothing is dragged: the page draws the two lines (and the checker confirms that the chart painted). The drag part was checked by the package's own tests (`packages/tick/test/trading.test.mjs`): `order:moving` first, then `order:drag` with phase `'moving'`, then `'done'`; an answer after `'done'` sets the line again, and a second answer does nothing.

## Options

These fields of an order line ([Show and drag order and position lines](order-lines.md) lists the others) shape its look and its behavior:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `kind` | `'limit'`, `'stop'`, `'stop-limit'`, `'market'`, `'take-profit'` | none | `'take-profit'` is new here: a limit-like line in the profit color. |
| `color` | `'#rgb'`, `'#rrggbb'`, `'#rrggbbaa'`, `'rgb(…)'`, `'rgba(…)'` or `0xRRGGBBAA` | the color of the side (`buy` or `sell` in `setStyle`); for a take-profit, the `profit` color | The line, the border of the label box and the tag on the price axis. |
| `lineStyle` | `'solid'`, `'dashed'`, `'dotted'` | by kind: dashed for limit, stop-limit and take-profit; dotted for stop; solid for market | The dash of the line. |
| `lineWidth` | number above 0, at most 16 | one device pixel | CSS pixels. |
| `bodyColor` | a color | the chart's background | The fill of the label box. |
| `textColor` | a color | the line's color | The texts of the label box. |
| `qty` | string or number | none | The quantity, in its own box. At most 64 bytes of UTF-8. (`quantityText` is an old name for it: it still works, and warns once in the console.) |
| `label` | string | none | The text of the label box, apart from the quantity. At most 64 bytes. |
| `extendLeft` | boolean | `true` | `true`: the line runs from the left edge of the plot. `false`: it starts at `since`. |
| `since` | milliseconds or `Date` | always shown | When the order was placed. With `extendLeft: false` the line starts here (set both together); in a replay, the line is hidden before this time. |
| `confirmDrag` | boolean | `false` | A drag waits for your answer (below). |
| `draggable`, `cancellable` | boolean | `true` (`draggable` false for `'market'`) | As in [Show and drag order and position lines](order-lines.md). |

A value that is wrong throws (`TypeError` for the wrong kind of value, `RangeError` for a value out of its range) and the call changes nothing (a line that was there stays as it was): `nxaiTick: order lineWidth 20 is not a number above 0 and at most 16`, `order lineStyle "wavy" is not one of solid, dashed, dotted`, `order color "blurple" is not a color such as '#f59e0b', …`, `order kind "oco" is not one of limit, stop, stop-limit, market, take-profit`.

The theme's `buy`, `sell`, `profit` and `loss` colors are the defaults. A line with `color` ignores them, and does not follow a change of theme.

## Take-profit

`kind: 'take-profit'` draws a dashed line in the `profit` color with the same box, drag and cancel button as other order lines. It is an order line like the others: the chart only draws it, and your code decides what a take-profit means and sends it to a broker. To put a stop-loss and a take-profit on a position instead, use the `stop` and `target` of a position line.

## Confirm a drag

Without `confirmDrag`, a line stays where it was dropped and your code sets it again, or not. With it:

1. While the user drags, the chart reports `order:moving` on every move.
2. On release, `order:drag` has `phase: 'done'` and the final price. The line **stays at the dropped price** until you answer.
3. `chart.trading.acceptDrag(id)` keeps the price: the line is set again with the new price (the same as calling `setOrder` with it). `chart.trading.rejectDrag(id)` sets the line again as it was before the drag, so it jumps back.
4. A second answer to the same drop does nothing. Calling `setOrder` for the line forgets the drop, so a later `acceptDrag` does nothing.
5. `acceptDrag` and `rejectDrag` do nothing for a line without `confirmDrag`, and when there has been no drop. Escape during a drag gives `phase: 'cancelled'` and the line goes back by itself.
6. A position line takes `confirmDrag` too, for its stop-loss and take-profit: answer with `acceptDrag(id, 'position')` or `rejectDrag(id, 'position')`. The second argument is `'order'` by default.

The question can be asynchronous: send the order to your broker and answer when it replies. The line shows the dropped price in the meantime.

## Events

| Event | Value | When |
|---|---|---|
| `order:moving` | `{ id, which, price, phase: 'moving' }` | An order line is being dragged: where it is now, on every move. |
| `order:drag` | `{ id, which, price, phase }` | The drag ended: `phase` is `'done'` or `'cancelled'`. |
| `position:moving`, `position:drag` | the same, with `which` `'stop'` or `'target'` | The same for the levels of a position line. |

`which` is `'price'` or `'price2'` for an order. Use `*:moving` for a live label, and `*:drag` for the end of the drag.

## Pitfalls

- **Answering from `order:moving`.** `acceptDrag` and `rejectDrag` apply to a drop, which exists after `order:drag` with `'done'`. Calling them earlier does nothing.
- **Using `confirmDrag` and never answering.** The line stays at the dropped price while your broker never learns of it. Always answer, also on errors, with the price that is really in force.
- **Sending an order change from `order:moving`.** It fires on every pointer move, many times a second. Use it to show a number; send the change on `'done'`.
- **`extendLeft: false` without `since`.** The field says where the line starts; give it the time the order was placed.
- **Text too long.** `label` and `qty` are at most 64 bytes of UTF-8; a Persian or Chinese character takes two or three.
- **Expecting a colored line to follow the theme.** A line with its own `color` keeps it in both themes. Choose colors that read on both, or set the order again on a theme change.

## Related

- [Show and drag order and position lines](order-lines.md)
- [Trade on a simulated account](paper-broker.md)
- [Switch themes](../20-chart/themes.md)
- [Practice trading during a replay](../60-replay/with-trading.md)
