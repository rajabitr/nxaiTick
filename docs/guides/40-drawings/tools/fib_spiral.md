# Draw a Fibonacci spiral

A golden spiral around a center point. Each quarter turn is the golden ratio, about 1.618, farther from the center than the one before.

## Example

<!-- example: examples/guides/drawing-fib-spiral.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('fib_spiral', [{ time: at(355), price: 96 }, { time: at(370), price: 101 }], { lineColor: '#f59e0b', lineWidth: 3 });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

An orange spiral that winds out from the center. It passes through the second anchor, narrows toward the center on the inside and widens past the edges of the plot on the outside. A dashed line joins the two anchors.

## Options

**Tool:** `'fib_spiral'`, number 78. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: center and the point the spiral passes through.

**How the user draws it.** After `chart.drawings.setTool('fib_spiral')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('fib_spiral', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#ff9800ff` | Color of the spiral. The line that joins the anchors is drawn in the same color, dashed. |
| `lineWidth` | number | `2` | Width of the spiral in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the spiral. |

**Size and turn.** The distance in pixels from the center to the second anchor is the radius at that point. Moving the second anchor around the center turns the spiral; moving it nearer or farther scales it. The spiral has no levels, no labels and no fill, and it is cut at 40 quarter turns in each direction.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Fibonacci retracement](fib_retracement.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
