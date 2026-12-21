# M0 spike findings

Measured on: Apple M4 (Mac16,12), macOS 15.6, Node v22.22.0 (V8 12.4), 2026-12-20.

## A. Reading the display list without copying

| Rectangles | DataView, in place | Float32Array, in place | Float32Array, copied out |
|---|---|---|---|
| 1,000 | 1.72 | 1.02 | 2.84 |
| 10,000 | 1.63 | 0.99 | 2.20 |
| 100,000 | 1.61 | 0.98 | 2.21 |

Values are nanoseconds per rectangle. Each cell is the median of three runs of `node spikes/zero-copy/run.mjs`, because a single run is noisy: the 1,000-rectangle cells moved by up to 0.54 ns between runs, the larger ones by less than 0.2 ns. The three readers printed the same checksum for the same size in every run.

What one "rectangle" costs here: two of its four floats are read and added to a sum, in a tight loop that does nothing else. The time includes creating the view once per pass.

A view created before memory grew had length 0 afterwards, in all three runs. A side check that made the same calls saw memory grow from 5.5 MB to 135.9 MB when the buffer was refilled with 4,000,000 rectangles.

**Decision:** The painter keeps `DataView`, reading in place. Copying out is the slowest at every size and is not used.

This overrides the rule the plan set in advance. That rule compared relative speed, and by it the painter would switch to `Float32Array`: 0.99 ns against 1.63 ns at 10,000 rectangles is 39% less time, past the 20% threshold. The rule was a poor one, because it ignored how small the absolute saving is (table below, at most 0.4% of a frame) and what the switch costs: a new alignment guarantee in the ABI, a painter that only works on little-endian hosts, and stale views that fail silently instead of throwing. The question is reopened only if a profile of a real frame shows float reads as a measurable share of paint time.

**Consequence for the protocol:** None. Version 0 keeps its alignment section as written: offsets are relative, the buffer's address is not guaranteed, and hosts read with `DataView`. What a switch would have required is recorded here for whoever reopens the question. It needs a guarantee that version 0 does not give. A `Float32Array` can only be placed at an address that is a multiple of 4; at any other address the constructor throws a `RangeError` (checked in Node). Version 0 promises offsets that are multiples of 8 from the start of the buffer and nothing about the buffer's own address, and the core holds the display list in a `Vec<u8>`, whose type asks for no alignment. So the alignment section has to change: the address returned by `nxt_display_ptr` must be a multiple of 4, or of 8 to match the message alignment, and the core must allocate the buffer that way. In this spike every pointer was a multiple of 8, but that is what the allocator happened to return for a `Vec<f32>`, not a promise.

How much the guarantee buys, from the table:

| Rectangles | Saved per rectangle | Saved per frame | Share of a 16.7 ms frame |
|---|---|---|---|
| 1,000 | 0.70 ns | 0.7 µs | 0.004% |
| 10,000 | 0.64 ns | 6.4 µs | 0.04% |
| 100,000 | 0.63 ns | 63 µs | 0.4% |

The relative gain is real and steady across sizes, and it triggers the rule. The absolute gain is small: no chart frame will be visibly faster because of it. A real painter also issues a canvas `fillRect` per rectangle, which costs far more than a float read; this spike did not measure that, so the share of real paint time is smaller than the last column, by an amount not known here. The guarantee is therefore worth adding only if it is cheap for the core to give (one aligned allocation should be enough, but this spike did not build it). It is not a performance priority, and keeping `DataView` would cost at most about 63 µs per frame at 100,000 rectangles.

Three limits on these numbers:

- One machine and one JavaScript engine (V8 in Node). Firefox and Safari use different engines and were not measured; the ratio may differ there.
- Typed arrays read in the host's byte order, and the protocol is little-endian. `DataView` states the byte order in each call. A painter that uses typed arrays works only on little-endian hosts.
- A side check outside `run.mjs` showed that the two readers fail differently when rule 5 is broken. Reading a detached `Float32Array` returns `undefined` and throws nothing; reading a detached `DataView` throws a `TypeError`. With typed arrays a stale view becomes a silent wrong frame instead of an error.

Rule 5 is confirmed: growing memory detached the earlier view, so a host must create its view after the call that returned the pointer.

