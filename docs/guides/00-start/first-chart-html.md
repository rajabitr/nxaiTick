# Mount a chart in a plain HTML page

Put a candlestick chart in a `<div>` with one module script and no build tool.

## Example

<!-- example: examples/guides/first-chart.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  const chart = createChart(document.getElementById('chart'));
  const bars = Array.from({ length: 300 }, (_, i) => {
    const open = 100 + 10 * Math.sin(i / 20), close = open + 3 * Math.sin(i * 1.7);
    return { time: Date.UTC(2026, 0, 1) + i * 60_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close };
  });
  chart.setData(bars, { interval: '1m' });
</script>
```

The file is `examples/guides/first-chart.html`. Serve the repository root and open it (see [Install the package](install.md)). The `import` path is the one that works inside a clone. Once the package is on npm, you will write `import { createChart } from '@nxai/tick'` and your bundler or an import map will resolve it.

## Result

A dark chart 400 pixels high with 300 one-minute candles, a price axis on the right and a time axis at the bottom. It shows the last 150 bars or so; drag to see the rest.

## Options

| Option | Type | Default | Meaning |
|---|---|---|---|
| `wasm` | bytes, URL, `Response` or a promise of one | `nxt.wasm` next to `index.js` | Where the core is. Leave it out when the file sits next to `index.js`, as it does in `dist/`. Set it when your server puts the file elsewhere. |
| `theme` | `'dark'` or `'light'` | `'dark'` | The palette. |
| `fontFamily` | string | a system interface font | CSS font family of all text. |
| `onFrame` | `(ms: number) => void` | none | Called after each painted frame with the script time in milliseconds. |

`createChart` is synchronous: it returns the chart at once and loads the WebAssembly core in the background. Everything you call before the core is loaded (`setData`, `setTheme`, `fit`) waits and is applied in order when it is. `chart.ready` is a promise that resolves after the first frame is painted. You rarely need it; `await chart.ready` if you must know the chart is on screen, and it rejects if the core cannot be loaded. `await createChart(...)` still works, because awaiting a value that is not a promise gives the value back, but it is no longer needed.

The core must be reachable. With no `wasm` option, the chart fetches `nxt.wasm` from the folder `index.js` was loaded from. To load it from somewhere else, pass its URL: `createChart(el, { wasm: '/assets/nxt.wasm' })`, or its bytes. A core that cannot be loaded rejects `chart.ready` and fires the `error` event (listen with `chart.on('error', handler)`).

`createChart` must run in a browser (it needs `document`, `ResizeObserver` and `requestAnimationFrame`), or it throws.

## Events

`chart.on(name, handler)` returns a function that removes the handler. There are three events:

| Event | Value | When |
|---|---|---|
| `range` | `{ from, to, firstIndex, lastIndex }` | The visible part of the series changed: the user panned or zoomed, or new data arrived. `from` and `to` are the times of the first and last visible bars. |
| `feedState` | `'live'`, `'stale'`, `'reconnecting'` or `'ended'` | A data feed changed state. See [Handle disconnects and stale data](../10-data/reconnect.md). |
| `error` | `Error` | Something failed with no caller to throw to: the core did not load, a feed request failed. With no `error` handler, the error goes to `console.error`. |

See [Pan, zoom and fit](../20-chart/time-navigation.md) for what the user can do with the pointer.

## Pitfalls

- Do not wait for the chart before you use it. Calls made while the core loads are queued and applied in order. The one thing that does not wait is input: a pointer event before the core is ready is dropped.
- Nothing is on screen until the core has loaded. If the chart stays blank, look in the console and the network tab for `nxt.wasm`, or listen to `chart.on('error', ...)`.
- The container needs a height. The width is the container's width. If the container is resized, the chart follows.
- Call `chart.destroy()` before you remove the container from the page. It removes the chart's listeners and frees the core.

## Related

- [Show candles from an array](static-data.md)
- [Chart, pane, series, scale, drawing: the five words to know](concepts.md)
- [Mount a chart in React](first-chart-react.md)
