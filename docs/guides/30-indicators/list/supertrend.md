# Add SuperTrend

A trailing line that sits below the price in an up-trend and above it in a down-trend, and flips when the price crosses it.

## Example

<!-- example: examples/guides/indicator-supertrend.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('supertrend', { length: 10, mult: 3 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A line that changes between two colors: the `up` plot under the candles while the trend is up, the `down` plot over them while it is down.

## Options

Kind 7, name `'supertrend'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `10` | 1 to 10000 | Bars of the average true range. |
| `mult` | number | `3` | 0 to 100 | How many average true ranges the line is from the middle of the bar. A number, 0 to 100. |
| `smoothing` | choice | `'wilder'` | `'wilder'`, `'sma'`, `'ema'` | How the average is smoothed: `wilder` (Wilder's average with α = 1/length, seeded with the simple average of the first `length` values), `sma` (a simple average of the last `length` values) or `ema` (α = 2 / (length + 1), seeded the same way). |

All inputs at their defaults:

```js
chart.addIndicator('supertrend', { length: 10, mult: 3, smoothing: 'wilder' });
```

Parameters by position, in the order of the table: `chart.addIndicator('supertrend', [10, 3, 'wilder'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `up` | line | The lower band, while the trend is up. Missing while it is down. |
| `down` | line | The upper band, while the trend is down. Missing while it is up. |

The plot names, in order, are `up`, `down`. Style one with `handle.style('up', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

With hl2 = (high + low) / 2 and the ATR of `length` bars: basic upper = hl2 + m · ATR, basic lower = hl2 − m · ATR.

The final upper band only moves down: it takes the basic upper band when that is lower, or when the previous close was above the previous final upper band; otherwise it keeps its value. The final lower band only moves up, the same way.

In a down-trend the trend turns up when the close is above the final upper band. In an up-trend it turns down when the close falls below the final lower band.

The line is the final lower band while the trend is up, and the final upper band while it is down.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length` − 1, the first bar with an ATR. The trend starts as a down-trend, so the first value is in `down`.
- The two plots never have a value on the same bar. The line breaks where the trend flips.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- `mult: 0` puts the line on hl2 and flips on almost every bar.
- The flip bar is the first bar of the new trend; there the old plot ends and the new one starts, with a jump between them.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Average true range (ATR)](atr.md)
- [Parabolic SAR](psar.md)
- [Keltner Channels](keltner.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
