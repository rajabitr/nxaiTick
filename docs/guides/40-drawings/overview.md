# How drawings work: anchors, handles, style

A drawing is a shape on the chart that is tied to time and price: a trend line, a Fibonacci retracement, a note. Your code can add one with a single call, and the user can draw one with the pointer. Both end up as the same thing.

## Example

<!-- example: examples/guides/drawings-overview.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  const data = bars(Date.UTC(2026, 0, 10), 3_600_000, 400);
  chart.setData(data, { interval: '1h' });
  const at = (bar) => data[bar].time;   // the time of a bar, in milliseconds
  const line = chart.drawings.add('trend_line', [{ time: at(330), price: 90 }, { time: at(390), price: 103 }]);
  const level = chart.drawings.add('horizontal_line', [{ time: at(390), price: 96 }], { lineColor: '#ef4444' });
  level.lock();                       // the user can no longer move or delete it
  chart.on('drawing:created', (drawing) => console.log(drawing.id, drawing.tool, drawing.anchors));
</script>
```

The page adds a trend line and a horizontal line, locks the second, and logs every drawing that is made after that. The bars are made up in the page, so it runs offline. `at(bar)` gives the time of one of the 400 bars.

## Result

The candles with a blue trend line that climbs from a price of 90 to 103, and a red horizontal line at 96 with its price in a box at the right edge. Click the trend line and it shows round handles at its two ends; drag one and the line follows. The red line cannot be moved or deleted by the user.

## Options

Everything is under `chart.drawings`. It exists at once and loads its code the first time you use it, so a chart that never touches it does not download it. Calls made before the chart is ready are applied in order when it is.

| Call | Meaning | Guide |
|---|---|---|
| `add(tool, anchors, style?, options?)` | Adds a drawing and returns its handle. | [Create a drawing with one call](draw-by-code.md) |
| `get(id)` | A handle for a drawing that exists, such as one the user made. | [Create a drawing with one call](draw-by-code.md) |
| `remove(id)`, `clear()` | Removes one drawing, or all. | [Edit, move, clone, lock, hide and delete](edit-move-delete.md) |
| `setTool(tool, { stay? })` | Arms a tool for the user, or `'cursor'`. | [Let the user pick a tool and draw](draw-by-pointer.md) |
| `setDefaults(tool, style)` | The style new drawings of a tool start with. | [Change color, width, fill, text and levels](style.md) |
| `setMagnet(mode)` | Snap to open, high, low and close. | [Snap to open, high, low and close](magnet.md) |
| `undo()`, `redo()` | Steps back and forward. | [Undo and redo](undo-redo.md) |
| `export()`, `import(json, { replace? })` | Save and load. | [Store and restore drawings](save-load.md) |

A **handle** (`chart.drawings.add` returns one) has `id`, `update(anchors?, style?)`, `remove()`, `lock(locked?)`, `hide(hidden?)`, `select()`, `toFront()` and `toBack()`.

**Anchors.** An anchor is a place on the chart. For almost every tool it is `{ time, price }`: a time in milliseconds since the Unix epoch and a price. A drawing is placed in data space, so it keeps its place on the bars when the chart scrolls or zooms. Each tool takes a fixed number of anchors, in a fixed order: a trend line takes 2, a parallel channel 3, a polyline 2 or more. The two tools that are fixed to the screen, `anchored_text` and `anchored_note`, take `{ x, y }` instead: fractions of the plot, each from 0 to 1, from its top left corner.

**Handles.** When a drawing is selected, it shows round handles that the user can drag. Most tools have one handle on each anchor. Some have more or different ones: a rectangle has eight (four corners and four edge middles), a parallel channel has four (the ends of both edges), a position tool has one on its stop. The handles of the selected drawing are the way to edit it with the pointer. They are not part of the API: by code you change the anchors with `update`.

**Selection.** At most one drawing is selected. A click on a drawing selects it; a click on empty space clears the selection. A drawing that was just made is selected. `handle.select()` selects by code. The `selection` event reports the change.

**Style.** A drawing has style keys, 23 in all, each tool taking only some of them: `lineColor`, `lineWidth`, `fillColor`, `text`, `levels` and so on. See [Change color, width, fill, text and levels](style.md). A key that the tool does not have is refused.

**Panes.** A drawing lives in one pane and uses the price scale of that pane. The default is the main pane, 0. Pass `{ pane }` in the options of `add` to put it in another pane, with a pane id or an indicator's handle ([Add, resize and remove panes](../20-chart/panes.md)). A drawing cannot be moved to another pane later.

**Layers.** Drawings are painted over the series and under the layer that holds the crosshair. A drawing that is being made or dragged is painted on that top layer until it is let go.

**Locked and hidden.** A *locked* drawing cannot be moved, edited by its handles or deleted by key; the user can still select it, and your code can still change it. A *hidden* drawing is not painted and cannot be hit, so the pointer cannot reach it. `handle.lock()`, `handle.hide()` and the `locked` and `hidden` options of `add` set them. See [Edit, move, clone, lock, hide and delete](edit-move-delete.md).

**Order.** Drawings are painted in order of `z`, a whole number (default 0), and drawings with the same `z` in the order they were made. Higher is on top. A drawing the user makes gets the highest `z` at that moment. `toFront()` and `toBack()` move one to the top or the bottom.

**Ids.** Every drawing has a whole-number `id`, from 1 to 2147483647. The ones that `add` makes count up from 1, or take the `id` you pass. The ones the user makes, and the copies and imports that need a new id, count up from 2147483648, so the two do not meet. An id is not reused while its drawing exists.

**Limits.** A chart holds at most 10 000 drawings; one more is refused with code 8. A drawing has at most 4096 anchors, a `levels` list at most 32 levels, and a text at most 4096 bytes. Undo remembers the last 200 steps.

**The tools.** 91 names are accepted by `setTool`: five cursor tools that make no drawing ([The cursor tools](tools/cursor-tools.md)) and 86 that do.

| Tool | Number | Anchors | Guide |
|---|---:|---|---|
| **Lines** | | | |
| `trend_line` | 10 | 2 | [Draw a trend line](tools/trend_line.md) |
| `ray` | 11 | 2 | [Draw a ray](tools/ray.md) |
| `extended` | 12 | 2 | [Draw an extended line](tools/extended.md) |
| `horizontal_line` | 13 | 1 | [Draw a horizontal line](tools/horizontal_line.md) |
| `horizontal_ray` | 14 | 1 | [Draw a horizontal ray](tools/horizontal_ray.md) |
| `vertical_line` | 15 | 1 | [Draw a vertical line](tools/vertical_line.md) |
| `cross_line` | 16 | 1 | [Draw a cross line](tools/cross_line.md) |
| `info_line` | 17 | 2 | [Draw an info line](tools/info_line.md) |
| `trend_angle` | 18 | 2 | [Draw a trend angle](tools/trend_angle.md) |
| `arrow` | 19 | 2 | [Draw an arrow](tools/arrow.md) |
| `parallel_channel` | 20 | 3 | [Draw a parallel channel](tools/parallel_channel.md) |
| `disjoint_angle` | 21 | 3 | [Draw a disjoint angle](tools/disjoint_angle.md) |
| `flat_bottom` | 22 | 3 | [Draw a flat top or bottom](tools/flat_bottom.md) |
| `regression_trend` | 23 | 2 | [Draw a regression trend](tools/regression_trend.md) |
| **Shapes** | | | |
| `rectangle` | 30 | 2 | [Draw a rectangle](tools/rectangle.md) |
| `rotated_rectangle` | 31 | 3 | [Draw a rotated rectangle](tools/rotated_rectangle.md) |
| `circle` | 32 | 2 | [Draw a circle](tools/circle.md) |
| `ellipse` | 33 | 3 | [Draw an ellipse](tools/ellipse.md) |
| `triangle` | 34 | 3 | [Draw a triangle](tools/triangle.md) |
| `polyline` | 35 | 2 or more | [Draw a polyline](tools/polyline.md) |
| `path` | 36 | 2 or more | [Draw a path](tools/path.md) |
| `curve` | 37 | 3 | [Draw a curve](tools/curve.md) |
| `double_curve` | 38 | 4 | [Draw a double curve](tools/double_curve.md) |
| `arc` | 39 | 3 | [Draw an arc](tools/arc.md) |
| `brush` | 40 | 2 or more | [Draw with the brush](tools/brush.md) |
| `highlighter` | 41 | 2 or more | [Draw with the highlighter](tools/highlighter.md) |
| **Annotations** | | | |
| `text` | 50 | 1 | [Add a text](tools/text.md) |
| `anchored_text` | 51 | 1 | [Add a text fixed to the screen](tools/anchored_text.md) |
| `note` | 52 | 1 | [Add a note](tools/note.md) |
| `anchored_note` | 53 | 1 | [Add a note fixed to the screen](tools/anchored_note.md) |
| `signpost` | 54 | 1 | [Add a signpost](tools/signpost.md) |
| `callout` | 55 | 2 | [Add a callout](tools/callout.md) |
| `balloon` | 56 | 1 | [Add a balloon](tools/balloon.md) |
| `price_label` | 57 | 1 | [Add a price label](tools/price_label.md) |
| `price_note` | 58 | 2 | [Add a price note](tools/price_note.md) |
| `arrow_marker` | 59 | 2 | [Add an arrow marker](tools/arrow_marker.md) |
| `arrow_up` | 60 | 1 | [Add an up arrow](tools/arrow_up.md) |
| `arrow_down` | 61 | 1 | [Add a down arrow](tools/arrow_down.md) |
| `arrow_left` | 62 | 1 | [Add a left arrow](tools/arrow_left.md) |
| `arrow_right` | 63 | 1 | [Add a right arrow](tools/arrow_right.md) |
| `flag` | 64 | 1 | [Add a flag](tools/flag.md) |
| `icon` | 65 | 1 | [Add an icon](tools/icon.md) |
| **Fibonacci** | | | |
| `fib_retracement` | 70 | 2 | [Draw a Fibonacci retracement](tools/fib_retracement.md) |
| `fib_trend_ext` | 71 | 3 | [Draw a trend-based Fibonacci extension](tools/fib_trend_ext.md) |
| `fib_channel` | 72 | 3 | [Draw a Fibonacci channel](tools/fib_channel.md) |
| `fib_timezone` | 73 | 2 | [Draw Fibonacci time zones](tools/fib_timezone.md) |
| `fib_trend_time` | 74 | 3 | [Draw a trend-based Fibonacci time projection](tools/fib_trend_time.md) |
| `fib_speed_resist_fan` | 75 | 2 | [Draw a Fibonacci speed resistance fan](tools/fib_speed_resist_fan.md) |
| `fib_speed_resist_arcs` | 76 | 2 | [Draw Fibonacci speed resistance arcs](tools/fib_speed_resist_arcs.md) |
| `fib_circles` | 77 | 2 | [Draw Fibonacci circles](tools/fib_circles.md) |
| `fib_spiral` | 78 | 2 | [Draw a Fibonacci spiral](tools/fib_spiral.md) |
| `fib_wedge` | 79 | 3 | [Draw a Fibonacci wedge](tools/fib_wedge.md) |
| **Pitchforks and Gann** | | | |
| `pitchfork` | 80 | 3 | [Draw an Andrews pitchfork](tools/pitchfork.md) |
| `schiff_pitchfork` | 81 | 3 | [Draw a Schiff pitchfork](tools/schiff_pitchfork.md) |
| `schiff_pitchfork_modified` | 82 | 3 | [Draw a modified Schiff pitchfork](tools/schiff_pitchfork_modified.md) |
| `inside_pitchfork` | 83 | 3 | [Draw an inside pitchfork](tools/inside_pitchfork.md) |
| `pitchfan` | 84 | 3 | [Draw a pitchfan](tools/pitchfan.md) |
| `gannbox` | 85 | 2 | [Draw a Gann box](tools/gannbox.md) |
| `gannbox_square` | 86 | 2 | [Draw a Gann square](tools/gannbox_square.md) |
| `gannbox_fixed` | 87 | 2 | [Draw a Gann box with a fixed scale](tools/gannbox_fixed.md) |
| `gannbox_fan` | 88 | 2 | [Draw a Gann fan](tools/gannbox_fan.md) |
| **Patterns** | | | |
| `triangle_pattern` | 90 | 4 | [Draw a triangle pattern](tools/triangle_pattern.md) |
| `abcd_pattern` | 91 | 4 | [Draw an ABCD pattern](tools/abcd_pattern.md) |
| `xabcd_pattern` | 92 | 5 | [Draw an XABCD pattern](tools/xabcd_pattern.md) |
| `cypher_pattern` | 93 | 5 | [Draw a cypher pattern](tools/cypher_pattern.md) |
| `3divers_pattern` | 94 | 7 | [Draw a three drives pattern](tools/3divers_pattern.md) |
| `head_and_shoulders` | 95 | 7 | [Draw a head and shoulders](tools/head_and_shoulders.md) |
| `elliott_impulse_wave` | 96 | 6 | [Draw an Elliott impulse wave](tools/elliott_impulse_wave.md) |
| `elliott_correction` | 97 | 4 | [Draw an Elliott correction](tools/elliott_correction.md) |
| `elliott_triangle_wave` | 98 | 6 | [Draw an Elliott triangle](tools/elliott_triangle_wave.md) |
| `elliott_double_combo` | 99 | 4 | [Draw an Elliott double combination](tools/elliott_double_combo.md) |
| `elliott_triple_combo` | 100 | 6 | [Draw an Elliott triple combination](tools/elliott_triple_combo.md) |
| **Cycles** | | | |
| `cyclic_lines` | 105 | 2 | [Draw cyclic lines](tools/cyclic_lines.md) |
| `time_cycles` | 106 | 2 | [Draw time cycles](tools/time_cycles.md) |
| `sine_line` | 107 | 2 | [Draw a sine line](tools/sine_line.md) |
| **Trading and measuring** | | | |
| `long_position` | 110 | 2 | [Draw a long position](tools/long_position.md) |
| `short_position` | 111 | 2 | [Draw a short position](tools/short_position.md) |
| `measure` | 112 | 2 | [Measure a move](tools/measure.md) |
| `price_range` | 113 | 2 | [Measure a price range](tools/price_range.md) |
| `date_range` | 114 | 2 | [Measure a date range](tools/date_range.md) |
| `date_and_price_range` | 115 | 2 | [Measure a date and price range](tools/date_and_price_range.md) |
| `forecast` | 116 | 2 | [Draw a forecast](tools/forecast.md) |
| `projection` | 117 | 3 | [Draw a projection](tools/projection.md) |
| `bars_pattern` | 118 | 2 | [Copy bars to another place](tools/bars_pattern.md) |
| `ghost_feed` | 119 | 2 or more | [Draw a ghost feed](tools/ghost_feed.md) |
| `fixed_range_volume_profile` | 120 | 2 | [Draw a fixed range volume profile](tools/fixed_range_volume_profile.md) |

## By code and by pointer

| Task | Pointer | Code |
|---|---|---|
| Make a drawing | Pick a tool, then click or drag on the chart. | `chart.drawings.add(tool, anchors, style)`; `chart.drawings.setTool(tool)` arms the pointer. |
| Select one | Click it. | `handle.select()` |
| Move one | Drag its body. | `handle.update(newAnchors)` |
| Reshape one | Drag a handle. | `handle.update(newAnchors)` |
| Change its look | Not available in the library; build your own panel. | `handle.update(null, style)` |
| Delete one | Select it and press Delete or Backspace, or use the eraser. | `handle.remove()` |
| Copy one | Select it and press Ctrl+D (Cmd+D on a Mac). | Add another with the same anchors. |
| Lock or hide one | Not available. | `handle.lock()`, `handle.hide()` |
| Undo | Ctrl+Z (Cmd+Z). | `chart.drawings.undo()` |
| Save and load | Not available. | `export()` and `import()` |

The library has no toolbar and no properties panel. Your page makes its own buttons and calls `setTool`, `setMagnet` and `update`; the guides show how.

## Events

`drawing:created`, `drawing:changed`, `drawing:removed`, `drawing:rejected`, `selection` and `tool`. See [React to create, move, select and delete](events.md). Mistakes in the arguments, such as an unknown tool name or an anchor that is not `{ time, price }`, are thrown into `on('error')` with a plain message, and nothing is sent to the core. Problems the core finds (a wrong number of anchors, a key the tool does not have) come as `drawing:rejected`.

## Pitfalls

- **Looking for a toolbar.** There is none. Build buttons that call `setTool`.
- **Reading a drawing before the next frame.** `add` returns at once, but the core makes the drawing in the next frame. The `drawing:created` event, or an `export()`, tells you it is there.
- **Mixing up the two ways to say an anchor.** `anchored_text` and `anchored_note` take `{ x, y }`; every other tool takes `{ time, price }`. The wrong one is reported through `on('error')`.
- **Expecting the user's drawing to have a low id.** Ids of drawings the user makes start at 2147483648. Do not store them in a small integer type.
- **Expecting a locked drawing to be immune to your own code.** It is not. Lock only stops the pointer and the keys.

## Related

- [Create a drawing with one call](draw-by-code.md)
- [Let the user pick a tool and draw](draw-by-pointer.md)
- [Change color, width, fill, text and levels](style.md)
- [Edit, move, clone, lock, hide and delete](edit-move-delete.md)
- [Snap to open, high, low and close](magnet.md)
- [React to create, move, select and delete](events.md)
- [Store and restore drawings](save-load.md)
- [Undo and redo](undo-redo.md)
- [Chart, pane, series, scale, drawing: the five words to know](../00-start/concepts.md)
