# Read values under the crosshair

Move the mouse over the chart and read the time, the price and the open, high, low, close and volume of the bar under it.

## Example

<!-- example: examples/guides/crosshair.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  const chart = createChart(document.getElementById('chart'));
  // Move the mouse over the chart: the crosshair and the readout need no code.
  chart.setData(Array.from({ length: 300 }, (_, i) => {
    const open = 100 + 10 * Math.sin(i / 20), close = open + 3 * Math.sin(i * 1.7);
    return { time: Date.UTC(2026, 0, 1) + i * 60_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 500 + 100 * (i % 7) };
  }), { pricePrecision: 2 });
</script>
```

The crosshair needs no setup. It is part of every chart.

## Result

Over the plot, two dashed lines cross at the middle of the bar nearest the pointer. A label on the price axis shows the price at the pointer's height. A label on the time axis shows the date and time of the bar. At the top left of the plot a readout shows `O`, `H`, `L`, `C` (open, high, low, close), the change of the close from the previous bar with its percentage, and `Vol`.

## What is shown

| Part | Where | Shows |
|---|---|---|
| Vertical line | The plot | The middle of the hovered bar. It jumps from bar to bar. |
| Horizontal line | The plot | The exact height of the pointer. |
| Price label | On the price axis | The price at the pointer's height, in the decimals of `pricePrecision`. |
| Time label | On the time axis | The time of the hovered bar. |
| Readout | Top left of the plot | O, H, L, C, change and change in percent, Vol. |

The change is left out for the first bar, which has no previous bar. A positive change has a `+`.

Without a hovered bar the readout shows the **last** bar of the series. So it is never empty while there is data.

## When it hides

- **Outside the plot.** Over the price axis, the time axis and the corner there is no crosshair, and when the pointer leaves the chart it goes away. The readout goes back to the last bar.
- **During a drag.** While a mouse button or pen is down, the crosshair is hidden. It comes back at the pointer's place when the button goes up.
- **No bars.** A chart without data has no crosshair and no readout.
- **A finger.** A touch never shows the crosshair, and the readout stays on the last bar. A mouse and a pen do show it: a pen hovering over the screen acts like a mouse.
- **A narrow or low chart.** The readout is cut where it would run past the plot: groups of it are dropped from the right end. At 800 pixels wide all of it fits; much narrower, only the first groups stay. In a plot lower than 24 pixels it is left out.

## Options

`chart.setCrosshairMode(mode)`, or the `crosshairMode` option of `createChart`, says how the crosshair follows the pointer. `chart.crosshairMode()` reads it.

| Mode | The crosshair |
|---|---|
| `'normal'` (default) | The horizontal line and the price label are at the pointer's height. |
| `'magnet'` | The horizontal line and the price label snap to the nearest open, high, low or close of the hovered bar in the main pane. In another pane it is as `'normal'`. |
| `'hidden'` | No lines and no labels, also for a crosshair set by `setCrosshair` (as a linked grid does). The readout still follows the bar under the pointer, and the `crosshair` event still fires. |

```js
chart.setCrosshairMode('magnet');
```

Any other value throws a `RangeError`: `nxaiTick: crosshair mode "snap" is not one of normal, magnet, hidden`. The crosshair cannot be restyled. `pricePrecision` in `setData` sets the decimals of prices in the labels and the readout. Colors follow the theme ([Switch themes](themes.md)).

## Read the values by code

The chart tells you which bar is under the pointer, and gives the numbers of any bars on request.

<!-- example: examples/guides/values.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 300), { interval: '1h' });
  const ema = chart.addIndicator('ema', { length: 20 });
  chart.on('crosshair', async ({ time, index }) => {
    if (index < 0) return console.log('no bar');
    const [[open], , , [close]] = await chart.values({ from: index, count: 1 });
    const [[average]] = await ema.values({ from: index, count: 1 });
    console.log(new Date(time).toISOString(), open, close, average);
  });
  chart.values().then(([, , , closes]) => console.log(closes.length, 'closes')); // [open, high, low, close, volume][bar]
</script>
```

The page listens for the crosshair. On each new bar it asks the chart for the open and close of that bar and the EMA's value there, and logs them. It also asks for every bar once, and logs how many closes it got (300).

