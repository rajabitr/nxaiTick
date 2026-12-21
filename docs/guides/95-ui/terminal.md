# Show the whole terminal in one call

`mountTerminal()` from `@nxai/tick-ui` builds a full charting screen: top bar, drawing toolbar, one or more charts, dialogs, a drawing properties bar and an object tree.

## Example

<!-- example: examples/guides/terminal.tsx -->
```tsx
import { mountTerminal } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const open = 100 + 10 * Math.sin(i / 40), close = open + 3 * Math.sin(i * 1.7);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 1000 };
});

// A page with <div id="app" style="height: 100vh"></div>.
const terminal = mountTerminal(document.getElementById('app')!, { data: bars, theme: 'dark', layout: '1' });
terminal.charts[0].on('range', ({ firstIndex, lastIndex }) => console.log('bars in view', firstIndex, lastIndex));
```

**This example is checked for API names only.** The guide checker confirms that the page is included and that `@nxai/tick` names and `chart.<method>` calls exist; it does not run it, and it does not look at the `@nxai/tick-ui` import. I ran the file in a scratch script (not part of the checker) against a stand-in DOM (`linkedom`) and a recording stand-in for the chart: `mountTerminal` returned, made one chart, handed it the 500 bars with `setData`, and put one element in the container. It was not looked at in a browser for this guide; `examples/ui/` is the page to open for that.

`@nxai/tick-ui` is not on npm yet. Use it from a clone, as `@nxai/tick` ([Install the package](../00-start/install.md)): build with `pnpm run build:ui` (or `pnpm -r --filter './packages/*' build`).

## Result

In the element with id `app` (give it a height, for example `100vh`): a top bar with the symbol field, interval, chart type, indicators, undo and redo, layout, object tree, settings, screenshot and full screen; a drawing toolbar down the side with ten groups of tools; and one chart of 500 hourly candles. Select a drawing and a properties bar appears over the chart. Dialogs open over the page.

## Options

`mountTerminal(container, options?)` returns a `Terminal`. `TerminalOptions` is every option of `createChart` ([Install the package](../00-start/install.md), [Show Persian dates, a left price axis and a Persian right-to-left screen](../20-chart/calendar-and-rtl.md)), given to every chart, and:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `data` | bars | none | Bars for every chart when there is no `feed`. |
| `feed`, `symbol`, `interval` | as in `createChart` | none | Live data. With a feed that has `searchSymbols`, the symbol field of the top bar searches through it. |
| `search` | `(query) => Promise<{ name, description? }[]>` | the feed's `searchSymbols` | Another source for the symbol field. |
| `intervals` | `string[]` | `1m 3m 5m 15m 30m 1h 2h 4h 6h 12h 1d 3d 1w 1M` | The intervals in the interval menu. The user can add custom ones such as `7m`. |
| `layout` | `'1'`, `'2h'`, `'2v'`, `'3'`, `'4'`, `'6'`, `'8'` | `'1'` | How many charts, and where ([Show several charts in a grid](multi-chart.md)). |
| `link` | `{ symbol?, interval?, crosshair?, time? }` | all `true` | What the charts share. |
| `locale`, `digits` | `'en'`, `'fa'`, a registered name; `'native'`, `'latin'` | `'en'` | The language and the digits of the chrome ([Show the chrome in another language](locales.md)). |
| `theme` | `'dark'`, `'light'` | `'dark'` | For the chrome and the charts. |
| `customIndicators` | `{ name, title? }[]` | none | Indicators you made with `registerIndicator`, offered in the indicator dialog ([Add, change and remove indicators with the dialog](dialogs.md)). |
| `objectTree` | boolean | `false` | Open the object tree at first. |
| `persianChart` | boolean | `false` | Charts for Persian readers: `calendar: 'jalali'` and `priceAxis: 'left'` unless you give those options. The chart's own numbers stay in Latin digits. |
| `createChart` | `(container, options) => Chart` | `createChart` of `@nxai/tick` | Make the charts yourself, for example to give them an extra option or a test double. |

The `Terminal` it returns:

