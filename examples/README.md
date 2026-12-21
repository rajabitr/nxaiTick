# Examples

Each example is one static page. It imports `packages/tick/dist/index.js`, which loads `packages/tick/dist/nxt.wasm` from beside itself, so build the package first. Nothing is loaded from another host.

| Example | What it shows |
|---|---|
| [first-chart](first-chart/) | 5,000 generated one-hour bars, a theme toggle and a Fit button. Shows the time to the first frame with data, also as `window.__firstPaintMs`. |
| [bars-100k](bars-100k/) | 100,000 generated one-minute bars. "Run benchmark" (or `window.runBench()`) pans and zooms for 300 animation frames and reports the script time of each frame. |
| [worker](worker/) | The same 100,000 bars with "Toggle mode" between the page's thread and worker mode (`createChart(el, { worker: true })`), and a benchmark that records the frame time of each mode. See below. |
| [webgl](webgl/) | The WebGL2 painter: a pixel comparison against the Canvas painter over the conformance cases and goldens (`compare.html`), and a Canvas/WebGL benchmark with 100,000 and 1,000,000 bars. See below. |
| [market](market/) | A chart with `<nxt-dom>` and `<nxt-watchlist>` on Binance's public streams, or on a recorded sample with `?offline`. See below. |
| [chart-types](chart-types/) | Renko, Kagi, Line Break and Point & Figure side by side on BTCUSDT 1h. See below. |
| [btcusdt](btcusdt/) | The showcase: BTCUSDT from Binance, where the detector finds and draws a channel, a trend line, a wedge or triangle, a Fibonacci retracement and horizontal levels, with a panel that explains each one. `?offline` uses recordings. See below. |

## Serve them

The pages load ES modules and WebAssembly, so open them through a web server, not as files. From the root of the repository:

```sh
python3 -m http.server 8080
```

Then open `http://localhost:8080/examples/first-chart/` or `http://localhost:8080/examples/bars-100k/`.

## `indicators/`

Live Binance BTCUSDT with a chart-type selector, any of the 22 built-in indicators, log and percent scales, compare symbols and one custom indicator registered in JavaScript. Needs network access to Binance's public market data.

## `drawings/`

2,000 generated one-hour bars and a toolbar with all 91 tools of the core, grouped as in the protocol's table of tools: cursors, lines, shapes, annotations, Fibonacci, pitchforks and Gann, patterns, cycles, trading and measuring. "▸ place all" adds every tool of a group by code, side by side. A magnet select, undo and redo, "save" and "load" (export to and import from `localStorage`) and "clear". With the chart focused, Delete removes the selected drawing, Escape disarms the tool or clears the selection, and Cmd/Ctrl+Z, Shift+Cmd/Ctrl+Z and Cmd/Ctrl+D undo, redo and clone. Needs no network.

## `layout/`

1,500 generated one-hour bars with an EMA and an RSI with its moving average. "save layout" writes `chart.saveLayout()` to `localStorage` and "load layout" restores it with `chart.loadLayout()`. The page loads a saved layout when it opens, and "save on every change" saves on each `layout` event. Selects set the calendar (Gregorian or Jalali), the side of the price axis, the price precision and the chart type. The blue buy-limit line has `confirmDrag`: after a drag the page asks, and answers with `trading.acceptDrag` or `trading.rejectDrag`, which puts the line back. The take-profit line moves freely. Needs no network.

## `detect/`

BTCUSDT one-hour bars (1,000) from Binance's public REST endpoint, and the pattern detector: kind checkboxes, a sensitivity slider and "Detect". The best candidate of each kind is drawn in that kind's colour; the list on the right shows every candidate with its score and label, and a click shows or hides it. The page also draws one signal through the `levels` preset (entry, stop, two targets) and sets an alert on a horizontal line at the last close; "push a bar across the line" adds a bar on the other side of it, so the alert fires. Open it with `?offline` (`/examples/detect/?offline`) to use `btcusdt-1h-1000.json`, a recording of the same endpoint (the first six columns of each kline), instead of the network; a failed request falls back to it too.

