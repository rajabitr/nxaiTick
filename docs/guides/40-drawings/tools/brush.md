# Draw with the brush

A freehand stroke. The user presses, drags and lets go, and every move of at least 2 pixels adds a point. By code you give the points yourself: two or more, up to 4096. The fill is off by default.

## Example

<!-- example: examples/guides/drawing-brush.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('brush', [{ time: at(320), price: 90 }, { time: at(330), price: 94 }, { time: at(340), price: 92 }, { time: at(350), price: 98 }, { time: at(360), price: 95 }, { time: at(370), price: 101 }], { lineColor: '#ec4899', lineWidth: 3 });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A pink hand-drawn-looking line through six points.

## Options

**Tool:** `'brush'`, number 40. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2 or more**, up to 4096, in the order they are drawn.

**How the user draws it.** After `chart.drawings.setTool('brush')`: Click each point in turn. A double click, or the Enter key, finishes the drawing; it takes two points at least. With a finger, tap each point and press Enter on a keyboard, or double-tap. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('brush', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the line. |
| `lineWidth` | number | `2` | Width in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | `'solid'`, `'dashed'` or `'dotted'`. |
| `fillColor` | color | `#00000000` | Color of the fill. An alpha of 0 is no fill. |

**Points.** A stroke made with the pointer holds one anchor for every 2 pixels or more the pointer moved, up to 4096. A stroke you give by code may have any number of points from 2 to 4096. The user can drag the whole stroke but it has no handles of its own to reshape.

## Events

`drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Giving one point.** A stroke takes two or more. One is refused with code 2 (`anchor-count`).
- **A wrong number of anchors.** Fewer than two is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
