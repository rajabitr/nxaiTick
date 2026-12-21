// Wire format v0. The specification is docs/reference/protocol.md.

export const PROTOCOL_VERSION = 0;
export const HEADER_LEN = 8;

/** The most bytes `nxt_input_reserve` gives out in one call: 16 MiB. */
export const MAX_INPUT_LEN = 1 << 24;

// ---- Tags ----

export const CMD_RESIZE = 0x0001;
export const CMD_SET_BARS = 0x0002;
export const CMD_POINTER = 0x0004;
export const CMD_WHEEL = 0x0005;
export const CMD_SET_THEME = 0x0006;
export const CMD_FIT = 0x0007;
export const CMD_TEXT_METRICS = 0x0008;
export const CMD_INVALIDATE = 0x0009;
export const CMD_UPDATE_BARS = 0x0003;
export const CMD_PREPEND_BARS = 0x000a;
export const CMD_TICK = 0x000b;
export const CMD_SET_INTERVAL = 0x000c;
export const CMD_SET_TIME_ZONE = 0x000d;
export const CMD_SET_FEED_STATE = 0x000e;
export const CMD_SET_SYMBOL = 0x000f;
export const CMD_SET_CHART_TYPE = 0x0010;

export const DRAW_RECT_BATCH = 0x0101;
export const DRAW_LINES = 0x0102;
export const DRAW_LAYER = 0x0103;
export const DRAW_TEXT = 0x0104;
export const DRAW_CLIP_SET = 0x0105;
export const DRAW_CLIP_CLEAR = 0x0106;
export const DRAW_POLYLINE = 0x0107;
export const DRAW_POLYGON = 0x0108;

export const EVENT_MEASURE_TEXT = 0x0201;
export const EVENT_CURSOR = 0x0202;
export const EVENT_NEED_HISTORY = 0x0203;
export const EVENT_RANGE_CHANGED = 0x0204;
export const EVENT_SOURCE_ERROR = 0x0205;
export const EVENT_CROSSHAIR = 0x0206;

// ---- Values of the enumerated fields ----

/** `kind` of a Pointer. */
export const POINTER_DOWN = 1;
export const POINTER_MOVE = 2;
export const POINTER_UP = 3;
export const POINTER_CANCEL = 4;
export const POINTER_LEAVE = 5;
export const POINTER_DOUBLE_CLICK = 6;

/** `pointer_type` of a Pointer. */
export const POINTER_TYPE_MOUSE = 0;
export const POINTER_TYPE_TOUCH = 1;
export const POINTER_TYPE_PEN = 2;

/** Bits of `modifiers` in a Pointer and in a Wheel. */
export const MOD_SHIFT = 1;
export const MOD_CONTROL = 2;
export const MOD_ALT = 4;
export const MOD_META = 8;

/** `theme` of a SetTheme. */
export const THEME_DARK = 0;
export const THEME_LIGHT = 1;

/** `price_precision` of a SetBars that lets the core choose. */
export const PRICE_PRECISION_AUTO = 0xffffffff;

/** `unit` of a SetInterval. */
export const UNIT_SECOND = 1;
export const UNIT_MINUTE = 2;
export const UNIT_HOUR = 3;
export const UNIT_DAY = 4;
export const UNIT_WEEK = 5;
export const UNIT_MONTH = 6;

/** `state` of a SetFeedState. */
export const FEED_LIVE = 0;
export const FEED_STALE = 1;
export const FEED_RECONNECTING = 2;
export const FEED_ENDED = 3;

/** Flag bit 0 of a PrependBars: no bars older than these exist. */
export const PREPEND_NO_MORE = 1;


/** `dash` of a Lines, a Polyline and a SetPlotStyle. */
export const DASH_SOLID = 0;
export const DASH_DASHED = 1;
export const DASH_DOTTED = 2;

/** The layers of this version, and bit 0 of the `flags` of a Layer: clear it and repaint. */
export const LAYER_BASE = 0;
export const LAYER_DRAWINGS = 1;
export const LAYER_OVERLAY = 2;
export const LAYER_COUNT = 3;
export const LAYER_REPAINT = 1;

/** `align` of a Text. */
export const ALIGN_LEFT = 0;
export const ALIGN_CENTER = 1;
export const ALIGN_RIGHT = 2;

