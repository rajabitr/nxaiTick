# Add the stochastic oscillator

Two lines from 0 to 100 that show where the close is inside the recent high-low range.

## Example

<!-- example: examples/guides/indicator-stoch.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('stoch', { k_length: 14, k_smooth: 3, d_length: 3 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with the %K and %D lines and dashed levels at 80 and 20.

## Options

Kind 16, name `'stoch'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `k_length` | whole number | `14` | 1 to 10000 | Bars of the high-low range. |
| `k_smooth` | whole number | `1` | 1 to 10000 | Bars of the simple average that smooths %K. 1 is the fast stochastic, 3 the usual slow one. |
| `d_length` | whole number | `3` | 1 to 10000 | Bars of the simple average of %K that makes %D. |

All inputs at their defaults:

```js
chart.addIndicator('stoch', { k_length: 14, k_smooth: 1, d_length: 3 });
```

Parameters by position, in the order of the table: `chart.addIndicator('stoch', [14, 1, 3])`. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `k` | line | %K, 0 to 100. |
| `d` | line | %D, the average of %K. |
| `overbought` | level | A dashed line at 80. |
| `oversold` | level | A dashed line at 20. |

The plot names, in order, are `k`, `d`, `overbought`, `oversold`. Style one with `handle.style('k', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend. The levels (`overbought`, `oversold`) are dashed lines at fixed values in the level color; you can style or hide them, not move them.

## How it is computed

raw %K = 100 · (close − lowest low) / (highest high − lowest low) over the last `k_length` bars.

%K = the simple average of raw %K over `k_smooth` bars; %D = the simple average of %K over `d_length` bars.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- %K starts on bar `k_length` + `k_smooth` − 2; %D on bar `k_length` + `k_smooth` + `d_length` − 3.
- When the highest high equals the lowest low (a flat window) the raw value is 50.
- The defaults are `k_smooth: 1`, the fast stochastic. Many platforms default to 3.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- If your reference platform shows the slow stochastic, pass `k_smooth: 3`.
- The levels are 80 and 20, not 70 and 30 as for the RSI.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Relative strength index (RSI)](rsi.md)
- [Williams %R](willr.md)
- [Commodity channel index (CCI)](cci.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
