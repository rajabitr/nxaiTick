# M4 results

Measured on 2026-12-20 at the commits that close M4. Machine: Apple M4, 16 GB, macOS, Chromium at device pixel ratio 2, Node 22.

## Acceptance

| Criterion | How it was checked | Result |
|---|---|---|
| Every M4 tool can be created by code and by pointer, edited by its handles, saved and loaded | Per tool in `crates/nxt-drawings` and `crates/nxt-scene`: create by code, by pointer and by finger, every handle, hit and miss, body drag, undo, JSON round trip, golden frame (each golden looked at as an image before it was accepted). In the web host: all 47 drawing tools created by code and by a pointer script on the real core; export then import gives the same drawings | Pass: 47 drawing tools and 5 cursor tools |
| Dragging a drawing repaints only the overlay | Frame-rule tests in the core and in the web host | Pass, after the first move of a drag (which also repaints the drawings layer once) |
| Frame budget with many drawings | `frame_100k_pan_200_drawings` | 67 µs per frame against a 16.7 ms budget |

The roadmap planned 51 tools for M4; the core has 52 numbers (47 drawing tools and 5 cursor tools) because the triangle pattern moved in from M5 for the pattern detector.

## Core benchmarks (native, release)

| Benchmark | Time per iteration |
|---|---|
| `frame_100k_pan` (no drawings) | 4.4 µs |
| `frame_100k_pan_200_drawings` | 67 µs |
| `drag_handle_200_drawings` | 0.83 µs |
| `hit_test_1000_drawings` | 1.1 µs |

Pan, crosshair and handle drags allocate nothing with 100 drawings present. Native and WebAssembly give the same hash over a 73-frame drawing scenario.

## Sizes (gzip)

| Part | Budget | Measured |
|---|---|---|
| WebAssembly core (after `wasm-opt -O3`) | 256,000 | 182,642 |
| Web host (main entry) | 30,720 | 20,225 |
| Drawings module (on demand) | 12,288 | 9,776 |
| Studies (on demand) | 18,432 | 12,210 |
| Feed controller (on demand) | 8,192 | 5,641 |
| Feed adapters | 20,480 | 12,191 |

Two changes moved these numbers. `tools/build-wasm.mjs` now runs `wasm-opt -O3` when it is installed (189,012 to 182,642 bytes, no speed cost; `opt-level = "z"` would save more but slows frames several times). The shipped JavaScript is now built without comments, while the type declarations keep theirs; every web line dropped by about a third.

The core grows with each milestone. Backtesting and the simulated broker will be a separate WebAssembly module loaded only when a backtest runs, so the chart core stays under its budget.

## Tests at the close

1,002 Rust tests, 605 web host tests, 40 tool tests, 107 guides with 106 example pages run, 0 problems.

## Checked by hand in a browser

`examples/drawings/index.html`: drawings made by code (Fibonacci retracement, trend line, text); a parallel channel placed with three clicks; Delete removed it and Cmd+Z brought it back. No errors from the page.

## Known gaps carried forward

| Gap | Where it goes |
|---|---|
| No API returns indicator or crosshair values; the core needs a Crosshair event and a QueryValues command | M6 core task |
| Clone: the spec says the copy is offset, the engine copies the anchors exactly | M5 |
| Import error codes in the spec differ from the code (a bad drawing fails the whole document; duplicate ids are renumbered) | M5 |
| The host's id counter does not know ids that came from an import, so a later `add` can be refused | M5 web host |
| Style keys are camelCase in the API and snake_case in exported JSON | M5 web host |
| Touch input not tried on a device; only Chromium checked | M9 |
