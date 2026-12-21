// The conformance runner: plays every case of conformance/ through this binding and compares
// statuses, display lists and events byte for byte.
//
//   java --enable-native-access=ALL-UNNAMED -cp build/nxaitick.jar nxaitick.ConformanceKt [--features detect,replay] [folder]
//
// Exit status 0 when every case that ran passed, 1 at a mismatch, 2 on a bad file.
package nxaitick

import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.system.exitProcess

class Mismatch(message: String) : RuntimeException(message)
class BadCase(message: String) : RuntimeException(message)

/** The Cargo features of the default build of the core. */
val DEFAULT_FEATURES = listOf("detect", "replay")

fun fnv1a64(bytes: ByteArray): String {
    var h = -0x340d631b7bdddcdbL // 0xcbf29ce484222325
    for (b in bytes) { h = (h xor (b.toLong() and 0xFF)) * 0x100000001b3L }
    return "%016x".format(h)
}

/** Plays one case file through a new engine. Throws Mismatch or BadCase. */
fun runCase(data: ByteArray) {
    val bb = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN)
    if (data.size < 16 || !data.copyOfRange(0, 8).contentEquals("NXTCASE\u0000".toByteArray()) || bb.getInt(8) != 0) throw BadCase("not a case file")
    Engine().use { engine ->
        var at = 16
        for (step in 0 until bb.getInt(12)) {
            if (at + 16 > data.size) throw BadCase("a step runs past the end")
            val kind = bb.getInt(at); val a = bb.getInt(at + 4); val b = bb.getInt(at + 8); val c = bb.getInt(at + 12)
            at += 16
            when (kind) {
                1 -> {
                    if (at + pad8(a) > data.size) throw BadCase("step $step")
                    val status = engine.submit(data.copyOfRange(at, at + a))
                    if (status != b) throw Mismatch("step $step: submit returned $status, the case has $b")
                    at += pad8(a)
                }
                2 -> {
                    if (at + pad8(b) + pad8(c) > data.size) throw BadCase("step $step")
                    val status = engine.render()
                    if (status != a) throw Mismatch("step $step: render returned $status, the case has $a")
                    val display = engine.displayList()
                    if (!display.contentEquals(data.copyOfRange(at, at + b))) throw Mismatch("step $step: display list differs (${display.size} bytes, the case has $b)")
                    at += pad8(b)
                    val events = engine.eventsBytes()
                    if (!events.contentEquals(data.copyOfRange(at, at + c))) throw Mismatch("step $step: events differ (${events.size} bytes, the case has $c)")
                    at += pad8(c)
                }
                else -> throw BadCase("step $step has kind $kind")
            }
        }
        if (at != data.size) throw BadCase("bytes after the last step")
    }
}

class SuiteReport(val passed: List<String>, val skipped: List<Pair<String, List<String>>>)

private val CASE = Regex("\\{[^{}]*\"name\"\\s*:\\s*\"([^\"]+)\"[^{}]*\\}")
private fun field(obj: String, name: String) = Regex("\"$name\"\\s*:\\s*(\"[^\"]*\"|\\[[^\\]]*\\]|\\d+)").find(obj)?.groupValues?.get(1)
    ?: throw BadCase("index.json: no $name")

/** Plays every case of a conformance folder; skips the cases that need a feature not in [features]. */
fun runSuite(folder: File, features: List<String> = DEFAULT_FEATURES): SuiteReport {
    val index = File(folder, "index.json").readText() // a small, flat JSON file: read with patterns, no dependency
    val protocol = Regex("\"protocol_version\"\\s*:\\s*(\\d+)").find(index)?.groupValues?.get(1)?.toInt()
    if (protocol != abiVersion()) throw BadCase("the suite is protocol $protocol, the core ${abiVersion()}")
    val passed = ArrayList<String>()
    val skipped = ArrayList<Pair<String, List<String>>>()
    val cases = CASE.findAll(index).toList()
    if (cases.size != Regex("\"fnv1a64\"").findAll(index).count()) throw BadCase("index.json: cannot read every case")
    for (m in cases) {
        val obj = m.value
        val name = m.groupValues[1]
        val needs = Regex("\"([^\"]+)\"").findAll(field(obj, "features")).map { it.groupValues[1] }.toList()
        val missing = needs.filter { it !in features }
        if (missing.isNotEmpty()) { skipped.add(name to missing); continue }
        val data = File(folder, field(obj, "file").trim('"')).readBytes()
        if (fnv1a64(data) != field(obj, "fnv1a64").trim('"')) throw BadCase("$name: the file's hash is not the index's")
        try { runCase(data) } catch (e: Mismatch) { throw Mismatch("$name: ${e.message}") }
        passed.add(name)
    }
    return SuiteReport(passed, skipped)
}

/** Looks for conformance/index.json in the working folder and its parents. */
fun findSuite(): File? {
    var dir: File? = File("").absoluteFile
    while (dir != null) {
        if (File(dir, "conformance/index.json").isFile) return File(dir, "conformance")
        dir = dir.parentFile
    }
    return null
}

fun main(args: Array<String>) {
    val rest = args.toMutableList()
    var features = DEFAULT_FEATURES
    val i = rest.indexOf("--features")
    if (i >= 0 && i + 1 < rest.size) {
        features = rest[i + 1].split(",").filter { it.isNotEmpty() }
        rest.removeAt(i + 1); rest.removeAt(i)
    }
    val folder = rest.firstOrNull()?.let(::File) ?: findSuite() ?: run { System.err.println("conformance/index.json not found; pass the folder"); exitProcess(2) }
    try {
        val report = runSuite(folder, features)
        for ((name, missing) in report.skipped) println("skipped $name: needs ${missing.joinToString(", ")}")
        println("${report.passed.size} cases passed, ${report.skipped.size} skipped")
    } catch (e: Mismatch) {
        System.err.println("MISMATCH ${e.message}"); exitProcess(1)
    } catch (e: BadCase) {
        System.err.println("bad file: ${e.message}"); exitProcess(2)
    }
}
