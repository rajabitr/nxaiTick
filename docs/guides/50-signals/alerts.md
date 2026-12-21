# Fire an event when price crosses a line

Watch a line on the chart, a trend line or a horizontal line, and get an `alert` event the moment the price crosses it.

## Example

<!-- example: examples/guides/signals-alerts.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 1), 60_000, 200), last = history.at(-1);
  const feed = {
    resolveSymbol: async (name) => ({ name, baseIntervals: ['1m'] }),
    getBars: async () => ({ bars: history, noMore: true }),
    subscribe: (request, onData) => (setTimeout(() => [-1, 1].forEach((d) => onData({ time: last.time + 60_000, price: last.close + d })), 0), () => {}),
  };
  const chart = createChart(document.getElementById('chart'), { feed, symbol: 'DEMO', interval: '1m' });
  chart.on('alert', (a) => console.log(a.label, a.direction, a.price));
  chart.drawings.add('horizontal_line', [{ time: last.time, price: last.close }]).setAlert({ when: 'cross-up', label: 'breakout' });
</script>
```

The page loads 200 minute bars from a made-up feed, draws a horizontal line at the last close and sets an alert on it that fires when the price crosses up. The feed then delivers two trades, one a point below the line and one a point above it, and the page logs the alert. Everything runs offline.

## Result

A horizontal line at the last close, and in the console `breakout up` followed by the price of the trade that crossed it, one point over the line.

## Options

`handle.setAlert(options)` is a method of the handle that `chart.drawings.add` returns (and of `chart.drawings.get(id)`). It returns the id of the alert. All options are optional.

| Option | Values | Meaning |
|---|---|---|
| `when` | `'cross-up'`, `'cross-down'`, `'cross'` | Which crossings count. Default `'cross'`: either way. |
| `repeat` | `'once'`, `'once-per-bar'`, `'every'` | How often it may fire. Default `'once'`. |
| `edge` | `0`, `1`, `2` | For a `parallel_channel`: 0 the line through its first two anchors, 1 the parallel line, 2 the middle line. Default 0. Any other tool has edge 0 only. |
| `label` | string, at most 256 bytes | Comes back in the event. Default empty. |
| `id` | whole number, 1 to 4294967294 | An alert with this id is replaced and armed again. Default: the next free number. |

**Which drawings.** A `trend_line`, `ray`, `extended`, `horizontal_line`, `horizontal_ray`, or an edge of a `parallel_channel`, on the main pane (0). The other tools have no edge to cross. The core refuses an alert on another tool, on a drawing in another pane, or on an edge the tool does not have: `drawing:rejected` with the alert's id and code 9 (`no-alert`). A drawing that does not exist is code 5.

**The `alert` event.**

```js
chart.on('alert', ({ alertId, drawingId, time, price, linePrice, direction, label }) => { /* ... */ });
```

| Field | Meaning |
|---|---|
| `alertId`, `drawingId` | The alert and the drawing. |
| `time` | The time of the bar or the trade whose price crossed, in milliseconds. |
| `price` | The price that crossed. |
| `linePrice` | The price of the line at `time`. |
| `direction` | `'up'` or `'down'`. |
| `label` | The label you gave. |
| `replayed` | `true` when the price came from a replay step, `false` when it came from the feed. |

**What price is watched.** The close of every bar that an update adds or replaces, and the price of every trade (tick). So with a feed that sends bars, the alert follows each update of the last bar, not only its final close. A new set of bars (`setData`, or a feed that loads another symbol or interval) starts every alert over. Older bars that load as the user scrolls back, and a change of the interval, watch nothing new.

**Where the line is.** It is evaluated at the time of the price, as it is drawn: straight in bar position and in the price scale of the main pane (in log price when the scale is logarithmic). A segment without `extendLeft` or `extendRight` exists only between its two anchors, a ray from its first anchor on, a horizontal ray from its anchor's time on. Across a gap in the data the line follows the bars, not the clock.

**What a crossing is.**

- A price is *above* the line when it is at or above it, and *below* when it is under it.
- Crossing up is below, then above. Crossing down is above, then below.
- **The first price never fires.** The first price after the alert is set, after a new set of bars, after the line moved or changed its extension (a drag, an `update` of its anchors or of `extendLeft` or `extendRight`), or after a time at which the line does not exist, only tells the alert which side it is on. So an alert needs two prices to fire.
- A price exactly on the line counts as above.

**How often.**

| `repeat` | Behaviour |
|---|---|
| `'once'` | The first crossing that matches `when` fires, and the alert is spent. It stays spent until you set it again with the same `id`. |
| `'once-per-bar'` | At most one firing in each bar of the displayed series, the bar being known by its open time. A second crossing in the same bar is not reported; the first crossing of the next bar is. |
| `'every'` | Every crossing that matches. |

**Removing alerts.** `chart.drawings.removeAlert(id)` removes one alert; `chart.drawings.removeAlert('all')` removes all of them. An id that no alert has fires `drawing:rejected` with that id and code 10 (`unknown-alert`).

**Limits.** At most 1000 alerts; one more is refused with code 8 (`too-many`).

**What happens to the drawing.** Remove it and its alerts stay but watch nothing; an undo that brings the drawing back brings them back. An alert is not saved with `export()`: set it again after an `import()`.

**Replay and live give the same alerts.** Everything is arithmetic on the anchors in the order the prices arrive. Stepping forward in a replay fires alerts with `replayed: true`; a seek, a step back or a restart fires none and starts every alert over ([What a replay hides](../60-replay/hidden.md)).

```js
const line = chart.drawings.add('trend_line', [{ time: t0, price: 100 }, { time: t1, price: 110 }], { extendRight: true });
const id = line.setAlert({ when: 'cross-down', repeat: 'once-per-bar', label: 'trend broken' });
// later
chart.drawings.removeAlert(id);
```

## By code and by pointer

The library has no alert dialog. Make your own: let the user draw a line, read it from `drawing:created` or `selection`, and call `setAlert` when they press your button.

## Events

`alert`, as above. `drawing:rejected` for a refusal; `error` for a wrong option (a `when` that is not one of the three, an `edge` above 2, a label over 256 bytes).

## Pitfalls

- **Expecting a fire on the first price.** It only learns the side. In the example, the first trade is below the line on purpose.
- **A `once` alert that does not fire again.** It is spent. Use `repeat: 'every'` or `'once-per-bar'`, or call `setAlert({ id })` to arm it again.
- **Moving the line and getting nothing.** A move of the line makes the alert learn its side again, so the next price cannot fire.
- **Static data.** `setData` has no live prices, and it starts the alerts over. Alerts fire with a feed that sends updates or trades.
- **An alert on a drawing in an indicator pane.** Only the main pane is watched: code 9.
- **A segment that ends before the price.** Without `extendRight` the line does not exist after its last anchor, so a later price cannot cross it.

## Related

- [Draw a trend line](../40-drawings/tools/trend_line.md)
- [Draw a horizontal line](../40-drawings/tools/horizontal_line.md)
- [Draw a parallel channel](../40-drawings/tools/parallel_channel.md)
- [Draw strategy signals from a points payload](overlay.md)
- [Feed raw ticks and let the chart build candles](../10-data/ticks-to-candles.md)
