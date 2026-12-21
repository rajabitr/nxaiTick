# Add the stochastic RSI

Two lines from 0 to 100 that show where the RSI is inside its own recent range: the stochastic oscillator applied to the RSI instead of the price.

## Example

<!-- example: examples/guides/indicator-stochrsi.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  const stochRsi = chart.addIndicator('stochrsi', { rsi_length: 14, stoch_length: 14, k_smooth: 3, d_length: 3 });
  stochRsi.values({ from: 399, count: 1 }).then(([[k], [d]]) => console.log('%K', k.toFixed(1), '%D', d.toFixed(1)));
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with the %K and %D lines and dashed levels at 80 and 20. The console shows both values at the last bar, each from 0 to 100.

## Options

Kind 23, name `'stochrsi'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `k_smooth` | whole number | `3` | 1 to 10000 | Values of the simple average that smooths %K. |
| `d_length` | whole number | `3` | 1 to 10000 | Values of the simple average of %K that makes %D. |
| `rsi_length` | whole number | `14` | 1 to 10000 | How many price changes the RSI covers. |
| `stoch_length` | whole number | `14` | 1 to 10000 | How many RSI values the high-low range covers. |
| `source` | choice | `'close'` | `'close'`, `'open'`, `'high'`, `'low'`, `'hl2'`, `'hlc3'`, `'ohlc4'`, `'hlcc4'` | The price the RSI reads, as for the [RSI](rsi.md). |

All inputs at their defaults:

```js
chart.addIndicator('stochrsi', { k_smooth: 3, d_length: 3, rsi_length: 14, stoch_length: 14, source: 'close' });
```

Parameters by position, in the order of the table: `chart.addIndicator('stochrsi', [3, 3, 14, 14, 'close'])`. The two smoothing lengths come first, as on most platforms. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `k` | line | %K, 0 to 100. |
| `d` | line | %D, the average of %K. |
| `overbought` | level | A dashed line at 80. |
| `oversold` | level | A dashed line at 20. |

The plot names, in order, are `k`, `d`, `overbought`, `oversold`. `handle.values()` has two columns, `k` and `d`; `handle.plots()` gives `column: 0` and `column: 1` for them and none for the levels. Style a plot with `handle.style('k', { color: '#f59e0b', width: 2 })`. The levels are dashed lines at fixed values in the level color; you can style or hide them, not move them.

## How it is computed

RSI = Wilder's RSI over `rsi_length` changes of `source`, as the [RSI](rsi.md) with its default smoothing.

raw = 100 · (RSI − lowest RSI) / (highest RSI − lowest RSI) over the last `stoch_length` RSI values.

%K = the simple average of raw over `k_smooth` values; %D = the simple average of %K over `d_length` values.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- %K starts on bar `rsi_length` + `stoch_length` + `k_smooth` − 2; %D on bar `rsi_length` + `stoch_length` + `k_smooth` + `d_length` − 3. With the defaults, bars 29 and 31.
- When the highest RSI equals the lowest (a range of 1e-9 RSI points or less) the raw value is 50. A flat price gives 50, not a line jumping between 0 and 100.
- The RSI inside is always Wilder's: there is no `smoothing` input.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Handle errors](../../00-start/errors.md).

## Pitfalls

- **The order of the inputs by position.** `k_smooth` and `d_length` come before the two lengths. Pass the inputs by name to be safe.
- **Comparing with the stochastic.** The [stochastic](stoch.md) reads the price; this one reads the RSI, so it reaches 0 and 100 far more often.
- **A mistake in the inputs does not throw.** Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Relative strength index (RSI)](rsi.md)
- [Stochastic oscillator](stoch.md)
- [Read indicator values by code](../read-values.md)
