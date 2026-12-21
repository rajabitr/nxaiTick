# Read the budgets and run the benchmarks

Two gates keep nxaiTick small and fast: a size budget for every build output and a time gate for the core benchmarks that matter most. Both read one file, `bench/budgets.json`, and both run in `pnpm run ci`.

## Run them

```bash
node tools/size-check.mjs            # the size of every build output, against its budget
node tools/size-check.mjs --files    # the same, with the size of each file under its budget
pnpm run bench                       # cargo run --release -p nxt-bench | node tools/bench-check.mjs
```

I ran all three on 2026-12-21 on an Apple M4 (16 GB, macOS), with the Rust benchmark built in a scratch target directory. The size check reads the files in `packages/*/dist`, so build first (`pnpm run build`) when you changed the code; I did not rebuild, so the sizes below are those of the `dist` that was there. `size-check` exits 1 when any file set is over its limit.

## What each gate measures

**Size.** Each entry with `max_gzip_bytes` lists `files`. The gate is the sum of their gzipped sizes (gzip level 9). Several entries share a file (`color.js` is in three), which is counted in each.

| Budget | What it is | Limit | Measured |
|---|---|---:|---:|
| `wasm_core` | The chart core `nxt.wasm` | 228,000 | 220,123 |
| `wasm_sim` | The simulator `nxt-sim.wasm` | 120,000 | 103,742 |
| `wasm_detect` | The pattern detector `nxt-detect.wasm` | 40,000 | 33,522 |
| `web_host` | The main entry of `@nxai/tick`, with the checks of order and position lines | 32,768 | 32,300 |
| `web_worker` | Worker mode | 4,096 | 3,643 |
| `web_webgl` | The WebGL2 painter | 12,288 | 7,757 |
| `web_feed_controller` | Feed controller, loaded on demand | 8,192 | 5,641 |
| `web_studies` | Indicators, custom sources, the table of built-ins | 18,432 | 12,870 |
| `web_feed_adapters` | Binance, Hyperliquid, REST+WS, UDF, CSV | 20,480 | 12,191 |
| `web_drawings` | Drawings | 12,288 | 11,547 |
| `web_signals` | Signals and alerts | 7,168 | 5,475 |
| `web_replay`, `web_replay_bar` | Replay, the replay bar | 5,120 / 3,072 | 4,091 / 2,071 |
| `web_trading` | Order lines, positions, trades: what is sent and the drag events | 4,096 | 3,389 |
| `web_detect`, `web_sim` | The loaders of the two modules | 3,072 / 14,336 | 2,116 / 12,135 |
| `web_layout` | Layouts | 2,560 | 1,639 |
| `web_react` | `@nxai/tick-react` | 5,120 | 4,519 |
| `web_ui_chrome`, `_terminal`, `_dialogs`, `_panels`, `_dom`, `_watchlist`, `_locale_fa` | `@nxai/tick-ui` in parts | 25,600, 5,120, 12,288, 6,144, 4,096, 4,608, 6,144 | 22,939, 4,541, 10,221, 4,895, 3,492, 4,252, 4,776 |
| `react_native_bridge` | `@nxai/tick-react-native` | 10,240 | 9,279 |
| `react_native_page` | The page the WebView loads | 400,000 | 345,906 |

All 27 passed. The tight ones are the core (7,877 bytes left), `web_host` (468), `web_drawings` (741) and `web_ui_watchlist` (356). In M10 the checks of order and position lines moved into the main entry, so that a wrong line throws at the call; 2,048 bytes of the `web_trading` limit went to `web_host` with them, and the sum of the two is unchanged. A change that goes over has two honest outcomes: make it smaller, or move it into a module that loads on demand, as the feed controller, studies, drawings, signals, replay, trading, simulator and detector already are. Raising a limit needs a reason written in the results file of the milestone.

**Time.** `bench/budgets.json` has four entries with `max_ns_per_iter`. `crates/nxt-bench` is a plain program, not a harness: for each benchmark it runs `iterations / 10 + 1` warm-up iterations, then `iterations` timed ones, and prints one JSON line `{"name": …, "ns_per_iter": …}`. `tools/bench-check.mjs` compares the four gated names with their limits and fails if one is slower or missing. All the other benchmarks print but are not gated.

