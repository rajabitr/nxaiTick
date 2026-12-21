# Snap to open, high, low and close

With the magnet on, the points the user places and drags land exactly on a bar's open, high, low or close, so a trend line starts on a real wick.

## Example

<!-- example: examples/guides/drawing-magnet.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.setMagnet('weak');      // snap to a bar's open, high, low or close within a few pixels
  chart.drawings.setTool('trend_line');
  const bar = data[350];
  // By code, anchors are exactly where you put them: this one is on the high of bar 350.
  chart.drawings.add('arrow_down', [{ time: bar.time, price: bar.high }], { text: 'High' });
</script>
```

The page switches the weak magnet on, arms the trend line, and adds an arrow whose tip is exactly on the high of bar 350. The arrow is placed by code, to show what a snapped point looks like; the magnet itself acts on the pointer.

## Result

A red arrow that points down at the high of one bar, with `High` over it. When the user draws a trend line with the pointer, each end that is within a few pixels of a bar's open, high, low or close jumps to it.

## Options

`chart.drawings.setMagnet(mode)`

| Mode | Meaning |
|---|---|
| `'off'` | Default. The point goes where the pointer is. |
| `'weak'` | The point snaps to the nearest of the open, high, low and close of the bar under the pointer, when it is within 8 CSS pixels of it vertically. Further away, it stays where the pointer is. |
| `'strong'` | The point always snaps to the nearest of the four. |

Any other value is reported through `on('error')` and the mode does not change.

**What it acts on.**

- A point the user places while a tool is armed.
- A handle the user drags.
- A drag of a handle, and the points of a stroke: in a freehand stroke (`brush`, `highlighter`) only the first point snaps.

**What it does not act on.**

- Anchors that you give by code. `add` and `update` put the anchors exactly where you say.
- Dragging the body of a drawing: it moves by the distance of the pointer and nothing snaps.
- `anchored_text` and `anchored_note`, whose anchors are places on the plot, not on bars.
- A two-anchor tool while Shift is held: the 45-degree rule wins and nothing snaps.

**How the bar is chosen.** The bar is the one the core finds near the pointer's x in the pane. The time of the anchor becomes that bar's time, and the price one of its four prices.

**The mode lasts** for the chart's life, or until you set another. It is not saved with the drawings.

## Events

None. The anchors of the drawing that results are in `drawing:created` and `drawing:changed`.

## Pitfalls

- **Expecting a magnet for anchors you set by code.** To place one on a bar's price, read the bar and use its `high`, as the example does.
- **Leaving the strong magnet on and wondering why a line will not start between two prices.** Every point snaps to one of the four prices of the bar. Use `'weak'`, or `'off'` for free placement.
- **Reading the mode back.** There is no getter. Keep the mode in your own state.

## Related

- [Let the user pick a tool and draw](draw-by-pointer.md)
- [How drawings work: anchors, handles, style](overview.md)
- [Edit, move, clone, lock, hide and delete](edit-move-delete.md)
- [Read values under the crosshair](../20-chart/crosshair.md)
