# Draw an Elliott impulse wave

The five waves of an impulse, as a zigzag through six points labelled 0, 1, 2, 3, 4 and 5.

## Example

<!-- example: examples/guides/drawing-elliott-impulse-wave.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('elliott_impulse_wave', [
    { time: at(320), price: 88 }, { time: at(332), price: 96 }, { time: at(340), price: 91 },
    { time: at(358), price: 106 }, { time: at(368), price: 99 }, { time: at(382), price: 107 },
  ], { lineColor: '#f59e0b', textColor: '#f59e0b' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

An orange zigzag through the six points with the labels `0`, `1`, `2`, `3`, `4` and `5`, each above a high point and below a low one.

## Options

**Tool:** `'elliott_impulse_wave'`, number 96. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **6**.

Order: 0, 1, 2, 3, 4, 5.

**How the user draws it.** After `chart.drawings.setTool('elliott_impulse_wave')`: Place the 6 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('elliott_impulse_wave', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#ff9800ff` | Color of the zigzag. |
| `lineWidth` | number | `2` | Width of the zigzag in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the zigzag. |
| `textColor` | color | `#ff9800ff` | Color of the labels. |
| `fontSize` | number | `12` | Size of the labels in CSS pixels, 4 to 96. |
| `showLabels` | true or false | `true` | Write the wave labels at the points. |

**One wave, five tools.** The Elliott tools differ only in their number of points and their labels: the [impulse](elliott_impulse_wave.md) (6 points, `0` to `5`), the [correction](elliott_correction.md) (4 points, `0`, `A`, `B`, `C`), the [triangle](elliott_triangle_wave.md) (6 points, `0`, `A` to `E`), the [double combination](elliott_double_combo.md) (4 points, `0`, `W`, `X`, `Y`) and the [triple combination](elliott_triple_combo.md) (6 points, `0`, `W`, `X`, `Y`, `X`, `Z`). A label sits above a point that is higher than its neighbours and below one that is lower. For a down-going impulse, place the points downward.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Expecting a check of the Elliott rules.** The tool draws the zigzag you place and labels it. It does not test that wave 3 is not the shortest or that wave 4 stays out of wave 1.
- **A wrong number of anchors.** Any number but 6 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw an Elliott correction](elliott_correction.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
