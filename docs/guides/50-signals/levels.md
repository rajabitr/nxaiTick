# Show entry, stop-loss and take-profit levels

Draw a trade idea from its numbers: a position box from the entry to the first target, and a labelled line for the entry, the stop and every target.

## Example

<!-- example: examples/guides/signals-levels.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.signals.setMap('idea', [{ preset: 'levels' }]);
  chart.signals.set([{
    id: 1, type: 'idea', direction: 'long', points: [{ time: at(340), price: 92 }], entry: 92, stop: 89, targets: [95, 98],
  }]);
</script>
```

The page maps the type `idea` to the `levels` preset and sends one long signal with an entry of 92, a stop of 89 and two targets. The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars.

## Result

From bar 340 to bar 360, a green zone from 92 up to 95 and a red zone from 92 down to 89 (the position box), and a line at each level with a label at its right end: `Entry` at 92, `Stop` at 89, `TP1` at 95 and `TP2` at 98. The stop line is red, the target lines are green and the entry line is blue.

## Options

The preset is a template of the mapping table, like [a tool template](mapping.md), written `{ preset: 'levels' }` instead of `{ tool: ... }`.

| Field | Type | Meaning |
|---|---|---|
| `preset` | `'levels'` | The only preset. |
| `anchors` | two anchor references | Where the drawing starts and where it ends, in time. Default `[0, { point: 0, offset: 20 }]`: from point 0 to 20 bars after it. Only the times of the two are used; their prices are ignored. |
| `style` | style | Only the keys in the table below. Another key is refused by the core, code 3. |
| `direction` | `'long'`, `'short'` or `'any'` | As for a tool template. Default `'any'`. |

**What it draws for each signal.**

- **The position box.** Only when the signal's `direction` is `'long'` or `'short'`, it has an `entry`, a `stop` and a first target, and that target is not the entry. It is a [long position](../40-drawings/tools/long_position.md) or a [short position](../40-drawings/tools/short_position.md) from the entry (at the start time) to the first target (at the end time). The stop is placed so that the distance from the entry to the stop over the distance from the entry to the first target is its `stopRatio`, kept between 0.01 and 100. A signal with no direction gets lines but no box.
- **One line for each level the signal has.** A horizontal line from the start time to the end time at the price of the `entry`, of the `stop`, and of each target, and a text at its right end: `Entry`, `Stop`, `TP1` to `TP8`. A level the signal does not have is left out.

**Style keys.**

| Key | Meaning | Default |
|---|---|---|
| `lineColor` | The color of the entry line. | `#2962ff`, blue |
| `stopColor` | The color of the stop line. When you give it, it is also the fill of the stop zone of the box; without it the box keeps its own pale red. | `#f23645`, red |
| `targetColor` | The color of the target lines. When you give it, it is also the fill of the target zone of the box; without it the box keeps its own pale green. | `#089881`, green |
| `lineWidth` | The width of every level line. | 2 |
| `textColor` | The color of the labels `Entry`, `Stop`, `TP1`. | `#d1d4dc`, light gray |
| `fontSize` | The size of the labels. | 14 |

```js
chart.signals.setMap('idea', [{
  preset: 'levels',
  anchors: [0, { point: 0, offset: 30 }],
  style: { lineWidth: 1, targetColor: '#22c55e', stopColor: '#ef4444' },
}]);
```

**Choosing the start and the end.** Put the signal's first point at the bar where the idea is made and keep the default end 20 bars later, or pass your own offset. If you want the lines to follow the bars up to the newest, give a large offset: lines can run past the last bar, into the empty space on the right.

**With other templates.** A type may have both the preset and tools: the arrow of the example in [Draw strategy signals from a points payload](overlay.md) at the first point, and the levels from the same point.

## By code and by pointer

By code only. A press on any of the lines or on the box is a `signal:click` with the signal's id.

## Events

`signal:click` with `{ id }`. A table the core refuses fires `drawing:rejected` with `id` 0: code 2 when the preset has a number of anchors other than 2, code 3 for a style key outside the table.

## Pitfalls

- **A stop on the wrong side.** The box puts the stop zone on the opposite side of the entry from the first target. For a long idea with the stop above the entry, the zone is drawn below it, and the `Stop` line is where you said. Check your numbers.
- **No `direction`.** A signal without a direction gets the lines only. Give it `'long'` or `'short'` for the box.
- **A first target equal to the entry.** There is no box: the ratio would be a division by zero.
- **Seconds or bars as offset.** The offset is a whole number of bars of the displayed interval.
- **Expecting the fills of the zones to change with `fillColor`.** The preset takes only the six keys above.

## Related

- [Draw strategy signals from a points payload](overlay.md)
- [Map a signal type to a tool and style](mapping.md)
- [Draw a long position](../40-drawings/tools/long_position.md)
- [Draw a short position](../40-drawings/tools/short_position.md)
