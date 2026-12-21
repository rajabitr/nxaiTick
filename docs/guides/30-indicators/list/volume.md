# Add a volume pane

The volume of each bar as columns in a pane of its own, with a moving average of the volume.

## Example

<!-- example: examples/guides/indicator-volume.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('volume', { ma_length: 20 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with one column for each bar, in the volume colors by direction, and a line for the average volume.

## Options

Kind 13, name `'volume'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `ma_length` | whole number | `20` | 1 to 10000 | Bars of the simple moving average of the volume. |

All inputs at their defaults:

```js
chart.addIndicator('volume', { ma_length: 20 });
```

Parameters by position, in the order of the table: `chart.addIndicator('volume', [20])`. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `volume` | columns | The bar's volume, from the bottom of the pane. Colored by the direction of the bar in the volume colors. |
| `ma` | line | The simple moving average of the volume. |

The plot names, in order, are `volume`, `ma`. Style one with `handle.style('volume', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

volume(t) = the volume of bar t; ma(t) = (volume(t) + … + volume(t−n+1)) / n, with n = `ma_length`.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- `volume` has a value on every bar. `ma` starts on bar `ma_length` − 1.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- The main pane already draws a volume histogram at the bottom. This indicator is a second, separate view with the average; it does not replace the first one, and removing it does not remove the first.
- The legend shows volume as the readout does (`4.44K`), not with price decimals.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [On-balance volume (OBV)](obv.md)
- [Volume profile](vp.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
