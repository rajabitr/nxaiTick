# Draw a Fibonacci wedge

Two rays from an apex and arcs between them at Fibonacci ratios of the distance to the first ray's point.

## Example

<!-- example: examples/guides/drawing-fib-wedge.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('fib_wedge', [{ time: at(330), price: 97 }, { time: at(375), price: 106 }, { time: at(375), price: 88 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

Two indigo rays from the apex, through the second and the third anchor and on to the edge of the plot, and between them arcs at 0.236, 0.382, 0.5, 0.618, 0.786 and 1 of the distance from the apex to the second anchor, each labelled, with a faint fill between neighbouring arcs.

## Options

**Tool:** `'fib_wedge'`, number 79. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **3**.

Order: apex, then one point on each side.

**How the user draws it.** After `chart.drawings.setTool('fib_wedge')`: Place the 3 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('fib_wedge', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the two rays. |
| `lineWidth` | number | `1` | Width of the two rays in CSS pixels, above 0 and at most 16. The arcs are painted at the width of the level lines. |
| `lineDash` | choice | `'solid'` | Dash of the rays and of the arcs. |
| `fillColor` | color | `#0000000c` | Only its alpha is used: each band between two levels takes the color of its level. The fill is the ring between two arcs. An alpha of 0 is no fill. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's own label) at each level. |
| `levels` | list | 6 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |

**Distances are on the screen.** The arc of ratio `r` is a circle of `r` times the pixel distance between the apex and the second anchor, cut to the angle between the two rays. The ratio 1 arc ends on the second ray's direction, at the distance of the second anchor. Pick the third anchor at any distance: only its direction from the apex counts.

**The default levels.** A new drawing starts with these. A `levels` list replaces the whole list: to change one level, send all of them. The format of a level and the rules for the list are in [Draw a Fibonacci retracement](fib_retracement.md) and [Change color, width, fill, text and levels](../style.md).

| Ratio | Color | Shown |
|---:|---|---|
| 0.236 | `#787b86` | yes |
| 0.382 | `#f23645` | yes |
| 0.5 | `#ff9800` | yes |
| 0.618 | `#4caf50` | yes |
| 0.786 | `#089881` | yes |
| 1 | `#00bcd4` | yes |

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 3 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Fibonacci retracement](fib_retracement.md)
- [Draw Fibonacci speed resistance arcs](fib_speed_resist_arcs.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
