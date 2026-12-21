# Draw with the highlighter

A freehand stroke like the brush, but wide and see-through by default, like a marker pen. It takes only a color and a width.

## Example

<!-- example: examples/guides/drawing-highlighter.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('highlighter', [{ time: at(320), price: 90 }, { time: at(340), price: 94 }, { time: at(360), price: 92 }, { time: at(380), price: 98 }]);
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A wide, pale yellow stroke through four points.

## Options

**Tool:** `'highlighter'`, number 41. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2 or more**, up to 4096, in the order they are drawn.

**How the user draws it.** After `chart.drawings.setTool('highlighter')`: Click each point in turn. A double click, or the Enter key, finishes the drawing; it takes two points at least. With a finger, tap each point and press Enter on a keyboard, or double-tap. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('highlighter', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#ffeb3b59` | Color of the line. |
| `lineWidth` | number | `12` | Width in CSS pixels, above 0 and at most 16. |

**Points.** Same as the brush: one anchor for every 2 pixels or more of the stroke, 2 to 4096 by code.

## Events

`drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Asking for `fillColor`.** The highlighter has no fill; the key is refused with code 3 (`bad-property`).
- **A wrong number of anchors.** Fewer than two is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
