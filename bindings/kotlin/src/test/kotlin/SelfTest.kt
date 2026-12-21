// The tests of the Kotlin binding, with no test framework (no dependency to download).
// Run with ./build.sh test. Exit status 1 when a test fails.

import nxaitick.Anchor
import nxaitick.Bar
import nxaitick.Commands
import nxaitick.DrawOp
import nxaitick.Engine
import nxaitick.Event
import nxaitick.Java2DPainter
import nxaitick.Point
import nxaitick.Props
import nxaitick.Rect
import nxaitick.Signal
import nxaitick.SimConfig
import nxaitick.Simulator
import nxaitick.Status
import nxaitick.Template
import nxaitick.decodeDrawOp
import nxaitick.decodeEvents
import nxaitick.findSuite
import nxaitick.fixed
import nxaitick.messages
import nxaitick.readCsvBars
import nxaitick.runSuite
import java.io.File
import kotlin.system.exitProcess

private val repo = findSuite()!!.parentFile
private const val T0 = 1767225600000L
private const val T1 = 1767229200000L
private val csv = File(repo, "crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv").path
private var failures = 0

private fun check(ok: Boolean, what: () -> String) { if (!ok) { failures++; println("  FAIL ${what()}") } }
private fun <T> eq(got: T, want: T, what: String) = check(got == want) { "$what: got $got, want $want" }

private fun vectors(): Map<String, ByteArray> {
    val text = File(repo, "bindings/testdata/protocol-examples.json").readText()
    return Regex("\"(\\w+)\": \"([0-9a-f]+)\"").findAll(text).associate { m ->
        m.groupValues[1] to m.groupValues[2].chunked(2).map { it.toInt(16).toByte() }.toByteArray()
    }
}

private fun test(name: String, body: () -> Unit) {
    val before = failures
    try { body() } catch (e: Throwable) { failures++; println("  FAIL $name threw $e") }
    println((if (failures == before) "ok   " else "FAIL ") + name)
}

