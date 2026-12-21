# Load older history as the user scrolls

Give the chart a `getBars` that understands `before`, and it loads older bars by itself whenever the user scrolls near the oldest one.

## Example

<!-- example: examples/guides/history-paging.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const all = bars(Date.UTC(2026, 0, 1), 60_000, 5000); // 5,000 bars exist
  const feed = {
    resolveSymbol: async (name) => ({ name, baseIntervals: ['1m'] }),
    subscribe: () => () => {},
    getBars: async ({ before = Infinity, limit }) => {
      const older = all.filter((bar) => bar.time < before); // only bars that open before `before`
      return { bars: older.slice(-limit), noMore: older.length <= limit };
    },
  };
  createChart(document.getElementById('chart'), { feed, symbol: 'DEMO', interval: '1m' });
</script>
```

The feed has 5,000 bars. The chart asks for the newest 1,000 first, and asks again when you drag back in time to near the oldest of them.

## Result

1,000 one-minute candles with the newest in view. Drag the chart to the right, back in time. When you come within a screen of the oldest bar, older bars appear and you can go on, until the 5,000 are loaded and the feed says `noMore`.

To see the requests, this page does the same and counts the calls to `getBars` under the chart. It says 1 at first and goes up as you scroll back:

<!-- example: examples/guides/history-paging-count.html -->
```html
<div id="chart" style="height: 400px"></div>
<p>Requests to getBars: <span id="requests">0</span></p>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const all = bars(Date.UTC(2026, 0, 1), 60_000, 5000);
  let requests = 0;
  const feed = {
    resolveSymbol: async (name) => ({ name, baseIntervals: ['1m'] }),
    subscribe: () => () => {},
    getBars: async ({ before = Infinity, limit }) => {
      document.getElementById('requests').textContent = ++requests;
      const older = all.filter((bar) => bar.time < before);
      return { bars: older.slice(-limit), noMore: older.length <= limit };
    },
  };
  createChart(document.getElementById('chart'), { feed, symbol: 'DEMO', interval: '1m' });
</script>
```

## How it works

The core decides when. After each frame, if the first bar in view is within one screen width of the oldest bar the chart has, it sends a **NeedHistory** event with the time of its oldest bar and how many bars it would like: two screens at the current zoom. The controller of the chart answers it:

1. It calls `feed.getBars({ symbol, interval, before, limit })`. `before` is the time of the **oldest** bar the chart has (of the base interval). `limit` is the number asked for, in bars of the base interval, at most 1,000.
2. It keeps the bars that open before `before` and sends them to the core as **PrependBars**. The bars on screen do not move.
3. If you said `noMore: true`, or the answer holds no usable bar, the chart stops asking until the data is replaced (a new symbol or interval). Otherwise it may ask again at the next scroll.

The chart asks once and waits: it never has two requests at the same time. A feed never needs to know about scrolling.

What your `getBars` must do:

- Return only bars that open **before** `before`, oldest first. The newest of them is the one just before `before`.
- Return up to `limit`, or fewer. A short answer is allowed: the chart asks again if the view still needs more.
- Set `noMore: true` when there is nothing older. Without it, a chart at the start of the data asks forever.
- Pass `signal` to `fetch`. A request the chart no longer wants (the user changed symbol) is cancelled.

**Failures.** A failed request is tried again, up to three times in all, 1 second and then 2 seconds apart. If all three fail, the chart tells the core "nothing now", and sends the error to the `error` event. The next time the view needs history, it asks again after a longer wait (1 second, then 2, up to 30).

**The size of a page.** The chart asks for at most 1,000 bars per request. The first request is for 1,000 bars. The built-in adapters ask the exchange for as many as it allows, up to that.

**Intervals made from smaller ones.** When the chart shows `'1h'` from `'5m'` bars, it counts in displayed bars and asks for twelve base bars for each. The `before` it sends is the time of the oldest *base* bar, so no base bar is skipped or repeated.

## Options

None. There are no settings for paging: the feed's `getBars` is all of it. The page size and the first page are fixed in the chart.

## Events

- `range`: fires as the view moves. Its indexes count from the oldest bar, so they are not the same after older bars are added; use the times.
- `error`: a history request that failed after its tries.

## Pitfalls

- **Ignoring `before`.** If `getBars` returns the newest bars every time, the chart receives bars it already has. It drops them, finds nothing older, and treats that as the end of the history.
- **An end time that is included.** Exchanges differ about whether the end time of a request is included. If yours includes it, ask for `before - 1` milliseconds, as the built-in adapters do. Otherwise the answer holds the bar at `before`, which the chart already has. It drops that bar, and every page is one bar short.
- **No `noMore`.** The chart keeps asking, and every answer is empty.
- **`limit` taken as exact.** The exchange may allow fewer, and the chart may be satisfied by fewer.
- **Testing the demo by scrolling too fast.** Drag a long way: the chart asks only when you come within a screen of the oldest bar.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Switch and resample timeframes](timeframes.md)
- [Pan, zoom and fit](../20-chart/time-navigation.md)
- [Handle disconnects and stale data](reconnect.md)
