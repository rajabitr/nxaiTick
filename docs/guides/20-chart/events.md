# Listen to chart events

Know when the visible range changes, when the feed goes stale or reconnects, when the pointer reaches another bar, when a replay moves, and when something the chart could not do was refused.

## Example

<!-- example: examples/guides/events.html -->
```html
<div id="chart" style="height: 400px"></div>
<p>Range: <span id="range">-</span> Feed: <span id="state">-</span> Error: <span id="error">-</span></p>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { flakyFeed } from './flaky-feed.js';
  const chart = createChart(document.getElementById('chart'), { feed: flakyFeed(), symbol: 'DEMO', interval: '1m' });
  const show = (id, text) => { document.getElementById(id).textContent = text; };
  chart.on('range', ({ from, to }) => show('range', `${new Date(from).toISOString()} to ${new Date(to).toISOString()}`));
  chart.on('feedState', (state) => show('state', state));
  chart.on('error', (error) => show('error', `${error.message} (source ${error.source}, code ${error.code})`));
  chart.addIndicator('rsi', { length: 0 }); // refused: the error event tells why
</script>
```

The feed in this page loses its connection and gets it back (see [Handle disconnects and stale data](../10-data/reconnect.md)). The last line asks for an RSI with a length of 0, which the core refuses.

## Result

The three lines under the chart fill in as the events come: the first and last visible time, then `reconnecting`, `live` and `ended`, and the message of the refused RSI with `source` and `code` 4.

## Options

`chart.on(name, handler)` adds a handler and returns a function that removes it. This guide covers `range`, `feedState`, `error`, `crosshair` and `replay`. The others have their guides, listed after the table.

| Event | The handler gets | When |
|---|---|---|
| `'range'` | `{ from, to, firstIndex, lastIndex }` | The bars in view changed |
| `'feedState'` | `'live'`, `'stale'`, `'reconnecting'` or `'ended'` | The feed's state changed |
| `'error'` | an `Error`, with `source` and `code` for an indicator or compare series | Something failed that has no caller to throw to |
| `'crosshair'` | `{ time, index, pane }` | The bar under the pointer, or its pane, changed |
| `'replay'` | `{ mode, cursor, index, speed, subBars, picking }` | A replay started, moved, played, paused, ended or stopped |

The other events are `'drawing:created'`, `'drawing:changed'`, `'drawing:removed'`, `'drawing:rejected'`, `'selection'` and `'tool'` ([How drawings work](../40-drawings/overview.md)), `'alert'` ([Fire an event when price crosses a line](../50-signals/alerts.md)) and `'signal:click'` ([Draw strategy signals from a points payload](../50-signals/overlay.md)).

```js
const stop = chart.on('range', ({ from, to }) => console.log(new Date(from), new Date(to)));
stop(); // no more calls
```

An unknown name throws `nxaiTick: there is no event "x"; there are` followed by the list of every name. So does a handler that is not a function.

### `range`

`from` and `to` are the times, in milliseconds, of the first and last bar in view. `firstIndex` and `lastIndex` are their positions in the displayed series, counted from 0, so `lastIndex − firstIndex + 1` is the number of bars in view.

It fires after the user pans or zooms, after `fit()`, after `setData`, `setInterval` and new history, and when a live bar changes what is in view. It does not fire when the pointer moves, when the view is the same as the last one reported, or when the chart has no bars. Prepending older bars shifts the indexes: the next `range` has the new ones.

### `feedState`

Only a chart with a feed has a state. The four values:

| State | Meaning |
|---|---|
| `'live'` | Data are coming |
| `'stale'` | The connection is up but no data came for `staleAfterMs` (an option of `createChart`; the default depends on the interval) |
| `'reconnecting'` | The connection dropped and the feed is trying again |
| `'ended'` | No more data will come |

It fires on each change, not for every tick. The feed controller's states and their timing are in [Handle disconnects and stale data](../10-data/reconnect.md).

### `crosshair`

