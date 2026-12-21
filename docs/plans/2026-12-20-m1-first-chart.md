# M1. First chart: implementation plan

**Goal:** `createChart(el, options)` shows candles and volume from static data, with a grid, both axes, a last-price tag, a crosshair with an OHLC readout, pan, zoom, pinch-zoom, auto-fit, and dark and light themes.

**Acceptance (from the roadmap):** 100,000 bars pan and zoom at 60 frames per second on a mid-range laptop. First paint and memory budgets pass.

**Architecture:** the core owns all state and all layout. A host sends commands (bars, pointer, wheel, theme), calls `nxt_render`, answers text-measurement requests, and paints the display list. Nothing about candles, scales or ticks is computed in the host.

This plan fixes the decisions and the wire formats. The code is written test-first by the implementer of each task. Where this plan and `docs/reference/protocol.md` disagree after a task lands, the specification and the tests are the authority and this plan is amended.

## Decisions

| Topic | Decision |
|---|---|
| Protocol version | Stays `0` until the public release. While it is `0`, the format may change between commits; a host and a core are always built from the same commit |
| Time unit | Milliseconds since the Unix epoch, `i64` on the wire, a JavaScript number in the web API |
| Time axis | Indexed by bar. Timezone is UTC in M1; timezones arrive in M2 |
| Prices | `f64` columns. The compact integer mode from the design is deferred until a memory budget needs it |
| Candles on the wire | No candle primitive. Candles are two rectangles each (wick, body) in one `RectBatch` per color. The painter stays small and every host draws identical pixels |
| Pixel snapping | Done in the core. It knows the device pixel ratio and emits coordinates that land on device pixels |
| Sub-pixel bars | When bars are narrower than one device pixel the core emits one min/max column per pixel, so frame cost follows chart width, not bar count |
| Layers | Two in M1: `0` base (background, grid, series, axes), `1` overlay (crosshair, its labels, the readout). The core tracks a dirty flag per layer; a crosshair move repaints only the overlay |
| Text | The host measures, the core caches by font, size and string. Requests go out as events; answers come back as commands (spike B, request/reply) |
| Fonts | The core names a font by role (`0` = interface font) and size. The host maps a role to a real font family |
| Themes | Two built-in palettes in the core, selected by command. Custom colors arrive with styling in M3 |
| Animation | None in M1 (no kinetic scrolling). The core needs no clock yet |
| Double click | Detected by the host (platform rules differ) and sent as a pointer kind |

## Wire format additions

All messages keep the M0 framing: 8-byte header (`tag u16, flags u16, payload_len u32`), little-endian, `payload_len` a multiple of 8. Strings are UTF-8, followed by zero bytes up to the next multiple of 8; `pad8(n)` below means `n` rounded up to a multiple of 8.

### Commands

| Tag | Name | Payload |
|---|---|---|
| `0x0002` | SetBars | `count u32, price_precision u32, interval_ms i64`, then `count ×` `[time_ms i64, open f64, high f64, low f64, close f64, volume f64]`. `payload_len = 16 + 48 × count`. Replaces the series. `count = 0` clears it. `price_precision` is decimal places, `0..=12`, or `0xFFFFFFFF` for automatic. `interval_ms > 0`. Times strictly increase. Every number is finite. Otherwise `BadPayload`, and nothing changes |
| `0x0003` | reserved for UpdateBars (M2) | |
| `0x0004` | Pointer | `kind u32, pointer_id u32, x f32, y f32, buttons u32, modifiers u32, pointer_type u32, reserved u32` (32). `kind`: 1 down, 2 move, 3 up, 4 cancel, 5 leave, 6 double click. `pointer_type`: 0 mouse, 1 touch, 2 pen. `modifiers` bits: 1 shift, 2 control, 4 alt, 8 meta. Coordinates are CSS pixels relative to the chart's top-left corner |
| `0x0005` | Wheel | `x f32, y f32, dx f32, dy f32, modifiers u32, reserved u32` (24). Deltas in CSS pixels; the host converts line and page deltas |
| `0x0006` | SetTheme | `theme u32, reserved u32` (8). 0 dark, 1 light |
| `0x0007` | Fit | empty. Shows the whole series and returns the price scale to automatic |
| `0x0008` | TextMetrics | `font u32, size f32, width f32, byte_len u32`, then the string, padded. `payload_len = 16 + pad8(byte_len)` |
| `0x0009` | Invalidate | empty. Marks every layer dirty, for hosts that cannot keep a layer between frames |