## `replay/`

Bar replay on BTCUSDT one-hour bars (1,000) from Binance's public REST endpoint, with EMA 20 and RSI 14 and the replay bar from `@nxai/tick/replay` (`packages/tick/dist/replay-bar.js`): "⌖ Pick" then a click on the chart starts at that bar, "Start" starts at the middle of the visible bars, ⏴ and ⏵ step back and forward, ▶ plays at the selected speed (0.5 to 100 bars a second), "sub-bars 5m" builds each new bar from five-minute klines fetched from Binance, and "Exit" leaves the replay. With the bar focused, Space plays or pauses, the arrows step (Shift: ten bars) and Escape exits. The panel on the right reads `values()` of the main series, the EMA and the RSI at the bar under the crosshair, or at the last bar shown, so it never shows a value after the replay cursor. `?offline` uses the detect example's recording and has no sub-bars.

## `backtest/`

Backtests and paper trading on BTCUSDT one-hour bars (1,000) from Binance's public REST endpoint, with the simulator of `@nxai/tick/sim` (`packages/tick/dist/sim.js`, which runs `nxt-sim.wasm` in a Web Worker). The last 200 bars are kept back for paper trading, so the chart starts with 800.

- **Backtest.** A strategy select (SMA cross, RSI reversion, Donchian breakout, and the SMA cross written in JavaScript, which answers the simulator's calls on the page and gives the trades of the built-in one), its parameters, a fill-policy select and "Run". The run covers the bars on the chart, with a balance of 100,000, a taker fee of 0.04 % and a maker fee of 0.02 %, and closes the position at the end. The trades are drawn on the chart (`chart.trading.setTrades(report.trades)`; a click on an entry triangle logs the trade), the equity curve is a custom indicator in a pane of its own, and the table on the right shows the report's metrics.
- **Paper trading.** `connectSim(chart, sim)` draws the paper broker's orders and position. Buy and sell at market, with a limit 1 % better than the last close, or with a stop 1 % worse, optionally with a stop-loss and a take-profit 2 % and 4 % away. "next bar ▸" (or "▶ play", four bars a second) gives the chart and the broker the next bar kept back; a market order fills at its open. Drag an order line, or the position's SL or TP line, to change the order; its × cancels it, and the position's × closes it at the next bar's open. The account line, the position with its PnL, the working orders and the fills are shown on the right.

`?offline` (`/examples/backtest/?offline`) uses the detect example's recording instead of the network; a failed request falls back to it too.

## `btcusdt/`

BTCUSDT from Binance's public data (15m, 1h, 4h, 1d) in the `@nxai/tick-ui` terminal, with EMA 20/50/200, volume and RSI 14. On load and on each interval change the pattern detector reads the last 400 bars and the page draws the best price channel, trend line, wedge or triangle, Fibonacci retracement and up to four horizontal levels. The panel "Why this was drawn" lists each one with its score, the pivots it was fitted to (time and price) and buttons to hide it or focus on it; a kind that scores too low is reported, not drawn. Also replay, an EMA cross backtest with its trades on the chart, a light theme, Persian (right to left, Jalali dates) and a screenshot button. `?offline` uses the recordings in `btcusdt/data/`, and the page falls back to them when Binance cannot be reached. Details and the test in [btcusdt/README.md](btcusdt/README.md).

## `react/`

`<NxaiChart>` from `@nxai/tick-react` in a React 19 app: 3,000 generated one-minute bars shown at 1m, 5m, 15m or 1h, a theme toggle, a chart-type select, EMA and RSI checkboxes (the `indicators` prop), a signal drawn with the `levels` preset, a buy-limit order line whose price is React state (drag it: `onOrderDrag` sets the state, the prop moves the line), a crosshair readout, and drawings kept in `localStorage` through `onDrawingsChange` and restored with the `drawings` prop. It runs in strict mode. React is bundled: run `node examples/react/build.mjs` (after building the packages) to write `examples/react/dist/app.js`; `@nxai/tick` itself is loaded from `packages/tick/dist/` through an import map. Needs no network.

## `ui/`

The whole terminal from `@nxai/tick-ui` in one call, `mountTerminal()`: the top bar (symbol search, interval with custom intervals, chart type with the options of Renko, Kagi, Line Break and Point & Figure, indicators, undo and redo, layouts, object tree, settings, screenshot, fullscreen), the drawing toolbar with all 91 tools in ten groups, favourites, magnet, keep-tool, lock, hide and remove-all, the indicator and settings dialogs, the drawing properties bar shown on a selection, and the object tree. Live data comes from Binance through `@nxai/tick/feeds/binance`, with its symbol search. `?offline` uses the detect example's recording (BTCUSDT 1h only, longer intervals made from it). `?lang=fa` shows it in Persian, right to left, with Persian digits; `?layout=4` shows four charts with linked symbol, interval, crosshair and time (also `1`, `2h`, `2v`, `3`, `6`, `8`); `?theme=light` the light theme. Shortcuts: Alt+T trend line, Alt+H horizontal line, Alt+F Fibonacci retracement (more in each tool's tooltip), Ctrl/Cmd+Z and Ctrl/Cmd+Y, Delete, Escape. The packages are loaded from `packages/*/dist/` through an import map.

