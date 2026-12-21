# Draw a trend-based Fibonacci extension

Levels that project a move forward from a third point. The first two anchors give the size of the move, the third says where the levels start. Level 1 is a move of the same size from that point.

## Example

<!-- example: examples/guides/drawing-fib-trend-ext.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('fib_trend_ext', [{ time: at(320), price: 87 }, { time: at(340), price: 99 }, { time: at(352), price: 93 }], { lineColor: '#94a3b8' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A dashed gray line from the start of the move to its end and then to the third point, and from the third point a set of horizontal levels, each in its own color and labelled with its ratio and its price. The levels span as many bars as the first move did. The first seven are shown; 1 is as far above the third point as the move was tall.

## Options

**Tool:** `'fib_trend_ext'`, number 71. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **3**.

Order: start and end of the move, then the point the levels are measured from.

**How the user draws it.** After `chart.drawings.setTool('fib_trend_ext')`: Place the 3 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('fib_trend_ext', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the dashed guide line through the anchors. Each level has its own color. |
| `lineWidth` | number | `1` | Width of the level lines in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the level lines. |
| `fillColor` | color | `#00000014` | Only its alpha is used: each band between two levels takes the color of its level. An alpha of 0 is no fill. |
| `extendLeft` | true or false | `false` | Run the levels to the left edge of the plot and write the labels there. |
| `extendRight` | true or false | `false` | Run the levels to the right edge of the plot. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's own label) at each level. |
| `levels` | list | 11 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. Replaced as a whole. See below. |
| `showPrice` | true or false | `true` | Write the price of each level in brackets after its label. |

**Where the levels are.** With the anchors `A`, `B` and `C`, the level of ratio `r` is at the price `C.price + (B.price − A.price) × r`. Ratio 0 is at the third point, ratio 1 is one whole move away from it, in the direction the first move went. A negative move (B below A) puts the levels below the third point. Without `extendLeft` and `extendRight` the lines run from the time of `C` for as many bars as lie between `A` and `B`.

Only the prices of the first two anchors and the price and time of the third matter for the levels. The time of the second anchor sets how long the lines are.

**The default levels.** A new drawing starts with these. A `levels` list replaces the whole list: to change one level, send all of them. The format of a level and the rules for the list are in [Draw a Fibonacci retracement](fib_retracement.md) and [Change color, width, fill, text and levels](../style.md).

| Ratio | Color | Shown |
|---:|---|---|
| 0 | `#787b86` | yes |
| 0.236 | `#f23645` | yes |
| 0.382 | `#ff9800` | yes |
| 0.5 | `#4caf50` | yes |
| 0.618 | `#089881` | yes |
| 0.786 | `#00bcd4` | yes |
| 1 | `#787b86` | yes |
| 1.618 | `#2962ff` | no |
| 2.618 | `#f23645` | no |
| 3.618 | `#9c27b0` | no |
| 4.236 | `#e91e63` | no |

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Reading the third anchor as the end.** The levels start at the third anchor, not at the second. Ratio 0 is at the third anchor's price; the end of the first move is only used for its size.
- **A wrong number of anchors.** Any number but 3 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a Fibonacci retracement](fib_retracement.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
