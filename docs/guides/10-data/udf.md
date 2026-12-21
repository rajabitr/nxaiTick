# Connect a UDF-compatible server

Show candles from any server that speaks the UDF HTTP protocol (`/config`, `/symbols`, `/history` and `/search`).

## Example

<!-- example: examples/guides/udf.tsx -->
```tsx
import { createChart } from '@nxai/tick';
import { udf } from '@nxai/tick/feeds/udf';

createChart(document.getElementById('chart')!, {
  feed: udf({ baseUrl: 'https://udf.example.com' }),
  symbol: 'AAPL',
  interval: '1d',
});
```

**This example is checked for API names only. It is not run**, because it needs a server. Replace the URL with your own server's base URL: the adapter adds `/config`, `/symbols`, `/history` and `/search` to it.

## Result

A chart of the symbol's last 1,000 daily candles. Live data is polled, so the last candle changes every few seconds, not on every trade.

## Run it with no network

`udf({ baseUrl, fetch })` takes `fetch` as an option, so the adapter can run against made-up answers. This page answers the four endpoints with generated data, from the stand-ins in [Write an adapter for your own broker](write-an-adapter.md#test-it-with-no-network). It sets `pollMs` very high, because an offline page has nothing to poll.

<!-- example: examples/guides/udf.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { udf } from '../../packages/tick/dist/feeds/udf.js';
  import { bars, fakeNetwork } from './fake-network.js';
  const HOUR = 3_600_000;
  const { fetch } = fakeNetwork({
    http: (url) => {
      if (url.includes('/config')) return { supported_resolutions: ['60', 'D'] };
      if (url.includes('/symbols')) return { name: 'AAPL', ticker: 'AAPL', description: 'Apple Inc.', pricescale: 100, supported_resolutions: ['60'] };
      const to = Number(/to=(\d+)/.exec(url)[1]) * 1000, count = Number(/countback=(\d+)/.exec(url)[1]);
      const list = bars(to, HOUR, count);
      return { s: 'ok', t: list.map((b) => b.time / 1000), o: list.map((b) => b.open), h: list.map((b) => b.high), l: list.map((b) => b.low), c: list.map((b) => b.close), v: list.map((b) => b.volume) };
    },
  });
  // pollMs: this offline page has no live data to poll for.
  createChart(document.getElementById('chart'), { feed: udf({ baseUrl: 'https://udf.example.com', fetch, pollMs: 600_000 }), symbol: 'AAPL', interval: '1h' });
</script>
```

## Options

`udf(options)`. `baseUrl` is required.

| Option | Type | Default | Meaning |
|---|---|---|---|
| `baseUrl` | string | none | The server's base URL. A trailing `/` is removed. |
| `pollMs` | number | the interval, 5 to 60 seconds | How often live data is polled. UDF has no stream. |
| `fetch`, `timers` | | the globals | Stand-ins for tests. |

**What the adapter calls**

| Call | For |
|---|---|
| `GET /config` | The server's default `supported_resolutions`. Read once. |
| `GET /symbols?symbol=X` | The symbol: `name` or `ticker`, `description`, `pricescale`, `timezone`, `supported_resolutions`. |
| `GET /history?symbol=X&resolution=R&from=F&to=T&countback=N` | Bars. `from` and `to` are in seconds. The adapter reads the answer's `s`, `t`, `o`, `h`, `l`, `c` and `v` lists. |
| `GET /search?query=Q&limit=50` | `feed.searchSymbols(Q)`. The chart does not call it. |

**Resolutions.** A UDF resolution is minutes as a number (`'15'`, `'240'`), seconds with `S`, and days, weeks and months with `D`, `W` and `M`. The adapter turns them into the chart's names (`'15'` is `'15m'`, `'60'` is `'1h'`, `'D'` and `'1D'` are `'1d'`) and back (`toUdfResolution`, `fromUdfResolution` are exported). A resolution the chart cannot name is skipped. The symbol's own `supported_resolutions` are used first, then the server's, then `['1D']`.

**Decimals.** `pricescale` of 100 gives 2 decimals, 100000 gives 5. A `pricescale` that is not a power of ten leaves the choice to the chart.

**History.** The adapter asks for a window of `countback` bars ending just before the oldest bar the chart has, or at the present. A `no_data` answer with a `nextTime` is asked again once, ending at `nextTime`; a `no_data` answer without one ends the history. An answer with status `error` fails with the server's `errmsg`. The adapter never says the history ended for any other reason, so the chart keeps asking until the server says `no_data`.

## Events

`feedState` and `error`, as in [Handle disconnects and stale data](reconnect.md). A poll that fails reports "reconnecting"; the next good one reports "live" and the chart fills the gap.

## Pitfalls

- **Slow live updates.** UDF polls: the chart is no fresher than `pollMs`. Lowering it below a few seconds makes many requests. If the server has a WebSocket, use [restWs](rest-websocket.md) or [write an adapter](write-an-adapter.md).
- **A server that returns bars outside the window.** The adapter drops bars that open at or after `before`. It does not drop bars before `from`.
- **`timezone` in the symbol.** It is read and kept, but the chart does not use it. The chart's time zone is the `timeZone` option. See [Describe a symbol](symbols.md).

## Related

- [Connect any REST + WebSocket API by URL templates](rest-websocket.md)
- [Understand the four feed functions](feed-interface.md)
- [Describe a symbol: tick size, session, timezone](symbols.md)
