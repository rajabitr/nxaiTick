# M8 results

Measured on 2026-12-20 and 2026-12-21. Machine: Apple M4, 16 GB, macOS, Chromium at device pixel ratio 2, Node 22.

M8 has two halves. The packages that any React or React Native app can use live in this repository. The switch of one private product (bergix) from the TradingView library to nxaiTick lives in that product's repository, on a branch, and is summarised here without product details.

## Acceptance

The roadmap says: every bergix screen that shows a chart works on nxaiTick with the flag on; signals render the same shapes as before; the TradingView library is no longer loaded.

| Criterion | How it was checked | Result |
|---|---|---|
| The three strategy-chart screens run on nxaiTick with the flag on | The app builds with the flag on and off; the screens use one compatibility component with the old props. A local comparison page draws stored signals on both libraries side by side | Partly. The real screens were not opened: they need the product's servers and sign-in |
| Signals render the same shapes | Every stored sample signal goes through the real core with no rejection; every strategy and side pair draws; 5 strategy types compared by eye on the comparison page | Pass, with the old wrong shapes fixed instead of copied |
| The trading dashboard runs on nxaiTick | Its code is not tracked in the product's repository, so it was only read. The APIs it needs were added to nxaiTick in M9 (visible range, price range, layouts, layout events, order-line styles, drag confirmation, Stochastic RSI) | Not switched |
| The TradingView library is no longer loaded | With the flag on, the strategy screens do not load it. The dashboard still does | Partly |
| Backtest rules match the product's engine | The product's standalone simulator and `nxt compare` with the matching preset, on the BTCUSDT 1h fixture: 21 of 21 trades equal (entry and exit bars, prices, reasons) | Pass |

Nothing was pushed, merged or deployed in the product's repository. The flag is off by default.

## Packages

| Package | What it gives | Size (gzip) |
|---|---|---|
| `@nxai/tick-react` | `<NxaiChart>` with declarative props and event callbacks, `useNxaiChart`; safe under StrictMode and server rendering | 3,922 |
| `@nxai/tick-react-native` | `NxaiChartView` over a WebView, with a versioned JSON batch protocol; the chart page is self-contained | bridge 8,416; page 383,394 |

Checked: a React 19 StrictMode page (live theme, type, interval, indicators, signals, a dragged order line updating state, drawings restored after a reload); a Next.js 16 build whose server HTML is an empty box and whose chart renders in the browser; the React Native page driven over `postMessage` in a browser. Not checked: a device, a simulator, or an Expo run.

## Guides

`00-start/first-chart-react.md`, `00-start/first-chart-nextjs.md`, `90-platforms/react-native.md`, `90-platforms/migrate-from-tradingview-library.md` (with a runnable adapter from the old callback datafeed).
