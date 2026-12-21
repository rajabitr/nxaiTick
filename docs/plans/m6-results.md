# M6 results

Measured on 2026-12-20 at the commits that close M6. Machine: Apple M4, 16 GB, macOS, Chromium at device pixel ratio 2, Node 22.

## Acceptance

| Criterion | How it was checked | Result |
|---|---|---|
| Replay behaves like live data | Property test: random series and random play/step/seek scripts; bars, every indicator value and every alert at each cursor equal a fresh live load of the same prefix (plain, resampled 5m, Heikin Ashi) | Pass |
| Sub-bar simulation | The forming bar equals the resampler's output for the same sub-bars; a completed bar equals the stored bar | Pass |
| Nothing after the cursor is visible or readable | Golden frames; `chart.values()` in a browser returned 751 of 1,000 bars with the cursor on bar 750 | Pass |
| The host owns the clock | Play advances only on `Advance` commands from animation frames (a 250 ms timer while the tab is hidden) | Pass |
| Steps, step back and seek are fast on 100,000 bars with ten indicators | Benchmarks with gates in `bench/budgets.json`, checked by `tools/bench-check.mjs` | Pass |

## Core benchmarks (native, release)

| Benchmark | Time | Gate |
|---|---|---|
| `replay_step_100k_10_indicators` | 59 µs | 150 µs |
| `replay_step_back_100k_10_indicators` | 109 µs | 300 µs |
| `replay_seek_100k_10_indicators` (60,000 bars apart) | 0.51 ms | 1.5 ms |
| `detect_1000_bars_sens_1` | 11.7 ms | 30 ms |

Native and WebAssembly give the same hash over a 208-frame scenario with replay, sub-bars, values queries, crosshair events and pick mode. Stepping, playing and panning in replay allocate nothing.

## Sizes (gzip)

| Part | Budget | Measured |
|---|---|---|
| WebAssembly core | 256,000 | 248,033 |
| Web host (main entry) | 30,720 | 21,155 |
| Replay module (new) | 5,120 | 3,970 |
| Replay bar (new) | 3,072 | 2,071 |

Replay added about 12 kB to the core and brought it to 254,800 bytes. `nxt-drawings` is now built for size as well: 7.4 kB smaller, frames with 200 drawings went from 138 to 151 µs. Replay sits behind a default `replay` feature. Building every crate for size would save 30 kB more but slows frames by 30–60%, so it was not done. From M7 on, the simulator and backtester run in a separate WebAssembly module that is loaded only when needed.

## Tests at the close

1,170 Rust tests, 642 web host tests, 44 tool tests, 157 guides with 157 example pages run, 0 problems.

## Checked by hand in a browser

`examples/replay/?offline`: a replay started at 2026-12-10, five steps forward, chart, EMA 20 and RSI cut at the cursor, the readout showing the cursor bar. The web-host agent also checked, on live Binance data: pick by click, play at 5 bars/s, step back and forward, seek, 5-minute sub-bars inside 1-hour bars, and stop with Esc.

## Follow-ups closed in M6

The values API and crosshair event (asked for since M3), the compare scale reset, clone offset, import pane checks and error codes, the spec gaps from M4, and the example names that collided.

## Known gaps carried forward

| Gap | Where it goes |
|---|---|
| The guide checker's fake page cannot mount the replay bar | M7 web host |
| `play()` at the end of a replay, `values()` when the replay module fails to load | M7 web host |
| Pick by touch and the hidden-tab timer in a real browser not tried | M9 |
