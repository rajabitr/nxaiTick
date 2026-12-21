# Draw a Gann box with a fixed scale

A Gann box whose height is set by a price per bar instead of by the second point: the Gann fan inside it is a true 1×1 line at that scale.

## Example

<!-- example: examples/guides/drawing-gannbox-fixed.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('gannbox_fixed', [{ time: at(330), price: 88 }, { time: at(380), price: 100 }], { scaleRatio: 0.25 });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A box that starts at the first anchor and ends at the time of the second, as high as the number of bars between them times 0.25. Up the box if the second anchor is above the first, down if below. It has the grid of the Gann box and, from the first corner, a ray for each of the nine Gann angles drawn in the colors of the level table, cut at the box.

## Options

**Tool:** `'gannbox_fixed'`, number 87. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: corner A, then B (sets the end time and whether the box goes up or down); the height is `scaleRatio` per bar.

**How the user draws it.** After `chart.drawings.setTool('gannbox_fixed')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('gannbox_fixed', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the two dashed diagonals of the box. |
| `lineWidth` | number | `1` | Width of the grid lines in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the grid lines. |
| `fillColor` | color | `#0000001a` | Only its alpha is used: each band between two levels takes the color of its level. The bands are drawn between neighbouring ratios, across the height and across the width. An alpha of 0 is no fill. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's own label) along the top and the left edge. |
| `levels` | list | 7 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |
| `scaleRatio` | number | `0.25` | Price units per bar, above 0. The box is as high as `scaleRatio` times the number of bars from A to B. |

**The fixed scale.** The height of the box is `scaleRatio × bars`, where `bars` is the number of bars on the time scale between the two anchors. The time of B sets the width. The price of B only says whether the box goes up (B at or above A) or down. The second handle sits on the corner of the box, not on B.

**Choosing `scaleRatio`.** It is in price units per bar, so it depends on the market. The default is 0.25, which suits prices near 100 and hourly bars. For a price near 40 000, a value of a few tens is typical. If the box is far higher than the chart, the value is too large.

**The rays.** A ray from A for each angle of the [Gann fan](gannbox_fan.md) (1×8 to 8×1), whatever the table of levels says. The 1×1 ray goes to the far corner of the box.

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

- **Leaving `scaleRatio` at 0.25 on another market.** A bitcoin chart needs a value in the tens or hundreds; a forex pair needs a small fraction. Set it with `setDefaults` once per symbol.
- **Setting `scaleRatio` on another tool.** Only this one has it.
- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Gann box](gannbox.md)
- [Draw a Gann fan](gannbox_fan.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
