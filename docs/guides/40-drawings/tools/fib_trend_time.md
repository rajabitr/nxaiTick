# Draw a trend-based Fibonacci time projection

Vertical lines at Fibonacci ratios of the time a move took, counted from a third point. It answers "when might the next leg end?".

## Example

<!-- example: examples/guides/drawing-fib-trend-time.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('fib_trend_time', [{ time: at(320), price: 88 }, { time: at(340), price: 99 }, { time: at(352), price: 93 }], { lineWidth: 2 });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A dashed gray line through the three anchors and vertical lines across the plot, the first at the third anchor and the others at 0.382, 0.5, 0.618, 1, 1.382, 1.618 and 2 times the time between the first two anchors after it, each labelled at the bottom.

## Options

**Tool:** `'fib_trend_time'`, number 74. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **3**.

Order: start and end of the move, then the point the zones start from.

**How the user draws it.** After `chart.drawings.setTool('fib_trend_time')`: Place the 3 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('fib_trend_time', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the dashed guide line through the anchors. Each level has its own color. |
| `lineWidth` | number | `1` | Width of the vertical lines in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the vertical lines. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's own label) at the bottom of each line. |
| `levels` | list | 12 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |

**Where the lines are.** A level of ratio `r` is a vertical line at the time of the third anchor plus `r` times the time from the first to the second anchor. Ratio 0 is the third anchor itself and ratio 1 is one whole move later. Only the times of the three anchors matter for the lines; the prices are where the handles sit.

Eight levels are shown at first (up to 2); 2.382, 2.618, 3 and 4.236 are in the table, switched off.

**The default levels.** A new drawing starts with these. A `levels` list replaces the whole list: to change one level, send all of them. The format of a level and the rules for the list are in [Draw a Fibonacci retracement](fib_retracement.md) and [Change color, width, fill, text and levels](../style.md).

| Ratio | Color | Shown |
|---:|---|---|
| 0 | `#787b86` | yes |
| 0.382 | `#f23645` | yes |
| 0.5 | `#ff9800` | yes |
| 0.618 | `#4caf50` | yes |
| 1 | `#089881` | yes |
| 1.382 | `#00bcd4` | yes |
| 1.618 | `#787b86` | yes |
| 2 | `#2962ff` | yes |
| 2.382 | `#f23645` | no |
| 2.618 | `#9c27b0` | no |
| 3 | `#e91e63` | no |
| 4.236 | `#ff9800` | no |

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A wrong number of anchors.** Any number but 3 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Fibonacci retracement](fib_retracement.md)
- [Draw Fibonacci time zones](fib_timezone.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
