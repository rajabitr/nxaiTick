# Render chart images on a server

Draw a chart into a PNG without a browser: for a report, an email, a chat bot, a scheduled job.

## Example

<!-- example: examples/guides/ServerImage.kt -->
```kotlin
import nxaitick.*
import java.io.File

fun main() {
    val bars = List(200) { i -> val c = 100 + 10 * Math.sin(i / 12.0); Bar(1_767_225_600_000 + i * 3_600_000L, c - 1, c + 2, c - 2, c + 1, 100.0 + i % 50) }
    val painter = Java2DPainter(800f, 400f, 2f)
    Engine().use { chart ->
        chart.send(Commands().resize(800f, 400f, 2f).setSymbol("DEMO").setBars(bars, 3_600_000, 2).addIndicator(1, 14, listOf(14.0)))
        val frame = chart.frame(painter::measure)
        painter.paint(frame.display)
        painter.writePng(File("chart.png"))
    }
}
```

The program makes 200 hourly bars out of a sine wave, adds an RSI, and draws the chart at 800 × 400 with a pixel ratio of 2 into `chart.png`. It uses the Kotlin binding's `Java2DPainter`, which draws with Java2D and so works on a machine with no display.

**This was run.** I built the binding from `bindings/kotlin/src/main/kotlin` with `kotlinc` into a scratch folder (the repository's `build.sh` would have written into `bindings/`), built the native library with `cargo build --release -p nxt-abi`, and ran the program with OpenJDK 27 from Homebrew:

```
NXAITICK_LIB_DIR=target/release java --enable-native-access=ALL-UNNAMED \
  -Djava.awt.headless=true -cp nxaitick.jar:server.jar ServerImageKt
```

## Result

It wrote `chart.png` (in the folder it ran in; mine was `/private/tmp/claude-501/s/680393265981/scratchpad/guides2/img/run/chart.png`): a PNG of 1600 × 800 pixels, 8-bit RGBA, 99,358 bytes. I opened it: two humps of green candles on a dark background with a volume bar below them, the price axis on the right, an `RSI 14` pane under them and the time axis at the bottom. I did not compare it pixel by pixel with anything.

## Options

**Three painters exist, and two make PNGs.**

| Binding | Painter | Runs on | Status |
|---|---|---|---|
| Kotlin | `Java2DPainter`: `paint(display)`, `writePng(file)`, `image()` for a `BufferedImage` | Any JDK 22 or later, headless included | Run: the example above, and the repository's sample (`RenderSampleKt`) |
| Swift | `CGPainter` in `NxaiTickCG`: `paint`, `writePNG(to:)`, `image()` for a `CGImage` | macOS and iOS only: Core Graphics and Core Text are Apple's | Run: the repository's `nxt-render` sample, on macOS |
| Python, Go | None. They decode the display list into typed operations and you draw them | Anywhere | Not run, nothing to run: I did not write a painter |

For a Linux server the Kotlin binding is the one that works without a display. **I ran it on macOS only.** Java2D in headless mode works on Linux with the JDK's fonts installed, but I did not try it there. `Java2DPainter` asks for Menlo and, if there is none, takes the JDK's monospaced font; on a server that is DejaVu Sans Mono or whatever the system has. The core is told the width of every string, so a font that is not Menlo still gives a chart that is laid out right, with other letters.

**The two samples agree.** The repository's samples draw the BTCUSDT bars of the test data, with an EMA, an RSI and a horizontal line, into a 2000 × 1040 PNG, and then run a backtest. I ran both, from the same libraries, with the same bars:

| | Kotlin `RenderSampleKt` | Swift `nxt-render` |
|---|---|---|
| Output | `chart-kotlin.png`, 145,327 bytes | `chart-swift.png`, 164,457 bytes |
| Frame | 11864 bytes, 54 operations, 2 renders | 11864 bytes, 54 operations, 2 renders |
| Backtest | 100000 → 109669.268006, 33 trades | 100000 → 109669.268006, 33 trades |

The PNGs have different sizes because the two painters rasterize differently; the frames the core produced and the backtest, which do not depend on a painter, are identical. I looked at the Kotlin picture only. For the Swift sample, I gave the data file as the second argument (`nxt-render chart.png <path to btcusdt-1h.csv>`). When I ran it from a folder outside the checkout without the second argument, it did not finish in six minutes of CPU time and I stopped it. I did not find out why.

**A different route: a headless browser.** The web chart can take a picture itself ([Export the chart as an image](../20-chart/screenshot.md)); on a server that means a headless Chromium (Playwright or Puppeteer) that loads the page and calls `chart.screenshot()`. I did not run that for this guide. It is slower and heavier than the native routes, but it draws exactly what the web chart draws, with the browser's fonts.

## What the painter needs from you

- **The size and the ratio.** `Java2DPainter(800f, 400f, 2f)` and `resize(800f, 400f, 2f)` must agree. The PNG is the size times the ratio.
- **Measuring.** Pass `painter::measure` to `chart.frame(...)`, so the core is told the width of text in the font that will be drawn. Without it, `frame()` assumes the conformance suite's widths, and labels will not fit.
- **Precision.** `setBars(bars, intervalMs, 2)` has the number of decimals of the price. Without it my first picture showed prices like `93.3221934`.
- **One engine per chart.** An `Engine` is a handle on native memory: use `use { }` as the example does, or call `close()`.

## Pitfalls

- **`--enable-native-access`.** Without it the JDK prints a warning on the first native call.
- **Where the library is.** The binding looks for the native library in `NXAITICK_LIB_DIR`, in `-Dnxaitick.lib.dir`, or in `target/release` above the working folder. A server job that runs elsewhere must set one.
- **Java version.** The binding needs Java 22 or later because it uses the Foreign Function and Memory API.
- **No display on Linux.** Set `-Djava.awt.headless=true`. I did so on macOS, where it also worked; I did not run Linux.
- **Swift on Linux.** `NxaiTickCG` is Core Graphics. On Linux you have the Swift binding without a painter.

## Related

- [Use the core from Kotlin](kotlin.md)
- [Use the core from Swift](swift.md)
- [Use the core from Python](python.md)
- [Export the chart as an image](../20-chart/screenshot.md)
- [Put the chart in a desktop app](desktop.md)
