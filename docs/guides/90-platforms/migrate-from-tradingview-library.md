# Move from the TradingView charting library

Map the parts of a typical integration of TradingView's charting library to nxaiTick, and keep your existing datafeed while you move.

## Example

<!-- example: examples/guides/migrate-from-tradingview.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { fromCallbackDatafeed } from './migrate-adapter.js';
  import { oldDatafeed } from './migrate-old-datafeed.js';
  // The datafeed object you already have, unchanged, behind a small adapter.
  const feed = fromCallbackDatafeed(oldDatafeed, { resolutions: { '1h': '60', '1d': '1D' } });
  const chart = createChart(document.getElementById('chart'), { feed, symbol: 'DEMO', interval: '1h' });
  chart.on('error', (error) => console.error(error));
</script>
```

The page wraps a datafeed written in the callback style (`resolveSymbol`, `getBars`, `subscribeBars`, `unsubscribeBars`) in a nxaiTick feed and charts it. `migrate-old-datafeed.js` is a made-up stand-in for your datafeed: it serves 2,000 hourly bars from memory, and like many datafeeds it answers a range with at least `countBack` bars before the range's end.

## Result

A chart of 1,000 hourly candles of `DEMO`, the newest 1,000 of the stand-in's 2,000. Scrolling to the left asks the old datafeed for the older ones.

## The adapter

<!-- example: examples/guides/migrate-adapter.js -->
```js
// Wraps a callback-style datafeed (resolveSymbol, getBars, subscribeBars, unsubscribeBars) in the
// four functions of a nxaiTick feed. `resolutions` maps each chart interval you serve to the
// resolution string your datafeed understands.
// In your own project, import from '@nxai/tick'. This path is the one inside a clone.
import { intervalMs, parseInterval } from '../../packages/tick/dist/index.js';

export function fromCallbackDatafeed(old, { resolutions }) {
  const symbols = new Map();
  const info = (symbol) => {
    if (!symbols.has(symbol)) {
      symbols.set(symbol, new Promise((resolve, reject) => old.resolveSymbol(symbol, resolve, (reason) => reject(new Error(String(reason))))));
    }
    return symbols.get(symbol);
  };
  let nextId = 1;

  return {
    async resolveSymbol(symbol) {
      const found = await info(symbol);
      return {
        name: found.name,
        description: found.description,
        // A price scale of 100 means two decimals.
        pricePrecision: Math.round(Math.log10(found.pricescale ?? 100)),
        baseIntervals: Object.keys(resolutions),
      };
    },

    // The chart asks for `limit` bars before a time; the old call takes a range in seconds.
    async getBars({ symbol, interval: name, before, limit }) {
      const found = await info(symbol);
      const step = intervalMs(parseInterval(name));
      const to = Math.floor((before ?? Date.now() + step) / 1000);
      const from = to - Math.ceil((limit * step) / 1000);
      const period = { from, to, countBack: limit, firstDataRequest: before === undefined };
      return new Promise((resolve, reject) =>
        old.getBars(
          found,
          resolutions[name],
          period,
          (bars, meta) => resolve({ bars: bars.slice(-limit), noMore: Boolean(meta?.noData) && bars.length === 0 }),
          (reason) => reject(new Error(String(reason))),
        ),
      );
    },

    // Each update of the current bar goes to the chart as it is: bars there are in milliseconds too.
    subscribe({ symbol, interval: name }, onData) {
      const id = `nxaitick-${nextId++}`;
      let state = 'starting';
      info(symbol).then((found) => {
        if (state !== 'starting') return;
        state = 'on';
        old.subscribeBars(found, resolutions[name], (bar) => onData(bar), id, () => {});
      });
      return () => {
        if (state === 'on') old.unsubscribeBars(id);
        state = 'off';
      };
    },
  };
}
```

The stand-in datafeed of the page:

<!-- example: examples/guides/migrate-old-datafeed.js -->
```js
// A made-up datafeed in the callback style, standing in for the one your application has. It
// serves 2,000 hourly bars of an imaginary symbol, up to 10 January 2026, from memory, and has
// no live data.
const HOUR = 3_600_000;
const END = Date.UTC(2026, 0, 10);
const series = Array.from({ length: 2000 }, (_, i) => {
  const open = 50 + 10 * Math.sin(i / 60) + 2 * Math.sin(i / 7);
  const close = 50 + 10 * Math.sin((i + 1) / 60) + 2 * Math.sin((i + 1) / 7);
  return { time: END - (2000 - i) * HOUR, open, high: Math.max(open, close) + 0.4, low: Math.min(open, close) - 0.4, close, volume: 100 + (i % 50) };
});

