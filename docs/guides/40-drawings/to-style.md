# Read a saved drawing's style

Turn the style in an exported drawing, with its snake_case keys and numbers, into a style that `add`, `update` and `setDefaults` take.

## Example

<!-- example: examples/guides/drawing-to-style.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { toStyle } from '../../packages/tick/dist/drawings.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.add('trend_line', [{ time: at(330), price: 90 }, { time: at(390), price: 103 }], { lineColor: '#22c55e', lineDash: 'dashed' });
  chart.drawings.export().then((saved) => {
    const style = toStyle(saved.drawings[0].style);   // { lineColor: '#22c55eff', lineDash: 'dashed', lineWidth: 2, ... }
    chart.drawings.add('trend_line', [{ time: at(330), price: 96 }, { time: at(390), price: 109 }], style);   // the same look
  });
</script>
```

The page adds a dashed green trend line, exports the drawings, turns the style of the first one into a `DrawingStyle` with `toStyle`, and adds a second line with the same look. The bars are made up in the page, so it runs offline.

## Result

Two trend lines, both dashed and green: the first from price 90 to 103, the second, higher up, from 96 to 109.

## Options

`toStyle(json)` is exported by `@nxai/tick/drawings` (and by `dist/drawings.js`). It is a plain function, not a method of the chart.

```js
import { toStyle } from '@nxai/tick/drawings';

toStyle({ line_color: '#22c55eff', line_dash: 1, text_align: 2, arrow_end: true });
// { lineColor: '#22c55eff', lineDash: 'dashed', textAlign: 'right' }
```

What it does:

- Each key is renamed from snake_case to camelCase: `line_color` to `lineColor`, `show_labels` to `showLabels`.
- `line_dash` (0, 1, 2) becomes `'solid'`, `'dashed'`, `'dotted'`, and `text_align` (0, 1, 2) becomes `'left'`, `'center'`, `'right'`.
- Colors, numbers, booleans, text and `levels` are left as they are. The colors of a saved document are already `'#rrggbbaa'`, which the API takes.
- A key the core does not name, and `arrow_start` and `arrow_end`, which are not style keys, are left out. A call with `arrowStart` would be refused.

**Why it is needed.** The events (`drawing:created`, `drawing:changed`) give you a style in the API's spelling, but `chart.drawings.export()` hands over the core's own JSON, with the keys the saved document uses. To restyle a drawing from a saved document, to make a `setDefaults` from a drawing you liked, or to show a saved drawing in your own panel, convert it first.

The style you get has the keys that drawing's tool has, so it can go back to the same tool. Sending it to a tool with other keys is refused with code 3 (`bad-property`), as any style would be.

## By code and by pointer

By code. The pointer cannot change a style.

## Events

None. `toStyle` makes no call to the chart.

## Pitfalls

- **Passing the whole drawing.** Pass `drawing.style`, not `drawing`.
- **Sending the result to another tool.** A style from a `trend_line` has no `levels` and no `text`; one from a `fib_retracement` has `levels`, which a trend line refuses.
- **Expecting a copy of the anchors.** `toStyle` returns the style only.
- **Hand-written documents with `lineColor`.** A document with the camelCase spelling is not a saved document: [Store and restore drawings](save-load.md) says how it is read.

## Related

- [Change color, width, fill, text and levels](style.md)
- [Store and restore drawings](save-load.md)
- [Create a drawing with one call](draw-by-code.md)