/** `baseline` of a Text. */
export const BASELINE_ALPHABETIC = 0;
export const BASELINE_MIDDLE = 1;
export const BASELINE_TOP = 2;
export const BASELINE_BOTTOM = 3;

/** The CSS name of each `cursor` of a Cursor event, indexed by value. */
export const CURSOR_NAMES = ['default', 'crosshair', 'grab', 'grabbing', 'ns-resize', 'ew-resize', 'pointer', 'zoom-in', 'none'] as const;

// ---- Sizes of whole commands, header included ----

export const RESIZE_LEN = HEADER_LEN + 16;
export const POINTER_LEN = HEADER_LEN + 32;
export const WHEEL_LEN = HEADER_LEN + 24;
export const SET_THEME_LEN = HEADER_LEN + 8;
export const FIT_LEN = HEADER_LEN;
export const INVALIDATE_LEN = HEADER_LEN;
export const TICK_LEN = HEADER_LEN + 24;
export const SET_INTERVAL_LEN = HEADER_LEN + 8;
export const SET_FEED_STATE_LEN = HEADER_LEN + 8;
export const SET_CHART_TYPE_LEN = HEADER_LEN + 8;
/** A SetChartType with parameters: Renko, Kagi, Line Break and Point & Figure (types 10 to 13). */
export const SET_CHART_TYPE_PARAMS_LEN = HEADER_LEN + 24;

/** Header flag of an Invalidate: text metrics changed, so every width the core was told is stale. */
export const INVALIDATE_TEXT = 1;

/** The most bars one SetBars holds, because an input buffer holds at most 16 MiB. */
export const MAX_BARS = 349_524;

/** `n` rounded up to a multiple of 8: the room a string of `n` bytes takes with its padding. */
export function pad8(n: number): number {
  // JavaScript numbers are doubles, so this is exact where 32 bits would wrap.
  return Math.ceil(n / 8) * 8;
}

/** The size in bytes of a SetBars command with `count` bars. */
export function setBarsLength(count: number): number {
  return HEADER_LEN + 16 + 48 * count;
}

/** The size in bytes of an UpdateBars or a PrependBars command with `count` bars. */
export function barsUpdateLength(count: number): number {
  return HEADER_LEN + 8 + 48 * count;
}

/** The size in bytes of a SetTimeZone command with `count` entries. */
export function setTimeZoneLength(count: number): number {
  return HEADER_LEN + 8 + 16 * count;
}

/** The size in bytes of a SetSymbol command with a name and a description of these UTF-8 lengths. */
export function setSymbolLength(nameLen: number, descriptionLen: number): number {
  return HEADER_LEN + 16 + pad8(nameLen) + pad8(descriptionLen);
}

/** The size in bytes of a TextMetrics command for a string of `byteLen` bytes of UTF-8. */
export function textMetricsLength(byteLen: number): number {
  return HEADER_LEN + 16 + pad8(byteLen);
}

// ---- Status codes ----

/** Names of the status codes returned by the core, indexed by value. */
export const STATUS_NAMES = ['ok', 'truncated', 'unknown tag', 'bad payload', 'bad engine', 'too large'] as const;

/**
 * The name of a status code. A core newer than this host may return a code that is not in
 * `STATUS_NAMES`; it is a failure like every other non-zero value, and is named as unknown.
 */
export function statusName(status: number): string {
  return STATUS_NAMES[status] ?? `unknown status ${status}`;
}

// ---- Commands ----
//
// Every writer writes one whole command at `offset`, every byte of it, and returns the
// number of bytes written. None of them validates: the core does, and answers "bad payload".

export function writeHeader(view: DataView, offset: number, tag: number, payloadLen: number, flags = 0): void {
  view.setUint16(offset, tag, true);
  view.setUint16(offset + 2, flags, true); // 0 in every command but an Invalidate for text
  view.setUint32(offset + 4, payloadLen, true);
}

/** Writes a whole number as an i64 without going through BigInt. Exact for safe integers. */
export function writeInt64(view: DataView, offset: number, value: number): void {
  const high = Math.floor(value / 4294967296);
  view.setUint32(offset, value - high * 4294967296, true);
  view.setInt32(offset + 4, high, true);
}

