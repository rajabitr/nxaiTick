# Handle disconnects and stale data

Let the chart report when the feed is live, quiet, reconnecting or finished, and let it fill the bars that were missed while the connection was down.

## Example

<!-- example: examples/guides/reconnect.html -->
```html
<div id="chart" style="height: 400px"></div>
<p>Feed state: <span id="state">-</span></p>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { flakyFeed } from './flaky-feed.js';
  const chart = createChart(document.getElementById('chart'), { feed: flakyFeed(), symbol: 'DEMO', interval: '1m' });
  chart.on('feedState', (state) => { document.getElementById('state').textContent = state; });
  chart.on('error', (error) => console.warn(error.message));
</script>
```

The feed in this page acts out a lost connection, with no network. It goes `live`, then `reconnecting`, then `live` again, and meanwhile the exchange has made 80 more bars. The text under the chart follows the `feedState` event, and ends at `ended`, which the feed says last. This is the feed:

<!-- example: examples/guides/flaky-feed.js -->
```js
// A feed that acts out a lost connection, with no network. The exchange has 400 bars in all.
import { bars } from './fake-network.js';

const store = bars(Date.UTC(2026, 0, 1), 60_000, 400);
const later = async (n) => { for (let i = 0; i < n; i++) await null; }; // lets the chart finish loading

export function flakyFeed() {
  let known = 300; // how many of the bars the exchange has made known so far
  return {
    resolveSymbol: async (name) => ({ name, baseIntervals: ['1m'] }),
    getBars: async ({ before = Infinity, limit }) => ({ bars: store.slice(0, known).filter((b) => b.time < before).slice(-limit), noMore: false }),
    subscribe: (request, onData, onState) => {
      later(30)
        .then(() => { onState('reconnecting'); known = 380; return later(30); }) // 80 bars appear while we are away
        .then(() => { onState('live'); return later(60); })
        .then(() => onState('ended'));
      return () => {};
    },
  };
}
```

## Result

380 one-minute candles at the end: 300 from the first load and 80 from the gap fill. The 80 bars that appeared while the feed was away were not delivered by `subscribe`: the chart fetched them with `getBars` when the feed said `live` again. The word under the chart reads `ended`. While the feed is `reconnecting`, `stale` or `ended`, the chart itself shows that word in the top right corner; `live` shows nothing.

## The four states

| State | Means | The chart shows | Comes from |
|---|---|---|---|
| `live` | Connected, and data is flowing or the market is quiet for a short time. | Nothing. | The first time the history is on screen; the feed saying `live` again after a drop; data arriving after `stale`. |
| `stale` | Connected, but nothing has come for too long. | "Stale" | The chart's own timer. |
| `reconnecting` | The connection dropped. The feed is trying again. | "Reconnecting" | The feed calls `onState('reconnecting')`. |
| `ended` | There will be no more data. | "Ended" | The feed calls `onState('ended')`: a CSV file, a delisted market. |

```js
chart.on('feedState', (state) => { statusLight.className = state; }); // fires on every change
```

`feedState` fires after the first history is on screen, and then only when the state changes. Before the history is in, a state the feed reports is remembered but not shown.

## What the chart does for you

**Reconnecting.** The built-in adapters use `ReconnectingSocket`. After a loss it waits 1 second, then 2, then 4, doubling to 30 seconds, each time spread by up to 20% so that many charts do not return together. The delay starts again from 1 second once a connection has delivered a message, so a server that accepts and drops at once does not get a storm of attempts. A connection with no message for 30 seconds (75 for Binance and Hyperliquid, which send a keep-alive) is taken as dead and replaced. If you write an adapter, use the same class from `@nxai/tick/feeds/kit`, or do the same.

**Filling the gap.** When the feed says `reconnecting` and then `live`, the chart assumes bars were missed. It calls `getBars` **with no `before`**, asking for as many bars as the time since its newest bar needs (at least 2, at most 1,000 per request), pages back until it reaches that newest bar, and sends the result to the core as one update. Live data that arrived while this ran is held and applied after. Then it reports `live`. If the gap is longer than five pages (about 5,000 bars), it does not page through it: it replaces the series with the newest page, and the older pages come back as the user scrolls.

This is why your `getBars` must return the newest bars when `before` is left out: it is the gap fill as well as the first load. And it is why `subscribe` need not fetch what it missed.

**Stale.** While the state is `live`, the chart watches the clock. If no data arrives for **twice the base interval, at least one minute and at most ten**, it reports `stale`. The next data that arrives makes it `live` again. A one-minute chart goes stale after two minutes of silence, an hourly chart after ten. A quiet market can go stale on a healthy connection, so show it as a hint, not as an error. A feed that polls (UDF, or `restWs` without a stream) delivers data on each poll, so it does not go stale while the polls succeed.

**Retries.** A failed request for history is tried up to three times, about 1 and 2 seconds apart, and then reported to the `error` event. A page that fails leaves the chart as it is and asks again the next time the view needs it, after a longer wait.

**Ended.** When the feed says `ended`, the chart shows "Ended" and keeps what it has. Nothing reconnects.

## Options

None on the chart. For your own adapter:

| Where | Setting |
|---|---|
| `new ReconnectingSocket({ url, WebSocket?, heartbeatMs?, keepAlive?, onOpen?, onMessage, onState? })` | `heartbeatMs` is how long a connection may be silent: default 30 s. `keepAlive: { message, everyMs }` is sent while open. `onState` gets `'open'` and `'reconnecting'`. |
| `onState(state)` in `subscribe` | `'live'`, `'reconnecting'`, `'ended'` and, if you want, `'stale'`. |

The stale threshold and the retry counts are fixed in the chart.

## Events

`feedState` as above. `error` carries each request that failed after its retries and each gap fill that failed. After a failed gap fill, live data resumes and the gap stays until the chart is loaded again.

## Pitfalls

- **Not reporting `reconnecting`.** If the adapter silently reconnects and never says so, the chart never fills the gap. Report every drop, and report `live` after the reopen.
- **Reporting `live` twice with no drop.** The chart does not fill a gap unless a `reconnecting` came first.
- **A `getBars` that cannot return the newest bars.** Gap fill and first load both call it with no `before`.
- **Treating `stale` as a failure.** It means quiet, not broken.
- **Showing the words twice.** The chart draws "Stale", "Reconnecting" and "Ended" itself. If you add a banner, show it for one of the two.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Write an adapter for your own broker](write-an-adapter.md)
- [Load older history as the user scrolls](history-paging.md)
