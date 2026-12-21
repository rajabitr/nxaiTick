# Add Donchian Channels

The highest high and the lowest low of the last `length` bars, with their midpoint.

## Example

<!-- example: examples/guides/indicator-donchian.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('donchian', { length: 20 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

An upper and a lower line that move in steps with the price extremes, a middle line between them and a translucent fill.

## Options

Kind 9, name `'donchian'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `20` | 1 to 10000 | How many bars the highest high and lowest low cover, including the current one. |

All inputs at their defaults:

```js
chart.addIndicator('donchian', { length: 20 });
```

Parameters by position, in the order of the table: `chart.addIndicator('donchian', [20])`. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `middle` | line | The midpoint of upper and lower. |
| `upper` | line | The highest high. |
| `lower` | line | The lowest low. |
| `fill` | fill | A translucent area between `upper` and `lower`, in the color of `upper`. |

The plot names, in order, are `middle`, `upper`, `lower`, `fill`. Style one with `handle.style('middle', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

upper(t) = the highest high of the last n bars; lower(t) = the lowest low; middle(t) = (upper + lower) / 2, with n = `length`.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length` − 1.
- The window includes the current bar, so a new high or low is at once on the channel.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- A breakout signal ("the close is above the 20-bar high") needs the channel of the bars before the current one; here the current bar is part of the window.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Bollinger Bands](bb.md)
- [Keltner Channels](keltner.md)
- [Ichimoku cloud](ichimoku.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
