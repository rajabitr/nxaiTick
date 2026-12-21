# Measure a date and price range

A box with both measures: the change in price and percent, the bars, the span of time and the volume.

## Example

<!-- example: examples/guides/drawing-date-and-price-range.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('date_and_price_range', [{ time: at(340), price: 90 }, { time: at(375), price: 102 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A pale box with a vertical and a horizontal arrow through its middle and a label of three lines above it (below it when the second price is lower): the change such as `+12.00 (+13.33%)`, the bars and span such as `35 bars, 1d 11h`, and the volume such as `Vol 38.5K`.

## Options

**Tool:** `'date_and_price_range'`, number 115. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: opposite corners of the box; reads the bars' volume.

**How the user draws it.** After `chart.drawings.setTool('date_and_price_range')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('date_and_price_range', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the border, the arrows and the label box. |
| `fillColor` | color | `#2962ff26` | Fill of the band or box. |
| `textColor` | color | `#ffffffff` | Color of the label. |
| `fontSize` | number | `12` | Size of the label in CSS pixels, 4 to 96. |

**What it reads.** The same as [the price range](price_range.md) and [the date range](date_range.md) together: the change in price from the first anchor to the second, the bars and the time between them, and the volume of those bars. [Measure a move](measure.md) is nearly the same without the volume.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Measure a move](measure.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
