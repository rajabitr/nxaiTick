// The page's side of worker mode (`createChart(el, { worker: true })`). `RemoteEngine` has the
// methods of `Engine`, so the chart and its modules use it unchanged: commands go to the same
// queue, and `frame` sends the queue to the chart's worker (chart-worker.ts) instead of to a
// core here. The worker paints on the layers the page transferred to it and sends back the
// events of each render; they are read here as the page's own frames read them.

import { Engine, type FrameHost, type FrameResult, type WasmSource } from './engine.js';
import { paint } from './painter.js';
import { readEvents } from './protocol.js';

interface Answer {
  op: 'ready' | 'frame' | 'shot' | 'error';
  events?: Uint8Array[];
  display?: Uint8Array;
  ms?: number;
  message?: string;
  fatal?: boolean;
  id?: number;
  blob?: Blob;
}

const failure = (message: string): Error => new Error(message.startsWith('nxaiTick') ? message : `nxaiTick: the chart's worker failed (${message})`);

export class RemoteEngine extends Engine {
  /** The host of the last frame: the one the worker's events are read for. */
  private host?: FrameHost;
  /** Names of command tags the worker has not been told, and the tags it has. */
  private names: [number, string][] = [];
  private readonly named = new Set<number>();
  /** A size the worker has not been told: `[width, height, devicePixelRatio]`. */
  private size?: number[];
  private readonly shots = new Map<number, [(blob: Blob) => void, (error: Error) => void]>();
  private nextShot = 1;
  /** Settles the promise of `start`. */
  private started?: [() => void, (error: Error) => void];

  private constructor(
    private readonly worker: Worker,
    /** The page paints the display lists the worker sends; the worker has no layers. */
    private readonly list: boolean,
  ) {
    // The queue is all this engine keeps here: the core is in the worker.
    super({ nxt_engine_new: () => 1, nxt_engine_free() {} } as never);
    worker.onmessage = ({ data }: MessageEvent<Answer>) => this.answer(data);
    worker.onerror = (event: ErrorEvent) => {
      event.preventDefault?.();
      this.fail(failure(event.message ?? 'error'), true);
    };
  }

  /**
   * Starts the chart's worker, sends it the core and the layers (`canvases`, whose control
   * passes to it) and resolves once the core is loaded there. With `list` the canvases stay
   * here and the page paints. With `gl` the worker paints with WebGL2 where it can.
   */
  static async start(wasm: Promise<WasmSource>, canvases: HTMLCanvasElement[], fonts: readonly string[], list = false, gl = false): Promise<RemoteEngine> {
    const source = await wasm;
    // A copy, which is transferred: the caller keeps its bytes.
    const bytes = ArrayBuffer.isView(source)
      ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength).slice()
      : new Uint8Array(source instanceof ArrayBuffer ? source.slice(0) : await (source as Response).arrayBuffer());
    const engine = new RemoteEngine(new Worker(new URL('./chart-worker.js', import.meta.url), { type: 'module' }), list);
    const layers = list ? [] : canvases.map((canvas) => canvas.transferControlToOffscreen());
    await new Promise<void>((resolve, reject) => {
      engine.started = [resolve, reject];
      engine.worker.postMessage({ op: 'init', wasm: bytes, canvases: layers, fonts: [...fonts], gl }, [bytes.buffer, ...layers]);
    });
    return engine;
  }

  override resize(width: number, height: number, dpr: number): void {
    super.resize(width, height, dpr);
    this.size = [width, height, dpr];
  }

  override command(len: number, name: string, write: (view: DataView, offset: number) => void): void {
    super.command(len, name, (view, at) => {
      write(view, at);
      const tag = view.getUint16(at, true);
      if (!this.named.has(tag)) {
        this.named.add(tag);
        this.names.push([tag, name]);
      }
    });
  }

  /** Sends the queue to the worker, which runs the frame. Its events arrive later, for `host`. */
  override frame(host: FrameHost): FrameResult {
    this.host = host;
    const bytes = this.take();
    if (bytes.length > 0 || this.size) {
      this.worker.postMessage({ op: 'frame', bytes, names: this.names.splice(0), size: this.size }, [bytes.buffer]);
      this.size = undefined;
    }
    return { ops: 0, renders: 0, again: false };
  }

  /** The layers composed in the worker, or undefined when the page holds them. */
  shot(type: string, scale: number): Promise<Blob> | undefined {
    if (this.list) return undefined;
    return new Promise((resolve, reject) => {
      const id = this.nextShot++;
      this.shots.set(id, [resolve, reject]);
      this.worker.postMessage({ op: 'shot', id, type, scale });
    });
  }

  override free(): void {
    super.free();
    this.worker.terminate();
    this.dropShots(new Error('nxaiTick: the chart was destroyed'));
  }

  private answer(data: Answer): void {
    if (data.op === 'ready') {
      this.started?.[0]();
      this.started = undefined;
    } else if (data.op === 'shot' || data.id !== undefined) {
      const shot = this.shots.get(data.id!);
      this.shots.delete(data.id!);
      if (data.blob) shot?.[0](data.blob);
      else shot?.[1](failure(data.message!));
    } else if (data.op === 'error') {
      this.fail(failure(data.message!), !!data.fatal);
    } else {
      const host = this.host;
      if (!host) return;
      try {
        let ms = data.ms!;
        for (const events of data.events!) {
          // As Engine reads them, less MeasureText, which the worker answered.
          readEvents(events.buffer as ArrayBuffer, events.byteOffset, events.length, {
            measureText() {},
            cursor: (cursor) => host.cursor?.(cursor),
            needHistory: (before, count) => host.needHistory?.(before, count),
            rangeChanged: (from, to, first, last) => host.rangeChanged?.(from, to, first, last),
            sourceError: (id, code, message) => host.sourceError?.(id, code, message),
            other: host.event,
          });
        }
        if (data.display) {
          const start = performance.now();
          paint(host.surfaces, data.display.buffer as ArrayBuffer, data.display.byteOffset, data.display.length, host.fonts);
          ms += performance.now() - start;
        }
        host.painted?.(ms);
      } catch (error) {
        this.report(error as Error);
      }
    }
  }

  /** An error of the worker: it rejects `start` while that waits; otherwise it is reported, and a fatal one fails the screenshots asked for. */
  private fail(error: Error, fatal: boolean): void {
    if (this.started) {
      this.started[1](error);
      this.started = undefined;
      return;
    }
    this.report(error);
    if (fatal) this.dropShots(error);
  }

  private dropShots(error: Error): void {
    for (const [, reject] of this.shots.values()) reject(error);
    this.shots.clear();
  }

  private report(error: Error): void {
    if (this.host?.error) this.host.error(error);
    else console.error(error);
  }
}
