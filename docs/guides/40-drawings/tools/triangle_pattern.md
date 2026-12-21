# Draw a triangle pattern

The four touches that make a triangle on a chart: A and C on one trend line, B and D on the other. The tool draws the two lines, fills the area between them and joins A, B, C and D with a dashed zigzag.

## Example

<!-- example: examples/guides/drawing-triangle-pattern.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('triangle_pattern', [{ time: at(320), price: 100 }, { time: at(335), price: 90 }, { time: at(355), price: 98 }, { time: at(372), price: 93 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

An indigo triangle that narrows to the right: an upper line through A and C, a lower line through B and D, a fill, and the letters A, B, C and D at the touches.

## Options

**Tool:** `'triangle_pattern'`, number 90. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **4**.

Order: A and C on one line, B and D on the other, in time order.

**How the user draws it.** After `chart.drawings.setTool('triangle_pattern')`: Place the 4 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('triangle_pattern', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the line. |
| `lineWidth` | number | `2` | Width in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | `'solid'`, `'dashed'` or `'dotted'`. |
| `fillColor` | color | `#2962ff1a` | Fill between the two lines. |
| `showLabels` | true or false | `true` | Write the letters A to D at the four points. |

**A, B, C and D.** The four anchors are four touches, in the order of time. A and C lie on one line; B and D lie on the other. Whether the first line is the upper or the lower one does not matter: a rising A–C over a falling B–D is the usual shape of a symmetrical triangle, and the tool draws what you give it. It draws the line through A and C, the line through B and D, a fill between them and a thin dashed zigzag A–B–C–D. With `showLabels` the letters sit on the outer side of each touch.

The tool does not check that the points are a triangle and does not look for one. A drawing made by your own code, from your own detection of a pattern, is the use it has.

## Events

`drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Giving the points out of order.** The tool joins A–B–C–D as given; it does not sort them by time.
- **A wrong number of anchors.** Any number but 4 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
