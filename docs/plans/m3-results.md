# M3 results

Measured on 2026-12-20 at the commits that close M3. Machine: Apple M4, 16 GB, macOS, Chromium at device pixel ratio 2, Node 22.

## Acceptance

| Criterion | How it was checked | Result |
|---|---|---|
| Every indicator matches its reference vectors | `crates/nxt-indicators`: all 22 indicators, 54 parameter sets, against a naive recomputation from the definition on 2,400 bars with gaps, flat stretches, a spike and prices near 1e-7 | Worst relative error 2.9e-12 (Bollinger Bands); all others at most 5e-13. Inside the chart, all 22 match a full recompute within 1e-9 after live updates |
| Adding ten indicators keeps the frame budget | `frame_100k_pan_10_indicators` (SMA, EMA, Bollinger Bands, Ichimoku, Parabolic SAR, pivot points, volume profile, RSI, MACD, volume on 100,000 bars) | 61 µs per frame, against a 16.7 ms budget |

**Not checked:** published worked examples (for instance Wilder's own tables). The one recalled from memory did not match, so it was left out rather than kept unverified.

## Core benchmarks (native, release)

| Benchmark | Time per iteration |
|---|---|
| `frame_100k_pan` | 4.5 µs |
| `frame_100k_pan_10_indicators` | 61 µs |
| `tick_and_render_10_indicators` | 66 µs |
| `add_indicator_100k` (RSI) | 0.6–0.9 ms (noisy) |
| `crosshair_move` | 0.53 µs |
| `tick_and_render` | 4.4 µs |

Per indicator, over 100,000 bars: most cost 2–10 ns per bar; Ichimoku 44 ns, volume profile 452 ns. Steady-state pan, zoom, crosshair, tick and new-bar frames allocate nothing with ten indicators, a custom source and a compare series present.

Determinism: one scenario through the C ABI with all 22 indicators, all 10 chart types, all 4 scale modes, separator drags and a prepend gives the same hash natively and in WebAssembly over 130 frames. Indicator outputs alone hash the same on Apple silicon (debug and release) and WebAssembly (debug and release).

## Sizes (gzip)

| Part | Budget | Measured |
|---|---|---|
| WebAssembly core | 256,000 | 110,798 |
| Web host (main entry) | 30,720 | 30,668 |
| Studies, sources, indicator table (on demand) | 18,432 | 16,362 |
| Feed controller (on demand) | 8,192 | 8,138 |
| Feed adapters | 20,480 | 16,066 |

The core doubled because the 22 indicators now live in it; it is still under half its budget. `wasm-opt` was not tried yet.

The main web entry is full: 52 bytes left. Everything M4 and later adds to the web API goes into modules loaded on demand, as the feed controller and the indicator code already are.

## Tests at the close

`pnpm run ci` exits 0: 864 Rust tests, 570 web host tests, 37 tool tests, 21 guides with 19 example pages run. The Rust count includes the crates built ahead of their milestones: `nxt-patterns` (M5) and `nxt-sim` / `nxt-backtest` (M7).

## Checked by hand in a browser

`examples/indicators/index.html` with live Binance BTCUSDT 1h: Bollinger Bands, Ichimoku with its cloud, SuperTrend, RSI and MACD added together; overlays on the price pane, RSI and MACD in their own panes with levels and legends; no console errors from the page. The agent that built the host also checked all 22 indicators, a custom indicator, ETH and SOL compares, every chart type, log and percent scales, removal and an interval change.

## Decisions worth knowing

- An indicator with no pane given goes on the main pane if it is an overlay; otherwise it gets its own pane, which disappears with its last source.
- The first compare series switches the main right scale to percent.
- A failed `setSymbol`, `setInterval` or `setFeed` leaves the old feed running.
- `chart.ready` resolves when the core has loaded and queued commands are submitted, not after a painted frame.
- Indicator parameters can be given by name, by position, or as choice strings (`'ema'`, `'hlc3'`); the table is generated from the Rust registry and a test fails if the two differ.

## Known gaps carried forward

| Gap | Where it goes |
|---|---|
| A compare series from a feed resends all its bars on each change | M9, worker mode and performance pass |
| `setData` keeps the caller's array, so changing it before the next frame changes what custom indicators see | First change that frees room in the web entry |
| No hex examples in the spec for RemovePane and RemoveSource | M10 audit |
| `wasm-opt` and `opt-level` questions from M0 | M10, with the final size review |
