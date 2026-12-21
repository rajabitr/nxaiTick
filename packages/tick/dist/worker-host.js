import { Engine } from './engine.js';
import { paint } from './painter.js';
import { readEvents } from './protocol.js';
const failure = (message) => new Error(message.startsWith('nxaiTick') ? message : `nxaiTick: the chart's worker failed (${message})`);
export class RemoteEngine extends Engine {
    worker;
    list;
    host;
    names = [];
    named = new Set();
    size;
    shots = new Map();
    nextShot = 1;
    started;
    constructor(worker, list) {
        super({ nxt_engine_new: () => 1, nxt_engine_free() { } });
        this.worker = worker;
        this.list = list;
        worker.onmessage = ({ data }) => this.answer(data);
        worker.onerror = (event) => {
            event.preventDefault?.();
            this.fail(failure(event.message ?? 'error'), true);
        };
    }
    static async start(wasm, canvases, fonts, list = false, gl = false) {
        const source = await wasm;
        const bytes = ArrayBuffer.isView(source)
            ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength).slice()
            : new Uint8Array(source instanceof ArrayBuffer ? source.slice(0) : await source.arrayBuffer());
        const engine = new RemoteEngine(new Worker(new URL('./chart-worker.js', import.meta.url), { type: 'module' }), list);
        const layers = list ? [] : canvases.map((canvas) => canvas.transferControlToOffscreen());
        await new Promise((resolve, reject) => {
            engine.started = [resolve, reject];
            engine.worker.postMessage({ op: 'init', wasm: bytes, canvases: layers, fonts: [...fonts], gl }, [bytes.buffer, ...layers]);
        });
        return engine;
    }
    resize(width, height, dpr) {
        super.resize(width, height, dpr);
        this.size = [width, height, dpr];
    }
    command(len, name, write) {
        super.command(len, name, (view, at) => {
            write(view, at);
            const tag = view.getUint16(at, true);
            if (!this.named.has(tag)) {
                this.named.add(tag);
                this.names.push([tag, name]);
            }
        });
    }
    frame(host) {
        this.host = host;
        const bytes = this.take();
        if (bytes.length > 0 || this.size) {
            this.worker.postMessage({ op: 'frame', bytes, names: this.names.splice(0), size: this.size }, [bytes.buffer]);
            this.size = undefined;
        }
        return { ops: 0, renders: 0, again: false };
    }
    shot(type, scale) {
        if (this.list)
            return undefined;
        return new Promise((resolve, reject) => {
            const id = this.nextShot++;
            this.shots.set(id, [resolve, reject]);
            this.worker.postMessage({ op: 'shot', id, type, scale });
        });
    }
    free() {
        super.free();
        this.worker.terminate();
        this.dropShots(new Error('nxaiTick: the chart was destroyed'));
    }
    answer(data) {
        if (data.op === 'ready') {
            this.started?.[0]();
            this.started = undefined;
        }
        else if (data.op === 'shot' || data.id !== undefined) {
            const shot = this.shots.get(data.id);
            this.shots.delete(data.id);
            if (data.blob)
                shot?.[0](data.blob);
            else
                shot?.[1](failure(data.message));
        }
        else if (data.op === 'error') {
            this.fail(failure(data.message), !!data.fatal);
        }
        else {
            const host = this.host;
            if (!host)
                return;
            try {
                let ms = data.ms;
                for (const events of data.events) {
                    readEvents(events.buffer, events.byteOffset, events.length, {
                        measureText() { },
                        cursor: (cursor) => host.cursor?.(cursor),
                        needHistory: (before, count) => host.needHistory?.(before, count),
                        rangeChanged: (from, to, first, last) => host.rangeChanged?.(from, to, first, last),
                        sourceError: (id, code, message) => host.sourceError?.(id, code, message),
                        other: host.event,
                    });
                }
                if (data.display) {
                    const start = performance.now();
                    paint(host.surfaces, data.display.buffer, data.display.byteOffset, data.display.length, host.fonts);
                    ms += performance.now() - start;
                }
                host.painted?.(ms);
            }
            catch (error) {
                this.report(error);
            }
        }
    }
    fail(error, fatal) {
        if (this.started) {
            this.started[1](error);
            this.started = undefined;
            return;
        }
        this.report(error);
        if (fatal)
            this.dropShots(error);
    }
    dropShots(error) {
        for (const [, reject] of this.shots.values())
            reject(error);
        this.shots.clear();
    }
    report(error) {
        if (this.host?.error)
            this.host.error(error);
        else
            console.error(error);
    }
}
