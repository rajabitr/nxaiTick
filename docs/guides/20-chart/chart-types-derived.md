# Draw Renko, Kagi, Line Break and Point & Figure

Show the price as bricks, lines or columns that depend on how far the price moved, not on the clock.

## Example

<!-- example: examples/guides/chart-types-derived.html -->
```html
<div id="chart" style="height: 400px"></div>
<p id="count"></p>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  chart.setType('renko', { box: 2, wicks: true });              // one brick per 2 price units
  chart.addIndicator('sma', { length: 5 });                     // computed on the bricks
  chart.drawings.add('trend_line', [{ time: data[300].time, price: 95 }, { time: data[350].time, price: 100 }]);
  chart.values().then(([open]) => { document.getElementById('count').textContent = `${open.length} bricks from ${data.length} bars`; });
</script>
```

The page sets Renko bricks of 2 price units with wicks, adds a 5-element SMA and draws one trend line between two bars. `chart.values()` reads the open prices of what is on the chart, so the count it prints is the number of bricks.

## Result

Candle-like bricks, one for every 2 units the close moved, and a line for the SMA through them. The page prints `116 bricks from 400 bars`. The trend line stays between the same two times it was drawn between (bars 300 and 350 of the data), on whatever brick was the last one made at or before each time.

## Try the four types

<!-- example: examples/guides/chart-types-derived-menu.html -->
```html
<select id="type"><option>renko</option><option>kagi</option><option>line-break</option><option>point-figure</option></select>
<span id="count"></span> <span id="error"></span>
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  const options = {
    renko: { box: 2, wicks: true },
    kagi: { reversal: { percent: 1 } },
    'line-break': { lines: 3 },
    'point-figure': { box: 1, reversal: 3 },
  };
  const show = (id, text) => { document.getElementById(id).textContent = text; };
  function choose(type) {
    try { chart.setType(type, options[type]); show('error', ''); }
    catch (error) { return show('error', error.message); }   // a refused option changes nothing
    chart.values().then(([open]) => show('count', `${open.length} elements`));
  }
  document.getElementById('type').addEventListener('change', (event) => choose(event.target.value));
  choose('renko');
  try { chart.setType('line-break', { lines: 11 }); } catch (error) { show('error', error.message); }
</script>
```

Choosing a name in the menu calls `chart.setType` with the options of that type and prints how many elements the chart now has. With these 400 hourly bars, as run in the checker: Renko 116, Kagi 128, Line Break 123, Point & Figure 121. The last line of the script asks for 11 lines, which the chart refuses; the page shows the message `nxaiTick: line-break lines 11 is not a whole number from 1 to 10` and the chart keeps what it showed.

## Options

`chart.setType(type, options?)`. The four types take an options object; every field is optional.

