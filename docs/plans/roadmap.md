# nxaiTick roadmap

Milestones are in build order. Each one ends with something usable, a set of guides, and tests that keep it working. No dates are given: sizes are not estimated yet, and the first milestone includes the spikes needed to estimate the rest.

A milestone is **done** when its acceptance criteria pass in CI, its guides are written, and every guide example runs in CI.

Before work starts on a milestone, a detailed task-by-task implementation plan is written for it in `docs/plans/`.

## M0. Foundations

Build the skeleton and remove the biggest unknowns.

- Rust workspace, package workspace, CI, formatting, linting, license files.
- Protocol v0: command, display-list and event encodings, written down in `docs/reference/protocol.md`.
- ABI skeleton with one command and one draw primitive working end to end.
- Benchmark harness and the first CI budget gate (binary size).
- **Spikes:** zero-copy display list from WebAssembly to Canvas; text measurement through the host; embedding the WebAssembly core from Go; a size check against the 250 KB budget.

Acceptance: a browser page draws a rectangle that the Rust core asked for. Budgets in the design are confirmed or revised once, with numbers.

Guides: architecture overview, protocol spec, contributing.

## M1. First chart

- Columnar series storage, time index, linear price scale, bar-indexed time axis.
- Candles and volume, grid, axes, last-price tag, crosshair with OHLC readout.
- Pan, zoom, pinch-zoom, auto-fit, resize, device-pixel-ratio handling.
- Canvas 2D painter with layers and dirty flags. Dark and light themes.
- `createChart(el, options)` with static data.

Acceptance: 100,000 bars pan and zoom at 60 frames per second on a mid-range laptop. First paint and memory budgets pass.

Guides: install, first chart (plain HTML, React, Next.js), load static data, themes, navigation.

## M2. Live data and feeds

- `DataFeed` interface, history paging on scroll, live tick and bar ingestion.
- Candle building from ticks, resampling to any timeframe, symbol and interval switching.
- Sessions, timezones, gaps, stale-data state, reconnect with backoff.
- Adapters: Binance, Hyperliquid, generic REST + WebSocket, UDF-compatible, CSV file.

Acceptance: a live Binance and a live Hyperliquid chart run for 24 hours with no memory growth beyond new bars and no missed or duplicated candle.

Guides: feed interface, one guide per adapter, write your own adapter, history paging, timeframes, sessions and timezones.

## M3. Panes, chart types and indicators

- Multiple panes, left and right price scales, logarithmic, percent and indexed scales.
- Chart types: candles, hollow candles, bars, line, step line, area, baseline, high-low, columns, Heikin Ashi.
- Indicator engine with O(1) updates. The first 22 indicators from the design.
- Custom indicators in Rust and in the host language. Compare-symbol overlay.

Acceptance: every indicator matches its reference vectors. Adding ten indicators keeps the frame budget.

Guides: chart types, panes and scales, add an indicator, one guide per indicator, write a custom indicator, compare symbols.

## M4. Drawings I

- Drawing engine: anchors, handles, hit-testing, select, move, edit, delete, clone, lock, hide, z-order, magnet, undo/redo.
- Create by pointer and by code. Style properties. Drawing events. Save and load as JSON.
- Tools: all lines, shapes and annotations, the cursor tools, plus `fib_retracement`, `long_position`, `short_position` and `measure` (51 tools).

Acceptance: every tool passes create, edit, hit-test, serialize and golden-frame tests. This milestone covers every OpenTick drawing tool.

Guides: drawings overview, create by code, style, events, save and load, magnet, one guide per tool.

## M5. Drawings II and signals

- Remaining tools: Fibonacci, pitchforks, Gann, patterns, Elliott waves, cycles, trading and measuring tools (40 tools).
- Signal overlay: map a signal type to a tool and style, draw from a points payload, entry/SL/TP levels.
- Alerts on lines: a line can fire an event when price crosses it.

Acceptance: all 91 catalog tools pass the same tests as M4. A bergix signal payload renders through the overlay with a mapping table and no bergix-specific code in the core.

Guides: one guide per tool, signal overlay, entry/SL/TP levels, alerts.

## M6. Replay

- Replay driver: start at a bar, play, pause, step, seek, speed.
- Sub-bar simulation from a lower timeframe.
- Indicators, alerts and drawings behave during replay as they do live.
- Replay controls in the UI package.

Acceptance: replaying a range produces the same indicator values and alerts as loading that range live. Stepping is instant on a 100,000-bar series.

Guides: start a replay, control it by code, sub-bar simulation.

## M7. Simulated broker and backtest

- Simulated broker: order types, fills, fees, spread, slippage, margin, SL/TP, trailing, partial close.
- Paper trading on a live or replayed chart, with order and position lines that can be dragged.
- Strategy runtime in Rust and in the host language. Signal-list resolution.
- Metrics, JSON and HTML reports, parameter sweeps, the `nxt` command-line tool.
- Visual backtest: trades on the chart, jump to trade, replay a finished run.

Acceptance: native and WebAssembly runs are byte-identical. The conservative preset reproduces bergix's Go engine trades on the same data. Throughput budget passes.

Guides: paper trading, first backtest, strategy API, fills and costs, metrics, reports, visual backtest, command line, multi-timeframe strategies.

## M8. bergix integration

- `@nxai/tick-react` component that accepts the props of bergix's current `TradingChart`.
- The bergix feed adapter, kept in the bergix repository.
- The bergix mapping table for the signal overlay.
- `@nxai/tick-react-native` WebView bridge for the Expo apps.
- Trading dashboard switch. Rollout behind a feature flag, then removal of the TradingView library.
- Optional: headless chart images for Telegram signals.

Acceptance: every bergix screen that shows a chart works on nxaiTick with the flag on. Signals render the same shapes as before. The TradingView library is no longer loaded.

Guides: migrate from the TradingView library, React Native, bergix adapter notes (in the bergix repository).

## M9. More platforms and UI

- `@nxai/tick-ui`: drawing toolbar, timeframe selector, indicator dialog, settings dialog, multi-chart layouts, screenshot export, locales with RTL.
- Web Worker mode with OffscreenCanvas. Optional WebGL2 painter.
- Swift and Kotlin bindings. React Native native core with a Skia painter.
- Go and Python bindings.
- Renko, Kagi, Line Break and Point & Figure chart types. Depth-of-market and watchlist widgets.

Acceptance: each host passes the shared golden-frame suite.

Guides: one guide per platform, write a new host, UI components, worker mode.

## M10. Public release

Triggered when the project is complete and usable.

- Audit: no TradingView code, no bergix secrets or internal URLs, licenses and third-party notices in place.
- Re-read the TradingView license agreement signed in 2022 for any clause that affects publishing a charting product.
- Documentation site, example gallery, changelog, versioning policy, security policy.
- Create the public GitHub repository `nxaiTick`, push the history, enable CI.
- Deploy the demo and docs site. Publish the npm packages and the crates.

Acceptance: a new user follows the install guide from the public repository and has a live chart running without help.

The repository is created only after the user confirms the owner account, the license and what is deployed.
