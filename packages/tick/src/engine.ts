import { paint as paintDisplayList, type Surface } from './painter.js';
import {
  type Bars,
  type EventSink,
  CMD_INVALIDATE,
  FIT_LEN,
  HEADER_LEN,
  INVALIDATE_LEN,
  INVALIDATE_TEXT,
  MAX_BARS,
  MAX_INPUT_LEN,
  POINTER_LEN,
  POINTER_MOVE,
  PRICE_PRECISION_AUTO,
  PROTOCOL_VERSION,
  RESIZE_LEN,
  SET_FEED_STATE_LEN,
  SET_INTERVAL_LEN,
  SET_THEME_LEN,
  TICK_LEN,
  WHEEL_LEN,
  barCount,
  barsUpdateLength,
  setSymbolLength,
  setTimeZoneLength,
  writeBarsUpdate,
  writeSetFeedState,
  writeSetInterval,
  writeSetSymbol,
  writeSetTimeZone,
  writeTick,
  readEvents,
  setBarsLength,
  statusName,
  textMetricsLength,
  writeFit,
  writeInvalidate,
  writePointer,
  writeResize,
  writeSetBars,
  writeSetTheme,
  writeTextMetrics,
  writeWheel,
} from './protocol.js';

/** The C ABI. See "C ABI" in docs/reference/protocol.md. */
interface CoreExports {
  memory: WebAssembly.Memory;
  nxt_abi_version(): number;
  nxt_engine_new(): number;
  nxt_engine_free(engine: number): void;
  nxt_input_reserve(engine: number, len: number): number;
  nxt_input_submit(engine: number, len: number): number;
  nxt_render(engine: number): number;
  nxt_display_len(engine: number): number;
  nxt_display_ptr(engine: number): number;
  nxt_events_len(engine: number): number;
  nxt_events_ptr(engine: number): number;
}

const CORE_FUNCTIONS = [
  'nxt_abi_version',
  'nxt_engine_new',
  'nxt_engine_free',
  'nxt_input_reserve',
  'nxt_input_submit',
  'nxt_render',
  'nxt_display_len',
  'nxt_display_ptr',
  'nxt_events_len',
  'nxt_events_ptr',
] as const;

/** The names of the commands, indexed by tag, for error messages. */
const COMMAND_NAMES = ',Resize,SetBars,UpdateBars,Pointer,Wheel,SetTheme,Fit,TextMetrics,Invalidate,PrependBars,Tick,SetInterval,SetTimeZone,SetFeedState,SetSymbol'.split(',');

/** `nxt_render` runs at most this many times for one frame. */
const MAX_RENDERS = 3;

/** The command queue starts with this many bytes, and returns to it after holding much more. */
const QUEUE_LEN = 1024;
const QUEUE_KEEP = 1 << 16;

const reason = (error: unknown): string => (error instanceof Error ? error.message : String(error));

/** A view of `len` bytes at `ptr`; with a length of 0 the pointer is unspecified and not used. */
const view = ([memory, ptr, len]: [ArrayBuffer, number, number]): Uint8Array<ArrayBuffer> => (len ? new Uint8Array(memory, ptr, len) : new Uint8Array(0));

/** The core as `Engine.load` takes it: the bytes of `nxt.wasm`, or a `Response` that carries them. */
export type WasmSource = BufferSource | Response;

/** Whether `wasm` is a fetch response (or has its shape) rather than bytes. */
const isResponse = (wasm: WasmSource): wasm is Response =>
  typeof (wasm as Response)?.arrayBuffer === 'function' && !(wasm instanceof ArrayBuffer) && !ArrayBuffer.isView(wasm);

/** Compiles a module, streaming from a response served as `application/wasm`. */
async function compile(wasm: WasmSource): Promise<WebAssembly.Module> {
  if (!isResponse(wasm)) return WebAssembly.compile(wasm);
  if (wasm.ok === false) throw new Error(`HTTP ${wasm.status}`);
  const type = wasm.headers?.get?.('content-type') ?? '';
  if (typeof WebAssembly.compileStreaming === 'function' && type.startsWith('application/wasm')) {
    return WebAssembly.compileStreaming(wasm);
  }
  return WebAssembly.compile(await wasm.arrayBuffer());
}

