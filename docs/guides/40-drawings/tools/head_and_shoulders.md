# Draw a head and shoulders

A head and shoulders top or bottom: three peaks with the middle one the highest, the neckline through the two troughs between them, and the pattern shaded.

## Example

<!-- example: examples/guides/drawing-head-and-shoulders.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('head_and_shoulders', [
    { time: at(310), price: 92 }, { time: at(325), price: 100 }, { time: at(335), price: 95 },
    { time: at(348), price: 106 }, { time: at(358), price: 95.5 }, { time: at(370), price: 101 },
    { time: at(385), price: 93 },
  ], { lineColor: '#6366f1', textColor: '#6366f1', fillColor: '#6366f126' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A zigzag through the seven points, with the labels `Left Shoulder`, `Head` and `Right Shoulder`, the area between the zigzag and the neckline shaded, and a dashed neckline through neck 1 and neck 2 that runs from the time of the first point to the time of the last.

## Options

**Tool:** `'head_and_shoulders'`, number 95. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **7**.

Order: start, left shoulder, neck 1, head, neck 2, right shoulder, end.

**How the user draws it.** After `chart.drawings.setTool('head_and_shoulders')`: Place the 7 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('head_and_shoulders', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#9c27b0ff` | Color of the zigzag and of the dashed cross lines. |
| `lineWidth` | number | `2` | Width of the zigzag in CSS pixels, above 0 and at most 16. The cross lines are 1 pixel. |
| `lineDash` | choice | `'solid'` | Dash of the zigzag. |
| `fillColor` | color | `#9c27b01f` | Fill of the two triangles. An alpha of 0 is no fill. |
| `textColor` | color | `#9c27b0ff` | Color of the letters and the ratios. |
| `fontSize` | number | `12` | Size of the letters and the ratios in CSS pixels, 4 to 96. |
| `showLabels` | true or false | `true` | Write the letters at the points and the ratios on the cross lines. |

**The neckline.** It is the straight line through the two neck points (anchors 3 and 5), cut to the times of the first and the last anchor. It may slope. The tool does not check that the head is higher than the shoulders or that the shoulders are level: it draws what you place. For an inverse head and shoulders, place the points upside down.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 7 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a triangle pattern](triangle_pattern.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
