# Write your own drawing tool

Draw something the 86 built-in tools do not, from a page: a signal map that makes several drawings from one point list, a group of drawings that follow each other, or a preset style. A new tool with its own geometry is a change of the core.

## Example

<!-- example: examples/guides/custom-tool.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400), p = (bar, price) => ({ time: data[bar].time, price });
  chart.setData(data, { interval: '1h' });
  chart.signals.setMap('target-box', [                                   // one "tool" made of three drawings
    { tool: 'rectangle', anchors: [0, 1], style: { fillColor: '#10b98122', lineColor: '#10b981' } },
    { tool: 'horizontal_ray', anchors: [{ point: 0, price: 1 }], style: { lineColor: '#10b981' } },
    { tool: 'note', anchors: [{ point: 1, price: 1 }], labelText: true },
  ]);
  chart.signals.set([{ id: 1, type: 'target-box', points: [p(330, 88), p(370, 98)], label: 'target 98' }]);
</script>
```

The page makes a "tool" called `target-box` out of three drawings: a rectangle between the two points, a horizontal ray through the second price, and a note with the signal's label. It then sends one signal of that type with two points. The bars are made up in the page, so it runs offline.

## Result

A green box from bar 330 at 88 to bar 370 at 98, a green ray to the right from the top edge of it, and a note `target 98` at the top. I ran the page in the guide checker's fake browser: it drew without an error and the note's text `target 98` was painted. I did not look at it in a real browser.

## Options

There are three ways to get a drawing the core does not have, from the least to the most work.

**1. A preset: the same tool, your style.** `chart.drawings.setDefaults(tool, style)` sets the style new drawings of that tool start with, whether made by code or by the user's pointer:

```js
chart.drawings.setDefaults('rectangle', { lineColor: '#10b981', fillColor: '#10b98122' });
```

That is "my target box" as far as colors go. It does not change what the tool draws.

**2. Several drawings from one signal: a signal map.** The example above. `chart.signals.setMap(type, templates)` says, for a type of signal, which tools make it and where each anchor comes from (a point, a price of the signal, an offset in bars). Everything is in [Map a signal type to a tool and style](../50-signals/mapping.md). What you get: one list of points draws a whole pattern, it follows the chart as the interval changes (offsets count bars), and it is cheap. What you do not get: the user cannot select or edit these drawings, they are not in the undo history or in `export()`, and they do not react to a drag. The levels of a trade have a preset of their own ([Show entry, stop-loss and take-profit levels](../50-signals/levels.md)).

**3. A group of real drawings, made by code.** When the user must be able to move the thing, make the drawings yourself and keep their ids. The core has no group: a drawing belongs to no other. So the group is a function in your page. This one keeps a rectangle the user can edit, and a ray and a note that follow its top edge:

<!-- example: examples/guides/custom-tool-group.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400), at = (bar) => data[bar].time;
  chart.setData(data, { interval: '1h' });
  // A "target box": a rectangle (the one the user edits), a line at its top and a label above it.
  function targetBox([a, b]) {
    const box = chart.drawings.add('rectangle', [a, b], { fillColor: '#10b98122', lineColor: '#10b981' });
    const top = chart.drawings.add('horizontal_ray', [{ time: a.time, price: b.price }], { lineColor: '#10b981' }, { selectable: false });
    const label = chart.drawings.add('note', [{ time: a.time, price: b.price }], { text: `target ${b.price}` }, { selectable: false });
    const off = chart.on('drawing:changed', ({ id, anchors: [p, q] }) => {   // the box moved: the others follow
      if (id !== box.id) return;
      top.update([{ time: p.time, price: q.price }]);
      label.update([{ time: p.time, price: q.price }], { text: `target ${q.price.toFixed(2)}` });
    });
    return { box, remove: () => { off(); [box, top, label].forEach((part) => part.remove()); } };
  }
  const group = targetBox([{ time: at(330), price: 88 }, { time: at(370), price: 98 }]);
  group.box.update([{ time: at(330), price: 88 }, { time: at(370), price: 101.5 }]);   // stands in for a drag by the user
</script>
```

`targetBox` adds the three drawings. The ray and the note are made with `selectable: false`, so a press on them goes through to the chart and only the rectangle can be picked. It listens to `drawing:changed`; when the rectangle changes, whether by a drag of the user or by `update`, it moves the other two to its top price and rewrites the note's text. `remove()` stops the listener and removes the three. The last line stands in for a drag. I ran this page in the checker's fake browser with extra logging and saw three `drawing:changed` events, one per drawing: the rectangle at prices 88 and 101.5, the ray at 101.5, and the note at 101.5 with the text `target 101.50`.

What the group does **not** do on its own:

- **Undo is by drawing.** I made the group, then called `chart.drawings.undo()` twice: the first removed the note (a `drawing:removed` for id 3), the second the ray (id 2), and one drawing was left. A user's Ctrl+Z takes the group apart. To keep the helpers out of the history, make them with `excludeFromUndo: true` and rebuild them from the rectangle's `drawing:changed`, `drawing:created` and `drawing:removed` events.
- **Export.** `chart.drawings.export()` writes all three. A drawing made with `excludeFromExport: true` is left out; if you leave out the helpers, make them again after an `import`.
- **Delete.** A press of Delete on the rectangle removes the rectangle only. Listen to `drawing:removed` for its id and remove the helpers.

**4. A new tool with its own geometry.** Anything that needs a new shape or handles is code in the core: a tool is a `Tool` value in `crates/nxt-drawings` and then a few tables in the host. [Add a drawing tool to the core](../99-internals/add-a-tool.md) walks through it with a working example and says what I did and did not check. After that the tool is armed by `chart.drawings.setTool('price_target')`, drawn by pointer, saved, undone and styled like every other.

## Events

`drawing:created`, `drawing:changed`, `drawing:removed` and `drawing:rejected` tell a group what happens to its parts ([React to create, move, select and delete](events.md)). They arrive after the next frame, not at once.

## Pitfalls

- **Updating a drawing that is gone.** The events come a frame late. A group that removes its parts and then receives the `drawing:changed` of an earlier `update` calls `update` on a drawing that no longer exists: the core refuses it with `unknown-drawing` (code 5). The first version of my example did exactly this, and the fix is the `off()` in `remove()`. Stop listening before you remove.
- **A loop of events.** `top.update(...)` fires a `drawing:changed` for the ray. The handler ignores every id but the rectangle's, or it would answer itself for ever.
- **Treating the signal map as a tool.** It has no handles and no undo. Use it for marks that your code owns.
- **Expecting a set of drawings to have a name in the toolbar.** The toolbar lists the core's tools ([Use the ready-made toolbars and dialogs](../95-ui/toolbar.md)). A group is a function you call from your own button.

## Related

- [Add a drawing tool to the core](../99-internals/add-a-tool.md)
- [Map a signal type to a tool and style](../50-signals/mapping.md)
- [Create a drawing with one call](draw-by-code.md)
- [React to create, move, select and delete](events.md)
- [Edit, move, clone, lock, hide and delete](edit-move-delete.md)
