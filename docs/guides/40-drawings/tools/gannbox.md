# Draw a Gann box

A box divided by lines at fixed ratios of its width and height, with the two diagonals. It is a grid for judging time and price against each other.

## Example

<!-- example: examples/guides/drawing-gannbox.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('gannbox', [{ time: at(330), price: 88 }, { time: at(390), price: 106 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A box with a grid: vertical and horizontal lines at 0, 0.25, 0.382, 0.5, 0.618, 0.75 and 1 of the width and the height, in the colors of the levels, a faint fill between neighbouring lines, two dashed diagonals, and the ratios written along the top and the left side.

## Options

**Tool:** `'gannbox'`, number 85. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: opposite corners of the box.

**How the user draws it.** After `chart.drawings.setTool('gannbox')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('gannbox', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the two dashed diagonals of the box. |
| `lineWidth` | number | `1` | Width of the grid lines in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the grid lines. |
| `fillColor` | color | `#0000001a` | Only its alpha is used: each band between two levels takes the color of its level. The bands are drawn between neighbouring ratios, across the height and across the width. An alpha of 0 is no fill. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's own label) along the top and the left edge. |
| `levels` | list | 7 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |

**The grid.** A level of ratio `r` is a vertical line at `r` of the width from the first corner and a horizontal line at `r` of the height. Ratios 0 and 1 are the sides of the box. A ratio above 1 puts the line outside the box. All the ratios are of the box as drawn, so dragging a corner rescales the grid.

The box is a rectangle in time and price, and its diagonals are straight on the screen. Use [the fixed-scale box](gannbox_fixed.md) when you want a set price per bar.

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

- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Gann square](gannbox_square.md)
- [Draw a Gann fan](gannbox_fan.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
