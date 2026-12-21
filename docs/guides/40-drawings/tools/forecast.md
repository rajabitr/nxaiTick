# Draw a forecast

An arrow from where you are to where you expect price to be, with a label that tells whether the bars have got there: Hit, Missed or Pending.

## Example

<!-- example: examples/guides/drawing-forecast.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('forecast', [{ time: at(350), price: 92 }, { time: at(385), price: 105 }], { lineColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A line with an arrow head from the source to the target and, at the target, a label with the change such as `+13.00 (+14.13%)`, the span such as `1d 11h` and one of the words `Hit`, `Missed` or `Pending`. The label is green for a hit, red for a miss and in the line color while pending. With the made-up bars of this page no bar reaches 105 before the target time, so it reads `Missed`.

## Options

**Tool:** `'forecast'`, number 116. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: the source, then the target; reads the bars to show Hit, Missed or Pending.

**How the user draws it.** After `chart.drawings.setTool('forecast')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('forecast', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the arrow, and of the label while the forecast is pending. |
| `textColor` | color | `#ffffffff` | Color of the label text. |
| `fontSize` | number | `12` | Size of the label in CSS pixels, 4 to 96. |
| `targetColor` | color | `#089881ff` | Color of the label when the target was hit. |
| `stopColor` | color | `#f23645ff` | Color of the label when the target was missed. |

**How the outcome is read.** The tool looks at the bars after the source's time, up to the target's time. If the target is above the source, it is a hit when a bar's high reached the target price; if the target is below, when a bar's low reached it. It is a miss when none did and the newest bar is already past the target's time. Otherwise it is pending. The bars are those of the displayed series, so the label follows the interval, new bars from a feed and a replay.

A forecast is a drawing: it is not an order and not a signal. To count outcomes in your own code, read the same bars.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **A target time in the past with no bars after it.** When the bars end before the target time, the forecast stays `Pending`.
- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Measure a move](measure.md)
- [Draw a long position](long_position.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
