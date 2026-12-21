# Find patterns in the bars

Ask the chart for trend lines, channels, wedges and triangles, Fibonacci swings and horizontal levels in the bars it shows, and add the ones you want as drawings.

## Example

<!-- example: examples/guides/signals-detect.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { channelBars } from './channel-bars.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(channelBars(), { interval: '1h' });
  chart.detect({ sensitivity: 0.5 }).then((found) => {
    for (const c of found) console.log(c.score.toFixed(2), c.kind, c.label, c.tool);
    chart.drawings.addDetected(found.slice(0, 2), { lineColor: '#f59e0b', lineWidth: 2 });
  }).catch(console.error);
</script>
```

The page loads 300 made-up hourly bars that rise in a channel, asks for candidates at the default sensitivity, logs each one, and adds the two best as orange drawings. The bars come from a small function in the page's folder, shown below, so the page runs offline and gives the same answer every time.

<!-- example: examples/guides/channel-bars.js -->
```js
// Made-up bars in a rising channel, so that the detector has something to find. The same bars on every run.
export function channelBars(count = 300, stepMs = 3_600_000, endMs = Date.UTC(2026, 0, 10)) {
  let seed = 12345;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647 - 0.5;
  const first = Math.floor(endMs / stepMs) * stepMs - (count - 1) * stepMs;
  let close = 100;
  return Array.from({ length: count }, (_, i) => {
    const open = close;
    const target = 100 + i * 0.12 + 6 * Math.sin(i / 7);
    close = open + (target - open) * 0.5 + random() * 1.2;
    const high = Math.max(open, close) + Math.abs(random()) * 1.2;
    const low = Math.min(open, close) - Math.abs(random()) * 1.2;
    return { time: first + i * stepMs, open, high, low, close, volume: 1000 + Math.abs(random()) * 800 };
  });
}
```

## Result

The console lists four candidates, best first:

```
0.87 channel ascending channel parallel_channel
0.86 trend_line resistance trend_line
0.82 swing upswing fib_retracement
0.77 trend_line support trend_line
```

The chart shows the first two as orange drawings: the channel the bars rise in, and the resistance line along the highs. The other two are not drawn: a candidate is only data until you add it.

## Options

`chart.detect(options)` returns a promise of a list of candidates, best first. It looks at the bars of the displayed series, so it follows the interval. It resolves a frame later, and rejects if an option is wrong or the chart is destroyed first.

| Option | Values | Meaning |
|---|---|---|
| `kinds` | list of `'trend_line'`, `'channel'`, `'compression'`, `'swing'`, `'level'` | What to look for. Default all five. An empty list is an error. |
| `from`, `to` | times in milliseconds | Only the bars from `from` to `to`. Default every bar. At most the newest 20,000 bars of that range are read. |
| `sensitivity` | 0 to 1 | Higher keeps weaker candidates too. Default 0.5. |

**What each kind finds.**

| Kind | Tool of the candidate | Anchors | Labels |
|---|---|---|---|
| `trend_line` | `trend_line` | The line at its first and its last touch. | `support`, `resistance` |
| `channel` | `parallel_channel` | The upper edge at the start and at the end, then the lower edge at the start. | `ascending channel`, `descending channel`, `horizontal channel` |
| `compression` | `triangle_pattern` | A and C on the line that starts first, B and D on the other, each at its line's first and last touch. | `rising wedge`, `falling wedge`, `ascending triangle`, `descending triangle`, `symmetrical triangle` |
| `swing` | `fib_retracement` | The start and the end of the move. | `upswing`, `downswing` |
| `level` | `horizontal_line` | The level, at its first touch. | `support` (below the last close), `resistance` |

**A candidate** is an object:

| Field | Meaning |
|---|---|
| `score` | 0 to 1: how convincing it is. Compare scores of the same kind only. |
| `kind` | One of the five kinds. |
| `label` | The words above. |
| `pivots` | The times, in milliseconds, of the bars the pattern was fitted to. |
| `tool` | The name of the tool that draws it. |
| `anchors` | `{ time, price }` for that tool, in its order. |
| `add(style?)` | Adds it as an ordinary drawing, with the next id the chart hands out, and returns the handle. |

A candidate is not on the chart until you `add` it. A drawing you added is like any other: the user can move, restyle and delete it, it is in the undo history and in `export()`. `chart.drawings.addDetected(candidates, style)` adds a list at once and returns the handles. `style` is one style for all, or a function that gets a candidate and returns its style, so each kind can have its color:

```js
const colors = { trend_line: '#38bdf8', channel: '#a78bfa', compression: '#f472b6', swing: '#f59e0b', level: '#22c55e' };
const found = await chart.detect({ kinds: ['trend_line', 'level'], sensitivity: 0.7 });
chart.drawings.addDetected(found.filter((c) => c.score > 0.6), (c) => ({ lineColor: colors[c.kind], lineWidth: 2 }));
```

The same, without `addDetected`: `chart.drawings.add(c.tool, c.anchors, style)`.

**How it works.** The detector never draws and does not learn. It finds pivots (local highs and lows that price moved away from by a few typical bar ranges), fits lines through runs of pivots that price respected, and scores the results. Distances are in typical bar ranges (the median true range of the bars), so the same settings work on any market and interval, and a crash does not loosen them. It looks over several spans ending at the last bar (the last eighth of the bars, a quarter, a half, all of them), each measured against its own bars, so a short recent channel is found next to a long trend line, and their scores compare. When the highest high is more than twice the lowest low, it fits in log price. A line that price closed clearly through inside its span is not drawn. The method is described in full in `crates/nxt-patterns/README.md`.

**Sensitivity.** It sets the lowest score kept: 0.65 at 0, 0.5 at 0.5, 0.35 at 1. Nothing else depends on it, so a higher sensitivity returns every candidate a lower one returns, with the same score and anchors, and adds weaker ones. At most 4 candidates of one kind are kept, and a candidate that shares half its pivots with a better one of the same kind is dropped.

**Cost.** Detection runs in the core, on the thread of the chart, and its time grows with the number of bars; the sensitivity does not change it. The detector's own benchmark, native on an Apple-silicon laptop: 1,000 bars take about 2.5 to 4.5 ms and 10,000 bars about 60 ms. The WebAssembly build in a browser is slower, and we have not measured it. Detect over `from` and `to` rather than over the whole history when you only need the recent bars, and run it when the user asks, not on every tick.

**A core without the detector** answers with no candidates. The default build has it.

## By code and by pointer

By code. The pointer has no part in it: your page can list the candidates and add the one the user clicks, as `examples/detect/index.html` does.

## Events

None of its own. `detect` is a promise. Adding a candidate fires `drawing:created`, like any drawing.

## Pitfalls

- **Expecting a drawing from `detect`.** It returns candidates. Nothing is on the chart until `add` or `addDetected`.
- **Treating a candidate as a signal to trade.** The detector finds shapes. Random walks draw channels and trend lines too: on 100 random walks of 1,000 bars, 94 produced a trend line, channel, compression or level at the default sensitivity (mostly short channels and trend lines; compressions 28, levels 7). A clean pattern scores higher than nearly all of them, but a score is a ranking of how clearly the shape holds, not a probability.
- **Detecting on static data before it is set.** Calls are applied in order, so `setData` first and `detect` after is fine; but a detect on a chart with no bars answers with no candidates.
- **Using top-level `await` in a page that the chart must paint first.** Use `.then`, as the example does, when other things on the page wait for the first frame.
- **A swing on every chart.** Every series has a biggest move, so `swing` nearly always answers. Leave it out of `kinds` when you want patterns only.
- **Reusing candidates after the data changed.** A candidate is a snapshot of the bars at the time of the call. Ask again after a new bar or another interval.
- **A rejected promise for a wrong option.** `sensitivity: 2`, `kinds: []` or a `to` before `from` rejects. Catch it.

## Related

- [Draw a triangle pattern](../40-drawings/tools/triangle_pattern.md)
- [Draw a parallel channel](../40-drawings/tools/parallel_channel.md)
- [Draw a Fibonacci retracement](../40-drawings/tools/fib_retracement.md)
- [Draw strategy signals from a points payload](overlay.md)
- [Fire an event when price crosses a line](alerts.md)
