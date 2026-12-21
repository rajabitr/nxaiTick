// The byte formats of docs/reference/protocol.md: a command builder and readers for the display
// list and the events. Little-endian, 8-byte headers, payloads padded to multiples of 8.
package nxaitick

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.CharacterCodingException
import java.nio.charset.CodingErrorAction
import java.nio.charset.StandardCharsets

const val PROTOCOL_VERSION = 0

/** 0xFFFFFFFF: "the core chooses" for a pane or a price precision. */
const val NO_ID = -1

/** Status codes of nxt_input_submit, nxt_render and the simulator's calls. */
object Status {
    const val OK = 0
    const val TRUNCATED = 1
    const val UNKNOWN_TAG = 2
    const val BAD_PAYLOAD = 3
    const val BAD_ENGINE = 4
    const val TOO_LARGE = 5
    fun name(s: Int): String = listOf("Ok", "Truncated", "UnknownTag", "BadPayload", "BadEngine", "TooLarge").getOrElse(s) { "Status($s)" }
}

internal fun pad8(n: Int) = (n + 7) / 8 * 8

/** A little-endian writer. */
internal class Writer {
    private val out = ByteArrayOutputStream()
    private val scratch = ByteBuffer.allocate(8).order(ByteOrder.LITTLE_ENDIAN)
    private fun put(n: Int) { out.write(scratch.array(), 0, n); scratch.clear() }
    fun u16(v: Int) = apply { scratch.putShort(v.toShort()); put(2) }
    fun u32(v: Int) = apply { scratch.putInt(v); put(4) }
    fun i64(v: Long) = apply { scratch.putLong(v); put(8) }
    fun f32(v: Float) = apply { scratch.putFloat(v); put(4) }
    fun f64(v: Double) = apply { scratch.putDouble(v); put(8) }
    fun bytes(b: ByteArray) = apply { out.write(b) }
    fun pad() = apply { while (out.size() % 8 != 0) out.write(0) }
    fun str(s: String) = apply { bytes(s.toByteArray(StandardCharsets.UTF_8)); pad() }
    val size get() = out.size()
    fun toByteArray(): ByteArray = out.toByteArray()
}

internal fun utf8Len(s: String) = s.toByteArray(StandardCharsets.UTF_8).size

/** One message: the header and the payload, padded to a multiple of 8. */
fun message(tag: Int, payload: ByteArray = ByteArray(0), flags: Int = 0): ByteArray {
    val n = pad8(payload.size)
    return Writer().u16(tag).u16(flags).u32(n).bytes(payload).pad().toByteArray()
}

/** A bar of the chart: time in milliseconds since 1970 (UTC), prices and volume. */
data class Bar(val time: Long, val open: Double, val high: Double, val low: Double, val close: Double, val volume: Double)

/** A point of a drawing or a signal. */
data class Anchor(val time: Long, val price: Double)

private fun Writer.bars(bars: List<Bar>) = apply {
    for (b in bars) i64(b.time).f64(b.open).f64(b.high).f64(b.low).f64(b.close).f64(b.volume)
}

/** A property list (protocol.md, "Property lists"): colors, numbers, integers, booleans, text. */
class Props {
    companion object {
        const val LINE_COLOR = 1; const val LINE_WIDTH = 2; const val LINE_DASH = 3; const val FILL_COLOR = 4
        const val TEXT_COLOR = 5; const val FONT_SIZE = 6; const val TEXT = 11; const val BACKGROUND_COLOR = 13
    }
    private val entries = Writer()
    private val blocks = Writer()
    private var count = 0
    private var blockCount = 0
    private fun entry(key: Int, kind: Int) { entries.u32(key).u32(kind); count++ }

    fun color(key: Int, rgba: Long) = apply { entry(key, 1); entries.u32(rgba.toInt()).u32(0) }
    fun number(key: Int, v: Double) = apply { entry(key, 2); entries.f64(v) }
    fun integer(key: Int, v: Long) = apply { entry(key, 3); entries.i64(v) }
    fun bool(key: Int, v: Boolean) = apply { entry(key, 4); entries.u32(if (v) 1 else 0).u32(0) }
    fun text(key: Int, s: String) = apply {
        entry(key, 5); entries.u32(blockCount).u32(0)
        blocks.u32(5).u32(utf8Len(s)).str(s)
        blockCount++
    }
    fun toByteArray(): ByteArray = Writer().u32(count).u32(blockCount).bytes(entries.toByteArray()).bytes(blocks.toByteArray()).toByteArray()
}

