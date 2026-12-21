# Write an adapter for your own broker

Make a feed for a broker that has a REST API for candles and a WebSocket for live ones, in about 60 lines.

## Example

<!-- example: examples/guides/write-an-adapter.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { acme } from './acme-adapter.js';
  import { fakeAcme } from './acme-fake.js';
  // With the real broker: acme({ apiKey: 'YOUR_KEY' }). The fake answers with no network.
  const feed = acme({ apiKey: 'demo', ...fakeAcme() });
  createChart(document.getElementById('chart'), { feed, symbol: 'EURUSD', interval: '5m' });
</script>
```

The page creates a chart from `acme(...)`, an adapter for **Acme, an imaginary broker**. The fake network next to it answers like Acme would, so the page runs with no account. With a real broker you would write `acme({ apiKey: 'YOUR_KEY' })` and nothing else changes. The rest of this guide is the adapter.

## Result

A chart of the last 500 five-minute EURUSD candles with five decimals, and a live candle that arrives over the socket.

## The broker

Acme's API, as the adapter assumes it:

| | |
|---|---|
| `GET /v1/instruments/EURUSD` | `{ symbol, display, digits, granularities: ['M1','M5','H1','D'], dayStartHour }` |
| `GET /v1/candles?symbol=&granularity=M5&count=&endTime=` | `{ candles: [{ ts, o, h, l, c, v }, ...], hasMore }`, oldest first. `ts` is the open time in **seconds**. `endTime` (seconds) is the newest candle wanted, included. At most 500 candles. |
| `GET /v1/instruments?query=` | `[{ symbol, display }]` |
| WebSocket | Send `{ op: 'subscribe', symbol, granularity }`. Messages `{ type: 'candle', symbol, ts, o, h, l, c, v }` carry the forming candle. Send `{ op: 'ping' }` every 20 seconds. |

## The adapter

The whole file is below. It is a function that returns an object with the four functions of [a feed](feed-interface.md). It takes `fetch` and `WebSocket` as options, which makes it testable.

<!-- example: examples/guides/acme-adapter.js -->
```js
// An adapter for Acme, an imaginary broker with a REST API for candles and a WebSocket for live ones.
// In your own project, import from '@nxai/tick/feeds/kit'. This path is the one inside a clone.
import { ReconnectingSocket, barOf, getJson } from '../../packages/tick/dist/feeds/kit.js';

const GRANULARITY = { '1m': 'M1', '5m': 'M5', '1h': 'H1', '1d': 'D' }; // chart name -> Acme name
const CHART_NAME = Object.fromEntries(Object.entries(GRANULARITY).map(([chart, acme]) => [acme, chart]));
const MOST = 500; // the most candles Acme returns for one request