| `type` | Option | Default | Meaning |
|---|---|---|---|
| `'renko'` | `box` | `{ atr: 14 }` | The size of a brick: a price (number above 0) or `{ atr: n }`, the Wilder ATR of `n` bars (whole number, 1 to 500) as of each bar. |
| | `wicks` | `false` | `true`: the first brick a bar makes reaches to the lowest low (up bricks) or highest high (down bricks) since the brick before. |
| `'kagi'` | `reversal` | `{ atr: 14 }` | How far the price must go back to turn the line: a price, `{ atr: n }`, or `{ percent: p }` (above 0, at most 100, of the line's end). |
| `'line-break'` | `lines` | `3` | A line turns only when the close is beyond the last `lines` lines: a whole number, 1 to 10. |
| `'point-figure'` | `box` | `1` | The price of one box, above 0. |
| | `reversal` | `3` | Boxes the price must go back to start a new column: a whole number, 1 to 10. |

Other types take no options. An option that is wrong (a box of 0, `{ percent: 150 }`, `lines: 11`), an option the type does not have, or a type that does not exist, throws at once with a message that names it, and the chart does not change. `chart.type()` returns the type that is set.

## What an element is

These types build **elements** from the closes of the bars on the chart (at the interval that is shown), and show the elements in place of the bars. An element has an open, high, low, close and volume, like a bar, but it is not a time interval: a quiet hour can make nothing, a fast one can make ten.

- **The x axis counts elements.** Zoom, pan, `fit()`, the first view (the last 150 or so elements) and the `range` event's `firstIndex` and `lastIndex` all count elements. With a small box there are more elements than bars: Renko with a box of 0.5 makes 1,216 elements from the same 400 bars. With a large one there are fewer: a box of 5 makes 13.
- **An element has a time.** It is the time of the bar whose close made it; when one bar makes several elements, each one after the first is 1 millisecond later than the one before. The time axis, the crosshair's time label and the `crosshair` event read these times.
- **Indicators are computed on the elements**, as if they were bars. The SMA of 5 above has 116 values, 4 of them empty at the start. This is different from Heikin Ashi, where indicators use the real bars.
- **Drawings, signals, alerts and order lines are placed by time and price**, as on any chart. A drawing keeps its times when you change the type (the example's trend line has the same anchors under Renko and under candles). It is drawn at the element that holds each time, so its shape follows the elements.
- **Volume.** Renko and Line Break put the volume of the bars since the last element on the first element a bar makes. Kagi and Point & Figure add each bar's volume to the line or column it extends.
- **Live data and replay.** A new or changed last bar is read again from the state before it, so the last element can grow, change or be taken back. A replay builds its elements the same way, so what you see at the cursor is what a full build up to that bar gives.
- **Limit.** A build stops at 1,048,576 elements. A box so small that a price needs more is accepted; the elements end there.

How each type is built:

- **Renko.** Bricks are never smaller than the box. A close at or above the top of the last brick plus a box adds up bricks; a close at or below the bottom minus a box adds down bricks. A turn needs two boxes. With an ATR box, no brick is made until the ATR is known (the first `n` bars), and the box can change from brick to brick, because each bar uses the ATR as of that bar. The ATR size is **not** one fixed number for the whole series, as in some other charting tools.
- **Kagi.** One element per line. A line goes on while the close goes on in its direction and turns when the close moves the reversal back. A line is thick (yang) where it rises above the start of the line before it, thin (yin) where it falls below it, and keeps its thickness otherwise.
- **Line Break.** A close beyond the end of the last line adds a line; a close beyond the lowest low or highest high of the last `lines` lines adds a line the other way. Anything else adds nothing.
- **Point & Figure.** Columns of X (rising, up color) and O (falling, down color). Only closes are read. Marks are drawn when a box is at least 5 device pixels high and a column slot 5 wide; below that, columns are filled rectangles.

## Colors

Renko and Line Break use the `up` and `down` colors of the theme. Kagi draws its thick lines in `up` and its thin lines in `down`. Point & Figure draws X in `up` and O in `down`. Change them with `setStyle` ([Switch themes](themes.md)).

## Events

The `range` event reports element indexes, and `crosshair` reports the element under the pointer. A change of type fires the `layout` event once ([Save and load a layout](layouts-save-load.md)). Nothing else is new.

## Pitfalls

- **Reading element indexes as bar indexes.** `firstIndex` 0 and `lastIndex` 115 mean elements. Do not use them to look into your array of bars.
- **Expecting a fixed size on screen.** A time axis is not even: a gap in the labels can be a long quiet time or a few elements.
- **A box that fits a different price.** A box of 1 is tiny on BTC at 90,000 and huge on a stock at 3. Use `{ atr: n }`, or a percent for Kagi, when you do not know the price level. The Point & Figure box has no ATR form; compute one from the last close.
- **Few bars.** An ATR box needs `n` bars before the first brick. With 10 bars and the default ATR of 14, Renko has no bricks at all (`chart.values()` is empty); a fixed box of 1 gives 9 from the same bars.
- **Mixing up Heikin Ashi and these.** Heikin Ashi keeps one candle per bar and indicators use the real bars. These four replace the bars, and indicators follow the elements.
- **The React `type` prop.** `<NxaiChart type="renko">` sets the type with its default options. For a box or a reversal, call `chartRef.current.setType('renko', { box: 2 })` yourself.
- **Saving the options.** A layout stores them (`typeOptions`), so loading it brings them back.

## Related

- [Change the chart type](chart-types.md)
- [Use linear, log, percent and indexed scales](price-scales.md)
- [Save and load a layout](layouts-save-load.md)
- [Start a replay from a chosen bar](../60-replay/start.md)
- [Switch themes](themes.md)
