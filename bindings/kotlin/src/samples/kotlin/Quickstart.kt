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
