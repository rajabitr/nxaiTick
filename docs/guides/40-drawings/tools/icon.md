# Add an icon

A small picture from the built-in set, centered on the anchor. `icon` picks the picture by number; a number of 8 or more is read as the number modulo 8. `fontSize` is its size in CSS pixels.

## Example

<!-- example: examples/guides/drawing-icon.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('icon', [{ time: at(350), price: 96 }], { icon: 2, fillColor: '#22c55e', fontSize: 28 });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A green icon (number 2) 28 pixels across at bar 350.

## Options

**Tool:** `'icon'`, number 65. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **1**.

**How the user draws it.** After `chart.drawings.setTool('icon')`: One click places it. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('icon', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `fillColor` | color | `#ff9800ff` | Color of the picture. |
| `fontSize` | number | `24` | Size of the picture in CSS pixels, 4 to 96. |
| `icon` | whole number | `0` | The number of the picture, 0 to 255. There are 8 pictures; a larger number picks number mod 8. |

## Events

`drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **An icon number above 7.** It is accepted, up to 255, and shows icon number mod 8.
- **A wrong number of anchors.** Any number but 1 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
