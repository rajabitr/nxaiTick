# Store and restore drawings

Get every drawing as one JSON document, keep it wherever you like, and load it back into the same chart or another.

## Example

<!-- example: examples/guides/drawing-save-load.html -->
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
  chart.drawings.add('horizontal_line', [{ time: at(390), price: 96 }], { lineColor: '#ef4444' });
  chart.drawings.export().then((document) => {
    const saved = JSON.stringify(document);              // keep it: localStorage, a file, your server
    chart.drawings.import(saved, { replace: true });     // the same drawings again
  });
</script>
```

The page adds a trend line and a horizontal line, exports them, and imports the same document with `replace`, which removes the two drawings and makes them again. The bars are made up in the page, so it runs offline.

## Result

The chart looks the same before and after: a blue trend line and a red horizontal line. Between the two, the events are a `drawing:removed` for each drawing and a `drawing:created` for each.

## Options

`chart.drawings.export()` returns a promise of the document. `chart.drawings.import(json, { replace? })` reads one.

| Call | Meaning |
|---|---|
| `export()` | Resolves, a frame later, with `{ version: 1, drawings: [...] }`: every drawing, in paint order. It is a plain object: `JSON.stringify` it to store it. The promise rejects if the chart is destroyed first. |
| `import(json, { replace })` | `json` is the document as an object, or as the string `JSON.stringify` gave. Without `replace`, the drawings are added to those on the chart. With `replace: true`, every drawing is removed first. |

Treat the document as opaque: store what `export()` gave and hand it back to `import()`. The format is the same on every platform.

**The format.** Version 1:

```json
{"version":1,"drawings":[
  {"id":1,"tool":"trend_line","pane":0,"z":0,"locked":false,"hidden":false,
   "anchors":[{"time":1767754800000,"price":90},{"time":1767970800000,"price":100}],
   "style":{"line_color":"#2962ffff","line_width":2,"line_dash":0,"extend_left":false,"extend_right":false}}
]}
```

- Each drawing has `id`, `tool` (the tool's name), `pane`, `z`, `locked`, `hidden`, `anchors` and `style`. Whether it was selected is not saved.
- Anchors are `{ time, price }`, or `{ x, y }` for `anchored_text` and `anchored_note`.
- `style` has the keys of the tool, in **snake_case** (`line_color`, not `lineColor`), unlike the API and the events. Colors are `'#rrggbbaa'`; `line_dash` is 0 solid, 1 dashed, 2 dotted; `text_align` is 0 left, 1 center, 2 right; `levels` is a list of `{ ratio, color, visible, label? }`.
- When you write a document by hand, `pane`, `z`, `locked`, `hidden` and `style` may be left out (the pane is 0, the flags are false, the style is the tool's defaults), and so may any style key. `id` (a whole number from 1 to 4294967294), `tool` and `anchors` are needed. A style key spelled `lineColor` is not a key of the document: it is kept as it is and has no effect.

**Ids.** A drawing keeps its id when it is imported. An id that is already used by a drawing on the chart, or twice in the document, gets a new one of 2147483648 or more. With `replace: true` the chart is emptied first, so the ids of the document are kept, except for ones the document repeats.

**Unknown tools and keys are kept.** A drawing whose tool this version does not know (a document from a newer version, for example) is not drawn, makes no event, and is written back by the next `export()` exactly as it was read. So is a style key it does not know, on a tool it does. A `replace` import forgets the unknown drawings of the earlier document. This is how a newer document survives a trip through an older chart.

**What goes wrong.** The document is read whole before anything is changed. One that cannot be read (not JSON, a `version` that is not 1, a drawing with no `id`, `tool` or `anchors`, a tool given the wrong number of anchors, a value of the wrong type) gives `drawing:rejected` with `id: 0` and code 7 (`bad-json`), and nothing changes. A document that would take the chart over its limit of 10 000 drawings gives code 8 (`too-many`). A style key that the tool does not have is not an error here: it is kept, as the unknown keys are, and has no effect.

**Undo.** An import is one step of [undo](undo-redo.md), and so is a `replace`: one undo takes it all back.

**Storing it.** `localStorage.setItem('drawings', JSON.stringify(doc))` and `chart.drawings.import(localStorage.getItem('drawings'))` is enough for one browser. For a server, send the same text.

```js
chart.drawings.export().then((doc) => localStorage.setItem('drawings:BTCUSDT', JSON.stringify(doc)));
// later, on a chart of the same symbol:
chart.drawings.import(localStorage.getItem('drawings:BTCUSDT') ?? '{"version":1,"drawings":[]}', { replace: true });
```

## Events

An import fires `drawing:created` for every drawing it makes (and, with `replace`, `drawing:removed` for every one it removes first, and `selection` if the selected one went). A bad document fires `drawing:rejected`. See [React to create, move, select and delete](events.md).

## Pitfalls

- **Expecting `export()` to answer at once.** It resolves a frame later. Do not call it in a loop that waits for its result without yielding, and do not use top-level `await` on it in a page that must finish before the first frame.
- **Importing a document into a chart with other panes.** A drawing in pane 3 belongs to pane 3, and panes are not saved with the document. Make the panes first ([Add, resize and remove panes](../20-chart/panes.md)) and give them the same ids, or the drawing has no pane to be painted in.
- **Importing a document twice without `replace`.** Every drawing is made twice, the second set with new ids.
- **Colliding ids.** Ids from a saved document, such as 1, 2 and 3, are the ids `add` hands out by itself. If you import a document and then call `add` without an `id`, the id `add` picks may be one the import used, and the core refuses it with code 6. Pass `{ id }` yourself, or import first and give your own drawings ids from a high range.
- **Reading `lineColor` in the saved JSON.** It is `line_color` there. The names differ by spelling only; `toStyle` converts a saved style, see [Read a saved drawing's style](to-style.md).
- **Saving the selection.** It is not saved; a restored chart has nothing selected.
- **Changing the format by hand.** Edit a saved document if you must, but keep `version` 1.

## Related

- [How drawings work: anchors, handles, style](overview.md)
- [Create a drawing with one call](draw-by-code.md)
- [Undo and redo](undo-redo.md)
- [React to create, move, select and delete](events.md)
- [Add, resize and remove panes](../20-chart/panes.md)
