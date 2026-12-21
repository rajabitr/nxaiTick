# Draw a sine line

A sine wave across the plot, fitted by two neighbouring extremes: a crest and the next trough, or a trough and the next crest.

## Example

<!-- example: examples/guides/drawing-sine-line.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('sine_line', [{ time: at(335), price: 102 }, { time: at(350), price: 92 }], { lineWidth: 3 });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

An orange wave that rises and falls across the whole width of the plot, with a crest or a trough at each anchor and the other extreme half a period later.

## Options

**Tool:** `'sine_line'`, number 107. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: a crest or trough, then the next trough or crest.

**How the user draws it.** After `chart.drawings.setTool('sine_line')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('sine_line', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#ff9800ff` | Color of the wave. |
| `lineWidth` | number | `2` | Width of the wave in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the wave. |

**Period and height.** The distance in time between the two anchors is half a period, and the distance in price is the full height of the wave (crest to trough). The wave goes on to both edges of the plot. Put the first anchor on a crest and the second on the trough that follows, or the other way round.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw cyclic lines](cyclic_lines.md)
- [Draw time cycles](time_cycles.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