/** One signal of SetSignals. */
data class Signal(
    val id: Int, val type: String, val direction: Int = 0, val points: List<Anchor> = emptyList(),
    val entry: Double? = null, val stop: Double? = null, val targets: List<Double> = emptyList(), val label: String = "",
)

/** One template of SetSignalMap. Each anchor is (time_point, price_source, offset). */
data class Template(val tool: Int, val anchors: List<Triple<Int, Int, Int>>, val flags: Int = 0, val direction: Int = 0, val props: Props = Props())

/** A command buffer. Each method appends one command and returns the builder. */
class Commands {
    private val w = Writer()
    fun toByteArray(): ByteArray = w.toByteArray()
    val size get() = w.size

    /** Any command by its tag: the generic form of every method below. */
    fun raw(tag: Int, payload: ByteArray = ByteArray(0), flags: Int = 0) = apply { w.bytes(message(tag, payload, flags)) }
    private inline fun put(tag: Int, f: Writer.() -> Unit) = raw(tag, Writer().apply(f).toByteArray())

    fun resize(width: Float, height: Float, dpr: Float = 1f) = put(0x0001) { f32(width).f32(height).f32(dpr).u32(0) }
    fun setBars(bars: List<Bar>, intervalMs: Long, pricePrecision: Int = NO_ID) =
        put(0x0002) { u32(bars.size).u32(pricePrecision).i64(intervalMs).bars(bars) }
    fun updateBars(bars: List<Bar>) = put(0x0003) { u32(bars.size).u32(0).bars(bars) }
    fun prependBars(bars: List<Bar>, noMore: Boolean = false) = put(0x000A) { u32(bars.size).u32(if (noMore) 1 else 0).bars(bars) }
    /** kind: 1 down, 2 move, 3 up, 4 cancel, 5 leave, 6 double click. */
    fun pointer(kind: Int, x: Float, y: Float, buttons: Int = 0, modifiers: Int = 0, pointerId: Int = 1, pointerType: Int = 0) =
        put(0x0004) { u32(kind).u32(pointerId).f32(x).f32(y).u32(buttons).u32(modifiers).u32(pointerType).u32(0) }
    fun wheel(x: Float, y: Float, dx: Float, dy: Float, modifiers: Int = 0) = put(0x0005) { f32(x).f32(y).f32(dx).f32(dy).u32(modifiers).u32(0) }
    fun setTheme(theme: Int) = put(0x0006) { u32(theme).u32(0) }
    fun fit() = raw(0x0007)
    fun textMetrics(font: Int, size: Float, width: Float, text: String) =
        put(0x0008) { u32(font).f32(size).f32(width).u32(utf8Len(text)).str(text) }
    fun invalidate(textMetricsChanged: Boolean = false) = raw(0x0009, flags = if (textMetricsChanged) 1 else 0)
    fun tick(timeMs: Long, price: Double, size: Double) = put(0x000B) { i64(timeMs).f64(price).f64(size) }
    fun setInterval(unit: Int, count: Int) = put(0x000C) { u32(unit).u32(count) }
    fun setSymbol(name: String, description: String = "", pricePrecision: Int = NO_ID, sessionStartSeconds: Int = 0) =
        put(0x000F) { u32(pricePrecision).u32(sessionStartSeconds).u32(utf8Len(name)).u32(utf8Len(description)).str(name).str(description) }
    /** Types 0 to 9. */
    fun setChartType(type: Int) = put(0x0010) { u32(type).u32(0) }
    /** Types 10 to 13: Renko, Kagi, Line Break, Point & Figure. */
    fun setChartType(type: Int, mode: Int, value: Double, count: Int, flags: Int = 0) =
        put(0x0010) { u32(type).u32(mode).f64(value).u32(count).u32(flags) }
    fun addIndicator(id: Int, kind: Int, params: List<Double> = emptyList(), pane: Int = NO_ID, side: Int = 0) =
        put(0x0015) { u32(id).u32(kind).u32(pane).u32(side).u32(params.size).u32(0); params.forEach { f64(it) } }
    fun setIndicatorParams(id: Int, params: List<Double>) = put(0x0016) { u32(id).u32(params.size); params.forEach { f64(it) } }
    fun removeSource(id: Int) = put(0x0017) { u32(id).u32(0) }
    fun setStyle(key: Int, rgba: Long) = put(0x001C) { u32(key).u32(rgba.toInt()) }
    fun queryValues(requestId: Int, sourceId: Int, fromIndex: Int, count: Int) = put(0x001D) { u32(requestId).u32(sourceId).u32(fromIndex).u32(count) }
    fun setTool(tool: Int, stayArmed: Boolean = false) = put(0x0020) { u32(tool).u32(if (stayArmed) 1 else 0) }
    fun addDrawing(id: Int, tool: Int, anchors: List<Anchor>, props: Props = Props(), pane: Int = 0, flags: Int = 0, z: Int = 0) =
        put(0x0021) {
            u32(id).u32(tool).u32(pane).u32(flags).u32(z).u32(anchors.size)
            anchors.forEach { i64(it.time).f64(it.price) }
            bytes(props.toByteArray())
        }
    fun removeDrawing(id: Int) = put(0x0023) { u32(id).u32(0) }
    fun setSignalMap(type: String, templates: List<Template>) = put(0x0030) {
        u32(utf8Len(type)).u32(templates.size).str(type)
        for (t in templates) {
            val props = t.props.toByteArray()
            u32(t.tool).u32(t.anchors.size).u32(t.flags).u32(t.direction).u32(props.size).u32(0)
            t.anchors.forEach { (tp, ps, off) -> u32(tp).u32(ps).u32(off).u32(0) }
            bytes(props)
        }
    }
    fun setSignals(signals: List<Signal>, merge: Boolean = false) = put(0x0031) {
        u32(if (merge) 1 else 0).u32(signals.size)
        for (s in signals) {
            val flags = (if (s.entry != null) 1 else 0) or (if (s.stop != null) 2 else 0)
            u32(s.id).u32(s.direction).u32(s.points.size).u32(s.targets.size).u32(flags).u32(utf8Len(s.type)).u32(utf8Len(s.label)).u32(0)
            f64(s.entry ?: 0.0).f64(s.stop ?: 0.0)
            s.points.forEach { i64(it.time).f64(it.price) }
            s.targets.forEach { f64(it) }
            str(s.type).str(s.label)
        }
    }
    fun clearSignals() = put(0x0032) { u32(0).u32(0).u32(0).u32(0) }
    fun replayStart(atMs: Long, subIntervalMs: Long = 0) = put(0x0040) { i64(atMs).i64(subIntervalMs) }
    fun replayStop() = raw(0x0041)
    fun replayPlay(speed: Double) = put(0x0042) { f64(speed) }
    fun replayPause() = raw(0x0043)
    fun replayStep(steps: Int) = put(0x0044) { u32(steps).u32(0) }
    fun replaySeek(atMs: Long) = put(0x0045) { i64(atMs) }
    fun advance(elapsedMs: Double) = put(0x0046) { f64(elapsedMs) }
    fun setSubBars(bars: List<Bar>, intervalMs: Long) = put(0x0047) { u32(bars.size).u32(0).i64(intervalMs).bars(bars) }
    fun replayPick(on: Boolean) = put(0x0048) { u32(if (on) 1 else 0).u32(0) }
}

