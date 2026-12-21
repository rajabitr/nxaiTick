// The chart's Web Worker, for `createChart(el, { worker: true })`: the core, the frame
// procedure and the painter off the page's thread. The page queues commands as it always does
// and sends them with each frame (see worker-host.ts); here they go to the core, text is
// measured on an OffscreenCanvas, the frame is painted on the layers the page transferred, and
// the events of every render go back to the page, which reads them as its own frames do.
//
// Without layers (`init` with no canvases) the display list goes back instead of being painted.
// `submit` and `render` run the C ABI one call at a time: the conformance suite uses them.

import { Engine } from './engine.js';
import { fontString, setFont, type Surface } from './painter.js';
import { HEADER_LEN } from './protocol.js';

/** A message from the page. */
export interface WorkerRequest {
  op: 'init' | 'frame' | 'shot' | 'submit' | 'render' | 'free';
  /** init: the bytes of nxt.wasm. */
  wasm?: Uint8Array<ArrayBuffer>;
  /** init: the layers, in layer order. None: the display list goes back to the page. */
  canvases?: OffscreenCanvas[];
  /** init: the font family of each font role. */
  fonts?: string[];
  /** init: paint with WebGL2 on the first canvas, where it can. */
  gl?: boolean;
  /** frame, submit: commands, whole. */
  bytes?: Uint8Array;
  /** frame: the names of command tags not seen before, for error messages. */
  names?: [number, string][];
  /** frame: a new size, `[width, height, devicePixelRatio]` in CSS pixels. */
  size?: number[];
  /** shot: an id for the answer, the image type and the pixels per CSS pixel. */
  id?: number;
  type?: string;
  scale?: number;
}

/** What a worker needs of its global scope. In a Node worker thread a bootstrap provides it. */
export interface WorkerScope {
  onmessage: ((event: { data: WorkerRequest }) => void) | null;
  postMessage(message: unknown, transfer?: Transferable[]): void;
}

/** Text widths kept before the cache starts again. */
const MAX_WIDTHS = 8192;

