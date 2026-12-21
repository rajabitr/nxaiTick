# M9 results

Measured on 2026-12-20 and 2026-12-21. Machine: Apple M4, 16 GB, macOS 15, Chromium 156 at device pixel ratio 2, Node 22, Rust stable, Go, Python 3.14, Swift 6.2, Kotlin 2.5 on OpenJDK 27.

## Acceptance

The roadmap says: each host passes the shared golden-frame suite.

| Host | How it runs the core | Conformance (15 cases) | Backtest report |
|---|---|---|---|
| Rust (in process) | `nxt-conformance check` | 15 pass | reference |
| C | `conformance/runners/c/run_case.c`, built with `-Wall -Wextra -Werror` in a test | 15 pass | |
| Web, page thread | `dist/nxt.wasm` | 14 pass, `detect` skipped (the web core is built without it; the detector is its own module) | byte-identical to `nxt backtest --json` (M7) |
| Web, Web Worker | the same, in a worker thread | 14 pass, `detect` skipped | |
| Go | cgo over the C ABI | 15 pass | byte-identical |
| Python | `ctypes` | 15 pass | byte-identical |
| Swift | a C module over the header | 15 pass | byte-identical |
| Kotlin | the Java FFM API | 15 pass | byte-identical |

The suite holds commands, the status each must get, and the exact display lists and events. Text measurement answers are recorded, so no host needs a font to run it. A test checks that every command tag in the spec is used at least once and every draw operation is drawn.

The WebGL2 painter is compared by pixels with the Canvas painter: 141 of 148 cases (conformance frames and goldens) have at most 0.5% differing pixels outside text, and all 148 are within 1%. The 7 over 0.5% differ only on anti-aliased diagonal and curved stroke edges.

## What changed from the plan

| Plan | Done instead | Why |
|---|---|---|
| Go embeds `nxt.wasm` with wazero, no cgo | Go uses cgo over the C ABI | Same calls as the other bindings and the native speed; a wazero path is still possible |
| Kotlin with an Android `Canvas` painter and a sample app | Kotlin on the JVM through the FFM API, with a Java2D painter | No Android toolchain here, and Android has no FFM API. The guide lists the JNI steps, not yet verified |
| Swift sample app on iOS | Swift on macOS with a Core Graphics painter | The Rust iOS targets are not installed; the guide gives the XCFramework steps, verified for the macOS slice only |
| React Native native module with a Skia painter | Not built | The WebView bridge covers the use; the native module stays future work |
| WebGL2 pixels within tolerance | Within 1%, 0.5% for 141 of 148 | 4x MSAA is the most this GPU offers |

## Sizes (gzip)

| Module | Budget | Measured |
|---|---|---|
| Chart core `nxt.wasm` (web build) | 228,000 | 219,797 (250,124 before the size work) |
| Simulator `nxt-sim.wasm` | 120,000 | 103,736 |
| Detector `nxt-detect.wasm` | 40,000 | 33,522 |
| Web host main entry | 30,720 | 27,004 |
| Worker mode | 4,096 | 3,643 |
| WebGL2 painter | 12,288 | 7,757 |
| UI chrome (`@nxai/tick-ui`) | 25,600 | 22,715 |
| UI dialogs (lazy) | 12,288 | 10,221 |
| Depth of market / watchlist | 4,096 / 4,608 | 3,492 / 4,252 |

The web core shrank through a build profile used only for the web module (`[profile.web]`: the scene and ABI crates at `s`, drawings at `z`), block writes in the display-list encoder, `#[inline]` on hot helpers, and removing two sources of panic-formatting code. Its output is byte-identical: conformance, goldens and an 833-frame determinism hash are unchanged.

## Speed

| Measure | Result |
|---|---|
| Worker mode, 100,000 bars, 300 frames | The page thread is blocked 0.30 ms per frame instead of 0.98 ms; frames over 17 ms: 17 instead of 40 |
| WebGL2 vs Canvas, 100,000 and 1,000,000 bars | No clear difference: the core sends about one bar per pixel column, so painting is cheap either way. Canvas stays the default |
| Derived chart types, 100,000 bars, build / pan | Renko 0.96 ms / 8.5 µs, Kagi 2.35 ms / 9.8 µs, Line Break 1.68 ms / 5.4 µs, Point & Figure 1.50 ms / 28.8 µs |
| `frame_100k_pan` (native) | 3.9 µs |
| Depth of market under 60 updates per second | 240 frames in 4 s, none over 20 ms |

## Delivered

- Chart types Renko, Kagi, Line Break and Point & Figure.
- The conformance suite, C headers, shared and static native libraries.
- Bindings for Go, Python, Swift and Kotlin with conformance runners and painters (Core Graphics, Java2D).
- Worker mode, `screenshot()`, the WebGL2 painter.
- View control (`setVisibleRange`, `setCrosshair`, price ranges, precision), layouts (`saveLayout`/`loadLayout` and a `layout` event), the Jalali calendar, a left price axis, richer order lines with drag confirmation, Stochastic RSI.
- `@nxai/tick-ui`: toolbar, top bar, dialogs, properties bar, object tree, multi-chart layouts, composed screenshots, keyboard shortcuts, English and Persian with right-to-left chrome, depth of market and watchlist.
- 204 guides; `node tools/check-guides.mjs` runs 193 examples and checks the names of 22 more.

## Open

The guides listed 21 places where the API is awkward (error reporting differs between calls, `loadLayout` fires `layout` three times, the React `type` prop takes no options, no `setCrosshairMode`, and others). They are the first task of M10.