// ---- Reading ----

class ProtocolException(message: String) : RuntimeException("nxaitick: protocol error: $message")

/** One message of a display list or an events buffer. */
class Msg(val tag: Int, val payload: ByteArray)

/** Splits a buffer into messages, checking the framing. */
fun messages(b: ByteArray): List<Msg> {
    val out = ArrayList<Msg>()
    val bb = ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN)
    var at = 0
    while (at < b.size) {
        if (at + 8 > b.size) throw ProtocolException("offset $at: the header runs past the end")
        val n = bb.getInt(at + 4)
        if (n < 0 || n % 8 != 0) throw ProtocolException("offset $at: payload_len $n is not a multiple of 8")
        if (at.toLong() + 8 + n > b.size) throw ProtocolException("offset $at: the payload runs past the end")
        out.add(Msg(bb.getShort(at).toInt() and 0xFFFF, b.copyOfRange(at + 8, at + 8 + n)))
        at += 8 + n
    }
    return out
}

internal class Reader(val p: ByteArray) {
    private val bb = ByteBuffer.wrap(p).order(ByteOrder.LITTLE_ENDIAN)
    val size get() = p.size
    fun byte(at: Int) = p[at].toInt() and 0xFF
    fun u32(at: Int) = bb.getInt(at)
    fun i64(at: Int) = bb.getLong(at)
    fun f32(at: Int) = bb.getFloat(at)
    fun f64(at: Int) = bb.getDouble(at)
    fun str(at: Int, n: Int): String {
        if (n < 0 || at + pad8(n) != size) throw ProtocolException("a string with the wrong length")
        try {
            return StandardCharsets.UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPORT)
                .decode(ByteBuffer.wrap(p, at, n)).toString()
        } catch (e: CharacterCodingException) {
            throw ProtocolException("a string that is not UTF-8")
        }
    }
    fun points(at: Int, n: Int) = List(n) { Point(f32(at + 8 * it), f32(at + 8 * it + 4)) }
}

