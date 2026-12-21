# Use the core from Kotlin

`nxaitick` in `bindings/kotlin`: the native chart core and the backtester through the JDK's Foreign Function & Memory API (Java 22 or later), and a painter on Java2D.

## Example

<!-- example: bindings/kotlin/src/samples/kotlin/Quickstart.kt -->
```kotlin
import nxaitick.Bar
import nxaitick.Commands
import nxaitick.DrawOp
import nxaitick.Engine

fun main() {
    val bars = List(120) { Bar(1767225600000 + it * 60_000L, 100.0 + it, 101.0 + it, 99.0 + it, 100.5 + it, 10.0) }
    Engine().use { chart ->
        chart.send(Commands().resize(800f, 400f).setSymbol("DEMO").setBars(bars, 60_000).addIndicator(1, 14, listOf(14.0)))
        val frame = chart.frame() // renders, answers MeasureText, renders again
        frame.ops().filterIsInstance<DrawOp.Text>().forEach { println("text at ${it.x}, ${it.y}: ${it.text}") }
    }
}
```

**The guide checker compares this block with the file; it does not run it.** The file was built with Kotlin 2.5 and run on OpenJDK 27 on macOS (arm64), against the libraries built from this repository (`./build.sh quickstart`). The binding's tests (`./build.sh test`) play the [conformance suite](../../../conformance/README.md) through the binding, paint a frame with Java2D, and compare a backtest report byte for byte with `nxt backtest --json`.

## Result

One line per label of a chart with 120 one-minute bars and an RSI pane, such as `text at 750.0, 207.0: 100` for a price on the axis.

## Install

1. Build the native libraries: `cargo build --release -p nxt-abi -p nxt-sim-abi` ([Native libraries and C headers](../../../include/README.md)).
2. Build the jar: `cd bindings/kotlin && ./build.sh` writes `build/nxaitick.jar`. In a Gradle or Maven project, add `src/main/kotlin` as a source folder instead; there is no Gradle build in the repository.
3. Set `NXAITICK_LIB_DIR` (or `-Dnxaitick.lib.dir`) to the folder of the libraries, and run `java` with `--enable-native-access=ALL-UNNAMED`.

The FFM API is not on Android; there the calls need JNI or JNA. See the [binding's README](../../../bindings/kotlin/README.md).

## Draw a frame

`Java2DPainter` keeps one image per layer, paints the operations of a display list on them, and measures text in the font it draws with (Menlo, or the JDK's monospaced font where Menlo is missing):

```kotlin
val painter = Java2DPainter(1000f, 520f, dpr = 2f)
val frame = chart.frame(painter::measure)
painter.paint(frame.display)
painter.writePng(File("chart.png"))   // or painter.image() for a Swing component
```

A layer the frame keeps is not touched, so a frame that changed only the crosshair redraws only the top layer. `./build.sh sample` draws the BTCUSDT sample into `build/chart.png` this way.

`Commands` has a method for the common commands. For any other, pass the tag and payload of the [protocol reference](../../reference/protocol.md): `Commands().raw(0x0007)` is Fit. [Write a host](write-a-host.md) explains input, text and painting.

## Run a backtest

```kotlin
val report = Simulator().use { sim ->
    sim.backtest(readCsvBars("btcusdt-1h.csv"), "sma-cross", listOf("fast" to "10", "slow" to "30", "qty" to "0.5"),
        SimConfig(balance = "100000", makerFee = "0.0002", spread = "0.01"), closeAtEnd = true)
}
```

`report` is the canonical report JSON, the bytes `nxt backtest --json` writes for the same inputs.

## Check the binding

```sh
cd bindings/kotlin
./build.sh test
```

It runs the tests and then the conformance runner, which prints `15 cases passed, 0 skipped`. `java --enable-native-access=ALL-UNNAMED -cp build/nxaitick.jar nxaitick.ConformanceKt --features replay` skips the case that needs the pattern detector, for a core built without it.
