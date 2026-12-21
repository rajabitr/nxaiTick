import { Engine } from './engine.js';
import { fontString, setFont } from './painter.js';
import { HEADER_LEN } from './protocol.js';
const MAX_WIDTHS = 8192;
export function serve(scope) {
    let engine;
    let canvases = [];
    let surfaces = [];
    let fonts = [];
    let measurer;
    let gl;
    const widths = new Map();
    let size = [0, 0, 1];
    const names = new Map();
    let again;
    let queue = Promise.resolve();
    const post = (message, transfer = []) => scope.postMessage(message, transfer);
    const fail = (error, extra = {}) => post({ op: 'error', message: error instanceof Error ? error.message : String(error), ...extra });
    const measure = (font, px, text) => {
        const key = `${fontString(fonts, font, px)}\n${text}`;
        let width = widths.get(key);
        if (width === undefined) {
            if (widths.size >= MAX_WIDTHS)
                widths.clear();
            measurer ??= (surfaces[0] ?? new OffscreenCanvas(1, 1).getContext('2d'));
            setFont(measurer, fonts, font, px);
            width = measurer.measureText(text).width;
            widths.set(key, width);
        }
        return width;
    };
    const frame = () => {
        if (!engine)
            return;
        const events = [];
        let display;
        const start = performance.now();
        let result;
        try {
            result = engine.frame({
                surfaces: surfaces,
                fonts,
                measure,
                eventBytes: (bytes) => {
                    if (bytes.length > 0)
                        events.push(bytes.slice());
                },
                ...(canvases.length > 0
                    ? gl && { paint: (bytes) => gl.paint(bytes.buffer, bytes.byteOffset, bytes.length, fonts) }
                    : {
                        paint: (bytes) => {
                            display = bytes.slice();
                            return 0;
                        },
                    }),
            });
        }
        catch (error) {
            return fail(error);
        }
        const transfer = events.map((bytes) => bytes.buffer);
        if (display)
            transfer.push(display.buffer);
        post({ op: 'frame', events, display, ms: performance.now() - start }, transfer);
        if (result.again && again === undefined) {
            const later = globalThis.requestAnimationFrame ?? ((callback) => setTimeout(callback, 16));
            again = later(() => {
                again = undefined;
                queue = queue.then(frame);
            });
        }
    };
    const enqueue = (bytes) => {
        const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
        for (let at = 0; at < bytes.length;) {
            const from = at;
            const len = HEADER_LEN + view.getUint32(at + 4, true);
            engine.command(len, names.get(view.getUint16(at, true)) ?? '', (target, offset) => new Uint8Array(target.buffer, target.byteOffset + offset, len).set(bytes.subarray(from, from + len)));
            at += len;
        }
    };
    const resize = (next) => {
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
        for (const ctx of surfaces)
            ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        if (gl?.size(pixelWidth, pixelHeight, dpr) || lost)
            engine.invalidate();
    };
    const shot = async (id, type, scale) => {
        const out = new OffscreenCanvas(Math.max(1, Math.round(size[0] * scale)), Math.max(1, Math.round(size[1] * scale)));
        const ctx = out.getContext('2d');
        for (const canvas of canvases)
            ctx.drawImage(canvas, 0, 0, out.width, out.height);
        post({ op: 'shot', id, blob: await out.convertToBlob({ type }) });
    };
    const handle = async (data) => {
        switch (data.op) {
            case 'init':
                try {
                    const loaded = await Engine.load(data.wasm);
                    engine?.free();
                    engine = loaded;
                }
                catch (error) {
                    return fail(error, { fatal: true });
                }
                canvases = data.canvases ?? [];
                gl = data.gl && canvases[0] ? await import('./webgl.js').then((m) => m.GlPainter.create(canvases[0], undefined, () => (engine?.invalidate(), (queue = queue.then(frame)))), () => undefined) : undefined;
                if (gl)
                    for (const canvas of canvases.splice(1))
                        canvas.width = canvas.height = 1;
                surfaces = gl ? [] : canvases.map((canvas) => canvas.getContext('2d'));
                measurer = undefined;
                fonts = data.fonts ?? [];
                widths.clear();
                return post({ op: 'ready' });
            case 'frame':
                if (!engine)
                    return;
                for (const [tag, name] of data.names ?? [])
                    names.set(tag, name);
                try {
                    enqueue(data.bytes);
                    if (data.size)
                        resize(data.size);
                }
                catch (error) {
                    return fail(error);
                }
                return frame();
            case 'shot':
                return shot(data.id, data.type, data.scale).catch((error) => fail(error, { id: data.id }));
            case 'submit':
                try {
                    return post({ op: 'submit', status: engine.submit(data.bytes) });
                }
                catch (error) {
                    return fail(error);
                }
            case 'render':
                try {
                    const status = engine.render();
                    const display = engine.display.slice();
                    const events = engine.events.slice();
                    return post({ op: 'render', status, display, events }, [display.buffer, events.buffer]);
                }
                catch (error) {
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
if (typeof globalThis.WorkerGlobalScope === 'function') {
    serve(globalThis);
}
