# Add the relative strength index (RSI)

A line from 0 to 100 that says how strongly the price has risen compared with how strongly it has fallen.

## Example

<!-- example: examples/guides/indicator-rsi.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('rsi', { length: 14, ma: 'sma', ma_length: 14 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with the RSI line, a second line that is the 14-bar simple average of the RSI, and two dashed levels at 70 and 30.

## Options

Kind 14, name `'rsi'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `14` | 1 to 10000 | How many price changes the averages cover. |
| `source` | choice | `'close'` | `'close'`, `'open'`, `'high'`, `'low'`, `'hl2'`, `'hlc3'`, `'ohlc4'`, `'hlcc4'` | The price the indicator reads: `close`, `open`, `high`, `low`, `hl2` (high + low) / 2, `hlc3` (high + low + close) / 3, `ohlc4` (open + high + low + close) / 4, or `hlcc4` (high + low + close + close) / 4. |
| `smoothing` | choice | `'wilder'` | `'wilder'`, `'sma'`, `'ema'` | How the average is smoothed: `wilder` (Wilder's average with α = 1/length, seeded with the simple average of the first `length` values), `sma` (a simple average of the last `length` values) or `ema` (α = 2 / (length + 1), seeded the same way). |
| `ma` | choice | `'none'` | `'none'`, `'sma'`, `'ema'`, `'wilder'` | A moving average of the RSI, drawn as the plot `ma`. `'none'` switches it off. |
| `ma_length` | whole number | `14` | 1 to 10000 | How many RSI values the `ma` covers. Used only when `ma` is not `'none'`. |

All inputs at their defaults:

```js
chart.addIndicator('rsi', { length: 14, source: 'close', smoothing: 'wilder', ma: 'none', ma_length: 14 });
```

Parameters by position, in the order of the table: `chart.addIndicator('rsi', [14, 'close', 'wilder', 'none', 14])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `rsi` | line | The index, 0 to 100. |
| `overbought` | level | A dashed line at 70. |
| `oversold` | level | A dashed line at 30. |
| `ma` | line | The moving average of the RSI. Off while `ma` is `'none'`: nothing is drawn and its value is NaN. |

The plot names, in order, are `rsi`, `overbought`, `oversold`, `ma`: the optional output comes after the levels. `handle.values()` has two columns, `rsi` and `ma` (`plots()` gives each plot's `column`). Style one with `handle.style('rsi', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend. The levels (`overbought`, `oversold`) are dashed lines at fixed values in the level color; you can style or hide them, not move them.

## How it is computed

change(t) = x(t) − x(t−1). gain = the average of the rises (a fall counts as 0), loss = the average of the falls.

RSI = 100 · gain / (gain + loss), which equals 100 − 100 / (1 + gain / loss).

The averages are seeded with the mean of the first `length` changes. `wilder` is Wilder's original; `sma` is Cutler's RSI.

`ma` averages the RSI values over `ma_length`: `sma` a simple average, `ema` with α = 2 / (ma_length + 1), `wilder` with α = 1 / ma_length; the last two are seeded with the mean of the first `ma_length` RSI values.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length` (the first bar has no change, so `length` changes end on bar `length`).
- On a flat window, where gain and loss are both 0, the value is 50.
- The `ma` starts on bar `length` + `ma_length` − 1.
- The levels are fixed at 70 and 30. You can style or hide them but not move them.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- A different value from another platform at the left edge is usually the smoothing: Wilder's average needs a long run to forget its seed.
- Pass `smoothing: 'sma'` for a result that depends only on the last `length` changes.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Stochastic oscillator](stoch.md)
- [Stochastic RSI](stochrsi.md)
- [Money flow index (MFI)](mfi.md)
- [Commodity channel index (CCI)](cci.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
