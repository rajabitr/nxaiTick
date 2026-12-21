# Save and load a layout

Keep what a user set up on a chart (indicators, drawings, panes, scales, type, theme) as one piece of JSON, and bring it back later.

## Example

<!-- example: examples/guides/layouts-save-load.html -->
```html
<button id="save">Save</button> <button id="load">Load</button> <button id="plain">Plain</button>
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('ema', { length: 20 });
  chart.setType('area');
  let saved = null; // in a page, use localStorage.setItem('layout', text)
  document.getElementById('save').onclick = async () => { saved = JSON.stringify(await chart.saveLayout()); };
  document.getElementById('plain').onclick = () => { chart.setType('candles'); chart.setTheme('light'); };
  document.getElementById('load').onclick = () => saved && chart.loadLayout(saved);
</script>
```

The page adds an EMA and makes the chart an area chart. **Save** keeps `saveLayout()` as text. **Plain** turns the chart into light candles. **Load** puts the saved layout back: the EMA is still there, the area type and the dark theme return.

## Result

After Save, Plain and Load, the chart is as it was when you pressed Save. The text is plain JSON; for a chart with an EMA, an RSI and one trend line it is 934 characters.

## Save on every change, restore at the start

<!-- example: examples/guides/layouts-autosave.html -->
```html
<div id="chart" style="height: 400px"></div>
<p id="status"></p>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'), { calendar: 'jalali' });
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  const say = (text) => { document.getElementById('status').textContent = text; };
  let stored = null; // what the last session left; in a page: localStorage.getItem('layout')

  // Restore what a session left, or start clean when the text is not a layout this chart reads.
  async function restore(text) {
    if (!text) return;
    try { await chart.loadLayout(text); say('restored'); }
    catch (error) { say(error.message); }                // a wrong version or a broken file changes nothing
  }

  // Save once after every burst of changes, but only after the restore is over:
  // loading a layout is itself a change, and an early save would overwrite what is being loaded.
  restore('{"version":2}').then(() => {
    chart.on('layout', async () => {
      stored = JSON.stringify(await chart.saveLayout());   // in a page: localStorage.setItem('layout', stored)
      say(`saved ${stored.length} characters`);
    });
    chart.addIndicator('rsi');                             // a change: the layout event fires and the page saves
  });
</script>
```

The page waits for the restore to end, then saves after every change. The text it tries to restore is `{"version":2}`, which this chart does not read, so the status line shows `nxaiTick: layout version 2 is not one this chart reads; it reads version 1` and the chart stays as it was. Adding the RSI then makes the `layout` event fire, and the page saves; the status line ends as `saved 502 characters` (the layout of this chart is 502 characters).

## Options

| Call | Returns | Meaning |
|---|---|---|
| `chart.saveLayout()` | `Promise<LayoutJson>` | The layout as an object. It resolves once the drawings are read from the core, a frame or so later. |
| `chart.loadLayout(layout)` | `Promise<void>` | Replaces what the layout holds. Takes the object or its JSON text. Resolves when the result is shown. |
| `chart.on('layout', handler)` | unsubscribe function | Called when something the layout holds changed; at most once a frame, with no value. |
| `<NxaiChart layout onLayout>` | | React: `layout` is loaded when the chart is created (read once); `onLayout(layout)` gets the whole layout after a burst of changes. |

**What is in the layout** (in this order; `?` means only when set):

| Key | Holds |
|---|---|
| `version` | `1`. |
| `symbol?` | The feed's symbol. Left out for static data. |
| `interval` | `'1h'`, `'15m'`, … |
| `type`, `typeOptions?` | The chart type, and the options of Renko, Kagi, Line Break and Point & Figure. |
| `timeZone?` | The zone set with the `timeZone` option or `setTimeZone`. Left out when the feed's own zone applies. |
| `theme` | `'dark'` or `'light'`. |
| `calendar`, `priceAxis`, `precision` | `'gregorian'` or `'jalali'`; `'right'` or `'left'`; a number 0 to 12 or `'auto'`. |
| `panes` | Each pane, top to bottom: `id`, `weight`, and for its `right` and `left` scale `mode`, `auto` and, for a manual one, `from` and `to`. |
| `indicators` | Each indicator: `id`, `name`, `pane`, `side`, `params`, `styles`. A custom indicator is stored by name and parameters. A compare series made from a symbol is stored with its `symbol` (`name: 'compare'`). |
| `drawings` | What `chart.drawings.export()` gives, all drawings with their styles and anchors. |

