# Set the visible range, the crosshair and the price range from code

Show the bars between two times, put the crosshair on a bar, fix the prices on the scale and choose how many decimals a price has.

## Example

<!-- example: examples/guides/visible-range.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  chart.setVisibleRange({ from: data[100].time, to: data[199].time }); // bars 100 to 199 fill the plot
  chart.setCrosshair({ time: data[150].time });                        // the crosshair on bar 150
  chart.scale('right').setRange({ from: 90, to: 110 });                // prices 90 to 110 fill the height
  chart.setPrecision(1);                                               // one decimal in every price
  chart.on('range', ({ firstIndex, lastIndex }) => console.log('bars', firstIndex, 'to', lastIndex));
</script>
```

The page shows bars 100 to 199 of 400, puts the crosshair on bar 150, fixes the right price scale to 90 to 110, and prints every change of the visible bars to the console.

## Result

Exactly 100 hourly candles across the plot (bars 100 to 199), a crosshair on bar 150 and a price axis from 90 to 110 whose labels have one decimal: `95.0`, `100.0` and `105.0`. The console shows `bars 100 to 199`. Moving the pointer over the chart takes the crosshair away from bar 150, as the pointer's own crosshair replaces it.

A second page puts the newest day and a half in view and lets a button return the price scale to automatic:

<!-- example: examples/guides/visible-range-follow.html -->
```html
<button id="auto">Prices: automatic</button>
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  // Show the last day and a half, from the newest bar back; the plot keeps these times when it is resized.
  const last = data.at(-1).time;
  chart.setVisibleRange({ from: new Date(last - 36 * 3_600_000), to: new Date(last) });
  chart.scale('right').setRange({ from: 95, to: 108 });
  document.getElementById('auto').addEventListener('click', () => chart.scale('right').setAuto());
  chart.on('crosshair', ({ index, time }) => { if (index >= 0) document.title = new Date(time).toISOString(); });
