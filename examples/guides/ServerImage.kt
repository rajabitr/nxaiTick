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
