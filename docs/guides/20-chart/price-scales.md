# Use linear, log, percent and indexed scales

Change how a price scale maps prices to height: linear, logarithmic, percent from the left edge, or indexed to 100.

## Example

<!-- example: examples/guides/price-scales.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.scale('right').setMode('log');          // the main pane's right scale: 'normal', 'log', 'percent' or 'indexed'
  chart.addIndicator('sma', { length: 50 }, { side: 'left' }); // an SMA on a second, left-hand scale
  chart.scale('left').setMode('indexed');
</script>
```

The right scale of the main pane is logarithmic. An SMA is put on the left scale of the same pane, and that scale is indexed to 100.

## Result

The candles on a log scale, with a left axis next to the plot that shows the SMA indexed to 100. The right axis labels are at 1, 2 and 5 times a power of 10 when the range spans a factor of 4 or more, and as on a linear scale otherwise.

## Options

`chart.scale(side?, pane?)` returns a handle for one price scale. `side` is `'right'` (default) or `'left'`. `pane` is a pane id or a source handle, default the main pane, 0. The handle has three methods: `setMode` (below), and `setRange` and `setAuto`, which fix the price range or give it back to the chart ([Set the visible range, the crosshair and the price range from code](visible-range.md)). The one this guide is about is `setMode`:

```js
chart.scale('right').setMode('percent');
chart.scale('left', rsi).setMode('normal');   // the left scale of the pane that holds `rsi`
```

| `mode` | Height is linear in | Axis labels |
|---|---|---|
| `'normal'` | the value | the value |
| `'log'` | the natural logarithm of the value. A value at or below 0 is not drawn | the value, at 1, 2 and 5 times a power of 10 when the range spans a factor of 4 or more, otherwise as for normal |
| `'percent'` | `(value / base − 1) × 100` | the percentage, with a `%` sign |
| `'indexed'` | `value / base × 100` | the indexed value |

**The base.** In the percent and indexed modes, each source on the scale has its own base: its first value at or after the first bar in view (for the main series and for a compare series, the close). A source with no such value, or with a base of 0, is not drawn. **Panning moves the base**: a percent scale always shows the change since the left edge of the view.

**A new scale is normal.** Changing the mode makes the scale automatic, because a range typed in one mode's units means nothing in another's. The user can still drag the axis afterwards ([Pan, zoom and fit](time-navigation.md)).

**Which sources share a scale.** Each scale fits itself to every source on it: the main series and its indicators on the right scale of the main pane, anything with `{ side: 'left' }` on the left. A pane's two scales have their own modes.

An unknown `mode` or `side` is reported through the chart's `error` event (and the console if nobody listens): `scale mode "x" is not one of normal, log, percent, indexed`. A pane that does not exist is reported too.

## Events

None. See [Listen to chart events](events.md) for how mistakes are reported.

## Pitfalls

- **Log with zero or negative values.** Values at or below 0 are not drawn on a log scale. An oscillator that goes negative, such as MACD, is not drawn in log mode. Keep log for prices.
- **Percent on a pane of indicators.** Each source has its own base, so a percent scale in an RSI pane shows each line's change since its first visible value, which is rarely what you want. Use percent and indexed on the price pane.
- **Expecting the base to stay put.** It is the first bar in view. Scroll, and every percentage changes.
- **Adding a compare series and finding the scale in percent.** The first compare series puts the main pane's right scale in percent. Set the mode back, if you want, after you add it ([Overlay a second symbol](compare.md)).
- **Mixing the left and right scales of one pane and reading one axis for both.** A source on the left scale is read against the left axis.

## Related

- [Overlay a second symbol](compare.md)
- [Add, resize and remove panes](panes.md)
- [Pan, zoom and fit](time-navigation.md)