data class Point(val x: Float, val y: Float)
data class Rect(val x: Float, val y: Float, val width: Float, val height: Float)

/** One draw operation. Colors are 0xRRGGBBAA in the low 32 bits of a Long. */
sealed interface DrawOp {
    data class Layer(val layer: Int, val repaint: Boolean) : DrawOp
    data class RectBatch(val rgba: Long, val rects: List<Rect>) : DrawOp
    /** dash: 0 solid, 1 dashed, 2 dotted. Each segment is x1, y1, x2, y2. */
    data class Lines(val rgba: Long, val width: Float, val dash: Int, val segments: List<List<Float>>) : DrawOp
    /** align: 0 left, 1 center, 2 right. baseline: 0 alphabetic, 1 middle, 2 top, 3 bottom. */
    data class Text(val rgba: Long, val font: Int, val align: Int, val baseline: Int, val x: Float, val y: Float, val size: Float, val text: String) : DrawOp
    data class ClipSet(val rect: Rect) : DrawOp
    data object ClipClear : DrawOp
    data class Polyline(val rgba: Long, val width: Float, val dash: Int, val points: List<Point>) : DrawOp
    data class Polygon(val rgba: Long, val points: List<Point>) : DrawOp
    /** verbs: 0 M, 1 L, 2 Q, 3 C, 4 Z. */
    data class Path(val fill: Long, val stroke: Long, val width: Float, val dash: Int, val verbs: List<Int>, val points: List<Point>) : DrawOp
    data class Unknown(val tag: Int, val payload: ByteArray) : DrawOp, Event
}

private fun color(v: Int) = v.toLong() and 0xFFFFFFFFL
private fun need(ok: Boolean, what: String) { if (!ok) throw ProtocolException(what) }
private val VERB_POINTS = intArrayOf(1, 1, 2, 3, 0)

