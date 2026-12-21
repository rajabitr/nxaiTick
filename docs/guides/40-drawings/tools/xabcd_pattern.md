# Draw an XABCD pattern

The five points of the XABCD harmonic patterns (Gartley, Bat, Butterfly, Crab), shaded as two triangles, with the four ratios that define them.

## Example

<!-- example: examples/guides/drawing-xabcd-pattern.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('xabcd_pattern', [
    { time: at(320), price: 88 }, { time: at(330), price: 102 }, { time: at(340), price: 93.4 },
    { time: at(350), price: 98.5 }, { time: at(362), price: 91 },
  ], { lineColor: '#6366f1', textColor: '#6366f1', fillColor: '#6366f126' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A zigzag X, A, B, C, D, with the triangle X-A-B and the triangle B-C-D filled, four dashed cross lines (X to B, A to C, B to D, X to D), the letters, and four ratios written on the cross lines: `0.61`, `0.59`, `1.47` and `0.79` for these points.

## Options

**Tool:** `'xabcd_pattern'`, number 92. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **5**.

Order: X, A, B, C, D.

**How the user draws it.** After `chart.drawings.setTool('xabcd_pattern')`: Place the 5 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('xabcd_pattern', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the zigzag and of the dashed cross lines. |
| `lineWidth` | number | `2` | Width of the zigzag in CSS pixels, above 0 and at most 16. The cross lines are 1 pixel. |
| `lineDash` | choice | `'solid'` | Dash of the zigzag. |
| `fillColor` | color | `#2962ff1a` | Fill of the two triangles. An alpha of 0 is no fill. |
| `textColor` | color | `#2962ffff` | Color of the letters and the ratios. |
| `fontSize` | number | `12` | Size of the letters and the ratios in CSS pixels, 4 to 96. |
| `showLabels` | true or false | `true` | Write the letters at the points and the ratios on the cross lines. |

**What it draws, and what it does not.** The tool does not check that the points make a Gartley or any other pattern: it draws what you give it and writes the ratios, and you compare them with the pattern you look for.

**The four ratios.** All are ratios of absolute price differences, with two decimals. On the line X to B: `AB / XA`. On A to C: `BC / AB`. On B to D: `CD / BC`. On A to D: `AD / XA`, the one that tells the patterns apart: a Gartley has about 0.786, a Bat 0.886, a Butterfly 1.27, a Crab 1.618.

The pattern has a bullish and a bearish form: place X low and A high for a bullish one, and the other way round for a bearish one.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 5 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a cypher pattern](cypher_pattern.md)
- [Draw an ABCD pattern](abcd_pattern.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
