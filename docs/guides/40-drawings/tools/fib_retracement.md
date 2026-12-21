# Draw a Fibonacci retracement

Horizontal levels between the start and the end of a move, at fixed fractions of its height, with a fill between neighbouring levels. The default ratios are the usual Fibonacci ones: 0, 0.236, 0.382, 0.5, 0.618, 0.786 and 1.

## Example

<!-- example: examples/guides/drawing-fib-retracement.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('fib_retracement', [{ time: at(330), price: 90 }, { time: at(390), price: 103 }], { lineColor: '#94a3b8' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

Seven horizontal levels between the two prices, each in its own color and labelled with its ratio and its price, a dashed line between the two anchors and a pale fill between the levels.

## Options

**Tool:** `'fib_retracement'`, number 70. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: start and end of the move.

**How the user draws it.** After `chart.drawings.setTool('fib_retracement')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('fib_retracement', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the dashed line between the two anchors. |
| `lineWidth` | number | `1` | Width of the level lines in CSS pixels, above 0 and at most 16. |
| `lineDash` | choice | `'solid'` | Dash of the level lines. |
| `fillColor` | color | `#00000014` | Color of the fill between levels. Only its alpha is used: each band takes the color of its level. An alpha of 0 is no fill. |
| `extendLeft` | true or false | `false` | Run the levels to the left edge of the plot and write the labels there. |
| `extendRight` | true or false | `false` | Run the levels to the right edge of the plot. |
| `showLabels` | true or false | `true` | Write the ratio (or the level's label) at each level. |
| `levels` | list | 9 levels, see below | The levels: a list of `{ ratio, color, visible?, label? }`, at most 32. See below. |
| `reverse` | true or false | `false` | Count the ratios from the start instead of from the end. |
| `showPrice` | true or false | `true` | Write the price of each level in brackets after its label. |

**Where the levels are.** With the two anchors `start` and `end`, the level of ratio `r` is at the price `end + (start − end) × r`: 0 is at the end of the move, 1 at its start. With `reverse: true` the price is `start + (end − start) × r`, so 0 is at the start. Drag the end handle and every level moves with it.

**The levels.** `levels` is a list of at most 32 of `{ ratio, color, visible?, label? }`. `visible` is true when left out. `label` is the text written at the level; left out, the ratio is written. A ratio may be any finite number: 1.618 is an extension, -0.5 is a level beyond the end. The list is replaced as a whole when you give `levels`, not merged. A new retracement starts with these:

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

To use your own levels for every retracement, set them once with `chart.drawings.setDefaults('fib_retracement', { levels: [...] })`.

```js
chart.drawings.add('fib_retracement', anchors, {
  levels: [
    { ratio: 0, color: '#94a3b8' },
    { ratio: 0.5, color: '#22c55e', label: 'Half' },
    { ratio: 0.618, color: '#f59e0b' },
    { ratio: 1, color: '#94a3b8' },
    { ratio: 1.618, color: '#ef4444', visible: false },
  ],
});
```

## Events

`drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Passing partial levels and expecting a merge.** A `levels` list replaces the whole list.
- **More than 32 levels.** The call is reported through `on('error')` and nothing is added.
- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
