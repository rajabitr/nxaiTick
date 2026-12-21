# Add an exponential moving average (EMA)

A line over the price that weights recent prices more than old ones.

## Example

<!-- example: examples/guides/indicator-ema.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('ema', { length: 21 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A single line over the candles that follows the price more closely than a simple average of the same length.

## Options

Kind 2, name `'ema'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `20` | 1 to 10000 | The span of the average. It sets α = 2 / (length + 1). |
| `source` | choice | `'close'` | `'close'`, `'open'`, `'high'`, `'low'`, `'hl2'`, `'hlc3'`, `'ohlc4'`, `'hlcc4'` | The price the indicator reads: `close`, `open`, `high`, `low`, `hl2` (high + low) / 2, `hlc3` (high + low + close) / 3, `ohlc4` (open + high + low + close) / 4, or `hlcc4` (high + low + close + close) / 4. |
| `seed` | choice | `'sma'` | `'sma'`, `'first'` | How the first value is chosen: `sma` (the mean of the first `length` prices, the textbook start) or `first` (start from the first price, so there is a value on every bar). |

All inputs at their defaults:

```js
chart.addIndicator('ema', { length: 20, source: 'close', seed: 'sma' });
```

Parameters by position, in the order of the table: `chart.addIndicator('ema', [20, 'close', 'sma'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `ema` | line | The average. |

The plot names, in order, are `ema`. Style one with `handle.style('ema', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

EMA(t) = α · x(t) + (1 − α) · EMA(t−1), with α = 2 / (n + 1) and n = `length`.

With `seed: 'sma'` the first EMA is the simple average of the first n prices and the formula takes over from the next bar. With `seed: 'first'` the first EMA is the first price.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- `seed: 'sma'`: the first value is on bar `length` − 1. `seed: 'first'`: on bar 0.
- The two seeds converge after a few multiples of `length` bars; the early values differ.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- Comparing with another platform and seeing small differences at the left edge: check its seed. The values agree once the seed has faded.
- A very long `length` is slow to react: α is small.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Simple moving average (SMA)](sma.md)
- [MACD](macd.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
