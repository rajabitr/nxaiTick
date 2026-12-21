# Draw a Gann fan

Rays from a point at the Gann angles: 1×8, 1×4, 1×3, 1×2, 1×1, 2×1, 3×1, 4×1 and 8×1.

## Example

<!-- example: examples/guides/drawing-gannbox-fan.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('gannbox_fan', [{ time: at(330), price: 88 }, { time: at(360), price: 100 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

Nine rays from the first anchor that run to the edge of the plot, each in its own color and labelled at its end with its angle, and a faint fill between neighbouring rays. The ray labelled `1x1` passes through the second anchor.

## Options

**Tool:** `'gannbox_fan'`, number 88. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: origin A, then B on the 1×1 line.

**How the user draws it.** After `chart.drawings.setTool('gannbox_fan')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('gannbox_fan', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the line. The rays take the colors of their levels. |
| `lineWidth` | number | `1` | Width of the rays in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the rays. |
| `fillColor` | color | `#0000001a` | Only its alpha is used: each band between two levels takes the color of its level. An alpha of 0 is no fill. |
| `showLabels` | true or false | `true` | Write the label of each level at the end of its ray. |
| `levels` | list | 9 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |

**The angles.** Let `dx` and `dy` be the distance from A to B across and up or down. The ray of ratio `r` goes through the point `dx` across and `r × dy` up or down from A, so ratio 1 is the line through B and ratio 2 is twice as steep. The default levels are labelled `1x8` to `8x1` in the way traders write them: price units by bars. The ratios are 0.125, 0.25, 1/3, 0.5, 1, 2, 3, 4 and 8.

Because B fixes the 1×1 line, drag it to set the scale of the fan: a steeper 1×1 gives a steeper fan. For a fan whose scale is a fixed price per bar, see [the fixed-scale box](gannbox_fixed.md).

**The default levels.** A new drawing starts with these. A `levels` list replaces the whole list: to change one level, send all of them. The format of a level and the rules for the list are in [Draw a Fibonacci retracement](fib_retracement.md) and [Change color, width, fill, text and levels](../style.md).

| Ratio | Color | Shown |
|---:|---|---|
| 0.125 (`1x8`) | `#787b86` | yes |
| 0.25 (`1x4`) | `#f23645` | yes |
| 0.333 (`1x3`) | `#ff9800` | yes |
| 0.5 (`1x2`) | `#4caf50` | yes |
| 1 (`1x1`) | `#089881` | yes |
| 2 (`2x1`) | `#00bcd4` | yes |
| 3 (`3x1`) | `#2962ff` | yes |
| 4 (`4x1`) | `#9c27b0` | yes |
| 8 (`8x1`) | `#787b86` | yes |

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Gann box](gannbox.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
