# Control a replay by code

Play, pause, step forward and back, seek and change the speed, and read where the replay is.

## Example

<!-- example: examples/guides/replay-control.html -->
```html
<div id="chart" style="height: 400px"></div>
<p>Mode: <span id="mode">-</span></p>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart')), history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300);
  chart.setData(history, { interval: '1h' });
  chart.on('replay', ({ mode }) => { document.getElementById('mode').textContent = mode; });
  chart.replay.start(history[100].time);
  chart.replay.step(5);                 // bar 105
  chart.replay.back(2);                 // bar 103
  chart.replay.seek(history[250].time); // bar 250
  chart.replay.play({ speed: 10 });     // ten bars a second from here
</script>
```

The page starts a replay at bar 100, steps to 105, back to 103, seeks to bar 250 and plays at 10 bars a second. The line under the chart shows the mode: `paused`, then `playing`.

## Result

The chart ends at bar 250 and then grows by ten bars a second until bar 299, when the mode becomes `ended`. The calls are applied in the order you make them.

## Options

All of these are methods of `chart.replay`.

| Call | Meaning |
|---|---|
| `start(at)` | Start, paused ([Start a replay](start.md)). |
| `play({ speed })` | Play. `speed` is steps per second, from 0.1 to 1000, or 0 for one step per animation frame. Left out, the last speed is used (1 at first). Calling it while playing changes the speed. |
| `pause()` | Stop the clock. The chart stays where it is. |
| `step(n = 1)` | `n` steps forward. A negative `n` goes back. |
| `back(n = 1)` | `n` steps back. |
| `seek(at)` | Go to the last step at or before `at` (milliseconds or a `Date`). Playing goes on from there. |
| `stop()` | Leave the replay. |
| `state` | `{ mode, cursor, index, speed, subBars, picking }`, as last reported. |

`step`, `back` and `seek` stop at the first and the last step. A step is one bar, or with sub-bars one sub-bar ([Form candles from a lower timeframe](sub-bar.md)).

**The state.**

| Field | Meaning |
|---|---|
| `mode` | `'off'`, `'paused'`, `'playing'` or `'ended'`. |
| `cursor` | The time of the newest step shown, in milliseconds. With sub-bars it is the time of the last sub-bar shown. `null` when off. |
| `index` | The index of the last bar shown in the displayed series, 0 the oldest. −1 when off. |
| `speed` | Steps per second. Kept when the replay is off and from one replay to the next. |
| `subBars` | Sub-bar simulation is on. |
| `picking` | Picking the start with the pointer is on. |

`chart.on('replay', handler)` gets this object after each change. `chart.replay.state` is the same object, so it is the one from the last event.

**What "ended" means.** The replay reached its last step. It paused itself, so the clock is stopped, and the mode is `'ended'`. The speed is kept. `play()` at the end does nothing: the replay stays ended. Go back with `back()` or `seek()` to play again.

**The host owns the clock.** The core never reads the time. While the mode is `'playing'`, the chart sends it the real time that passed (an Advance) at each animation frame, and the core turns time and speed into steps: `elapsed × speed / 1000` steps, with the fraction carried to the next frame. A frame counts at most 1000 ms and at most 1000 steps, so a tab that slept does not run its whole absence at once. Speed 0 takes one step per frame. When the page is hidden there are no animation frames; a 250 ms timer drives the clock instead. The same history, start and frames give the same chart and the same alerts.

**Forward is live data, back is a load.** A step forward goes through the same path as a live bar: indicators, signals and alerts follow it, and an alert that fires has `replayed: true`. `back`, `seek` and `start` are loads: no alert fires, and every alert starts over ([What a replay hides](hidden.md)). An indicator costs at most 256 bars of work for a step back, so seeking in 100,000 bars is quick.

## By code and by pointer

By code, as above. For buttons that do the same, use the replay bar ([Add a replay bar](bar.md)) or call these methods from your own buttons.

## Events

`replay`, as above. It fires after the frame that changed the state, not inside your call, so `chart.replay.state` still holds the old state right after `step()`. `error` for a speed outside 0.1 to 1000 (and not 0), a `step` count that is not a whole number, or a time that is not a number or a `Date`.

## Pitfalls

- **Reading `state` right after a call.** It changes when the core reports, at the next frame. Listen to `replay`.
- **Calling `play` with no replay on.** Nothing happens: there is nothing to play. Start one first.
- **A speed of 0.05.** It is refused through `error`. The slowest is 0.1 steps a second.
- **Expecting `play()` to rewind.** At the end it stays ended. `seek` first.
- **Stepping in a replay that is not on.** `step`, `back` and `seek` do nothing when the mode is `'off'`.
- **Speed and sub-bars.** Speed counts steps. With 12 sub-bars to a bar and speed 12, a bar takes a second.

## Related

- [Start a replay from a chosen bar](start.md)
- [Form candles from a lower timeframe](sub-bar.md)
- [Add a replay bar](bar.md)
- [What a replay hides](hidden.md)
- [Fire an event when price crosses a line](../50-signals/alerts.md)