/** Serves the page's requests on `scope`, one at a time, in order. */
export function serve(scope: WorkerScope): void {
  let engine: Engine | undefined;
  let canvases: OffscreenCanvas[] = [];
  let surfaces: OffscreenCanvasRenderingContext2D[] = [];
  let fonts: string[] = [];
  let measurer: OffscreenCanvasRenderingContext2D | undefined;
  let gl: import('./webgl.js').GlPainter | undefined;
  const widths = new Map<string, number>();
  /** The size of the chart in CSS pixels and the device pixel ratio. */
  let size = [0, 0, 1];
  /** Names of command tags, from the page. */
  const names = new Map<number, string>();
  /** A frame asked for by a frame that still had estimated text widths. */
  let again: unknown;
  /** Every request waits for the one before it: an init loads asynchronously. */
  let queue: Promise<unknown> = Promise.resolve();

  const post = (message: Record<string, unknown>, transfer: Transferable[] = []): void => scope.postMessage(message, transfer);
  const fail = (error: unknown, extra: Record<string, unknown> = {}): void =>
    post({ op: 'error', message: error instanceof Error ? error.message : String(error), ...extra });

  const measure = (font: number, px: number, text: string): number => {
    const key = `${fontString(fonts, font, px)}\n${text}`;
    let width = widths.get(key);
    if (width === undefined) {
      if (widths.size >= MAX_WIDTHS) widths.clear();
      measurer ??= (surfaces[0] ?? new OffscreenCanvas(1, 1).getContext('2d'))!;
      setFont(measurer as unknown as Surface, fonts, font, px);
      width = measurer.measureText(text).width;
      widths.set(key, width);
    }
    return width;
  };

  /** Runs one frame and sends its events (and, without layers, its display list) to the page. */
  const frame = (): void => {
    if (!engine) return;
    const events: Uint8Array[] = [];
    let display: Uint8Array | undefined;
    const start = performance.now();
    let result;
    try {
      result = engine.frame({
        surfaces: surfaces as unknown as Surface[],
        fonts,
        measure,
        eventBytes: (bytes) => {
          if (bytes.length > 0) events.push(bytes.slice());
        },
        ...(canvases.length > 0
          ? gl && { paint: (bytes: Uint8Array) => gl!.paint(bytes.buffer as ArrayBuffer, bytes.byteOffset, bytes.length, fonts) }
          : {
              paint: (bytes: Uint8Array) => {
                display = bytes.slice();
                return 0;
              },
            }),
      });
    } catch (error) {
      return fail(error);
    }
    const transfer = events.map((bytes) => bytes.buffer as ArrayBuffer);
    if (display) transfer.push(display.buffer as ArrayBuffer);
    post({ op: 'frame', events, display, ms: performance.now() - start }, transfer);
    // As on the page: the widths are queued, and the next frame comes at the next refresh.
    if (result.again && again === undefined) {
      const later = (globalThis as { requestAnimationFrame?: (callback: () => void) => unknown }).requestAnimationFrame ?? ((callback: () => void) => setTimeout(callback, 16));
      again = later(() => {
        again = undefined;
        queue = queue.then(frame);
      });
    }
  };

  /** Queues the page's commands on the engine, one by one, so that a refused one is named. */
  const enqueue = (bytes: Uint8Array): void => {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    for (let at = 0; at < bytes.length; ) {
      const from = at;
      const len = HEADER_LEN + view.getUint32(at + 4, true);
      engine!.command(len, names.get(view.getUint16(at, true)) ?? '', (target, offset) =>
        new Uint8Array(target.buffer, target.byteOffset + offset, len).set(bytes.subarray(from, from + len)),
      );
      at += len;
    }
  };

  /** Sizes the layers for `next`. A layer that was sized lost its picture, so every layer is painted again. */
  const resize = (next: number[]): void => {
    size = next;
    const [width, height, dpr] = next;
    const pixelWidth = Math.round(width * dpr);
    const pixelHeight = Math.round(height * dpr);
    let lost = false;
    for (const canvas of canvases) {
      if (canvas.width !== pixelWidth) {
        canvas.width = pixelWidth;
        lost = true;
      }
      if (canvas.height !== pixelHeight) {
        canvas.height = pixelHeight;
        lost = true;
      }
    }
    for (const ctx of surfaces) ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (gl?.size(pixelWidth, pixelHeight, dpr) || lost) engine!.invalidate();
  };

  /** All layers, composed, at `scale` pixels per CSS pixel. */
  const shot = async (id: number, type: string, scale: number): Promise<void> => {
    const out = new OffscreenCanvas(Math.max(1, Math.round(size[0] * scale)), Math.max(1, Math.round(size[1] * scale)));
    const ctx = out.getContext('2d')!;
    for (const canvas of canvases) ctx.drawImage(canvas, 0, 0, out.width, out.height);
    post({ op: 'shot', id, blob: await out.convertToBlob({ type }) });
  };

  const handle = async (data: WorkerRequest): Promise<void> => {
    switch (data.op) {
      case 'init':
        try {
          const loaded = await Engine.load(data.wasm!);
          engine?.free();
          engine = loaded;
        } catch (error) {
          return fail(error, { fatal: true });
        }
        canvases = data.canvases ?? [];
        // With WebGL2 the first canvas holds every layer and the others stay empty; the
        // context is restored after a loss, and the layers are painted again.
        gl = data.gl && canvases[0] ? await import('./webgl.js').then((m) => m.GlPainter.create(canvases[0], undefined, () => (engine?.invalidate(), (queue = queue.then(frame)))), () => undefined) : undefined;
        if (gl) for (const canvas of canvases.splice(1)) canvas.width = canvas.height = 1;
        surfaces = gl ? [] : canvases.map((canvas) => canvas.getContext('2d')!);
        measurer = undefined;
        fonts = data.fonts ?? [];
        widths.clear();
        return post({ op: 'ready' });
      case 'frame':
        if (!engine) return;
        for (const [tag, name] of data.names ?? []) names.set(tag, name);
        try {
          enqueue(data.bytes!);
          if (data.size) resize(data.size);
        } catch (error) {
          return fail(error);
        }
        return frame();
      case 'shot':
        return shot(data.id!, data.type!, data.scale!).catch((error) => fail(error, { id: data.id }));
      case 'submit':
        try {
          return post({ op: 'submit', status: engine!.submit(data.bytes!) });
        } catch (error) {
          return fail(error);
        }
      case 'render':
        try {
          const status = engine!.render();
          const display = engine!.display.slice();
          const events = engine!.events.slice();
          return post({ op: 'render', status, display, events }, [display.buffer, events.buffer]);
        } catch (error) {
          return fail(error);
        }
      case 'free':
        engine?.free();
        engine = undefined;
    }
  };

  scope.onmessage = ({ data }) => {
    queue = queue.then(() => handle(data));
  };
}

// In a Web Worker this module serves at once. Imported anywhere else (a test, a bootstrap for a
// Node worker thread), `serve` is called with a scope.
if (typeof (globalThis as { WorkerGlobalScope?: unknown }).WorkerGlobalScope === 'function') {
  serve(globalThis as unknown as WorkerScope);
}
