# Add the commodity channel index (CCI)

A line that measures how far the typical price is from its average, in units of the mean deviation.

## Example

<!-- example: examples/guides/indicator-cci.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('cci', { length: 20 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with the CCI line and dashed levels at 100 and −100.

## Options

Kind 19, name `'cci'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `20` | 1 to 10000 | Bars of the average and of the mean deviation. |
| `constant` | number | `0.015` | 0.000001 to 1 | The scaling constant, 0.000001 to 1. Lambert's 0.015 puts most values between −100 and 100. |
| `source` | choice | `'hlc3'` | `'close'`, `'open'`, `'high'`, `'low'`, `'hl2'`, `'hlc3'`, `'ohlc4'`, `'hlcc4'` | The price the indicator reads: `close`, `open`, `high`, `low`, `hl2` (high + low) / 2, `hlc3` (high + low + close) / 3, `ohlc4` (open + high + low + close) / 4, or `hlcc4` (high + low + close + close) / 4. Default `hlc3`, the typical price. |

All inputs at their defaults:

```js
chart.addIndicator('cci', { length: 20, constant: 0.015, source: 'hlc3' });
```

Parameters by position, in the order of the table: `chart.addIndicator('cci', [20, 0.015, 'hlc3'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `cci` | line | The index. It is not bounded. |
| `upper` | level | A dashed line at 100. |
| `lower` | level | A dashed line at −100. |

The plot names, in order, are `cci`, `upper`, `lower`. Style one with `handle.style('cci', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend. The levels (`upper`, `lower`) are dashed lines at fixed values in the level color; you can style or hide them, not move them.

## How it is computed

tp = the chosen price. CCI = (tp − SMA(tp)) / (constant · MD), where MD is the mean deviation: the average of |tp − SMA(tp)| over the window.

The mean deviation around a moving mean has no exact constant-time update, so CCI costs O(`length`) for each bar. With the default length that is about 20 subtractions.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length` − 1.
- When the mean deviation is 0 (a flat window) the value is 0.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- A very long `length` costs more per bar than the other indicators. It is still fast for lengths in the hundreds.
- The default source is `hlc3`, not `close`.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Relative strength index (RSI)](rsi.md)
- [Stochastic oscillator](stoch.md)
- [Bollinger Bands](bb.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
