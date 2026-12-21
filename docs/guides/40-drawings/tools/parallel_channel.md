# Draw a parallel channel

Two parallel lines with a fill between them, and optionally a dashed line along the middle.

## Example

<!-- example: examples/guides/drawing-parallel-channel.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('parallel_channel', [{ time: at(330), price: 90 }, { time: at(390), price: 100 }, { time: at(330), price: 84 }], { lineColor: '#3b82f6', extendRight: true });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A blue channel that rises from bar 330 to bar 390, with a fill between its two edges, a dashed middle line and both edges extended to the right edge of the plot.

## Options

**Tool:** `'parallel_channel'`, number 20. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **3**.

Order: the upper edge's two ends, then a point the lower edge passes through.

**How the user draws it.** After `chart.drawings.setTool('parallel_channel')`: Place the 3 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('parallel_channel', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the line. |
| `lineWidth` | number | `2` | Width in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | `'solid'`, `'dashed'` or `'dotted'`. |
| `fillColor` | color | `#2962ff33` | Fill between the two edges. |
| `extendLeft` | true or false | `false` | Continue both edges to the left edge of the plot. |
| `extendRight` | true or false | `false` | Continue both edges to the right edge of the plot. |
| `showMiddle` | true or false | `true` | Draw the dashed line along the middle of the channel. |

**The third anchor.** The first two anchors are the two ends of the upper edge. The third is any point that the lower edge must pass through: the lower edge is the upper edge moved up or down until it reaches the third anchor's price at the third anchor's time. Only that vertical gap counts, so the time of the third anchor can be anything; a handle on the lower edge moves it up or down. Put the third anchor under the upper edge for a channel that goes down from its top, over it for a channel that goes up.

## Events

`drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Giving two anchors.** The channel takes three. Two are refused with code 2 (`anchor-count`).
- **A wrong number of anchors.** Any number but 3 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
