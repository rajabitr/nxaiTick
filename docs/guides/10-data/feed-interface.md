# Understand the four feed functions

A feed is a plain object with four functions. Give one to `createChart`, and the chart loads history, pages older bars as the user scrolls, follows live data, and reports what the feed is doing.

## Example

<!-- example: examples/guides/feed-interface.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  const feed = {
    resolveSymbol: async (name) => ({ name, baseIntervals: ['1m'], pricePrecision: 2 }),
    getBars: async ({ limit }) => ({ noMore: true, bars: Array.from({ length: Math.min(limit, 300) }, (_, i) => {
      const open = 100 + 10 * Math.sin(i / 20), close = open + 3 * Math.sin(i * 1.7);
      return { time: Date.UTC(2026, 0, 1) + i * 60_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close };
    }) }),
    subscribe: (request, onData, onState) => { onState('ended'); return () => {}; },
  };
  createChart(document.getElementById('chart'), { feed, symbol: 'DEMO', interval: '1m' });
</script>
```

This feed has no network: `getBars` makes 300 one-minute bars, and `subscribe` says at once that there is no live data. Every built-in adapter ([Binance](binance.md), [Hyperliquid](hyperliquid.md), [any REST and WebSocket API](rest-websocket.md), [UDF](udf.md), [a CSV file](csv-file.md)) is an object of this shape, and so is the one you write ([Write an adapter for your own broker](write-an-adapter.md)).

## Result

A dark chart with 300 one-minute candles. The price labels have two decimals. The word "Ended" shows at the top right, because the feed said it has no live data.

## The four functions

A feed never builds a candle and never decides when to load. The chart does both. The feed answers questions and passes on what the exchange sends.

| Function | The chart calls it | It returns |
|---|---|---|
| `resolveSymbol(symbol)` | Each time a symbol or an interval is loaded. | A promise of the symbol's description: name, decimals, and the intervals the feed can deliver (`baseIntervals`). See [Describe a symbol](symbols.md). |
| `getBars({ symbol, interval, before?, limit, signal? })` | For the first page of history, for older pages while the user scrolls back, and to fill a gap after a reconnect. | A promise of `{ bars, noMore }`. `bars` open before `before` (the newest bars when `before` is left out), in increasing time, at most `limit` of them; fewer is fine. `noMore` is `true` when nothing older exists. See [Load older history as the user scrolls](history-paging.md). |
| `subscribe({ symbol, interval }, onData, onState?)` | Right after `resolveSymbol`, before the history arrives. | A function that stops the subscription. Call `onData(bar)` for each new or changed bar, or `onData(tick)` for each trade ([Feed raw ticks](ticks-to-candles.md)). Call `onState('live' \| 'reconnecting' \| 'ended')` when the connection changes ([Handle disconnects](reconnect.md)). |
| `searchSymbols(query)` (optional) | Never. It is there for your own search box. | A promise of a list of symbol descriptions. |

A bar is `{ time, open, high, low, close, volume? }`. `time` is the time the bar **opens**, in **milliseconds** since the Unix epoch. A tick is `{ time, price, size? }`, also in milliseconds.

`getBars` receives an `AbortSignal`. Pass it to `fetch`, and the chart can cancel a request it no longer wants (the user switched symbol). If `getBars` throws or rejects, the chart tries the request up to three times, about 1 second and then 2 seconds apart, before it gives up. `resolveSymbol` is not tried again.

`createChart` checks that the object has `resolveSymbol`, `getBars` and `subscribe`, and throws if one is missing.

## Options

**In `createChart(container, options)`**

| Option | Type | Default | Meaning |
|---|---|---|---|
| `feed` | `DataFeed` | none | The source of data. |
| `symbol` | string | none | The instrument to load. With `feed` and `symbol` the chart starts loading at once. With a feed but no symbol, nothing loads until you call `setSymbol`. |
| `interval` | string | `'1m'` | The interval to show. |
| `timeZone` | string | `'UTC'` | `'UTC'`, `'local'` or an IANA name. See [Switch and resample timeframes](timeframes.md). |
| `wasm` | bytes, URL, `Response` or a promise | `nxt.wasm` next to `index.js` | Where the core is. Usually left out. |

**On the chart**

| Call | Does |
|---|---|
| `chart.setSymbol('ETHUSDT')` | Loads another symbol from the same feed at the same interval. Returns a promise that resolves when the first page is on screen. |
| `chart.setInterval('4h')` | Shows another interval. With a feed it loads again; see [Switch and resample timeframes](timeframes.md). Also returns a promise. |
| `chart.setFeed(feed, { symbol, interval? })` | Replaces the feed. |
| `chart.setTimeZone('America/New_York')` | Changes the time zone. |
| `chart.setData(bars)` | Shows fixed data and **stops the feed**. A chart is driven by a feed or by `setData`, not both. |
| `chart.destroy()` | Stops the feed too. |
| `chart.ready` | A promise that resolves after the core has loaded and the first frame is painted. |

`createChart` is synchronous and returns the chart at once. The core loads in the background, and every call you make before it is ready is queued and applied in order. You do not `await` the chart. The promises from `setSymbol` and `setInterval` reject if the feed fails; the failure also goes to the `error` event.

## The base interval

The feed delivers bars of one interval, the **base interval**, and the chart builds the interval on screen from them. The rule:

- If the feed lists the interval you asked for in `baseIntervals`, that is the base interval.
- Otherwise it is the **largest** listed interval that divides the one you asked for. Asking for `'45m'` from a feed that lists `'1m'`, `'5m'`, `'15m'` and `'1h'` gets `'15m'` bars, and the chart combines three of them into each candle.
- If no listed interval divides it, loading fails with `nxaiTick: BTC has no interval that 45m can be built from (the feed lists ...)`.

The largest divisor keeps the first request small. `getBars` and `subscribe` always get the base interval's name in `interval`, never the one on screen. [Switch and resample timeframes](timeframes.md) has the details.

## Events

```js
const stop = chart.on('feedState', (state) => console.log(state)); // call stop() to stop listening
```

| Event | Value | When |
|---|---|---|
| `feedState` | `'live'`, `'stale'`, `'reconnecting'` or `'ended'` | The feed's state changed. It fires once the history is shown, then at each change. See [Handle disconnects and stale data](reconnect.md). |
| `error` | `Error` | A request failed: the first load, a page of history or a gap fill. The promise of `setSymbol` or `setInterval` rejects too. With no handler, the error goes to `console.error`. |
| `range` | `{ from, to, firstIndex, lastIndex }` | The visible range changed. |

## Pitfalls

- **Seconds instead of milliseconds.** An exchange that gives times in seconds needs `time * 1000` in your adapter. `setData` warns in the console about times that look like seconds. A feed gets no warning: the chart is drawn in January 1970.
- **`getBars` ignoring `before`.** Returning the newest bars every time makes the chart ask again and again. Return only bars that open before `before`, and set `noMore: true` when there are none.
- **Bars in the wrong order.** Return them oldest first. The chart sorts them if you do not, and keeps the last of two bars with the same time. It drops a bar that has a value that is not a finite number.
- **Calling `setData` on a chart that has a feed.** It stops the feed. Use `setSymbol` or `setFeed` to change what the feed shows.
- **A feed that throws in `subscribe`.** Return the stop function, and report trouble through `onState`, not by throwing.

## Related

- [Connect Binance](binance.md)
- [Write an adapter for your own broker](write-an-adapter.md)
- [Load older history as the user scrolls](history-paging.md)
- [Handle disconnects and stale data](reconnect.md)
- [Show candles from an array](../00-start/static-data.md)
