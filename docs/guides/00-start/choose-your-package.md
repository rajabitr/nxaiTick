# Choose your package

Find the package and the guide that fit the place your chart will run.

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

This is the plain web case: `@nxai/tick`, a `<div>` and `createChart`. Every other row in the table below makes the same chart with a different package around it.

## Result

A chart of three one-minute candles in a page, as in [Install the package](install.md). Pick the row that matches your platform and follow its guide.

## The packages

None of them is on npm yet; use them from a clone of the repository ([Install the package](install.md)).

| You build | Use | What you get | Start here |
|---|---|---|---|
| A plain web page | `@nxai/tick` | `createChart`, the whole chart API, feeds (`@nxai/tick/feeds/binance`), drawings, indicators, replay and trading overlays | [Mount a chart in a plain HTML page](first-chart-html.md) |
| A web page with a ready screen: top bar, drawing toolbar, dialogs, several charts | `@nxai/tick` and `@nxai/tick-ui` | `mountTerminal` in one call; `mountLayout`, `<nxt-toolbar>` and `<nxt-top-bar>` for the parts; English and Persian | [Show the whole terminal in one call](../95-ui/terminal.md) |
| A React app | `@nxai/tick-react` | `<NxaiChart>` and `useNxaiChart`, over `@nxai/tick` | [Mount a chart in React](first-chart-react.md) |
| A Next.js app | `@nxai/tick-react` | The same, in a client component (the chart needs a browser, so server rendering skips it) | [Mount a chart in Next.js](first-chart-nextjs.md) |
| A React Native app (iOS, Android) | `@nxai/tick-react-native` | `<NxaiChartView>`: the web chart in a WebView, with the props of `<NxaiChart>` | [Show the chart in React Native](../90-platforms/react-native.md) |
| A Go program | `bindings/go`, package `nxaitick` | The native core and the backtester through cgo: data in, display commands and events out | [Use the core from Go](../90-platforms/go.md) |
| A Python program | `bindings/python`, package `nxaitick` | The same through `ctypes`, with no compiled extension | [Use the core from Python](../90-platforms/python.md) |
| An iOS or macOS app in Swift | `bindings/swift` | The same, as a Swift package | [Use the core from Swift](../90-platforms/swift.md) |
| An Android or JVM app in Kotlin | `bindings/kotlin` | The same, for Kotlin | [Use the core from Kotlin](../90-platforms/kotlin.md) |
| C, C++ or any language with a C foreign-function interface | `include/nxaitick.h` and `include/nxaitick_sim.h` | The ten-function C interface of the core, which the other bindings are built on | [Write a host for a new platform](../90-platforms/write-a-host.md) |

## What differs between them

- **Who draws.** The web packages draw the chart for you on canvases. The Go, Python, Swift, Kotlin and C bindings run the **core** only: you give it bars and input, and it gives back **display commands** (rectangles, lines, text) that your program paints with its own graphics. The rows above that are not web do not include a UI.
- **Where the UI is.** `@nxai/tick-ui` is a set of custom elements (`<nxt-toolbar>`, `<nxt-top-bar>`) and functions. It works with plain web pages. In React and Next.js, mount it inside an effect, on a `<div>` ref; there is no React wrapper for it yet. It is not available in React Native.
- **How much of the API.** The chart methods (`setType`, `setVisibleRange`, `saveLayout`, indicators, drawings) are those of `@nxai/tick`. `<NxaiChart>` passes the common ones as props and gives you the chart itself through a ref, so the rest is reachable. In React, the `type` prop takes only a type name; for options of a derived type such as Renko, call `ref.current.setType('renko', { box: 2 })` ([Build Renko, Kagi, Line Break and Point & Figure charts](../20-chart/chart-types-derived.md)).
- **Data.** Every web package takes the same `feed` and `setData`. The other bindings take bars you pass in.

## Events

None.

## Pitfalls

- **Choosing a binding to get a UI.** The Go, Python, Swift, Kotlin and C bindings draw nothing. If you want a ready chart screen in a mobile app, use React Native's WebView, or write a painter for the commands ([Write a host for a new platform](../90-platforms/write-a-host.md)).
- **Server rendering.** `createChart` needs a browser. In Next.js, make the chart component a client component and mount it after the page loads.
- **Mixing versions.** The packages of one clone go together. Do not combine a `@nxai/tick-ui` from one build with a `@nxai/tick` from another.

## Related

- [Install the package](install.md)
- [Chart, pane, series, scale, drawing: the five words to know](concepts.md)
- [Show candles from an array](static-data.md)
- [Move from the TradingView charting library](../90-platforms/migrate-from-tradingview-library.md)
