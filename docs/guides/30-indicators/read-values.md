# Read indicator values by code

Ask the chart for the numbers it draws: the open, high, low, close and volume of the bars, and every plot of every indicator, as plain arrays.

## Example

<!-- example: examples/guides/read-values.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 300), { interval: '1h' });
  const rsi = chart.addIndicator('rsi', { length: 14 });
  const last = { from: 297, count: 3 }; // the last three bars
  Promise.all([chart.values(last), rsi.values(last)]).then(([[, , , closes], [line]]) => {
    closes.forEach((close, i) => console.log(297 + i, 'close', close.toFixed(2), 'rsi', line[i].toFixed(2)));
  });
</script>
```

The page asks for the last three bars of the chart and of the RSI, and logs them. It prints:

```
297 close 102.44 rsi 52.98
298 close 101.18 rsi 50.38
299 close 102.68 rsi 53.32
```

The made-up bars of the examples give these numbers; yours will differ. The numbers are not computed again by the page: they are the ones the core computed for the frame.

## Result

Nothing changes on the chart. The call only reads.

## Options

**Three calls, one shape.** Each takes `{ from?, count? }` and returns a promise of `number[][]`, **plot-major**: `result[plot][bar]`.

| Call | Returns |
|---|---|
| `chart.values(options?)` | Five arrays: opens, highs, lows, closes, volumes of the main series, as drawn. |
| `handle.values(options?)` | One array per **output** of an indicator, custom indicator or compare series, in the order of its outputs. |
| `handle.plots()` | Not numbers: the plots as drawn, `[{ name, role, column, color, width, dash, hidden }]`. It is a plain call, not a promise. |

| Option | Default | Meaning |
|---|---|---|
| `from` | 0 | The first bar, an index of the displayed series (0 is the oldest). |
| `count` | 65,536 | How many bars. You get fewer when the series ends sooner. |

Rules that hold for all three:

- **Indexes are the displayed bars.** The same index the `crosshair` and `range` events use. After older bars load in front, or the interval changes, an index points at a different bar.
- **As drawn.** A Heikin Ashi chart gives Heikin Ashi bars. A plot with an offset (Ichimoku's clouds) is shifted as drawn.
- **A frame late.** A promise resolves with the numbers of the next frame. Do not read in the same tick as `setData` or `addIndicator` and expect the earlier numbers.
- **`NaN` where there is no value.** An RSI of 14 bars starts at bar 14: its first 14 values are `NaN`, and the 15th is a number. Test with `Number.isNaN`.
- **Cut at the replay cursor.** In a replay the last bar is the cursor's.
- **Removed or unknown source.** `handle.values()` gives `[]`, `handle.plots()` gives `[]`, `handle.pane` is `undefined`.

### Which column is which

`handle.values()` has **one array per output**. `handle.plots()` lists **every plot**, including the dashed levels (RSI's 70 and 30, MACD's zero) and the fills (the band between Bollinger's bands, the clouds of Ichimoku), which are drawn but have no numbers. So the two can have different lengths. I asked each indicator on the same 300 bars:

| Indicator | `plots()` names | Columns of `values()` |
|---|---|---|
| `rsi` | `rsi`, `overbought`, `oversold`, `ma` | 2: `rsi`, `ma` |
| `macd` | `macd`, `signal`, `histogram`, `zero` | 3: `macd`, `signal`, `histogram` |
| `bb` | `middle`, `upper`, `lower`, `fill` | 3: `middle`, `upper`, `lower` |
| `stoch` | `k`, `d`, `overbought`, `oversold` | 2: `k`, `d` |
| `ichimoku` | `conversion`, `base`, `span_a`, `span_b`, `lagging`, `cloud_up`, `cloud_down` | 5: up to `lagging` |
| `cci` | `cci`, `upper`, `lower` | 1: `cci` |
| `adx` | `adx`, `plus_di`, `minus_di` | 3 |
| `volume` | `volume`, `ma` | 2 |
| `vp` | `poc`, `vah`, `val`, `profile` | 4 |

The order of `plots()` is fixed by the core ([the protocol reference](../../reference/protocol.md)): the always-on outputs, then one plot for each band fill and two for each cloud fill, then the levels, then the optional outputs. The columns of `values()` are the outputs only: the always-on ones in order, then the optional ones. So the first columns are the first plots, and an optional output (RSI's `ma`, which a parameter can switch off) is the last column but the last plot too: in the table, `rsi` is column 0 and plot 0, `ma` is column 1 and plot 3. While an optional output is off, its column is there and holds `NaN` (I saw that for RSI with the default `ma` of `none`). `plots()` says it for you: each plot has a `role`, `'output'`, `'level'` or `'fill'`, and an output has `column`, the index of its array in `values()`. A level or a fill of a built-in indicator has no `column`. So `plots().filter((plot) => plot.column !== undefined)` lists the columns in order, with their names and colours, ready for your own legend.

**When `plots()` is filled.** The indicator module loads with the first `addIndicator` of a chart. Until it has, and the call is applied, `plots()` is `[]`. It is filled by the time `indicator:added` fires for the handle, and at once for an indicator added after that one. A custom indicator has one column per plot you declared ([Write a custom indicator in JavaScript](custom-js.md)).

### A data window that follows the pointer

The `crosshair` event says which bar is under the pointer; the values come from the calls above. Ask for the one bar, not for all of them:

<!-- example: examples/guides/read-values-window.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 300), { interval: '1h' });
  const bands = chart.addIndicator('bb', { length: 20 }); // columns: middle, upper, lower
  chart.on('crosshair', async ({ time, index }) => {
    if (index < 0) return console.log('the pointer is not over a bar');
    const one = { from: index, count: 1 };
    const [[, , , [close]], [[middle], [upper], [lower]]] = await Promise.all([chart.values(one), bands.values(one)]);
    console.log(new Date(time).toISOString(), index, [close, middle, upper, lower].map((v) => v.toFixed(2)).join(' '));
  });
</script>
```