## `react-native/`

An Expo app with `<NxaiChartView>` from `@nxai/tick-react-native` (not run on a device; see its README), and `bridge-in-browser.html`, the WebView's chart page in an iframe driven over the bridge protocol in a desktop browser.

## `worker/`

100,000 generated one-minute bars (the generator of `bars-100k`) in one chart. "Toggle mode" destroys the chart and makes it again on the page's thread or in worker mode, where the core and the painting run in a Web Worker on the layers handed to it as `OffscreenCanvas`. "Run benchmark" zooms and drags for 300 animation frames with real wheel and pointer events and adds a row to the table: the chart's frame time where the frame runs (median and p95), the time the page's thread was blocked per animation frame (a message loop notes every gap over 0.25 ms; it includes the browser's own rendering), and the intervals between animation frames. "Run both modes" (or `window.runAll()`) runs each mode in turn. `?list` adds a third mode, measured and not chosen: the worker runs the core and sends each display list back for the page to paint. `?worker` starts in worker mode. Where `Worker` or `OffscreenCanvas` is missing, worker mode runs on the page's thread and the page says so.

Measured on 2026-12-20 in the desktop app's browser pane (Chromium 156, macOS, device pixel ratio 2), 300 frames each:

| Mode | Chart frame, median / p95 | Page's thread blocked per frame | Animation frames over 17 ms |
|---|---|---|---|
| Page's thread | 0.4 / 0.6 ms | 0.98 ms | 40 |
| Worker, paints on `OffscreenCanvas` | 0.6 / 0.8 ms | 0.30 ms | 17 |
| Worker, page paints (`?list`) | 0.5 / 0.8 ms | 0.68 ms | 44 |

## `webgl/`

The optional WebGL2 painter, `createChart(el, { renderer: 'webgl' })`. It loads as its own module (`@nxai/tick/webgl`) and falls back to Canvas 2D when WebGL2 is missing or its context is lost; in worker mode it paints the worker's `OffscreenCanvas`.

`compare.html` paints every display list of every conformance case (`conformance/cases/*.nxc`, frame by frame with their Resize commands) and every golden frame of `crates/nxt-scene/tests/golden` with both painters, composes the layers, reads the pixels back and prints a pass/fail table; a row opens the two pictures and a map of where they differ. A pixel differs when one of its premultiplied channels differs by more than 24; a case passes when at most 0.5% of its pixels outside text differ in every frame. Text is drawn from a glyph atlas by one painter and with `fillText` by the other, so pixels inside text boxes are counted apart and do not decide. `?samples=N` sets the multisampling (capped by the GPU; 4 in the pane).

Run on 2026-12-21 in the desktop app's browser pane (Chromium 156, macOS, MSAA 4): **141 of 148 pass** over 331 frames; every case is within 1%. 26 match exactly outside text; 9.9% of text pixels differ on average. The seven over 0.5% are anti-aliased diagonal and curved strokes (dense polylines, clouds, arcs), where coverage at the edge differs by up to a third of a step:

