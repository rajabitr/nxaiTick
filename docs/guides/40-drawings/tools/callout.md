# Add a callout

A box of text with a pointer to a place on the chart. The first point is what is pointed at; the second is where the box is (its top left corner).

## Example

<!-- example: examples/guides/drawing-callout.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('callout', [{ time: at(360), price: 96 }, { time: at(340), price: 104 }], { text: 'Support held' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A dark box that reads `Support held`, with a blue-edged pointer that ends at bar 360 and a price of 96.

## Options

**Tool:** `'callout'`, number 55. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: the point, then the box.

**How the user draws it.** After `chart.drawings.setTool('callout')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('callout', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the pin, the pole or the pointer. |
| `textColor` | color | `#d1d4dcff` | Color of the text. |
| `fontSize` | number | `14` | Size of the text in CSS pixels, 4 to 96. |
| `text` | string | `'Callout'` | The text. A line feed starts a new line. |
| `textAlign` | choice | `'left'` | `'left'`, `'center'` or `'right'`: how the lines sit in the box. |
| `backgroundColor` | color | `#1e222df2` | Fill of the box around the text. An alpha of 0 is none. |
| `borderColor` | color | `#2962ffff` | Border of the box. An alpha of 0 is none. |

## Events

`drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