export const oldDatafeed = {
  resolveSymbol(name, onResolved) {
    setTimeout(() => onResolved({ name, description: 'An imaginary symbol', pricescale: 100, timezone: 'Etc/UTC' }), 0);
  },
  // The bars of the range, or at least the `countBack` bars before its end.
  getBars(symbolInfo, resolution, { from, to, countBack }, onResult) {
    const before = series.filter((bar) => bar.time < to * 1000);
    const inRange = before.filter((bar) => bar.time >= from * 1000);
    const bars = inRange.length >= countBack ? inRange : before.slice(-countBack);
    setTimeout(() => onResult(bars, { noData: bars.length === 0 }), 0);
  },
  subscribeBars() {},
  unsubscribeBars() {},
};
```

The adapter is a bridge for the move, not the end state. A feed written for nxaiTick is shorter: the chart asks by count, so there is no range to compute, and a feed may send trades instead of bars, because the core builds the candles. See [Write an adapter for your own broker](../10-data/write-an-adapter.md).

## Concepts side by side

| In a typical library integration | In nxaiTick |
|---|---|
| A widget constructed with a container, a symbol, an interval, a datafeed and options; the library's files served from a folder you name | `createChart(container, { feed, symbol, interval, theme, timeZone })`, or `<NxaiChart>` in React. One JavaScript package and `nxt.wasm`, found beside `index.js` or given as `wasm`. No iframe: the chart is elements in your page, styled by your CSS. |
| Waiting for the chart-ready callback before calling the chart | Not needed: calls made before the core is ready are queued and applied in order. `chart.ready` (or `onReady` in React) says when the first frame is painted. |
| Resolution strings such as `'60'` or `'1D'` | Interval names: `'1h'`, `'1d'`, `'15m'`, `'1w'`, `'1M'`. |
| The datafeed's configuration call (supported resolutions, exchanges) | Nothing global. Each symbol says which intervals it can deliver (`baseIntervals`); the chart builds the others from them. |
| `resolveSymbol(name, onResolved, onError)` with a price scale | `resolveSymbol(symbol)` returns a promise of `{ name, pricePrecision, baseIntervals, … }`. A price scale of 100 is `pricePrecision: 2`. |
| `getBars(symbolInfo, resolution, period, onResult, onError)` with a time range in seconds | `getBars({ symbol, interval, before, limit, signal })` returns a promise of `{ bars, noMore }`: the most recent `limit` bars before `before`, times in milliseconds. `signal` aborts a request the chart no longer needs. |
| `subscribeBars` and `unsubscribeBars` with a subscriber id | `subscribe(request, onData, onState)` returns the function that stops it. `onData` takes bars or single trades; `onState` reports reconnects. |
| Symbol search in the datafeed | `searchSymbols(query)`, optional. |
| Changing the symbol or the resolution of the active chart | `chart.setSymbol('ETHUSDT')`, `chart.setInterval('4h')`, or `chart.setFeed(feed, { symbol, interval })` for both at once. In React, change the props. |
| Creating a single-point or multi-point shape from code, with points in seconds and style overrides | `chart.drawings.add(tool, anchors, style)`, anchors `{ time, price }` with time in milliseconds. It returns a handle with `update`, `remove`, `lock`, `hide`, `select`. Tool names are generic, such as `trend_line`, `horizontal_line`, `fib_retracement`. |
| Looking up, removing and listing shapes by id | `chart.drawings.get(id)`, `chart.drawings.remove(id)`, the `drawing:created`, `drawing:changed` and `drawing:removed` events. |
| Saving and loading the chart's state as JSON | `chart.saveLayout()` and `chart.loadLayout(json)` save and restore the type, theme, panes, indicators, drawings and the rest ([Save and load a layout](../20-chart/layouts-save-load.md)). `chart.drawings.export()` and `import(json)` do the drawings alone. |
| Adding a study by name with inputs | `chart.addIndicator('rsi', { length: 14 })`; its handle has `set`, `style` and `remove`. Your own indicator in JavaScript: `registerIndicator`. |
| Order and position lines with drag and cancel callbacks | `chart.trading.setOrder(…)` and `setPosition(…)`, with the `order:moving`, `order:drag`, `order:cancel`, `position:moving`, `position:drag` and `position:close` events. |
| Marks of trades on the bars | `chart.trading.setTrades(trades)`. |
| Subscribing to crosshair moves and visible-range changes | `chart.on('crosshair', …)` and `chart.on('range', …)`. `chart.fit()` shows the whole series. |
| Theme and color overrides | `chart.setTheme('light')` and `chart.setStyle({ up, down, background, … })`. |

## Steps

1. Put the adapter above in front of your datafeed and replace the widget with `createChart` (or `<NxaiChart>`). The chart should show the same bars.
2. Move each shape your code creates to `chart.drawings.add`. Convert times from seconds to milliseconds.
3. Move studies to `addIndicator`, and order and position lines to `chart.trading`.
4. Replace the saved chart state with `drawings.export()` plus your own record of indicators and settings.
5. When everything works, write a nxaiTick feed directly and drop the adapter.

## Pitfalls

- Times: the library's bars are in milliseconds, but its ranges and shape points are in seconds. nxaiTick uses milliseconds everywhere.
- The chart asks for bars by count. If your server can only answer by range, compute the range from the interval, as the adapter does, and expect to return fewer bars at weekends and holidays.
- Saved layouts of the library cannot be imported. Re-create the drawings once with `drawings.add` and save them with `drawings.export()`.

## Related

- [Understand the four feed functions](../10-data/feed-interface.md)
- [Write an adapter for your own broker](../10-data/write-an-adapter.md)
- [Store and restore drawings](../40-drawings/save-load.md)
- [Show and drag order and position lines](../70-trading/order-lines.md)
- [Mount a chart in React](../00-start/first-chart-react.md)
