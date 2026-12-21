# Changelog

All notable changes to nxaiTick are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows [semantic versioning](docs/versioning.md).

## 0.1.0 — unreleased

The first public release. Until it is tagged, every version number in the repository is `0.0.0` and the binary protocol is at version 0, which may change between any two commits. At the release the protocol becomes version 1 (see [versioning](docs/versioning.md)). What follows is what exists; the measurements behind each item are in the milestone results.

### Core

- One Rust core that holds all chart state and returns display lists for a host to paint; it builds to WebAssembly and to a native library with a C ABI (`include/nxaitick.h`). [M0](docs/plans/m0-spike-findings.md), [M1](docs/plans/m1-results.md)
- Fourteen chart types, including Renko, Kagi, Line Break and Point & Figure; panes; linear, log, percent and indexed price scales; a Gregorian or Jalali time axis.
- 22 built-in indicators checked against naive recomputation (worst relative error 2.9e-12), plus Stochastic RSI, and custom indicators in JavaScript or Rust. [M3](docs/plans/m3-results.md)
- 86 drawing tools and 5 cursor tools, each created by code, by pointer and by finger, with undo, redo, magnet and a JSON save format. [M4](docs/plans/m4-results.md), [M5](docs/plans/m5-results.md)
- Signal overlays through a mapping table the application supplies, alerts on line-like drawings, and automatic detection of trend lines, channels, triangles, swings and levels. [M5](docs/plans/m5-results.md)
- Bar replay with sub-bar simulation: replaying a series gives the same bars, indicator values and alerts as loading it live. [M6](docs/plans/m6-results.md)
- Speed, memory and size budgets in `bench/budgets.json`, checked in CI.

### Web

- `@nxai/tick`: `createChart` for plain pages, with Canvas 2D or WebGL2 painting, on the page's thread or in a Web Worker. [M1](docs/plans/m1-results.md)
- Data feeds behind a four-function interface, with adapters for Binance (spot and USD-M), Hyperliquid, any REST + WebSocket API, UDF and CSV; history paging, reconnects and gap filling. [M2](docs/plans/m2-results.md)

### UI

- `@nxai/tick-ui`: a full terminal in one call (top bar, drawing toolbar, dialogs, object tree, multi-chart layouts), depth of market and watchlist components, themes, English and Persian (right to left, Jalali dates). [M9](docs/plans/m9-results.md)

### React and React Native

- `@nxai/tick-react`: `<NxaiChart>` for React and Next.js. [M8](docs/plans/m8-results.md)
- `@nxai/tick-react-native`: `<NxaiChartView>`, which runs the chart in a WebView and drives it over a JSON bridge. [M8](docs/plans/m8-results.md), [M9](docs/plans/m9-results.md)

### Native and bindings

- C headers for the chart core and the simulator, and hosts for Go, Python, Swift and Kotlin. One conformance suite of 15 cases (commands, display lists and events) passes on every host. [M9](docs/plans/m9-results.md)
- The `nxt` command line, which runs the same backtests natively with byte-identical reports.

### Backtesting

- A paper broker and a backtester with fill policies, leverage, costs and a metrics report, in a module of its own (`nxt-sim.wasm`) that never enters the chart core. Strategies come built in, in JavaScript, or in Rust; sweeps and multi-timeframe runs are supported. [M7](docs/plans/m7-results.md)
- Trades, orders and an equity curve draw on the chart; the same backtest gives the same report on every platform.

### Docs

- One guide per task under `docs/guides/`, each with an example that CI compiles and runs, and the protocol specifications under `docs/reference/`.
- A static documentation site (`pnpm run docs:build`) and an example gallery (`examples/index.html`).
- Release files: this changelog, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and the [versioning policy](docs/versioning.md). Plan: [M10](docs/plans/2026-12-20-m10-release.md).
