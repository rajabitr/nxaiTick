# Add a simple moving average (SMA)

A line over the price that is the mean of the last `length` prices.

## Example

<!-- example: examples/guides/indicator-sma.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('sma', { length: 50 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A single line over the candles, smoother than the price and late by about half its length.

## Options

Kind 1, name `'sma'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `20` | 1 to 10000 | How many bars the mean covers, including the current one. |
| `source` | choice | `'close'` | `'close'`, `'open'`, `'high'`, `'low'`, `'hl2'`, `'hlc3'`, `'ohlc4'`, `'hlcc4'` | The price the indicator reads: `close`, `open`, `high`, `low`, `hl2` (high + low) / 2, `hlc3` (high + low + close) / 3, `ohlc4` (open + high + low + close) / 4, or `hlcc4` (high + low + close + close) / 4. |

All inputs at their defaults:

```js
chart.addIndicator('sma', { length: 20, source: 'close' });
```

Parameters by position, in the order of the table: `chart.addIndicator('sma', [20, 'close'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `sma` | line | The mean. |

The plot names, in order, are `sma`. Style one with `handle.style('sma', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

SMA(t) = (x(t) + x(t−1) + … + x(t−n+1)) / n, with n = `length` and x the chosen source.

The running sum is kept with compensated (Neumaier) addition, so it does not drift however long the series is. A change of the last bar costs the same as a new bar.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length` − 1 (the first bar of the series is bar 0). Before it there is no value, so the line starts later.
- `length: 1` draws the source itself.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- A long `length` on a short series draws nothing: with 100 bars and `length: 200` no bar has a value.
- The legend and the line are the mean of the source you pick (`close` by default), not of the candle body.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Exponential moving average (EMA)](ema.md)
- [Weighted moving average (WMA)](wma.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
