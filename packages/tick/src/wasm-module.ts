// The loader of the two side modules, the pattern detector (`nxt-detect.wasm`, prefix `nxd_`)
// and the simulator (`nxt-sim.wasm`, prefix `nxs_`). Both have the chart core's shape: engines
// named by handles, an input buffer the host fills and submits, an events buffer it reads.
// See docs/reference/detect-protocol.md and docs/reference/sim-protocol.md.

/** A side module as a chart or a simulator takes it: its bytes, a `Response`, a compiled module, a URL, or a promise of one. */
export type ModuleSource = BufferSource | Response | WebAssembly.Module | string | URL;

/** The functions of a side module, without their prefix. `step` is the simulator's only. */
export interface SideExports {
  memory: WebAssembly.Memory;
  abi_version(): number;
  engine_new(): number;
  engine_free(engine: number): void;
  input_reserve(engine: number, len: number): number;
  input_submit(engine: number, len: number): number;
  step?(engine: number, maxBars: number): number;
  events_len(engine: number): number;
  events_ptr(engine: number): number;
}

const NAMES = ['abi_version', 'engine_new', 'engine_free', 'input_reserve', 'input_submit', 'events_len', 'events_ptr'];

/** Compiles a side module from any of its sources. */
export async function compileSide(given: ModuleSource | Promise<ModuleSource>, what: string): Promise<WebAssembly.Module> {
  let source = await given;
  if (source instanceof WebAssembly.Module) return source;
  if (typeof source === 'string' || source instanceof URL) {
    if (typeof fetch !== 'function') throw new Error(`nxaiTick: cannot fetch ${source}: there is no fetch`);
    const response = await fetch(source);
    if (!response.ok) throw new Error(`nxaiTick: could not load ${what} from ${source} (HTTP ${response.status})`);
    source = response;
  }
  try {
    const bytes = (ArrayBuffer.isView(source) || source instanceof ArrayBuffer ? source : await (source as Response).arrayBuffer()) as BufferSource;
    return await WebAssembly.compile(bytes);
  } catch (error) {
    throw new Error(`nxaiTick: ${what} is not a WebAssembly module (${error instanceof Error ? error.message : error})`);
  }
}

/** Compiles a side module and checks its shape: no imports, the memory and the functions with `prefix`, ABI version 0. */
export async function loadSide(given: ModuleSource | Promise<ModuleSource>, prefix: 'nxd' | 'nxs', what: string): Promise<SideExports> {
  const module = await compileSide(given, what);
  const kinds = new Map(WebAssembly.Module.exports(module).map((entry) => [entry.name, entry.kind]));
  const names = prefix === 'nxs' ? [...NAMES, 'step'] : NAMES;
  const missing = names.filter((name) => kinds.get(`${prefix}_${name}`) !== 'function');
  if (WebAssembly.Module.imports(module).length > 0 || kinds.get('memory') !== 'memory' || missing.length > 0) {
    throw new Error(`nxaiTick: not ${what}: it needs no imports and exports memory and ${names.map((n) => `${prefix}_${n}`).join(', ')}`);
  }
  const instance = await WebAssembly.instantiate(module, {});
  const raw = instance.exports as Record<string, unknown>;
  const exports = { memory: raw.memory } as Record<string, unknown>;
  for (const name of names) exports[name] = raw[`${prefix}_${name}`];
  const side = exports as unknown as SideExports;
  if (side.abi_version() !== 0) throw new Error(`nxaiTick: ${what} has ABI version ${side.abi_version()}; this host knows version 0`);
  return side;
}

const STATUS = ['ok', 'truncated', 'unknown tag', 'bad payload', 'bad engine', 'too large'];

/** One engine of a side module. */
export class SideEngine {
  readonly handle: number;

  constructor(
    private readonly side: SideExports,
    private readonly what: string,
  ) {
    this.handle = side.engine_new();
    if (this.handle === 0) throw new Error(`nxaiTick: ${what} could not make an engine`);
  }

  /** Copies `bytes` into the input buffer and submits them. Throws on a status other than ok. */
  submit(bytes: Uint8Array): void {
    if (bytes.length === 0) return;
    const ptr = this.side.input_reserve(this.handle, bytes.length) >>> 0;
    if (ptr === 0) throw new Error(`nxaiTick: ${this.what} has no room for ${bytes.length} bytes`);
    new Uint8Array(this.side.memory.buffer, ptr, bytes.length).set(bytes);
    this.check(this.side.input_submit(this.handle, bytes.length), 'refused the commands');
  }

  /** The simulator's step: runs a backtest for at most `maxBars` bars (0, to its end or its next call) and closes the events. */
  step(maxBars: number): void {
    this.check(this.side.step!(this.handle, maxBars), 'could not step');
  }

  /** A copy of the events buffer. */
  events(): Uint8Array {
    const len = this.side.events_len(this.handle) >>> 0;
    if (len === 0) return new Uint8Array(0);
    const ptr = this.side.events_ptr(this.handle) >>> 0;
    return new Uint8Array(this.side.memory.buffer, ptr, len).slice();
  }

  free(): void {
    this.side.engine_free(this.handle);
  }

  private check(status: number, doing: string): void {
    if (status !== 0) throw new Error(`nxaiTick: ${this.what} ${doing} (${STATUS[status] ?? `status ${status}`})`);
  }
}

/** The engines of one simulator instance, by handle: what a worker runs, or the page when there is no worker. */
export class SimCore {
  private readonly engines = new Map<number, SideEngine>();

  constructor(private readonly side: SideExports) {}

  open(): number {
    const engine = new SideEngine(this.side, 'nxt-sim.wasm');
    this.engines.set(engine.handle, engine);
    return engine.handle;
  }

  /** Submits `bytes` to engine `handle`, steps at most `maxBars` bars (0: to the end or the next call), and returns the events. */
  run(handle: number, bytes: Uint8Array, maxBars: number): Uint8Array {
    const engine = this.engines.get(handle);
    if (!engine) throw new Error(`nxaiTick: simulator engine ${handle} is gone`);
    engine.submit(bytes);
    engine.step(maxBars);
    return engine.events();
  }

  close(handle: number): void {
    this.engines.get(handle)?.free();
    this.engines.delete(handle);
  }
}