export function acme({ apiKey, restUrl = 'https://api.acme-broker.example', streamUrl = 'wss://stream.acme-broker.example/v1', fetch = globalThis.fetch, WebSocket } = {}) {
  const headers = { authorization: `Bearer ${apiKey}` };
  // Acme times are seconds; the chart wants milliseconds. barOf returns undefined for a bad row.
  const candle = (c) => barOf(c.ts * 1000, c.o, c.h, c.l, c.c, c.v);

  return {
    // 1. What is this symbol? Its name, its decimals and which intervals Acme can serve.
    async resolveSymbol(symbol) {
      const info = await getJson(fetch, 'acme', `${restUrl}/v1/instruments/${encodeURIComponent(symbol)}`, { headers });
      return {
        name: info.symbol,
        description: info.display,
        pricePrecision: info.digits,
        baseIntervals: info.granularities.map((g) => CHART_NAME[g]).filter(Boolean),
        sessionStartSeconds: info.dayStartHour * 3600,
      };
    },

    // 2. Give me bars. Without `before`, the newest. With it, only bars that open before it.
    async getBars({ symbol, interval, before, limit, signal }) {
      let url = `${restUrl}/v1/candles?symbol=${encodeURIComponent(symbol)}&granularity=${GRANULARITY[interval]}&count=${Math.min(limit, MOST)}`;
      if (before !== undefined) url += `&endTime=${Math.floor((before - 1) / 1000)}`; // Acme's endTime includes the candle at that second
      const body = await getJson(fetch, 'acme', url, { headers, signal });
      return { bars: body.candles.map(candle).filter(Boolean), noMore: !body.hasMore };
    },

    // 3. Tell me about every new or changed bar. Return a function that stops it.
    subscribe({ symbol, interval }, onData, onState) {
      const socket = new ReconnectingSocket({
        url: streamUrl,
        WebSocket,
        keepAlive: { message: JSON.stringify({ op: 'ping' }), everyMs: 20_000 },
        onOpen: (open) => open.send(JSON.stringify({ op: 'subscribe', symbol, granularity: GRANULARITY[interval] })),
        onMessage(data) {
          let message;
          try { message = JSON.parse(String(data)); } catch { return; }
          if (message.type !== 'candle' || message.symbol !== symbol) return;
          const bar = candle(message);
          if (bar) onData(bar);
        },
        onState: (state) => onState?.(state === 'open' ? 'live' : 'reconnecting'),
      });
      return () => socket.close();
    },

    // 4. Optional: find symbols for a search box. The chart never calls it; you do.
    async searchSymbols(query) {
      const found = await getJson(fetch, 'acme', `${restUrl}/v1/instruments?query=${encodeURIComponent(query)}`, { headers });
      return found.map((entry) => ({ name: entry.symbol, description: entry.display, baseIntervals: [] }));
    },
  };
}
```

Go through the four functions:

**1. `resolveSymbol(symbol)`.** Ask the broker about the symbol and answer with a `SymbolInfo`: its `name`, a `description`, the decimals in `pricePrecision`, and `baseIntervals`, the list of intervals the broker can deliver, **in the chart's names** (`'5m'`, not `'M5'`). The chart uses that list to choose the interval to ask for ([the base interval](feed-interface.md#the-base-interval)). `sessionStartSeconds` says when the trading day starts. If the symbol does not exist, throw: the chart's `setSymbol` rejects with your message. More in [Describe a symbol](symbols.md).

**2. `getBars({ symbol, interval, before, limit, signal })`.** Answer with `{ bars, noMore }`. `interval` is one of your `baseIntervals`; map it to the broker's name. With no `before`, return the newest bars; with it, the newest bars that **open before** `before`. Acme's `endTime` includes the candle at that second, so the adapter sends `before - 1` millisecond, in seconds. `limit` is what the chart would like; the broker's cap (`MOST`) is lower, and a short answer is fine. Set `noMore` to `true` when the broker says there is nothing older. Pass `signal` to `fetch`. Convert times to **milliseconds**, and let `barOf` turn each row into a bar: it returns `undefined` for a row with a value that is not a number, which the adapter filters out.

**3. `subscribe({ symbol, interval }, onData, onState)`.** Open the stream, and return a function that closes it. Each time the broker sends the forming candle, call `onData(bar)` with the candle's **open** time. Report the connection through `onState`: `'live'` when it is open, `'reconnecting'` when it dropped. The adapter uses `ReconnectingSocket` from `@nxai/tick/feeds/kit`, which reconnects with delays of 1 second doubling to 30 seconds, replaces a connection that goes quiet, calls `onOpen` after every open (so the subscription is sent again), and sends the keep-alive. After a reconnect the chart fetches the bars that were missed through `getBars`; the adapter does not have to.

**4. `searchSymbols(query)`.** Optional. The chart never calls it. It is there for a search box in your page: `await feed.searchSymbols('EUR')`.

### What `@nxai/tick/feeds/kit` gives you

| Export | Is |
|---|---|
| `getJson(fetch, label, url, init?)` | `fetch` plus the parsing. An HTTP error or a body that is not JSON throws an error that names the URL and the server's message. |
| `barOf(time, open, high, low, close, volume)` | A bar, or `undefined` if one of the values is not a finite number. Numbers in strings are fine. |
| `ReconnectingSocket` | The WebSocket that reconnects. |
| `pollLive(timers, everyMs, newest, onData, onState?)` | Live data for a broker with no stream: calls `newest` every `everyMs`. |
| `FeedController` | The chart's driver, usable without a chart. |

## Test it with no network

Because the adapter takes `fetch` and `WebSocket`, a test or a page can pass stand-ins. These two files are the stand-ins that every offline page in this chapter uses. `fakeNetwork` makes a `fetch` that answers from a function and a `WebSocket` that opens and delivers messages; `bars` makes made-up candles.

<!-- example: examples/guides/fake-network.js -->
```js
// A stand-in for `fetch` and `WebSocket`, so that a page runs with no network.
// `http(url, init)` answers a request with a value that becomes JSON. `stream(url)` lists
// the messages a socket receives right after it opens.
export function fakeNetwork({ http, stream = () => [] }) {
  const fetch = async (url, init) => ({ ok: true, status: 200, text: async () => JSON.stringify(http(url, init)) });
  class WebSocket {
    readyState = 0;
    onopen = null;
    onmessage = null;
    onclose = null;
    onerror = null;
    constructor(url) {
      setTimeout(() => {
        this.readyState = 1;
        this.onopen?.({});
        for (const message of stream(url)) this.onmessage?.({ data: JSON.stringify(message) });
      }, 1);
    }
    send() {}
    close() { this.readyState = 3; }
  }
  return { fetch, WebSocket };
}

