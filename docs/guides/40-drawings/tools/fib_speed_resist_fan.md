# Draw a Fibonacci speed resistance fan

Rays from a starting point that divide a box into Fibonacci fractions of its height and of its width. The box is set by two opposite corners.

## Example

<!-- example: examples/guides/drawing-fib-speed-resist-fan.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('fib_speed_resist_fan', [{ time: at(330), price: 88 }, { time: at(380), price: 102 }], { lineWidth: 2 });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A dashed box with the origin at one corner and the opposite corner at the other, and from the origin a fan of rays that run on to the edge of the plot: one set through the right side of the box at 0.25, 0.382, 0.5, 0.618, 0.75 and 1 of its height, one through the top side at the same fractions of its width, with a faint fill between neighbouring rays.

## Options

**Tool:** `'fib_speed_resist_fan'`, number 75. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: origin and opposite corner of the box.

**How the user draws it.** After `chart.drawings.setTool('fib_speed_resist_fan')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('fib_speed_resist_fan', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the dashed box. |
| `lineWidth` | number | `1` | Width of the rays in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the rays. |
| `fillColor` | color | `#0000000c` | Only its alpha is used: each band between two levels takes the color of its level. An alpha of 0 is no fill. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's own label) at each level. |
| `levels` | list | 7 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |

**Two fans.** The price fan has a ray from the origin through the point on the far vertical side of the box at `r` of its height. The time fan has a ray through the point on the far horizontal side at `r` of its width. Ratio 1 is the diagonal of the box and is drawn once. Every ray is drawn from the origin on past the box to the edge of the plot.

Labels sit at the ends of the rays on the box: the price fan's on the vertical side, the time fan's on the horizontal side. The corner may be above or below the origin and to its left or its right; the fan follows.

**The default levels.** A new drawing starts with these. A `levels` list replaces the whole list: to change one level, send all of them. The format of a level and the rules for the list are in [Draw a Fibonacci retracement](fib_retracement.md) and [Change color, width, fill, text and levels](../style.md).

| Ratio | Color | Shown |
|---:|---|---|
| 0 | `#787b86` | yes |
| 0.25 | `#f23645` | yes |
| 0.382 | `#ff9800` | yes |
| 0.5 | `#4caf50` | yes |
| 0.618 | `#089881` | yes |
| 0.75 | `#00bcd4` | yes |
| 1 | `#787b86` | yes |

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
