# Run the chart in a worker and take a screenshot

Move the core and the painting off the page's thread with one option, and save a picture of the chart as an image.

## Example

<!-- example: examples/guides/worker-and-performance.html -->
```html
<a id="download" download="chart.png">Download a picture</a> <span id="ms"></span>
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  let frames = 0, total = 0;
  const chart = createChart(document.getElementById('chart'), {
    worker: true,                                   // the core and the painting run in a Web Worker
    onFrame: (ms) => { frames++; total += ms; document.getElementById('ms').textContent = `${frames} frames, ${(total / frames).toFixed(2)} ms each`; },
  });
  chart.setData(bars(Date.UTC(2026, 0, 10), 60_000, 100_000), { interval: '1m' });
  chart.screenshot({ scale: 2 })
    .then((blob) => { document.getElementById('download').href = URL.createObjectURL(blob); })
    .catch((error) => { document.getElementById('ms').textContent = error.message; });
</script>
```

The page makes the chart with `worker: true`, gives it 100,000 one-minute bars, shows how long each frame takes through `onFrame`, and offers a picture of the chart at twice the size as a download.

## Result

A chart of 100,000 one-minute bars with a line above it that counts the frames and gives the mean time of one (`onFrame`), and a link that downloads `chart.png`. Where the browser has no `Worker` or `OffscreenCanvas`, nothing changes except that the work runs on the page's thread.

**In the checker, the screenshot is not exercised.** The guide checker runs this page in Node with a fake browser. It has no `Worker`, so the chart runs on the page's thread, and its fake canvas cannot encode an image, so `screenshot()` rejects and the page shows that message in the line under the chart. In a real browser the promise resolves with a PNG.

## When to use the worker

Worker mode runs the core (layout, indicators, drawings) and the painting in a Web Worker, on canvases handed to it as `OffscreenCanvas`. The page's thread forwards input and nothing else. The API is the same.

These are the numbers recorded in `examples/README.md` for the `examples/worker/` page: 100,000 generated one-minute bars, 300 animation frames of zooming and dragging with real wheel and pointer events, measured on 2026-12-20 in the desktop app's browser pane (Chromium 156, macOS, device pixel ratio 2).

| Mode | Chart frame, median / p95 | Page's thread blocked per frame | Animation frames over 17 ms |
|---|---|---|---|
| Page's thread | 0.4 / 0.6 ms | 0.98 ms | 40 |
| Worker, paints on `OffscreenCanvas` | 0.6 / 0.8 ms | 0.30 ms | 17 |
| Worker, page paints (`?list`, measured and not chosen) | 0.5 / 0.8 ms | 0.68 ms | 44 |

What the numbers say:

- **The chart itself is fast on the page's thread.** A frame costs 0.4 ms at the median. The worker does not make the chart faster: its own frame time is slightly higher (0.6 ms), because messages have to cross.
- **The worker frees the page's thread.** The thread was blocked 0.30 ms per frame instead of 0.98 ms, and 17 animation frames ran over 17 ms instead of 40. That is what matters when the page has other work: a table, a feed handler, a framework re-rendering.
- **The `?list` mode is not offered.** When the worker only computes and the page paints, the page's thread is blocked 0.68 ms per frame and 44 frames are late. The option exists for measurements; `createChart` has no documented switch for it.

Use the worker when the chart shares a page with other work that must not stall (a table, a feed handler, a framework re-rendering), or when the chart is large. Leave it off when the page does nothing else: the chart is already cheap there, and the worker adds messages between the page and the chart (its frame is a little longer, and events come later).

These are the figures of one machine on one day. They show the order of magnitude, not a promise; run `examples/worker/` on the device you care about (its "Run both modes" button, or `window.runAll()`).

## Options

| Option | Type | Default | Meaning |
|---|---|---|---|
| `worker` | boolean | `false` | Run the core and the painter in a Web Worker. Anything that is not `true` or `false` throws: `nxaiTick: worker "yes" is not true or false`. |
| `onFrame` | `(ms) => void` | none | Called after each painted frame with the time it took where it ran (in the worker, the time in the worker). For monitoring. It must not call the chart. |

`chart.screenshot(options?)` returns a `Promise<Blob>`:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `type` | string | `'image/png'` | An image type the browser can encode, such as `'image/jpeg'` or `'image/webp'`. |
| `scale` | number above 0, at most 16 | the device pixel ratio | Pixels per CSS pixel. `scale: 2` on a chart 800 pixels wide gives an image 1,600 pixels wide. |

The picture is every layer of the chart composed, as it is painted once the calls you made so far are applied. It works in worker mode too (the worker composes it). It rejects when the chart is destroyed, when the browser cannot encode the type, or for a `scale` or `type` that is wrong: `nxaiTick: a screenshot needs a type such as 'image/png' and a scale above 0 and at most 16, not "image/png" and 0`. For several charts in one picture see [Show several charts in a grid](../95-ui/multi-chart.md).

## What is different in worker mode

- **Events arrive a moment later.** Crosshair, range and drawing events come through a message. Do not rely on an event being there in the same turn as the call.
- **Text is measured in the worker.** A web font the page loaded is not necessarily available to the worker. Use a system font (the default), or the chart's text will be measured with another font than the one painted.
- **Same API.** The calls are the same; the chart has the same methods in both modes.
- **No `Worker` or `OffscreenCanvas`: no worker.** The chart does not throw; it runs where it is. There is no event that tells you; compare the numbers of `onFrame`, or test `typeof OffscreenCanvas` yourself.

## Events

None of its own.

## Pitfalls

- **Expecting a faster chart.** The worker takes load off the page's thread; the chart's own frame is not shorter (0.6 ms against 0.4 ms in the table). If the page does nothing else, you will not see a difference.
- **Reading `onFrame` as the time the user waited.** It is the time of the chart's own work for a frame, not the time to the next screen refresh.
- **Taking a screenshot before the data is in.** The picture shows what is painted once the calls so far are applied. With a feed, wait for the promise of `setSymbol` before you ask for it.
- **A web font in worker mode.** See above.
- **Screenshots at a large `scale` of a big chart.** `scale: 16` on a full-screen chart is a very large image. Use the scale you need.

## Related

- [Show several charts in a grid](../95-ui/multi-chart.md)
- [Switch themes](themes.md)
- [Show the whole terminal in one call](../95-ui/terminal.md)