// Made-up market data: the newest `limit` bars of `stepMs` that open at or before `endMs`.
export function bars(endMs, stepMs, limit) {
  const last = Math.floor(endMs / stepMs) * stepMs;
  return Array.from({ length: limit }, (_, i) => {
    const time = last - (limit - 1 - i) * stepMs;
    const open = 100 + 10 * Math.sin(time / (stepMs * 40)), close = open + 3 * Math.sin(time / stepMs);
    return { time, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 1000 + (time / stepMs) % 500 };
  });
}
```

And the answers of the imaginary Acme:

<!-- example: examples/guides/acme-fake.js -->
```js
// Acme's answers, made up, so that acme-adapter.js can run with no network.
import { bars, fakeNetwork } from './fake-network.js';

const STEP = { M1: 60_000, M5: 300_000, H1: 3_600_000, D: 86_400_000 };

export function fakeAcme() {
  const now = Date.now();
  return fakeNetwork({
    http: (url) => {
      if (url.includes('/v1/instruments/')) {
        return { symbol: 'EURUSD', display: 'Euro / US dollar', digits: 5, granularities: ['M1', 'M5', 'H1', 'D'], dayStartHour: 17 };
      }
      const query = new URL(url).searchParams;
      const end = query.has('endTime') ? Number(query.get('endTime')) * 1000 : now;
      const list = bars(end, STEP[query.get('granularity')], Number(query.get('count')));
      return { hasMore: true, candles: list.map((b) => ({ ts: b.time / 1000, o: b.open, h: b.high, l: b.low, c: b.close, v: b.volume })) };
    },
    stream: () => [
      { type: 'candle', symbol: 'EURUSD', granularity: 'M5', ts: (Math.floor(now / 300_000) + 1) * 300, o: 103, h: 106, l: 102, c: 105, v: 40 },
    ],
  });
}
```

The kit also exports `FeedController`, the object the chart uses to drive a feed. It needs no browser, so a test can give it a feed and a `sink` that records what the chart would be told. This guide does not show it; its options are documented in `packages/tick/src/controller.ts`.

## Options

`acme(options)`, as written here:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `apiKey` | string | none | Sent as a bearer token. |
| `restUrl` | string | the broker's | REST host. |
| `streamUrl` | string | the broker's | WebSocket URL. |
| `fetch`, `WebSocket` | functions | the globals | Network functions to use instead. |

Give your own adapter the same options, so that it can be tested and pointed at a staging server.

## Events

The chart reports `feedState` and `error` for any feed, as in [Handle disconnects and stale data](reconnect.md). The adapter does not emit events. It calls `onData` and `onState`.

## Pitfalls

- **Seconds.** The most common mistake. Check the first bar: its `time` should have 13 digits.
- **The open time, not the update time.** A stream message often carries the time of the update. The chart needs the open time of the candle: it is how an update replaces the forming candle instead of adding a new one.
- **`getBars` ignoring `before`.** The chart then loads the same bars again and again. A test that calls `getBars` with `before` set to the time of the oldest bar must get older bars, or `noMore: true`.
- **Returning `noMore: true` early.** A short answer does not mean the end: the broker's cap may be lower than `limit`. Say `noMore` only when the broker does.
- **Sending a base interval the broker lacks.** `baseIntervals` is a promise. If it lists `'1m'`, `getBars` and `subscribe` must work with `'1m'`.
- **Throwing from `subscribe`.** Return the stop function even when the connection fails. Report the failure with `onState('reconnecting')`.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Connect any REST + WebSocket API by URL templates](rest-websocket.md)
- [Describe a symbol: tick size, session, timezone](symbols.md)
- [Handle disconnects and stale data](reconnect.md)
