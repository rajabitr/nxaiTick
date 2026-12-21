# Show candles from an array

Give the chart an array of bars, or typed-array columns, and it draws candles and volume.

## Example

<!-- example: examples/guides/static-data.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  const chart = createChart(document.getElementById('chart'));
  const columns = Object.fromEntries(['time', 'open', 'high', 'low', 'close', 'volume'].map((k) => [k, new Float64Array(300)]));
  for (let i = 0; i < 300; i++) {
    const open = 100 + 10 * Math.sin(i / 20), close = open + 3 * Math.sin(i * 1.7);
    const row = { time: Date.UTC(2026, 0, 1) + i * 900_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 1000 + 500 * Math.abs(Math.sin(i)) };
    for (const k in columns) columns[k][i] = row[k];
  }
  chart.setData(columns, { interval: '15m', pricePrecision: 2 });
</script>
```

This is the columns form. The array form is the same call with `chart.setData(bars)`, where `bars` is an array of `{ time, open, high, low, close, volume }` objects; [Mount a chart in a plain HTML page](first-chart-html.md) uses it.

## Result

300 fifteen-minute candles with a volume histogram under them. Price labels show two decimals.

## Options

`chart.setData(bars, { interval?, pricePrecision? })` replaces the whole series. It copies the data, so you may reuse or change your arrays afterwards.

**The two shapes**

| Shape | Looks like |
|---|---|
| Array of bars | `[{ time, open, high, low, close, volume? }, ...]` |
| Columns | `{ time, open, high, low, close, volume? }`, each a `Float64Array` or a plain array of numbers, all of the same length |

Use columns for large series: they avoid one object per bar. The core takes at most 349,524 bars in one call.

**The fields**

- `time` is **milliseconds** since the Unix epoch, a whole number (`Date.now()`, `Date.UTC(...)`). Not seconds.
- Bars must be in strictly ascending time order: each `time` is greater than the one before.
- `open`, `high`, `low`, `close` and `volume` are finite numbers. `volume` may be left out; it counts as 0.

**`interval`**: the usual time from one bar to the next.

| Form | Example |
|---|---|
| Whole number of milliseconds, above 0 | `900000` |
| A count and a unit: `s`, `m`, `h`, `d`, `w` | `'1s'`, `'15m'`, `'4h'`, `'1d'`, `'1w'` |
| Left out | the median gap between consecutive bars (60 seconds for fewer than two bars) |

The units are lower case. `'15 min'`, `'1M'` and `'0m'` are errors. Set it yourself when your data has gaps (weekends, halts) and you want the interval to be the nominal one.

**`pricePrecision`**: a whole number from 0 to 12, the decimals of a price label. Left out, the core chooses.

## What happens on bad input

`setData` checks everything before it sends anything. If it throws, the chart keeps the series it had. The message starts with `nxaiTick:` and names the first bad bar:

| Input | Error says |
|---|---|
| A time that is not after the one before | `bar 1 has time 1, which is not after the time of bar 0 (2)` |
| A time with a fraction | `bar 0 has time 1.5, which is not a whole number of milliseconds` |
| `open: "1"` or `NaN` | `bar 0 has open "1", which is not a finite number` |
| A missing column | `the open column is missing` |
| Columns of different length | `the close column has 2 values and the time column has 3` |
| Not an array or columns | `setData needs an array of bars, or columns { ... }` |
| An unusable `interval` | `interval "15 min" is not a whole number of milliseconds above 0, nor a count and a unit ...` |
| A `pricePrecision` outside 0 to 12 | `pricePrecision 13 is not a whole number from 0 to 12` |
| More than 349,524 bars | `... are more than one call to setData takes (349524)` |

What it does **not** check: that `high` is at least `low`, or that `open` and `close` lie between them. A bar with `high` below `low` is accepted and drawn as it is. An empty array is accepted. After `destroy()`, `setData` does nothing.

## Events

None from `setData` itself. The chart's `range` event fires when the visible range changes. Live data and the feed events are in [Understand the four feed functions](../10-data/feed-interface.md).

## Pitfalls

- **Seconds instead of milliseconds.** Many data sources give Unix seconds. They pass the checks and draw a chart dated January 1970. Multiply by 1000. The chart prints one console warning, `the bar times look like seconds since the Unix epoch`, when the last bar is before 1973.
- **Newest first.** Some APIs return the newest bar first. Reverse the array, or you get the "not after the time of bar" error.
- **Calling `setData` for each new bar.** It replaces the series and sends all of it. To add bars as they happen, use a feed ([Understand the four feed functions](../10-data/feed-interface.md)) or send ticks ([Feed raw ticks and let the chart build candles](../10-data/ticks-to-candles.md)).
- **Expecting `setData` to keep a feed running.** It stops any feed. The chart then shows only the bars you gave it.
- **Mutating your array after the call and expecting the chart to change.** The data was copied. Call `setData` again.

## Related

- [Mount a chart in a plain HTML page](first-chart-html.md)
- [Pan, zoom and fit](../20-chart/time-navigation.md)
- [Chart, pane, series, scale, drawing: the five words to know](concepts.md)
