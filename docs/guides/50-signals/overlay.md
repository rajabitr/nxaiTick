# Draw strategy signals from a points payload

Show what your own code computed (a breakout, a pattern, a trade idea) as drawings on the chart, by sending the data and a table that says how to draw it.

## Example

<!-- example: examples/guides/signals-overlay.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.signals.setMap('breakout', [{ tool: 'arrow_up', anchors: [0], labelText: true }]);
  chart.signals.set([{ id: 1, type: 'breakout', points: [{ time: at(380), price: data[380].low }], label: 'Breakout' }]);
  chart.on('signal:click', ({ id }) => console.log('clicked signal', id));
</script>
```

The page maps the signal type `breakout` to one drawing, an up arrow at the signal's first point whose text is the signal's label, and then sends one signal of that type. The bars are made up in the page, so it runs offline. The click handler logs the id of a signal when the user presses on its arrow.

## Result

An up arrow with its tip at the low of bar 380 and the word `Breakout` under it. The user cannot select, drag or delete it; pressing on it with the cursor logs `clicked signal 1`.

## Options

A **signal** is data, not a drawing. It has no tool and no style. A **mapping table** says which drawings a signal of each type turns into. You send both and the core draws; when either changes, it draws again.

**A signal** is an object:

| Field | Type | Meaning |
|---|---|---|
| `id` | whole number, 1 to 4294967295 | Yours. A signal replaces the one with its id. |
| `type` | string, 1 to 64 bytes | Picks the templates of the mapping table. |
| `direction` | `'long'`, `'short'` or `'any'` | Default `'any'`. A template can apply to one direction only. |
| `points` | list of `{ time, price }`, at most 16 | Times in milliseconds. Templates refer to them by position: 0 is the first. |
| `entry`, `stop` | number | Levels. Left out, the signal has none. |
| `targets` | list of numbers, at most 8 | Target levels. `'target1'` in a template is the first. |
| `label` | string, at most 256 bytes | Text a template can show. |

**The calls** are under `chart.signals`. It exists at once and loads its code the first time you use it. Calls made before the chart is ready are applied in order when it is.

| Call | Meaning |
|---|---|
| `setMap(type, templates)` | The templates of one type. See [Map a signal type to a tool and style](mapping.md). |
| `set(signals, { merge? })` | Replaces every signal. With `merge: true`, a signal replaces the held one with the same id, in its place, and the others are added after the signals held. |
| `clear({ id?, type? })` | Removes every signal, or the signal `id`, or the signals of `type`. Not both `id` and `type`. An id or a type that nothing has removes nothing. |

**What is drawn.**

- Signals are drawn in the order they are held, each with the templates of its type in table order.
- A signal whose type has no templates is kept and draws nothing until they arrive. You may send the signals first and the table later.
- A template that names a point or a level the signal does not have draws nothing for that signal. The others still draw.
- Anchors can be moved by whole bars of the displayed interval, so a signal follows when the user switches from 1h to 4h. See [Map a signal type to a tool and style](mapping.md).
- The drawings are on the main pane. They are painted over the series and under the user's own drawings.
- They are not drawings of the user. They cannot be selected, moved, locked or deleted; they are not in the undo history; they are not in `chart.drawings.export()`. To keep signals, keep your own data and send it again.

**Replace or merge.** Computing signals again for a new bar usually gives the same signals plus a new one. Send them all with `set(all)` and the chart redraws. To send only what changed, use `set(changed, { merge: true })`: a changed signal keeps its place in the order. Within one call, when two signals have the same id the last one wins.

**Limits.** At most 10,000 signals and 256 types. A call that would go over is refused whole, with `drawing:rejected`, `id` 0 and code 8 (`too-many`); nothing changes.

## By code and by pointer

Signals are by code only. The one thing the pointer does is click: with a cursor tool armed and no drawing of the user's under the pointer, a press on a signal's drawing is reported as `signal:click`. With a drawing tool armed the press draws instead and is not a signal click. When several signals overlap, the one painted last, on top, is the one clicked.

## Events

| Event | Value | When |
|---|---|---|
| `signal:click` | `{ id }` | The user pressed on a drawing of the signal `id`. |
| `drawing:rejected` | `{ id: 0, code, reason }` | The core refused a table or a set of signals. |
| `error` | `Error` | An argument was wrong: a missing `id`, a `time` that is not a number of milliseconds, a `direction` that is not one of the three, more than 16 points, an unknown tool name in a template. Nothing is sent. |

## Pitfalls

- **A `type` that no table has.** The signal is kept and nothing is drawn. Check the spelling of both sides; a type is compared byte for byte.
- **Times in seconds.** `time` is milliseconds since the Unix epoch, as for bars. A time in seconds puts the signal in 1970.
- **Expecting `set` to add.** Without `merge`, `set` replaces everything held. A second `set` with one signal leaves one signal.
- **Looking for signals in the saved drawings.** They are not there, and a user's undo does not touch them.
- **Reading `signal:click` for a click on your own drawing.** It is for signal drawings only. A click on a drawing of the user's selects it, as always.
- **Using `clear({ id, type })`.** It takes one of them. Both is an error and nothing is sent.

## Related

- [Map a signal type to a tool and style](mapping.md)
- [Show entry, stop-loss and take-profit levels](levels.md)
- [Fire an event when price crosses a line](alerts.md)
- [Find patterns in the bars](detect.md)
- [How drawings work: anchors, handles, style](../40-drawings/overview.md)
