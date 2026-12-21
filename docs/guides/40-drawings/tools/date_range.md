# Measure a date range

A band across the whole height of the plot between two times, with the number of bars, the span of time and the volume.

## Example

<!-- example: examples/guides/drawing-date-range.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('date_range', [{ time: at(330), price: 95 }, { time: at(380), price: 95 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A pale band from the first time to the second across the full height of the plot, with a line at each edge, a horizontal arrow through the middle and, above it, a label of two lines such as `50 bars, 2d 2h` and `Vol 54.5K`.

## Options

**Tool:** `'date_range'`, number 114. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: start and end of the time range; reads the bars' volume.

**How the user draws it.** After `chart.drawings.setTool('date_range')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('date_range', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the border, the arrows and the label box. |
| `fillColor` | color | `#2962ff26` | Fill of the band or box. |
| `textColor` | color | `#ffffffff` | Color of the label. |
| `fontSize` | number | `12` | Size of the label in CSS pixels, 4 to 96. |

**What it reads.** The number of bars is counted on the chart's time scale between the two times. The span is written in days, hours and minutes. The volume is the sum of the volume of the bars from the first time to the second, written as `Vol 12.3K` (or `M`, `B`). It reads the bars of the displayed series, so it follows the interval you show and a replay. The prices of the anchors only set the height of the arrow.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Measure a move](measure.md)
- [Measure a date and price range](date_and_price_range.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