/** Writes a Resize command at `offset` and returns the number of bytes written. */
export function writeResize(view: DataView, offset: number, width: number, height: number, dpr: number): number {
  writeHeader(view, offset, CMD_RESIZE, 16);
  view.setFloat32(offset + 8, width, true);
  view.setFloat32(offset + 12, height, true);
  view.setFloat32(offset + 16, dpr, true);
  view.setUint32(offset + 20, 0, true); // reserved, must be 0
  return RESIZE_LEN;
}

/** One bar. `time` is its opening time in milliseconds since the Unix epoch. */
export interface Bar {
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  /** Left out, it is 0. */
  volume?: number | null;
}

/** Bars as one column per field, all of the same length. Without `volume`, every volume is 0. */
export interface BarColumns {
  time: ArrayLike<number>;
  open: ArrayLike<number>;
  high: ArrayLike<number>;
  low: ArrayLike<number>;
  close: ArrayLike<number>;
  volume?: ArrayLike<number> | null;
}

/** Bars in either shape: an array of bars, or columns. */
export type Bars = readonly Bar[] | BarColumns;

/** The number of bars in `bars`. For columns it is the length of the `time` column. */
export function barCount(bars: Bars): number {
  return Array.isArray(bars) ? bars.length : (bars as BarColumns).time.length;
}

// Typed arrays use the byte order of the machine, and the wire is little-endian.
const LITTLE_ENDIAN = /* @__PURE__ */ (() => new Uint8Array(new Uint16Array([1]).buffer)[0] === 1)();

/**
 * Writes a SetBars command with every bar of `bars` at `offset` and returns the number of
 * bytes written, `setBarsLength(barCount(bars))`. Times and `intervalMs` are whole numbers
 * of milliseconds; a fraction is dropped.
 *
 * No object is created per bar. Where the command starts at a multiple of 8 in its
 * `ArrayBuffer`, the bars are written through typed arrays, which is the fast way; anywhere
 * else they are written through `view`. The bytes are the same.
 */
export function writeSetBars(
  view: DataView,
  offset: number,
  bars: Bars,
  intervalMs: number,
  pricePrecision: number = PRICE_PRECISION_AUTO,
): number {
  const count = barCount(bars);
  writeHeader(view, offset, CMD_SET_BARS, 16 + 48 * count);
  view.setUint32(offset + 8, count, true);
  view.setUint32(offset + 12, pricePrecision, true);
  writeInt64(view, offset + 16, intervalMs);
  writeBarsAt(view, offset + 24, bars, count);
  return setBarsLength(count);
}

/**
 * Writes an UpdateBars command (`noMore` undefined) or a PrependBars command (`noMore` a
 * boolean) with every bar of `bars` at `offset`, and returns the number of bytes written,
 * `barsUpdateLength(barCount(bars))`. The payload is `count u32`, then `reserved u32` for an
 * UpdateBars or `flags u32` for a PrependBars (bit 0: no older history), then the bars,
 * 48 bytes each as in SetBars.
 */
export function writeBarsUpdate(view: DataView, offset: number, bars: Bars, noMore?: boolean): number {
  const count = barCount(bars);
  writeHeader(view, offset, noMore === undefined ? CMD_UPDATE_BARS : CMD_PREPEND_BARS, 8 + 48 * count);
  view.setUint32(offset + 8, count, true);
  view.setUint32(offset + 12, noMore ? PREPEND_NO_MORE : 0, true);
  writeBarsAt(view, offset + 16, bars, count);
  return barsUpdateLength(count);
}

/**
 * Writes `count` bars of 48 bytes each at `first`: `time i64` then open, high, low, close
 * and volume as f64. No object is created per bar. Where the bars start at a multiple of 8
 * in their `ArrayBuffer`, they are written through typed arrays, which is the fast way;
 * anywhere else through `view`. The bytes are the same.
 */
