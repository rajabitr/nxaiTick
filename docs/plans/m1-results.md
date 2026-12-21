# M1 results

Measured on 2026-12-20 at the commit that closes M1. Machine: Apple M4, 16 GB, macOS, Chromium 156 at device pixel ratio 2. This is faster than the "mid-range laptop" the budget names; no slower machine was available, so the margins below are what stands in for it.

## Acceptance

| Criterion | Budget | Measured | Result |
|---|---|---|---|
| 100,000 bars pan and zoom | 60 frames per second | 300 animation frames of wheel zoom and drag pan: interval median 16.7 ms, p95 17.6–18.6 ms, none over 34 ms. Script time per frame: median 1.2–1.3 ms, p95 1.7 ms, max 3.7 ms | Pass on this machine, with about 13× headroom in script time |
| First paint after 5,000 bars arrive | ≤ 50 ms | 17.5 ms on a first load, 4.4–4.6 ms on reloads (`examples/first-chart`, from before `createChart` to after the first painted frame with data; excludes fetching the WebAssembly file) | Pass |
| Core memory for a 5,000-bar chart | ≤ 3 MB | WebAssembly memory 1,638,400 bytes in total, of which 1,114,112 are there before any chart exists | Pass |
| WebAssembly core size | ≤ 256,000 bytes gzipped | 41,271 | Pass |
| Web host size | ≤ 30,720 bytes gzipped | 19,044 | Pass |

How the frame numbers were taken: `examples/bars-100k`, `window.runBench()` twice, with the tab in front. Timer resolution in this browser is 0.1 ms.

## Core benchmarks (native, release)

| Benchmark | Time per iteration |
|---|---|
| `frame_100k_pan` | 3.8 µs |
| `crosshair_move` | 0.44 µs |
| `frame_100k_fit` | 102 µs |
| `set_bars_100k` | 557 µs |
| `resize_and_render` | 65 ns |
| `rect_batch_encode_10k` | 20.7 µs |

Steady-state frames (pan, zoom, pointer move, drag, theme, resize, fit) allocate nothing; a counting allocator checks this in `crates/nxt-scene/tests/no_alloc.rs`.

## Tests at the close

`pnpm run ci` exits 0: 582 Rust tests pass (1 ignored: a timing test that only means something in release mode), 356 web host tests, 10 tool tests.

## Checked by hand in a browser

Candles, volume, grid, both axes, last-price tag, readout; crosshair with labels on both axes; wheel zoom around the pointer; drag to pan; price-axis and time-axis drags; double click to fit; light and dark themes; text sits inside its tags (the drawn width of a number equals the sum of its characters' measured widths). No console errors.

## Known gaps carried forward

| Gap | Where it goes |
|---|---|
| WebAssembly memory with 100,000 bars is 10.8 MB: about 4.8 MB of bars and about the same again kept by the input buffer after the load | M2: release the input buffer after a large submit |
| Memory per bar is 48 bytes; the design's compact mode (≤ 24 bytes) does not exist yet | M3 budget review |
| Only Chromium was checked. Firefox and Safari: kerning and tabular-digit behavior not verified | M9 conformance work; earlier if a user reports it |
| Touch and pen input are covered by tests in the core, not tried on a device | M8 (React Native bridge) |
| A web font that loads late is handled (text metrics are invalidated), tested with a stub core only | Try with a real web font in M2's example |
| Time-axis labels can flicker while panning, because thinning starts from the left edge | Look at it on screen in M2 |
| No golden frame uses automatic price precision; layout tests cover it | Add one in M2 |
| If a rejected submit contained a "text metrics changed" Invalidate, that request is lost | Specify in M2 |
