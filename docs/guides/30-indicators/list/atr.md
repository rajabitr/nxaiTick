# Add the average true range (ATR)

A line that shows how far the price moves in a bar, in price units.

## Example

<!-- example: examples/guides/indicator-atr.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('atr', { length: 14 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with one line that rises when bars are large and falls when they are small.

## Options

Kind 17, name `'atr'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `14` | 1 to 10000 | Bars the true range is averaged over. |
| `smoothing` | choice | `'wilder'` | `'wilder'`, `'sma'`, `'ema'` | How the average is smoothed: `wilder` (Wilder's average with α = 1/length, seeded with the simple average of the first `length` values), `sma` (a simple average of the last `length` values) or `ema` (α = 2 / (length + 1), seeded the same way). |

All inputs at their defaults:

```js
chart.addIndicator('atr', { length: 14, smoothing: 'wilder' });
```

Parameters by position, in the order of the table: `chart.addIndicator('atr', [14, 'wilder'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `atr` | line | The average true range, in price units. |

The plot names, in order, are `atr`. Style one with `handle.style('atr', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

true range(t) = the largest of high − low, |high − previous close| and |low − previous close|. For the first bar it is high − low.

`wilder`: the first ATR is the mean of the first `length` true ranges, then ATR(t) = ATR(t−1) + (TR(t) − ATR(t−1)) / n. `sma` is the simple average of the last n. `ema` has α = 2 / (n + 1), seeded with the mean of the first n.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length` − 1 for all three smoothings.
- The scale is in price units, so ATRs of two symbols cannot be compared by height.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- The ATR is not a percentage. A value of 2 on a 20,000 price and on a 20 price are very different volatilities.
- The line is in its own pane. To use the ATR as a band, see Keltner Channels or SuperTrend.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Keltner Channels](keltner.md)
- [SuperTrend](supertrend.md)
- [ADX and directional indicators](adx.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
