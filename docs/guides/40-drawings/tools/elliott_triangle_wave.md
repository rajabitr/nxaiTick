# Draw an Elliott triangle

A triangle correction, as a zigzag through six points labelled 0, A, B, C, D and E.

## Example

<!-- example: examples/guides/drawing-elliott-triangle-wave.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('elliott_triangle_wave', [
    { time: at(320), price: 88 }, { time: at(332), price: 100 }, { time: at(342), price: 92 },
    { time: at(352), price: 98 }, { time: at(360), price: 94 }, { time: at(368), price: 96.5 },
  ], { lineColor: '#f59e0b', textColor: '#f59e0b' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

An orange zigzag through the six points that narrows to the right, with the labels `0`, `A`, `B`, `C`, `D` and `E`.

## Options

**Tool:** `'elliott_triangle_wave'`, number 98. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **6**.

Order: 0, A, B, C, D, E.

**How the user draws it.** After `chart.drawings.setTool('elliott_triangle_wave')`: Place the 6 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('elliott_triangle_wave', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#ff9800ff` | Color of the zigzag. |
| `lineWidth` | number | `2` | Width of the zigzag in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the zigzag. |
| `textColor` | color | `#ff9800ff` | Color of the labels. |
| `fontSize` | number | `12` | Size of the labels in CSS pixels, 4 to 96. |
| `showLabels` | true or false | `true` | Write the wave labels at the points. |

The five Elliott tools are listed in [Draw an Elliott impulse wave](elliott_impulse_wave.md). This one draws no trend lines for the triangle: add two [trend lines](trend_line.md) through A, C, E and B, D if you want them.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Expecting a check of the Elliott rules.** The tool draws the zigzag you place and labels it. It does not test that wave 3 is not the shortest or that wave 4 stays out of wave 1.
- **A wrong number of anchors.** Any number but 6 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw an Elliott impulse wave](elliott_impulse_wave.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
