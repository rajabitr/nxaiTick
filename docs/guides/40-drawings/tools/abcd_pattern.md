# Draw an ABCD pattern

The four points of the ABCD harmonic pattern, joined by a zigzag, with the ratios of its legs written on it.

## Example

<!-- example: examples/guides/drawing-abcd-pattern.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('abcd_pattern', [
    { time: at(320), price: 100 }, { time: at(335), price: 90 }, { time: at(348), price: 96 },
    { time: at(366), price: 87 },
  ], { lineColor: '#6366f1', textColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A zigzag from A to B to C to D, two dashed lines (A to C, and B to D), the letters at the points and two ratios: `0.60` on A to C and `1.50` on B to D.

## Options

**Tool:** `'abcd_pattern'`, number 91. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **4**.

Order: A, B, C, D.

**How the user draws it.** After `chart.drawings.setTool('abcd_pattern')`: Place the 4 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('abcd_pattern', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the zigzag and of the dashed cross lines. |
| `lineWidth` | number | `2` | Width of the zigzag in CSS pixels, above 0 and at most 16. The cross lines are 1 pixel. |
| `lineDash` | choice | `'solid'` | Dash of the zigzag. |
| `textColor` | color | `#2962ffff` | Color of the letters and the ratios. |
| `fontSize` | number | `12` | Size of the letters and the ratios in CSS pixels, 4 to 96. |
| `showLabels` | true or false | `true` | Write the letters at the points and the ratios on the cross lines. |

**What it draws, and what it does not.** The tool joins the four points you give and writes their ratios. It does not check that they make a valid ABCD, and it does not find the points: you place them, or you take them from an indicator or from [pattern detection](../../50-signals/detect.md).

**The ratios.** `BC / AB` is written on the dashed line from A to C: the price distance from B to C over the price distance from A to B. `CD / BC` is written on the dashed line from B to D. They are plain ratios of absolute price differences, with two decimals. A classic ABCD has `CD / AB` near 1, and BC between 0.382 and 0.886 of AB.

Letters sit above a point that is higher than its neighbours and below one that is lower.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 4 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw an XABCD pattern](xabcd_pattern.md)
- [Draw a Fibonacci retracement](fib_retracement.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
