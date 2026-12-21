# M9. More platforms and UI: implementation plan

**Goal:** ready-made chart chrome for the web, a worker mode, the remaining chart types, and hosts for Go, Python, Swift, Kotlin and React Native, each proven against one shared golden-frame suite.

**Acceptance (from the roadmap):** each host passes the shared golden-frame suite.

## Decisions

| Topic | Decision |
|---|---|
| The shared suite | A set of command scripts and the frames they must produce, stored once (`conformance/`). A host passes when (a) it drives the core through the ABI and gets byte-identical display lists and events, and (b) its painter turns a reference display list into the expected sequence of platform draw calls, recorded through a mock surface. Pixels are compared only on the web |
| What a host is | Loading the core, the frame procedure, input forwarding, text measurement, and a painter for the draw operations. The conformance suite defines "done", so a new host needs no judgment calls |
| UI package | `@nxai/tick-ui`: web components with no framework dependency. Drawing toolbar (all 91 tools, grouped), interval selector, chart-type selector, indicator dialog (search, add, settings), settings dialog, replay bar (from M6), multi-chart layouts (2, 3, 4, 6, 8 with linked crosshair, symbol and interval), screenshot export, object tree |
| Locales | Message catalogs for the UI package; English and Persian first. Right-to-left layout for the chrome; the chart's price axis side is an option. Jalali dates on the time axis as an option in the core's calendar code |
| Worker mode | The core and the painter run in a Web Worker with `OffscreenCanvas`; the main thread forwards input and text measurements. Same public API, selected by an option. Falls back to the main thread where `OffscreenCanvas` is missing |
| WebGL2 painter | Optional, for very large charts. It implements the same draw operations; the conformance suite compares its pixels with the Canvas painter within a tolerance |
| Go | `bindings/go`: embeds `nxt.wasm` with wazero (no cgo), keeps function handles (spike C). Serves backtests and headless rendering to SVG |
| Python | `bindings/python`: loads the native library through `ctypes` (no build step for users), plus helpers to pass NumPy arrays and to get results as plain dictionaries |
| Swift and Kotlin | `bindings/swift` and `bindings/kotlin`: the native core as a static or shared library, a painter on Core Graphics and on Android `Canvas`, gesture forwarding. A sample app each |
| React Native | `@nxai/tick-react-native`: the WebView bridge from M8 stays the default; a native module with a Skia painter is the fast path |
| Native core builds | `nxt-abi` also builds as a static and a shared library; C header generated from the ABI source and checked in |
| Renko, Kagi, Line Break, Point & Figure | Transformed series with their own time axis: a bar is a brick, a line or a column, not a time interval. They share one "derived series" interface with Heikin Ashi, so indicators and drawings work on them |
| Derived chart types, as built | Chart types 10–13 in SetChartType with a 24-byte payload (`mode`, `value`, `count`, `flags`); types 0–9 keep the 8-byte form. The elements (`nxt_core::Derived`) replace the displayed bars wherever bars are counted: time scale, indicators (computed on the elements), QueryValues, RangeChanged, replay display. Drawings, signals, alerts and trading marks stay placed by time. An element's time is the time of the bar that made it, plus 1 ms for each further element of that bar. ATR box and reversal sizes are the Wilder ATR as of each bar, not one fixed value for the whole series as TradingView has it. Live updates restore a checkpoint before the last bar and read it again, so live, replay and a full build agree element for element |
| Conformance suite, as built | `conformance/index.json` plus one little-endian binary file per case (`cases/*.nxc`): submit steps (commands and the status they must get) and render steps (the exact display list and events). MeasureText answers are recorded as submit steps, so a runner needs no font. Full bytes are stored rather than hashes, so a failing host can see where it differs (1.3 MB for 15 cases). Cases name the Cargo features they need (`detect`, `replay`); the web core skips `detect`. Recorded by `cargo run -p nxt-conformance -- bless`; `cargo test` fails when the files drift from the core |
| Native libraries and headers, as built | `nxt-abi` and `nxt-sim-abi` build `rlib`, `cdylib` and `staticlib`. The headers are written by hand; a test compares them with the C blocks of the specifications and with the exported Rust functions, and compiles C programs against them (static and shared) with the system `cc`. The C conformance runner is part of that test |
| Depth of market and watchlist | UI components fed by the host; they do not go through the chart core |

## Tasks

| # | Task | Checks |
|---|---|---|
| 1 | Conformance suite and runner; C header; native library builds | The web host and a Rust reference host pass it |
| 2 | `@nxai/tick-ui`: toolbar, selectors, dialogs, layouts, screenshot, locales and right-to-left | Component tests; checked in a browser |
| 3 | Worker mode | Conformance suite in worker mode; frame-time comparison recorded |
| 4 | Chart types: Renko, Kagi, Line Break, Point & Figure | Reference constructions on fixture data; golden frames |
| 5 | Go binding | Conformance suite; backtest result identical to native |
| 6 | Python binding | Conformance suite; backtest result identical to native |
| 7 | Swift binding and sample app | Conformance suite on macOS; simulator run where available |
| 8 | Kotlin binding and sample app | Conformance suite on the JVM; device run recorded if available, otherwise stated as not run |
| 9 | React Native native module | Conformance suite through the module; stated plainly if a device run was not possible |
| 10 | WebGL2 painter, depth-of-market and watchlist components | Pixel comparison with the Canvas painter; component tests |
| 11 | Guides: one per platform, write a new host, UI components, worker mode | Guide examples checked in CI |
