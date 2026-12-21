# Use the core from Swift

The `NxaiTick` package in `bindings/swift`: the native chart core and the backtester through a C module map, and `NxaiTickCG`, a painter on Core Graphics.

## Example

<!-- example: bindings/swift/Sources/quickstart/main.swift -->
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

**The guide checker compares this block with the file; it does not run it.** The file is the package's `quickstart` target. It was built and run with Swift 6.2 on macOS (arm64) against the libraries built from this repository. The package's tests (`swift test`) play the [conformance suite](../../../conformance/README.md) through the binding, paint a frame with Core Graphics, and compare a backtest report byte for byte with `nxt backtest --json`. Nothing was built for iOS.

## Result

One line per label of a chart with 120 one-minute bars and an RSI pane, such as `text at 750.0, 207.0: 100` for a price on the axis.

## Install

1. Build the native libraries: `cargo build --release -p nxt-abi -p nxt-sim-abi` ([Native libraries and C headers](../../../include/README.md)).
2. Add the package (`.package(path: "path/to/bindings/swift")`) and depend on `NxaiTick`, and on `NxaiTickCG` to draw.
3. Give the linker the folder of the libraries: `swift build -Xlinker -L$L -Xlinker -rpath -Xlinker $L` with `L` set to `target/release`, or Library Search Paths in Xcode.

For iOS, build the static libraries for the iOS targets and wrap them in an XCFramework. That was not done or tried; see the [binding's README](../../../bindings/swift/README.md).

## Draw a frame

`CGPainter` keeps one bitmap per layer, paints the operations of a display list on them, and measures text with Core Text in the font it draws with (Menlo, which has tabular digits):

```swift
import NxaiTickCG

let painter = CGPainter(width: 1000, height: 520, dpr: 2)
let frame = try chart.frame(measure: painter.measure)
try painter.paint(frame.display)
let image = painter.image()               // a CGImage of the three layers
try painter.writePNG(to: URL(fileURLWithPath: "chart.png"))
```

A layer the frame keeps is not touched, so painting a frame that changed only the crosshair redraws only the top layer. In an `NSView` or `UIView`, run a frame when there is input or data, paint it, and draw `painter.image()`. The `nxt-render` target draws the BTCUSDT sample this way:

```sh
swift run -Xlinker -L$L -Xlinker -rpath -Xlinker $L nxt-render chart.png
```

`Commands` has a method for the common commands. For any other, pass the tag and payload of the [protocol reference](../../reference/protocol.md): `Commands().raw(0x0007)` is Fit. [Write a host](write-a-host.md) explains input, text and painting.

## Run a backtest

```swift
let sim = try Simulator()
var config = SimConfig()
config.balance = "100000"; config.makerFee = "0.0002"; config.spread = "0.01"
let report = try sim.backtest(bars: try readCSVBars(path: "btcusdt-1h.csv"), strategy: "sma-cross",
                              params: [("fast", "10"), ("slow", "30"), ("qty", "0.5")], config: config, closeAtEnd: true)
```

`report` is the canonical report JSON, the bytes `nxt backtest --json` writes for the same inputs.

## Check the binding

```sh
swift run -Xlinker -L$L -Xlinker -rpath -Xlinker $L nxt-conformance
```

It prints `15 cases passed, 0 skipped`. With `--features replay` it skips the case that needs the pattern detector, for a core built without it.
