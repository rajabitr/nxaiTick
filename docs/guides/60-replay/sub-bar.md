# Form candles from a lower timeframe

Replay hourly candles so that each one grows from 15-minute (or one-minute) candles, instead of appearing whole.

## Example

<!-- example: examples/guides/replay-sub-bar.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart')), history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300);
  const quarters = bars(Date.UTC(2026, 0, 10), 900_000, 1200); // 15-minute bars, four to an hour
  chart.setData(history, { interval: '1h' });
  chart.replay.start({
    at: history[200].time,
    subInterval: '15m',
    subBars: async (from, to) => quarters.filter((bar) => bar.time >= from && bar.time < to),
  });
  chart.replay.step(2); // bar 200 is whole; bar 201 shows its first sub-bar
</script>
```

The page loads 300 hourly bars and, from a made-up source, 1200 bars of 15 minutes. It starts a replay at bar 200 with `subInterval: '15m'` and steps twice. Bar 201 is then drawn from its first 15-minute bar only.

## Result

The chart ends at bar 201, a candle that is only a quarter of an hour old: its open is the open of the first 15-minute bar, its high, low and close are that bar's. The made-up data is not consistent between the two series; real sub-bars come from the same market as the bars.

## Options

| Option of `start` | Meaning |
|---|---|
| `subInterval` | The interval of the sub-bars: a name such as `'1m'` or `'5m'`, or milliseconds above 0. It must be shorter than the chart's bars, or the call is refused through `error`. Left out, or 0, there are no sub-bars. |
| `subBars(from, to, intervalMs)` | A function that returns, as a promise, the sub-bars with times from `from` up to but not including `to`. The same shapes as `setData`: an array of `{ time, open, high, low, close, volume }`. |

**Where the sub-bars come from.**

1. `subBars`, if you gave it.
2. Otherwise the chart's feed: the chart calls `feed.getBars` with the feed's symbol and `interval` set to the name of the sub-interval (`'5m'`), pages of up to 1000 bars, oldest first. A `subInterval` given in milliseconds that is not a whole number of seconds (such as `1500`) has no name and cannot be asked of a feed: give `subBars`.
3. With neither (a chart without a feed and no `subBars`), nothing is asked: every bar appears whole, in one step.

The core asks for the sub-bars of the next 500 bars at the start and again when fewer than 250 are left, so nothing is fetched for bars that are never reached. Sub-bars that fail to load are reported through `error`, and the replay goes on with whole bars.

**How a bar forms.** A bar that has two or more sub-bars takes one step per sub-bar. The first steps show the bar from the sub-bars so far: the open of the first, the highest high, the lowest low, the close of the last, and the sum of the volumes. The last step shows the bar as the history has it. A bar whose sub-bars did not come appears whole in one step.

So with hourly bars and 5-minute sub-bars, a bar takes up to 12 steps, `state.cursor` is the time of the last sub-bar shown (not the bar's time), and `state.index` is still the index of the bar. Indicators and alerts see the forming bar as they would live: an update of the last bar, then a new bar.

**Speed.** It counts steps, so one bar of 12 sub-bars at speed 12 takes a second. For a replay of whole bars at the same speed, leave out `subInterval`.

**Toggling.** Sub-bars are chosen at `start`. To switch them on or off during a replay, start again at the cursor:

```js
const { cursor } = chart.replay.state;
chart.replay.start({ at: cursor, subInterval: '5m' }); // on
chart.replay.start({ at: cursor });                    // off
```

A restart pauses the replay and, because it is a load, resets every alert. The sub-bars already fetched are kept when the interval is the same. The replay bar does this with its sub-bars checkbox ([Add a replay bar](bar.md)). A replay the user starts by picking has the sub-bar interval of the replay that was on, or none, so a toggle that is on starts again with sub-bars after a pick.

## By code and by pointer

By code, as above. The replay bar adds the toggle when you give it `subInterval`.

## Events

`replay`: `state.subBars` is `true` while sub-bar simulation is on. `error` for a `subInterval` that is not an interval, that is not shorter than the chart's bars, a `subBars` that is not a function, a feed that fails, or a `subBars` that throws.

## Pitfalls

- **A sub-interval that does not divide the bar.** The bar forms from the sub-bars whose times fall in it. A 7-minute sub-interval for hourly bars has gaps and an uneven last sub-bar.
- **Sub-bars that disagree with the bars.** The last step shows the bar as the history has it, so a mismatch shows as a jump at the end of each bar. Take both from one source.
- **Asking for too much.** Months of 1-minute bars are a lot of requests. The chart asks for about 500 bars ahead, but with a feed each request is a `getBars` call of up to 1000 bars.
- **Expecting an answer for a chart without a feed.** With no feed and no `subBars`, the replay works, with whole bars.
- **Sub-bars outside the window.** Bars outside `[from, to)`, with a time that goes back, or with a value that is not finite are dropped.

## Related

- [Start a replay from a chosen bar](start.md)
- [Control a replay by code](control.md)
- [Add a replay bar](bar.md)
- [Write a data feed adapter](../10-data/write-an-adapter.md)
