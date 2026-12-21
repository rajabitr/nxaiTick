# Add a weighted moving average (WMA)

A line over the price that gives the newest bar the most weight, falling in a straight line to the oldest.

## Example

<!-- example: examples/guides/indicator-wma.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('wma', { length: 20 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A single line over the candles, closer to the price than a simple average of the same length.

## Options

Kind 3, name `'wma'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `length` | whole number | `20` | 1 to 10000 | How many bars the average covers. |
| `source` | choice | `'close'` | `'close'`, `'open'`, `'high'`, `'low'`, `'hl2'`, `'hlc3'`, `'ohlc4'`, `'hlcc4'` | The price the indicator reads: `close`, `open`, `high`, `low`, `hl2` (high + low) / 2, `hlc3` (high + low + close) / 3, `ohlc4` (open + high + low + close) / 4, or `hlcc4` (high + low + close + close) / 4. |

All inputs at their defaults:

```js
chart.addIndicator('wma', { length: 20, source: 'close' });
```

Parameters by position, in the order of the table: `chart.addIndicator('wma', [20, 'close'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `wma` | line | The average. |

The plot names, in order, are `wma`. Style one with `handle.style('wma', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

WMA(t) = (1 · x(t−n+1) + 2 · x(t−n+2) + … + n · x(t)) / (n · (n + 1) / 2), with n = `length`.

The weights 1, 2, …, n run from the oldest price to the newest. The core keeps the weighted sum and the plain sum of the window and updates both in constant time, with exact products and compensated sums.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first value is on bar `length` − 1.
- `length: 1` draws the source itself.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- A WMA is not an EMA. Its weights end at the oldest bar of the window; an EMA never forgets completely.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Simple moving average (SMA)](sma.md)
- [Exponential moving average (EMA)](ema.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
