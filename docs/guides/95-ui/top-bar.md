# Add the top bar to your own page

`<nxt-top-bar>`: symbol search, interval, chart type, indicators, undo and redo, layout, object tree, settings, screenshot and full screen, for a chart you made yourself.

## Example

<!-- example: examples/guides/top-bar.tsx -->
```tsx
import { binance } from '@nxai/tick/feeds/binance';
import { createChart } from '@nxai/tick';
import { Session } from '@nxai/tick-ui';

const feed = binance();
const chart = createChart(document.getElementById('chart')!, { feed, symbol: 'BTCUSDT', interval: '1h' });
const session = new Session([], { theme: 'dark' });
session.add(chart, { symbol: 'BTCUSDT', interval: '1h' });   // what the symbol field and interval button show
const bar = document.createElement('nxt-top-bar');
// search: results with a name and maybe a description; layouts [] hides the layout menu (one chart)
Object.assign(bar, { session, search: (q: string) => feed.searchSymbols!(q), intervals: ['1m', '15m', '1h', '4h', '1d'], layouts: [] });
bar.addEventListener('nxt-action', (event) => {
  if ((event as CustomEvent).detail.action === 'screenshot') (event.preventDefault(), chart.screenshot().then((b) => console.log(b.size)));
});
document.getElementById('top')!.append(bar);
```

**This example is checked for API names only.** The checker confirms that `createChart` is an export of `@nxai/tick` and that `chart.screenshot` is a method of a chart; it does not check the `@nxai/tick-ui` import, the `@nxai/tick/feeds/binance` import or the element. I ran the file in a scratch script (not part of the checker) against a stand-in DOM and a recording chart: it made the bar and set its properties without error. It was not looked at in a browser, and live data needs network access to Binance.

The page needs `<div id="top"></div>` above `<div id="chart" style="height: 400px"></div>`.

## Result

A bar with, from the start side: a symbol field showing `BTCUSDT`, a button with the interval (`1h`), a chart-type button, **Indicators**, undo and redo; then, at the end: layout (hidden here), object tree, settings, screenshot and full screen. Typing in the symbol field searches through the feed; the screenshot button hands the picture to the page, which logs its size.

## Options

| Property | Type | Default | Meaning |
|---|---|---|---|
| `bar.session` | `Session` | none | What the bar works on. Needed; or set `bar.chart = chart` and the bar makes its own. |
| `bar.search` | `(query) => Promise<{ name, description? }[]>` | none | Finds symbols. Left out, the field takes what is typed and `Enter` sets it. A feed's `searchSymbols` fits as it is. |
| `bar.intervals` | `string[]` | `1m 3m 5m 15m 30m 1h 2h 4h 6h 12h 1d 3d 1w 1M` | The intervals in the menu. A user can add one (`7m`, `2h`); it is kept in `localStorage` as `nxt-ui-intervals`. |
| `bar.layouts` | `string[]` | `['1', '2h', '2v', '3', '4', '6', '8']` | The layouts in the layout menu. `[]` hides the button. |

**What each button does by default.**

| Part | Does |
|---|---|
| Symbol field | Searches as you type (after 150 ms, at most 30 results), arrows choose, `Enter` takes it. Calls `session.setSymbol`, which sets the symbol on the active chart, or on all linked charts. |
| Interval | Opens a menu by unit (seconds, minutes, hours, days, weeks, months) with the current one checked, and a field for a custom interval. Calls `session.setInterval`. |
| Chart type | Opens a menu of the 14 types. Renko, Kagi, Line Break and Point & Figure end in `…` and open a small form for their options (box, ATR length, reversal, lines…); a value the chart refuses shows its message in the form and changes nothing. Point & Figure starts with a box of half a percent of the last close. |
| Indicators | Opens the indicator dialog ([Add, change and remove indicators with the dialog](dialogs.md)). |
| Undo, redo | `session.undo()` and `redo()` on the active chart. |
| Layout | Calls `session.relayout(name)`. See the pitfall below. |
| Object tree | Does nothing by itself: `mountTerminal` opens the tree; on your page, handle the action. The button looks pressed while the bar has the attribute `objects-open`. |
| Settings | Opens the settings dialog. |
| Screenshot | Takes `session.shoot()` (the layout's picture of all charts) or the active chart's `screenshot()`, downloads it as a PNG named after the symbol, and shows a toast. |
| Full screen | Asks the browser for full screen on the terminal's element, or on the whole page when the bar is not in a terminal. |

**Take over a button.** Before it does anything, a button fires a cancelable `nxt-action` event on the bar (it bubbles and crosses the shadow root). `event.detail` is `{ action, value }`. Call `event.preventDefault()` and the bar does nothing more; the page does it.

| `action` | `value` | When |
|---|---|---|
| `'symbol'` | the symbol | A symbol was chosen. |
| `'interval'` | the interval, such as `'15m'` | An interval was chosen or added. |
| `'layout'` | the layout name | A layout was chosen. |
| `'indicators'`, `'settings'`, `'objects'`, `'screenshot'`, `'fullscreen'` | none | The button was pressed. |

The chart-type menu, undo and redo call the session directly and send no event.

`bar.refresh()` brings the selectors up to date with the active chart; the bar does that by itself when the session changes.

## Events

`nxt-action`, above. Nothing else; listen to the chart and to `session.on('change')` for the results.

## Pitfalls

- **A session that does not know the symbol.** A session asks each chart for `chart.symbol()` and `chart.interval()`. A chart of static data has no symbol, so the field stays empty: give it with `new Session(chart, { symbol, interval })` or `session.add(chart, { symbol, interval })`, as the example does.
- **The symbol field with static data.** `chart.setSymbol` needs a feed. With `setData` the field does nothing useful, and the bar shows an error toast: `Error: setSymbol needs a feed: pass one to createChart or setFeed`. Use a feed, or cancel the `symbol` action and handle it yourself.
- **The layout menu on your own page.** `mountLayout` sets `session.relayout` to its own `setLayout`, so a top bar of the same session changes the grid. Without a layout of the session (a single chart of your own), the layout buttons do nothing: set `bar.layouts = []` to hide them.
- **The object tree button on your own page.** Unless a listener cancels the `objects` action, it shows or hides every `<nxt-object-tree>` on the page whose `session` is the bar's ([Add, change and remove indicators with the dialog](dialogs.md)). With no such element it does nothing more than fire the event.
- **Intervals the data cannot make.** With static data, an interval the bars cannot be combined into is refused with a toast. With a feed, the feed's base intervals decide ([Switch and resample timeframes](../10-data/timeframes.md)).
- **Dialogs and the page's styles.** Dialogs open in the page's body unless `session.root` is set; give them the same CSS custom properties as the bar ([Change the colors of the chrome](theming.md)).

## Related

- [Add the drawing toolbar to your own page](toolbar.md)
- [Show the whole terminal in one call](terminal.md)
- [Add, change and remove indicators with the dialog](dialogs.md)
- [Show several charts in a grid](multi-chart.md)
- [Understand the four feed functions](../10-data/feed-interface.md)
