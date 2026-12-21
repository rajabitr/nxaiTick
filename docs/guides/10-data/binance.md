# Connect Binance

Show Binance spot or USD-M futures candles, with history as you scroll back and live updates, using public endpoints and no API key.

## Example

<!-- example: examples/guides/binance.tsx -->
```tsx
import { createChart } from '@nxai/tick';
import { binance } from '@nxai/tick/feeds/binance';

const chart = createChart(document.getElementById('chart')!, {
  feed: binance(),
  symbol: 'BTCUSDT',
  interval: '15m',
});
chart.on('feedState', (state) => console.log('Binance feed:', state));
```

**This example is checked for API names only. It is not run**, because it needs the network. It is [Mount a chart in a plain HTML page](../00-start/first-chart-html.md) with a feed: put a `<div id="chart" style="height: 400px">` on the page. The adapter is imported from `@nxai/tick/feeds/binance`, so a chart that does not use it never downloads it.

## Result

A chart of the last 1,000 fifteen-minute BTCUSDT candles with volume. Drag to the left and older candles load. The newest candle moves with the market. If the connection drops, the word "Reconnecting" shows at the top right, and the chart fills the gap when it is back.

## Run it with no network

The same adapter runs against made-up answers in this page, so that it can be tested. `binance({ fetch, WebSocket })` takes the two network functions as options (every built-in adapter does). The page passes stand-ins from [Write an adapter for your own broker](write-an-adapter.md#test-it-with-no-network), which answer `exchangeInfo`, `klines` and the kline stream.

<!-- example: examples/guides/binance.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { binance } from '../../packages/tick/dist/feeds/binance.js';
  import { bars, fakeNetwork } from './fake-network.js';
  const NOW = Date.UTC(2026, 5, 1);
  const row = (b) => [b.time, b.open, b.high, b.low, b.close, b.volume].map(String);
  const { fetch, WebSocket } = fakeNetwork({
    http: (url) => {
      if (url.includes('/exchangeInfo')) return { symbols: [{ symbol: 'BTCUSDT', baseAsset: 'BTC', quoteAsset: 'USDT', filters: [{ filterType: 'PRICE_FILTER', tickSize: '0.01000000' }] }] };
      const limit = Number(/limit=(\d+)/.exec(url)[1]), end = /endTime=(\d+)/.exec(url)?.[1];
      return bars(end ? Number(end) : NOW, 900_000, limit).map(row);
    },
    stream: () => [{ e: 'kline', k: { t: NOW + 900_000, o: '103', h: '106', l: '102', c: '105', v: '40' } }],
  });
  const chart = createChart(document.getElementById('chart'), { feed: binance({ fetch, WebSocket }), symbol: 'BTCUSDT', interval: '15m' });
</script>
```

## Options

`binance(options?)`:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `market` | `'spot'` or `'usdm'` | `'spot'` | Spot, or the USD-M futures. Anything else throws. |
| `restUrl` | string | spot `https://data-api.binance.vision`, futures `https://fapi.binance.com` | The REST host. `https://api.binance.com` works for spot too. |
| `streamUrl` | string | spot `wss://data-stream.binance.vision/ws`, futures `wss://fstream.binance.com/market/ws` | The stream host and path. The adapter adds `/<symbol>@kline_<interval>`. |
| `fetch`, `WebSocket` | functions | the globals | Network functions to use instead. |
| `timers`, `random` | | the globals | For tests: a clock and a source of jitter for reconnect delays. |

The chart options that go with it: `symbol` is a Binance symbol such as `'BTCUSDT'` (upper or lower case), and `interval` is any interval you like.

**Intervals.** Binance serves `1s` (spot only), `1m`, `3m`, `5m`, `15m`, `30m`, `1h`, `2h`, `4h`, `6h`, `8h`, `12h`, `1d`, `3d`, `1w` and `1M`, and these are the chart's names too. For another interval the chart asks for the largest one that divides it and combines the bars: `'10m'` is built from `5m` bars, `'45m'` from `15m`, `'2d'` from `1d`. The exports `BINANCE_INTERVALS`, `toBinanceInterval(name, market?)` and `fromBinanceInterval(name, market?)` give the list and check a name.

**Symbols.** `resolveSymbol` reads Binance's `exchangeInfo` for the symbol: the price decimals come from its tick size, the description is `BTC / USDT`. An unknown symbol fails with `nxaiTick: binance: symbol XYZ not found on spot`. `feed.searchSymbols('BTC')` lists up to 50 trading symbols that contain the text; the chart does not call it.

**History.** One request returns up to 1,000 klines on spot and 1,500 on futures. The chart asks for 1,000.

**Live data.** The adapter opens one WebSocket per subscription to the kline stream and passes each update of the forming candle on. A reconnecting socket is used: it waits 1 second, then 2, doubling to 30, each spread by 20%, and starts again from 1 second once a message arrives. A quiet connection is sent a keep-alive every 30 seconds and replaced after 75 seconds of silence.

Binance can reject requests from some regions and some cloud hosts. The error says so (`HTTP 451 from ...`) and arrives in the chart's `error` event.

## Events

`feedState` reports `'live'` once the history is shown and the stream is open, `'reconnecting'` when the connection drops, `'live'` again after the gap is filled, and `'stale'` when no update has come for a while (twice the interval, at least one minute and at most ten). `error` carries a failed request. See [Handle disconnects and stale data](reconnect.md).

## Pitfalls

- **Symbol names.** Binance names have no slash: `'BTCUSDT'`, not `'BTC/USDT'`. Case does not matter. USD-M futures and spot are different markets with their own lists: `'usdm'` needs `binance({ market: 'usdm' })`.
- **A blocked region.** If the first load fails with a 451 or 403, the page is in a region Binance blocks. A different `restUrl` (a proxy you run) is the way around it.
- **`1s` on futures.** Futures have no one-second klines. Asking for `'1s'` builds nothing and fails with `no interval that 1s can be built from`.
- **Many charts on one page.** Each chart with a feed opens its own WebSocket, so ten charts open ten connections.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Connect Hyperliquid](hyperliquid.md)
- [Load older history as the user scrolls](history-paging.md)
- [Handle disconnects and stale data](reconnect.md)
