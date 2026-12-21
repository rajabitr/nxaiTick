# nxaiTick design

Date: 2026-12-20. Status: proposed, awaiting approval.

## 1. Goal

Build an original charting system that:

- is very fast and uses little memory;
- connects to any broker or exchange API with a small adapter;
- replaces the TradingView library inside bergix (web, mobile, trading dashboard);
- replays candles and runs backtests with the same logic the live chart uses;
- offers every drawing tool found in TradingView's library and in OpenTick;
- runs on every platform: web, mobile apps, desktop apps, servers;
- ships a guide for every task, from mounting a chart to drawing each shape;
- is simple to start with and deep when needed;
- is released as a public repository when complete.

## 2. Decisions already made

| Decision | Choice | Reason |
|---|---|---|
| Core language | Rust, compiled to WebAssembly and to native code | One implementation for every platform; chart and backtest always produce the same numbers |
| Documentation language | English | The project will be public |
| Reference projects | Ideas only, no copied code | See [references-and-clean-room.md](references-and-clean-room.md) |

## 3. Architecture

### 3.1 The core computes, the host paints

```
            ┌──────────────────────── HOST (thin, per platform) ───────────────────────┐
 broker ──► │ DataFeed adapter ──► commands ──┐                    ┌──► Painter ──► screen │
 user   ──► │ input events    ──► commands ──┤                    │                      │
            └────────────────────────────────┼────────────────────┼──────────────────────┘
                                             ▼                    │
            ┌──────────────────────── CORE (Rust, one for all) ───┴──────────────────────┐
            │ series · scales · indicators · drawings · replay · sim · backtest · scene  │
            │                  returns: display list + events                             │
            └────────────────────────────────────────────────────────────────────────────┘
```

The core owns all state. A host does three things:

1. sends **commands** (set data, append tick, pointer moved, add drawing, start replay);
2. paints the **display list** the core returns;
3. reacts to **events** the core returns (drawing created, alert fired, need more history).

Because of this split, supporting a new platform means writing a painter of about a dozen primitives. Chart logic is never rewritten. OpenTick had to write its engine twice, once in Rattle and once in JavaScript; this design removes that duplication.

### 3.2 One stable binary interface

Every host talks to the core through one C ABI and one binary protocol.

- **Commands in:** a byte buffer of tagged, length-prefixed messages.
- **Display list out:** a byte buffer of draw commands, read in place by the host with no copy. In the browser this is a typed-array view over WebAssembly memory.
- **Events out:** a byte buffer of tagged messages.
- **Bulk data:** the host writes candles straight into a buffer the core allocated, so a 100,000-bar history load is one memory copy.

The protocol is versioned and documented in `docs/reference/protocol.md`. Anyone can write a host in any language from that document alone.

### 3.3 Display list

The display list uses high-level batch primitives so painters stay small and fast:

`CandleBatch`, `BarBatch`, `Polyline`, `Area`, `RectBatch`, `Path` (lines, arcs, béziers), `Text`, `Image/Icon`, `Clip`, `Layer`.

The scene is split into layers: grid, series, indicators, drawings, overlay (crosshair and drag previews). Each layer carries a dirty flag. Moving the crosshair repaints only the overlay layer.

Text needs the host, because fonts differ per platform. The host answers `measure_text(font, string)`; the core caches results. Axis labels are mostly digits, so the cache warms within a few frames.

### 3.4 One clock, three drivers

```
 Live driver     ─┐
 Replay driver   ─┼──► bar/tick stream ──► series ──► indicators ──► alerts, sim broker, strategies
 Backtest driver ─┘
```

Live data, replay and backtest are three sources for the same stream. Replay is the live pipeline fed from history with a controllable clock. Backtest is replay at full speed with rendering switched off and a strategy attached. A fill rule, an indicator value or an alert cannot differ between the three, because there is only one implementation.

## 4. Core components

Each is a Rust crate with no dependency on a platform.

| Crate | Responsibility |
|---|---|
| `nxt-protocol` | The wire format: command decoding and display-list encoding. No `unsafe`. Split out so `nxt-scene` can build display lists without depending on the ABI |
| `nxt-core` | Columnar candle and tick storage, time index, resampling to any timeframe, sessions and timezones, price and time scales |
| `nxt-indicators` | Indicator library. Every indicator updates in O(1) per new tick and can recompute a range |
| `nxt-drawings` | Drawing model, tool definitions, geometry, hit-testing, handles, magnet, undo/redo, serialization |
| `nxt-scene` | Panes, layout, chart types, interaction state machine (pan, zoom, select, drag), display-list builder |
| `nxt-replay` | Replay driver: start at a bar, play, pause, step, seek, speed, sub-bar simulation |
| `nxt-sim` | Simulated broker: order types, fills, fees, slippage, spread, margin, SL/TP. Fixed-point money |
| `nxt-backtest` | Strategy runtime, metrics, reports, parameter sweeps |
| `nxt-abi` | The C ABI. Contains no `unsafe` code beyond the attribute that exports a function |
| `nxt-wasm` | The core as a WebAssembly module: a `cdylib`-only wrapper around `nxt-abi`, so link-time optimization applies |
| `nxt-cli` | Backtest runner, headless chart rendering to PNG/SVG, data import tools |