export function writeBarsAt(view: DataView, first: number, bars: Bars, count: number): void {
  const rows = Array.isArray(bars) ? (bars as readonly Bar[]) : undefined;
  const columns = bars as BarColumns;
  const volumes = columns.volume;
  const start = view.byteOffset + first;
  const aligned = LITTLE_ENDIAN && start % 8 === 0;
  // Two views of the same bytes: `f64[6 * i + n]` is field `n` of bar `i`, and
  // `u32[12 * i]`, `u32[12 * i + 1]` are the two halves of its time.
  const f64 = aligned ? new Float64Array(view.buffer, start, 6 * count) : undefined;
  const u32 = aligned ? new Uint32Array(view.buffer, start, 12 * count) : undefined;

  for (let i = 0; i < count; i++) {
    let time: number, open: number, high: number, low: number, close: number, volume: number;
    if (rows) {
      const bar = rows[i];
      time = bar.time;
      open = bar.open;
      high = bar.high;
      low = bar.low;
      close = bar.close;
      volume = bar.volume ?? 0;
    } else {
      time = columns.time[i];
      open = columns.open[i];
      high = columns.high[i];
      low = columns.low[i];
      close = columns.close[i];
      volume = volumes ? volumes[i] : 0;
    }
    if (f64 && u32) {
      const k = 6 * i;
      const timeHigh = Math.floor(time / 4294967296);
      u32[2 * k] = time - timeHigh * 4294967296;
      u32[2 * k + 1] = timeHigh;
      f64[k + 1] = open;
      f64[k + 2] = high;
      f64[k + 3] = low;
      f64[k + 4] = close;
      f64[k + 5] = volume;
    } else {
      const at = first + 48 * i;
      writeInt64(view, at, time);
      view.setFloat64(at + 8, open, true);
      view.setFloat64(at + 16, high, true);
      view.setFloat64(at + 24, low, true);
      view.setFloat64(at + 32, close, true);
      view.setFloat64(at + 40, volume, true);
    }
  }
}

/** Writes a Tick command at `offset`: `time_ms i64, price f64, size f64`. Returns `TICK_LEN`. */
export function writeTick(view: DataView, offset: number, timeMs: number, price: number, size: number): number {
  writeHeader(view, offset, CMD_TICK, 24);
  writeInt64(view, offset + 8, timeMs);
  view.setFloat64(offset + 16, price, true);
  view.setFloat64(offset + 24, size, true);
  return TICK_LEN;
}

/** Writes a SetInterval command at `offset`: `unit u32, count u32`. Returns `SET_INTERVAL_LEN`. */
export function writeSetInterval(view: DataView, offset: number, unit: number, count: number): number {
  writeHeader(view, offset, CMD_SET_INTERVAL, 8);
  view.setUint32(offset + 8, unit, true);
  view.setUint32(offset + 12, count, true);
  return SET_INTERVAL_LEN;
}

/**
 * Writes a SetTimeZone command at `offset` and returns the number of bytes written.
 * `entries` is a flat list `[from_ms, offset_seconds, from_ms, offset_seconds, …]`. The
 * payload is `count u32, reserved u32`, then per entry `from_ms i64, offset_seconds i32,
 * reserved u32`. No entries means UTC.
 */
export function writeSetTimeZone(view: DataView, offset: number, entries: ArrayLike<number>): number {
  const count = entries.length >> 1;
  writeHeader(view, offset, CMD_SET_TIME_ZONE, 8 + 16 * count);
  view.setUint32(offset + 8, count, true);
  view.setUint32(offset + 12, 0, true);
  for (let i = 0; i < count; i++) {
    const at = offset + 16 + 16 * i;
    writeInt64(view, at, entries[2 * i]);
    view.setInt32(at + 8, entries[2 * i + 1], true);
    view.setUint32(at + 12, 0, true);
  }
  return setTimeZoneLength(count);
}

/** Writes a SetFeedState command at `offset`: `state u32, reserved u32`. Returns `SET_FEED_STATE_LEN`. */
export function writeSetFeedState(view: DataView, offset: number, state: number): number {
  writeHeader(view, offset, CMD_SET_FEED_STATE, 8);
  view.setUint32(offset + 8, state, true);
  view.setUint32(offset + 12, 0, true);
  return SET_FEED_STATE_LEN;
}

/**
 * Writes a SetSymbol command at `offset` and returns the number of bytes written. The
 * payload is `price_precision u32, session_start_seconds u32, name_len u32,
 * description_len u32`, then the name as UTF-8 zero-padded to a multiple of 8, then the
 * description the same way.
 */
