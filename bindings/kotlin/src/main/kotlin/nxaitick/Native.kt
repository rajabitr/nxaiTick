// Loads the native libraries with the Foreign Function & Memory API (Java 22+) and binds their
// functions. No JNI code and no dependency.
package nxaitick

import java.lang.foreign.Arena
import java.lang.foreign.FunctionDescriptor
import java.lang.foreign.Linker
import java.lang.foreign.MemorySegment
import java.lang.foreign.SymbolLookup
import java.lang.foreign.ValueLayout
import java.lang.invoke.MethodHandle
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.Paths

internal object Native {
    private val os = System.getProperty("os.name").lowercase()
    private fun fileName(stem: String) = when {
        os.contains("mac") -> "lib$stem.dylib"
        os.contains("win") -> "$stem.dll"
        else -> "lib$stem.so"
    }

    /** The library: -Dnxaitick.lib.dir, NXAITICK_LIB_DIR, or target/release of a checkout above the working folder. */
    fun find(stem: String): Path {
        val name = fileName(stem)
        val dirs = listOfNotNull(System.getProperty("nxaitick.lib.dir"), System.getenv("NXAITICK_LIB_DIR")).map { Paths.get(it) }.toMutableList()
        var dir: Path? = Paths.get("").toAbsolutePath()
        while (dir != null) { dirs.add(dir.resolve("target/release")); dir = dir.parent }
        return dirs.map { it.resolve(name) }.firstOrNull { Files.isRegularFile(it) }
            ?: throw UnsatisfiedLinkError("nxaitick: cannot find $name. Build it with `cargo build --release -p nxt-abi -p nxt-sim-abi` and set NXAITICK_LIB_DIR to its folder")
    }

    private val linker = Linker.nativeLinker()
    private val I = ValueLayout.JAVA_INT
    private val P = ValueLayout.ADDRESS

    class Lib(stem: String, private val prefix: String) {
        private val lookup = SymbolLookup.libraryLookup(find(stem), Arena.global())
        private fun fn(name: String, d: FunctionDescriptor): MethodHandle =
            linker.downcallHandle(lookup.find("${prefix}_$name").orElseThrow { UnsatisfiedLinkError("${prefix}_$name") }, d)
        val abiVersion = fn("abi_version", FunctionDescriptor.of(I))
        val engineNew = fn("engine_new", FunctionDescriptor.of(I))
        val engineFree = fn("engine_free", FunctionDescriptor.ofVoid(I))
        val inputReserve = fn("input_reserve", FunctionDescriptor.of(P, I, I))
        val inputSubmit = fn("input_submit", FunctionDescriptor.of(I, I, I))
        val eventsLen = fn("events_len", FunctionDescriptor.of(I, I))
        val eventsPtr = fn("events_ptr", FunctionDescriptor.of(P, I))
        val render = if (prefix == "nxt") fn("render", FunctionDescriptor.of(I, I)) else null
        val displayLen = if (prefix == "nxt") fn("display_len", FunctionDescriptor.of(I, I)) else null
        val displayPtr = if (prefix == "nxt") fn("display_ptr", FunctionDescriptor.of(P, I)) else null
        val step = if (prefix == "nxs") fn("step", FunctionDescriptor.of(I, I, I)) else null

        /** Writes `bytes` into a fresh input buffer and submits them. */
        fun submit(engine: Int, bytes: ByteArray): Int {
            val ptr = inputReserve.invoke(engine, bytes.size) as MemorySegment
            if (ptr.address() == 0L) return Status.BAD_ENGINE
            MemorySegment.copy(bytes, 0, ptr.reinterpret(bytes.size.toLong()), ValueLayout.JAVA_BYTE, 0, bytes.size)
            return inputSubmit.invoke(engine, bytes.size) as Int
        }
    }

    val chart: Lib by lazy { Lib("nxt_abi", "nxt") }
    val sim: Lib by lazy { Lib("nxt_sim_abi", "nxs") }

    /** The bytes at ptr, copied. A length of 0 is no bytes, whatever the pointer. */
    fun copyOut(ptr: MemorySegment, len: Int): ByteArray =
        if (len == 0 || ptr.address() == 0L) ByteArray(0) else ptr.reinterpret(len.toLong() and 0xFFFFFFFFL).toArray(ValueLayout.JAVA_BYTE)
}