/** Compiles `wasm` and checks that it has the shape of a core before anything in it runs. */
async function instantiateCore(wasm: WasmSource): Promise<CoreExports> {
  let module: WebAssembly.Module;
  try {
    module = await compile(wasm);
  } catch (error) {
    throw new Error(`nxaiTick: not a WebAssembly module, so not nxt.wasm (${reason(error)})`, { cause: error });
  }

  const imports = WebAssembly.Module.imports(module);
  if (imports.length > 0) {
    const names = imports.map((entry) => `${entry.module}.${entry.name}`).join(', ');
    throw new Error(`nxaiTick: not an nxaiTick core: a core needs no imports, and this module imports ${names}`);
  }

  const kinds = new Map(WebAssembly.Module.exports(module).map((entry) => [entry.name, entry.kind]));
  const missing = [
    ...(kinds.get('memory') === 'memory' ? [] : ['memory']),
    ...CORE_FUNCTIONS.filter((name) => kinds.get(name) !== 'function'),
  ];
  if (missing.length > 0) {
    throw new Error(`nxaiTick: not an nxaiTick core: it does not export ${missing.join(', ')}`);
  }

  try {
    const instance = await WebAssembly.instantiate(module, {});
    return instance.exports as unknown as CoreExports;
  } catch (error) {
    throw new Error(`nxaiTick: the core could not be started (${reason(error)})`, { cause: error });
  }
}

/** What `Engine.frame` needs from the host. */
export interface FrameHost {
  /** One surface per layer, indexed by layer number. */
  readonly surfaces: readonly Surface[];
  /** The font family of each font role. See `fontString`. */
  readonly fonts?: readonly string[];
  /**
   * The width in CSS pixels of `text` drawn on one line in font role `font` at `size` CSS
   * pixels: finite and not negative. It must not call `frame` or `free`.
   */
  measure(font: number, size: number, text: string): number;
  /** The core wants another cursor: an index into `CURSOR_NAMES`. It must not call `frame` or `free`. */
  cursor?(cursor: number): void;
  /** The core wants older bars (a NeedHistory event). It must not call `frame` or `free`. */
  needHistory?(beforeMs: number, count: number): void;
  /** The visible range changed (a RangeChanged event). It must not call `frame` or `free`. */
  rangeChanged?(fromMs: number, toMs: number, firstIndex: number, lastIndex: number): void;
  /** The core refused source `id` (a SourceError event). It must not call `frame` or `free`. */
  sourceError?(id: number, code: number, message: string): void;
  /** Any other event (see `EventSink.other`). It must not call `frame` or `free`. */
  event?: EventSink['other'];
  /** The events of each render, as the core wrote them, before they are read. For a host that forwards them. */
  eventBytes?(events: Uint8Array): void;
  /** Takes the display list in place of painting it on `surfaces`, and returns the number of messages. */
  paint?(display: Uint8Array): number;
  /** An error with no caller to throw to: of a frame that a worker ran. */
  error?(error: Error): void;
  /** A worker painted a frame, which took `ms` milliseconds there. */
  painted?(ms: number): void;
}

/** What `Engine.frame` did. */
export interface FrameResult {
  /** The number of messages in the frame that was painted. */
  ops: number;
  /** How many times the core built a frame: 1 to 3. Only the last one was painted. */
  renders: number;
  /**
   * True when the frame that was painted still has estimated text widths in it. The answers
   * are queued: call `frame` again on the next display refresh.
   */
  again: boolean;
}

/**
 * The nxaiTick core, loaded from WebAssembly.
 *
 * A command method (`resize`, `setBars`, `pointer`, …) does not call the core. It adds the
 * command to a queue in the host, and `frame` sends the queue. Nothing is validated on the
 * way in: the core checks every command when it is sent.
 */
export class Engine {
  /** The engine's handle: an opaque number, passed back to the core exactly as it arrived. */
  private handle: number;
  private freed = false;
  /** True while `frame` runs, callbacks included. */
  private busy = false;

