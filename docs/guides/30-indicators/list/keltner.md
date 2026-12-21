# Add Keltner Channels

An exponential moving average with a band above and below it, `mult` average true ranges away.

## Example

<!-- example: examples/guides/indicator-keltner.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('keltner', { length: 20, mult: 2, atr_length: 10 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

Three lines over the candles with a translucent fill between the outer two. The band width follows the average true range.

## Options

Kind 10, name `'keltner'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `20` | 1 to 10000 | Bars of the EMA of the close. |
| `mult` | number | `2` | 0 to 100 | How many average true ranges the bands are from the middle. A number, 0 to 100. |
| `atr_length` | whole number | `10` | 1 to 10000 | Bars of the average true range. |
| `smoothing` | choice | `'wilder'` | `'wilder'`, `'sma'`, `'ema'` | How the average is smoothed: `wilder` (Wilder's average with α = 1/length, seeded with the simple average of the first `length` values), `sma` (a simple average of the last `length` values) or `ema` (α = 2 / (length + 1), seeded the same way). |

All inputs at their defaults:

```js
chart.addIndicator('keltner', { length: 20, mult: 2, atr_length: 10, smoothing: 'wilder' });
```

Parameters by position, in the order of the table: `chart.addIndicator('keltner', [20, 2, 10, 'wilder'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `middle` | line | The EMA of the close. |
| `upper` | line | The middle plus `mult` times the ATR. |
| `lower` | line | The middle minus `mult` times the ATR. |
| `fill` | fill | A translucent area between `upper` and `lower`, in the color of `upper`. |

The plot names, in order, are `middle`, `upper`, `lower`, `fill`. Style one with `handle.style('middle', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

middle(t) = EMA(close, `length`), seeded with the simple average of the first `length` closes; ATR as in the ATR guide with `atr_length` and `smoothing`.

upper = middle + m · ATR; lower = middle − m · ATR.

This is the modern form (EMA 20, ATR 10, multiplier 2), not the original with a moving average of the typical price.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The middle starts on bar `length` − 1. The bands need the ATR as well and start on bar max(`length`, `atr_length`) − 1; if `atr_length` is the larger, the middle line begins before the bands.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- There is no `source` input: the middle is always the EMA of the close.
- Do not mix it up with Bollinger Bands: those use a standard deviation, these an average true range.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Bollinger Bands](bb.md)
- [Average true range (ATR)](atr.md)
- [Donchian Channels](donchian.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
