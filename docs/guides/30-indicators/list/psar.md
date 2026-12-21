# Add Parabolic SAR

A dot for each bar that trails the price and flips side when the price touches it.

## Example

<!-- example: examples/guides/indicator-psar.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('psar');
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

Dots under the candles in an up-trend and over them in a down-trend, moving closer to the price as the trend ages.

## Options

Kind 8, name `'psar'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `start` | number | `0.02` | 0 to 1 | The acceleration factor at the start of a trend, 0 to 1. |
| `increment` | number | `0.02` | 0 to 1 | How much the factor grows each time the trend makes a new extreme, 0 to 1. |
| `max` | number | `0.2` | 0 to 1 | The largest the factor can be, 0 to 1. `start` may not exceed `max`. |

All inputs at their defaults:

```js
chart.addIndicator('psar', { start: 0.02, increment: 0.02, max: 0.2 });
```

Parameters by position, in the order of the table: `chart.addIndicator('psar', [0.02, 0.02, 0.2])`. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `sar` | dots | The stop-and-reverse price. One square dot per bar, twice the line width wide. |

The plot names, in order, are `sar`. Style one with `handle.style('sar', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

Wilder's definition. On the second bar the trend is up if the close rose and down otherwise; the first SAR is the lowest low (up) or highest high (down) of the two bars, and the extreme point (EP) is the opposite extreme.

Each bar: SAR ← SAR + AF · (EP − SAR). In an up-trend the SAR may not be above the lows of the two previous bars. If the low goes below the SAR, the trend reverses: the SAR becomes the larger of the EP and the bar's high, and AF returns to `start`. Otherwise a new high becomes the EP and AF grows by `increment`, up to `max`. A down-trend is the mirror image.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar 1, the second bar.
- `start` larger than `max` is refused with error code 6: "psar: start may not exceed max".
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- The defaults are Wilder's: 0.02, 0.02, 0.2. A larger `start` makes the dots hug the price and flip more often.
- Dots are not joined. Use `style` with a larger `width` for bigger dots.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [SuperTrend](supertrend.md)
- [Average true range (ATR)](atr.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
