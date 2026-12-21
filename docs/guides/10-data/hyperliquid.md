# Connect Hyperliquid

Show Hyperliquid perpetual futures candles, with history and live updates, using public endpoints and no API key.

## Example

<!-- example: examples/guides/hyperliquid.tsx -->
```tsx
import { createChart } from '@nxai/tick';
import { hyperliquid } from '@nxai/tick/feeds/hyperliquid';

const chart = createChart(document.getElementById('chart')!, {
  feed: hyperliquid(),
  symbol: 'BTC',
  interval: '1h',
});
chart.on('feedState', (state) => console.log('Hyperliquid feed:', state));
```

**This example is checked for API names only. It is not run**, because it needs the network. Put a `<div id="chart" style="height: 400px">` on the page, as in [Mount a chart in a plain HTML page](../00-start/first-chart-html.md). The adapter is imported from `@nxai/tick/feeds/hyperliquid`.

## Result

A chart of the last 1,000 one-hour BTC candles. Drag left for older candles, up to the 5,000 that Hyperliquid keeps. The newest candle moves with the market.

## Run it with no network

`hyperliquid({ fetch, WebSocket })` takes the network functions as options, so the adapter can run against made-up answers. This page passes the stand-ins from [Write an adapter for your own broker](write-an-adapter.md#test-it-with-no-network): they answer `meta`, `candleSnapshot` and the candle stream.

<!-- example: examples/guides/hyperliquid.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { hyperliquid } from '../../packages/tick/dist/feeds/hyperliquid.js';
  import { bars, fakeNetwork } from './fake-network.js';
  const HOUR = 3_600_000;
  const candle = (b) => ({ t: b.time, T: b.time + HOUR - 1, s: 'BTC', i: '1h', o: String(b.open), h: String(b.high), l: String(b.low), c: String(b.close), v: String(b.volume), n: 10 });
  const { fetch, WebSocket } = fakeNetwork({
    http: (url, init) => {
      const body = JSON.parse(init.body);
      if (body.type === 'meta') return { universe: [{ name: 'BTC', szDecimals: 5 }] };
      const { startTime, endTime } = body.req;
      return bars(endTime, HOUR, Math.floor((endTime - startTime) / HOUR) + 1).filter((b) => b.time >= startTime).map(candle);
    },
    stream: () => [{ channel: 'candle', data: candle({ ...bars(Date.now(), HOUR, 1)[0], time: Math.floor(Date.now() / HOUR) * HOUR }) }],
  });
  const chart = createChart(document.getElementById('chart'), { feed: hyperliquid({ fetch, WebSocket }), symbol: 'BTC', interval: '1h' });
</script>
```

## Options

`hyperliquid(options?)`:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `restUrl` | string | `https://api.hyperliquid.xyz` | The REST host. |
| `streamUrl` | string | `wss://api.hyperliquid.xyz/ws` | The WebSocket URL. |
| `fetch`, `WebSocket`, `timers`, `random` | | the globals | Stand-ins for tests. |

`symbol` is the coin name: `'BTC'`, `'ETH'`, not `'BTC-PERP'`. `resolveSymbol` reads Hyperliquid's `meta` once and keeps it; an unknown coin fails with `nxaiTick: hyperliquid: coin XYZ not found`.

**Intervals.** `1m`, `3m`, `5m`, `15m`, `30m`, `1h`, `2h`, `4h`, `8h`, `12h`, `1d`, `3d`, `1w` and `1M` (the exports `HYPERLIQUID_INTERVALS`, `toHyperliquidInterval` and `fromHyperliquidInterval` list and check them). A different interval is built from the largest listed one that divides it, as in [Understand the four feed functions](feed-interface.md#the-base-interval). There are no second candles.

**Decimals.** Hyperliquid prices have at most 6 decimals minus the coin's size decimals. The adapter sets `pricePrecision` to that. Hyperliquid also limits a price to five significant figures; the chart does not know that rule, and shows the decimals above.

**History depth.** Hyperliquid keeps only the most recent 5,000 candles of each interval (`HYPERLIQUID_DEPTH`). Past that, the adapter answers `noMore: true` and the chart stops asking. On `1m` that is about three and a half days; on `1d` about 13 years.

**Live data.** One WebSocket per subscription, with a ping every 30 seconds and a new connection after 75 seconds of silence. Reconnect delays go from 1 second doubling to 30 seconds, spread by 20%.

## Events

`feedState` and `error`, as in [Handle disconnects and stale data](reconnect.md). A dropped connection shows "Reconnecting" at the top right, and the chart fills the gap when it is back.

## Pitfalls

- **Expecting years of minute data.** The 5,000-candle limit is Hyperliquid's. Use a larger interval for a long history.
- **Using the wrong name.** Only the perpetuals in Hyperliquid's `meta` list are found, by their coin name (`'BTC'`). Anything else fails with "coin ... not found".
- **Delisted coins.** A delisted coin resolves, with "(delisted)" in its description, and shows the history that is left.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Connect Binance](binance.md)
- [Handle disconnects and stale data](reconnect.md)
