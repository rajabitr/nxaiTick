# Add, resize and remove panes

Stack more panes under the price, put indicators in them, share out the height, and let the user drag the separators.

## Example

<!-- example: examples/guides/panes.html -->
```html
<div id="chart" style="height: 500px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  const pane = chart.addPane(1);                       // a new pane below the price, height weight 1
  chart.addIndicator('rsi', { length: 14 }, { pane });  // RSI in it, instead of a pane of its own
  chart.addIndicator('atr', { length: 14 }, { pane: chart.addPane(1) });
  chart.setPaneWeights({ 0: 4 });                       // the main pane takes 4 shares, the others 1 each
</script>
```

The page makes two panes with `addPane`, puts an RSI in the first and an ATR in the second, and gives the main pane four shares of the height against one for each of the others.

## Result

The candles in the top pane, taking 4/6 of the height, then an RSI pane and an ATR pane of 1/6 each, with one time axis under the lowest. The user can drag a separator to move height between the two panes next to it.

## Options

| Call | Meaning |
|---|---|
| `chart.addPane(weight?)` | Adds a pane below the others. `weight` is its share of the height, a number above 0 and finite; default 1. Returns the pane's id at once. |
| `chart.removePane(pane)` | Removes the pane and every source in it. The main pane, 0, cannot be removed. |
| `chart.setPaneWeights({ [pane]: weight, … })` | Sets the shares of some panes. A pane that is not listed keeps its weight. |
| `chart.addIndicator(name, params, { pane, side })` | Puts an indicator in a pane. `pane` is a pane id, or a source handle meaning "the pane that source is in". `side` is `'right'` (default) or `'left'`: which price scale of the pane it uses. |
| `chart.addCompare`, `registerIndicator` | Compare series and custom indicators take the same `{ pane, side }`. |

**The main pane** has the id 0 and a weight of 3. It holds the candles and the volume. A pane's height is its weight divided by the sum of all weights.

**Pane ids.** A pane id is a number the chart hands out. `addPane` returns it. Do not assume 1, 2, 3: ids are shared with the ids of indicators, and an indicator's own pane takes the id of the indicator. After the chart is ready you can read the pane of a source with `handle.pane`.

**A pane an indicator makes for itself.** An oscillator (RSI, MACD, ATR and the others that are not drawn over the price) added with no `pane` gets a new pane at the bottom with a weight of 1. That pane is removed with the last source in it. A pane you make with `addPane` stays until you call `removePane`, even when it has no source left. An overlay indicator added with no `pane` goes into the main pane.

**Height rules.** A pane is never less than 24 CSS pixels high while the plot area is high enough for that; when it is not, every pane shrinks in proportion. A chart has at most 32 panes.

**Two scales per pane.** Each pane has a right and a left price scale. The right axis is always shown. The left axis is shown, in every pane, once any source in any pane uses the left scale. Each scale fits itself to every source on it. See [Use linear, log, percent and indexed scales](price-scales.md).

**The crosshair** draws its vertical line through every pane, and its horizontal line and price label in the pane under the pointer. The legend of each pane, at its top left, lists its sources with their values at the crosshair, or at the last bar.

## By code and by pointer

| Task | Pointer | Code |
|---|---|---|
| Move height between two panes | Drag the separator between them (within 4 CSS pixels of the line). Their weights change; the sum of all weights stays. | `chart.setPaneWeights({ 0: 4, [rsi.pane]: 1 })` |
| Add a pane | Not available. | `chart.addPane(weight)` |
| Remove a pane | Not available. | `chart.removePane(pane)` |
| Remove an indicator and its pane | Not available. | `handle.remove()` |

Wait for `await chart.ready` before you read `handle.pane`; it is `undefined` until the chart has started. Pane ids from `addPane` are valid at once.

## Events

None. Mistakes, such as removing the main pane or a pane that does not exist, are reported through the chart's `error` event as an `Error` with a message (no `source` or `code`), or to the console if nobody listens. See [Listen to chart events](events.md).

## Pitfalls

- **Computing weights from `handle.pane` too early.** `setPaneWeights({ [rsi.pane]: 1 })` before the chart is ready uses `undefined`. Use `await chart.ready`, or make the pane with `addPane` and keep its id.
- **Removing an indicator that was placed in your pane and expecting the pane to go.** Only a pane the chart made for an indicator goes with it. A pane from `addPane` stays, empty.
- **A weight of 0 or less, or `NaN`.** It is reported as `pane weight 0 is not a number above 0`, and nothing changes.
- **Removing a pane and then using a handle from it.** Every source in it is gone: its handle does nothing, and `handle.pane` is `undefined`.
- **Dragging a separator and then calling `setPaneWeights` for only one pane.** The pane you list gets its new weight; the user's weights for the others stay. The result is shares of a new sum.

## Related

- [Add, configure and remove an indicator](../30-indicators/add-indicator.md)
- [Use linear, log, percent and indexed scales](price-scales.md)
- [Listen to chart events](events.md)
- [Chart, pane, series, scale, drawing: the five words to know](../00-start/concepts.md)
