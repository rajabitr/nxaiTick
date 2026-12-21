# Add Bollinger Bands

A moving average with a band above and below it, `mult` standard deviations away.

## Example

<!-- example: examples/guides/indicator-bb.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('bb', { length: 20, mult: 2 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

Three lines over the candles with a translucent fill between the upper and the lower one. The bands widen when the price is volatile and narrow when it is calm.

## Options

Kind 5, name `'bb'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `20` | 1 to 10000 | The window of the average and of the deviation. |
| `mult` | number | `2` | 0 to 100 | How many standard deviations the bands are from the middle. A number, not only a whole one. |
| `source` | choice | `'close'` | `'close'`, `'open'`, `'high'`, `'low'`, `'hl2'`, `'hlc3'`, `'ohlc4'`, `'hlcc4'` | The price the indicator reads: `close`, `open`, `high`, `low`, `hl2` (high + low) / 2, `hlc3` (high + low + close) / 3, `ohlc4` (open + high + low + close) / 4, or `hlcc4` (high + low + close + close) / 4. |
| `deviation` | choice | `'population'` | `'population'`, `'sample'` | Which standard deviation: `population` (divide by `length`, as John Bollinger defines it) or `sample` (divide by `length` − 1). |

All inputs at their defaults:

```js
chart.addIndicator('bb', { length: 20, mult: 2, source: 'close', deviation: 'population' });
```

Parameters by position, in the order of the table: `chart.addIndicator('bb', [20, 2, 'close', 'population'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `middle` | line | The simple moving average of the source. |
| `upper` | line | The middle plus `mult` deviations. |
| `lower` | line | The middle minus `mult` deviations. |
| `fill` | fill | A translucent area between `upper` and `lower`, in the color of `upper`. |

The plot names, in order, are `middle`, `upper`, `lower`, `fill`. Style one with `handle.style('middle', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

middle = SMA(source, n); σ = the standard deviation of the last n prices; upper = middle + m · σ; lower = middle − m · σ.

σ = √(Σ (x − middle)² / n) for `population`, and the same with n − 1 for `sample`. The core keeps shifted sums, so the result stays exact on prices near 1e-7 and on windows that do not change.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length` − 1.
- On a flat window (every price equal) σ is exactly 0, so the three lines meet.
- `deviation: 'sample'` with `length: 1` is refused with error code 6: "the sample deviation needs a length of at least 2".
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- `mult` is the number of deviations, not a percentage.
- The legend shows one number for each line, not for the fill.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Keltner Channels](keltner.md)
- [Donchian Channels](donchian.md)
- [Simple moving average (SMA)](sma.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
