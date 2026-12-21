# Switch themes

Choose the dark or the light palette when you create the chart, change it later with one call, and replace single colors with `setStyle`.

## Example

<!-- example: examples/guides/themes.html -->
```html
<button id="toggle">Switch theme</button>
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  const chart = createChart(document.getElementById('chart'), { theme: 'light', fontFamily: 'Georgia, serif' });
  chart.setData(Array.from({ length: 300 }, (_, i) => {
    const open = 100 + 10 * Math.sin(i / 20), close = open + 3 * Math.sin(i * 1.7);
    return { time: Date.UTC(2026, 0, 1) + i * 60_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close };
  }));
  let theme = 'light';
  document.getElementById('toggle').addEventListener('click', () => chart.setTheme((theme = theme === 'light' ? 'dark' : 'light')));
</script>
```

## Result

A light chart with its text in a serif font. The button switches it to the dark palette and back.

## Options

| Option or call | Type | Default | Meaning |
|---|---|---|---|
| `createChart(el, { theme })` | `'dark'` or `'light'` | `'dark'` | The palette the first frame uses. |
| `chart.setTheme(theme)` | `'dark'` or `'light'` | none | Switches the palette. Does nothing if it is already that theme. |
| `chart.setStyle(colors)` | object of colors | none | Replaces some colors of the palette, until the next `setTheme`. See below. |
| `createChart(el, { fontFamily })` | string | a system interface font (`system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif`) | CSS font family of all text. |

Any other theme name throws `nxaiTick: theme "blue" is not 'dark' or 'light'`. An empty `fontFamily` throws too.

**The theme** sets every color the chart paints: background, grid, axes, candles, volume, last-price tag, crosshair and readout. The chart paints its own background, so the whole chart changes at once, on the next frame.

**`fontFamily`** applies to every piece of text in the chart: axis labels, the last-price tag, the crosshair labels and the readout. Give it as in CSS: `'Inter, sans-serif'`. Font sizes are fixed and cannot be set. The chart measures text in the font it is given and lays labels out from those widths, so a font with digits of equal width gives the steadiest labels. If a web font finishes loading after the chart appeared, the chart notices, measures again and repaints.

## Replace single colors

`chart.setStyle(colors)` replaces colors of the current palette. It takes an object; each key is optional, and a key you leave out keeps its color.

<!-- example: examples/guides/themes-style.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.setStyle({ up: '#22c55e', down: '#f43f5e', volumeUp: '#22c55e66', volumeDown: '#f43f5e66', background: '#0b1020' });
  chart.setStyle({ plots: ['#f59e0b', '#38bdf8', '#a78bfa'] }); // the default colors of indicators, in turn
  chart.addIndicator('ema', { length: 21 });
</script>
```

The candles and volume turn green and red, the background dark blue, and the first three indicator lines use the three plot colors you gave.

A **color** is a CSS string (`'#rgb'`, `'#rgba'`, `'#rrggbb'`, `'#rrggbbaa'`, `'rgb(…)'`, `'rgba(…)'`) or the number `0xRRGGBBAA`.

| Key | Colors |
|---|---|
| `background` | The chart's background |
| `grid` | Grid lines |
| `text` | Axis labels |
| `border` | Pane separators and axis borders |
| `up`, `down` | Rising and falling candles, bars and columns |
| `volumeUp`, `volumeDown` | Rising and falling volume |
| `crosshair` | The crosshair lines |
| `crosshairLabel`, `crosshairText` | The background and the text of the crosshair labels |
| `lastPriceText` | The text of the last-price label |
| `title` | The legend's title |
| `notice` | The feed-state notice |
| `line` | The line of the line, step-line, area and high-low types |
| `area` | The fill of the area type |
| `baselineUp`, `baselineDown` | The fills of the baseline type above and below its base line |
| `level` | The dashed levels of indicators (RSI 70 and 30, and the others) |
| `plots` | A list of up to 8 colors: the default colors of indicator plots, in turn |

- **`setTheme` removes every replaced color.** It switches to the palette you name, so switching to the same theme does nothing and keeps your colors, and switching to the other one drops them. Call `setStyle` again after `setTheme`.
- A plot you styled yourself with `handle.style(plot, { color })` keeps your color.
- `plots` changes the default colors, so it changes the plots that have no color of their own, including those of indicators added before. Which place of the palette a plot takes is fixed when its indicator is added.
- A key that is not in the table, a color that cannot be read, or more than 8 `plots` is reported through the chart's `error` event (the console, if nobody listens) and none of the object is applied.

**Defining your own named theme is not available yet.** Use the two palettes, and `setStyle` to adjust them.

## Events

None. Mistakes in `setStyle` arrive through the `error` event ([Listen to chart events](events.md)).

## Pitfalls

- The theme does not touch the page. The chart's background changes, your page background does not. Change the page's CSS in the same handler (the full example in `examples/first-chart/` toggles a class on `<body>`).
- `fontFamily` is read once, when the chart is created. There is no call to change it later. Create a new chart if you must.
- A font that is not loaded yet falls back to the next family in your list for a moment. Put a generic family last: `'Inter, sans-serif'`.
- Spell the theme exactly: `'dark'` or `'light'`, lower case.
- **Calling `setStyle` and then `setTheme`.** `setTheme` drops the replaced colors. Put `setStyle` after it.
- **A `'#rgba'` color with the alpha last.** `'#22c55e66'` is 40% green. The alpha is the last two digits, not the first.

## Related

- [Mount a chart in a plain HTML page](../00-start/first-chart-html.md)
- [Change the chart type](chart-types.md)
- [Listen to chart events](events.md)
- [Read values under the crosshair](crosshair.md)
- [Pan, zoom and fit](time-navigation.md)