| Gate | What one iteration is | Limit | Measured |
|---|---|---:|---:|
| `replay_step_100k_10_indicators` | One replay step forward and its frame, 100,000 bars, 10 indicators | 150 µs | 54.7 µs |
| `replay_step_back_100k_10_indicators` | One step back and its frame (restores the indicators' checkpoints) | 300 µs | 104.0 µs |
| `replay_seek_100k_10_indicators` | A seek 60,000 bars away and its frame | 1.5 ms | 0.51 ms |
| `detect_1000_bars_sens_1` | The pattern detector at the highest sensitivity, 1,000 bars | 30 ms | 12.2 ms |

`pnpm run bench` ended with `ok` on all four and exit 0.

## The other benchmarks

Not gated, but they are what the guides quote. All native, release, 100,000 bars unless it says otherwise. "Recorded" is the closing results file of the milestone, "now" is my run on the M4.

| Benchmark | What it measures | Recorded | Now |
|---|---|---:|---:|
| `frame_100k_pan` | One pan and its frame. The frame budget for 60 fps is 16,700 µs | 4.5 µs (M7) | 4.1 µs |
| `crosshair_move` | One pointer move and its frame | 0.46 µs (M2) | 0.68 µs |
| `frame_100k_fit` | Fit all bars and the frame | 106 µs (M2) | 98.8 µs |
| `set_bars_100k` | Load 100,000 bars | 658 µs (M2) | 634 µs |
| `tick_and_render` | One live tick and its frame | 4.2 µs (M2) | 3.9 µs |
| `resample_100k_1m_to_1h` | Build 1h bars from 1m | 141 µs (M2) | 139 µs |
| `frame_100k_pan_10_indicators` | A pan with 10 indicators on | 61 µs (M3) | 53.2 µs |
| `tick_and_render_10_indicators` | A tick with 10 indicators | 66 µs (M3) | 56.8 µs |
| `add_indicator_100k` | Add an RSI over 100,000 bars | 0.6 to 0.9 ms (M3) | 0.75 ms |
| `frame_100k_pan_200_drawings` | Pan with 200 drawings | 138 µs (M5, all 86 tools) | 147 µs |
| `frame_100k_pan_200_m5_drawings` | The same with the tools of M5 | 228 µs (M5) | 278 µs |
| `hit_test_1000_drawings` | One hit test | 1.1 µs (M4, fewer tools) | 2.6 µs |
| `drag_handle_200_drawings` | One handle drag | 0.83 µs (M4) | 1.0 µs |
| `tick_with_100_alerts` | A tick that fires 100 alerts | 26 µs (M5) | 29.5 µs |
| `detect_1000_bars` | The detector at sensitivity 0.5 | 3.1 ms (M5) | 3.3 ms |
| `frame_100k_pan_50_lines_1000_trades` | Pan with trading overlays | 20.7 µs (M7) | 20.7 µs |
| `sim_abi_backtest_100k_bars` | One backtest over 100,000 bars through the simulator's C ABI | 9.9 ms (M7) | 10.4 ms |
| `renko_100k_pan`, `kagi_`, `line_break_`, `point_figure_` | Pan on a derived chart type | not recorded | 8.6, 10.1, 5.1, 28.0 µs |

The M4 records for `frame_100k_pan_200_drawings` (67 µs) and `hit_test_1000_drawings` (1.1 µs) used the drawing tools of M4 only. Since M5 the benchmark draws all 86 tools, which costs more per drawing, so compare with the M5 record. An A/B run of the previous and current core on the same machine gave 149 and 147 µs for the pan, and 2.62 and 2.64 µs for the hit test. Timings vary by about ±15% on a busy machine: run `cargo run --release -p nxt-bench` on an idle machine, and compare two builds back to back, before you call something a regression.

The records in the results files are where the milestones' other measurements live: `docs/plans/m1-results.md` (first paint 17.5 ms on a first load for 5,000 bars, core memory 1.6 MB for 5,000 bars, frames at 100,000 bars), `m2-results.md` (24 hours of trades, memory per candle, live feeds), `m3-results.md` (per-indicator time: most 2 to 10 ns a bar, Ichimoku 44, volume profile 452), `m6-results.md` (replay gates) and `m7-results.md` (backtest throughput: 10.1 million bars a second native, 5.5 million in WebAssembly, 1 million with a JavaScript strategy).

## In a browser

The native benchmark measures the core. The cost in a page is the core plus painting plus the host. `examples/README.md` records the page-level measurement, taken on 2026-12-20 in Chromium 156 on macOS at a device pixel ratio of 2, with 100,000 bars, 300 frames each:

| Mode | Chart frame, median / p95 | Page's thread blocked per frame | Animation frames over 17 ms |
|---|---|---|---|
| Page's thread | 0.4 / 0.6 ms | 0.98 ms | 40 |
| Worker, paints on `OffscreenCanvas` | 0.6 / 0.8 ms | 0.30 ms | 17 |
| Worker, page paints (`?list`) | 0.5 / 0.8 ms | 0.68 ms | 44 |

Run it yourself: serve the repository (`python3 -m http.server 8080`), open `examples/worker/` and press "Run both modes". `examples/bars-100k/` does the same for the page's thread only; `examples/first-chart/` reports the time to the first frame with data as `window.__firstPaintMs` (4.4 to 4.6 ms on reloads, 17.5 ms on a first load, M1). I did not rerun the page-level measurements for this page.

The worker lowers the time the page's thread is blocked (0.98 to 0.30 ms) and does not lower the chart's own frame time; it costs a little (0.4 to 0.6 ms). Use it when the page has other work to do, not to make the chart faster ([Run the chart in a worker](../20-chart/worker-and-performance.md)).

## When you change something

1. `node tools/size-check.mjs --files` before and after; keep the change under the budget of the file set it lands in.
2. `pnpm run bench` for the four gates, and the whole `cargo run --release -p nxt-bench` for the rest. Compare with a run on the same machine from before your change, not with the numbers above.
3. If it is a frame path, look at the allocation tests: steady-state pan, zoom, crosshair and tick frames must allocate nothing (`crates/nxt-scene/tests/no_alloc.rs`, `crates/nxt-indicators/tests/no_alloc.rs`).
4. Put the new numbers into the results file of the milestone you are in.

## Pitfalls

- **Comparing across machines.** The gates are set with margin for the M4. A gate that passes on a fast machine can fail on a slow CI runner.
- **A stale `dist`.** `size-check` measures what is in `packages/*/dist`. If you did not rebuild, you measured the old code.
- **One run.** The benchmarks are one timed loop each, not statistics. `add_indicator_100k` is noted as noisy in the record.
- **A gate that is missing.** `bench-check` fails when a gated name is not in the output: renaming a benchmark without renaming its gate fails CI.
- **Counting a shared file twice.** A file in two entries counts in both.

## Related

- [Build, test and submit a change](contributing.md)
- [Add an indicator to the core](add-an-indicator.md)
- [Add a drawing tool to the core](add-a-tool.md)
- [Run the chart in a worker and take a screenshot](../20-chart/worker-and-performance.md)
