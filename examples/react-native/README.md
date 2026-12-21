# React Native examples

## `expo/`: BTCUSDT on a phone

An Expo app with `<NxaiChartView>` from `@nxai/tick-react-native`: BTCUSDT from Binance's public market data (the `binance()` feed of `@nxai/tick/feeds/binance`, running in React Native), interval buttons, a theme toggle, RSI on and off, and "fit" through the ref.

**It has not been run.** No device, simulator or emulator was used when it was written, and its dependencies were not installed. The bridge it uses is tested in Node and in a desktop browser (below).

To run it:

1. In the root of the clone: `pnpm install` and `pnpm -r --filter './packages/*' build`. This writes `packages/tick-react-native/dist/page.js`, the chart page.
2. In this folder: `npm install`, then `npx expo install --fix` to align the versions with your Expo SDK.
3. `npx expo start`, then open it in Expo Go or a simulator (`i` for iOS, `a` for Android).

`metro.config.js` lets Metro take `@nxai/tick`, `@nxai/tick-react` and `@nxai/tick-react-native` from `../../../packages` (they are not on npm yet), with this app's React and React Native.

## `bridge-in-browser.html`: the bridge in a desktop browser

The chart page of the WebView (`packages/tick-react-native/dist/page.html`) in an iframe. The page around it plays React Native: it drives the chart with `RemoteChart` and the prop sync of `@nxai/tick-react/sync` over `postMessage`, and keeps a generated data feed on its side, with a live trade every second. The buttons change the theme, add or remove an RSI, and switch the symbol; the log shows the feed calls that crossed the bridge.

Build the packages, serve the root of the clone (`python3 -m http.server 8080`) and open `http://localhost:8080/examples/react-native/bridge-in-browser.html`.
