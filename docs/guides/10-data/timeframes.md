# Switch and resample timeframes

Show any interval from the bars a feed has, with one call, and see how the chart builds a candle of 15 minutes from candles of 5.

## Example

<!-- example: examples/guides/timeframes.html -->
```html
<button id="i5m">5m</button> <button id="i15m">15m</button> <button id="i1h">1h</button> <button id="i4h">4h</button>
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { csv } from '../../packages/tick/dist/feeds/csv.js';
  const rows = Array.from({ length: 1000 }, (_, i) => {
    const open = 100 + 10 * Math.sin(i / 60), close = open + 3 * Math.sin(i * 1.7);
    return [Date.UTC(2026, 0, 1) + i * 300_000, open, Math.max(open, close) + 1, Math.min(open, close) - 1, close, 1000];
  });
  const chart = createChart(document.getElementById('chart'), { feed: csv(rows, { symbol: 'DEMO', interval: '5m' }), symbol: 'DEMO', interval: '15m' });
  for (const name of ['5m', '15m', '1h', '4h']) {
    document.getElementById(`i${name}`).addEventListener('click', () => chart.setInterval(name));
  }
</script>
```

The feed has 1,000 five-minute bars. The chart starts at 15 minutes, and the buttons switch it.

## Result

A 15-minute chart of 334 candles. A click on **1h** shows about 84 one-hour candles and **4h** about 21 four-hour candles, each made from the five-minute bars.

## By call

```js
chart.setInterval('4h');          // returns a promise; resolves when the new interval is on screen
chart.setSymbol('ETHUSDT');       // keeps the interval
```

An interval is a count and a unit: `s` second, `m` minute, `h` hour, `d` day, `w` week, `M` month (capital): `'30s'`, `'15m'`, `'4h'`, `'1d'`, `'2w'`, `'1M'`. Seconds, minutes and hours go up to one day (86,400 `s`, 1,440 `m`, 24 `h`). Another name throws `nxaiTick: interval "15 min" is not a count and a unit ...`. The same names work for the `interval` option of `createChart`.

## The base interval

With a feed, the feed delivers bars of one **base interval**, and the core combines them into the interval on screen: the open of the first bar, the highest high, the lowest low, the close of the last, and the summed volume. The chart picks the base interval by this rule:

1. If the feed lists the interval you asked for in `baseIntervals`, that is the base.
2. Otherwise, the **largest** listed interval that divides it.
3. If none does, `setInterval` rejects with the list of what the feed has. The chart keeps the bars on screen, but the feed was stopped to make the attempt, so they no longer update: call `setInterval` again with an interval that can be built.

"Divides" means this:

| You ask for | The base can be |
|---|---|
| Seconds, minutes, hours | A listed interval of seconds, minutes or hours that divides it: `1h` from `5m`, `15m` or `1h`. |
| Days (`n` days) | An interval of seconds, minutes or hours that divides a day (`1h`, `4h`, `15m`), or days with a count that divides `n`. |
| Weeks, months | An interval that divides a day, or weeks (or months) with a count that divides yours. **Not** `7d`: a seven-day bar is not a calendar week. |

`chart.setInterval` with a feed loads again: it calls `resolveSymbol`, then `getBars` for the new base interval, so the first load of an interval that needs a different base costs a request. Switching among intervals that share a base still loads again; the live subscription is replaced.

## Where a candle starts

- **Seconds, minutes and hours** start at whole multiples of their length, counted from 1970-01-01 00:00 UTC (moved by the symbol's `sessionStartSeconds`, if it has one). A 15-minute candle starts at :00, :15, :30, :45 UTC. The chart's time zone **does not** change this, so the candles line up with an exchange's whatever zone you display. A 4-hour candle starts at 00:00, 04:00, ... UTC.
- **Days** start at midnight in the **chart's time zone** (or at `sessionStartSeconds` after midnight, see [Describe a symbol](symbols.md)). In a zone with daylight saving a day is 23 or 25 hours long once a year.
- **Weeks** start on **Monday**, in the chart's time zone.
- **Months** start on the first of the month, in the chart's time zone.

The time zone is a chart setting, not a symbol setting:

```js
createChart(el, { feed, symbol, interval: '1d', timeZone: 'America/New_York' });
chart.setTimeZone('Europe/Berlin'); // 'UTC' (default), 'local', or an IANA name
```

`setTimeZone` throws for a name that `Intl` does not know. Changing the zone redraws the time axis and the crosshair's time, and rebuilds the day, week and month candles. It does not reload anything. The chart gives the core the zone's offsets for the loaded range plus a month ahead, and sends more as live data or older history goes outside it.

## Static data

`setInterval` also works on a chart that has no feed, with data from `setData`: the chart builds from the bars it has.

```js
chart.setData(bars, { interval: '1m' });
chart.setInterval('15m');
```

`setData`'s `interval` is the nominal gap between your bars, and the target must be a multiple of it (`'15m'` from `'1m'`, `'1w'` or `'1M'` from anything that divides a day). If it is not, the promise rejects with `interval 7m cannot be built from bars 300000 ms apart`. Intervals of `setData` take `s m h d w` only; the month `M` is accepted by `setInterval`, not by `setData`.

## Options

| Call or option | Meaning |
|---|---|
| `createChart(el, { interval })` | The interval to show first. Default `'1m'` with a feed. |
| `createChart(el, { timeZone })` | `'UTC'` (default), `'local'` or an IANA name. |
| `chart.setInterval(name)` | Shows another interval. Returns a promise. |
| `chart.setTimeZone(name)` | Changes the zone. |

## Events

- `range` fires after the new interval is shown, with indexes of the new series.
- `error` carries a failed reload. The promise of `setInterval` rejects too.

## Pitfalls

- **Asking for an interval the feed cannot build.** `'7m'` from a feed with `'5m'` and `'1h'`. The error lists what the feed has.
- **Weeks from `7d`.** A feed that lists `'7d'` cannot make weeks: 7-day buckets from the epoch start on a Thursday. List `'1w'`.
- **Expecting UTC days.** With `timeZone: 'America/New_York'`, the daily candle starts at midnight New York, not at 00:00 UTC. For crypto that is often not wanted: leave the zone as `'UTC'`.
- **Expecting time-zone candles for hours.** A 4-hour candle does not start at 00:00 New York. It starts at 00:00 UTC.
- **A partial first candle.** The oldest candle may be built from fewer base bars than the others, because the history may start in the middle of it.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Describe a symbol: tick size, session, timezone](symbols.md)
- [Load older history as the user scrolls](history-paging.md)
- [Pan, zoom and fit](../20-chart/time-navigation.md)
