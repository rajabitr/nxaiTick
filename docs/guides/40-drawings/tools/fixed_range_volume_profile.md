# Draw a fixed range volume profile

How much volume traded at each price over a range of bars, as horizontal bars, with the price where most of it traded and the band that holds 70% of it.

## Example

<!-- example: examples/guides/drawing-fixed-range-volume-profile.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('fixed_range_volume_profile', [{ time: at(340), price: 90 }, { time: at(390), price: 104 }], { lineColor: '#f59e0b' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A box from the first time to the second, over the lowest low and the highest high of the bars in it. Inside, 24 horizontal bars stand on the left edge, the longest 30% of the box's width, in two colors: the band with 70% of the volume is the second one. A line across the box marks the row with the most volume.

## Options

**Tool:** `'fixed_range_volume_profile'`, number 120. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **2**.

Order: start and end time of the range; reads the bars.

**How the user draws it.** After `chart.drawings.setTool('fixed_range_volume_profile')`: Press at the first point, drag to the second and let go; or click the first point and then click the second. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('fixed_range_volume_profile', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#ff9800ff` | Color of the line across the box at the price with the most volume (the point of control). |
| `fillColor` | color | `#787b8680` | Fill of the bars outside the value area. |
| `backgroundColor` | color | `#2962ffb3` | Fill of the bars inside the value area, the rows around the point of control that hold 70% of the volume. |
| `borderColor` | color | `#787b86ff` | Color of the box around the range. |

**How it is made.** The price range from the lowest low to the highest high of the bars in the range is cut into 24 equal rows. The volume of each bar is spread over the rows between its low and its high in proportion to the overlap. The row with the most volume is the point of control; the value area grows from it, taking the larger neighbour each time, until it holds 70% of the volume. A range with no bars, or in which every bar has the same high and low, shows only the empty box.

**The prices of the anchors** only set the heights of the handles. The profile covers the bars. It reads the bars of the displayed series, so it follows the interval and a replay, and a new bar inside the range changes it.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Volume of 0.** Bars without a volume add nothing. A symbol without volume gives an empty box.
- **A wrong number of anchors.** Any number but 2 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Measure a move](measure.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
