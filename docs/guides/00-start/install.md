# Install the package

Get `@nxai/tick` running from a clone of the repository and open a chart in your browser.

## Example

<!-- example: examples/guides/smallest.html -->
```html
<div id="chart" style="height: 300px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  const chart = createChart(document.getElementById('chart'));
  const t = Date.UTC(2026, 0, 1); // milliseconds
  chart.setData([
    { time: t, open: 10, high: 12, low: 9, close: 11 },
    { time: t + 60_000, open: 11, high: 13, low: 10, close: 12 },
    { time: t + 120_000, open: 12, high: 12.5, low: 8, close: 9 },
  ]);
</script>
```

This is `examples/guides/smallest.html`. The two paths point at the built package inside the clone, so it only works from there.

## Steps

`@nxai/tick` is **not on npm yet**. Today you use it from a clone: `git clone https://github.com/rajabitr/nxaiTick.git`.

1. Install the tools. You need Node 22 or newer, pnpm 12, and Rust (the repository pins the toolchain in `rust-toolchain.toml`, and `rustup` installs it). The core is built for the `wasm32-unknown-unknown` target; if the build says the target is missing, run `rustup target add wasm32-unknown-unknown`.
2. In the root of the clone, run `pnpm install`, then `pnpm run build`. This writes `packages/tick/dist/index.js` and `packages/tick/dist/nxt.wasm`.
3. Serve the root of the clone. The page loads a module and a WebAssembly file, so it cannot be opened as a file:

   ```sh
   python3 -m http.server 8080
   ```

4. Open `http://localhost:8080/examples/guides/smallest.html`.

After the public release, the install line will be the one below. **It does not work yet.**

```sh
npm install @nxai/tick
```

The package will still ship `nxt.wasm` next to `index.js`. `createChart` finds it there by itself, so you pass nothing. To load it from another place, give its URL or bytes as the `wasm` option. The package exports the file as `@nxai/tick/nxt.wasm`.

## Result

A dark chart, 300 pixels high, with three candles, a price axis on the right and a time axis at the bottom. Move the mouse over it and a crosshair follows.

## Options

`createChart(container, { wasm?, theme?, fontFamily?, onFrame?, feed?, symbol?, interval?, timeZone? })`. Every option is optional. `createChart` returns the chart at once; it does not need `await`. `wasm` is where to find `nxt.wasm` (default: next to `index.js`). `theme`, `fontFamily` and `onFrame` are in [Switch themes](../20-chart/themes.md); `feed`, `symbol`, `interval` and `timeZone` are in [Understand the four feed functions](../10-data/feed-interface.md).

## Events

None. `onFrame` reports how long each painted frame took, for benchmarks. It is not an event stream.

## Pitfalls

- Opening the page from `file://` fails: the browser blocks the module and the fetch. Serve it.
- The chart takes its size from its container. A container with no height gives a chart of height 0 that draws nothing. Give it a height in CSS.
- `pnpm run build` needs Rust. If you only changed TypeScript, `pnpm --filter @nxai/tick build` rebuilds `index.js` alone and keeps the last `nxt.wasm`.

## Related

- [Mount a chart in a plain HTML page](first-chart-html.md)
- [Show candles from an array](static-data.md)
- [Examples in the repository](../../../examples/README.md)
