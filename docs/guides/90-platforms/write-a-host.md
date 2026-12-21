# Write a host for a new platform

A host is the program around the core. The core does the chart: layout, scales, indicators, drawings, replay. The host does what the core cannot do on its own: it owns the surfaces and paints on them, measures text in its fonts, passes on input, and fetches data. They talk in bytes, through ten C functions.

The bindings in `bindings/` (Go, Python, Swift, Kotlin) and the web host in `packages/tick` are hosts. This guide is for writing another.

## Example

<!-- example: bindings/python/examples/frame_loop.py -->
```python
import ctypes, os, struct

lib = ctypes.CDLL(os.environ["NXAITICK_LIB"])  # the path of libnxt_abi
lib.nxt_input_reserve.restype = lib.nxt_display_ptr.restype = lib.nxt_events_ptr.restype = ctypes.c_void_p
def submit(engine, data):  # write the commands into the core's input buffer, then apply them
    ctypes.memmove(lib.nxt_input_reserve(engine, len(data)), data, len(data))
    return lib.nxt_input_submit(engine, len(data))
engine = lib.nxt_engine_new()
assert submit(engine, struct.pack("<HHI3fI", 0x0001, 0, 16, 800, 400, 1, 0)) == 0  # Resize
assert lib.nxt_render(engine) == 0
display = ctypes.string_at(lib.nxt_display_ptr(engine), lib.nxt_display_len(engine))
events = ctypes.string_at(lib.nxt_events_ptr(engine), lib.nxt_events_len(engine))
print(len(display), "bytes of display list,", len(events), "bytes of events")
lib.nxt_engine_free(engine)
```

**The guide checker compares this block with the file; it does not run it.** It was run with Python 3.14 on macOS (arm64), with `NXAITICK_LIB` set to `target/release/libnxt_abi.dylib`.

## Result

It prints `136 bytes of display list, 0 bytes of events`: the first frame of an 800 × 400 chart with no data. It repaints all three layers; layer 0 gets the background (one RectBatch) and the two axis lines (one Lines), and layers 1 and 2 stay empty. A real host then sends data, answers the events, and paints.

## 1. Load the core

Build `libnxt_abi` (and `libnxt_sim_abi` for the simulator) and link it as [Native libraries and C headers](../../../include/README.md) shows, or load it at run time as above. A platform without a C toolchain can run the WebAssembly build instead; the bytes are the same.

