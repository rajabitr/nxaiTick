# Edit, move, clone, lock, hide and delete

What the user can do to a drawing with the pointer and the keyboard, and the same things by code.

## Example

<!-- example: examples/guides/drawing-edit.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  const a = chart.drawings.add('rectangle', [{ time: at(330), price: 88 }, { time: at(370), price: 98 }], { fillColor: '#0ea5e955' });
  const b = chart.drawings.add('rectangle', [{ time: at(350), price: 90 }, { time: at(390), price: 100 }], { fillColor: '#f59e0b55' });
  a.toFront();            // a is painted over b
  b.lock();               // the user can no longer move, edit or delete b
  a.select();             // a shows its handles
  chart.drawings.remove(b.id);   // code can still remove a locked drawing
</script>
```

The page makes two overlapping rectangles, puts the first in front, locks the second, selects the first and removes the second by id. The bars are made up in the page, so it runs offline.

## Result

One blue rectangle with eight round handles on it, because it is selected. The amber one is gone. Press Delete or Backspace with the chart focused and the blue one goes too.

## Options

**With the pointer** (the cursor tools are armed: `'cursor'`, `'dot'` or `'arrow_cursor'`).

| The user | What happens |
|---|---|
| Clicks a drawing | It is selected and shows its handles. The topmost visible drawing under the pointer wins. A line is hit within 4 CSS pixels, within 10 for a finger. |
| Clicks empty space | The selection is cleared. |
| Drags the body of a drawing | It moves, all its anchors by the same distance on the screen. A press that moves less than 4 pixels is a click. |
| Drags a handle of the selected drawing | The handle's anchor, or what it stands for, moves. A handle is hit within 7 pixels, within 14 for a finger. With Shift held, a two-anchor tool keeps a multiple of 45 degrees. With the magnet on, the anchor snaps to the bars ([Snap to open, high, low and close](magnet.md)). |
| Presses with the `eraser` armed | The drawing under the pointer is removed, unless it is locked. |

One drag is one step of [undo](undo-redo.md), however long it is.

**With the keyboard.** The chart's element takes the keys when it has the focus. It is made focusable for you (`tabindex="0"`), and a click on the chart gives it the focus. Keys typed in a text field of your page do not reach the chart.

| Key | What it does |
|---|---|
| Delete, Backspace | Removes the selected drawing, unless it is locked. |
| Escape | Cancels the drawing that is under way; else disarms the tool; else clears the selection. |
| Enter | Finishes a polyline or a path that is under way. |
| Ctrl+Z, Cmd+Z | Undo. |
| Ctrl+Shift+Z, Cmd+Shift+Z | Redo. |
| Ctrl+D, Cmd+D | Clones the selected drawing. |

These keys call `preventDefault()`, so the page does not also go back, bookmark or undo. Other keys are not touched.

**Clone.** The copy has the same tool, anchors, style, pane and `z` as the original, gets a new id of 2147483648 or more, is **not** locked even if the original was, and becomes the selected drawing. It is a step of undo. Press Ctrl+D (Cmd+D), then drag the copy away.

**By code.** All of these are methods of the handle that `add` or `get` returns.

| Call | Meaning |
|---|---|
| `handle.update(anchors?, style?)` | Change the anchors, the style or both. |
| `handle.remove()` or `chart.drawings.remove(id)` | Remove it. A locked drawing is removed too: lock only stops the user. |
| `chart.drawings.clear()` | Remove every drawing. |
| `handle.lock(locked = true)` | A locked drawing cannot be moved, edited by its handles or deleted by key or by the eraser. The user can still select it. |
| `handle.hide(hidden = true)` | A hidden drawing is not painted and cannot be hit. It is still in `export()` and in undo. |
| `handle.select()` | Make it the selected drawing. |
| `handle.toFront()`, `handle.toBack()` | Move it to the top or the bottom of the paint order. |

To copy by code, add another drawing with the same anchors.

**Order.** Drawings are painted by `z`, then by the order they were made. `toFront()` gives a drawing the highest `z` there is and puts it last among those; `toBack()` gives it the lowest and puts it first. A drawing you add gets `z: 0` unless you pass `z` in the options; a drawing the user makes gets the highest `z` at that moment.

## Events

`selection` when the selected drawing changes (`{ id }`, or `{ id: null }`), `drawing:changed` after a move, an edit, a lock, a hide or a reorder, `drawing:removed` after a delete, `drawing:created` after a clone. See [React to create, move, select and delete](events.md).

## Pitfalls

- **No keys arrive.** The chart's element has to have the focus: click on the chart once. If your page focuses a text field, the keys go to it.
- **Deleting a locked drawing with the key.** It does nothing. Unlock it with `handle.lock(false)` first, or remove it by code.
- **Hiding a drawing and expecting it to be gone.** It stays in the saved document, and a clone, an undo or `export()` still sees it.
- **Selecting a hidden drawing.** `select()` works by code, but the user cannot click it.
- **Handles you cannot see.** A drawing shows its handles only while it is selected. A locked drawing cannot be edited with them.
- **Expecting `toFront()` to beat a drawing you gave a larger `z`.** It sets the `z` to the highest in use, so it is on top of everything that exists then.

## Related

- [How drawings work: anchors, handles, style](overview.md)
- [Create a drawing with one call](draw-by-code.md)
- [Let the user pick a tool and draw](draw-by-pointer.md)
- [Undo and redo](undo-redo.md)
- [The cursor tools](tools/cursor-tools.md)
