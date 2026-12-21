# Draw a ghost feed

Candles that follow a path you draw: a way to sketch a scenario for the next bars.

## Example

<!-- example: examples/guides/drawing-ghost-feed.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('ghost_feed', [
    { time: at(399) + 4 * 3_600_000, price: 100 }, { time: at(399) + 14 * 3_600_000, price: 106 }, { time: at(399) + 24 * 3_600_000, price: 101 },
  ], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A dotted line through the points and, along it, one made-up candle for every bar from the first point to the last: each opens at the close of the one before and closes on the path. The candles are green when the path rises and red when it falls.

## Options

**Tool:** `'ghost_feed'`, number 119. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2 or more**.

Order: the points of the path, in time order.

**How the user draws it.** After `chart.drawings.setTool('ghost_feed')`: Click each point in turn. A double click, or the Enter key, finishes the drawing; it takes two points at least. With a finger, tap each point and press Enter on a keyboard, or double-tap. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('ghost_feed', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#787b86ff` | Color of the dotted path and of the wicks and borders of the candles. |
| `targetColor` | color | `#089881b3` | Fill of a candle that closed up. |
| `stopColor` | color | `#f23645b3` | Fill of a candle that closed down. |

**How the candles are made.** There is one candle per bar position from the first point to the last, at most 1000. Each candle opens at the previous candle's close (the first at the first point's price), and closes where the path is at its bar. Each wick reaches beyond the open and the close by a quarter of the mean high-to-low range of the 50 bars before the first point (when there are none, by a quarter of a fifth of the path's price span). There is no randomness: the same path gives the same candles.

The anchors may lie after the last bar: the candles are painted in the empty space on the right, on the time scale of the displayed interval. The path is a polyline: drag a point to change the scenario.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Expecting the candles to be data.** They are a picture. They are not in the series, no indicator reads them and they are not exported.
- **A wrong number of anchors.** Fewer than 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Copy bars to another place](bars_pattern.md)
- [Draw a polyline](polyline.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