### Draw operations

| Tag | Name | Payload |
|---|---|---|
| `0x0101` | RectBatch | unchanged |
| `0x0102` | Lines | `rgba u32, count u32, width f32, dash u32`, then `count × [x1, y1, x2, y2] f32`. `payload_len = 16 + 16 × count`. `dash`: 0 solid, 1 dashed (4 on, 4 off), 2 dotted (1 on, 3 off), in CSS pixels |
| `0x0103` | Layer | `layer u32, flags u32` (8). Flag bit 0 set: clear this layer, then paint the operations that follow up to the next Layer message. Bit 0 clear: keep the layer's previous picture; no operations follow. Every frame lists every layer once, in order, and no operation comes before the first Layer message |
| `0x0104` | Text | `rgba u32, font u8, align u8, baseline u8, reserved u8, x f32, y f32, size f32, byte_len u32`, then the string, padded. `payload_len = 24 + pad8(byte_len)`. `align`: 0 left, 1 center, 2 right. `baseline`: 0 alphabetic, 1 middle, 2 top, 3 bottom |
| `0x0105` | ClipSet | `x, y, w, h f32` (16). Later operations in this layer are clipped to the rectangle, until the next ClipSet, ClipClear or Layer |
| `0x0106` | ClipClear | empty |

The M0 rule "every frame is a full repaint" is replaced by the Layer rule.

### Events

Events are the third buffer. They are everything the core produced since the previous `nxt_render`, and are read after `nxt_render` like the display list.

```c
uint32_t nxt_events_len(uint32_t engine);
const uint8_t *nxt_events_ptr(uint32_t engine);
```

| Tag | Name | Payload |
|---|---|---|
| `0x0201` | MeasureText | `font u32, size f32, byte_len u32, reserved u32`, then the string, padded. The core used an estimate for this string. The host measures it and answers with TextMetrics |
| `0x0202` | Cursor | `cursor u32, reserved u32`. 0 default, 1 crosshair, 2 grab, 3 grabbing, 4 vertical resize, 5 horizontal resize. Sent when the wanted cursor changes |

**A frame in M1:** submit pending commands → `nxt_render` → read events → if there are MeasureText events: measure, submit TextMetrics, `nxt_render` again (at most three passes) → paint the display list.

The text cache is bounded (4,096 entries; cleared when full).

## Core behavior

**Layout.** Plot area on the left and top; price axis on the right, as wide as its widest label plus padding; time axis at the bottom, 28 CSS pixels high. Volume uses the bottom 20% of the plot, drawn behind the candles at reduced alpha.

**Time scale.** State: `bar_spacing` (CSS pixels per bar, 0.02 to 200) and `right_offset` (bars between the last bar and the right edge; may be fractional and negative). A new series fits to show the last ~150 bars with a small right margin. Scrolling is clamped so at least a few bars stay visible. Zoom keeps the bar under the cursor fixed.

**Price scale.** Linear. Automatic mode fits the visible bars' high/low with 10% margins (and leaves room for volume). Dragging the price axis switches to manual mode and scales around the center; double click on the price axis returns to automatic. Ticks use the 1–2–2.5–5 ladder. Label precision comes from `price_precision`, or from the tick step when automatic.

**Time ticks.** Labels sit on calendar boundaries (year, month, day, hour, minute steps), choosing the finest step that keeps labels at least ~80 pixels apart. A coarser boundary gets the coarser label ("2027", "Jan", "14", "09:30").