The guide checker only runs this page and does not move a pointer. I ran it in Node with the checker's fake browser and sent three pointer moves to the chart (at x = 400, 100 and 799 of an 800-pixel chart). It logged:

```
2026-01-07T09:00:00.000Z 236 88.89 90.20 94.38 86.02
2026-01-04T16:00:00.000Z 171 95.56 98.40 102.90 93.90
the pointer is not over a bar
```

The last one is the pointer over the price axis. The `crosshair` event is described in [Read values under the crosshair](../20-chart/crosshair.md): `{ time, index, pane }`, with `index` −1 when there is no bar.

## Events

`crosshair` (above) is the event to read values on. No event says that the numbers changed (a new bar, `handle.set(...)`, a new interval). Read again when you need them.

## Pitfalls

- **Reading every bar on every move.** `chart.values()` with no options reads up to 65,536 bars. Use `{ from: index, count: 1 }` in a `crosshair` handler.
- **Matching `plots()` to `values()` by index.** They differ for any indicator with levels, fills or an optional output (the table above). Use each plot's `column`.
- **Reading `plots()` right after the first `addIndicator`.** It is `[]` until the indicator module has loaded. Read it on `indicator:added`.
- **Await at the top level of a page you test headless.** A promise of `values` resolves a frame later; code that awaits it before the chart has had its first frame can wait for ever in a harness that runs frames only after the script ends. In a browser it is fine.
- **Treating `NaN` as 0.** The warm-up bars have no value. Skip them.
- **Stale indexes.** An index you saved before older history was loaded points at another bar. Keep the `time` and look the index up again, or read right after the event.

## Related

- [Read values under the crosshair](../20-chart/crosshair.md)
- [Add, configure and remove an indicator](add-indicator.md)
- [Write a custom indicator in JavaScript](custom-js.md)
- [Listen to chart events](../20-chart/events.md)
