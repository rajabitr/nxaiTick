# NxaiTick for Swift

A Swift package over the C ABI of nxaiTick's native core. Swift 5.9 or later, macOS 13 or iOS 16 and later. No dependencies.

| Product | What it is |
|---|---|
| `NxaiTick` | The binding: `Engine`, `Commands`, the readers, `Simulator`, the conformance runner's functions. |
| `NxaiTickCG` | `CGPainter`: paints a display list with Core Graphics and Core Text, one bitmap per layer, and measures text in the font it draws with. For macOS and iOS. |
| `nxt-conformance` | The conformance runner. |
| `nxt-render` | A sample: draws the BTCUSDT sample into a PNG and runs a backtest on it. |
| `quickstart` | The example below. |

`CNxaiTick` is a module map over copies of `include/nxaitick.h` and `include/nxaitick_sim.h` (a test checks that the copies equal `include/`). It links `nxt_abi` and `nxt_sim_abi`.

- `Engine`: one chart. `send` queues commands, `frame(measure:)` runs the paint loop of the protocol (submit, render, answer `MeasureText`, render again) and returns the display list and the events. `submit(bytes:)`, `submit(tag:payload:)`, `render()`, `displayList()`, `eventsBytes()` and `events()` are the C calls one to one.
- `Commands`: a value-type builder with a method for each common command (`resize`, `setBars`, `updateBars`, `tick`, `setSymbol`, `setChartType`, `addIndicator`, `addDrawing`, `setSignals`, `setSignalMap`, the replay commands, `queryValues`, and others) and `raw(_:flags:_:)` (tag, flags, payload) for every other command.
- `decodeDisplayList` and `decodeEvents`: `enum DrawOp` and `enum Event`, with an `.unknown` case for tags this version does not know. A broken frame throws `ProtocolError`.
- `Simulator`: the paper broker and the backtester. `backtest(bars:strategy:params:config:closeAtEnd:)` returns the report JSON, byte for byte what `nxt backtest --json` writes.

## Install

1. Build the native libraries ([include/README.md](../../include/README.md#building)):

   ```sh
   cargo build --release -p nxt-abi -p nxt-sim-abi
   ```

2. Add the package: `.package(path: "path/to/bindings/swift")`, then depend on `NxaiTick` (and `NxaiTickCG` to draw with Core Graphics).

3. Tell the linker where the libraries are. From the command line:

   ```sh
   L=$PWD/target/release
   swift build -Xlinker -L$L -Xlinker -rpath -Xlinker $L
   ```

   In Xcode, add the folder to Library Search Paths, or add the static libraries (`libnxt_abi.a`, `libnxt_sim_abi.a`) to the target. For iOS, build the static libraries for `aarch64-apple-ios` and `aarch64-apple-ios-sim` and wrap them in an XCFramework; that was not done here (the iOS Rust targets are not installed on this machine), so the package was built and run on macOS only.

## Example

```swift
import NxaiTick

let bars = (0..<120).map { i in
    Bar(time: 1_767_225_600_000 + Int64(i) * 60_000, open: 100 + Double(i), high: 101 + Double(i), low: 99 + Double(i), close: 100.5 + Double(i), volume: 10)
}
let chart = try Engine()
chart.send(Commands().resize(width: 800, height: 400).setSymbol("DEMO").setBars(bars, intervalMs: 60_000).addIndicator(id: 1, kind: 14, params: [14]))
let frame = try chart.frame()  // renders, answers MeasureText, renders again
for op in try frame.ops() {
    if case let .text(_, _, _, _, x, y, _, text) = op { print("text at \(x), \(y): \(text)") }
}
```

`frame()` answers `MeasureText` with the width of the conformance suite (7 × size / 12 per character). To draw, measure with the painter's font:

```swift
import NxaiTickCG

let painter = CGPainter(width: 1000, height: 520, dpr: 2)
let frame = try chart.frame(measure: painter.measure)
try painter.paint(frame.display)
try painter.writePNG(to: URL(fileURLWithPath: "chart.png"))   // or painter.image() for a view
```

The painter keeps the three layers between frames, so a frame that keeps a layer costs nothing to paint. In a view, call `frame` and `paint` when the chart has changed and draw `painter.image()`.

The sample draws the BTCUSDT chart into a PNG:

```sh
cd bindings/swift
swift run -Xlinker -L$L -Xlinker -rpath -Xlinker $L nxt-render chart.png
```

## Conformance and tests

```sh
cd bindings/swift
swift run -Xlinker -L$L -Xlinker -rpath -Xlinker $L nxt-conformance                     # 16 cases passed, 0 skipped
swift run -Xlinker -L$L -Xlinker -rpath -Xlinker $L nxt-conformance --features replay    # for a core built without the detector
NXT_BIN=$L/nxt swift test -Xlinker -L$L -Xlinker -rpath -Xlinker $L
```

The runner plays every case in `conformance/` and compares statuses, display lists and events byte for byte. The tests also check the builders and readers against the examples of the protocol reference (`bindings/testdata/protocol-examples.json`), paint a frame, and compare a backtest report with `nxt backtest --json` (with the committed report when `NXT_BIN` is not set).
