# Let the user pick a tool and draw

Arm a tool from a button of your own, and the user draws with the pointer. The chart has no toolbar, so you make the buttons.

## Example

<!-- example: examples/guides/drawing-by-pointer.html -->
```html
<div id="chart" style="height: 400px"></div>
<button id="line">Trend line</button> <button id="fib">Fibonacci (stays armed)</button> <button id="off">Cursor</button>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  const arm = (id, tool, options) => document.getElementById(id).addEventListener('click', () => chart.drawings.setTool(tool, options));
  arm('line', 'trend_line');                       // one trend line, then back to the cursor
  arm('fib', 'fib_retracement', { stay: true });   // stays armed after each drawing
  arm('off', 'cursor');
  chart.on('tool', ({ tool, stay }) => console.log('armed:', tool, stay));
  chart.on('drawing:created', (drawing) => console.log('drawn:', drawing.id, drawing.tool));
</script>
```

The page has three buttons. The first arms the trend line for one drawing, the second arms the Fibonacci retracement so that it stays armed, the third goes back to the cursor. The two events tell the page what happens.

## Result

Click "Trend line" and then press on the chart, drag and let go: a trend line appears and is selected, the `tool` event reports `cursor`, and the next press pans the chart again. Click "Fibonacci (stays armed)": each retracement you draw is followed by another, until you click "Cursor" or press Escape.

## Options

`chart.drawings.setTool(tool, { stay? })`

| Argument | Type | Default | Meaning |
|---|---|---|---|
| `tool` | string, or the tool's number | none | A drawing tool such as `'trend_line'`, or one of the five cursor tools: `'cursor'`, `'dot'`, `'arrow_cursor'`, `'eraser'`, `'zoom'` ([The cursor tools](tools/cursor-tools.md)). |
| `stay` | boolean | `false` | Keep the tool armed after a drawing is finished. Without it, the tool goes back to `'cursor'` after one drawing. |

Arming a tool cancels a drawing that was under way. The `tool` event fires with `{ tool, stay }`.

**How a tool is placed.** The number of anchors decides.

| The tool takes | The user |
|---|---|
| 1 anchor | Clicks once. |
| 2 anchors | Presses at the first point, drags to the second and lets go; or clicks the first point and clicks the second. |
| 3 or 4 anchors | Places the points in the order of the tool's anchor table, one click each; the first two can also be pressed and dragged. |
| 2 or more (`polyline`, `path`) | Clicks each point in turn, and finishes with a double click or the Enter key. |
| A stroke (`brush`, `highlighter`) | Presses, drags along the line and lets go. |

While the user places points, the next anchor follows the pointer, and the drawing is shown as it would be. With a finger, each point is placed where the finger lifts, so the user taps each point.

**Keys while drawing.** Escape cancels the drawing that is under way; pressed again, with nothing under way, it disarms the tool; pressed a third time it clears the selection. Enter finishes a polyline or a path. Holding Shift while placing the second point of a two-anchor tool keeps the line at a multiple of 45 degrees from the first point. The keys work while the chart has the focus: see [Edit, move, clone, lock, hide and delete](edit-move-delete.md).

**While a tool is armed** the pointer draws; it does not pan or zoom the chart, and the crosshair stays. A press outside every pane does nothing. The drawing goes in the pane where the first point was put.

**When it is done.** The new drawing gets an id of 2147483648 or more, the highest `z` so far, and the style the tool starts with (or what you set with `setDefaults`). It is selected. Then `drawing:created` fires, `selection` fires, and, unless `stay` was set, `tool` fires with `cursor`.

**Magnet.** [Snap to open, high, low and close](magnet.md) makes the points land on the bars' open, high, low and close.

## Events

`tool` when a tool is armed or disarmed; `drawing:created` and `selection` when the drawing is done. See [React to create, move, select and delete](events.md).

## Pitfalls

- **Arming a tool by a name you made up.** The name must be one of the 91. Anything else is reported through `on('error')` and the tool does not change.
- **Expecting the chart to pan while a tool is armed.** It does not. Go back to `'cursor'`, or let a tool end after one drawing.
- **Forgetting that `stay` is off by default.** After one drawing the tool is `'cursor'` again. Use `{ stay: true }` for a toolbar where the tool stays selected.
- **Leaving a button looking "on" after the tool ended.** Update your buttons from the `tool` event, not from your own click handler: Escape and the end of a drawing change the tool too.
- **Expecting a double click to finish a tool with a fixed number of anchors.** It finishes only `polyline` and `path`; the others finish by themselves at their last point.

## Related

- [How drawings work: anchors, handles, style](overview.md)
- [Create a drawing with one call](draw-by-code.md)
- [The cursor tools](tools/cursor-tools.md)
- [Snap to open, high, low and close](magnet.md)
- [Edit, move, clone, lock, hide and delete](edit-move-delete.md)
- [Listen to chart events](../20-chart/events.md)
