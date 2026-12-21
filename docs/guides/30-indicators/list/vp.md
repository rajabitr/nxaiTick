# Add a volume profile

Volume by price over the current day, week or month: horizontal bars on the price axis, with the point of control and the value area.

## Example

<!-- example: examples/guides/indicator-vp.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('vp', { rows: 24, value_area: 70 });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

Horizontal bars of the latest period, starting at the bar where that period began and at most a quarter of the plot wide. The bars in the value area are opaque, the others half transparent. Three step lines mark the point of control and the edges of the value area.

## Options

Kind 12, name `'vp'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `rows` | whole number | `24` | 1 to 1000 | How many equal price rows the period's range is split into, 1 to 1000. |
| `value_area` | number | `70` | 1 to 100 | The share of the period's volume the value area holds, in percent, 1 to 100. A number. |
| `anchor` | choice | `'day'` | `'none'`, `'day'`, `'week'`, `'month'` | When the calculation restarts: `none` (never, the whole series is one period), `day`, `week` or `month`. Periods follow the UTC times of the bars, whatever the chart's time zone; a week starts on Monday at 00:00 UTC. Default `day`. |

All inputs at their defaults:

```js
chart.addIndicator('vp', { rows: 24, value_area: 70, anchor: 'day' });
```

Parameters by position, in the order of the table: `chart.addIndicator('vp', [24, 70, 'day'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `poc` | step line | The point of control: the middle of the row with the most volume, as it stands on each bar. |
| `vah` | step line | The top of the value area, as it stands on each bar. |
| `val` | step line | The bottom of the value area, as it stands on each bar. |
| `profile` | profile | The horizontal bars: the volume at each price, split into the part from rising bars (volume-up color) and the rest (volume-down color). |

The plot names, in order, are `poc`, `vah`, `val`, `profile`. Style one with `handle.style('poc', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

The range of the period, from its lowest low to its highest high so far, is cut into `rows` rows of equal height. Each bar spreads its volume over the rows between its low and its high, in proportion to the overlap; a bar with no range puts all of it in one row.

The point of control is the row with the most volume (the lowest one on a tie). The value area starts there and grows one row at a time toward the neighbor with more volume (the upper one on a tie) until it holds `value_area` percent of the volume.

A bar counts as rising when its close is at or above its open.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- No warm-up. The three lines have values from the first bar of a period that has volume; with no volume they are missing.
- While the period is in progress the profile is the profile so far. When a bar widens the period's price range, every row moves and the profile is rebuilt: this is the one indicator whose cost per bar is not constant. With `anchor: 'none'` the whole series is one period, and the cost grows with it.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- The core hands over one profile: the one of the latest period. Scrolling back does not show the profiles of earlier periods; the three lines do show how each period's values developed. The profile covers the period, not the visible bars.
- Data without volume draws nothing.
- Periods are UTC, as for the VWAP.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Volume pane](volume.md)
- [Volume-weighted average price (VWAP)](vwap.md)
- [Pivot points](pivots.md)
- [Write a custom indicator in JavaScript](../custom-js.md)
