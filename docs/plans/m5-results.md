# M5 results

Measured on 2026-12-20 at the commits that close M5. Machine: Apple M4, 16 GB, macOS, Chromium at device pixel ratio 2, Node 22.

## Acceptance

| Criterion | How it was checked | Result |
|---|---|---|
| The remaining 40 tools, with the M4 checks per tool | Create by code, by pointer and by finger, every handle, hit and miss, body drag, undo, JSON round trip, golden frame looked at as an image. In the web host every tool of the table is made by code with every property and by pointer on the real core | Pass: 86 drawing tools and 5 cursor tools |
| Signals drawn through a mapping table the application supplies | A payload shaped like an external engine's renders through a table kept in the test; a test fails if a chart crate names a product | Pass |
| Entry, stop and targets | The `levels` preset draws the position box and labelled lines | Pass, seen in a browser |
| Alerts on line-like drawings | Crossing rules on bar updates, ticks, gaps and replaced bars; bars fed one by one or at once give the same alerts | Pass; fired in a browser |
| Pattern detection on real data | `chart.detect` on 1,000 BTCUSDT 1h bars | Pass at sensitivity 0.5 (19 ms in the browser, 2 candidates); see the gap below for 1.0 |

## Core benchmarks (native, release)

| Benchmark | Time |
|---|---|
| `frame_100k_pan` | 4.4 µs |
| `frame_100k_pan_200_drawings` (all 86 tools) | 138 µs |
| `frame_100k_pan_200_m5_drawings` | 228 µs |
| `tick_with_100_alerts` (every alert fires) | 26 µs |
| `detect_1000_bars` | 3.1 ms |

Native and WebAssembly give the same hash over a 133-frame scenario with M5 tools, signals, 13 alerts and two detections. Pan, crosshair and ticks that fire 100 alerts allocate nothing with 100 drawings, 40 signals and 100 alerts present.

## Sizes (gzip)

| Part | Budget | Measured |
|---|---|---|
| WebAssembly core | 256,000 | 240,027 |
| Web host (main entry) | 30,720 | 20,652 |
| Drawings module | 12,288 | 10,356 |
| Signals module (new) | 7,168 | 5,429 |

The core reached 249,368 bytes with M5. Crates off the frame path (the detector, signals, protocol, indicators) are now built for size; frame benchmarks did not move, and Detect over 1,000 bars went from 1.2 to 3.1 ms. The detector sits behind a default `detect` feature; without it the core is about 30 kB smaller.

## Tests at the close

1,132 Rust tests, 625 web host tests, 40 tool tests, 152 guides with 151 example pages run, 0 problems.

## Checked by hand in a browser

`examples/detect/?offline`: Detect found a downswing (0.68, drawn as a Fibonacci retracement) and a symmetrical triangle (0.54) in 19 ms; one signal drew the position box with Entry, Stop, TP1 and TP2; an alert was set on the last close. `examples/drawings`: every group placed all its tools without a rejection (checked by the web-host agent).

## Known gaps carried forward

| Gap | Where it goes |
|---|---|
| Detect at sensitivity 1.0 took about 10 s in the browser (26 ms at 0.5) | M6 core task |
| Imported drawings are not checked against existing panes | M6 core task |
| Clone offset and import error codes differ between spec and engine | M6 core task |
| The "Target" label of the position box can overlap the TP2 line | M6 |
| No channel candidate appeared on the recorded BTC data, so the channel colour was not seen in the browser | M10 sample |