**Interaction.**

| Input | Effect |
|---|---|
| Drag in the plot | Pan in time; in manual price mode also pan in price |
| Wheel, vertical | Zoom in time around the cursor |
| Wheel, horizontal, or shift + wheel | Pan in time |
| Control + wheel (trackpad pinch) | Zoom in time around the cursor |
| Two touch pointers | Pinch zoom around their midpoint, and pan |
| Drag on the time axis | Zoom in time around the right edge |
| Drag on the price axis | Scale price (manual mode) |
| Double click on the price axis | Automatic price scale |
| Double click in the plot | Fit |
| Mouse move | Crosshair snapped to the bar, with price and time labels and the readout |
| One touch pointer | Pans. No crosshair follows a touch in M1; the readout shows the last bar. A long-press crosshair is added with the drawing tools in M4, where touch needs it |

**Readout.** Top-left of the plot: `O H L C`, change and percent change, volume, colored by direction. Without a hovered bar it shows the last bar.

**Last-price tag.** A dotted line at the last close and a filled label on the price axis in the bar's color.

## Crates

| Crate | M1 content |
|---|---|
| `nxt-protocol` | The new commands, operations and events; encoders for hosts written in Rust and for tests; a text dump of a display list for golden tests |
| `nxt-core` (new) | `Series` (chunked columns, append never moves data, binary search by time, min/max over a range), `TimeScale`, `PriceScale`, tick generation, number and UTC time formatting. No dependency on the protocol |
| `nxt-scene` | Theme, layout, interaction state machine, text cache, frame builder with layers and dirty flags |
| `nxt-abi` | `nxt_events_len`, `nxt_events_ptr` |
| `nxt-bench` | `frame_100k_pan`: build a frame after a scroll step with 100,000 bars at 1600×900, ratio 2 |

## Web host

```ts
const chart = await createChart(container, { wasm, theme: 'dark', fontFamily });
chart.setData(bars, { interval: '4h', pricePrecision: 2 });  // bars: { time, open, high, low, close, volume }[]
chart.setTheme('light');
chart.fit();
chart.destroy();
```

- `time` is milliseconds. `interval` is a number of milliseconds or a string (`'1m'`, `'15m'`, `'4h'`, `'1d'`, `'1w'`); when absent it is the median gap in the data.
- `setData` also accepts columns (`{ time: Float64Array, open: Float64Array, … }`) so 100,000 bars cross without creating 100,000 objects.
- Two stacked canvases, one per layer. Pointer events with pointer capture, a non-passive wheel listener, `touch-action: none`.
- Commands are queued and sent once per animation frame; one render per frame at most.

## Tasks

| # | Task | Checks |
|---|---|---|
| 1 | Protocol: commands, operations, events, dump; ABI events; specification | Byte-exact tests, mutants, fuzz against the decoder |
| 2 | `nxt-core`: series, scales, ticks, formatting | Unit and property-style tests (arbitrary appends, round trips of index ↔ x and price ↔ y) |
| 3 | `nxt-scene`: layout, theme, frame builder, interaction, text cache | Golden frames as text dumps for fixed scenes; interaction tests driven by commands |
| 4 | Web host: painter, layers, input, measurement loop, `setData`, themes | Node tests with fakes; real core for engine tests |
| 5 | Examples: `examples/first-chart` (deterministic generated data) and a 100,000-bar page that reports frame times | Checked in a browser |
| 6 | Benchmarks and budgets: frame build gate, first paint, memory for 5,000 bars | Numbers recorded in `docs/plans/m1-results.md` |
| 7 | Guides: install, first chart (plain HTML, React, Next.js), load static data, themes, navigation; guide examples checked in CI | `pnpm run ci` |

Tasks 1 and 2 touch different crates and can run at the same time. Task 3 needs both. Task 4 needs 1 and 3.
