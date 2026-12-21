# Undo and redo

Take back the last change to the drawings, and do it again. The user can press the keys; your code can call the methods.

## Example

<!-- example: examples/guides/drawing-undo-redo.html -->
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
  chart.drawings.add('horizontal_line', [{ time: at(390), price: 96 }]);
  chart.drawings.undo();   // the horizontal line goes
  chart.drawings.redo();   // and comes back
</script>
```

The page adds two lines, undoes the second and does it again.

## Result

The trend line and the horizontal line are both on the chart. In between, the horizontal line was removed and made again: its `drawing:removed` and `drawing:created` events fire.

## Options

| Call | Key | Meaning |
|---|---|---|
| `chart.drawings.undo()` | Ctrl+Z, Cmd+Z | Takes back the last step. |
| `chart.drawings.redo()` | Ctrl+Shift+Z, Cmd+Shift+Z | Does again the step that undo took back. |

The keys work while the chart has the focus ([Edit, move, clone, lock, hide and delete](edit-move-delete.md)). With nothing to undo or redo, the call does nothing.

**What is a step.**

| Action | Steps |
|---|---|
| A drawing made by the pointer, by `add`, or by a clone | 1 |
| A drag of a drawing or a handle, however long | 1 |
| `update`, `lock`, `hide`, `toFront`, `toBack` | 1 each (`lock`, `hide` and a reorder that change nothing are not steps) |
| A removal by key, the eraser or `remove` | 1 |
| `clear()` | 1, for all the drawings |
| An `import` | 1, for all the drawings it makes; with `replace` it includes the removal of the old ones |

**What is not a step.** Selecting a drawing, arming a tool, `setMagnet`, `setDefaults`, and the style of drawings you have not touched.

**The history.** The core keeps the last 200 steps. The oldest is dropped when a 201st is made. A new step clears everything that could be redone.

**Undo and the pointer.** Undo and redo cancel a drawing that is under way first. The drawing that comes back by undo has the same id and the same anchors and style it had.

## Events

Undo and redo fire the events of what they change: `drawing:created` when a removal is taken back, `drawing:removed` when a creation is, `drawing:changed` for a change. See [React to create, move, select and delete](events.md).

## Pitfalls

- **Expecting a "can undo" flag.** There is none. Keep your own count if a button must be disabled, or let it be pressed and do nothing.
- **Undoing a deleted drawing and holding its old handle.** The id is the same, so a handle you kept works again. A handle made with `get(id)` works whenever the drawing exists.
- **Counting a drag as many steps.** One drag is one step, whatever its length.
- **Undo after `import` with `replace`.** One undo brings back all the drawings the import removed, and removes all it made.
- **Expecting undo to cover the data.** Only drawings are in the history. Not the bars, the indicators or the panes.

## Related

- [How drawings work: anchors, handles, style](overview.md)
- [Edit, move, clone, lock, hide and delete](edit-move-delete.md)
- [Store and restore drawings](save-load.md)
- [React to create, move, select and delete](events.md)
