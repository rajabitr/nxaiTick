# Overlay a second symbol

Draw another symbol over the main one as a line, with both measured in percent from the left edge of the view.

## Example

<!-- example: examples/guides/compare.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  const other = bars(Date.UTC(2026, 0, 10), 3_600_000, 400).map((b) => ({ ...b, open: b.open * 20, high: b.high * 20, low: b.low * 20, close: b.close * 20 + 40 }));
  chart.addCompare(other, { name: 'OTHER', color: '#a855f7' });
</script>
```

The second series is bars made up in the page, with a very different price. It still lines up with the main one, since both are shown as percent.

## Result

The candles, and a purple line named `OTHER`. The right price axis now shows percentages, with `0%` at the close of the first bar in view. Both the candles and the line read 0% there, whatever their prices.

## Options

`chart.addCompare(symbolOrBars, options?)` returns a handle, and `options` is `{ color?, name?, interval? }`.

| Argument | Type | Default | Meaning |
|---|---|---|---|
| `symbolOrBars` | string, or bars | none | A **symbol** loaded through the chart's feed and followed live, or **bars** in the same two shapes as `setData` (an array, or columns). |
| `color` | string or number | the next color of the palette | A CSS color (`'#a855f7'`, `'rgba(…)'`) or `0xRRGGBBAA`. |
| `name` | string | the symbol, or `'compare'` for bars | The title in the legend. |
| `interval` | milliseconds, or a name such as `'1h'` | the median gap of the bars | For **bars** only: the time from one of your bars to the next. |

**A symbol.** `chart.addCompare('ETHUSDT')` needs a chart made with a feed (`createChart(el, { feed, … })` or `setFeed`). The chart asks the feed for the symbol's info, picks the base interval the way it does for the main series, loads bars back to the oldest bar on screen (at most 5 pages of 1,000 bars at a time), and follows its live data. When the main chart changes interval or symbol, the compare series is loaded again. Without a feed, a symbol name is reported through the `error` event: `addCompare("ETHUSDT") needs a feed: pass one to createChart or setFeed, or pass bars`.

**Bars.** The chart copies them. They must be finite numbers with times in whole milliseconds, each after the one before; if not, the call is reported through `error` and nothing is added. The bars are fixed: change them by removing the series and adding it again.

**Alignment by time.** For each bar of the main series, the compare value is the close of the last compare bar that starts before the end of that bar and ends after its start. A bar with no such compare bar has no value, so a gap in either series leaves a gap in the line. The two may have different intervals: a daily compare series against hourly bars gives each hour the close of its day so far.

**The scale.** The first compare series puts the main pane's right scale in `'percent'` mode, since two instruments rarely share a price range, and makes it automatic. It does not change when you remove the series. Set another mode afterwards with `chart.scale('right').setMode('normal')` ([Use linear, log, percent and indexed scales](price-scales.md)).

**Handle.** `handle.style('line', { color, width, dash, hidden })` styles the line; its only plot is named `'line'` (index 0). `handle.remove()` removes it and stops its live data. A compare series has no parameters.

## Events

- A problem with the symbol or its data (no feed, an interval the symbol cannot build, a failed request) fires `error` with an `Error` whose `source` is the handle's `id`. It has no `code`.
- The feed's own state (`feedState`) is the main series' one.

## Pitfalls

- **Comparing absolute prices.** On a percent scale you compare changes, not levels. To read the level of the second symbol, add it as a second chart.
- **Time zones and sessions.** Alignment is by time in milliseconds. Two symbols with different trading hours leave gaps where one is closed.
- **Passing bars you keep changing.** The chart copied them; changing your array does nothing.
- **Many compare series.** Each is a line on the main pane's right scale. They all share the percent scale and its base: the first bar in view.

## Related

- [Use linear, log, percent and indexed scales](price-scales.md)
- [Understand the four feed functions](../10-data/feed-interface.md)
- [Switch and resample timeframes](../10-data/timeframes.md)
- [Add, configure and remove an indicator](../30-indicators/add-indicator.md)
