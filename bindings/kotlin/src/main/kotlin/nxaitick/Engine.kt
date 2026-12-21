// The chart core through its C ABI (include/nxaitick.h).
package nxaitick

import java.lang.foreign.MemorySegment

/** nxt_abi_version(): the protocol the native core speaks. */
fun abiVersion(): Int = Native.chart.abiVersion.invoke() as Int

/** A call that returned a status other than Ok. */
class StatusException(val call: String, val status: Int) : RuntimeException("nxaitick: $call returned ${Status.name(status)} ($status)")

/** Measures a string: font role, size in CSS pixels, text -> width in CSS pixels. */
typealias Measure = (font: Int, size: Float, text: String) -> Float

/** What one call of Engine.frame produced. */
class Frame(val display: ByteArray, val events: List<Event>, val renders: Int) {
    fun ops(): List<DrawOp> = decodeDisplayList(display)
}

/** One chart engine. Close it (it is AutoCloseable). */
class Engine : AutoCloseable {
    private val lib = Native.chart
    var handle: Int = 0
        private set
    private var pending = ByteArray(0)

    init {
        val v = lib.abiVersion.invoke() as Int
        require(v == PROTOCOL_VERSION) { "nxaitick: the core speaks protocol $v, this binding $PROTOCOL_VERSION" }
        handle = lib.engineNew.invoke() as Int
        check(handle != 0) { "nxaitick: no engine could be created" }
    }

    /** Frees the engine. Closing twice is harmless. */
    override fun close() {
        if (handle != 0) { lib.engineFree.invoke(handle); handle = 0 }
    }

    /** Writes a command buffer into the core and applies it. Returns the status. */
    fun submit(bytes: ByteArray): Int = lib.submit(handle, bytes)
    fun submit(commands: Commands): Int = submit(commands.toByteArray())
    /** Submits one command by its tag (any command of the protocol). */
    fun submit(tag: Int, payload: ByteArray = ByteArray(0)): Int = submit(message(tag, payload))

    fun render(): Int = lib.render!!.invoke(handle) as Int

    /** A copy of the frame built by the last render. */
    fun displayList(): ByteArray = Native.copyOut(lib.displayPtr!!.invoke(handle) as MemorySegment, lib.displayLen!!.invoke(handle) as Int)

    /** A copy of the events closed by the last render. */
    fun eventsBytes(): ByteArray = Native.copyOut(lib.eventsPtr.invoke(handle) as MemorySegment, lib.eventsLen.invoke(handle) as Int)

    fun events(): List<Event> = decodeEvents(eventsBytes())

    /** Queues commands for the next frame. */
    fun send(commands: Commands) { pending += commands.toByteArray() }

    /**
     * Runs "A frame, step by step" of protocol.md: submits what was queued, renders, answers
     * MeasureText with [measure] and renders again, at most three renders in all.
     */
    fun frame(measure: Measure = ::conformanceWidth): Frame {
        val events = ArrayList<Event>()
        var renders = 0
        while (true) {
            if (pending.isNotEmpty()) {
                val dropped = pending
                pending = ByteArray(0)
                val status = submit(dropped)
                if (status != Status.OK) {
                    // Nothing was applied: repaint everything with the next frame, and measure
                    // again if the dropped commands said that text metrics changed.
                    pending = message(0x0009, flags = metricsChanged(dropped))
                    throw StatusException("nxt_input_submit", status)
                }
            }
            val status = render()
            renders++
            if (status != Status.OK) throw StatusException("nxt_render", status)
            val now = events()
            events += now
            val answers = Commands()
            for (e in now) if (e is Event.MeasureText) answers.textMetrics(e.font, e.size, measure(e.font, e.size, e.text), e.text)
            pending += answers.toByteArray()
            if (answers.size == 0 || renders == 3) return Frame(displayList(), events, renders)
        }
    }
}

/** 1 when a command buffer holds an Invalidate with bit 0 (text metrics changed) set. */
internal fun metricsChanged(b: ByteArray): Int {
    val bb = java.nio.ByteBuffer.wrap(b).order(java.nio.ByteOrder.LITTLE_ENDIAN)
    var at = 0
    while (at + 8 <= b.size) {
        if (bb.getShort(at).toInt() == 0x0009 && bb.getShort(at + 2).toInt() and 1 == 1) return 1
        at += 8 + bb.getInt(at + 4)
    }
    return 0
}