</script>
```

## Options

| Call | Takes | Meaning |
|---|---|---|
| `chart.setVisibleRange({ from, to })` | times in milliseconds or `Date`s, `from` at most `to` | Shows the bars whose time is from `from` to `to`, both included, across the whole plot. |
| `chart.visibleRange()` | none | `{ from, to, firstIndex, lastIndex }` as the last frame reported it: the times and indexes of the first and last bar in view. `null` before the first frame with bars. |
| `chart.setCrosshair(at)` | `{ time, price? }`, a time in milliseconds, or `null` | Puts the crosshair on the bar nearest to `time`, at `price` (default the close of that bar). `null` takes it away. |
| `chart.scale(side, pane).setRange({ from, to })` | two different finite numbers | Fixes the bottom and the top of one price scale, in the units of its labels (for a percent scale, percent). Swapped values are put in order: `{ from: 110, to: 90 }` gives 90 to 110. |
| `chart.scale(side, pane).setAuto()` | none | The scale fits the bars in view again. |
| `chart.setPrecision(n)` | whole number 0 to 12, or `'auto'` | The number of decimals of every price: axis labels, last-price label, crosshair label and the readout. `'auto'` (or `undefined`) goes back to what the data or the feed says. Also an option of `createChart`. |

**Visible range.**

- The range is in time, so it does not depend on the width of the chart: until the user pans or zooms, a chart that becomes wider or narrower shows the same bars. The user's pan or zoom replaces it.
- From 400 bars, `from` = bar 100 and `to` = bar 199 shows bars 100 to 199 (`firstIndex` 100, `lastIndex` 199). Times between bars pick the bars inside: half an hour after bar 100 and half an hour before bar 199 shows bars 101 to 198.
- A time before the first bar or after the last is fine. The plot shows the bars there are: with `from` years before the data and `to` at bar 10, `visibleRange()` gives `firstIndex` 0 and `lastIndex` 10.
- The bars cannot be more than 200 pixels apart ([Pan, zoom and fit](time-navigation.md)). A range of one bar (`from` equal to `to`) shows about four bars: bars 197 to 200 for bar 200.
- A range that is not a range (`from` after `to`, a string, `NaN`) throws and changes nothing: `nxaiTick: a visible range is { from, to }, times in milliseconds or Dates with from at most to, not 1766602800000 and 1766584800000`.
- With a derived type ([Renko, Kagi, Line Break and Point & Figure](chart-types-derived.md)) the range counts elements, and `from` and `to` are the times of elements.
- `fit()` shows the whole series again and sets the price scale to automatic.

**Crosshair.**

- The `crosshair` event reports the bar the crosshair is on: `{ time, index, pane }`, with `time` null and `index` −1 when there is none. A crosshair set by code fires it, as one made by the pointer does.
- A time in view that is not exactly a bar goes to the nearest bar; half an hour after bar 382 of hourly bars is bar 383. A time outside the bars in view, or a price outside the plot, puts no crosshair on the chart.
- Use it to make charts follow each other. [Show several charts in a grid](../95-ui/multi-chart.md) does that for you.

**Price scale.**

- `setRange` makes the scale manual; the chart panes report it as `auto: false` with `from` and `to` (`chart.panes()`, `pane:changed`).
- The scale goes back to automatic after `setAuto()`, after `fit()`, after `setType`, and after a change of its mode (`setMode`): a range written in one mode's units means nothing in another.
- Equal numbers throw a `RangeError`, a string or `NaN` a `TypeError`, and the scale stays as it was: `nxaiTick: a price range is { from, to }, two different finite numbers, not 5 and 5`. `setAuto` takes only `true`: `setAuto(false)` throws (give a range to make the scale manual). See [Handle errors](../00-start/errors.md).

**Precision.**

- `setPrecision(13)` throws: `nxaiTick: precision 13 is not 'auto' nor a whole number from 0 to 12`.
- Without it a price has as many decimals as the data needs: a feed's `SymbolInfo.pricePrecision`, `setData`'s `pricePrecision` option, or what the core chooses from the prices.
- It rounds the text only; the data and the indicators keep all their digits.

## Events

`on('range')` fires after `setVisibleRange` with the new `{ from, to, firstIndex, lastIndex }`, as after any pan or zoom. `on('crosshair')` fires after `setCrosshair`. `on('pane:changed')` fires when a price scale changes, by code or by the user. A visible range or a crosshair is not part of a layout, so `on('layout')` does not fire for them; a manual price range and the precision are, and do ([Save and load a layout](layouts-save-load.md)).

## Pitfalls

- **Calling it before a feed has data.** Calls are applied in order, so with static data `setVisibleRange` right after `setData` works, even before the first frame. With a feed, call it when the promise of `setSymbol` or `setInterval` resolves: that is when the first page of history is shown.
- **Expecting the range to stay.** The user's drag or wheel, `fit()` and new data that the user has not scrolled away from change what is in view. Listen to `on('range')`.
- **Reading `visibleRange()` right after setting it.** It reports the last frame, so it still has the old values until the next frame. Use the `range` event, or wait for it.
- **A fixed price range on a moving price.** A manual scale does not follow the price. If the price leaves 90 to 110 the candles leave the plot. Call `setAuto()`, or double-click the price axis.
- **Precision of 2 on a cheap coin.** A price of 0.000041 shows as `0.00`. Leave precision on `'auto'` unless you know the range of prices.
- **Giving the crosshair a time outside the bars in view.** It shows nothing, and the `crosshair` event does not fire. Set the visible range first.

## Related

- [Pan, zoom and fit](time-navigation.md)
- [Use linear, log, percent and indexed scales](price-scales.md)
- [Read values under the crosshair](crosshair.md)
- [Show several charts in a grid](../95-ui/multi-chart.md)
- [Save and load a layout](layouts-save-load.md)