### `chart.on('crosshair', handler)`

The handler gets `{ time, index, pane }`:

| Field | Meaning |
|---|---|
| `time` | The time of the bar under the pointer, in milliseconds. `null` when there is no bar. |
| `index` | The bar's index in the displayed series, 0 the oldest: the same index `range` reports and `values` takes. −1 when there is no bar. |
| `pane` | The id of the pane under the pointer, 0 the main pane. `null` when there is no bar. |

It fires when the bar, its index or the pane changes. A move inside one bar sends nothing, so it is cheap to listen to. With a mouse moving over a plot, you get one event per bar crossed.

**No bar.** The event comes with `{ time: null, index: -1, pane: null }` when the pointer leaves the plot (onto an axis, or off the chart), while a button is down (a drag), and when the chart has no bars. Past the last bar the bar is the last one; before the first, the first. The chart starts in the "no bar" state, so the first event comes when the pointer first reaches a bar.

**Changes to the indexes.** Older bars loaded in front, or a new interval, change the index of a bar. The next event carries the new index.

**During a replay** the bar is never after the replay's cursor ([What a replay hides](../60-replay/hidden.md)).

### `chart.values(options?)`

Returns a promise of `number[][]`: the open, high, low, close and volume of the main series, **as drawn**. The array is plot-major: `values[0]` is the opens, `values[1]` the highs, `values[2]` the lows, `values[3]` the closes and `values[4]` the volumes, each with one number per bar.

```js
const [opens, highs, lows, closes, volumes] = await chart.values({ from: 100, count: 50 });
```

| Option | Default | Meaning |
|---|---|---|
| `from` | 0 | The first bar, an index of the displayed series. Below 0 counts as 0. |
| `count` | 65,536 | How many bars, from 0 to 65,536. |

- **As drawn.** With the Heikin Ashi chart type you get the Heikin Ashi bars; with another interval, the bars of that interval ([Change the chart type](chart-types.md)).
- **Clamped.** The run stops at the last bar there is. You may get fewer bars than `count`; `values[0].length` says how many. Ask in pages for more than 65,536.
- **Cut at the replay cursor.** During a replay the last bar is the one at the cursor: a value after it cannot be read.
- **When.** The numbers are those of the next frame, which is what the screen will show. The promise resolves a frame later, not at once.
- **Rejections.** The promise rejects with an `Error` that names the argument when `from` or `count` is not a whole number, `count` is above 65,536 or negative, and when the chart is destroyed before the answer comes.

### `handle.values(options?)`

An indicator, a custom indicator or a compare series has the same call on its handle. It returns one array per plot of the source, in the order of the plots, at most 64. The numbers are those drawn: a plot with an offset is shifted as it is drawn. A bar where a plot has no value gives `NaN`. A handle that has been removed gives `[]`.

```js
const rsi = chart.addIndicator('rsi');
const [line] = await rsi.values({ from: 0, count: 300 });
```

A use of the three: a data window that follows the pointer, a table, an export of what the chart computed ([Add, configure and remove an indicator](../30-indicators/add-indicator.md)).

## Events

`crosshair`, as above. The chart's `range` event reports the visible range, not the pointer ([Listen to chart events](events.md)).

## Pitfalls

- The time label is the time of the bar, not of the pointer. Between two bars it does not change.
- The price label is the price at the pointer, not the close of the bar. Read the close in the readout.
- On a phone there is no crosshair, so no `crosshair` event either. Do not tell touch users to "hover".
- Calling `chart.values()` on every `crosshair` event with the default `count`. That reads every bar. Ask for the one bar: `{ from: index, count: 1 }`.
- Treating `values` as a way to read bars after the replay cursor. It stops at the cursor.
- Reading `values` in the same tick as `setData`. Await the call; the numbers are those of the frame that follows.
- `pricePrecision` left out means the core picks the decimals from the visible prices. Two charts of the same data may show different decimals if their view differs. Set it when you need a fixed number.

## Related

- [Listen to chart events](events.md)
- [See what a replay hides after the cursor](../60-replay/hidden.md)
- [Pan, zoom and fit](time-navigation.md)
- [Show candles from an array](../00-start/static-data.md)
- [Switch themes](themes.md)
