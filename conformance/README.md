# nxaiTick conformance suite

A host passes when it plays every case through the core's C ABI (or the WebAssembly exports, which are the same functions) and gets exactly the bytes the case holds: the status of each submit, and the display list and the events of each render. The suite checks the host's side of the ABI: how it writes into the input buffer, submits, renders and copies the frame and the events out. Painting is not part of it.

The cases were recorded from the engine in `crates/nxt-scene` by `cargo run -p nxt-conformance -- bless`. They change only when the core's output changes; `cargo test` fails while the committed files differ from what the core records.

## Files

```
conformance/
  index.json          the list of cases
  cases/<name>.nxc    one binary file for each case
  runners/c/run_case.c  a runner in C (see include/README.md)
```

### `index.json`

```json
{
  "format": "nxaitick-conformance",
  "format_version": 0,
  "protocol_version": 0,
  "cases": [
    {
      "name": "data-bars",
      "family": "data",
      "description": "…",
      "file": "cases/data-bars.nxc",
      "features": [],
      "steps": 20,
      "renders": 10,
      "bytes": 69592,
      "fnv1a64": "fc56b544647e2b59"
    }
  ]
}
```

- `file` is relative to the folder of `index.json`.
- `features` names the Cargo features of the core a case needs (`detect`, `replay`). A host whose core was built without one of them skips the case. The web build of the chart core has no `detect`, so it skips `detect`.
- `fnv1a64` is the FNV-1a 64-bit hash of the whole file, in hexadecimal: offset basis `0xcbf29ce484222325`, prime `0x100000001b3`, each byte XORed in and then multiplied. A runner may check it to detect a damaged download.
- `protocol_version` must equal `nxt_abi_version()`.

### A case file (`.nxc`)

Every number is little-endian. Every byte string is followed by zero bytes up to a multiple of 8.

| Offset | Size | Field |
|---|---|---|
| 0 | 8 | Magic `NXTCASE\0` (`4E 58 54 43 41 53 45 00`) |
| 8 | 4 | Format version: 0 |
| 12 | 4 | Number of steps |
| 16 | … | The steps, one after the other |

Each step starts with 16 bytes: `u32 kind`, `u32 a`, `u32 b`, `u32 c`.

| `kind` | Step | `a` | `b` | `c` | Then |
|---|---|---|---|---|---|
| 1 | submit | length of the commands | the status `nxt_input_submit` must return | 0 | the commands, padded |
| 2 | render | the status `nxt_render` must return | length of the display list | length of the events | the display list, padded, then the events, padded |

Nothing follows the last step.

## Running a case

1. Check that `nxt_abi_version()` equals `protocol_version`.
2. `engine = nxt_engine_new()`. Each case starts with a new engine.
3. For each step in order:
   - **submit**: `ptr = nxt_input_reserve(engine, a)`, copy the `a` command bytes to `ptr`, `status = nxt_input_submit(engine, a)`. The case fails unless `status == b`. An `a` of 0 is not used by any case.
   - **render**: `status = nxt_render(engine)`. The case fails unless `status == a`, the `nxt_display_len(engine)` bytes at `nxt_display_ptr(engine)` equal the case's `b` display bytes, and the `nxt_events_len(engine)` bytes at `nxt_events_ptr(engine)` equal the case's `c` event bytes.
4. `nxt_engine_free(engine)`.

The runner does not answer MeasureText events itself: the answers (TextMetrics commands, from a font in which each character is `7 × size / 12` pixels wide) are recorded as submit steps after the render that asked. A host therefore needs no font and no frame procedure of its own to run the suite; it only has to move bytes correctly.

In WebAssembly, take a new view of `memory.buffer` after every call before you read or write it (any call may grow memory).

A Node runner is a loop over these steps: read `index.json`, read each file with `fs.readFileSync`, walk it with a `DataView` and compare with `Buffer.compare`.

## Coverage

| Case | Family | What it runs |
|---|---|---|
| `data-bars` | data | SetSymbol, SetBars, UpdateBars, Tick, PrependBars, SetFeedState; NeedHistory and RangeChanged |
| `data-interval-zone` | data | SetInterval, SetTimeZone, a session start, live data on resampled bars |
| `scales` | scales | Every scale mode, both sides, wheel zoom and pan, an axis drag, Fit, Resize at ratio 2, SetTheme, Invalidate |
| `panes` | panes | AddPane, SetPaneWeights, a separator dragged, RemovePane |
| `chart-types` | chart types | Types 0 to 13, the derived ones in each parameter mode, with live data |
| `indicators` | indicators | AddIndicator, SetIndicatorParams, SetPlotStyle, AddCustomSource, SetPlotData, AddCompare, SetStyle, RemoveSource |
| `drawings-commands` | drawings | AddDrawing, UpdateDrawing, SetDrawingFlags, ReorderDrawing, RemoveDrawing, SetToolDefaults, Export, Import, Undo, Redo |
| `drawings-pointer` | drawings | SetTool, drawings placed by pointer, a handle drag, SetMagnet, Key |
| `signals` | signals | SetSignalMap, SetSignals, a click on a signal (SignalClicked), ClearSignals |
| `alerts` | alerts | SetAlert, ticks that cross lines (AlertFired), RemoveAlert |
| `detect` | alerts | Detect (Detected); needs `detect` |
| `replay` | replay | Every replay command, sub-bars, pick mode (ReplayState, NeedSubBars); needs `replay` |
| `trading` | trading overlay | Order and position lines, trades, level drags (OrderLineDragged), ClearTrading |
| `values` | values | QueryValues (Values), the crosshair (Crosshair) |
| `crosshair-mode` | values | SetCrosshairMode: the magnet and the hidden crosshair under a pointer |
| `refused` | errors | Whole-buffer validation: Truncated, UnknownTag, BadPayload change nothing |

Every command tag is submitted at least once and every draw operation is drawn at least once; a test in `crates/nxt-conformance` checks that, and the events listed above.

## Runners in this repository

- `cargo test -p nxt-abi --test conformance`: the suite through the C ABI from Rust.
- `cargo test -p nxt-abi --test c_header`: builds `runners/c/run_case.c` against the static library with the system C compiler and runs every case.
- `cargo run -p nxt-conformance -- check [folder]`: the suite on the engine in the same process; exit status 1 at the first mismatch.
