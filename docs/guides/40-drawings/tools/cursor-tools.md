# The cursor tools: cursor, dot, arrow cursor, eraser and zoom

Five tools that make no drawing. They change what the pointer does on the chart.

## Example

<!-- example: examples/guides/drawing-cursor-tools.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('trend_line', [{ time: at(330), price: 90 }, { time: at(390), price: 103 }]);
  chart.drawings.setTool('dot');           // the crosshair is a dot
  chart.drawings.setTool('arrow_cursor');  // no crosshair
  chart.drawings.setTool('zoom');          // drag over the bars to show; goes back to cursor after one zoom
  chart.drawings.setTool('cursor');        // the default: select, move and edit
</script>
```

The page adds a trend line and then arms each cursor tool in turn. In a real page you arm one from a button, and the last call wins; here the page ends with the default `cursor`.

## Result

The chart with a trend line, in the state the default cursor gives: the pointer selects, moves and edits drawings, and the crosshair is a pair of lines.

## Options

`chart.drawings.setTool(tool, { stay? })`, with one of these names. The default tool is `'cursor'`.

| Tool | Number | What the pointer does | Crosshair |
|---|---:|---|---|
| `cursor` | 0 | Selects a drawing on a click, moves it by its body, reshapes it by its handles. A press on empty space clears the selection. | Lines through the pointer. |
| `dot` | 1 | The same as `cursor`. | A dot at the pointer, no lines. |
| `arrow_cursor` | 2 | The same as `cursor`. | None. |
| `eraser` | 3 | A press on a drawing removes it, unless it is locked. A press on empty space does nothing. | The pointer's cursor changes over a drawing. |
| `zoom` | 4 | Press, drag and let go: the chart shows the bars between the two ends of the drag, as wide as the drag was. A drag shorter than 4 pixels does nothing. | A zoom cursor. |

None of the five has anchors or style keys. `add` does not take them: a cursor tool name given to `add` is refused with code 1 (`unknown-tool`).

**Going back.** `zoom` returns to `cursor` after one zoom, unless the tool was armed with `{ stay: true }`. `eraser`, `dot` and `arrow_cursor` stay armed until you change them or the user presses Escape, which disarms the tool. A drawing tool such as `trend_line` returns to `cursor` after one drawing.

**Reading the tool.** The `tool` event reports `{ tool, stay }` whenever it changes.

**The eraser and undo.** An erased drawing is one step of [undo](../undo-redo.md): Ctrl+Z brings it back.

## Events

`tool` when a cursor tool is armed or disarmed. The eraser fires `drawing:removed`; selecting with `cursor` fires `selection`. See [React to create, move, select and delete](../events.md).

## Pitfalls

- **Using `'cursor'` to mean "no tool" in `add`.** It is not a drawing tool.
- **Arming `zoom` and expecting the time scale to stay.** It changes the visible bars. Use `chart.fit()` to go back ([Pan, zoom and fit](../../20-chart/time-navigation.md)).
- **Arming `eraser` for a locked drawing.** It is not erased. Unlock it first.
- **Expecting `dot` or `arrow_cursor` to change selecting.** They change only the crosshair.

## Related

- [Let the user pick a tool and draw](../draw-by-pointer.md)
- [How drawings work: anchors, handles, style](../overview.md)
- [Edit, move, clone, lock, hide and delete](../edit-move-delete.md)
- [Read values under the crosshair](../../20-chart/crosshair.md)
