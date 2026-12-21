# M7 results

Measured on 2026-12-20 at the commits that close M7. Machine: Apple M4, 16 GB, macOS, Chromium at device pixel ratio 2, Node 22.

## Acceptance

| Criterion | How it was checked | Result |
|---|---|---|
| A backtest's result is identical on every platform | The JSON report from the simulator WebAssembly under Node equals the `nxt` command line byte for byte (five runs, including a JavaScript strategy); committed expected files in the web tests | Pass |
| Strategies written in the host language give the same result as Rust | A JavaScript SMA cross gives a report byte-identical to the built-in one | Pass |
| Paper trading on the chart | Order lines dragged to modify, cancelled with ×, positions closed; checked in a browser | Pass |
| A visual backtest | Trades on the chart, an equity pane and a metrics table on BTCUSDT 1h | Pass, seen in a browser |
| Throughput | Benchmarks | 10.1 million bars/s native, 5.5 million in WebAssembly, 1 million with a JavaScript strategy |

## Two WebAssembly modules, then three

The chart core reached 255,863 bytes with the trading overlay, 137 bytes under its budget. Two decisions followed:

- The broker and backtester never entered the chart module. They are `nxt-sim.wasm`, loaded by `@nxai/tick/sim` (in a Web Worker when one is available).
- Pattern detection left the web chart module too. It is `nxt-detect.wasm`, loaded on the first `chart.detect()` call and fed from the host's copy of the bars; its output is byte-identical to the chart's own Detect. Native users keep the detector inside the core (default `detect` feature).

| Module | Budget | Measured (gzip) |
|---|---|---|
| Chart core (web build) | 256,000 | 234,918 |
| Simulator | 120,000 | 102,057 |
| Detector | 40,000 | 33,531 |
| Web host (main entry) | 30,720 | 21,606 |
| Trading module | 6,144 | 5,028 |
| Simulator module | 14,336 | 12,029 |
| Detect module | 3,072 | 2,116 |

## Benchmarks (native, release)

| Benchmark | Time |
|---|---|
| `frame_100k_pan` | 4.5 µs |
| `frame_100k_pan_50_lines_1000_trades` | 20.7 µs |
| `sim_abi_backtest_100k_bars` | 9.9 ms |

Native and WebAssembly give the same hash over a 477-frame scenario with order lines, positions, 300 trades, drags ending each way, clicks and a replay.

## Tests at the close

`pnpm run ci` exits 0: 1,266 Rust tests, 667 web host tests, 48 tool tests, 171 guides with 177 example pages run, 0 problems; every size budget and benchmark gate passes.

## Checked by hand in a browser

`examples/backtest/?offline`: SMA cross 10/30 on 800 bars ran in 15 ms: 28 trades, +9.59 %, Sharpe 4.98, maximum drawdown 5.09 %, fees 660.66; trades on the chart and the equity pane drawn. The web-host agent also checked live Binance data (28 trades, +9.58 %), the other strategies, paper trading by pointer, and a 3×2 sweep over three workers.

## Known gaps carried forward

| Gap | Where it goes |
|---|---|
| Multi-timeframe strategies are not supported (one interval, one symbol, one netted position) | Stated in the guides; later |
| The paper broker cannot rewind with a replay; a new simulator is needed after a step back | M8/M9 |
| A JavaScript strategy's context has no bar history or indicator values | M9 |
| Whether the fill presets reproduce the other engine's trades has not been checked against its own output | M8 |
| `nxt detect … | head` reports a broken pipe | M10 |
| Metrics in the example page show six decimals | M10 |
