# Show the chart in React Native

`<NxaiChartView>` from `@nxai/tick-react-native`: the web chart in a WebView, with the props of `<NxaiChart>`.

## Example

<!-- example: examples/guides/react-native.tsx -->
```tsx
import { useMemo } from 'react';
import { binance } from '@nxai/tick/feeds/binance';
import { NxaiChartView } from '@nxai/tick-react-native';

export default function ChartScreen() {
  const feed = useMemo(() => binance(), []);
  const ema = useMemo(() => [{ id: 'ema', name: 'ema', params: { length: 50 } }], []);
  return (
    <NxaiChartView style={{ flex: 1 }} feed={feed} symbol="BTCUSDT" interval="15m" theme="dark" indicators={ema} />
  );
}
```

**This example is checked for API names only. It has not been run on a device or a simulator.** The checker confirms that `NxaiChartView` is an export of `@nxai/tick-react-native`. The bridge is tested in Node (`packages/tick-react-native/test/`): the page side runs the real web host and core in a fake browser, the React Native side runs `RemoteChart` and the view with a stand-in WebView, and the messages between them are real JSON strings. The chart page was also driven over `postMessage` in a desktop browser (`examples/react-native/bridge-in-browser.html`). An Expo app is in `examples/react-native/expo/`, with instructions; it was not run for this guide.

## Result

A chart of BTCUSDT fifteen-minute candles from Binance's public market data with a 50-bar EMA, filling the screen. The feed runs in React Native, where `fetch` and `WebSocket` exist; the chart runs in the WebView and asks for bars through the bridge.

## Install

1. Build the packages from a clone ([Install the package](../00-start/install.md)): `pnpm -r --filter './packages/*' build`. This also writes the chart page, `packages/tick-react-native/dist/page.js`.
2. Install `react-native-webview` in your app (`npx expo install react-native-webview` with Expo). It is not listed as a peer dependency of the package, so your package manager will not add it for you.
3. Make the packages reachable for Metro. The Expo example's `metro.config.js` maps `@nxai/tick`, `@nxai/tick-react` and `@nxai/tick-react-native` to the clone and turns on package `exports`.

## How it works

- The view renders a `WebView` whose `source` is one HTML string: the web host of `@nxai/tick`, the page side of the bridge, and `nxt.wasm` as base64. It loads nothing from the network. The page is about 870 KiB (346 KiB gzipped); most of it is the core.
- The props are diffed as in [Mount a chart in React](../00-start/first-chart-react.md); each change becomes one message. Messages leave in one batch per turn of the event loop. Each batch is versioned; the protocol is described in the package README.
- Events come back only for the handler props you pass. Crosshair and range events of one batch are merged into the last one.
- If the WebView loads the page again (its process was restarted, say), the view makes a new chart there with the current props.

## The ref

The `ref` is a `RemoteChart`. It has the methods of the web chart that the bridge carries; those that return a value there return a promise here:

<!-- example: examples/guides/react-native-ref.tsx -->
```tsx
import { useRef } from 'react';
import { Button, View } from 'react-native';
import { NxaiChartView, type RemoteChart } from '@nxai/tick-react-native';
import { type Bar } from '@nxai/tick';

export function LevelsChart({ bars }: { bars: Bar[] }) {
  const chart = useRef<RemoteChart>(null);
  const addLine = async () => {
    const last = bars[bars.length - 1];
    const id = await chart.current?.drawings.add('horizontal_line', [{ time: last.time, price: last.close }]);
    console.log('drawing', id, await chart.current?.drawings.export());
  };
  return (
    <View style={{ flex: 1 }}>
      <Button title="line at the last close" onPress={addLine} />
      <NxaiChartView ref={chart} style={{ flex: 1 }} data={bars} onAlert={(alert) => console.log(alert)} />
    </View>
  );
}
```

A drawing handle cannot cross the bridge, so `drawings.add` resolves with the drawing's id, and `drawings.update`, `lock`, `hide`, `select` and `setAlert` take the id first. `addIndicator` and `addCompare` return a handle at once; its `id` is filled in when the page answers.

## Not over the bridge

`registerIndicator` (a JavaScript indicator would have to run in the page), `detect`, the simulator of `@nxai/tick/sim`, the replay bar UI, and `onFrame`. Options that are functions or bytes (`wasm`, `detectWasm`, `onFrame`) are ignored: the page brings its own core.

## Pitfalls

- Give the view a size: `style={{ flex: 1 }}` in a parent that has one, or a height.
- Create the feed once (`useMemo`). A new feed object reloads the chart.
- Large `data` arrays are copied into JSON for the bridge. For history that grows, prefer a feed: the chart then asks for pages as it needs them.

## Related

- [Mount a chart in React](../00-start/first-chart-react.md)
- [Use a feed from Binance](../10-data/binance.md)
- [Move from the TradingView charting library](migrate-from-tradingview-library.md)
