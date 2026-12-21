# Draw a projection

A move A to B, a point C, and the same move repeated from C: the leg from C to D has the same size and the same direction as the leg from A to B.

## Example

<!-- example: examples/guides/drawing-projection.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('projection', [{ time: at(330), price: 90 }, { time: at(345), price: 100 }, { time: at(360), price: 92 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A filled triangle through A, B and C, a dashed arrow from C to the projected point D, and two labels with the change: one on A to B such as `+10.00 (+11.11%)` and one at D for C to D, such as `+10.00 (+10.87%)`.

## Options

**Tool:** `'projection'`, number 117. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **3**.

Order: A, B, C; the leg from C repeats A to B.

**How the user draws it.** After `chart.drawings.setTool('projection')`: Place the 3 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('projection', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the triangle, of the arrow and of the label boxes. |
| `lineWidth` | number | `1` | Width of the triangle and of the arrow in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the triangle. The arrow is always dashed. |
| `fillColor` | color | `#2962ff1f` | Fill of the triangle. |
| `textColor` | color | `#ffffffff` | Color of the labels. |
| `fontSize` | number | `12` | Size of the labels in CSS pixels, 4 to 96. |

**Where D is.** D is C moved by the same time and the same price as from A to B: `D.time = C.time + (B.time − A.time)` and `D.price = C.price + (B.price − A.price)`. D is not an anchor and has no handle: change B or C and it moves. The two labels give the change in price of the first leg and of the projected one.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 3 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Fibonacci retracement](fib_retracement.md)
- [Measure a move](measure.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