## B. Measuring text through the host

Browser: Chromium 156 (the desktop app's built-in browser), same machine. Font: `12px system-ui, sans-serif`. The page is `spikes/text-measure/index.html`; the core calls an imported `host_measure`, which calls `ctx.measureText`.

| Case | Run 1 | Run 2 | Run 3 | Host calls |
|---|---|---|---|---|
| 60 labels, no cache | 1.3 ms | 0.2 ms | 0.1 ms | 60 |
| 60 labels, cached, first frame | 0.2 ms | 0.0 ms | 0.0 ms | 60 |
| 60 labels, cached, second frame | 0.0 ms | 0.0 ms | 0.0 ms | 0 |
| 10,000 labels, no cache | 6.0 ms | 4.5 ms | 6.0 ms | 10,000 |
| 10,000 labels, cached, 60 distinct | 0.9 ms | 0.5 ms | 0.7 ms | 0 |

Each run is a fresh page load. This browser rounds `performance.now()` to 0.1 ms (measured: the smallest step between two readings was 0.1 ms), so "0.0 ms" means "under 0.1 ms", and the 60-label rows cannot be resolved further. Run 1 was the first load after the server started and includes one-off warm-up.

From the 10,000-label rows: one uncached measurement, including the call out of WebAssembly, decoding the string and `measureText`, costs about 0.45 to 0.6 µs. One cached lookup, including formatting the label and hashing it, costs about 0.05 to 0.09 µs.

Glyph table against `measureText`, worst error over 1,000 price labels:

| Font | Worst error | Digit widths |
|---|---|---|
| `12px system-ui, sans-serif` | 2.461 px | Differ per digit (5.57 to 7.72 px) |
| `12px Arial, sans-serif` | 2.672 px | All 6.67 px |
| `12px ui-monospace, monospace` | 0.000 px | All 7.22 px |

Arial's digits all have the same width and the table is still 2.7 px off, so the error does not come from digit widths. The spike did not find where it comes from; kerning or spacing around the `.` is the likely place, but that is a guess.

**Decision:** The host measures text and the core caches the result by font and string. A cached second frame costs under 0.1 ms against a 16.7 ms frame, and even 10,000 uncached measurements cost 4.5 to 6 ms, so the first frame is not at risk for a normal axis. The glyph table is rejected as a general method: its worst error is far above the 0.5 px limit for both proportional fonts. It is exact only for the monospace font, which is not enough to rely on.

**Consequence for the ABI:** Text width has to cross the boundary, and there are two ways to carry it. Both are fast enough by these numbers; the choice is made in the M1 plan.

- *An imported callback*, as this spike did. One call, synchronous. It makes the core module import a host function, which every host must supply, and the host runs inside a call into the core, so it must never call the core back from there.
- *A request and a reply through the protocol.* The core lists the strings it could not find in its cache as an event, the host answers with a command, and the core lays out again. The module keeps importing nothing and there is no re-entry, at the price of one extra pass the first time a label appears.

The second is the default going into M1, because it keeps one way in and one way out of the core on every platform. That preference comes from the design, not from a measurement in this spike.

Limits: one browser and one machine; Firefox and Safari were not measured. The timer resolution hides everything under 0.1 ms.

## C. The core inside a Go program

Go 1.25.6 on darwin/arm64, wazero v1.12.0, same machine. wazero is the only dependency the program names; it brings `golang.org/x/sys` v0.44.0 with it. The core is `target/wasm32-unknown-unknown/release/nxt_abi.wasm`, 23,471 bytes, built from the release profile as committed. The program is `spikes/go-wazero/main.go`, run from its folder as `CGO_ENABLED=0 go run . -engine auto` or `-engine interpreter`, followed by the path of that file.

In every run and with both engines it printed:

```
protocol version 0
frame: 32 bytes, tag 0x0101, color #3b82f6ff, 1 rectangle(s), first [200 100 400 200]
```

| Measure | Run 1 | Run 2 | Run 3 | Median |
|---|---|---|---|---|
| Compile and instantiate, compiler engine | 13.28 ms | 4.93 ms | 4.96 ms | 4.96 ms |
| Compile and instantiate, interpreter engine | 1.81 ms | 0.64 ms | 0.66 ms | 0.66 ms |
| Resize + render, compiler, function looked up by name on every call | 1,699 ns | 1,777 ns | 1,743 ns | 1,743 ns |
| Resize + render, compiler, functions looked up once | 151 ns | 152 ns | 154 ns | 152 ns |
| Resize + render, interpreter, function looked up by name on every call | 9,584 ns | 9,867 ns | 9,726 ns | 9,726 ns |
| Resize + render, interpreter, functions looked up once | 9,220 ns | 9,385 ns | 9,266 ns | 9,266 ns |
| Same work, native Rust, engine called directly (`resize_and_render` bench) | 52 ns | 54 ns | 54 ns | 54 ns |
| Same work, native Rust, through the ABI functions | 73.0 ns | 71.2 ns | 71.8 ns | 71.8 ns |
| C toolchain needed | | | | No |

What the rows mean:

- A **call pair** is one `nxt_input_submit` of a 24-byte Resize followed by one `nxt_render`. Each figure is the mean over 100,000 pairs, after 10,000 pairs of warm-up.
- **Looked up by name on every call** is the loop the plan printed: `mod.ExportedFunction(name).Call(...)`. **Looked up once** keeps the two functions and calls them with `CallWithStack` and one reused stack, which is how a binding would be written.
- **Engine called directly** is `cargo run --release -p nxt-bench`. It does not go through the ABI: there is no handle to look up and no lock to take. It sends 1280×720 where the Go program sends 800×400, which is the same work.
- **Through the ABI functions** is a scratch program outside the repository that calls `nxt_input_submit` and `nxt_render` natively, with the same profile. It is the like-for-like figure. Its first batch, run straight after it was built, was slower and uneven (141, 97 and 81 ns); the row shows the first three runs of a second batch of five, which stayed between 65 and 73 ns.
- Run 1 of the first two rows is an outlier that repeated: the first start after the program was built took 13 ms both times it was observed, against about 5 ms afterwards. The cause was not looked for.

How many times slower than native a call pair is:

| Go host | Against the bench (54 ns) | Against native through the ABI (71.8 ns) |
|---|---|---|
| Compiler, functions looked up once | 2.8 | 2.1 |
| Compiler, looked up by name on every call | 32 | 24 |
| Interpreter, functions looked up once | 172 | 129 |
| Interpreter, looked up by name on every call | 180 | 135 |

Where the time goes, from a side check outside the repository on the same file:

| Per pair | Time | Go allocations |
|---|---|---|
| Two lookups by name, no call | about 1,450 ns | 4 |
| Functions kept, `Call` | 182 ns | 4 |
| Functions kept, `CallWithStack` | 157 ns | 0 |
| One empty call (`nxt_abi_version`), `CallWithStack` | 11 ns | 0 |

So the 1,743 ns of the plan's loop is mostly the lookup, not the core. An empty call costs 11 ns, which puts crossing the boundary twice at about 22 ns of the 152 ns pair; the rest is the core's own code.

**No C toolchain.** The program was built with `CGO_ENABLED=0` and with `CC` set to a path that does not exist, and `go version -m` on the binary reports `CGO_ENABLED=0`. It also builds with `CGO_ENABLED=0` for linux/amd64, linux/arm64 and windows/amd64; those three were built, not run.

**The compiler engine is available on darwin/arm64.** `-engine compiler` asks for it by name, and wazero panics where it is not supported. It ran and gave the times of `auto` (4.79 ms, 1,710 ns, 153 ns in one run), so `auto` is the compiler here. The source of wazero 1.12.0 enables the compiler on arm64 under Linux, macOS, FreeBSD, NetBSD and Windows, and on amd64 with SSE4.1; everywhere else a program gets the interpreter.

**Decision:** `bindings/go` embeds the WebAssembly core and runs it with wazero. The program ran without cgo, which is what the rule asked for. A call pair is 2.8 times slower than native when the binding is written as it should be, and 32 times slower when it looks a function up by name on every call.

Two rules for the binding follow from the numbers:

1. Look each exported function up once per module instance and keep it.
2. Call with `CallWithStack` and a reused stack, so that a call allocates nothing in Go.

Whether heavy backtests from Go should call the native CLI instead is not decided here, and it cannot be yet: see the first limit. On a platform that has the compiler, 2.8 is no argument for the CLI. On a platform that only has the interpreter the ratio is 172, and heavy work there belongs in the CLI.

Limits:

- The call pair does almost no work: one rectangle. It measures the cost of the boundary and of a small amount of code, not how fast the core computes. The ratio that matters for backtests has to be measured again when the core has heavy work to do.
- The ratio depends on the build profile. With `opt-level = 3` instead of `"z"` (section D) the same three figures were 7 ns for the bench, 13.0 ns through the ABI natively and 52 ns in wazero, so the ratios become 7.4 and 4.0. Both sides get faster, the native side more.
- One machine and one operating system. A Linux server was not measured.
- Compiling takes about 5 ms and is paid at each program start. wazero can keep compiled code on disk; that was not measured.
- Each module instance starts with 1,114,112 bytes of memory (17 pages).
- Calls from several goroutines were not tested.

## D. The fixed cost in binary size

Rust 1.100.1, target `wasm32-unknown-unknown`, `wasm-opt` version 134. "Gzipped" is Node's zlib at level 9, as `tools/size-check.mjs` measures it. The alternatives were built in a scratch directory with environment overrides; no file in the repository was changed.

| Build | Raw | Gzipped |
|---|---|---|
| Release profile as committed (`opt-level = "z"`) | 23,471 | 9,795 |
| After `wasm-opt -Oz` | 19,347 | 8,905 |
| `opt-level = "s"` | 22,836 | 9,466 |
| `opt-level = 3` | 22,821 | 9,183 |
| `opt-level = 3`, after `wasm-opt -Oz` | 18,688 | 8,345 |

Values are bytes. `wasm-opt -Oz` saves 4,124 bytes raw (17.6%) and 890 bytes gzipped (9.1%). All five modules were loaded in Node with no imports and driven through one frame (reserve 24, write Resize 800×400@2, submit, render, `nxt_display_len`, `nxt_display_ptr`). Each has no imports, the same nine exports, and returned the same 32 bytes: `0101000018000000fff6823b01000000000048430000c8420000c84300004843`. An invalid handle was still reported and not trapped on.

Plain `wasm-opt -Oz` refuses the module: `memory.copy operations require bulk memory operations`. The compiler emits `memory.copy` and `memory.fill`, and the stripped module has no `target_features` section to say so. The command that works is `wasm-opt -Oz --enable-bulk-memory-opt`.

**The gzipped fixed cost is 9,795 bytes: 3.8% of the 250 KB (256,000 byte) budget**, and under half of the 20 KB (20,480 byte) threshold. 246,205 bytes are left for features.

### What the bytes are

| Section | Bytes |
|---|---|
| code | 21,059 |
| data | 1,973 |
| export | 154 |
| function | 120 |
| type | 105 |
| element | 29 |
| global | 11 |
| header | 8 |
| table | 7 |
| memory | 5 |
| Total | 23,471 |

There are no imports and no custom sections. The one-line script in the plan parses this file correctly; the table comes from a version of it that also counts each section's own header, so that the rows add up to the file.

The shipped file is stripped, so it has no function names. An unstripped build of the same source has a `name` section, and its code and data sections are byte for byte the same as the shipped ones, so its names apply. The 117 functions, grouped by where their names say they come from:

| Origin | Bytes | Share of code | Functions |
|---|---|---|---|
| Allocator (`dlmalloc`, which `std` uses on this target) | 9,276 | 44.1% | 17 |
| Formatting (`core::fmt`) | 4,030 | 19.1% | 15 |
| Panic and abort machinery | 2,201 | 10.5% | 31 |
| `alloc`: growing and freeing `Vec` and `String` | 1,969 | 9.4% | 20 |
| `nxt-protocol` | 1,526 | 7.2% | 11 |
| `nxt-abi` | 1,502 | 7.1% | 16 |
| `nxt-scene` | 455 | 2.2% | 5 |
| `core`, other | 95 | 0.5% | 2 |
| Total | 21,054 | | 117 |

The 5 bytes between this total and the code section's 21,059 are the section's header and its function count.

The project's three crates are 3,483 bytes, 16.5% of the code. The standard library is the other 83.5%. The largest functions are `dlmalloc`'s `malloc` (5,151 bytes), `realloc` (989) and `free` (928), then `core::str::count::do_count_chars` (877), `Formatter::pad_integral` (855), `Formatter::pad` (700) and `core::fmt::write` (630).

The code outside the tests of the three crates formats no text. The formatting code is there because panic paths reach it: bounds checks, assertions inside `dlmalloc` and `std`, and the payload that builds a panic message.

The data section holds two segments. The first, 1,471 bytes, is read-only: panic messages, six source file paths (386 bytes) and the 200-byte table of digit pairs that integer formatting uses. The second, 480 bytes, is initial values of statics, and 476 of its bytes are zero.

What could not be attributed: the grouping is by name patterns, so generic `std` code that was instantiated for a project type counts under the crate named in its type (for example the 113 bytes of `Mutex::lock` under `nxt-abi`). The shares are of raw bytes. Gzipped bytes per group were not measured, because compressed sizes do not add up.

### What `no_std` could save

`no_std` with `alloc` still needs an allocator, so the largest group stays. A smaller allocator can replace `dlmalloc` on `std` too, with `#[global_allocator]`. What `no_std` can remove is the formatting and panic machinery and most of the read-only data: at most 7,702 bytes raw, a third of the file. This is an upper bound read from the tables, not a build.

### What the next features add

Three scratch builds, each the core plus one use of a standard-library feature that later milestones are likely to want. The baseline for these is 20,128 bytes raw and 8,507 gzipped (see "A fault in the build" below).

| Added | Raw | Gzipped |
|---|---|---|
| Formatting one `f64` with `{:.2}` | +19,796 | +8,713 |
| A `HashMap<String, f32>`: insert and look up | +5,079 | +2,404 |
| `sort_unstable_by` on a `Vec<f64>` | +5,645 | +1,979 |
| All three | +29,812 | +12,991 |

Formatting one float costs almost as much as the whole core. That code lives in `core`, so a `no_std` build pays the same. The way to avoid it is for the core to format prices itself from integers. M1 needs price labels, so M1 should measure this before it writes `{:.2}`.

### A fault in the build

The release profile sets `lto = true`, but the shipped module is not linked with it. `nxt-abi` is both a `cdylib` and an `rlib`, and for such a crate cargo does not pass `-C lto` to the compiler (seen in `cargo build -v`). A scratch crate that is only a `cdylib` and re-exports `nxt-abi` does get `-C lto`:

| Build, linked through a `cdylib`-only crate | Raw | Gzipped |
|---|---|---|
| `opt-level = "z"` | 20,128 | 8,507 |
| `opt-level = "z"`, after `wasm-opt -Oz` | 17,215 | 8,005 |
| `opt-level = "s"` | 19,840 | 8,239 |
| `opt-level = 3` | 21,193 | 8,387 |
| `opt-level = 3`, after `wasm-opt -Oz` | 17,989 | 7,824 |

Against the committed build that is 3,343 bytes raw (14.2%) and 1,288 bytes gzipped (13.1%) saved, with no new tool, and the call pair in wazero went from 152 ns to 140 ns. These modules passed the same check in Node. The fix is the wrapper crate the plan postponed (`nxt-wasm`), and it belongs in M1. Once it is in, `wasm-opt -Oz` saves 502 bytes gzipped (5.9%) instead of 890.

### Size against speed

`opt-level = "z"` buys nothing at this size and costs speed. With `opt-level = 3` the module is smaller as committed (9,183 against 9,795 gzipped) and 120 bytes smaller with the wrapper crate (8,387 against 8,507). The standard library arrives compiled, so the setting only reaches the project's own 3.5 KB and the generic code instantiated for it.

| Call pair | `opt-level = "z"` | `opt-level = 3` |
|---|---|---|
| Native, engine called directly (`resize_and_render`) | 54 ns | 7 ns |
| Native, through the ABI functions | 71.8 ns | 13.0 ns |
| wazero compiler, functions looked up once | 152 ns | 52 ns |
| `rect_batch_encode_10k`, native | 134,615 ns | 16,808 ns |

Each cell is the median of three runs. This will not stay true as the project's own code grows: there `3` produces more bytes than `"z"`. The profile is not changed here. M1 should measure both before it sets performance budgets, because the numbers the bench prints today are those of a build optimized for size.

**Decision:** Stay on `std`. The gzipped fixed cost is 9,795 bytes, under the 20 KB threshold, and `no_std` could remove at most a third of the raw file.

**Budget:** 250 KB stays as the working budget for the core. It is not confirmed: that can only be done once real features exist. It is re-examined at the end of M3, when scales, chart types and indicators are in.

**`wasm-opt` in the build:** Not added now. It saves 890 bytes gzipped today, 0.35% of the budget, and did not change speed (152 ns before, 153 ns after). Against that it is a second native tool on every machine and in CI, it needs a feature flag to accept the module at all, and the tests would have to run against the optimized file. Fixing link-time optimization saves more and needs no tool. The question is asked again at the M3 budget review, where the figure to weigh is 6 to 9% of the size the core has by then. If it is added: `wasm-opt -Oz --enable-bulk-memory-opt`, for release builds only.

Limits:

- One toolchain. Sizes change with the compiler version and with the standard library it ships.
- The fixed cost is the cost of what M0 uses. It grows when the core first uses a part of the standard library it does not use yet, as the three scratch builds show.
- The timings are of a call pair that does almost no work (section C).
- `wasm-opt` was checked on one frame, not against the test suite.

## Summary for M1

| Topic | Decision |
|---|---|
| Painter read strategy | `DataView`, reading in place. The protocol's alignment section does not change. Reopened only if a profile of a real frame shows float reads as a measurable share of paint time |
| Text widths | The host measures text and the core caches the result by font and string. A glyph table in the core is rejected. How the width crosses the boundary is chosen in the M1 plan; a request and a reply through the protocol is the default, an imported callback the alternative |
| Go binding | `bindings/go` embeds the WebAssembly core with wazero; no cgo is needed. A call pair is 2.8 times slower than native with functions looked up once, 32 times with a lookup by name on every call, and 172 times on the interpreter. Whether heavy backtests call the native CLI is decided when the core has heavy work to measure |
| `std` or `no_std` | `std`. The gzipped fixed cost is 9,795 bytes, 3.8% of the budget and under the 20 KB threshold |
| `wasm-opt` in the build | Not added. It saves 890 bytes gzipped (9.1%) and no time. Asked again at the M3 budget review |
| Budgets | 250 KB gzipped for the core stays as the working budget, with 246,205 bytes left for features. Not confirmed until real features exist; re-examined at the end of M3 |

Found along the way, for the M1 plan to act on:

- Link-time optimization is not in effect for the shipped module. A `cdylib`-only wrapper crate fixes it and saves 13.1% gzipped (section D).
- `opt-level = "z"` makes the core 3 to 8 times slower on the measured call pair and no smaller at this size (section D).
- Formatting one float adds 8,713 bytes gzipped (section D).
- A Go binding must keep its function handles; looking two of them up by name costs about nine times as much as calling them (section C).

## Acted on when M0 closed

| Finding | Change | Result |
|---|---|---|
| Link-time optimization was not in effect | New crate `nxt-wasm`, a `cdylib`-only wrapper; `nxt-abi` is an `rlib` only | `nxt.wasm` is 21,129 bytes, 8,323 gzipped (was 23,471 and 9,795) |
| `opt-level = "z"` cost speed and saved nothing | The release profile uses `opt-level = 3` | `resize_and_render` 7 ns (was 54 ns); `rect_batch_encode_10k` 22.5 µs (was 134 µs) |

The size budgets in `bench/budgets.json` and in section 8 of the design are unchanged. `opt-level` is looked at again in the M3 budget review, when the module holds real features.

## M0 acceptance

| Check | Result |
|---|---|
| Pipeline | `pnpm run ci` exits 0 |
| Rectangle in a browser | `examples/hello-rect/` shows the centred rectangle at device pixel ratio 2, with no console errors |
| Protocol documented | `docs/reference/protocol.md`, with byte-exact tests on both sides |
| Size gate can fail | Shown with a budget of 1 byte |
| Four spikes answered | Sections A to D, each with numbers and a decision |
| Guides | `docs/guides/99-internals/architecture.md` and `contributing.md` |