fun main() {
    val v = vectors()
    test("builders write the examples of protocol.md") {
        val c = { Commands() }
        val cases = mapOf(
            "SetBars" to c().setBars(listOf(Bar(T0, 100.0, 110.5, 99.5, 105.25, 1200.0), Bar(T0 + 60000, 105.25, 106.0, 104.0, 104.5, 800.0)), 60000, 2),
            "UpdateBars" to c().updateBars(listOf(Bar(T0 + 60000, 105.25, 106.0, 104.0, 104.75, 950.0))),
            "Tick" to c().tick(1767225665250, 104.8, 0.25),
            "SetSymbol" to c().setSymbol("BTCUSDT", "Bitcoin / TetherUS", 2),
            "SetChartType" to c().setChartType(9),
            "SetChartType_2" to c().setChartType(10, 0, 0.5, 0, 1),
            "AddIndicator" to c().addIndicator(7, 14, listOf(14.0)),
            "AddDrawing" to c().addDrawing(7, 10, listOf(Anchor(T0, 100.0), Anchor(T1, 110.5)), Props().color(Props.LINE_COLOR, 0x3B82F6FFL)),
            "SetSignals" to c().setSignals(listOf(Signal(1, "breakout", 1, listOf(Anchor(T0, 100.0), Anchor(T1, 102.0)), 101.5, 99.0, listOf(105.0), "B1"))),
            "SetSignalMap" to c().setSignalMap("breakout", listOf(Template(10, listOf(Triple(0, 0, 0), Triple(1, 1, 0)), props = Props().color(Props.LINE_COLOR, 0xF59E0BFFL)))),
            "TextMetrics" to c().textMetrics(0, 11f, 52.5f, "46925.65"),
            "Invalidate" to c().invalidate(true),
            "Resize" to c().resize(800f, 400f, 2f),
            "QueryValues" to c().queryValues(4, 2, 100, 50),
            "ReplayStart" to c().replayStart(T0, 60000),
            "ReplayStep" to c().replayStep(-1),
            "ReplayPlay" to c().replayPlay(10.0),
            "Advance" to c().advance(16.5),
        )
        for ((name, built) in cases) check(built.toByteArray().contentEquals(v[name])) { name }
    }
    test("readers read the examples of protocol.md") {
        fun op(n: String) = decodeDrawOp(messages(v[n]!!)[0])
        fun ev(n: String) = decodeEvents(v[n]!!)[0]
        eq(op("RectBatch"), DrawOp.RectBatch(0x11223344L, listOf(Rect(1f, 2f, 3f, 4f))), "RectBatch")
        eq(op("Lines"), DrawOp.Lines(0x334155FFL, 1f, 1, listOf(listOf(0f, 10.5f, 740f, 10.5f))), "Lines")
        eq(op("Text"), DrawOp.Text(0xE2E8F0FFL, 0, 2, 1, 792f, 123.5f, 11f, "09:30"), "Text")
        eq(op("Polyline"), DrawOp.Polyline(0xF59E0BFFL, 1.5f, 2, listOf(Point(0f, 10f), Point(5f, 12.5f))), "Polyline")
        eq(op("Polygon"), DrawOp.Polygon(0x3B82F633L, listOf(Point(0f, 0f), Point(5f, 0f), Point(5f, 5f))), "Polygon")
        eq(op("Path"), DrawOp.Path(0x3B82F633L, 0x3B82F6FFL, 1.5f, 1, listOf(0, 2, 4), listOf(Point(0f, 0f), Point(5f, 10f), Point(10f, 0f))), "Path")
        eq(ev("MeasureText"), Event.MeasureText(0, 11f, "46925.65"), "MeasureText")
        eq(ev("AlertFired"), Event.AlertFired(3, 9, T1, 105.5, 105.25, 1, false, ""), "AlertFired")
        eq(ev("ReplayState"), Event.ReplayState(1, 1, T0, 10.0, 499), "ReplayState")
        eq(ev("Crosshair"), Event.Crosshair(T0 + 60000, 1, 0), "Crosshair")
        eq(ev("RangeChanged"), Event.RangeChanged(T0, 1767231540000, 0, 99), "RangeChanged")
        eq(ev("SourceError"), Event.SourceError(7, 4, "length out of range"), "SourceError")
        eq(ev("NeedSubBars"), Event.NeedSubBars(T0, T1, 60000), "NeedSubBars")
        eq(ev("DrawingRemoved"), Event.DrawingRemoved(7), "DrawingRemoved")
        val values = ev("Values") as Event.Values
        eq(values.plots[0], listOf(101.5, 102.25), "Values plot 0")
        check(values.fromIndex == 100 && values.plots[1][0] == 99.0 && values.plots[1][1].isNaN()) { "Values $values" }
        check(runCatching { messages(v["Lines"]!!.copyOf(v["Lines"]!!.size - 1)) }.isFailure) { "a truncated buffer was read" }
    }
    test("conformance suite") {
        val report = runSuite(File(repo, "conformance"))
        eq(report.passed.size, 16, "cases passed")
    }
    test("frame loop and painter") {
        val bars = List(200) { Bar(T0 + it * 3_600_000L, 100.0 + it, 101.0 + it, 99.0 + it, 100.5 + it, 10.0) }
        Engine().use { e ->
            e.send(Commands().resize(800f, 400f, 2f).setSymbol("TEST", pricePrecision = 2).setBars(bars, 3_600_000)
                .addIndicator(1, 14, listOf(14.0)).queryValues(9, 0, 195, 5))
            val frame = e.frame()
            eq(frame.renders, 2, "renders")
            check(frame.ops().any { it is DrawOp.Text && it.text == "TEST · 1h" }) { "no title" }
            eq(frame.events.filterIsInstance<Event.Values>().single().plots[3], listOf(295.5, 296.5, 297.5, 298.5, 299.5), "closes")
            val again = e.frame()
            eq(again.renders, 1, "renders of a frame with nothing new")
            eq(again.ops(), listOf(DrawOp.Layer(0, false), DrawOp.Layer(1, false), DrawOp.Layer(2, false)), "kept layers")
            eq(e.submit(0x00FE), Status.UNKNOWN_TAG, "unknown tag")
            val painter = Java2DPainter(800f, 400f, 2f)
            painter.paint(frame.display)
            eq(painter.image().width, 1600, "image width")
            check(painter.measure(0, 11f, "0") > 0f) { "measure" }
        }
    }
    test("backtest report is byte-identical") {
        val config = SimConfig(balance = "100000", makerFee = "0.0002", spread = "0.01", slippage = "atr:0.05:14", tickSize = "0.01", qtyStep = "0.00001")
        val report = Simulator().use {
            it.backtest(readCsvBars(csv), "sma-cross", listOf("fast" to "10", "slow" to "30", "qty" to "0.5"), config, closeAtEnd = true)
        }
        val nxt = System.getenv("NXT_BIN")
        val (want, source) = if (nxt != null) {
            val out = File.createTempFile("nxaitick-kotlin", ".json")
            val p = ProcessBuilder(nxt, "backtest", "--bars", csv, "--strategy", "sma-cross", "--param", "fast=10", "--param", "slow=30",
                "--param", "qty=0.5", "--balance", "100000", "--fee", "0.0004", "--maker-fee", "0.0002", "--spread", "0.01",
                "--slippage", "atr:0.05:14", "--tick-size", "0.01", "--qty-step", "0.00001", "--close-at-end", "--json", out.path)
                .redirectOutput(ProcessBuilder.Redirect.DISCARD).start()
            check(p.waitFor() == 0) { "nxt failed" }
            val bytes = out.readBytes()
            out.delete()
            bytes to "nxt backtest --json"
        } else File(repo, "packages/tick/test/fixtures/backtest-btcusdt-1h-sma-cross.json").readBytes() to "the committed report (set NXT_BIN to compare with the command)"
        check(report.toByteArray().contentEquals(want)) { "the report differs from $source" }
        println("  byte-identical to $source: ${want.size} bytes")
    }
    test("fixed") {
        eq(fixed("75943.12000000"), 7594312000000L, "fixed")
        eq(fixed("-0.00000001"), -1L, "fixed")
        eq(fixed("0.5"), 50000000L, "fixed")
        check(runCatching { fixed("1.123456789") }.isFailure) { "9 decimals accepted" }
    }
    println(if (failures == 0) "all tests passed" else "$failures failures")
    exitProcess(if (failures == 0) 0 else 1)
}
