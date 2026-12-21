# Add the ADX and directional indicators

Three lines that say how strong the trend is (ADX) and which side leads (+DI and −DI).

## Example

<!-- example: examples/guides/indicator-adx.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('adx', { di_length: 14, adx_length: 14 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A new pane under the price with the ADX line and the +DI and −DI lines.

## Options

Kind 18, name `'adx'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `di_length` | whole number | `14` | 1 to 10000 | Bars of Wilder's smoothing of the true range and the directional movements. |
| `adx_length` | whole number | `14` | 1 to 10000 | Bars of Wilder's smoothing of the directional index DX. |

All inputs at their defaults:

```js
chart.addIndicator('adx', { di_length: 14, adx_length: 14 });
```

Parameters by position, in the order of the table: `chart.addIndicator('adx', [14, 14])`. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It gets a pane of its own under the others, with a height weight of 1. The pane goes when the indicator is removed. Pass `{ pane }` to draw it in a pane you made with `addPane`.

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `adx` | line | The average directional index, 0 to 100: how strong the trend is, not its direction. |
| `plus_di` | line | +DI: the strength of upward movement. |
| `minus_di` | line | −DI: the strength of downward movement. |

The plot names, in order, are `adx`, `plus_di`, `minus_di`. Style one with `handle.style('adx', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

From the second bar: up = high − previous high; down = previous low − low. +DM = up if up > down and up > 0, else 0. −DM = down if down > up and down > 0, else 0.

TR, +DM and −DM are smoothed with Wilder's average over `di_length`. +DI = 100 · smoothed +DM / smoothed TR; −DI the same with −DM.

DX = 100 · |+DI − −DI| / (+DI + −DI), or 0 when both are 0. ADX is Wilder's average of DX over `adx_length`.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- +DI and −DI start on bar `di_length`. ADX starts on bar `di_length` + `adx_length` − 1.
- When the smoothed true range is 0 (a flat series) both DI are 0 and DX is 0.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- A high ADX says the trend is strong, up or down. Read +DI and −DI for the side.
- There are no levels drawn. The usual 20 or 25 threshold is yours to add by eye.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Average true range (ATR)](atr.md)
- [SuperTrend](supertrend.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
