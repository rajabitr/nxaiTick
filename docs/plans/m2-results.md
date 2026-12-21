# M2 results

Measured on 2026-12-20 at the commits that close M2. Machine: Apple M4, 16 GB, macOS, Chromium at device pixel ratio 2, Node 22.

## Acceptance

The roadmap asks for a live Binance and a live Hyperliquid chart to run for 24 hours with no memory growth beyond new bars and no missed or duplicated candle. A literal 24-hour run was not possible inside the working session, so the criterion was split into what can be measured and what is still owed.

| Part | How it was checked | Result |
|---|---|---|
| 24 hours of trades into a chart | `crates/nxt-scene/tests/soak.rs`: 864,000 synthetic trades over 24 hours into a 1-minute chart, with renders and pans | 1,440 candles equal to a plain model; no gap, no duplicate; 851 late trades ignored, the same count as the model. Runs in about 1 s |
| Memory growth | Same test, asserted bound 64 bytes per candle plus 96 KiB | At most 48.6 bytes per candle (119,522 bytes at 60 candles, 169,058 at 1,440) |
| Memory after a large load | WebAssembly memory with 100,000 bars, then 100,000 more in UpdateBars of 1,000 | 10.31 MiB, then 10.38 MiB (14.94 MiB before the input buffer was released after large submits) |
| Live Binance spot BTCUSDT 1m | `tools/live-smoke/binance.mjs`, 90 s, one connection cut halfway, 3 older pages of 500 | 2,001 bars; 1 reconnect, 1 gap fill; against 2,000 REST candles: 0 missing, 0 extra, 0 differing, 0 duplicates |
| Live Binance USD-M BTCUSDT 1m | Same, 90 s, then three reruns (120 s, 90 s, 90 s) | First run: 1 candle differed in value from REST afterwards, unexplained; the three reruns: 0 differences |
| Live Hyperliquid BTC 1m | `tools/live-smoke/hyperliquid.mjs`, 90 s, one cut | 2,001 bars; 1 reconnect, 1 gap fill; against REST: all zero |
| Live chart in a browser | `examples/live/index.html` | Binance spot 15m drew 1,000 bars; dragging left loaded an older page through NeedHistory; switching to 4h, to Asia/Tehran and to Hyperliquid BTC all redrew without console errors; feed state stayed `live` |

**Still owed:** a real 24-hour run against both exchanges, including Binance's forced disconnect at 24 hours. It belongs to the M10 audit, where it can run unattended on the deploy server.

## Core benchmarks (native, release)

| Benchmark | Time per iteration |
|---|---|
| `tick_and_render` (100,000 bars) | 4.2 µs |
| `update_last_bar_and_render` | 4.2 µs |
| `prepend_5k_into_100k` | 32 µs |
| `resample_100k_1m_to_1h` | 141 µs |
| `set_interval_100k` (includes the frame) | 175 µs |
| `frame_100k_pan` | 4.1 µs |
| `crosshair_move` | 0.46 µs |
| `frame_100k_fit` | 106 µs |
| `set_bars_100k` | 658 µs |

No allocation once warmed: a tick or a one-bar update that replaces the last bar, then a render, allocates nothing; a new candle allocates nothing until a 1,024-bar chunk fills, then 6 allocations (one per column). Trades into a 15-minute resampled chart allocate nothing.

Determinism: one fixed scenario through the C ABI (a Berlin daylight-saving table, intervals 4h, 1D, 15m, 1W and 7m, 1,500 trades, pans, a prepend and India's zone) gives the same hash natively and in Node with the WebAssembly build, over 77 frames.

## Sizes (gzip)

| Part | Budget | Measured |
|---|---|---|
| WebAssembly core | 256,000 | 55,293 |
| Web host (main entry) | 30,720 | 28,077 |
| Feed controller (loaded on demand) | 8,192 | 6,047 |
| Feed adapters (each its own subpath) | 20,480 | 15,940 in total |

The web host is close to its budget. The controller moved behind a dynamic `import()` so a chart without a feed does not pay for it.

## Tests at the close

`pnpm run ci` exits 0: 682 Rust tests (662 for M2 plus 20 for the indicator crate built ahead for M3), 525 web host tests, 33 tool tests, 6 guide examples run.

## Decisions worth knowing

- Candles shorter than a day start on UTC boundaries (`session + k × length`); days, weeks (from Monday) and months follow the chart's time zone. Bucketing sub-day candles by local day would break exchange bars in zones such as +5:30.
- A buffer whose commands do not fit the engine's data (for example an UpdateBars older than the last bar) is rejected whole with BadPayload; the host then resends SetBars.
- Time-axis labels are chosen by absolute cells of bar indexes, so a pan never moves a label to another bar. A history prepend can still shift them once.
- The feed controller buffers up to 10,000 live messages while history or a gap fill loads, fills gaps of up to 5 pages and otherwise reloads, and marks a feed stale after twice the base interval of silence (clamped to 1–10 minutes).

## Known gaps carried forward

| Gap | Where it goes |
|---|---|
| Real 24-hour run on both exchanges | M10 audit, on the deploy server |
| `restWs` and `udf` adapters not tried against a real server | M8, against bergix's own endpoints |
| Binance `LIST_SUBSCRIPTIONS` and Hyperliquid ping replies not observed | M10 audit |
| A buffered tick inside the last history bar can count its volume twice | M6, with sub-bar replay, which needs the same rule |
| Only Chromium checked | M9 |
