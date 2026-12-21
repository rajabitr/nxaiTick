# Draw Fibonacci speed resistance arcs

Half circles around a center point, with radii at Fibonacci ratios of the distance to a second point.

## Example

<!-- example: examples/guides/drawing-fib-speed-resist-arcs.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('fib_speed_resist_arcs', [{ time: at(330), price: 90 }, { time: at(375), price: 104 }], { lineWidth: 2 });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A dashed gray line from the center to the second point and half circles around the center, one for each shown ratio (0.236 to 1), each labelled at its top or bottom. The circles bulge in the direction of the second point: downward when it is lower on the screen than the center, upward when higher. The ratio 1 arc passes through the second point.

## Options

**Tool:** `'fib_speed_resist_arcs'`, number 76. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: center and a point at the distance of ratio 1.

**How the user draws it.** After `chart.drawings.setTool('fib_speed_resist_arcs')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('fib_speed_resist_arcs', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the dashed guide line through the anchors. Each level has its own color. |
| `lineWidth` | number | `1` | Width of the arcs in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the arcs. |
| `fillColor` | color | `#0000000c` | Only its alpha is used: each band between two levels takes the color of its level. The fill is the ring between two arcs. An alpha of 0 is no fill. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's own label) at each level. |
| `levels` | list | 8 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |

**Distances are on the screen.** The radius of ratio 1 is the distance in pixels between the two anchors, and every other radius is that distance times its ratio. The arcs are circles, not ellipses in price and time: they keep their shape when you zoom, and the anchors move with the bars. Arcs with a radius under half a pixel are left out.

**The default levels.** A new drawing starts with these. A `levels` list replaces the whole list: to change one level, send all of them. The format of a level and the rules for the list are in [Draw a Fibonacci retracement](fib_retracement.md) and [Change color, width, fill, text and levels](../style.md).

| Ratio | Color | Shown |
|---:|---|---|
| 0.236 | `#787b86` | yes |
| 0.382 | `#f23645` | yes |
| 0.5 | `#ff9800` | yes |
| 0.618 | `#4caf50` | yes |
| 0.786 | `#089881` | yes |
| 1 | `#00bcd4` | yes |
| 1.618 | `#787b86` | no |
| 2.618 | `#2962ff` | no |

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Expecting the arcs to scale with price.** They are round on the screen. Zooming the price scale moves the anchors, and the radius follows the new distance between them.
- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Fibonacci retracement](fib_retracement.md)
- [Draw Fibonacci circles](fib_circles.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