  /**
   * The commands waiting to be sent: `queued` bytes at the start of `queue`. Every command
   * is a multiple of 8 bytes, so each starts at a multiple of 8.
   */
  private queue = new Uint8Array(QUEUE_LEN);
  private view = new DataView(this.queue.buffer);
  private queued = 0;
  /**
   * Where the latest Pointer move of each pointer is in the queue, by pointer id, for the
   * moves that the next move of that pointer may replace.
   */
  private readonly moves = new Map<number, number>();

  protected constructor(private readonly core: CoreExports) {
    this.handle = core.nxt_engine_new();
    if (this.handle === 0) throw new Error('nxaiTick: the core could not create an engine');
  }

  /**
   * Loads the core from the bytes of `nxt.wasm`, or from a response that carries them. Rejects with an `nxaiTick:` error if the
   * bytes are not a core or if the core speaks another protocol version.
   */
  static async load(wasm: WasmSource): Promise<Engine> {
    const core = await instantiateCore(wasm);
    const version = core.nxt_abi_version() >>> 0;
    if (version !== PROTOCOL_VERSION) {
      throw new Error(`nxaiTick: core speaks protocol ${version}, this host speaks ${PROTOCOL_VERSION}`);
    }
    return new Engine(core);
  }

  /** The number of bytes of commands waiting for the next `frame`. */
  get pending(): number {
    return this.queued;
  }

  // ---- Commands ----

  /** Queues a Resize: the size of the drawing area in CSS pixels, and the device pixel ratio. */
  resize(width: number, height: number, dpr: number): void {
    const at = this.reserve(RESIZE_LEN, 'Resize');
    writeResize(this.view, at, width, height, dpr);
  }

  /**
   * Queues a SetBars, which replaces the series. The bars are copied now, so the caller may
   * change them afterwards. `intervalMs` is the nominal time from one bar to the next. No
   * object is created per bar.
   */
  setBars(bars: Bars, intervalMs: number, pricePrecision: number = PRICE_PRECISION_AUTO): void {
    const count = barCount(bars);
    if (count > MAX_BARS) {
      throw new Error(`nxaiTick: ${count} bars do not fit in one SetBars, which holds at most ${MAX_BARS}`);
    }
    const at = this.reserve(setBarsLength(count), 'SetBars');
    writeSetBars(this.view, at, bars, intervalMs, pricePrecision);
  }

  /**
   * Queues an UpdateBars: newer bars for the series. The first may have the time of the
   * last bar, which it replaces; the rest are appended. Times strictly increase.
   */
  updateBars(bars: Bars): void {
    this.barsUpdate(bars, undefined, 'UpdateBars');
  }

  /**
   * Queues a PrependBars: older bars, in increasing time, all older than the series' first
   * bar. `noMore` says no older history exists; no bars with `noMore` is the answer "there
   * is no more history".
   */
  prependBars(bars: Bars, noMore: boolean): void {
    this.barsUpdate(bars, noMore, 'PrependBars');
  }

  private barsUpdate(bars: Bars, noMore: boolean | undefined, name: string): void {
    const count = barCount(bars);
    if (count > MAX_BARS) {
      throw new Error(`nxaiTick: ${count} bars do not fit in one ${name}, which holds at most ${MAX_BARS}`);
    }
    const at = this.reserve(barsUpdateLength(count), name);
    writeBarsUpdate(this.view, at, bars, noMore);
  }

  /** Queues a Tick: a trade of `size` at `price` at `timeMs`. The core builds the candle. */
  tick(timeMs: number, price: number, size: number): void {
    const at = this.reserve(TICK_LEN, 'Tick');
    writeTick(this.view, at, timeMs, price, size);
  }

  /** Queues a SetInterval: the displayed interval, a `UNIT_*` and a count. */
  setInterval(unit: number, count: number): void {
    const at = this.reserve(SET_INTERVAL_LEN, 'SetInterval');
    writeSetInterval(this.view, at, unit, count);
  }

  /** Queues a SetTimeZone. `entries` is `[from_ms, offset_seconds, …]`; empty is UTC. */
  setTimeZone(entries: ArrayLike<number>): void {
    const at = this.reserve(setTimeZoneLength(entries.length >> 1), 'SetTimeZone');
    writeSetTimeZone(this.view, at, entries);
  }

