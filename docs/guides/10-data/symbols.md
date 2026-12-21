# Describe a symbol: tick size, session, timezone

Tell the chart how many decimals a price has, when the trading day starts, and what to call the instrument, by what `resolveSymbol` returns.

## Example

<!-- example: examples/guides/symbols.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const feed = {
    resolveSymbol: async (name) => ({ name, description: 'Euro / US dollar', pricePrecision: 5, baseIntervals: ['1h'], sessionStartSeconds: 17 * 3600, timeZone: 'America/New_York' }),
    getBars: async ({ limit }) => ({ bars: bars(Date.UTC(2026, 2, 1), 3_600_000, Math.min(limit, 1000)), noMore: true }),
    subscribe: (request, onData, onState) => { onState('ended'); return () => {}; },
  };
  createChart(document.getElementById('chart'), { feed, symbol: 'EURUSD', interval: '1d', timeZone: 'America/New_York' });
</script>
```

The feed describes EURUSD with five decimals and a trading day that starts at 17:00. The chart shows daily candles in New York time, so each day starts at 17:00 in New York.

## Result

About 40 daily candles, each starting at 17:00 New York time (22:00 UTC in winter), with prices shown to five decimals. The readout reads `EURUSD · 1D`.

## What a symbol holds

`resolveSymbol(symbol)` returns a `SymbolInfo`:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `name` | string | the symbol you asked for | The name shown at the start of the chart's readout, with the interval: `EURUSD · 1D`. |
| `description` | string | none | A longer name. The chart does not show it yet. |
| `pricePrecision` | whole number 0 to 12 | the chart chooses | Decimals of every price label. Anything else counts as left out. |
| `baseIntervals` | string[] | none, required | The intervals the feed can deliver, such as `['1m', '5m', '1h', '1d']`. The chart shows any interval one of them divides. |
| `sessionStartSeconds` | number 0 to 86,399 | 0 | When a trading day starts, as seconds after local midnight. |
| `timeZone` | IANA name | none | The exchange's time zone. **The chart does not use it.** It is kept for your own code. |

`baseIntervals` must not be empty: a feed that returns none, or none that can build the interval on screen, fails the load with `nxaiTick: BTC has no interval that 45m can be built from (the feed lists ...)`.

**Decimals.** Without `pricePrecision`, the chart chooses the decimals from the prices in view, so two charts of the same data can show different decimals. Give it a number to fix it. The tick size of an exchange is not a field: turn it into decimals (a tick size of 0.01 is 2 decimals), as the Binance adapter does. A tick size that is not a power of ten, such as 0.25, is not represented.

**Session start.** Day, week and month candles start at `sessionStartSeconds` after midnight, in the **chart's** time zone. A forex day that starts at 17:00 New York is `61200` with `timeZone: 'America/New_York'` on the chart. A crypto day is `0` with the chart in `'UTC'`. The core also moves the start of the other buckets by it (see [Switch and resample timeframes](timeframes.md)).

**Time zone.** The chart's time zone is the `timeZone` option of `createChart` (or `chart.setTimeZone(...)`), not the symbol's: `'UTC'` by default, `'local'` for the browser's, or an IANA name. It decides what the time axis and the crosshair show, and where day, week and month candles start. A symbol's own `timeZone` has no effect on any of that, so set the chart's zone to the exchange's if you want exchange time.

## By code

```js
chart.setSymbol('EURUSD');   // loads it from the same feed, same interval; returns a promise
feed.searchSymbols?.('EUR'); // optional; your search box calls it, not the chart
```

`setSymbol` calls `resolveSymbol` again. If it throws, the promise rejects with your message, the `error` event fires, and the chart keeps showing the previous symbol's bars with its feed stopped. `setSymbol` on a chart with no feed rejects with `setSymbol needs a feed`.

## Events

`error` for a symbol that does not resolve. `feedState` once the new symbol's history is in.

## Pitfalls

- **A readout that says `BTCUSDT` when you asked for `btcusdt`.** The `name` you return is what is shown. Return the exchange's canonical name.
- **Setting `timeZone` on the symbol and nothing on the chart.** The days are still cut at midnight UTC.
- **A `sessionStartSeconds` of 17 instead of 61200.** It is seconds, not hours. A value of 86,400 or more, or below 0, counts as 0.
- **A `pricePrecision` of 5 for a symbol with a price of 60,000.** It shows `60000.00000`. Use the decimals the instrument trades in.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Switch and resample timeframes](timeframes.md)
- [Write an adapter for your own broker](write-an-adapter.md)
