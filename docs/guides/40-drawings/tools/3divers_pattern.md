# Draw a three drives pattern

Three equal pushes with two corrections between them, as a zigzag of seven points with the drives numbered.

## Example

<!-- example: examples/guides/drawing-3divers-pattern.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('3divers_pattern', [
    { time: at(320), price: 88 }, { time: at(330), price: 96 }, { time: at(336), price: 92 },
    { time: at(346), price: 101 }, { time: at(352), price: 96.5 }, { time: at(362), price: 106 },
    { time: at(370), price: 100 },
  ], { lineColor: '#6366f1', textColor: '#6366f1' });
</script>
```

The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars. How to add a drawing by code is in [Create a drawing with one call](../draw-by-code.md).

## Result

A zigzag through the seven points, a dashed line through the three drives, and the labels `1`, `A`, `2`, `B` and `3` at points 1 to 5. The start and the end have no label.

## Options

**Tool:** `'3divers_pattern'`, number 94. The anchors are placed on time and price, so the drawing keeps its place on the bars when the chart scrolls or zooms.

The anchors are `{ time, price }`, a time in milliseconds and a price: **7**.

Order: start, drive 1, A, drive 2, B, drive 3, end.

**How the user draws it.** After `chart.drawings.setTool('3divers_pattern')`: Place the 7 points in the order of the anchor table, one click each. The first two can also be pressed and dragged. With a finger, tap each point. Escape cancels a drawing that is under way. When it is done the drawing is selected and the tool goes back to the cursor, unless you passed `{ stay: true }`. See [Let the user pick a tool and draw](../draw-by-pointer.md).

**Style.** These are the keys of this tool, with the values a new drawing starts with. Leave a key out and it keeps its default; `chart.drawings.setDefaults('3divers_pattern', { … })` changes the default for the next drawings. More on the keys in [Change color, width, fill, text and levels](../style.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lineColor` | color | `#2962ffff` | Color of the zigzag and of the dashed cross lines. |
| `lineWidth` | number | `2` | Width of the zigzag in CSS pixels, above 0 and at most 16. The cross lines are 1 pixel. |
| `lineDash` | choice | `'solid'` | Dash of the zigzag. |
| `textColor` | color | `#2962ffff` | Color of the letters and the ratios. |
| `fontSize` | number | `12` | Size of the letters and the ratios in CSS pixels, 4 to 96. |
| `showLabels` | true or false | `true` | Write the letters at the points and the ratios on the cross lines. |

**What it draws.** The tool joins the points and numbers them: the three peaks (or troughs) are the drives and the two points between them are the corrections A and B. A dashed line joins the three drives. It writes no ratios and checks nothing: the usual rule that the corrections are 0.618 or 0.786 of the drive and the drives 1.272 or 1.618 of the correction you check yourself.

## Events

The drawing fires `drawing:created` when it is made, `drawing:changed` when its anchors or style change, `drawing:removed` when it goes, and `drawing:rejected` when the core refuses a call. The `style` in the events holds exactly the keys of the table above. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **The file name has a digit.** The tool is `'3divers_pattern'`, as the core spells it, even though the pattern is called three drives.
- **A wrong number of anchors.** Any number but 7 is refused by the core with code 2 (`anchor-count`). Nothing is thrown: listen to `drawing:rejected`.
- **A key the tool does not have.** `fillColor` on a line, `text` on a flag, and so on: the core refuses the call with code 3 (`bad-property`). The keys of this tool are the table above.

## Related

- [Draw an ABCD pattern](abcd_pattern.md)
- [Create a drawing with one call](../draw-by-code.md)
- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [Change color, width, fill, text and levels](../style.md)
- [How drawings work: anchors, handles, style](../overview.md)