  /** Queues a SetFeedState: a `FEED_*` value. */
  setFeedState(state: number): void {
    const at = this.reserve(SET_FEED_STATE_LEN, 'SetFeedState');
    writeSetFeedState(this.view, at, state);
  }

  /** Queues a SetSymbol: what the readout shows, the price precision and the session start. */
  setSymbol(pricePrecision: number, sessionStartSeconds: number, name: string, description: string): void {
    const encoder = new TextEncoder();
    const nameBytes = encoder.encode(name);
    const descriptionBytes = encoder.encode(description);
    const at = this.reserve(setSymbolLength(nameBytes.length, descriptionBytes.length), 'SetSymbol');
    writeSetSymbol(this.view, at, pricePrecision, sessionStartSeconds, nameBytes, descriptionBytes);
  }

  /**
   * Queues a Pointer. A move replaces the move of the same pointer that is already waiting,
   * unless another kind of command was queued after it: only the latest position matters,
   * and no other command changes place.
   */
  pointer(
    kind: number,
    pointerId: number,
    x: number,
    y: number,
    buttons: number,
    modifiers: number,
    pointerType: number,
  ): void {
    const id = pointerId >>> 0;
    let at = kind === POINTER_MOVE ? this.moves.get(id) : undefined;
    if (at === undefined) {
      at = this.reserve(POINTER_LEN, 'Pointer', kind === POINTER_MOVE);
      if (kind === POINTER_MOVE) this.moves.set(id, at);
    }
    writePointer(this.view, at, kind, id, x, y, buttons, modifiers, pointerType);
  }

  /** Queues a Wheel. The deltas are CSS pixels, with the signs of a DOM `WheelEvent`. */
  wheel(x: number, y: number, dx: number, dy: number, modifiers: number): void {
    const at = this.reserve(WHEEL_LEN, 'Wheel');
    writeWheel(this.view, at, x, y, dx, dy, modifiers);
  }

  /** Queues a SetTheme: `THEME_DARK` or `THEME_LIGHT`. */
  setTheme(theme: number): void {
    const at = this.reserve(SET_THEME_LEN, 'SetTheme');
    writeSetTheme(this.view, at, theme);
  }

  /**
   * Queues any command of `len` bytes, header included: `write` writes it at `offset` in
   * `view`, every byte of it, as the writers of the protocol do. `name` names it in errors.
   */
  command(len: number, name: string, write: (view: DataView, offset: number) => void): void {
    const at = this.reserve(len, name);
    write(this.view, at);
    // An empty name keeps the one the tag has (a worker passes on commands it has no name for).
    if (name) COMMAND_NAMES[this.view.getUint16(at, true)] = name;
  }

  /** Queues a Fit: show the whole series and return the price scale to automatic. */
  fit(): void {
    const at = this.reserve(FIT_LEN, 'Fit');
    writeFit(this.view, at);
  }

  /**
   * Queues a TextMetrics: `text` in font role `font` at `size` CSS pixels is `width` CSS
   * pixels wide. `frame` answers the core's requests itself; this is for a host that runs
   * the frame procedure on its own.
   */
  textMetrics(font: number, size: number, width: number, text: string | Uint8Array): void {
    const bytes = typeof text === 'string' ? new TextEncoder().encode(text) : text;
    const at = this.reserve(textMetricsLength(bytes.length), 'TextMetrics');
    writeTextMetrics(this.view, at, font, size, width, bytes);
  }

  /**
   * Queues an Invalidate: the next frame repaints every layer. With `textChanged`, it also
   * tells the core that text metrics changed (a font finished loading), so the core forgets
   * every width it was told and asks for them again.
   */
  invalidate(textChanged = false): void {
    const at = this.reserve(INVALIDATE_LEN, 'Invalidate');
    writeInvalidate(this.view, at, textChanged ? INVALIDATE_TEXT : 0);
  }

  // ---- The C ABI, one call at a time ----