**What is not in the layout:**

- The bars, and the feed. Set them yourself; the layout only names the symbol and interval.
- The part of the series in view. Zoom and scroll are not saved. Use `setVisibleRange` ([Set the visible range](visible-range.md)).
- The crosshair, the selected drawing, the armed tool and the magnet. (A drawing's own `locked` and `hidden` flags are saved with it.)
- Colors set with `setStyle`. The theme's name is saved; the colors you changed are not. Set them again after loading.
- Order lines, position lines and trades, signals, a replay in progress, and a compare series made from bars instead of a symbol.

**Loading.**

- The text is checked before anything changes. Text that is not JSON, a version other than 1, or a field that is wrong makes the promise reject with a `TypeError` (the wrong shape) or a `RangeError` (a version or a name it does not know) whose message names the problem, and the chart stays as it was: `nxaiTick: the layout is not JSON: …`, `nxaiTick: layout version 2 is not one this chart reads; it reads version 1`, `nxaiTick: the layout's theme "blue" is not one of dark, light`.
- A valid layout then replaces the theme, type, time zone, calendar, axis side, precision, panes, indicators and drawings, in that order. A **custom indicator** has to be registered ([Write a custom indicator in JavaScript](../30-indicators/custom-js.md)) before the load; otherwise the chart reports `there is no such indicator` through `on('error')` and goes on with the rest.
- With a feed, a layout with another `symbol` or `interval` loads them from the feed and the promise resolves when they are shown. With static data the layout's interval is made from the bars you have, as `setInterval` does.
- A layout saved, loaded and saved again gives the same text: the keys are in a fixed order.

**Which version.** The layout's `version` is `1`, and this chart reads no other: a layout of another version is rejected before anything changes, as in the second example. Store the text as it was written, and treat a rejected load as "no layout": start from your defaults and let the next save replace it.

## Events

`on('layout')` fires, at most once per frame, after: a drawing is created, changed or removed; an indicator is added, removed or changed; a pane or a price scale changes (also a manual price range); and a change of type, interval, symbol, time zone, theme, calendar, price axis side or precision. It does not fire for a pan or zoom, a crosshair, an order line, or `setData`. Loading a layout fires it exactly once, when the load has settled (also when it rejects part way, as when the feed fails). A layout rejected before anything changed fires nothing.

## Pitfalls

- **Saving right after a restore.** `loadLayout` fires `layout` once, at its end. A handler registered before the load saves the loaded layout again, which is harmless; but after a rejected load the next save replaces the stored text with whatever the chart has. Register the handler after `loadLayout` has settled, as the example does.
- **Saving to `localStorage` on every `layout` event with a big drawing set.** Each save reads all drawings. The event is once per frame at most, which is fine for a person dragging a line; for scripts that add thousands of drawings, save from a timer.
- **Expecting zoom to come back.** It does not. The chart opens on the last bars, as after `setData`.
- **Expecting your colors to come back.** `setStyle` is not stored; apply it again, or keep it with your own settings.
- **A custom indicator that is not registered yet.** The layout loads without it and the error event says why.
- **Treating the object as yours to change in place.** `saveLayout()` gives a new object each time; changing it does nothing to the chart until you pass it to `loadLayout`.

## Related

- [Store and restore drawings](../40-drawings/save-load.md)
- [Set the visible range, the crosshair and the price range from code](visible-range.md)
- [Show Persian dates, a left price axis and a Persian right-to-left screen](calendar-and-rtl.md)
- [Mount a chart in React](../00-start/first-chart-react.md)
