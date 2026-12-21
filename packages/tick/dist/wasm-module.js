const NAMES = ['abi_version', 'engine_new', 'engine_free', 'input_reserve', 'input_submit', 'events_len', 'events_ptr'];
export async function compileSide(given, what) {
    let source = await given;
    if (source instanceof WebAssembly.Module)
        return source;
    if (typeof source === 'string' || source instanceof URL) {
        if (typeof fetch !== 'function')
            throw new Error(`nxaiTick: cannot fetch ${source}: there is no fetch`);
        const response = await fetch(source);
        if (!response.ok)
            throw new Error(`nxaiTick: could not load ${what} from ${source} (HTTP ${response.status})`);
        source = response;
    }
    try {
        const bytes = (ArrayBuffer.isView(source) || source instanceof ArrayBuffer ? source : await source.arrayBuffer());
        return await WebAssembly.compile(bytes);
    }
    catch (error) {
        throw new Error(`nxaiTick: ${what} is not a WebAssembly module (${error instanceof Error ? error.message : error})`);
    }
}
export async function loadSide(given, prefix, what) {
    const module = await compileSide(given, what);
    const kinds = new Map(WebAssembly.Module.exports(module).map((entry) => [entry.name, entry.kind]));
    const names = prefix === 'nxs' ? [...NAMES, 'step'] : NAMES;
    const missing = names.filter((name) => kinds.get(`${prefix}_${name}`) !== 'function');
    if (WebAssembly.Module.imports(module).length > 0 || kinds.get('memory') !== 'memory' || missing.length > 0) {
        throw new Error(`nxaiTick: not ${what}: it needs no imports and exports memory and ${names.map((n) => `${prefix}_${n}`).join(', ')}`);
    }
    const instance = await WebAssembly.instantiate(module, {});
    const raw = instance.exports;
    const exports = { memory: raw.memory };
    for (const name of names)
        exports[name] = raw[`${prefix}_${name}`];
    const side = exports;
    if (side.abi_version() !== 0)
        throw new Error(`nxaiTick: ${what} has ABI version ${side.abi_version()}; this host knows version 0`);
    return side;
}
const STATUS = ['ok', 'truncated', 'unknown tag', 'bad payload', 'bad engine', 'too large'];
export class SideEngine {
    side;
    what;
    handle;
    constructor(side, what) {
        this.side = side;
        this.what = what;
        this.handle = side.engine_new();
        if (this.handle === 0)
            throw new Error(`nxaiTick: ${what} could not make an engine`);
    }
    submit(bytes) {
        if (bytes.length === 0)
            return;
        const ptr = this.side.input_reserve(this.handle, bytes.length) >>> 0;
        if (ptr === 0)
            throw new Error(`nxaiTick: ${this.what} has no room for ${bytes.length} bytes`);
        new Uint8Array(this.side.memory.buffer, ptr, bytes.length).set(bytes);
        this.check(this.side.input_submit(this.handle, bytes.length), 'refused the commands');
    }
    step(maxBars) {
        this.check(this.side.step(this.handle, maxBars), 'could not step');
    }
    events() {
        const len = this.side.events_len(this.handle) >>> 0;
        if (len === 0)
            return new Uint8Array(0);
        const ptr = this.side.events_ptr(this.handle) >>> 0;
        return new Uint8Array(this.side.memory.buffer, ptr, len).slice();
    }
    free() {
        this.side.engine_free(this.handle);
    }
    check(status, doing) {
        if (status !== 0)
            throw new Error(`nxaiTick: ${this.what} ${doing} (${STATUS[status] ?? `status ${status}`})`);
    }
}
export class SimCore {
    side;
    engines = new Map();
    constructor(side) {
        this.side = side;
    }
    open() {
        const engine = new SideEngine(this.side, 'nxt-sim.wasm');
        this.engines.set(engine.handle, engine);
        return engine.handle;
    }
    run(handle, bytes, maxBars) {
        const engine = this.engines.get(handle);
        if (!engine)
            throw new Error(`nxaiTick: simulator engine ${handle} is gone`);
        engine.submit(bytes);
        engine.step(maxBars);
        return engine.events();
    }
    close(handle) {
        this.engines.get(handle)?.free();
        this.engines.delete(handle);
    }
}
