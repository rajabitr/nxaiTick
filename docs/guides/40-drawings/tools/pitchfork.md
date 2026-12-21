# Draw an Andrews pitchfork

A median line through the midpoint of two pivots, and pairs of lines parallel to it. Price tends to stay between the lines and bounce off them.

## Example

<!-- example: examples/guides/drawing-pitchfork.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('pitchfork', [{ time: at(320), price: 90 }, { time: at(345), price: 102 }, { time: at(360), price: 93 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

An indigo median that starts at the first anchor, passes between the two pivots and runs on to the right edge of the plot, a segment joining the two pivots, and two pairs of parallel lines in the colors of their levels: the 0.5 pair halfway between the median and the pivots, and the 1 pair through the pivots. A pale fill lies between neighbouring lines.

## Options

**Tool:** `'pitchfork'`, number 80. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **3**.

Order: handle start, then the two pivots.

**How the user draws it.** After `chart.drawings.setTool('pitchfork')`: Place the 3 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('pitchfork', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the median and of the segment between the two pivots. Each level line has the color of its level. |
| `lineWidth` | number | `1` | Width of the level lines in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the level lines. |
| `fillColor` | color | `#0000001a` | Only its alpha is used: each band between two levels takes the color of its level. An alpha of 0 is no fill. |
| `levels` | list | 9 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |

**The anchors.** The first anchor, P0, is where the handle starts. The other two, P1 and P2, are the two pivots: usually a swing high and a swing low that follow P0. M is the midpoint of P1 and P2. The median is the ray from P0 through M, and it runs on to the right edge of the plot. The segment from P1 to P2 is drawn too.

**The levels.** A level of ratio `r` is a pair of lines parallel to the median: one through `M + r × (P1 − M)` and one through `M − r × (P1 − M)`. Ratio 1 passes through P1 and P2 themselves (for the Andrews fork). A new drawing shows the 0.5 and the 1 pair and has the others switched off in the table; give `levels` with `visible: true` to show them.

**Variants.** The five tools of this family differ in where the median starts and how the tines are spaced. Andrews (this tool) starts at P0. [Schiff](schiff_pitchfork.md) starts at P0's time, halfway in price to P1. [Modified Schiff](schiff_pitchfork_modified.md) starts at the midpoint of P0 and P1. [Inside](inside_pitchfork.md) starts at P0 like Andrews, with tines at half the spacing. [Pitchfan](pitchfan.md) draws rays from P0 instead of parallel lines.

**The default levels.** A new drawing starts with these. A `levels` list replaces the whole list: to change one level, send all of them. The format of a level and the rules for the list are in [Draw a Fibonacci retracement](fib_retracement.md) and [Change color, width, fill, text and levels](../style.md).

| Ratio | Color | Shown |
|---:|---|---|
| 0.25 | `#787b86` | no |
| 0.382 | `#f23645` | no |
| 0.5 | `#ff9800` | yes |
| 0.618 | `#4caf50` | no |
| 0.75 | `#089881` | no |
| 1 | `#00bcd4` | yes |
| 1.5 | `#2962ff` | no |
| 1.75 | `#9c27b0` | no |
| 2 | `#787b86` | no |

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Anchors in the wrong order.** The order is the handle start, then the two pivots. The median is drawn from P0 through the midpoint of P1 and P2: swap P0 with a pivot and you get a different fork.
- **A wrong number of anchors.** Any number but 3 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Schiff pitchfork](schiff_pitchfork.md)
- [Draw a pitchfan](pitchfan.md)
- [Draw a parallel channel](parallel_channel.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
