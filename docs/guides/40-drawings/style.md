# Change color, width, fill, text and levels

Set how a drawing looks when you make it, change it later, and choose what new drawings of a tool start with.

## Example

<!-- example: examples/guides/drawing-style.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  chart.drawings.setDefaults('trend_line', { lineColor: '#f59e0b', lineWidth: 3 });   // for the next ones
  chart.drawings.add('trend_line', [{ time: at(330), price: 90 }, { time: at(390), price: 103 }]);
  const levels = [{ ratio: 0, color: '#94a3b8' }, { ratio: 0.5, color: '#22c55e', label: 'Half' }, { ratio: 1, color: '#94a3b8' }];
  const fib = chart.drawings.add('fib_retracement', [{ time: at(330), price: 88 }, { time: at(380), price: 100 }], { levels });
  fib.update(null, { fillColor: 'rgba(34, 197, 94, 0.15)', showPrice: false });
</script>
```

The page makes every new trend line amber and 3 pixels wide, adds one, then adds a Fibonacci retracement with three levels of its own and changes its fill and its price labels. The bars are made up in the page, so it runs offline.

## Result

An amber trend line, 3 pixels wide. A retracement with three levels: a gray line at the end of the move (ratio 0), a green one labelled `Half` in the middle and a gray one at the start (ratio 1), with a light green fill between them and no prices in brackets.

## Options

There are three places to set a style.

| Where | Call | Effect |
|---|---|---|
| When you add it | `chart.drawings.add(tool, anchors, style)` | The keys you list are set; the others take the tool's defaults. |
| Later | `handle.update(null, style)` | The keys you list change; the others keep their values. |
| For the next drawings | `chart.drawings.setDefaults(tool, style)` | New drawings of that tool, from code and from the pointer, start with these keys. Drawings that exist do not change. |

A `style` is an object with any of the keys below. A key that the tool does not have is refused by the core with `drawing:rejected`, code 3, and the whole call has no effect. A name that is not one of the 23 is reported through `on('error')`, and so are `arrowStart` and `arrowEnd`: see the end of the table.

**The 23 keys.** In camelCase, as the API takes them and the events report them. A tool has only some of them: each tool's guide lists its own, with the value a new drawing starts with.

| Key | Value | Meaning | Tools that have it |
|---|---|---|---|
| `lineColor` | color | The line. | 77 tools: `trend_line`, `ray`, `extended` and more; see each tool's guide |
| `lineWidth` | number, above 0 to 16 | The width of the line, in CSS pixels. | 61 tools: `trend_line`, `ray`, `extended` and more; see each tool's guide |
| `lineDash` | `'solid'`, `'dashed'`, `'dotted'` | The dash of the line. | 60 tools: `trend_line`, `ray`, `extended` and more; see each tool's guide |
| `fillColor` | color | The fill of a shape, or the color of a mark, an arrow, a flag or an icon. An alpha of 0 is no fill. | 46 tools: `parallel_channel`, `disjoint_angle`, `flat_bottom` and more; see each tool's guide |
| `textColor` | color | The color of the text. | 34 tools: `info_line`, `trend_angle`, `text` and more; see each tool's guide |
| `fontSize` | number, 4 to 96 | The size of the text, in CSS pixels. For an icon, its size. | 35 tools: `info_line`, `trend_angle`, `text` and more; see each tool's guide |
| `extendLeft` | true or false | Run the line on to the left edge of the plot. | [`trend_line`](tools/trend_line.md), [`ray`](tools/ray.md), [`extended`](tools/extended.md), [`parallel_channel`](tools/parallel_channel.md), [`fib_retracement`](tools/fib_retracement.md), [`fib_trend_ext`](tools/fib_trend_ext.md), [`fib_channel`](tools/fib_channel.md) |
| `extendRight` | true or false | Run the line on to the right edge of the plot. | [`trend_line`](tools/trend_line.md), [`ray`](tools/ray.md), [`extended`](tools/extended.md), [`parallel_channel`](tools/parallel_channel.md), [`fib_retracement`](tools/fib_retracement.md), [`fib_trend_ext`](tools/fib_trend_ext.md), [`fib_channel`](tools/fib_channel.md) |
| `showLabels` | true or false | Write the labels (the ratios of a Fibonacci tool, the letters of a pattern). | 24 tools: `fib_retracement`, `triangle_pattern`, `fib_trend_ext` and more; see each tool's guide |
| `levels` | list of up to 32 levels | The levels of a Fibonacci, pitchfork or Gann tool: `{ ratio, color, visible?, label? }`. | 18 tools: `fib_retracement`, `fib_trend_ext`, `fib_channel` and more; see each tool's guide |
| `text` | string, up to 4096 bytes | The text of a note, a callout or a mark. A line feed starts a new line. | 12 tools: `text`, `anchored_text`, `note` and more; see each tool's guide |
| `textAlign` | `'left'`, `'center'`, `'right'` | How the lines of text sit in their box. | [`text`](tools/text.md), [`anchored_text`](tools/anchored_text.md), [`note`](tools/note.md), [`anchored_note`](tools/anchored_note.md), [`signpost`](tools/signpost.md), [`callout`](tools/callout.md), [`balloon`](tools/balloon.md) |
| `backgroundColor` | color | The fill of the text box. | [`text`](tools/text.md), [`anchored_text`](tools/anchored_text.md), [`note`](tools/note.md), [`anchored_note`](tools/anchored_note.md), [`signpost`](tools/signpost.md), [`callout`](tools/callout.md), [`balloon`](tools/balloon.md), [`fixed_range_volume_profile`](tools/fixed_range_volume_profile.md) |
| `borderColor` | color | The border of the text box. | [`text`](tools/text.md), [`anchored_text`](tools/anchored_text.md), [`note`](tools/note.md), [`anchored_note`](tools/anchored_note.md), [`signpost`](tools/signpost.md), [`callout`](tools/callout.md), [`balloon`](tools/balloon.md), [`fixed_range_volume_profile`](tools/fixed_range_volume_profile.md) |
| `icon` | whole number, 0 to 255 | The number of the built-in icon. | [`icon`](tools/icon.md) |
| `targetColor` | color | The zone between the entry and the target of a position. For a forecast, the label of a hit; for a bars pattern and a ghost feed, the candles that closed up. | [`long_position`](tools/long_position.md), [`short_position`](tools/short_position.md), [`forecast`](tools/forecast.md), [`bars_pattern`](tools/bars_pattern.md), [`ghost_feed`](tools/ghost_feed.md) |
| `stopColor` | color | The zone between the entry and the stop of a position. For a forecast, the label of a miss; for a bars pattern and a ghost feed, the candles that closed down. | [`long_position`](tools/long_position.md), [`short_position`](tools/short_position.md), [`forecast`](tools/forecast.md), [`bars_pattern`](tools/bars_pattern.md), [`ghost_feed`](tools/ghost_feed.md) |
| `showMiddle` | true or false | The middle line of a channel. | [`parallel_channel`](tools/parallel_channel.md) |
| `reverse` | true or false | Count the ratios of a Fibonacci tool from the start. | [`fib_retracement`](tools/fib_retracement.md) |
| `showPrice` | true or false | Write the price: in a box at the edge of a horizontal line, in brackets after a level. | [`horizontal_line`](tools/horizontal_line.md), [`horizontal_ray`](tools/horizontal_ray.md), [`fib_retracement`](tools/fib_retracement.md), [`fib_trend_ext`](tools/fib_trend_ext.md) |
| `showStats` | true or false | Write the labels of a position. | [`long_position`](tools/long_position.md), [`short_position`](tools/short_position.md) |
| `stopRatio` | number, above 0 to 100 | The stop as a share of the distance from the entry to the target. | [`long_position`](tools/long_position.md), [`short_position`](tools/short_position.md) |
| `scaleRatio` | number, above 0 | Price units per bar of a Gann box with a fixed scale. | [`gannbox_fixed`](tools/gannbox_fixed.md) |

**`arrowStart` and `arrowEnd` are not style keys.** The core has two properties of those names (`arrow_start` and `arrow_end`), but no tool uses them. The host refuses them before it sends anything: `add`, `update`, `setDefaults` and the templates of `chart.signals.setMap` report them through `on('error')`, as they do any other unknown name, and nothing reaches the core. To end a line in an arrowhead use the [arrow](tools/arrow.md) tool. A document you `import` may still carry `arrow_start` and `arrow_end`: the core keeps them and writes them back, unused.

**Colors** are CSS strings, `'#f59e0b'`, `'#f59e0b80'` (the last two digits are the alpha), `'#fb0'`, or `'rgba(245, 158, 11, 0.5)'`, or a number `0xRRGGBBAA`. The events and the saved JSON write them as `'#rrggbbaa'`. An alpha of 0 is fully see-through: for `fillColor`, `backgroundColor` and `borderColor` it means none.

**Line dash.** `lineDash` is `'solid'`, `'dashed'` or `'dotted'`. It sets the dash of the lines the tool draws; a few lines inside a tool, such as the middle line of a channel, keep their own dash.

**Text.** `text` is at most 4096 bytes of UTF-8, and a line feed (`'\n'`) starts a new line. `textAlign` is `'left'`, `'center'` or `'right'`: how the lines sit inside the box, not where the box is. `fontSize` is in CSS pixels, from 4 to 96. A tool that makes its own text, such as the info line or the measure tool, takes `textColor` and `fontSize` but not `text`.

**Levels.** `levels` is a list of at most 32 of `{ ratio, color, visible?, label? }`. `ratio` is any finite number; `color` is a color; `visible` is `true` when left out; `label` is the text written at the level, and when left out the ratio is written. Giving `levels` replaces the whole list: to change one level, send the list again. The retracement's default levels are in [Draw a Fibonacci retracement](tools/fib_retracement.md).

**Position tools.** `targetColor` and `stopColor` are the fills of the two zones, and `stopRatio` is where the stop is: the distance from the entry to the stop as a share of the distance from the entry to the target. See [Draw a long position](tools/long_position.md).

**Ranges.** `lineWidth` is above 0 and at most 16. `fontSize` is 4 to 96. `icon` is a whole number from 0 to 255. `stopRatio` is above 0 and at most 100. `scaleRatio` is above 0. A number outside its range, or not a number, is reported through `on('error')`.

**What the events give back.** A `Drawing` in an event has a `style` with every key its tool has, with colors as `'#rrggbbaa'`, `lineDash` and `textAlign` as their names, and `levels` as a list of `{ ratio, color, visible, label? }`.

## By code and by pointer

The pointer cannot change a drawing's style: the library has no properties panel. Make your own: read the selected drawing from `drawing:created` and `selection`, show its style, and call `handle.update(null, style)` when the user changes a field. `chart.drawings.get(id)` gives you the handle.

## Events

An `update` fires `drawing:changed` with the new style. `setDefaults` fires nothing.

## Pitfalls

- **Sending a key the tool does not have.** `fillColor` on a `horizontal_line`, `text` on a `price_label`. The core refuses the whole call and fires `drawing:rejected` with code 3.
- **Sending `levels` with only the level you want to change.** The list is replaced, not merged. Send all the levels.
- **A fill that is not visible.** Many shapes have a fill color with a low alpha by default. Polyline, arc and brush have an alpha of 0 (no fill). Give `fillColor` an alpha above 0 to see it.
- **Expecting `setDefaults` to restyle drawings that exist.** It changes only the drawings made after it. Use `update` on each handle.
- **Text that does not fit.** The text is not cut or wrapped. Put a line feed where you want a new line.
- **Mixing up the two spellings.** The API and the events say `lineColor`; the saved JSON from `export()` says `line_color`. See [Store and restore drawings](save-load.md).

## Related

- [How drawings work: anchors, handles, style](overview.md)
- [Create a drawing with one call](draw-by-code.md)
- [Draw a Fibonacci retracement](tools/fib_retracement.md)
- [Store and restore drawings](save-load.md)
- [Read a saved drawing's style](to-style.md)
- [Switch themes](../20-chart/themes.md)
