# @nxai/tick-react-native

The `@nxai/tick` chart in React Native, through a WebView: `<NxaiChartView>` takes the props of `<NxaiChart>` (`@nxai/tick-react`) and drives a chart page in `react-native-webview` with JSON messages. A native module is planned separately; this package is the bridge.

```tsx
import { NxaiChartView } from '@nxai/tick-react-native';

<NxaiChartView style={{ flex: 1 }} feed={feed} symbol="BTCUSDT" interval="15m" theme="dark" />;
```

The guide is [Show the chart in React Native](../../docs/guides/90-platforms/react-native.md). An Expo app is in [examples/react-native/expo](../../examples/react-native/expo/).

**Status:** tested in Node (both ends of the protocol, the page side on the real web host and core in a fake browser) and in a desktop browser (the page in an iframe, driven over `postMessage`). It has not been run on a device or a simulator.

## Install

Install `react-native-webview` in your app. It is required but not listed as a peer dependency: pnpm would otherwise install React Native into this repository's workspace. `react` 18 or newer.

## API

- `NxaiChartView`: the view. Props: those of `<NxaiChart>` (`symbol`, `interval`, `feed`, `data`, `theme`, `indicators`, `signals`, `signalMap`, `drawings`, `trading`, the event handlers, …), and `style`, `webViewProps` (more props for the WebView) and `options` (`fontFamily`, `initialBars`, `pageBars`, `staleAfterMs`). Its `ref` is the `RemoteChart`.
- `RemoteChart`: the chart's methods as messages. Methods that return a value on the web return a promise here (`values`, `setSymbol`, `drawings.export`, `drawings.add`, which resolves with the id). `addIndicator` and `addCompare` return a `RemoteHandle` (`set`, `style`, `remove`, `values`).
- `createNxaiChartView(WebView, html)`: the view around another WebView component or another page.
- `CHART_PAGE_HTML`: the page. `PROTOCOL_VERSION`: `1`.
- `@nxai/tick-react-native/bridge`: both ends without React Native (`startPage`, `RemoteChart`, `encodeBatch`, `decodeBatch`), for tests and other hosts. `@nxai/tick-react-native/page.html`: the page as a file.

## The page

`pnpm build` runs `tsc`, then `scripts/build-page.mjs`, which bundles the web host of `@nxai/tick` and the page side of the bridge with esbuild (one script, about 115 KiB minified) and inlines `nxt.wasm` as base64. The page is about 870 KiB, 346 KiB gzipped, and loads nothing from the network. It is written to `dist/page.html` and, as a string, to `dist/page.js`.

## The protocol

Each message between React Native and the page is one **batch**, a JSON string:

```json
{"nxt":1,"m":[{"t":"create","options":{"theme":"dark"},"feed":true},{"t":"call","path":"setInterval","args":["1h"],"id":4}]}
```

`nxt` is the protocol version. An end that receives another version reports an error and ignores the batch. Each side collects its messages and sends them in one batch per turn of the event loop. React Native sends with `injectJavaScript` (`window.__nxaiTick.receive(json)`); the page sends with `window.ReactNativeWebView.postMessage(json)`, or to its parent window when it is in an iframe.

Values that JSON cannot carry are wrapped in an object with one `$` key: `{"$n":"NaN"}` (also `"Infinity"`, `"-Infinity"`), `{"$h":3}` for a handle made by an earlier call, `{"$feed":1}` for the feed of the React Native side, and `{"$error":{"name":…,"message":…,…}}` for an error. Typed arrays travel as arrays, dates as milliseconds, and an argument left out in the middle (`null` in JSON) as `undefined`.

### React Native to the page

| `t` | Fields | Meaning |
|---|---|---|
| `create` | `options`, `feed` | Creates the chart, once per page load and first. `options`: `theme`, `timeZone`, `symbol`, `interval`, `fontFamily`, `initialBars`, `pageBars`, `staleAfterMs`. With `feed: true` the chart's feed is the React Native side's (below). |
| `call` | `path`, `args`, `id?`, `ret?`, `handle?` | Calls a chart method by path. With `id`, the page answers with `result`. With `ret`, the handle the call returns is kept under that number. `handle` names the handle of a `handle.*` call. |
| `on`, `off` | `event` | Starts or stops sending a chart event (`range`, `crosshair`, `drawing:created`, …). |
| `feedResult` | `id`, `ok`, `value` or `error` | The answer to a `feedCall`. |
| `feedData`, `feedState` | `sub`, `data` or `state` | Live data (a bar or a trade) and feed state for subscription `sub`. |
| `destroy` | | Destroys the chart. |

The paths a `call` may name: `setData`, `setSymbol`, `setInterval`, `setTimeZone`, `setFeed`, `setTheme`, `setType`, `setStyle`, `addPane`, `removePane`, `setPaneWeights`, `addIndicator`, `addCompare`, `values`, `fit`, `redraw`, `scale.setMode` (`side`, `pane`, `mode`); `signals.setMap`, `signals.set`, `signals.clear`; `drawings.setTool`, `drawings.add` (answers with the id), `drawings.remove`, `drawings.clear`, `drawings.undo`, `drawings.redo`, `drawings.setMagnet`, `drawings.export`, `drawings.import`, `drawings.setDefaults`, `drawings.removeAlert`; `drawing.update`, `drawing.lock`, `drawing.hide`, `drawing.select`, `drawing.toFront`, `drawing.toBack`, `drawing.setAlert` (the drawing id first); `trading.setOrder`, `trading.removeOrder`, `trading.setPosition`, `trading.removePosition`, `trading.setTrades`, `trading.clear`; `replay.start`, `replay.stop`, `replay.play`, `replay.pause`, `replay.step`, `replay.back`, `replay.seek`, `replay.pick`; `handle.set`, `handle.style`, `handle.remove`, `handle.values`. Any other path is refused with an error.

### The page to React Native

| `t` | Fields | Meaning |
|---|---|---|
| `hello` | `version` | The page is loaded and listening. Sent again if the WebView loads the page again; the view then makes a new chart there. |
| `ready` | | The chart painted its first frame with the core loaded. |
| `result` | `id`, `ok`, `value` or `error` | The answer to a `call` with an `id`. |
| `event` | `event`, `value` | A subscribed chart event. Within one batch only the last `crosshair` and the last `range` are kept. |
| `error` | `error` | A problem tied to no call: an unreadable batch, a chart that failed to load. |
| `feedCall` | `id`, `method`, `args` | The chart calls the feed: `resolveSymbol`, `getBars` (the request without its abort signal) or `searchSymbols`. |
| `feedCancel` | `id` | The chart no longer wants that answer; React Native aborts the `getBars` signal. |
| `feedSubscribe`, `feedUnsubscribe` | `sub`, `request` | The chart starts or stops live data. |

## Not over the bridge

`registerIndicator`, `detect`, the simulator, the replay bar UI and `onFrame`; options that are functions or bytes.

## Tests

`pnpm test`: the protocol and the React Native side's encoder; both ends together, with the page on the real web host and core in the fake browser of `packages/tick/test/helpers.mjs` (data, `values` with NaN, events, drawings, a feed on the React Native side with live data and a symbol change, refused calls, version mismatch, destroy); and the view with a stand-in WebView (react-test-renderer): props to messages, one call per changed prop, a page that loads again, strict mode.