fun decodeDrawOp(m: Msg): DrawOp {
    val r = Reader(m.payload)
    val n = r.size
    return when (m.tag) {
        0x0103 -> { need(n == 8 && r.u32(0) in 0..2 && r.u32(4) and 1.inv() == 0, "Layer"); DrawOp.Layer(r.u32(0), r.u32(4) and 1 == 1) }
        0x0101 -> {
            need(n >= 8 && n.toLong() == 8 + 16L * r.u32(4), "RectBatch: count")
            DrawOp.RectBatch(color(r.u32(0)), List(r.u32(4)) { val a = 8 + 16 * it; Rect(r.f32(a), r.f32(a + 4), r.f32(a + 8), r.f32(a + 12)) })
        }
        0x0102 -> {
            need(n >= 16 && n.toLong() == 16 + 16L * r.u32(4) && r.u32(12) in 0..2, "Lines: count or dash")
            DrawOp.Lines(color(r.u32(0)), r.f32(8), r.u32(12), List(r.u32(4)) { val a = 16 + 16 * it; listOf(r.f32(a), r.f32(a + 4), r.f32(a + 8), r.f32(a + 12)) })
        }
        0x0104 -> {
            need(n >= 24 && r.byte(5) <= 2 && r.byte(6) <= 3 && r.byte(7) == 0, "Text")
            DrawOp.Text(color(r.u32(0)), r.byte(4), r.byte(5), r.byte(6), r.f32(8), r.f32(12), r.f32(16), r.str(24, r.u32(20)))
        }
        0x0105 -> { need(n == 16, "ClipSet"); DrawOp.ClipSet(Rect(r.f32(0), r.f32(4), r.f32(8), r.f32(12))) }
        0x0106 -> { need(n == 0, "ClipClear"); DrawOp.ClipClear }
        0x0107 -> {
            need(n >= 16 && n.toLong() == 16 + 8L * r.u32(4) && r.u32(12) in 0..2, "Polyline: count or dash")
            DrawOp.Polyline(color(r.u32(0)), r.f32(8), r.u32(12), r.points(16, r.u32(4)))
        }
        0x0108 -> {
            need(n >= 8 && n.toLong() == 8 + 8L * r.u32(4), "Polygon: count")
            DrawOp.Polygon(color(r.u32(0)), r.points(8, r.u32(4)))
        }
        0x0109 -> {
            need(n >= 24, "Path")
            val nv = r.u32(16); val np = r.u32(20)
            need(nv in 0..65536 && np >= 0 && r.u32(12) in 0..2 && n.toLong() == 24L + pad8(nv) + 8L * np, "Path: counts")
            val verbs = List(nv) { r.byte(24 + it) }
            need(verbs.all { it <= 4 } && (verbs.firstOrNull() ?: 0) == 0, "Path: verbs")
            need(verbs.sumOf { VERB_POINTS[it] } == np, "Path: point count")
            DrawOp.Path(color(r.u32(0)), color(r.u32(4)), r.f32(8), r.u32(12), verbs, r.points(24 + pad8(nv), np))
        }
        else -> DrawOp.Unknown(m.tag, m.payload)
    }
}

/** Reads a frame and checks the rules of "Frames and layers". */
fun decodeDisplayList(b: ByteArray): List<DrawOp> {
    val ops = ArrayList<DrawOp>()
    val layers = ArrayList<Int>()
    var kept = false
    for (m in messages(b)) {
        val op = decodeDrawOp(m)
        when (op) {
            is DrawOp.Layer -> { layers.add(op.layer); kept = !op.repaint }
            is DrawOp.Unknown -> {}
            else -> need(layers.isNotEmpty() && !kept, "an operation before the first Layer or after a kept layer")
        }
        ops.add(op)
    }
    if (b.isNotEmpty()) need(layers == listOf(0, 1, 2), "a frame names every layer once, in order")
    return ops
}

/** One event of the core. */
sealed interface Event {
    data class MeasureText(val font: Int, val size: Float, val text: String) : Event
    data class Cursor(val cursor: Int) : Event
    data class NeedHistory(val beforeMs: Long, val count: Int) : Event
    data class RangeChanged(val fromMs: Long, val toMs: Long, val firstIndex: Int, val lastIndex: Int) : Event
    data class SourceError(val id: Int, val code: Int, val message: String) : Event
    data class Crosshair(val timeMs: Long, val index: Int, val pane: Int) : Event
    /** plots[p][i] is plot p at bar fromIndex + i. */
    data class Values(val requestId: Int, val sourceId: Int, val fromIndex: Int, val plots: List<List<Double>>) : Event
    /** DrawingCreated (changed false) or DrawingChanged; props is the raw property list. */
    data class Drawing(val changed: Boolean, val id: Int, val tool: Int, val pane: Int, val flags: Int, val z: Int, val anchors: List<Anchor>, val props: ByteArray) : Event
    data class DrawingRemoved(val id: Int) : Event
    data class SelectionChanged(val id: Int) : Event
    data class ToolChanged(val tool: Int, val flags: Int) : Event
    data class Exported(val requestId: Int, val json: String) : Event
    data class DrawingRejected(val id: Int, val code: Int) : Event
    data class AlertFired(val alertId: Int, val drawingId: Int, val timeMs: Long, val price: Double, val linePrice: Double, val direction: Int, val replayed: Boolean, val label: String) : Event
    data class SignalClicked(val id: Int) : Event
    /** mode: 0 off, 1 paused, 2 playing, 3 ended. */
    data class ReplayState(val mode: Int, val flags: Int, val cursorMs: Long, val speed: Double, val index: Int) : Event
    data class NeedSubBars(val fromMs: Long, val toMs: Long, val intervalMs: Long) : Event
}