export function writeSetSymbol(
  view: DataView,
  offset: number,
  pricePrecision: number,
  sessionStartSeconds: number,
  name: Uint8Array,
  description: Uint8Array,
): number {
  const nameRoom = pad8(name.length);
  const descriptionRoom = pad8(description.length);
  writeHeader(view, offset, CMD_SET_SYMBOL, 16 + nameRoom + descriptionRoom);
  view.setUint32(offset + 8, pricePrecision, true);
  view.setUint32(offset + 12, sessionStartSeconds, true);
  view.setUint32(offset + 16, name.length, true);
  view.setUint32(offset + 20, description.length, true);
  const bytes = new Uint8Array(view.buffer, view.byteOffset + offset + 24, nameRoom + descriptionRoom);
  bytes.fill(0);
  bytes.set(name);
  bytes.set(description, nameRoom);
  return setSymbolLength(name.length, description.length);
}

/** Writes a Pointer command at `offset` and returns the number of bytes written. */
export function writePointer(
  view: DataView,
  offset: number,
  kind: number,
  pointerId: number,
  x: number,
  y: number,
  buttons: number,
  modifiers: number,
  pointerType: number,
): number {
  writeHeader(view, offset, CMD_POINTER, 32);
  view.setUint32(offset + 8, kind, true);
  view.setUint32(offset + 12, pointerId, true);
  view.setFloat32(offset + 16, x, true);
  view.setFloat32(offset + 20, y, true);
  view.setUint32(offset + 24, buttons, true);
  view.setUint32(offset + 28, modifiers, true);
  view.setUint32(offset + 32, pointerType, true);
  view.setUint32(offset + 36, 0, true); // reserved, must be 0
  return POINTER_LEN;
}

/** Writes a Wheel command at `offset` and returns the number of bytes written. Deltas are CSS pixels. */
export function writeWheel(
  view: DataView,
  offset: number,
  x: number,
  y: number,
  dx: number,
  dy: number,
  modifiers: number,
): number {
  writeHeader(view, offset, CMD_WHEEL, 24);
  view.setFloat32(offset + 8, x, true);
  view.setFloat32(offset + 12, y, true);
  view.setFloat32(offset + 16, dx, true);
  view.setFloat32(offset + 20, dy, true);
  view.setUint32(offset + 24, modifiers, true);
  view.setUint32(offset + 28, 0, true); // reserved, must be 0
  return WHEEL_LEN;
}

/** Writes a SetTheme command at `offset` and returns the number of bytes written. */
export function writeSetTheme(view: DataView, offset: number, theme: number): number {
  writeHeader(view, offset, CMD_SET_THEME, 8);
  view.setUint32(offset + 8, theme, true);
  view.setUint32(offset + 12, 0, true); // reserved, must be 0
  return SET_THEME_LEN;
}

/** Writes a Fit command at `offset` and returns the number of bytes written. */
export function writeFit(view: DataView, offset: number): number {
  writeHeader(view, offset, CMD_FIT, 0);
  return FIT_LEN;
}

/**
 * Writes a TextMetrics command at `offset` and returns the number of bytes written,
 * `textMetricsLength(text.length)`. `text` is the string as UTF-8, as it came in the
 * MeasureText event that this answers.
 */
export function writeTextMetrics(
  view: DataView,
  offset: number,
  font: number,
  size: number,
  width: number,
  text: Uint8Array,
): number {
  const byteLen = text.length;
  const padded = pad8(byteLen);
  writeHeader(view, offset, CMD_TEXT_METRICS, 16 + padded);
  view.setUint32(offset + 8, font, true);
  view.setFloat32(offset + 12, size, true);
  view.setFloat32(offset + 16, width, true);
  view.setUint32(offset + 20, byteLen, true);
  const bytes = new Uint8Array(view.buffer, view.byteOffset + offset + 24, padded);
  bytes.set(text);
  bytes.fill(0, byteLen); // the padding
  return HEADER_LEN + 16 + padded;
}

/**
 * Writes an Invalidate command at `offset` and returns the number of bytes written. `flags`
 * goes in the header: `INVALIDATE_TEXT` says that text metrics changed, so the core forgets
 * every width it was told and asks again.
 */
