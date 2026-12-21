# Measure a price range

A box between two prices with an arrow through it and a label that gives the change in price and in percent.

## Example

<!-- example: examples/guides/drawing-price-range.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('price_range', [{ time: at(350), price: 92 }, { time: at(370), price: 102 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A pale box from the first time to the second and from the first price to the second, a vertical arrow through its middle, and above it (or below it, when the second price is lower) a label such as `+10.00 (+10.87%)`.

## Options

**Tool:** `'price_range'`, number 113. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: the two prices (and times) bounding the band.

**How the user draws it.** After `chart.drawings.setTool('price_range')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('price_range', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the border, the arrows and the label box. |
| `fillColor` | color | `#2962ff26` | Fill of the band or box. |
| `textColor` | color | `#ffffffff` | Color of the label. |
| `fontSize` | number | `12` | Size of the label in CSS pixels, 4 to 96. |

**What it reads.** The change is the second price minus the first, with its percentage of the first. The number of decimals follows the price precision of the symbol. Only the prices are measured: it does not count bars, which is what [the date range](date_range.md) is for. [Measure a move](measure.md) writes both at once; the price range is the same without the bars and the time.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Measure a move](measure.md)
- [Measure a date range](date_range.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
