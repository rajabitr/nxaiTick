# Change the chart type

Draw the main series as candles, hollow candles, OHLC bars, a line, steps, an area, a baseline, high-low lines, columns or Heikin Ashi candles, with one call. Four more types (Renko, Kagi, Line Break, Point & Figure) have their own guide.

## Example

<!-- example: examples/guides/chart-types.html -->
```html
<select id="type"><option>candles</option><option>hollow-candles</option><option>bars</option><option>line</option><option>step-line</option><option>area</option><option>baseline</option><option>high-low</option><option>columns</option><option>heikin-ashi</option></select>
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.setType('heikin-ashi');
  document.getElementById('type').addEventListener('change', (event) => chart.setType(event.target.value));
</script>
```

The page starts with Heikin Ashi candles. The menu calls `chart.setType` with the name you pick.

## Result

400 hourly bars drawn as Heikin Ashi candles. Choosing another name in the menu redraws the same data at once; the data, the volume and the indicators do not change.

## Options

`chart.setType(type)` takes one of these names. A new chart uses `'candles'`. The ten below need nothing else; `'renko'`, `'kagi'`, `'line-break'` and `'point-figure'` take a second argument and redraw the data as elements, not bars: see [Draw Renko, Kagi, Line Break and Point & Figure](chart-types-derived.md).

| `type` | What is drawn for each bar |
|---|---|
| `'candles'` | A body from open to close and a wick from low to high, in the up or the down color. |
| `'hollow-candles'` | Like candles, but a bar that closed at or above its open has an empty body: only its outline. |
| `'bars'` | An OHLC bar: a vertical line from low to high, a tick to the left at the open and a tick to the right at the close. |
| `'line'` | A line through the closes. |
| `'step-line'` | Horizontal steps through the closes. |
| `'area'` | A line through the closes, with the area under it filled down to the bottom of the pane. |
| `'baseline'` | A line through the closes, filled up to a base line: in the up colors where it is above the base line and in the down colors where it is below. The base line is the price in the middle of the pane's height. |
| `'high-low'` | A vertical line from the low to the high of each bar, in the line color. |
| `'columns'` | A column from the bottom of the pane to the close: in the up color if the close is at or above the close before it, in the down color otherwise. |
| `'heikin-ashi'` | Candles of the Heikin Ashi bars, computed from the displayed bars. |

**Heikin Ashi.** For bar `i` of the displayed series: close = (open + high + low + close) / 4. Open = (open + close) / 2 of the Heikin Ashi bar `i − 1`; for the first bar, (open + close) / 2 of the bar itself. High = the largest of the bar's high and the Heikin Ashi open and close. Low = the smallest of the bar's low and the Heikin Ashi open and close. The readout, the last-price label and the price fit use these values. **Indicators use the real bars**, not the Heikin Ashi ones.

**Colors.** The types use the theme's colors: `up` and `down` for candles, bars and columns; `line` for the line, step line and high-low types; `area` for the area fill; `baselineUp` and `baselineDown` for the two fills of the baseline type. Change them with `setStyle` ([Switch themes](themes.md)).

An unknown name throws at once and changes nothing: `nxaiTick: chart type "pie" is not one of candles, hollow-candles, bars, line, step-line, area, baseline, high-low, columns, heikin-ashi, renko, kagi, line-break, point-figure`. Names are lower case with hyphens.

The same names exist as the TypeScript type `ChartType`.

## What changes with the type

- The data do not change. A type only changes how the main series is drawn.
- With a line type (`'line'`, `'step-line'`, `'area'`, `'baseline'`, `'columns'`) the price fit looks at the closes only, not at the highs and lows.
- Changing the type returns the main pane's right price scale to automatic and repaints the base layer.

## Events

None. The chart's `range` event does not fire for a type change, since the bars in view are the same.

## Pitfalls

- **Expecting wicks from a line type.** A line type draws the closes only. If you need to see the highs and lows, use `'high-low'`, `'bars'` or candles.
- **Reading Heikin Ashi prices as real ones.** The readout and the last-price label show the Heikin Ashi values while the type is `'heikin-ashi'`. They are not tradable prices. Switch back to `'candles'` to read the real close.
- **Comparing an indicator to Heikin Ashi candles.** The indicator was computed from the real bars, so a moving average may look off against the Heikin Ashi bodies. That is by design.
- **Looking for a call that returns the current type.** There is none. Keep it in your own state.

## Related

- [Draw Renko, Kagi, Line Break and Point & Figure](chart-types-derived.md)
- [Switch themes](themes.md)
- [Use linear, log, percent and indexed scales](price-scales.md)
- [Show candles from an array](../00-start/static-data.md)
