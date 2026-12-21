# Add on-balance volume (OBV)

A running total of volume that goes up on bars that close higher and down on bars that close lower.

## Example

<!-- example: examples/guides/indicator-obv.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('obv');
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with one line that rises with buying volume and falls with selling volume.

## Options

Kind 20, name `'obv'`. It takes no inputs.

Call it as `chart.addIndicator('obv')`.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `obv` | line | The running total. |

The plot names, in order, are `obv`. Style one with `handle.style('obv', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

OBV starts at 0 on the first bar. For each next bar: if the close is above the previous close, add the bar's volume; if below, subtract it; if equal, keep the total.

The total is added with compensation, so it does not drift over a long series.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- No warm-up: the value is 0 on bar 0.
- There are no inputs.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- The height of the line means nothing by itself, only its direction and its agreement with the price. A different first bar shifts the whole line.
- Data without volume gives a flat line at 0.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Volume pane](volume.md)
- [Money flow index (MFI)](mfi.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
