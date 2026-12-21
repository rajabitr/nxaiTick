import { paint as paintDisplayList } from './painter.js';
import { CMD_INVALIDATE, FIT_LEN, HEADER_LEN, INVALIDATE_LEN, INVALIDATE_TEXT, MAX_BARS, MAX_INPUT_LEN, POINTER_LEN, POINTER_MOVE, PRICE_PRECISION_AUTO, PROTOCOL_VERSION, RESIZE_LEN, SET_FEED_STATE_LEN, SET_INTERVAL_LEN, SET_THEME_LEN, TICK_LEN, WHEEL_LEN, barCount, barsUpdateLength, setSymbolLength, setTimeZoneLength, writeBarsUpdate, writeSetFeedState, writeSetInterval, writeSetSymbol, writeSetTimeZone, writeTick, readEvents, setBarsLength, statusName, textMetricsLength, writeFit, writeInvalidate, writePointer, writeResize, writeSetBars, writeSetTheme, writeTextMetrics, writeWheel, } from './protocol.js';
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
];
const COMMAND_NAMES = ',Resize,SetBars,UpdateBars,Pointer,Wheel,SetTheme,Fit,TextMetrics,Invalidate,PrependBars,Tick,SetInterval,SetTimeZone,SetFeedState,SetSymbol'.split(',');
const MAX_RENDERS = 3;
const QUEUE_LEN = 1024;
const QUEUE_KEEP = 1 << 16;
const reason = (error) => (error instanceof Error ? error.message : String(error));
const view = ([memory, ptr, len]) => (len ? new Uint8Array(memory, ptr, len) : new Uint8Array(0));
const isResponse = (wasm) => typeof wasm?.arrayBuffer === 'function' && !(wasm instanceof ArrayBuffer) && !ArrayBuffer.isView(wasm);
async function compile(wasm) {
    if (!isResponse(wasm))
        return WebAssembly.compile(wasm);
    if (wasm.ok === false)
        throw new Error(`HTTP ${wasm.status}`);
    const type = wasm.headers?.get?.('content-type') ?? '';
    if (typeof WebAssembly.compileStreaming === 'function' && type.startsWith('application/wasm')) {
        return WebAssembly.compileStreaming(wasm);
    }
    return WebAssembly.compile(await wasm.arrayBuffer());
}
async function instantiateCore(wasm) {
    let module;
    try {
        module = await compile(wasm);
    }
    catch (error) {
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
        return instance.exports;
    }
    catch (error) {
        throw new Error(`nxaiTick: the core could not be started (${reason(error)})`, { cause: error });
    }
}
export class Engine {
    core;
    handle;
    freed = false;
    busy = false;
    queue = new Uint8Array(QUEUE_LEN);
    view = new DataView(this.queue.buffer);
    queued = 0;
    moves = new Map();
    constructor(core) {
        this.core = core;
        this.handle = core.nxt_engine_new();
        if (this.handle === 0)
            throw new Error('nxaiTick: the core could not create an engine');
    }
    static async load(wasm) {
        const core = await instantiateCore(wasm);
        const version = core.nxt_abi_version() >>> 0;
        if (version !== PROTOCOL_VERSION) {
            throw new Error(`nxaiTick: core speaks protocol ${version}, this host speaks ${PROTOCOL_VERSION}`);
        }
        return new Engine(core);
    }
    get pending() {
        return this.queued;
    }
    resize(width, height, dpr) {
        const at = this.reserve(RESIZE_LEN, 'Resize');
        writeResize(this.view, at, width, height, dpr);
    }
    setBars(bars, intervalMs, pricePrecision = PRICE_PRECISION_AUTO) {
        const count = barCount(bars);
        if (count > MAX_BARS) {
            throw new Error(`nxaiTick: ${count} bars do not fit in one SetBars, which holds at most ${MAX_BARS}`);
        }
        const at = this.reserve(setBarsLength(count), 'SetBars');
        writeSetBars(this.view, at, bars, intervalMs, pricePrecision);
    }
    updateBars(bars) {
        this.barsUpdate(bars, undefined, 'UpdateBars');
    }
    prependBars(bars, noMore) {
        this.barsUpdate(bars, noMore, 'PrependBars');
    }
    barsUpdate(bars, noMore, name) {
        const count = barCount(bars);
        if (count > MAX_BARS) {
            throw new Error(`nxaiTick: ${count} bars do not fit in one ${name}, which holds at most ${MAX_BARS}`);
        }
        const at = this.reserve(barsUpdateLength(count), name);
        writeBarsUpdate(this.view, at, bars, noMore);
    }
    tick(timeMs, price, size) {
        const at = this.reserve(TICK_LEN, 'Tick');
        writeTick(this.view, at, timeMs, price, size);
    }
    setInterval(unit, count) {
        const at = this.reserve(SET_INTERVAL_LEN, 'SetInterval');
        writeSetInterval(this.view, at, unit, count);
    }
    setTimeZone(entries) {
        const at = this.reserve(setTimeZoneLength(entries.length >> 1), 'SetTimeZone');
        writeSetTimeZone(this.view, at, entries);
    }
    setFeedState(state) {
        const at = this.reserve(SET_FEED_STATE_LEN, 'SetFeedState');
        writeSetFeedState(this.view, at, state);
    }
    setSymbol(pricePrecision, sessionStartSeconds, name, description) {
        const encoder = new TextEncoder();
        const nameBytes = encoder.encode(name);
        const descriptionBytes = encoder.encode(description);
        const at = this.reserve(setSymbolLength(nameBytes.length, descriptionBytes.length), 'SetSymbol');
        writeSetSymbol(this.view, at, pricePrecision, sessionStartSeconds, nameBytes, descriptionBytes);
    }
    pointer(kind, pointerId, x, y, buttons, modifiers, pointerType) {
        const id = pointerId >>> 0;
        let at = kind === POINTER_MOVE ? this.moves.get(id) : undefined;
        if (at === undefined) {
            at = this.reserve(POINTER_LEN, 'Pointer', kind === POINTER_MOVE);
            if (kind === POINTER_MOVE)
                this.moves.set(id, at);
        }
        writePointer(this.view, at, kind, id, x, y, buttons, modifiers, pointerType);
    }
    wheel(x, y, dx, dy, modifiers) {
        const at = this.reserve(WHEEL_LEN, 'Wheel');
        writeWheel(this.view, at, x, y, dx, dy, modifiers);
    }
    setTheme(theme) {
        const at = this.reserve(SET_THEME_LEN, 'SetTheme');
        writeSetTheme(this.view, at, theme);
    }
    command(len, name, write) {
        const at = this.reserve(len, name);
        write(this.view, at);
        if (name)
            COMMAND_NAMES[this.view.getUint16(at, true)] = name;
    }
    fit() {
        const at = this.reserve(FIT_LEN, 'Fit');
        writeFit(this.view, at);
    }
    textMetrics(font, size, width, text) {
        const bytes = typeof text === 'string' ? new TextEncoder().encode(text) : text;
        const at = this.reserve(textMetricsLength(bytes.length), 'TextMetrics');
        writeTextMetrics(this.view, at, font, size, width, bytes);
    }
    invalidate(textChanged = false) {
        const at = this.reserve(INVALIDATE_LEN, 'Invalidate');
        writeInvalidate(this.view, at, textChanged ? INVALIDATE_TEXT : 0);
    }
    submit(bytes) {
        this.assertNotFreed();
        const ptr = this.core.nxt_input_reserve(this.handle, bytes.length) >>> 0;
        if (ptr === 0)
            throw new Error('nxaiTick: the core could not reserve an input buffer');
        new Uint8Array(this.core.memory.buffer, ptr, bytes.length).set(bytes);
        return this.core.nxt_input_submit(this.handle, bytes.length) >>> 0;
    }
    render() {
        this.assertNotFreed();
        return this.core.nxt_render(this.handle) >>> 0;
    }
    get display() {
        return view(this.region(this.core.nxt_display_len, this.core.nxt_display_ptr));
    }
    get events() {
        return view(this.region(this.core.nxt_events_len, this.core.nxt_events_ptr));
    }
    region(len, ptr) {
        const n = len(this.handle) >>> 0;
        const at = ptr(this.handle) >>> 0;
        return [this.core.memory.buffer, at, n];
    }
    take() {
        const bytes = this.queue.slice(0, this.queued);
        this.queued = 0;
        this.moves.clear();
        return bytes;
    }
    frame(host) {
        this.assertNotFreed();
        if (this.busy)
            throw new Error('nxaiTick: frame called from inside a frame');
        this.busy = true;
        try {
            let renders = 0;
            let asked;
            do {
                this.send();
                const status = this.render();
                if (status !== 0)
                    throw new Error(`nxaiTick: render failed (${statusName(status)})`);
                renders++;
                asked = this.readEvents(host);
            } while (asked && renders < MAX_RENDERS);
            const display = this.region(this.core.nxt_display_len, this.core.nxt_display_ptr);
            const ops = host.paint ? host.paint(view(display)) : paintDisplayList(host.surfaces, ...display, host.fonts);
            return { ops, renders, again: asked };
        }
        catch (error) {
            this.invalidate();
            throw error;
        }
        finally {
            this.busy = false;
        }
    }
    free() {
        if (this.freed)
            return;
        if (this.busy)
            throw new Error('nxaiTick: engine freed from inside a frame');
        this.freed = true;
        this.core.nxt_engine_free(this.handle);
        this.handle = 0;
        this.queued = 0;
        this.moves.clear();
    }
    assertNotFreed() {
        if (this.freed)
            throw new Error('nxaiTick: engine used after free');
    }
    reserve(len, name, isMove = false) {
        this.assertNotFreed();
        if (len > MAX_INPUT_LEN) {
            throw new Error(`nxaiTick: a ${name} of ${len} bytes does not fit in an input buffer (${MAX_INPUT_LEN} bytes)`);
        }
        if (!isMove)
            this.moves.clear();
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
    send() {
        const total = this.queued;
        if (total === 0)
            return;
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
                to = from;
                for (;;) {
                    const next = to + HEADER_LEN + view.getUint32(to + 4, true);
                    if (next - from > MAX_INPUT_LEN)
                        break;
                    to = next;
                }
            }
            const status = this.submit(queue.subarray(from, to));
            if (status !== 0) {
                const names = new Set();
                let textChanged = false;
                for (let at = from; at < to; at += HEADER_LEN + view.getUint32(at + 4, true)) {
                    const tag = view.getUint16(at, true);
                    names.add(COMMAND_NAMES[tag] || 'unknown');
                    if (tag === CMD_INVALIDATE && view.getUint16(at + 2, true) & INVALIDATE_TEXT)
                        textChanged = true;
                }
                if (textChanged)
                    this.invalidate(true);
                throw new Error(`nxaiTick: commands rejected (${statusName(status)}): ${[...names].join(', ')}`);
            }
            from = to;
        }
    }
    readEvents(host) {
        const events = this.region(this.core.nxt_events_len, this.core.nxt_events_ptr);
        if (host.eventBytes)
            host.eventBytes(view(events));
        let asked = false;
        readEvents(...events, {
            cursor: (cursor) => host.cursor?.(cursor),
            needHistory: (before, count) => host.needHistory?.(before, count),
            rangeChanged: (from, to, first, last) => host.rangeChanged?.(from, to, first, last),
            sourceError: (id, code, message) => host.sourceError?.(id, code, message),
            other: host.event,
            measureText: (font, size, text, bytes) => {
                if (!(size >= 0 && size < Infinity))
                    return;
                const width = host.measure(font, size, text);
                if (!(typeof width === 'number' && width >= 0 && width < Infinity)) {
                    throw new Error(`nxaiTick: measure returned ${width} for ${JSON.stringify(text)}, which is not a width`);
                }
                this.textMetrics(font, size, width, bytes);
                asked = true;
            },
        });
        return asked;
    }
}