  /**
   * Copies `bytes`, whole commands, into the core's input buffer and submits them. Returns the
   * status, 0 for ok. `frame` sends the queue this way; a conformance runner calls it directly.
   */
  submit(bytes: Uint8Array): number {
    this.assertNotFreed();
    const ptr = this.core.nxt_input_reserve(this.handle, bytes.length) >>> 0;
    if (ptr === 0) throw new Error('nxaiTick: the core could not reserve an input buffer');
    // Created after the call above, which may have grown memory and detached older views.
    new Uint8Array(this.core.memory.buffer, ptr, bytes.length).set(bytes);
    return this.core.nxt_input_submit(this.handle, bytes.length) >>> 0;
  }

  /** Builds a frame (`nxt_render`) and returns the status, 0 for ok. `display` and `events` then hold it. */
  render(): number {
    this.assertNotFreed();
    return this.core.nxt_render(this.handle) >>> 0;
  }

  /** The display list of the last render: a view of the core's memory, valid until the next call into the core. */
  get display(): Uint8Array<ArrayBuffer> {
    return view(this.region(this.core.nxt_display_len, this.core.nxt_display_ptr));
  }

  /** The events of the last render, as `display` is. */
  get events(): Uint8Array<ArrayBuffer> {
    return view(this.region(this.core.nxt_events_len, this.core.nxt_events_ptr));
  }

  /** `[memory, ptr, len]` of an output buffer: the length is asked first, and `memory.buffer` read after both calls. */
  private region(len: (engine: number) => number, ptr: (engine: number) => number): [ArrayBuffer, number, number] {
    const n = len(this.handle) >>> 0;
    const at = ptr(this.handle) >>> 0;
    return [this.core.memory.buffer, at, n];
  }

  /** Takes the queued commands out of the queue: for a host that sends them to a core elsewhere. */
  protected take(): Uint8Array {
    const bytes = this.queue.slice(0, this.queued);
    this.queued = 0;
    this.moves.clear();
    return bytes;
  }

  // ---- A frame ----

  /**
   * Runs "A frame, step by step" of the specification: sends the queued commands, builds a
   * frame, reads the events, answers every MeasureText through `host.measure` and builds the
   * frame again, at most three times in all, then paints the last frame on `host.surfaces`.
   *
   * Only a frame whose render asked for a measurement is ever left unpainted, because the
   * core sends its layers again. If anything here throws, the picture on the surfaces can
   * no longer be trusted, so an Invalidate is queued and the next frame repaints every layer.
   */
  frame(host: FrameHost): FrameResult {
    this.assertNotFreed();
    if (this.busy) throw new Error('nxaiTick: frame called from inside a frame');
    this.busy = true;
    try {
      let renders = 0;
      let asked: boolean;
      do {
        this.send();
        const status = this.render();
        if (status !== 0) throw new Error(`nxaiTick: render failed (${statusName(status)})`);
        renders++;
        // Events are read after every render, also after one whose frame is not painted.
        asked = this.readEvents(host);
      } while (asked && renders < MAX_RENDERS);

      // Read after the last call into the core: any call may grow memory, and that detaches
      // the buffer read before it.
      const display = this.region(this.core.nxt_display_len, this.core.nxt_display_ptr);
      const ops = host.paint ? host.paint(view(display)) : paintDisplayList(host.surfaces, ...display, host.fonts);
      return { ops, renders, again: asked };
    } catch (error) {
      this.invalidate();
      throw error;
    } finally {
      this.busy = false;
    }
  }

  /** Releases the engine. Safe to call more than once. */
  free(): void {
    if (this.freed) return;
    if (this.busy) throw new Error('nxaiTick: engine freed from inside a frame');
    this.freed = true;
    this.core.nxt_engine_free(this.handle);
    this.handle = 0; // a freed handle can come to name another engine, so it is forgotten
    this.queued = 0;
    this.moves.clear();
  }

  private assertNotFreed(): void {
    if (this.freed) throw new Error('nxaiTick: engine used after free');
  }

