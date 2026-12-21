# Map a signal type to a tool and style

Say, for each type of signal, which drawing tools make it, where each anchor of the tool comes from, and how it looks.

## Example

<!-- example: examples/guides/signals-mapping.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.signals.setMap('breakout', [
    { tool: 'trend_line', anchors: [0, 1] },
    { tool: 'arrow_up', anchors: [{ point: 1, offset: 1 }], labelText: true, direction: 'long' },
  ]);
  const p = (bar, price) => ({ time: at(bar), price });
  chart.signals.set([{ id: 1, type: 'breakout', direction: 'long', points: [p(350, 92), p(380, 98)], label: 'Long' }]);
</script>
```

The page maps `breakout` to two drawings: a trend line from the signal's first point to its second, and, for long signals only, an up arrow one bar after the second point. It sends one long signal. The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars.

## Result

A blue trend line from bar 350 to bar 380, and an arrow with the text `Long` at bar 381, at the price of the second point.

## Options

`chart.signals.setMap(type, templates)` sets the templates of one type. They replace that type's templates; an empty list removes them. `chart.signals.setMap({ breakout: [...], retest: [...] })` sets several types in one call. The core draws every signal of the type with every template, in the order of the list.

**A template** is one drawing, as an object:

| Field | Type | Meaning |
|---|---|---|
| `tool` | tool name | Any tool that has `{ time, price }` anchors: `'trend_line'`, `'rectangle'`, `'fib_retracement'`, `'pitchfork'`, and so on. The cursor tools make no drawing and are refused. |
| `anchors` | list of anchor references | One for each anchor of the tool, in the tool's order. At most 16. |
| `style` | style | The tool's style keys, as in [Change color, width, fill, text and levels](../40-drawings/style.md). Left out, the tool's defaults. |
| `labelText` | true or false | The drawing's `text` is the signal's `label`. Only for a tool that has `text` (a note, a text, a callout, an arrow). |
| `direction` | `'long'`, `'short'` or `'any'` | Default `'any'`: the template applies to every signal. `'long'` draws for long signals only, `'short'` for short ones. A signal with no direction matches `'any'` only. |

Instead of `tool`, a template can be `{ preset: 'levels' }`: see [Show entry, stop-loss and take-profit levels](levels.md).

**An anchor reference** says where one anchor of the tool comes from. It has a time and a price:

| Form | Time | Price |
|---|---|---|
| `2` (a number `n`) | the time of point `n` | the price of point `n` |
| `{ point: 1 }` | the time of point 1 | the price of point 1 |
| `{ point: 1, offset: 3 }` | the time of point 1 plus 3 bars | the price of point 1 |
| `{ point: 0, price: 'entry' }` | the time of point 0 | the signal's `entry` |
| `{ point: 0, price: 'stop' }`, `'target1'` to `'target8'` | the time of point 0 | that level of the signal |
| `{ point: 0, price: 2 }` | the time of point 0 | the price of point 2 |

Left out, `point` is the anchor's own position in the list: the first anchor of the template takes point 0, the second point 1. `price` left out is the price of the same point. `offset` is a whole number of bars of the **displayed** interval, and may be negative: with 1-hour bars, `offset: 3` is three hours on; when the user shows 4-hour bars, it is twelve hours on. The offset follows the interval, so the drawing keeps its place on the bars.

```js
chart.signals.setMap({
  breakout: [
    { tool: 'rectangle', anchors: [{ point: 0, price: 0 }, { point: 1, price: 1, offset: 10 }], style: { fillColor: '#f59e0b22' } },
    { tool: 'arrow_up', anchors: [{ point: 1, offset: 1 }], labelText: true, direction: 'long' },
    { tool: 'arrow_down', anchors: [{ point: 1, offset: 1 }], labelText: true, direction: 'short' },
  ],
  retest: [{ tool: 'horizontal_ray', anchors: [{ point: 0, price: 'entry' }] }],
});
```

**When a signal does not fit.** If a template names a point the signal does not have (point 3 of a signal with two points) or a level it does not have (`'stop'` of a signal with no stop), the template draws nothing for that signal. The other templates still draw. Nothing is reported.

**What the core checks.** The core checks every template of a call before it changes anything. At the first that it cannot draw, the call is not applied, the table keeps what it had, and `drawing:rejected` fires with `id` 0:

| Code | Name | Because |
|---|---|---|
| 1 | `unknown-tool` | The tool has no name here, or it is a cursor tool. |
| 2 | `anchor-count` | The list has another number of anchors than the tool takes. A pitchfork takes 3. |
| 3 | `bad-property` | A style key the tool does not have, or `labelText` on a tool without `text`. |
| 8 | `too-many` | A 257th type. |

At most 32 templates per type. A style key that is not a key at all (`arrowStart`, or a typo) is refused by the host before it sends anything, and reported through `on('error')`.

**What the drawings are.** Each is made with the tool's defaults, then your `style`, on the main pane. It cannot be selected or changed by the user. `labelText` copies the label at the time the signals are drawn: change a label by sending the signal again.

## By code and by pointer

The table is by code only. A press on the drawings is reported as `signal:click` ([Draw strategy signals from a points payload](overlay.md)).

## Events

`drawing:rejected` for a table the core refuses (`id` 0). `error` for a table the host refuses. A signal drawing does not fire `drawing:created`: it is not a drawing of the user's.

## Pitfalls

- **Forgetting that anchors start at point 0.** A bare `1` means point 1, not "the second anchor of the tool".
- **A wrong number of anchors.** A rectangle takes 2, a parallel channel 3, a triangle pattern 4. The whole table is refused. Look up the count in [the table of tools](../40-drawings/overview.md).
- **`labelText` on a trend line.** A line has no text. Use a tool that has it, or add a second template with an arrow or a note.
- **Offset in time units.** `offset` counts bars, not milliseconds. `offset: 3_600_000` is a very long way to the right.
- **Setting one type and losing the others.** `setMap(type, templates)` changes only that type. To remove one, send an empty list.
- **Drawing a template for every signal, then wondering about the arrows.** A `direction: 'long'` template does not draw for a signal with no direction. Give the signal one.

## Related

- [Draw strategy signals from a points payload](overlay.md)
- [Show entry, stop-loss and take-profit levels](levels.md)
- [Change color, width, fill, text and levels](../40-drawings/style.md)
- [How drawings work: anchors, handles, style](../40-drawings/overview.md)
