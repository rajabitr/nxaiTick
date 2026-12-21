# nxaitick for Kotlin and the JVM

A Kotlin binding for the native core of nxaiTick, through the JDK's Foreign Function & Memory API (`java.lang.foreign`). It needs Java 22 or later and has no dependencies: no JNI code, no JNA.

- `Engine`: one chart. `send` queues commands, `frame(measure)` runs the paint loop of the protocol (submit, render, answer `MeasureText`, render again) and returns the display list and the events. `submit(bytes)`, `submit(tag, payload)`, `render()`, `displayList()`, `eventsBytes()` and `events()` are the C calls one to one.
- `Commands`: a builder with a method for each common command (`resize`, `setBars`, `updateBars`, `tick`, `setSymbol`, `setChartType`, `addIndicator`, `addDrawing`, `setSignals`, `setSignalMap`, the replay commands, `queryValues`, and others) and `raw(tag, payload, flags)` for every other command.
- `decodeDisplayList` and `decodeEvents`: `sealed interface DrawOp` and `sealed interface Event`, with `DrawOp.Unknown` for tags this version does not know. A broken frame throws `ProtocolException`.
- `Simulator`: the paper broker and the backtester. `backtest(bars, strategy, params, config, closeAtEnd = true)` returns the report JSON, byte for byte what `nxt backtest --json` writes.
- `Java2DPainter`: paints a display list with Java2D, one image per layer, and measures text in the font it draws with.

Colors are `0xRRGGBBAA` in the low 32 bits of a `Long`.

## Build

The binding is built with `kotlinc` and run with `java`; there is no Gradle build. Tested here with Kotlin 2.5.0 and OpenJDK 27 on macOS (arm64).

1. Build the native libraries ([include/README.md](../../include/README.md#building)):

   ```sh
   cargo build --release -p nxt-abi -p nxt-sim-abi
   ```

2. Build `build/nxaitick.jar` (the Kotlin runtime is included):

   ```sh
   cd bindings/kotlin
   ./build.sh
   ```

   In a Gradle or Maven project, add `src/main/kotlin` as a source folder instead.

3. Tell it where the libraries are: `-Dnxaitick.lib.dir=<folder>` or `NXAITICK_LIB_DIR=<folder>`; otherwise it looks in `target/release` of a checkout above the working folder. Run with `--enable-native-access=ALL-UNNAMED` (or the name of your module), or the JDK prints a warning on the first native call.

## Example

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

`frame()` answers `MeasureText` with the width of the conformance suite (7 × size / 12 per character). To draw, measure with the painter's font: `chart.frame(painter::measure)`, then `painter.paint(frame.display)`.

```sh
./build.sh quickstart   # the example above
./build.sh sample       # draws the BTCUSDT sample into build/chart.png and runs a backtest on it
```

## Android

The FFM API is not on Android. The protocol code (`Protocol.kt`) and the painter's shape carry over; the calls into the library need a small JNI shim or JNA there, and a painter on `android.graphics.Canvas`. Neither is written yet.

## Conformance and tests

```sh
./build.sh test
java --enable-native-access=ALL-UNNAMED -cp build/nxaitick.jar nxaitick.ConformanceKt --features replay   # for a core built without the detector
```

`./build.sh test` runs the tests (`src/test/kotlin/SelfTest.kt`, no test framework) and then the conformance runner, which plays every case in `conformance/` and compares statuses, display lists and events byte for byte. The tests check the builders and readers against the examples of the protocol reference (`bindings/testdata/protocol-examples.json`), paint a frame, and compare a backtest report with `nxt backtest --json` when `NXT_BIN` names the command (with the committed report otherwise).
