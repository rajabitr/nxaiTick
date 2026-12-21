# Add MACD

The difference of a fast and a slow moving average, with a signal line and a histogram of their gap.

## Example

<!-- example: examples/guides/indicator-macd.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('macd', { fast: 12, slow: 26, signal: 9 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with the MACD and signal lines, a histogram around a dashed zero line.

## Options

Kind 15, name `'macd'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `fast` | whole number | `12` | 1 to 10000 | Length of the fast EMA. Must be less than `slow`. |
| `slow` | whole number | `26` | 1 to 10000 | Length of the slow EMA. |
| `signal` | whole number | `9` | 1 to 10000 | Length of the EMA of the MACD line. |
| `source` | choice | `'close'` | `'close'`, `'open'`, `'high'`, `'low'`, `'hl2'`, `'hlc3'`, `'ohlc4'`, `'hlcc4'` | The price the indicator reads: `close`, `open`, `high`, `low`, `hl2` (high + low) / 2, `hlc3` (high + low + close) / 3, `ohlc4` (open + high + low + close) / 4, or `hlcc4` (high + low + close + close) / 4. |
| `seed` | choice | `'sma'` | `'sma'`, `'first'` | How each EMA starts: `sma` (the mean of its first inputs) or `first` (from the first input). As for the EMA. |

All inputs at their defaults:

```js
chart.addIndicator('macd', { fast: 12, slow: 26, signal: 9, source: 'close', seed: 'sma' });
```

Parameters by position, in the order of the table: `chart.addIndicator('macd', [12, 26, 9, 'close', 'sma'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `macd` | line | EMA(fast) − EMA(slow). |
| `signal` | line | The EMA of the MACD line. |
| `histogram` | histogram | MACD − signal, as bars from zero. |
| `zero` | level | A dashed line at 0. |

The plot names, in order, are `macd`, `signal`, `histogram`, `zero`. Style one with `handle.style('macd', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend. The levels (`zero`) are dashed lines at fixed values in the level color; you can style or hide them, not move them.

## How it is computed

macd(t) = EMA(x, fast) − EMA(x, slow); signal(t) = EMA(macd, signal); histogram(t) = macd(t) − signal(t). Every EMA has α = 2 / (n + 1).

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- `seed: 'sma'`: the MACD line starts on bar `slow` − 1 and the signal on bar `slow` + `signal` − 2; the histogram starts with the signal. `seed: 'first'`: all three start on bar 0.
- `fast` not less than `slow` is refused with error code 6: "macd: fast must be less than slow".
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- The inputs are given as `fast`, `slow`, `signal` in that order when you pass an array: `[12, 26, 9]`.
- If you change only `fast` to a value above `slow`, the whole call is refused and the indicator keeps its old parameters.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Exponential moving average (EMA)](ema.md)
- [Relative strength index (RSI)](rsi.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