export function writeInvalidate(view: DataView, offset: number, flags = 0): number {
  writeHeader(view, offset, CMD_INVALIDATE, 0, flags);
  return INVALIDATE_LEN;
}

/**
 * Writes a SetChartType command at `offset` and returns its length. Without `params` it is
 * `type u32, reserved u32` (`SET_CHART_TYPE_LEN`); with `params`, `[mode, value, count, flags]`,
 * the 24-byte form of types 10 to 13: `type u32, mode u32, value f64, count u32, flags u32`.
 */
export function writeSetChartType(view: DataView, offset: number, type: number, params?: readonly number[]): number {
  writeHeader(view, offset, CMD_SET_CHART_TYPE, params ? 24 : 8);
  view.setUint32(offset + 8, type, true);
  view.setUint32(offset + 12, params ? params[0] : 0, true);
  if (!params) return SET_CHART_TYPE_LEN;
  view.setFloat64(offset + 16, params[1], true);
  view.setUint32(offset + 24, params[2], true);
  view.setUint32(offset + 28, params[3], true);
  return SET_CHART_TYPE_PARAMS_LEN;
}

// ---- Reading what the core wrote ----

/** The error for a message that fails a check. `at` is its offset from the start of its buffer. */
export function malformed(buffer: 'display list' | 'events', at: number, why: string): Error {
  return new Error(`nxaiTick: malformed ${buffer} at offset ${at} (${why})`);
}

/**
 * The framing checks of "Decoding and errors", steps 1 to 3, for the message at `at` in a
 * buffer of `len` bytes. Returns its `payload_len`.
 */
export function framing(view: DataView, at: number, len: number, buffer: 'display list' | 'events'): number {
  if (len - at < HEADER_LEN) throw malformed(buffer, at, 'truncated');
  const payloadLen = view.getUint32(at + 4, true);
  if (payloadLen % 8 !== 0) throw malformed(buffer, at, 'bad payload');
  if (payloadLen > len - at - HEADER_LEN) throw malformed(buffer, at, 'truncated');
  return payloadLen;
}

// Fatal, so that bytes that are not UTF-8 are an error and not U+FFFD. It keeps a leading
// U+FEFF, which is a character of the string like any other.
const utf8 = /* @__PURE__ */ new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

/**
 * Reads the string that ends a payload, after `fixed` bytes of other fields. Returns
 * undefined if it breaks a rule for strings: `payload_len` is not `fixed + pad8(byteLen)`,
 * a padding byte is not 0, or the bytes are not UTF-8.
 */
export function stringAt(
  view: DataView,
  payload: number,
  payloadLen: number,
  fixed: number,
  byteLen: number,
): string | undefined {
  if (payloadLen !== fixed + pad8(byteLen)) return undefined;
  const start = payload + fixed;
  for (let i = start + byteLen; i < payload + payloadLen; i++) {
    if (view.getUint8(i) !== 0) return undefined;
  }
  try {
    return utf8.decode(new Uint8Array(view.buffer, view.byteOffset + start, byteLen));
  } catch {
    return undefined;
  }
}

/** What `readEvents` reports. Neither function may call into the core: that can detach `bytes`. */
export interface EventSink {
  /**
   * The core wants the width of `text` in font role `font` at `size` CSS pixels. `bytes` is
   * the string as UTF-8, in place in the events buffer: use it or copy it before returning.
   */
  measureText(font: number, size: number, text: string, bytes: Uint8Array): void;
  /** The core wants cursor `cursor`, an index into `CURSOR_NAMES`. */
  cursor(cursor: number): void;
  /** The core wants about `count` bars older than `beforeMs`: answer with a PrependBars. */
  needHistory?(beforeMs: number, count: number): void;
  /** The visible range changed: times of the first and last visible bars, and their indexes. */
  rangeChanged?(fromMs: number, toMs: number, firstIndex: number, lastIndex: number): void;
  /** Source `id` was refused, with a `code` (1 to 6) and a message for people. */
  sourceError?(id: number, code: number, message: string): void;
  /** Any other event, for a module loaded later: `payloadLen` bytes at `payload` in `view`. */
  other?(tag: number, view: DataView, payload: number, payloadLen: number, at: number): void;
}

/** Reads an i64 as a number without going through BigInt. Exact for safe integers. */
export function readInt64(view: DataView, at: number): number {
  return view.getInt32(at + 4, true) * 4294967296 + view.getUint32(at, true);
}