`{ time, index, pane }`: the time of the bar under the pointer, its index in the displayed series and the id of the pane (0 the main pane). With no bar under the pointer, which is the case outside the plot, during a drag and with no data, it is `{ time: null, index: -1, pane: null }`. It fires when the bar or the pane changes, not on every move. Details and `chart.values()`, which reads the numbers of a bar: [Read values under the crosshair](crosshair.md).

### `replay`

The replay's state, `{ mode, cursor, index, speed, subBars, picking }`, after each change: `mode` is `'off'`, `'paused'`, `'playing'` or `'ended'`, `cursor` the time of the newest step (null when off), `index` the last bar shown. It fires after the frame in which the core changed it, not inside your call. See [Control a replay by code](../60-replay/control.md).

### `error`

Methods that start work in the background cannot throw to you, so they report here. Everything the chart can check at the call throws instead (the rule is in [Handle errors](../00-start/errors.md)). What arrives:

| From | The `Error` |
|---|---|
| `addIndicator`, `handle.set` | `source` is the handle's `id`; `code` is one of the codes below |
| `addCompare` | `source` is the handle's `id`; no `code` |
| A custom indicator whose `compute` throws | `source` is the handle's `id`; no `code`; the message starts with `compute failed:` |
| `handle.style` with a plot that does not exist | `source` is the handle's `id`; no `code` |
| `removePane`, `scale(side, pane)` for a pane that is not there (any more) | A plain `Error`: `nxaiTick: there is no pane 7`. No `source` or `code` |
| The feed (a failed request, a bad answer) | The error the feed raised, or the controller's |

| `code` | Meaning |
|---|---|
| 1 | No indicator has this name |
| 2 | More inputs than the indicator takes, or an input it does not have |
| 3 | An input is not a finite number |
| 4 | An input is out of its range |
| 5 | An input that must be a whole number has a fraction |
| 6 | The inputs are valid one by one, but not together (for example MACD with `fast` not less than `slow`) |

The message is an English sentence that names the indicator, the input and what is accepted. Act on `code`, not on the wording. When an indicator is refused at `addIndicator`, it is never added, its handle does nothing, and it takes no palette color. When `handle.set` is refused, the indicator keeps the inputs it had.

**No handler, no silence.** With no `error` handler, the chart writes the error to the console. Add a handler and the console gets nothing from the chart for those errors.

**What does throw.** A mistake you can see at the call throws a `TypeError` or `RangeError` at once, and changes nothing: `setType` with an unknown name, `setData` with bad bars, `setTimeZone` with a bad name, `scale().setRange` with equal numbers, `setStyle` with a color that is not one, an order line with a bad price, `on` with an unknown event, `registerIndicator` with a name that is taken, and the rest in [Handle errors](../00-start/errors.md). `setSymbol`, `setInterval`, `setFeed`, `loadLayout` and `screenshot` return a promise that rejects instead; for a failed load the error is also sent to `error`.

**A handler that throws.** The error is passed on to the `error` event. A handler of `error` that throws is written to the console.

## Pitfalls

- **Treating `addIndicator` as if it throws for bad inputs.** The values of the inputs are checked by the core, later: listen to `error`. Only an argument of the wrong kind throws (`addIndicator('rsi', 14)`).
- **Adding the `error` handler after the first calls.** Errors that were reported before you listened went to the console, not to you. Add the handler right after `createChart`.
- **Reading `error.code` on every error.** Only indicator errors have it. Test `error.source !== undefined` first.
- **Drawing on every `range`.** It can fire on every wheel tick. Do cheap work in it, or throttle yours.
- **Expecting `feedState` with static data.** A chart with only `setData` has no feed and never fires it.
- **Doing heavy work in `crosshair`.** It fires once per bar crossed. Ask `chart.values({ from: index, count: 1 })` for one bar, not for all.
- **Reading `chart.replay.state` right after a call.** It is the last state the core reported. Listen to `replay`.

## Related

- [Read values under the crosshair](crosshair.md)
- [Control a replay by code](../60-replay/control.md)
- [Handle disconnects and stale data](../10-data/reconnect.md)
- [Add, configure and remove an indicator](../30-indicators/add-indicator.md)
- [Pan, zoom and fit](time-navigation.md)
- [Add, resize and remove panes](panes.md)
