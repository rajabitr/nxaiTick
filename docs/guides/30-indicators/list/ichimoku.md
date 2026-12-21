# Add the Ichimoku cloud

Five lines and a two-color cloud that mark the trend, support and resistance, with the cloud drawn ahead of the price.

## Example

<!-- example: examples/guides/indicator-ichimoku.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('ichimoku');
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

Conversion and base lines over the candles, the lagging line behind them, and a cloud that extends 25 bars past the last candle: one color where leading span A is above span B, the other where it is below.

## Options

Kind 6, name `'ichimoku'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `conversion` | whole number | `9` | 1 to 10000 | Bars of the conversion line (tenkan). |
| `base` | whole number | `26` | 1 to 10000 | Bars of the base line (kijun). |
| `span_b` | whole number | `52` | 1 to 10000 | Bars of leading span B. |
| `displacement` | whole number | `26` | 1 to 10000 | How far the cloud is shifted ahead and the lagging line back. The shift drawn is `displacement` − 1 bars: with the default 26, 25 bars, as most platforms draw it. |

All inputs at their defaults:

```js
chart.addIndicator('ichimoku', { conversion: 9, base: 26, span_b: 52, displacement: 26 });
```

Parameters by position, in the order of the table: `chart.addIndicator('ichimoku', [9, 26, 52, 26])`. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `conversion` | line | Midpoint of the highest high and lowest low over `conversion` bars. |
| `base` | line | The same over `base` bars. |
| `span_a` | line | Leading span A: the mean of `conversion` and `base`, drawn ahead. |
| `span_b` | line | Leading span B: the midpoint over `span_b` bars, drawn ahead. |
| `lagging` | line | The close, drawn back. |
| `cloud_up` | fill | The cloud where `span_a` is above `span_b`, in the color of `span_a`. |
| `cloud_down` | fill | The cloud where `span_b` is above `span_a`, in the color of `span_b`. |

The plot names, in order, are `conversion`, `base`, `span_a`, `span_b`, `lagging`, `cloud_up`, `cloud_down`. Style one with `handle.style('conversion', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

conversion(t) = (highest high + lowest low) / 2 over the last `conversion` bars; base(t) is the same over `base` bars; span B(t) the same over `span_b` bars.

span A(t) = (conversion(t) + base(t)) / 2; lagging(t) = close(t).

The data are not shifted. Each value belongs to the bar it was computed on, and the chart draws the spans `displacement` − 1 bars ahead and the lagging line the same distance back. Points past the last bar are placed where future bars would be.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- Each line starts on its own length: conversion on bar `conversion` − 1, base on `base` − 1, span B on `span_b` − 1. Span A needs both conversion and base. The lagging line has a value on every bar.
- Because of the shift, the cloud starts `displacement` − 1 bars after the bar it was computed on.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- The cloud needs room: scroll right past the last candle to see it. The chart keeps a margin of a few bars; the cloud can reach beyond it.
- The fill follows the lines. Hiding `span_a` and `span_b` with `style` does not hide the cloud; hide `cloud_up` and `cloud_down` too.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Donchian Channels](donchian.md)
- [SuperTrend](supertrend.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
