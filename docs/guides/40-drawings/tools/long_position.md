# Draw a long position

An entry, a target and a stop, as two colored zones: the reward between the entry and the target, the risk between the entry and the stop. Labels give the prices, the change and the reward-to-risk ratio.

## Example

<!-- example: examples/guides/drawing-long-position.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('long_position', [{ time: at(350), price: 96 }, { time: at(380), price: 104 }], { stopRatio: 0.5 });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A green zone from a price of 96 up to 104, a red zone from 96 down to 92, a line at the entry, the labels `Target 104.00 …` and `Stop 92.00 …` and `R/R 2.00` at the right of the entry.

## Options

**Tool:** `'long_position'`, number 110. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: entry, target; the stop is at `stopRatio` of the target's distance on the other side.

**How the user draws it.** After `chart.drawings.setTool('long_position')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('long_position', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the entry line and of the `R/R` box. |
| `textColor` | color | `#ffffffff` | Color of the labels. |
| `fontSize` | number | `12` | Size of the labels. |
| `targetColor` | color | `#08988140` | Fill of the zone between entry and target. |
| `stopColor` | color | `#f2364540` | Fill of the zone between entry and stop. |
| `showStats` | true or false | `true` | Write the labels. Off, only the two zones and the entry line are drawn. |
| `stopRatio` | number | `0.5` | The distance from the entry to the stop as a share of the distance from the entry to the target. Above 0, at most 100. 0.5 puts the stop half as far as the target. |

**Entry, target and stop.** The first anchor is the entry: its price is the entry price and its time is the left side of the box. The second anchor is the target: its price is the target price and its time is the right side. The stop is not an anchor. It is at `entry − (target − entry) × stopRatio`, on the other side of the entry from the target: with an entry of 96, a target of 104 and `stopRatio: 0.5`, the stop is at 92. The reward-to-risk ratio written at the entry is `1 / stopRatio`. A third handle at the right edge of the stop zone changes `stopRatio`; it cannot cross the entry.

**Long or short.** The two tools use the same drawing code: what makes one long and the other short is only which side you put the target on, and the name that the drawing is saved under. A `long_position` whose target is under its entry is drawn as a short.

The tool does not trade and does not know the bars: it is a picture of a plan. The prices in the labels use the pane's price format.

## Events

`drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Setting a stop price.** There is no stop anchor; use `stopRatio`.
- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
