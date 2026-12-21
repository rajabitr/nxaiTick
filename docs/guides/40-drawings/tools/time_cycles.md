# Draw time cycles

Arches that repeat at a fixed period: each is a half ellipse as wide as the period and as high as the distance from A to B in price.

## Example

<!-- example: examples/guides/drawing-time-cycles.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('time_cycles', [{ time: at(330), price: 90 }, { time: at(345), price: 100 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

Half ellipses that stand on the price of the first anchor, each one period wide and 10 high (the price distance to the second anchor), in a row to the right and the left of the first anchor as far as the plot goes, with a pale fill.

## Options

**Tool:** `'time_cycles'`, number 106. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: A on the baseline, B the arch's height and side.

**How the user draws it.** After `chart.drawings.setTool('time_cycles')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('time_cycles', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the arches. |
| `lineWidth` | number | `2` | Width of the arches in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the arches. |
| `fillColor` | color | `#2962ff1a` | Fill of the arches. An alpha of 0 is no fill. |

**Width and height.** The width of each arch is the time from A to B. The height is the price from A to B: the arches go up when B is above A and hang down when B is below it. All arches stand on the price of A. The first arch starts at the time of A. At most 500 arches are drawn.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw cyclic lines](cyclic_lines.md)
- [Draw a sine line](sine_line.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