### 4.1 Data storage

- Struct-of-arrays in fixed-size chunks: one array each for time, open, high, low, close, volume. Appending never moves old data.
- Default columns are 64-bit floats. A compact mode stores prices as integer multiples of the instrument's tick size and time as an offset from the chunk start.
- Time lookup is a binary search over chunk headers and then inside one chunk.
- Higher timeframes are resampled from the base timeframe on demand and cached, so an adapter only has to supply one timeframe.

### 4.2 Time and price axes

- The time axis is indexed by bar, not by wall-clock time, so weekends and session gaps take no space.
- Drawings are anchored in (time, price). They stay on the level they mark when the timeframe changes.
- Anchors to the right of the last bar are extrapolated from the interval and the session calendar.
- Price scales: linear, logarithmic, percent, indexed to 100. Each pane has left and right scales with auto-fit.

### 4.3 Rendering cost

Only visible bars are processed. When bars are narrower than one pixel, the core aggregates them into one min/max column per pixel. Frame cost therefore depends on the pixel width of the chart, not on how many bars are loaded.

### 4.4 Chart types

Candles, hollow candles, OHLC bars, line, step line, area, baseline, high-low, columns, Heikin Ashi first. Renko, Kagi, Line Break and Point & Figure follow in a later milestone, because they change the time axis itself.

### 4.5 Indicators

First set: SMA, EMA, WMA, VWAP, Bollinger Bands, RSI, MACD, Stochastic, ATR, Ichimoku, Volume, ADX, CCI, OBV, SuperTrend, Parabolic SAR, Donchian, Keltner, MFI, Williams %R, Pivot Points, Volume Profile.

Custom indicators can be written in Rust (a trait) or in the host language (a callback that receives bars and returns plots).

### 4.6 Drawings

All tools are listed in [drawing-tools-catalog.md](drawing-tools-catalog.md).

A drawing is `{id, tool, anchors[(time, price)], style, text, locked, visible, z, pane}`. A tool definition declares its anchor count, builds geometry from anchors, hit-tests a point, and exposes a property schema. About ninety tools are built from a few shared pieces: segment/ray/line, polygon, ellipse and arc, bézier curve, text box, and level set (for Fibonacci-style tools). This keeps the code small.

Every tool can be created by the user with a pointer and by code with one call. Drawings serialize to versioned JSON.

### 4.7 Signals overlay

bergix draws strategy signals from a payload of numbered points chosen by a strategy id. nxaiTick provides a generic signal overlay: a table maps a signal type to a tool and a style, and `chart.signals.draw(signals)` renders them. The bergix strategy table is supplied as configuration from the bergix repository and is not part of the public core.

### 4.8 Replay

Start at any bar, hide everything after it, then play, pause, step, seek or change speed. With sub-bar simulation enabled, a 1-hour candle forms from its 1-minute bars instead of appearing complete. Indicators, alerts and the simulated broker run during replay exactly as they do live.

### 4.9 Simulated broker and backtest

- **Orders:** market, limit, stop, stop-limit, SL/TP, trailing stop, partial close.
- **Costs:** fees, spread, slippage, margin and leverage. Money is fixed-point, so balances never drift.
- **Fill policy is configurable.** The conservative preset matches bergix's current engine: decisions use closed candles only, entry is at the next candle's open, and a bar that touches both TP and SL counts as a loss.
- **Strategies:** Rust (fastest), host-language callbacks (JavaScript/TypeScript), or a list of recorded signals with entry/SL/TP to resolve against history.
- **Output:** trade list, equity curve, win rate, profit factor, expectancy, max drawdown, Sharpe, Sortino, CAGR, exposure. Reports as JSON and HTML.
- **Visual backtest:** trades are plotted on the chart, each trade can be jumped to, and a finished backtest can be replayed bar by bar.
- **Determinism:** the same inputs give byte-identical results on every platform. CI checks native against WebAssembly.

## 5. Hosts and platforms

| Platform | Package | Approach |
|---|---|---|
| Web | `@nxai/tick` | WebAssembly core, TypeScript wrapper, Canvas 2D painter. Optional Web Worker mode with OffscreenCanvas. Optional WebGL2 painter later |
| React / Next.js | `@nxai/tick-react` | A component over `@nxai/tick` |
| React Native / Expo | `@nxai/tick-react-native` | First a WebView bridge, which works with the `react-native-webview` bergix already ships. Later a native core with a Skia painter |
| iOS / Android | `bindings/swift`, `bindings/kotlin` | Native library with a platform painter |
| Desktop | — | Tauri and Electron use the web package. Native Rust apps use the crates directly |
| Server | `nxt-cli` | Backtests and headless chart images (for example, a chart PNG attached to a Telegram signal) |
| Go | `bindings/go` | Embed the WebAssembly core through a pure-Go runtime, or call the CLI. To be validated by a spike |
| Python | `bindings/python` | Native library for research notebooks |

