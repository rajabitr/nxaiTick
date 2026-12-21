# Add Williams %R

A line from 0 to −100 that shows where the close is inside the recent high-low range.

## Example

<!-- example: examples/guides/indicator-willr.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('willr', { length: 14 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with the %R line and dashed levels at −20 and −80.

## Options

Kind 22, name `'willr'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `14` | 1 to 10000 | Bars of the high-low range. |

All inputs at their defaults:

```js
chart.addIndicator('willr', { length: 14 });
```

Parameters by position, in the order of the table: `chart.addIndicator('willr', [14])`. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `r` | line | %R, from 0 (the close is at the highest high) to −100 (at the lowest low). |
| `overbought` | level | A dashed line at −20. |
| `oversold` | level | A dashed line at −80. |

The plot names, in order, are `r`, `overbought`, `oversold`. Style one with `handle.style('r', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend. The levels (`overbought`, `oversold`) are dashed lines at fixed values in the level color; you can style or hide them, not move them.

## How it is computed

%R = −100 · (highest high − close) / (highest high − lowest low) over the last `length` bars.

It is the raw %K of the stochastic oscillator minus 100.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length` − 1.
- When the highest high equals the lowest low (a flat window) the value is −50.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- The scale is negative. Overbought is near 0, not near 100.
- The plot is named `r`, not `willr`: `style('r', …)`.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Stochastic oscillator](stoch.md)
- [Relative strength index (RSI)](rsi.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
