# Draw a Gann square

A Gann box that is always square on the screen, with a quarter circle at each ratio around the first corner.

## Example

<!-- example: examples/guides/drawing-gannbox-square.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('gannbox_square', [{ time: at(330), price: 88 }, { time: at(360), price: 100 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A square grid with the same lines as the Gann box, two dashed diagonals, and quarter circles centred on the first corner, one for each ratio up to 1.

## Options

**Tool:** `'gannbox_square'`, number 86. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: corner A, then the point B that sets the square's side.

**How the user draws it.** After `chart.drawings.setTool('gannbox_square')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('gannbox_square', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the two dashed diagonals of the box. |
| `lineWidth` | number | `1` | Width of the grid lines in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the grid lines. |
| `fillColor` | color | `#0000001a` | Only its alpha is used: each band between two levels takes the color of its level. The bands are drawn between neighbouring ratios, across the height and across the width. An alpha of 0 is no fill. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's own label) along the top and the left edge. |
| `levels` | list | 7 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |

**The square.** The side is the larger of the horizontal and the vertical distance, in pixels, between A and B, and the square lies on the side of A where B is. So B only chooses the size and the direction; it may lie off the far corner, and the second handle sits on the corner of the square. The grid and the labels are those of the [Gann box](gannbox.md).

**The quarter circles.** For each shown ratio up to 1, a quarter circle around A with a radius of that ratio of the side, from the horizontal side to the vertical side.

**The default levels.** A new drawing starts with these. A `levels` list replaces the whole list: to change one level, send all of them. The format of a level and the rules for the list are in [Draw a Fibonacci retracement](fib_retracement.md) and [Change color, width, fill, text and levels](../style.md).

| Ratio | Color | Shown |
|---:|---|---|
| 0 | `#787b86` | yes |
| 0.25 | `#f23645` | yes |
| 0.382 | `#ff9800` | yes |
| 0.5 | `#4caf50` | yes |
| 0.618 | `#089881` | yes |
| 0.75 | `#00bcd4` | yes |
| 1 | `#2962ff` | yes |

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Expecting the second anchor to stay on the corner.** The tool keeps the anchor you gave. Only its handle is moved to the corner of the square.
- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Gann box](gannbox.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
