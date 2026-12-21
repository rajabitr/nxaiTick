// The simulator through its C ABI (include/nxaitick_sim.h): a paper broker and the backtester.
package nxaitick

import java.io.File
import java.lang.foreign.MemorySegment

private val DECIMAL = Regex("^-?(\\d*)(?:\\.(\\d*))?$")

/** Parses a decimal as fixed-point units (value × 10⁸), exactly as the simulator's own parser: at most 8 decimals. */
fun fixed(text: String): Long {
    val m = DECIMAL.matchEntire(text) ?: throw IllegalArgumentException("nxaitick: $text is not a decimal with at most 8 places")
    val int = m.groupValues[1]
    val rawFrac = m.groupValues[2]
    require(int.isNotEmpty() || rawFrac.isNotEmpty()) { "nxaitick: $text is not a decimal" }
    val frac = rawFrac.trimEnd('0')
    require(frac.length <= 8) { "nxaitick: $text has more than 8 decimals" }
    val units = Math.addExact(Math.multiplyExact(if (int.isEmpty()) 0L else int.toLong(), 100_000_000L), (frac + "00000000").take(8).toLong())
    return if (text.startsWith("-")) -units else units
}

/** A bar in fixed-point units. */
data class SimBar(val time: Long, val open: Long, val high: Long, val low: Long, val close: Long, val volume: Long)

/** Reads the CSV of `nxt` (header time_ms,open,high,low,close,volume), exactly. */
fun readCsvBars(path: String): List<SimBar> {
    val lines = File(path).readLines()
    require(lines.firstOrNull()?.trim() == "time_ms,open,high,low,close,volume") { "$path: the header is not time_ms,open,high,low,close,volume" }
    return lines.drop(1).filter { it.isNotBlank() }.map { line ->
        val c = line.trim().split(",")
        require(c.size == 6) { "$path: bad line $line" }
        SimBar(c[0].toLong(), fixed(c[1]), fixed(c[2]), fixed(c[3]), fixed(c[4]), fixed(c[5]))
    }
}

/** SimConfigure. Amounts are decimal strings; the defaults are those of `nxt backtest`. */
data class SimConfig(
    val balance: String = "10000", val leverage: String = "1", val maintenance: String = "0", val takerFee: String = "0.0004",
    /** null: the taker fee. */
    val makerFee: String? = null, val fixedFee: String = "0", val spread: String = "0", val tickSize: String = "0", val qtyStep: String = "0",
    /** none, ticks:N or atr:MULT:LEN. */
    val slippage: String = "none",
    /** Empty: conservative. */
    val policy: String = "", val currency: String = "",
) {
    fun payload(): ByteArray {
        var kind = 0; var n = 0; var mult = 0L
        val parts = slippage.split(":")
        when {
            parts[0] == "ticks" && parts.size == 2 -> { kind = 1; n = parts[1].toInt() }
            parts[0] == "atr" && parts.size == 3 -> { kind = 2; mult = fixed(parts[1]); n = parts[2].toInt() }
            slippage != "none" -> throw IllegalArgumentException("nxaitick: slippage $slippage is not none, ticks:N or atr:MULT:LEN")
        }
        val w = Writer()
        for (f in listOf(balance, leverage, maintenance, makerFee ?: takerFee, takerFee, fixedFee, spread, tickSize, qtyStep)) w.i64(fixed(f))
        return w.u32(kind).u32(n).i64(mult).u32(0).u32(utf8Len(policy)).u32(utf8Len(currency)).u32(0).str(policy).str(currency).toByteArray()
    }
}

/** The simulator events this binding types; the others are DrawOp.Unknown. */
sealed interface SimEvent {
    data class BacktestProgress(val requestId: Int, val barsDone: Long, val barsTotal: Long) : SimEvent
    /** status 0 done (text is the report JSON), 1 error, 2 cancelled (text is a message). */
    data class BacktestResult(val requestId: Int, val status: Int, val text: String) : SimEvent
    data class SimRejected(val tag: Int, val code: Int, val ref: Int, val message: String) : SimEvent
    data class Unknown(val tag: Int, val payload: ByteArray) : SimEvent
}

fun decodeSimEvents(b: ByteArray): List<SimEvent> = messages(b).map { m ->
    val r = Reader(m.payload)
    when (m.tag) {
        0x0264 -> { if (r.size != 24) throw ProtocolException("BacktestProgress"); SimEvent.BacktestProgress(r.u32(0), r.i64(8), r.i64(16)) }
        0x0265 -> { if (r.size < 16) throw ProtocolException("BacktestResult"); SimEvent.BacktestResult(r.u32(0), r.u32(4), r.str(16, r.u32(8))) }
        0x0267 -> { if (r.size < 16) throw ProtocolException("SimRejected"); SimEvent.SimRejected(r.u32(0), r.u32(4), r.u32(8), r.str(16, r.u32(12))) }
        else -> SimEvent.Unknown(m.tag, m.payload)
    }
}