| Case | Differing outside text |
|---|---|
| golden `plot_band_and_cloud` | 0.91% |
| conformance `indicators` | 0.82% |
| conformance `chart-types` | 0.77% |
| golden `plot_steps_and_profile` | 0.68% |
| golden `chart_point_figure` | 0.66% |
| golden `tool_fib_speed_resist_arcs` | 0.57% |
| golden `plot_dense_line` | 0.54% |

`index.html` is the benchmark: one-minute bars of a seeded random walk, 100,000 or 1,000,000 (the 1M series loads as 300,000 bars and then pages of history from an in-memory feed), on either painter. "Run all four" (or `window.runAll()`) zooms and drags for 300 animation frames with real wheel and pointer events in each case. The chart frame is the script time of a frame (core and painting) as `onFrame` reports it; a WebGL frame's GPU work runs after it and shows in the intervals between animation frames. `?renderer=canvas`, `?bars=1m` choose the start.

Measured on 2026-12-21 in the browser pane (Chromium 156, macOS, device pixel ratio 2, chart 949 × 592 CSS px), two runs of 300 frames each:

| Painter | Bars | Chart frame, median / p95 (run 1) | (run 2) | Animation frames over 17 ms (run 1 / run 2) |
|---|---|---|---|---|
| Canvas 2D | 100,000 | 1.2 / 1.6 ms | 0.4 / 0.5 ms | 31 / 3 |
| WebGL2 | 100,000 | 1.2 / 2.1 ms | 0.2 / 0.3 ms | 43 / 7 |
| Canvas 2D | 1,000,000 | 0.4 / 0.5 ms | 0.4 / 0.5 ms | 3 / 36 |
| WebGL2 | 1,000,000 | 0.2 / 0.3 ms | 1.3 / 2.0 ms | 10 / 63 |

Both painters hold 60 frames a second at both sizes; the median interval between animation frames is 16.7 ms in every row. The core sends about one candle per pixel column whatever the series' length, so the display list, and the painting, stay small; the run-to-run spread is larger than the difference between the painters.

## `market/`

A chart, `<nxt-dom>` (depth of market) and `<nxt-watchlist>` from `@nxai/tick-ui`, on Binance's public market data: klines through the chart's Binance feed; the order book from `/api/v3/depth` and the `<symbol>@depth@100ms` diff stream (buffered, synced on `lastUpdateId`, resynced on a gap); the watchlist from `/api/v3/ticker/24hr`, 24 hourly closes for the sparklines, and `<symbol>@miniTicker`. A press on a watchlist row switches the chart and the ladder; the field at the bottom adds a symbol; a press on a level shows the order ticket it would open. `?offline` plays `sample.json` in a loop instead (BTCUSDT, recorded on 2026-12-20: 500 one-minute klines, a 100-level snapshot, 20 s of the diff stream, kline and miniTicker streams; 98 KB). `?stress` (with `?offline`) adds 50 book updates a second; `?light`, `?lang=fa`, `?webgl` and `?symbol=ETHUSDT` choose the rest.

With `?offline&stress` (about 60 book updates a second) in the pane: 240 animation frames in 4 s, none over 20 ms, no long tasks.

## `chart-types/`

BTCUSDT one-hour bars (1,000) from Binance's public REST endpoint in four charts: Renko (box ATR 14 or a fixed price, wicks), Kagi (reversal 1 % or 2 %, ATR 14, or a price), Line Break (number of lines) and Point & Figure (box and reversal in boxes). Changing an input calls `chart.setType` again; a value the specification does not allow (try 11 lines) is refused by the host at once, and the message shows in the panel. Moving the pointer over a chart shows the element under the crosshair: its index among the elements, the time of the bar that made it, and its open, high, low and close from `chart.values`. "last bar +2%" raises the last close and sets the series again, so the elements are built again. "in a worker" reloads the page with every chart in worker mode. `?offline` uses the detect example's recording instead of the network; a failed request falls back to it too.