Chart chrome (drawing toolbar, timeframe selector, indicator dialog, settings dialog) lives in `@nxai/tick-ui` as framework-neutral web components. The core stays headless, so an app can use the ready-made UI or build its own.

## 6. Connecting a broker

A data feed is four functions:

```ts
interface DataFeed {
  resolveSymbol(symbol: string): Promise<SymbolInfo>;      // tick size, session, timezone
  getBars(req: BarsRequest): Promise<Bar[]>;               // history, paged
  subscribe(req: StreamRequest, onData: (d: Tick | Bar) => void): Unsubscribe;
  searchSymbols?(query: string): Promise<SymbolInfo[]>;    // optional
}
```

A feed may deliver ticks or bars. The core builds candles from ticks and resamples timeframes, so an adapter does not have to.

Trading is a separate, optional interface (`BrokerAdapter`: place, cancel, modify, positions, orders, events). With it, order and position lines appear on the chart and can be dragged.

Planned adapters: Binance, Hyperliquid, generic REST + WebSocket (configured by URL templates), UDF-compatible servers, CSV/Parquet files, and the built-in simulated broker. The bergix adapter lives in the bergix repository.

## 7. Public API

Three levels. Most users only need the first.

```ts
// Level 1: one line
const chart = await createChart(el, { symbol: 'BTCUSDT', interval: '15m', feed: binance() });

// Level 2: objects
chart.addIndicator('rsi', { length: 14 });
chart.draw('trend_line', [{ time: t1, price: p1 }, { time: t2, price: p2 }], { color: '#3b82f6' });
chart.replay.start(t1); chart.replay.play({ speed: 4 });
const result = await chart.backtest(strategy, { from, to, fees: 0.0004 });

// Level 3: extension points
registerTool(myTool); registerIndicator(myIndicator); createChart(el, { painter: myPainter });
```

Chart state (drawings, indicators, settings) saves and loads as versioned JSON through a storage adapter.

## 8. Performance budgets

These are **targets**, not measurements. Each becomes a benchmark in `bench/` and a CI gate. A spike in the first milestone checks that they are realistic and adjusts them once.

| Budget | Target |
|---|---|
| WebAssembly core, gzipped | ≤ 250 KB |
| Web wrapper and painter, gzipped | ≤ 30 KB |
| Memory per bar, compact mode | ≤ 24 bytes |
| Core memory for a 5,000-bar chart | ≤ 3 MB |
| Pan and zoom with 100,000 bars loaded | 60 frames per second |
| First paint after 5,000 bars arrive | ≤ 50 ms |
| Indicator update per tick | O(1) |
| Backtest throughput, simple strategy, native | ≥ 10 million bars per second |

For scale: the TradingView library in bergix is 8.5 MB on disk, and OpenTick's whole terminal page is 120 KB.

## 9. Error handling

- The core never panics across the ABI. Every command returns a status code. Failures also surface as error events with a code and a message.
- Invalid input (bad anchors, unknown tool, out-of-order bars) is rejected with a specific code and leaves state unchanged.
- Feed failures are handled in the host adapter with retry and backoff. The chart shows a stale-data state instead of freezing.
- Saved layouts carry a schema version. Older versions are migrated. A layout that is partly unreadable loads what it can and reports the rest.
- The protocol decoder is fuzzed.

## 10. Testing

| Kind | What it proves |
|---|---|
| Unit tests per crate | Each piece is correct in isolation |
| Property tests | Storage and resampling hold for arbitrary inputs |
| Indicator conformance | Values match independent reference vectors, including bergix's Go implementations |
| Golden frames | The display list for fixed scenes does not change by accident |
| Cross-target determinism | Native and WebAssembly produce identical bytes |
| Backtest conformance | Same data and rules give the same trades as bergix's Go engine |
| Visual regression | Browser screenshots of the Canvas painter stay pixel-stable |
| Benchmarks with gates | Performance budgets hold |
| Guide examples | Every guide's code compiles and runs |

## 11. Out of scope for the first release

Social features, a scripting language like Pine, server-hosted user accounts, and screeners. Depth-of-market and watchlist widgets are optional UI components scheduled after the core.

## 12. Open decisions

Each has a recommended default. They do not block the first milestones.

| Decision | Recommended default |
|---|---|
| License for the public repository | MIT or Apache-2.0 dual license, the usual Rust choice |
| GitHub owner of the public repository | Decide at release (personal account or an organization) |
| npm scope | `@nxai` |
| What "deploy" means at release | Public demo and docs site, plus package publishing |
| Persian locale and Jalali dates on the time axis | Locale and RTL in the UI package; Jalali as a later option |