/** nxs_abi_version(). */
fun simAbiVersion(): Int = Native.sim.abiVersion.invoke() as Int

private val NUMBER = Regex("^-?\\d+(\\.\\d+)?$")

/** One simulator engine. Close it (it is AutoCloseable). */
class Simulator : AutoCloseable {
    private val lib = Native.sim
    var handle: Int = lib.engineNew.invoke() as Int
        private set
    private var nextRequest = 1

    init { check(handle != 0) { "nxaitick: no simulator engine could be created" } }

    override fun close() {
        if (handle != 0) { lib.engineFree.invoke(handle); handle = 0 }
    }

    fun submit(bytes: ByteArray): Int = lib.submit(handle, bytes)
    /** Submits one command by its tag. */
    fun submit(tag: Int, payload: ByteArray = ByteArray(0)): Int = submit(message(tag, payload))
    /** Runs the backtest in progress for at most maxBars bars (0: to the end) and closes the events buffer. */
    fun step(maxBars: Int = 0): Int = lib.step!!.invoke(handle, maxBars) as Int
    fun eventsBytes(): ByteArray = Native.copyOut(lib.eventsPtr.invoke(handle) as MemorySegment, lib.eventsLen.invoke(handle) as Int)
    fun events(): List<SimEvent> = decodeSimEvents(eventsBytes())

    private fun barsPayload(mode: Int, bars: List<SimBar>): ByteArray {
        val w = Writer().u32(mode).u32(bars.size)
        for (b in bars) w.i64(b.time).i64(b.open).i64(b.high).i64(b.low).i64(b.close).i64(b.volume)
        return w.toByteArray()
    }

    fun configure(config: SimConfig) {
        val s = submit(0x0060, config.payload())
        if (s != Status.OK) throw StatusException("SimConfigure", s)
    }

    /** SimBars, mode 1: bars for the paper broker. */
    fun tradeBars(bars: List<SimBar>) {
        val s = submit(0x0061, barsPayload(1, bars))
        if (s != Status.OK) throw StatusException("SimBars", s)
    }

    /**
     * Runs a built-in strategy (sma-cross, rsi-reversion, donchian) over bars and returns the
     * report: canonical JSON, byte for byte what `nxt backtest --json` writes. Each parameter is
     * a name and a JSON number token such as "10" or "0.5".
     */
    fun backtest(
        bars: List<SimBar>, strategy: String, params: List<Pair<String, String>> = emptyList(), config: SimConfig = SimConfig(),
        closeAtEnd: Boolean = false, fromMs: Long = Long.MIN_VALUE, toMs: Long = Long.MAX_VALUE, periodsPerYear: Long = 0,
        stepBars: Int = 4096, onProgress: ((Long, Long) -> Unit)? = null,
    ): String {
        val json = params.joinToString(",", "{", "}") { (k, v) ->
            require(NUMBER.matches(v)) { "nxaitick: parameter $k $v is not a number" }
            "\"" + k.replace("\\", "\\\\").replace("\"", "\\\"") + "\":" + v
        }
        val request = nextRequest++
        val run = Writer().u32(request).u32(if (closeAtEnd) 1 else 0).i64(fromMs).i64(toMs).i64(periodsPerYear)
            .u32(utf8Len(strategy)).u32(utf8Len(json)).str(strategy).str(json).toByteArray()
        val input = message(0x0060, config.payload()) + message(0x0061, barsPayload(0, bars)) + message(0x0067, run)
        val s = submit(input)
        if (s != Status.OK) throw StatusException("nxs_input_submit", s)
        while (true) {
            val st = step(stepBars)
            if (st != Status.OK) throw StatusException("nxs_step", st)
            for (e in events()) when {
                e is SimEvent.SimRejected && (e.tag == 0x0060 || e.tag == 0x0061) -> throw IllegalArgumentException("nxaitick: ${e.message}")
                e is SimEvent.BacktestProgress -> onProgress?.invoke(e.barsDone, e.barsTotal)
                e is SimEvent.BacktestResult && e.requestId == request -> {
                    if (e.status != 0) throw IllegalStateException("nxaitick: the backtest ended with status ${e.status}: ${e.text}")
                    return e.text
                }
            }
        }
    }
}