The ten functions are in `include/nxaitick.h`. An engine is a `u32` handle, 0 for failure. Call `nxt_abi_version()` first and refuse a core that reports another version than the one you wrote for. The pointers that `nxt_display_ptr` and `nxt_events_ptr` return belong to the core: copy or read what you need before the next call into that engine. The [C ABI section](../../reference/protocol.md#c-abi) of the protocol reference is the full contract.

## 2. Frame the messages

Commands, draw operations and events are all messages:

- an 8-byte header: `tag` (u16), `flags` (u16), `payload_len` (u32);
- the payload, `payload_len` bytes, always a multiple of 8;
- little-endian numbers, `f32` and `f64` in IEEE 754, colors as `0xRRGGBBAA` in a `u32`;
- strings as a byte length in the fixed part and UTF-8 bytes at the end, padded with zeros to a multiple of 8.

Write a small writer and reader for this first, and test them against the byte examples of the [protocol reference](../../reference/protocol.md). `bindings/testdata/protocol-examples.json` has those examples as hex, ready for a test. Then write builders for the commands you need; the rest can go through a generic "tag and payload" call.

## 3. Run the paint loop

[A frame, step by step](../../reference/protocol.md#a-frame-step-by-step) is the loop. Once per display refresh at most, and only when something happened:

1. Gather the commands that happened since the last frame, in order, into one buffer: input, new data, a Resize, answers to MeasureText. Reserve, write, submit. If the submit fails nothing was applied; drop those commands and send an Invalidate with the next frame (with bit 0 set if the dropped commands had it set).
2. Render.
3. Read the events. Answer each MeasureText with a TextMetrics. Act on the others (cursor, history requests, drawing changes, alerts) or skip them; skip tags you do not know.
4. If there were MeasureText events and you have rendered fewer than three times, submit the answers and render again. The frame of that earlier render is not painted.
5. Paint the last display list.

Two renders are the usual case when new text appears. The `frame()` function of every binding in this repository is this loop, about 25 lines; read one before you write yours.

## 4. Measure text

The core never sees a font. It asks for the width of each string it has not seen (MeasureText: font role, size, string) and lays out with an estimate until the answer arrives. The answer is the advance width of the string on one line, in CSS pixels, in the font you will draw that role with.

- Copy the four bytes of `size` and the bytes of the string from the event into the TextMetrics. A size that differs by one bit answers another question.
- The core adds widths: a price label is the sum of the widths of its characters. Draw role 0 with no kerning or ligatures across characters, and use a font with tabular digits (a monospaced font is simplest). Measure a lone space as well; it is not zero wide.
- When fonts finish loading, or you change the family of a role, send an Invalidate with bit 0 set. The core forgets every width and asks again.

## 5. Paint

Keep three surfaces the size of the drawing area, in device pixels (width × dpr), and scale by dpr: every coordinate in the display list is in CSS pixels. Stack them with layer 0 at the bottom (base: background, grid, series, axes), 1 (drawings) and 2 (crosshair, readout, the drawing being made).

Check the frame before painting it: every layer once, in order, no operation before the first Layer or after a kept one. Then walk it:

| Operation | What to do |
|---|---|
| Layer, bit 0 set | Make it the target, clear it to transparent, drop the clip. |
| Layer, bit 0 clear | Leave that surface as it is. |
| RectBatch | Fill each rectangle in the color. |
| Lines | Stroke each segment on its own: butt caps, the width given, dashed 4 on 4 off, dotted 1 on 3 off, the pattern starting at each segment's first point. |
| Polyline | One stroke through the points: round joins, butt caps, the same dashes. |
| Polygon | Fill by the non-zero rule. |
| Path | Build the path (verbs move, line, quadratic, cubic, close), fill it by the non-zero rule if the fill's alpha is not 0, then stroke it if the stroke's alpha is not 0, with round joins. |
| Text | Draw with `align` (which end of the text is at `x`) and `baseline` (alphabetic, middle, top or bottom at `y`, as on an HTML canvas). |
| ClipSet, ClipClear | Set or drop the clip rectangle of the target layer. |

Skip tags you do not know. Never clear a surface the frame did not ask you to clear: a kept layer is how the core avoids repainting the chart when only the crosshair moved. When your platform drops a surface (a resize, a lost context), send an Invalidate. The Core Graphics and Java2D painters in `bindings/swift/Sources/NxaiTickCG` and `bindings/kotlin` are about 150 lines each.

## 6. Pass on input

Input is commands, sent in the order it happened with the next frame:

- **Pointer** (0x0004): down, move, up, cancel, leave and double click, at CSS-pixel coordinates from the chart's top left, with the buttons, the modifier keys, a pointer id (the same from down to up, different for two fingers) and the pointer type. You detect double clicks; the core does not time them.
- **Wheel** (0x0005): deltas in CSS pixels with the signs of a DOM `WheelEvent`. Convert lines or pages to pixels first. A trackpad pinch is a wheel with control held.
- **Key** (0x0026): only delete, escape, enter, undo, redo and clone, for the drawing tools.
- **Resize** (0x0001) when the area or the device pixel ratio changes.

The core answers with a Cursor event when the pointer should look different. The [protocol reference](../../reference/protocol.md) has each command's fields.

## 7. Feed data

SetBars with the first data, UpdateBars or Tick as it changes, and PrependBars when the core sends NeedHistory. The core checks each buffer against the data it has (an UpdateBars older than the last bar, a PrependBars that is not older than the first) and refuses the whole buffer with `BadPayload` when a check fails; see [Checks against the data](../../reference/protocol.md#checks-against-the-data). A host that gets `BadPayload` for data it believes is right sends a SetBars to start again.

## 8. Run the conformance suite

`conformance/` holds recorded sessions: each case is a series of submits and renders with the status, display list and events the core must give, byte for byte. A host proves its framing and its calls by playing them. The format is in [conformance/README.md](../../../conformance/README.md); a runner is short:

1. Read `index.json`. Skip a case whose `features` the library was built without, and say so. Check each file's `fnv1a64` hash.
2. For each case, make an engine. For a submit step, submit the bytes and compare the status. For a render step, render and compare the status, the display list and the events with the bytes of the case.
3. Report the first difference and stop.

A case carries its own answers to MeasureText (TextMetrics commands for a font in which each character is 7 × size / 12 pixels wide, recorded as submit steps), so a runner measures nothing and needs no paint loop: it only moves bytes. The runners in this repository are `conformance/runners/c/run_case.c` and the runners of the Go, Python, Swift and Kotlin bindings; each binding's runner passes all 15 cases on the machine they were written on.

## Checklist

- The version check, and refusal of an unknown version.
- Framing tested against the reference's byte examples.
- One submit and up to three renders per frame; MeasureText answered with exact sizes and strings.
- Three surfaces, cleared only when a Layer says so; frames checked before they are painted.
- Input in order, with pointer ids and modifiers; Invalidate when a surface is lost.
- The conformance suite, all cases passing.
