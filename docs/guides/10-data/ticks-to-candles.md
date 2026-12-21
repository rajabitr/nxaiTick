# Feed raw ticks and let the chart build candles

Pass each trade to the chart, and it folds the trade into the forming candle or opens the next one.

## Example

<!-- example: examples/guides/ticks-to-candles.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const T0 = Date.UTC(2026, 0, 1), history = bars(T0, 60_000, 200);
  const feed = {
    resolveSymbol: async (name) => ({ name, baseIntervals: ['1m'] }),
    getBars: async () => ({ bars: history, noMore: true }),
    subscribe: (request, onData) => {
      for (let i = 1; i <= 90; i++) onData({ time: T0 + i * 1500, price: 100 + 5 * Math.sin(i / 9), size: 0.5 });
      return () => {};
    },
  };
  createChart(document.getElementById('chart'), { feed, symbol: 'DEMO', interval: '1m' });
</script>
```

The feed gives 200 one-minute bars of history and, in `subscribe`, 90 trades 1.5 seconds apart: the first 39 fall in the minute of the last bar, the next 40 open a new candle, and the last 11 open another.

## Result

202 one-minute candles. The last bar of the history was changed by the first 39 trades, and the last two were opened by the chart from trades. Each trade adds 0.5 to its candle's volume.

## How it works

`subscribe` may call `onData` with a **bar** or with a **tick**. The chart tells them apart: a bar has an `open`.

| You send | The chart does |
|---|---|
| `{ time, open, high, low, close, volume }` | Replaces the newest bar if `time` is its time, adds a bar if `time` is later. This is a bar you got from an exchange. |
| `{ time, price, size? }` | Finds the **bucket** of the base interval that holds `time`. In the newest bucket: the bar's high, low and close take the price, and its volume grows by `size` (0 if left out). In a later bucket: a new bar opens at the bucket's start with every price equal to `price`. A bucket with no trade gets no bar. |

A **bucket** is a slice of time of the base interval, aligned to the Unix epoch: a one-minute bucket starts at a whole minute, a one-hour bucket at a whole hour (UTC), whatever time zone the chart shows. Day, week and month buckets follow the chart's time zone: see [Switch and resample timeframes](timeframes.md).

You still need `getBars`. Ticks start the new candles; history comes from `getBars`. The history's last bar and the first ticks must not overlap in the wrong direction: the chart holds the trades that arrive while the history is loading, and applies them once it is in, dropping any that are older than the newest bar.

If you only have trades and no candle history, `getBars` can return `{ bars: [], noMore: true }`. The chart then starts empty and builds its first candle from the first trade.

## Options

A tick is `{ time, price, size? }`.

| Field | Type | Rule |
|---|---|---|
| `time` | number | Milliseconds since the Unix epoch. Any fraction is cut off. |
| `price` | number | Finite. |
| `size` | number | At least 0. Left out, it is 0. |

A tick whose `time` or `price` is not a finite number, or whose `size` is negative, is dropped.

## Events

`feedState` and `error`, as in [Handle disconnects and stale data](reconnect.md).

## Pitfalls

- **Late trades.** A trade whose time is before the newest candle's start is ignored, because candles before it are final. It is not an error. Trades within the newest bucket may arrive in any order.
- **Seconds.** `time` is in milliseconds, for ticks as for bars.
- **Mixing a stream of bars and a stream of ticks.** Send one kind. A bar replaces the newest candle, which throws away what the ticks built.
- **A candle for every minute.** The chart makes no candle for a minute with no trade: a gap in the time axis is a gap in the data.
- **Time of the trade versus time of the message.** Use the exchange's trade time. Your receive time puts trades in the wrong bucket after a delay.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Switch and resample timeframes](timeframes.md)
- [Handle disconnects and stale data](reconnect.md)
