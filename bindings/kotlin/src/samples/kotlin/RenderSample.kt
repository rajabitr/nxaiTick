// RenderSample [out.png] [bars.csv]: draws a chart of the BTCUSDT sample with Java2D into a PNG,
// then runs a backtest on the same bars, and prints a summary of both.

import nxaitick.Anchor
import nxaitick.Bar
import nxaitick.Commands
import nxaitick.Engine
import nxaitick.Java2DPainter
import nxaitick.Props
import nxaitick.SimConfig
import nxaitick.Simulator
import nxaitick.findSuite
import nxaitick.readCsvBars
import java.io.File

fun main(args: Array<String>) {
    val out = File(args.getOrElse(0) { "nxt-render-kotlin.png" })
    val csv = args.getOrNull(1) ?: File(findSuite()?.parentFile, "crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv").path
    val simBars = readCsvBars(csv)
    val bars = simBars.map { Bar(it.time, it.open / 1e8, it.high / 1e8, it.low / 1e8, it.close / 1e8, it.volume / 1e8) }

    val painter = Java2DPainter(1000f, 520f, 2f)
    Engine().use { chart ->
        chart.send(
            Commands()
                .resize(1000f, 520f, 2f)
                .setSymbol("BTCUSDT", "Bitcoin / TetherUS", 2)
                .setBars(bars, 3_600_000, 2)
                .addIndicator(1, 2, listOf(50.0)) // EMA 50 on the main pane
                .addIndicator(2, 14, listOf(14.0)) // RSI 14 in a pane of its own
                .addDrawing(10, 13, listOf(Anchor(bars[bars.size - 80].time, 46000.0)), Props().color(Props.LINE_COLOR, 0xF59E0BFFL)),
        )
        val frame = chart.frame(painter::measure)
        painter.paint(frame.display)
        painter.writePng(out)
        println("frame: ${frame.display.size} bytes, ${frame.ops().size} operations, ${frame.renders} renders, painted to ${out.path}")
    }

    Simulator().use { sim ->
        val config = SimConfig(balance = "100000", makerFee = "0.0002", spread = "0.01", slippage = "atr:0.05:14", tickSize = "0.01", qtyStep = "0.00001")
        val report = sim.backtest(simBars, "sma-cross", listOf("fast" to "10", "slow" to "30", "qty" to "0.5"), config, closeAtEnd = true)
        val equity = Regex("\"final_equity\":\"([^\"]+)\"").find(report)!!.groupValues[1]
        val trades = Regex("\"trades\":(\\d+)").find(report)!!.groupValues[1]
        println("backtest: ${report.length} bytes of report, equity 100000 -> $equity, $trades trades")
    }
}