/** The bar under the crosshair: its time, its index in the displayed series and its pane; `index` −1 and nulls when there is none. */
export interface CrosshairBar {
  time: number | null;
  index: number;
  pane: number | null;
}

// ---- View: SetVisibleRange to SetCrosshairMode, and PanesChanged ----

export const CMD_SET_VISIBLE_RANGE = 0x0080;
export const CMD_SET_PRICE_RANGE = 0x0081;
export const CMD_SET_PRICE_PRECISION = 0x0082;
export const CMD_SET_CALENDAR = 0x0083;
export const CMD_SET_PRICE_AXIS_SIDE = 0x0084;
export const CMD_SET_CROSSHAIR = 0x0085;
export const CMD_SET_CROSSHAIR_MODE = 0x0086;
export const EVENT_PANES_CHANGED = 0x0250;

/** The length of a view command with tag `tag`. */
export const viewLength = (tag: number): number =>
  HEADER_LEN + (tag === CMD_SET_PRICE_RANGE ? 32 : tag === CMD_SET_CROSSHAIR ? 24 : tag === CMD_SET_VISIBLE_RANGE ? 16 : 8);

/**
 * Writes one of the view commands and returns its length: a SetVisibleRange (`[from, to]`), a
 * SetPriceRange (`[pane, side, from, to]`, or `[pane, side]` for automatic), a SetCrosshair
 * (`[time, price]`, or `[]` to remove it), or SetPricePrecision, SetCalendar,
 * SetPriceAxisSide and SetCrosshairMode (`[value]`).
 */
export function writeView(view: DataView, offset: number, tag: number, values: readonly number[]): number {
  const len = viewLength(tag) - HEADER_LEN;
  writeHeader(view, offset, tag, len);
  for (let i = 8; i < len + 8; i += 4) view.setUint32(offset + i, 0, true);
  const at = offset + 8;
  if (tag === CMD_SET_VISIBLE_RANGE) {
    writeInt64(view, at, values[0]);
    writeInt64(view, at + 8, values[1]);
  } else if (tag === CMD_SET_PRICE_RANGE) {
    view.setUint32(at, values[0], true);
    view.setUint32(at + 4, values[1], true);
    if (values.length < 4) view.setUint32(at + 8, 1, true);
    else {
      view.setFloat64(at + 16, values[2], true);
      view.setFloat64(at + 24, values[3], true);
    }
  } else if (tag === CMD_SET_CROSSHAIR) {
    if (values.length) {
      view.setUint32(at, 1, true);
      writeInt64(view, at + 8, values[0]);
      view.setFloat64(at + 16, values[1], true);
    }
  } else view.setUint32(at, values[0], true);
  return len + HEADER_LEN;
}

/** A price scale as PanesChanged reports it. `from` and `to` are 0 for an automatic one. */
export interface ScaleState {
  mode: 'normal' | 'log' | 'percent' | 'indexed';
  auto: boolean;
  from: number;
  to: number;
}

/** A pane as PanesChanged reports it, top to bottom. */
export interface PaneState {
  id: number;
  weight: number;
  right: ScaleState;
  left: ScaleState;
}

const SCALE_MODES = ['normal', 'log', 'percent', 'indexed'] as const;

/** Reads a PanesChanged event, given as `EventSink.other` gives it. */
export function readPanes(view: DataView, payload: number, payloadLen: number, at: number): PaneState[] {
  const count = view.getUint32(payload, true);
  if (payloadLen !== 8 + 56 * count || view.getUint32(payload + 4, true) !== 0) throw malformed('events', at, 'bad payload');
  const scale = (o: number): ScaleState => {
    const mode = SCALE_MODES[view.getUint32(o, true)];
    const flags = view.getUint32(o + 4, true);
    const from = view.getFloat64(o + 8, true);
    const to = view.getFloat64(o + 16, true);
    if (!mode || flags > 1 || (flags && (from !== 0 || to !== 0)) || !Number.isFinite(from + to)) throw malformed('events', at, 'bad payload');
    return { mode, auto: flags === 1, from, to };
  };
  const panes: PaneState[] = [];
  for (let i = 0, o = payload + 8; i < count; i++, o += 56) {
    const weight = view.getFloat32(o + 4, true);
    if (!(weight > 0 && weight < Infinity)) throw malformed('events', at, 'bad payload');
    panes.push({ id: view.getUint32(o, true), weight, right: scale(o + 8), left: scale(o + 32) });
  }
  return panes;
}

