# See what a replay hides after the cursor

Know what the chart shows, computes and fires during a replay, so that a replay gives what live data would have given.

## Example

<!-- example: examples/guides/replay-hidden.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart')), history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300);
  chart.setData(history, { interval: '1h' });
  chart.replay.start(history[200].time);
  chart.values().then(([, , , closes]) => console.log(closes.length)); // 201 closes, not 300
</script>
```

The page starts a replay at bar 200 of 300 and asks for the close of every bar. It gets 201 closes, not 300. After a step it would get 202.

## Result

The console shows `201`. The chart draws up to the cursor; so does everything that reads it.

## Options

There are none: this is how a replay behaves. The rules, by what you look at:

| What | During a replay |
|---|---|
| Candles, volume | Only the bars up to the cursor. A triangle on the time axis marks the cursor. |
| The price and time scales | Fit the bars shown. |
| Crosshair and readout | Never reach a bar after the cursor. The `crosshair` event's `index` is never past it. |
| `chart.values()`, `handle.values()` | Cut at the cursor: the last bar is the one at the cursor ([Read values under the crosshair](../20-chart/crosshair.md)). |
| Indicators | Computed as with live data, bar by bar. The values at a bar are those a live chart would have had at that bar. |
| Tools that read bars (date range, ghost feed, volume profile, regression trend and the like) | Read only up to the cursor. |
| Drawings | Stay as they are. A drawing anchored after the cursor is still drawn: they are your marks, not data. |
| Signals ([Draw strategy signals](../50-signals/overlay.md)) | A signal with a time after the cursor is hidden until the cursor reaches it. |
| Alerts | Fire as with live data when you step forward or play. |

**Custom JavaScript indicators.** Their values are drawn and read only up to the cursor, like any other source. To make a replay agree with live data, write `compute` so that the value at bar `i` uses only bars up to `i` (no `bars[i + 1]`, no "highest of the whole series"). Then the values at the cursor are what live would give. See [Write a custom indicator in JavaScript](../30-indicators/custom-js.md).

**Alerts.** Forward steps are live data:

```js
chart.on('alert', ({ replayed, time, direction }) => { /* replayed is true for a replay */ });
```

An alert that fires in a replay has `replayed: true`, so you can tell it from one fired by the feed. Replaying a range gives the same alerts as loading that range live. `back`, `seek` and `start` are loads: **no alert fires**, and every alert starts over, so the first price after the move only learns which side of the line it is on. In the example page, bar 200's close is on the line, so the first step learns the side and a later step crosses it:

<!-- example: examples/guides/replay-alert.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart')), history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300);
  chart.setData(history, { interval: '1h' });
  chart.drawings.add('horizontal_line', [{ time: history[200].time, price: history[200].close }]).setAlert({ repeat: 'every', label: 'line' });
  chart.on('alert', (a) => console.log(a.label, a.direction, a.replayed, new Date(a.time).toISOString()));
  chart.replay.start(history[200].time);
  chart.replay.step(40); // the first bar only learns the side; later bars cross
</script>
```

**Live data during a replay.** Bars and ticks that arrive from a feed go into the history and are not shown. `stop()` shows them. Indicators compute them then, and nothing fires.

**Back.** Stepping back shows the earlier state of the chart again, with the values of that time. An indicator may need up to 256 bars of work for that; the chart does it before the next frame.

## By code and by pointer

Nothing to call. Read the cursor with `chart.replay.state.cursor`.

## Events

`alert` with `replayed`. `crosshair` never reports a bar after the cursor. `replay` reports the cursor.

## Pitfalls

- **Indicators that look ahead.** A custom `compute` that reads the future gives values a live chart never had.
- **Drawings in the future.** They are visible. If that gives away what follows, hide them (`handle.hide()`) before the replay.
- **Waiting for an alert on the first step.** A step after a load only learns the side. An alert needs two prices.
- **Reading values and expecting all bars.** The answer stops at the cursor.
- **Counting alerts from `seek`.** Jumping over a crossing fires nothing.

## Related

- [Control a replay by code](control.md)
- [Fire an event when price crosses a line](../50-signals/alerts.md)
- [Read values under the crosshair](../20-chart/crosshair.md)
- [Write a custom indicator in JavaScript](../30-indicators/custom-js.md)
