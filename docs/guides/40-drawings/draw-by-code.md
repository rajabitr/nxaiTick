# Create a drawing with one call

Put any drawing on the chart from your code with `chart.drawings.add`, then change it, hide it or remove it by its handle.

## Example

<!-- example: examples/guides/drawing-by-code.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  const box = chart.drawings.add('rectangle', [{ time: at(330), price: 88 }, { time: at(370), price: 96 }], { fillColor: '#0ea5e933' }, { id: 100, z: 1 });
  const note = chart.drawings.add('note', [{ time: at(350), price: 96 }], { text: 'Earnings' }, { locked: true });
  box.update([{ time: at(320), price: 88 }, { time: at(370), price: 96 }]);   // new anchors, same style
  box.update(null, { lineColor: '#f59e0b' });                                 // same anchors, new style
  chart.drawings.get(100).toFront();                                          // a handle for an id
  note.hide(); note.hide(false);                                              // hidden, then shown again
</script>
```

The page adds a rectangle with the id 100 and a note, changes the rectangle's anchors and then its style, moves it to the front, and hides and shows the note again. The bars are made up in the page, so it runs offline.

## Result

A blue box over bars 320 to 370 between the prices 88 and 96, with an amber border, and a note that reads `Earnings` over bar 350. The note is locked: the user cannot move or delete it.

## Options

`chart.drawings.add(tool, anchors, style?, options?)` returns a handle at once. The core makes the drawing in the next frame.

| Argument | Type | Default | Meaning |
|---|---|---|---|
| `tool` | string, or the tool's number | none | A tool name such as `'trend_line'`, or its number (`10`). The names are in [How drawings work](overview.md). An unknown name is reported through `on('error')`. |
| `anchors` | list | none | The points, in the order the tool takes them: `{ time, price }`, or `{ x, y }` for `anchored_text` and `anchored_note`. The tool's guide says how many and in which order. |
| `style` | object | the tool's defaults | The style keys you want to change. The others take the tool's own defaults, or what you set with `setDefaults`. See [Change color, width, fill, text and levels](style.md). |
| `options.pane` | pane id, or a source handle | main pane, 0 | The pane the drawing is in. A handle means "the pane that source is in". |
| `options.locked` | boolean | `false` | The user cannot move, edit or delete it. |
| `options.hidden` | boolean | `false` | It is not painted and cannot be hit. |
| `options.id` | whole number, 1 to 2147483647 | the next free one, from 1 | The id you want. One that is in use is refused with code 6. |
| `options.z` | whole number | `0` | Higher is painted later, on top. |

**The handle.**

| Member | Meaning |
|---|---|
| `id` | The drawing's id. |
| `update(anchors?, style?)` | New anchors, new style keys, or both. Leave `anchors` out or pass `null` to keep them; keys you do not list keep their values. The number of anchors must be the one the tool takes (a polyline may change its count). |
| `remove()` | Removes the drawing. |
| `lock(locked = true)` | Locks it, or with `false` unlocks it. |
| `hide(hidden = true)` | Hides it, or with `false` shows it. |
| `select()` | Makes it the selected drawing. |
| `toFront()`, `toBack()` | Sets its `z` to the highest or the lowest of all drawings and puts it last or first among those. |

`chart.drawings.get(id)` gives a handle for an id. It works for a drawing the user made, whose id you learned from an event. It does not check that the drawing exists; a call on an id that does not exist is refused with code 5 (`unknown-drawing`).

**What the anchors mean.** A time is in milliseconds since the Unix epoch, a price is a number in the pane's price scale. Times are rounded to whole milliseconds. Each tool's guide lists its anchors in order, for example the [trend line](tools/trend_line.md) (2), the [parallel channel](tools/parallel_channel.md) (3) and the [Fibonacci retracement](tools/fib_retracement.md) (2).

**What happens to a call that is wrong.**

| Mistake | What you get |
|---|---|
| An unknown tool name, an anchor that is not `{ time, price }`, a style name that is not one of the 24, a color that is not a color, a number out of its range, a pane that is not a pane id | An `Error` with a plain message through `on('error')`. Nothing is sent. |
| A wrong number of anchors for the tool | `drawing:rejected` with code 2 (`anchor-count`). |
| A style key the tool does not have | `drawing:rejected` with code 3 (`bad-property`). |
| A pane that does not exist | `drawing:rejected` with code 4 (`unknown-pane`). |
| An id that is in use | `drawing:rejected` with code 6 (`id-in-use`). |
| More than 10 000 drawings | `drawing:rejected` with code 8 (`too-many`). |

A refused `add` still returns a handle. Its methods then report code 5.

**Defaults.** A key you leave out takes the value the tool starts with: every tool guide lists them. `chart.drawings.setDefaults('trend_line', { lineColor: '#f59e0b' })` changes them for the drawings made after that, by code and by the pointer. It does not change drawings that exist.

**Undo.** `add`, `update`, `remove` and the other changes are steps that [undo](undo-redo.md) takes back.

## Events

Each `add` that works fires `drawing:created` with the drawing as the core made it. Each `update` fires `drawing:changed`; `remove` fires `drawing:removed`. See [React to create, move, select and delete](events.md).

## Pitfalls

- **Counting the anchors wrong.** The tool refuses the drawing and nothing shows. Listen to `drawing:rejected` while you build.
- **Setting a key the tool does not have.** `fillColor` on a `trend_line` is refused as a whole; the drawing is not made with the other keys. Check the table in the tool's guide.
- **Using the same `id` twice.** The second is refused with code 6. Leave `id` out unless you need to find the drawing again.
- **Reading `handle.id` as proof that the drawing exists.** It is the id the drawing will have. It exists once `drawing:created` has fired.
- **Updating a drawing with the anchors of another tool.** `update` checks the count (code 2). It cannot change the tool of a drawing; remove it and add another.
- **Moving a drawing to another pane.** `update` cannot do it. Remove it and add it again with `{ pane }`.

## Related

- [How drawings work: anchors, handles, style](overview.md)
- [Let the user pick a tool and draw](draw-by-pointer.md)
- [Change color, width, fill, text and levels](style.md)
- [Edit, move, clone, lock, hide and delete](edit-move-delete.md)
- [Add, resize and remove panes](../20-chart/panes.md)