/** Reads a Crosshair event (`time_ms i64, index i32, pane u32`), given as `EventSink.other` gives it. */
export function readCrosshair(view: DataView, payload: number, payloadLen: number, at: number): CrosshairBar {
  const index = payloadLen === 16 ? view.getInt32(payload + 8, true) : -2;
  if (index < -1) throw malformed('events', at, 'bad payload');
  return index < 0 ? { time: null, index, pane: null } : { time: readInt64(view, payload), index, pane: view.getUint32(payload + 12, true) };
}

/**
 * Reads the events buffer stored in `memory` at `[ptr, ptr + len)`, in place, and reports
 * each event it knows to `sink`, in buffer order. Any other event goes to `sink.other`, if any.
 * Returns the number of events seen, skipped ones included.
 *
 * Each message is checked when it is reached. At the first one that fails a check this
 * throws, with the offset of that message from the start of the buffer; the events before
 * it have been reported.
 */
export function readEvents(memory: ArrayBuffer, ptr: number, len: number, sink: EventSink): number {
  // With a length of 0 the pointer is unspecified and must not be used.
  if (len === 0) return 0;
  if (ptr + len > memory.byteLength) {
    throw new Error(`nxaiTick: events at ${ptr} of ${len} bytes are outside memory (${memory.byteLength} bytes)`);
  }
  const view = new DataView(memory, ptr, len);
  let at = 0;
  let events = 0;
  while (at < len) {
    const payloadLen = framing(view, at, len, 'events');
    const tag = view.getUint16(at, true);
    const payload = at + HEADER_LEN;
    if (tag === EVENT_CURSOR) {
      if (payloadLen !== 8) throw malformed('events', at, 'bad payload');
      const cursor = view.getUint32(payload, true);
      if (cursor >= CURSOR_NAMES.length || view.getUint32(payload + 4, true) !== 0) {
        throw malformed('events', at, 'bad payload');
      }
      sink.cursor(cursor);
    } else if (tag === EVENT_MEASURE_TEXT) {
      if (payloadLen < 16 || view.getUint32(payload + 12, true) !== 0) throw malformed('events', at, 'bad payload');
      const byteLen = view.getUint32(payload + 8, true);
      const text = stringAt(view, payload, payloadLen, 16, byteLen);
      if (text === undefined) throw malformed('events', at, 'bad payload');
      sink.measureText(
        view.getUint32(payload, true),
        view.getFloat32(payload + 4, true),
        text,
        new Uint8Array(memory, ptr + payload + 16, byteLen),
      );
    } else if (tag === EVENT_NEED_HISTORY) {
      if (payloadLen !== 16 || view.getUint32(payload + 12, true) !== 0) throw malformed('events', at, 'bad payload');
      sink.needHistory?.(readInt64(view, payload), view.getUint32(payload + 8, true));
    } else if (tag === EVENT_RANGE_CHANGED) {
      if (payloadLen !== 24) throw malformed('events', at, 'bad payload');
      const from = readInt64(view, payload);
      const to = readInt64(view, payload + 8);
      const first = view.getInt32(payload + 16, true);
      const last = view.getInt32(payload + 20, true);
      if (from > to || first < 0 || first > last) throw malformed('events', at, 'bad payload');
      sink.rangeChanged?.(from, to, first, last);
    } else if (tag === EVENT_SOURCE_ERROR) {
      if (payloadLen < 16 || view.getUint32(payload + 12, true) !== 0) throw malformed('events', at, 'bad payload');
      const message = stringAt(view, payload, payloadLen, 16, view.getUint32(payload + 8, true));
      if (message === undefined) throw malformed('events', at, 'bad payload');
      sink.sourceError?.(view.getUint32(payload, true), view.getUint32(payload + 4, true), message);
    } else sink.other?.(tag, view, payload, payloadLen, at);
    // The flags of an event are ignored.
    at = payload + payloadLen;
    events++;
  }
  return events;
}
