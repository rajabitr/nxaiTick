# Add the money flow index (MFI)

A line from 0 to 100, like the RSI but weighted by volume.

## Example

<!-- example: examples/guides/indicator-mfi.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('mfi', { length: 14 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with the MFI line and dashed levels at 80 and 20.

## Options

Kind 21, name `'mfi'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `14` | 1 to 10000 | Bars of the money flow sums. |

All inputs at their defaults:

```js
chart.addIndicator('mfi', { length: 14 });
```

Parameters by position, in the order of the table: `chart.addIndicator('mfi', [14])`. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `mfi` | line | The index, 0 to 100. |
| `overbought` | level | A dashed line at 80. |
| `oversold` | level | A dashed line at 20. |

The plot names, in order, are `mfi`, `overbought`, `oversold`. Style one with `handle.style('mfi', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend. The levels (`overbought`, `oversold`) are dashed lines at fixed values in the level color; you can style or hide them, not move them.

## How it is computed

tp = (high + low + close) / 3 and flow = tp · volume. A bar's flow is positive if tp is above the previous bar's, negative if below, and neither if equal.

MFI = 100 · Σ positive flow / (Σ positive flow + Σ negative flow) over the last `length` bars.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length`.
- When both sums are 0 the value is 50.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- There is no `source` input: it always uses the typical price.
- Data without volume gives 50 everywhere.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Relative strength index (RSI)](rsi.md)
- [On-balance volume (OBV)](obv.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