  /**
   * Makes room for a command of `len` bytes at the end of the queue and returns its offset.
   * It may replace `queue` and `view`, so read `this.view` after it, never before. Unless
   * `isMove`, the moves queued so far can no longer be replaced: a later move must stay
   * after this command.
   */
  private reserve(len: number, name: string, isMove = false): number {
    this.assertNotFreed();
    if (len > MAX_INPUT_LEN) {
      throw new Error(`nxaiTick: a ${name} of ${len} bytes does not fit in an input buffer (${MAX_INPUT_LEN} bytes)`);
    }
    if (!isMove) this.moves.clear();
    const at = this.queued;
    const end = at + len;
    if (end > this.queue.length) {
      const grown = new Uint8Array(Math.max(end, 2 * this.queue.length));
      grown.set(this.queue.subarray(0, at));
      this.queue = grown;
      this.view = new DataView(grown.buffer);
    }
    this.queued = end;
    return at;
  }

  /**
   * Step 1: sends the queue. It goes in one submit, or in several when it is longer than an
   * input buffer may be; each submit holds whole commands. The queue is empty afterwards,
   * also when the core rejects it: a rejected command must not be sent again.
   */
  private send(): void {
    const total = this.queued;
    if (total === 0) return;
    const queue = this.queue;
    const view = this.view;
    this.queued = 0;
    this.moves.clear();
    if (queue.length > QUEUE_KEEP) {
      this.queue = new Uint8Array(QUEUE_LEN);
      this.view = new DataView(this.queue.buffer);
    }

    let from = 0;
    while (from < total) {
      let to = total;
      if (total - from > MAX_INPUT_LEN) {
        // As many whole commands as fit. No command is longer than the limit, so at least one.
        to = from;
        for (;;) {
          const next = to + HEADER_LEN + view.getUint32(to + 4, true);
          if (next - from > MAX_INPUT_LEN) break;
          to = next;
        }
      }
      const status = this.submit(queue.subarray(from, to));
      if (status !== 0) {
        const names = new Set<string>();
        let textChanged = false;
        for (let at = from; at < to; at += HEADER_LEN + view.getUint32(at + 4, true)) {
          const tag = view.getUint16(at, true);
          names.add(COMMAND_NAMES[tag] || 'unknown');
          if (tag === CMD_INVALIDATE && view.getUint16(at + 2, true) & INVALIDATE_TEXT) textChanged = true;
        }
        // The rest of the queue is dropped, but "text metrics changed" must not be: the
        // core would keep widths that are wrong. It goes again with the next submit.
        if (textChanged) this.invalidate(true);
        throw new Error(`nxaiTick: commands rejected (${statusName(status)}): ${[...names].join(', ')}`);
      }
      from = to;
    }
  }

  /**
   * Step 3: reads the events of the last render. Reports each Cursor, and answers each
   * MeasureText with a queued TextMetrics. Returns whether it queued one.
   */
  private readEvents(host: FrameHost): boolean {
    const events = this.region(this.core.nxt_events_len, this.core.nxt_events_ptr);
    if (host.eventBytes) host.eventBytes(view(events));
    let asked = false;
    // No call into the core is made until `readEvents` returns: the callbacks of `host` may
    // not make one, and the answers go to the queue, which is the host's own memory.
    readEvents(...events, {
      cursor: (cursor) => host.cursor?.(cursor),
      needHistory: (before, count) => host.needHistory?.(before, count),
      rangeChanged: (from, to, first, last) => host.rangeChanged?.(from, to, first, last),
      sourceError: (id, code, message) => host.sourceError?.(id, code, message),
      other: host.event,
      measureText: (font, size, text, bytes) => {
        // A TextMetrics cannot carry a size that is negative or not finite, so such a
        // request has no answer. One stray request must not cost the other commands.
        if (!(size >= 0 && size < Infinity)) return;
        const width = host.measure(font, size, text);
        if (!(typeof width === 'number' && width >= 0 && width < Infinity)) {
          throw new Error(`nxaiTick: measure returned ${width} for ${JSON.stringify(text)}, which is not a width`);
        }
        // The bytes are copied as they came, so the answer names the string the core asked for.
        this.textMetrics(font, size, width, bytes);
        asked = true;
      },
    });
    return asked;
  }
}
