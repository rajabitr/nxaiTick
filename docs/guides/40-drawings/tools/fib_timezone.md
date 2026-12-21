# Draw Fibonacci time zones

Vertical lines at Fibonacci multiples of a base span of time: 0, 1, 2, 3, 5, 8, 13, 21 and so on times the distance between the two anchors.

## Example

<!-- example: examples/guides/drawing-fib-timezone.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('fib_timezone', [{ time: at(320), price: 95 }, { time: at(324), price: 92 }], { lineColor: '#2962ff' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A blue dashed line between the two anchors and, across the whole height of the plot, vertical lines at 0, 1, 2, 3, 5, 8 and 13 times the base span after the first anchor, and on while the plot lasts, each with its ratio at the bottom. Lines outside the plot are not painted.

## Options

**Tool:** `'fib_timezone'`, number 73. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: start and end of the base span.

**How the user draws it.** After `chart.drawings.setTool('fib_timezone')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('fib_timezone', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the dashed guide line through the anchors. Each level has its own color. |
| `lineWidth` | number | `1` | Width of the vertical lines in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the vertical lines. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's own label) at the bottom of each line. |
| `levels` | list | 11 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |

**Where the lines are.** A level of ratio `r` is a vertical line `r` times the distance from the first to the second anchor after the first anchor, counted in bars of the time scale. With anchors 4 bars apart, ratio 5 is 20 bars after the first anchor. A negative ratio is before it. The prices of the anchors are only where the handles sit.

The default levels are the Fibonacci numbers, all shown. This tool has no fill.

**The default levels.** A new drawing starts with these. A `levels` list replaces the whole list: to change one level, send all of them. The format of a level and the rules for the list are in [Draw a Fibonacci retracement](fib_retracement.md) and [Change color, width, fill, text and levels](../style.md).

| Ratio | Color | Shown |
|---:|---|---|
| 0 | `#787b86` | yes |
| 1 | `#f23645` | yes |
| 2 | `#ff9800` | yes |
| 3 | `#4caf50` | yes |
| 5 | `#089881` | yes |
| 8 | `#00bcd4` | yes |
| 13 | `#787b86` | yes |
| 21 | `#2962ff` | yes |
| 34 | `#f23645` | yes |
| 55 | `#9c27b0` | yes |
| 89 | `#e91e63` | yes |

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Anchors on the same bar.** Two anchors at one time give a span of 0, and every line falls on the first one.
- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Fibonacci retracement](fib_retracement.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