| Member | Meaning |
|---|---|
| `element` | The terminal's element, in `container`. It has the class `nxt-terminal`, a `theme` attribute (`dark` or `light`) and a `dir` attribute (`ltr` or `rtl`). |
| `charts` | The charts, in layout order. Use them as any chart: `terminal.charts[0].setType('renko', …)`. |
| `session` | What the elements share: the active chart, the armed tool, favourites, magnet, indicators the chrome added. `terminal.session.setTheme('light')`, `.on('toast', …)`. |
| `layout`, `topBar`, `toolbar` | The parts: the `Layout` of [Show several charts in a grid](multi-chart.md), the `<nxt-top-bar>` and the `<nxt-toolbar>` elements. |
| `setLocale(name, { digits })` | Changes the language of every element on the page. |
| `toggleObjectTree(open?)` | Shows or hides the object tree. |
| `destroy()` | Removes the terminal, destroys its charts, and stops its listeners (including the keyboard shortcuts on the page). |

A second example: live data from Binance, two charts, the interval menu cut down, and the object tree open:

<!-- example: examples/guides/terminal-live.tsx -->
```tsx
import { binance } from '@nxai/tick/feeds/binance';
import { mountTerminal } from '@nxai/tick-ui';

const feed = binance();
const terminal = mountTerminal(document.getElementById('app')!, {
  feed,                                   // data, and the symbol search of the top bar (feed.searchSymbols)
  symbol: 'BTCUSDT',
  interval: '1h',
  intervals: ['1m', '5m', '15m', '1h', '4h', '1d'], // the interval menu; custom ones can still be typed
  layout: '2h',                           // two charts side by side
  link: { symbol: true, interval: true, crosshair: true, time: false },
  objectTree: true,                       // open the object tree at first
  locale: 'en',
});

terminal.session.on('toast', (message) => console.log('the chrome says:', message));
window.addEventListener('beforeunload', () => terminal.destroy());
```

This one is also checked for API names only (`binance` is an export of `@nxai/tick/feeds/binance`; the file was run in the same scratch script, which made two charts with `feed`, `symbol: 'BTCUSDT'` and `interval: '1h'`). It needs network access to Binance's public market data.

## What the terminal does for you

- **Keyboard shortcuts** on the whole page: Alt+T for a trend line and more ([Use the keyboard](keyboard.md)).
- **The drawing properties bar** over the selected drawing: color, width, line style, text, the levels of the Fibonacci tools, lock, clone and delete. Only the properties the drawing has are shown. It loads with the first selection.
- **The object tree**: the drawings and indicators of the active chart, each with show or hide, lock and remove. A click on a drawing selects it; on an indicator, opens its settings.
- **Dialogs** for indicators and settings, in the terminal's element, so they take its colors and direction.
- **Toasts**: a short message at the bottom for things like a saved screenshot or an error the chart reports for an indicator. `session.on('toast', fn)` receives the same text.
- **The layout menu** of the top bar changes the grid at once, and the screenshot button saves one picture of all charts.
- **Settings it remembers**, in `localStorage` when there is one: the favourite tools (`nxt-ui-favourites`) and the custom intervals (`nxt-ui-intervals`). Nothing else is stored; save a layout yourself ([Save and load a layout](../20-chart/layouts-save-load.md)).

## Events

The terminal has no events of its own. Listen to a chart (`terminal.charts[0].on('range', …)`) or to the session (`terminal.session.on('change', (kind) => …)`; `kind` is `'drawings'`, `'selection'`, `'tool'`, `'indicators'`, `'symbol'`, `'interval'`, `'type'`, `'toggles'` or `'charts'`).

## Pitfalls

- **A container with no height.** The terminal fills its container; a `<div>` with no height gives a terminal of height 0. Give it `height: 100vh`, or a fixed height.
- **Calling `mountTerminal` outside a browser.** It needs a DOM and custom elements, so it cannot run in server rendering; call it in an effect or after the page has loaded.
- **Expecting the locale to set the calendar.** `locale: 'fa'` changes the chrome only; pass `calendar: 'jalali'` and `priceAxis: 'left'` too ([Show Persian dates, a left price axis and a Persian right-to-left screen](../20-chart/calendar-and-rtl.md)).
- **Forgetting `destroy()`.** A single-page app that mounts a terminal on a route must call it when the route goes away, or the page keeps the listeners and the charts.
- **A `data` array and a `feed` together.** `data` is used only when there is no feed.

## Related

- [Add the drawing toolbar to your own page](toolbar.md)
- [Add the top bar to your own page](top-bar.md)
- [Show several charts in a grid](multi-chart.md)
- [Use the keyboard](keyboard.md)
- [Change the colors of the chrome](theming.md)
- [Show the chrome in another language](locales.md)
