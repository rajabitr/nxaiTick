# Copy bars to another place

Takes the bars between two points and paints a copy of them starting at the second point, as a ghost you can compare with what comes after.

## Example

<!-- example: examples/guides/drawing-bars-pattern.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('bars_pattern', [{ time: at(320), price: 90 }, { time: at(345), price: 98 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A dashed line from A to B and, starting at B, a copy of the candles that lie between A and B: same shapes, same spacing, in two colors, moved in price so the first copied candle opens at the price of B.

## Options

**Tool:** `'bars_pattern'`, number 118. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: A and B; the bars between are copied to start at B.

**How the user draws it.** After `chart.drawings.setTool('bars_pattern')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('bars_pattern', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the dashed line from A to B and of the wicks and the borders of the copied candles. |
| `targetColor` | color | `#089881b3` | Fill of a copied candle that closed up (close at or above its open). |
| `stopColor` | color | `#f23645b3` | Fill of a copied candle that closed down. |

**What is copied.** The bars of the displayed series from the time of A to the time of B, at most 500. They are drawn from the time of B on, as far to the right as the range was wide, and shifted by one price: the amount that puts the first copied bar's open on the price of B. The price of A is not used. The copy follows its source: it is read from the bars when the drawing is painted, so a new bar or another interval changes it. Dragging the body of the drawing moves both anchors.

To compare a past move with the present, put A at the start of the old move, B at its end and drag B to where you want the copy to begin.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Expecting a snapshot.** The copy is not stored: it is painted from the bars every time. Another interval gives another copy.
- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw a ghost feed](ghost_feed.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
