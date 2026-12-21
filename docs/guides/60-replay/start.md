# Start a replay from a chosen bar

Play the chart's history back from a bar of your choice, or let the user click the bar to start from.

## Example

<!-- example: examples/guides/replay-start.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300);
  chart.setData(history, { interval: '1h' });
  chart.on('replay', ({ mode, cursor, index }) => console.log(mode, new Date(cursor).toISOString(), index));
  chart.replay.start(history[200].time); // bars 0 to 200 are shown, paused
</script>
```

The page loads 300 hourly bars, then starts a replay at the bar with index 200. The chart shows bars 0 to 200 and nothing after them. The replay is paused. The `replay` handler logs `paused`, the time of bar 200 and `200`.

## Result

A chart that ends at bar 200, with a small triangle on the time axis under the last bar. That triangle marks the replay's cursor. Nothing plays until you call `play()` or `step()` ([Control a replay by code](control.md)).

## Options

`chart.replay.start(at)` or `chart.replay.start({ at, subInterval, subBars })`.

| Option | Type | Meaning |
|---|---|---|
| `at` | milliseconds, or a `Date` | The last bar shown. The last bar at or before this time is shown. Before the first bar, the first bar is shown. |
| `subInterval` | `'5m'`, or milliseconds | Turns on sub-bar simulation ([Form candles from a lower timeframe](sub-bar.md)). |
| `subBars` | function | Where the sub-bars come from when the chart has no feed. |

`chart.replay.start(history[200].time)`, `chart.replay.start(new Date('2026-01-05'))` and `chart.replay.start({ at })` are the same call.

**What the replay plays.** The bars the chart has when you call `start`. They are the history of the replay. With a feed, those are the bars loaded so far, so load the range you want first (scroll back, or set a larger `limit`). Older bars that load during a replay are added to the history.

**Always paused.** A replay starts paused, whatever it was doing before. A `start` during a replay starts again in the same history at the new time, also paused.

**Pick the start with the pointer.**

```js
chart.replay.pick();      // on: a line follows the pointer, the bars after it are shaded
chart.replay.pick(false); // off
```

While picking is on, a press of the primary button in the plot starts a replay at the bar under the pointer, and picking turns off. A picked replay has the sub-bar interval of the replay that was on, or none. While picking, moving and pressing in the plot only pick: they do not draw, select or pan. The price axis, the time axis, other buttons and the wheel work as before. `chart.replay.state.picking` tells whether it is on, and the `replay` event fires when it changes. Picking works with or without a replay on.

**Leave.**

```js
chart.replay.stop();
```

Every bar is shown again, including live bars that arrived during the replay. Nothing fires.

**What ends a replay on its own.** `setData`, and any other call that replaces the whole series, ends the replay and shows the new data. Live bars and ticks that come from a feed during a replay go into the history and are not shown until `stop()`.

**The state.** `chart.replay.state` is `{ mode, cursor, index, speed, subBars, picking }`, as the core last reported it. Before any replay `mode` is `'off'`, `cursor` is `null` and `index` is −1. The `replay` event gives the same object after each change ([Control a replay by code](control.md)).

## By code and by pointer

By code: `start(at)`. By pointer: `pick()`, or the replay bar's **Pick** button ([Add a replay bar](bar.md)).

## Events

`replay`, with the state, whenever the mode, cursor, speed, sub-bars or picking changes. `error` for a call that cannot work: a start time that is not a number or a `Date`, a `subInterval` that is not an interval or is not shorter than the chart's bars, a chart with no bars (`nxaiTick: a replay needs bars on the chart`).

## Pitfalls

- **Calling `start` before the data is there.** With no bars, the call is refused with an `error`. With a feed, wait for the first bars (`await chart.ready`, or the first `range` event). With `setData`, call `start` after it.
- **Expecting the replay to begin playing.** It starts paused.
- **A start time in seconds.** Times are milliseconds, as in the bars.
- **Looking for a throw.** `start` and the other calls never throw; they report through `error`, like indicators ([Listen to chart events](../20-chart/events.md)).
- **Starting from a feed's live edge.** The history is what is loaded. If the user may start anywhere in a year, load the year first.

## Related

- [Control a replay by code](control.md)
- [Form candles from a lower timeframe](sub-bar.md)
- [Add a replay bar](bar.md)
- [What a replay hides](hidden.md)
