# React to create, move, select and delete

Six chart events tell your page what happens to drawings, whoever does it: the user, your code, an import, an undo.

## Example

<!-- example: examples/guides/drawing-events.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  const say = (name) => (value) => console.log(name, JSON.stringify(value));
  for (const name of ['drawing:created', 'drawing:changed', 'drawing:removed', 'drawing:rejected', 'selection', 'tool']) chart.on(name, say(name));
  const line = chart.drawings.add('trend_line', [{ time: at(330), price: 90 }, { time: at(390), price: 103 }]);
  line.update(null, { lineWidth: 4 });
  chart.drawings.add('trend_line', [{ time: at(330), price: 90 }]);   // one anchor: refused, code 2
</script>
```

The page listens to all six events and logs each one. It adds a trend line, changes its width, and then adds a trend line with one anchor, which the core refuses.

## Result

In the console: a `drawing:created` for the trend line, a `drawing:changed` with `lineWidth` 4, and a `drawing:rejected` with `code: 2` and `reason: 'anchor-count'`. The refused drawing is not on the chart.

## Options

Use `chart.on(name, handler)`, which returns a function that removes the handler ([Listen to chart events](../20-chart/events.md)).

| Event | When | Value |
|---|---|---|
| `drawing:created` | A drawing is made: by the user, by `add`, by an import, by a clone, by an undo of a removal or a redo of a creation. | A `Drawing`. |
| `drawing:changed` | A drawing's anchors, style, `locked`, `hidden`, `z` or pane changed: by a drag, by `update`, `lock`, `hide`, `toFront`, `toBack`, or by an undo or redo. | A `Drawing`. |
| `drawing:removed` | A drawing is gone: by a key, the eraser, `remove`, `clear`, an import that replaces, or an undo of a creation. | `{ id }`. |
| `drawing:rejected` | The core refused a command. | `{ id, code, reason }`. |
| `selection` | The selected drawing changed. | `{ id }`, with `id: null` when nothing is selected. |
| `tool` | A tool was armed or disarmed, by `setTool`, by Escape, or by the end of a drawing. | `{ tool, stay }`. |

**A `Drawing`.**

| Field | Type | Meaning |
|---|---|---|
| `id` | number | The drawing's id. |
| `tool` | string | The tool's name, or its number for a tool this version has no name for. |
| `pane` | number | The pane it is in. |
| `z` | number | Its paint order. |
| `locked`, `hidden`, `selected` | boolean | Its flags. |
| `anchors` | list | `{ time, price }`, or `{ x, y }` for `anchored_text` and `anchored_note`. |
| `style` | object | The keys of its tool, in camelCase. Colors are `'#rrggbbaa'`. |

**`drawing:rejected`.**

| `code` | `reason` | The core did not make or change the drawing because |
|---:|---|---|
| 1 | `unknown-tool` | No tool has that number. |
| 2 | `anchor-count` | The tool takes another number of anchors. |
| 3 | `bad-property` | The tool does not have a style key you gave, or the icon does not exist. |
| 4 | `unknown-pane` | No pane has that id. |
| 5 | `unknown-drawing` | No drawing has that id. |
| 6 | `id-in-use` | A drawing has that id already. |
| 7 | `bad-json` | The JSON of an import could not be read. `id` is 0. |
| 8 | `too-many` | The chart holds the most drawings it can (10 000). |

`id` is the id of the drawing that was refused: the one you passed, the one from `get(id)`, or 0 when no drawing is meant (an import that cannot be read, an unknown tool number in `setTool`). With no handler for `drawing:rejected`, the refusal goes to `on('error')` as an `Error` with `code`, `id` and `reason` on it.

**When they fire.** The core works at the next frame, so an event comes a moment after the call that caused it, and never inside it. Handlers run after the frame, so it is safe to call the chart from a handler. One user action can fire several events, in this order: for a drawing made with the pointer, `drawing:created`, `selection`, then `tool` (unless `stay` is set).

**Moving a drawing** by the pointer fires one `drawing:changed` when the user lets go, not one per move. While the drag goes on, nothing fires.

## By code and by pointer

Events come from both. To tell them apart, remember your own calls: a `drawing:created` with an id that `add` returned is yours; one with an id of 2147483648 or more was made by the pointer, a clone or a renumbered import.

## Pitfalls

- **Expecting an event inside `add`.** It comes after the frame. Do not read the result in the line after the call.
- **Expecting `drawing:changed` when a drawing is selected.** Selecting fires only `selection`. The `selected` field of a `Drawing` is true or false as of the moment of that event.
- **Listening only to `drawing:created` to keep a list.** Also listen to `drawing:removed`; undo, clear and imports with `replace` remove drawings.
- **Forgetting `drawing:rejected`.** `add` returns a handle even when the core refuses it. The rejection is the only sign.

## Related

- [How drawings work: anchors, handles, style](overview.md)
- [Create a drawing with one call](draw-by-code.md)
- [Store and restore drawings](save-load.md)
- [Undo and redo](undo-redo.md)
- [Listen to chart events](../20-chart/events.md)