private val EVENT_SIZES = mapOf(
    0x0201 to 16, 0x0202 to 8, 0x0203 to 16, 0x0204 to 24, 0x0205 to 16, 0x0206 to 16, 0x0207 to 24, 0x0210 to 24, 0x0211 to 24,
    0x0212 to 8, 0x0213 to 8, 0x0214 to 8, 0x0215 to 8, 0x0216 to 8, 0x0220 to 40, 0x0222 to 8, 0x0230 to 32, 0x0231 to 24,
)

fun decodeEvent(m: Msg): Event {
    val r = Reader(m.payload)
    EVENT_SIZES[m.tag]?.let { need(r.size >= it, "event 0x%04x: payload too short".format(m.tag)) }
    return when (m.tag) {
        0x0201 -> Event.MeasureText(r.u32(0), r.f32(4), r.str(16, r.u32(8)))
        0x0202 -> Event.Cursor(r.u32(0))
        0x0203 -> Event.NeedHistory(r.i64(0), r.u32(8))
        0x0204 -> Event.RangeChanged(r.i64(0), r.i64(8), r.u32(16), r.u32(20))
        0x0205 -> Event.SourceError(r.u32(0), r.u32(4), r.str(16, r.u32(8)))
        0x0206 -> Event.Crosshair(r.i64(0), r.u32(8), r.u32(12))
        0x0207 -> {
            val pc = r.u32(12); val n = r.u32(16)
            need(r.size.toLong() == 24 + 8L * pc * n, "Values: counts")
            Event.Values(r.u32(0), r.u32(4), r.u32(8), List(pc) { p -> List(n) { r.f64(24 + 8 * (p * n + it)) } })
        }
        0x0210, 0x0211 -> {
            val n = r.u32(20)
            need(n >= 0 && r.size >= 24 + 16 * n, "Drawing: anchors")
            Event.Drawing(m.tag == 0x0211, r.u32(0), r.u32(4), r.u32(8), r.u32(12), r.u32(16),
                List(n) { Anchor(r.i64(24 + 16 * it), r.f64(32 + 16 * it)) }, m.payload.copyOfRange(24 + 16 * n, r.size))
        }
        0x0212 -> Event.DrawingRemoved(r.u32(0))
        0x0213 -> Event.SelectionChanged(r.u32(0))
        0x0214 -> Event.ToolChanged(r.u32(0), r.u32(4))
        0x0215 -> Event.Exported(r.u32(0), r.str(8, r.u32(4)))
        0x0216 -> Event.DrawingRejected(r.u32(0), r.u32(4))
        0x0220 -> Event.AlertFired(r.u32(0), r.u32(4), r.i64(8), r.f64(16), r.f64(24), r.byte(32), r.byte(33) and 1 == 1, r.str(40, r.u32(36)))
        0x0222 -> Event.SignalClicked(r.u32(0))
        0x0230 -> Event.ReplayState(r.u32(0), r.u32(4), r.i64(8), r.f64(16), r.u32(24))
        0x0231 -> Event.NeedSubBars(r.i64(0), r.i64(8), r.i64(16))
        else -> DrawOp.Unknown(m.tag, m.payload)
    }
}

/** Reads an events buffer. Unknown tags come back as DrawOp.Unknown. */
fun decodeEvents(b: ByteArray): List<Event> = messages(b).map(::decodeEvent)

/** The width the conformance suite's answers use: each character is 7 × size / 12 wide. */
fun conformanceWidth(font: Int, size: Float, text: String): Float = text.codePointCount(0, text.length).toFloat() * 7f * size / 12f
