# Connect any REST + WebSocket API by URL templates

Describe an exchange's candle endpoint and stream with a URL template and a field mapping, and get a feed without writing an adapter.

## Example

<!-- example: examples/guides/rest-websocket.tsx -->
```tsx
import { createChart } from '@nxai/tick';
import { restWs } from '@nxai/tick/feeds/restws';

const feed = restWs({
  historyUrl: 'https://api.example.com/candles?symbol={symbol}&interval={interval}&to={to}&limit={limit}',
  streamUrl: 'wss://stream.example.com/{symbol}/{interval}',
  intervals: ['1m', '5m', '1h'],
  fields: { time: 't', open: 'o', high: 'h', low: 'l', close: 'c', volume: 'v' },
  rows: (body) => (body as { candles: unknown[] }).candles,
});
createChart(document.getElementById('chart')!, { feed, symbol: 'BTC-USD', interval: '5m' });
```

**This example is checked for API names only. It is not run:** `api.example.com` is not a real exchange. `historyUrl` and `streamUrl` are templates; `intervals` says what the API serves; `fields` says where each number is in a row; `rows` says where the list of rows is in the answer.

## Result

A chart of the last 1,000 five-minute BTC-USD candles that follows the stream. The run-offline page below shows exactly that, against made-up answers.

## Run it with no network

`restWs({ fetch, WebSocket })` takes the network functions as options. The stand-ins come from [Write an adapter for your own broker](write-an-adapter.md#test-it-with-no-network). This page also shows `message`, which turns one stream message into a bar.

<!-- example: examples/guides/rest-websocket.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { restWs } from '../../packages/tick/dist/feeds/restws.js';
  import { bars, fakeNetwork } from './fake-network.js';
  const NOW = Date.now(), FIVE = 300_000;
  const row = (b) => ({ t: b.time, o: b.open, h: b.high, l: b.low, c: b.close, v: b.volume });
  const { fetch, WebSocket } = fakeNetwork({
    http: (url) => ({ candles: bars(Number(/to=(\d+)/.exec(url)[1]), FIVE, Number(/limit=(\d+)/.exec(url)[1])).map(row) }),
    stream: () => [{ candle: { t: (Math.floor(NOW / FIVE) + 1) * FIVE, o: 103, h: 106, l: 102, c: 105, v: 40 } }],
  });
  const feed = restWs({
    historyUrl: 'https://api.example.com/candles?symbol={symbol}&interval={interval}&to={to}&limit={limit}',
    streamUrl: 'wss://stream.example.com/{symbol}/{interval}',
    message: ({ candle: k }) => ({ time: k.t, open: k.o, high: k.h, low: k.l, close: k.c, volume: k.v }),
    intervals: ['5m'], fields: { time: 't', open: 'o', high: 'h', low: 'l', close: 'c', volume: 'v' }, rows: (body) => body.candles,
    fetch, WebSocket,
  });
  createChart(document.getElementById('chart'), { feed, symbol: 'BTC-USD', interval: '5m' });
</script>
```

## Options

`restWs(options)`. Only `historyUrl` is required.

| Option | Type | Default | Meaning |
|---|---|---|---|
| `historyUrl` | string | none | The history URL. `{symbol}`, `{interval}`, `{from}`, `{to}` and `{limit}` are filled in and URL-encoded. |
| `streamUrl` | string | none | The WebSocket URL, with `{symbol}` and `{interval}`. Left out, live data is polled from `historyUrl`. |
| `subscribeMessage` | string | none | Text sent on every open of the stream, with `{symbol}` and `{interval}` filled in (not encoded). |
| `message` | `(message, request) => Bar \| Tick \| (Bar \| Tick)[] \| undefined` | the message is a row | Turns a parsed JSON message into data. Return `undefined` to ignore a message. |
| `rows` | `(body) => rows` | the body is the list | Picks the list of rows out of a history answer. |
| `fields` | `{ time, open, high, low, close, volume? }` | indexes 0 to 5 | Where each value is in a row: a number for rows that are arrays, a name for rows that are objects. |
| `timeUnit` | `'s'` or `'ms'` | `'ms'` | The unit of times in rows, and of `{from}` and `{to}`. |
| `intervals` | string[] | `['1m']` | The intervals the API serves, by the chart's names. |
| `intervalNames` | object | none | The API's name for an interval, when it differs: `{ '1h': '60' }`. Used for `{interval}`. |
| `maxLimit` | number | 1000 | The most rows one request returns. |
| `symbols` | `(symbol) => Partial<SymbolInfo> \| undefined` | any symbol, named as given | Describes a symbol, or returns `undefined` for one that does not exist. See [Describe a symbol](symbols.md). |
| `pollMs` | number | the interval, 5 to 60 seconds | How often live data is polled when there is no stream. |
| `fetch`, `WebSocket`, `timers`, `random` | | the globals | Stand-ins for tests. |

**What a request holds.** `{to}` is the time of the newest bar wanted, **inclusive**: just before the oldest bar the chart has, or now. `{from}` is `{to}` minus `limit` intervals plus one millisecond. `{limit}` is the number of bars wanted, at most `maxLimit`. An API that wants only an end time and a count needs `{to}` and `{limit}` and ignores `{from}`.

**The end of history.** If an answer holds fewer rows than `limit`, the adapter takes it as the end of history and the chart stops asking. Set `maxLimit` to the most the API returns, or a smaller cap on the API's side looks like the end of the data.

**The stream.** A message is parsed as JSON and goes to `message`; with no `message`, the whole message is read as one row with `fields`. A message that is not JSON, that `message` throws on, or that holds a value that is not a number is ignored. `message` may return a bar (`{ time, open, high, low, close, volume? }`) or a tick (`{ time, price, size? }`) or a list of them. A WebSocket that drops is opened again with delays of 1 second doubling to 30 seconds, and `subscribeMessage` is sent again on each open.

**No stream.** Without `streamUrl`, the adapter asks `historyUrl` for the newest two bars every `pollMs` and passes them on. A failed poll reports "reconnecting"; the next good one reports "live".

## Events

`feedState` and `error`, as in [Handle disconnects and stale data](reconnect.md).

## Pitfalls

- **Seconds.** An API that gives seconds needs `timeUnit: 's'`. Without it the chart is drawn in 1970.
- **A message that is not a bar.** `message` is called for every message, including heartbeats and subscription replies. Return `undefined` for them.
- **A stream bar whose time is not the bar's open.** Many streams send the time of the update, not of the candle's open. The chart needs the open time: round it down to the interval in `message`, or the bar is added as a new candle every time.
- **`{interval}` is the API's name.** Send `'5m'` to an API that wants `'5'` with `intervalNames: { '5m': '5' }`.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Connect a UDF-compatible server](udf.md)
- [Write an adapter for your own broker](write-an-adapter.md)
