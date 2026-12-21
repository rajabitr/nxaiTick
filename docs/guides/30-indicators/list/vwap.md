# Add the volume-weighted average price (VWAP)

A line over the price: the average price since the start of the day (or week, or month), weighted by volume.

## Example

<!-- example: examples/guides/indicator-vwap.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('vwap');
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

A line that restarts at each UTC midnight and settles toward the price the volume traded at.

## Options

Kind 4, name `'vwap'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `anchor` | choice | `'day'` | `'none'`, `'day'`, `'week'`, `'month'` | When the calculation restarts: `none` (never, the whole series is one period), `day`, `week` or `month`. Periods follow the UTC times of the bars, whatever the chart's time zone; a week starts on Monday at 00:00 UTC. Default `day`. |
| `source` | choice | `'hlc3'` | `'close'`, `'open'`, `'high'`, `'low'`, `'hl2'`, `'hlc3'`, `'ohlc4'`, `'hlcc4'` | The price the indicator reads: `close`, `open`, `high`, `low`, `hl2` (high + low) / 2, `hlc3` (high + low + close) / 3, `ohlc4` (open + high + low + close) / 4, or `hlcc4` (high + low + close + close) / 4. Default `hlc3`. |

All inputs at their defaults:

```js
chart.addIndicator('vwap', { anchor: 'day', source: 'hlc3' });
```

Parameters by position, in the order of the table: `chart.addIndicator('vwap', ['day', 'hlc3'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `vwap` | line | The volume-weighted price since the period started. |

The plot names, in order, are `vwap`. Style one with `handle.style('vwap', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

VWAP(t) = Σ price · volume / Σ volume, summed over the bars of the current period up to and including bar t.

The sums restart on the first bar of each period. The products are computed exactly and added with compensation.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- There is no warm-up: the first bar with volume has a value.
- While the period has no volume at all (a volume of 0 on every bar so far) the value is missing and the line has a gap.
- The line is drawn through the restarts, so you see a jump at each new period.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- Data without volume draws nothing. Check that your bars carry `volume`.
- The periods are UTC. A chart set to `America/New_York` still restarts the VWAP at 00:00 UTC, not at New York midnight.
- On daily bars with `anchor: 'day'` every bar is its own period, so the VWAP equals the source of that bar. Use `week` or `month`.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Simple moving average (SMA)](sma.md)
- [Pivot points](pivots.md)
- [Volume profile](vp.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
