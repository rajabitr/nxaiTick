import { HEADER_LEN, framing, writeBarsAt, writeHeader, writeInt64 } from './protocol.js';
import { readSignalEvent } from './signal-protocol.js';
import { loadSide, SideEngine } from './wasm-module.js';
export const CMD_DETECT_RUN = 0x0070;
export const detectRunLength = (count) => HEADER_LEN + 40 + 48 * count;
export function writeDetectRun(view, offset, requestId, kinds, from, to, sensitivity, bars) {
    const len = detectRunLength(bars.length);
    writeHeader(view, offset, CMD_DETECT_RUN, len - HEADER_LEN);
    view.setUint32(offset + 8, requestId, true);
    view.setUint32(offset + 12, kinds, true);
    writeInt64(view, offset + 16, from);
    writeInt64(view, offset + 24, to);
    view.setFloat64(offset + 32, sensitivity, true);
    view.setUint32(offset + 40, bars.length, true);
    view.setUint32(offset + 44, 0, true);
    writeBarsAt(view, offset + 48, bars, bars.length);
    return len;
}
export class Detector {
    engine;
    constructor(engine) {
        this.engine = engine;
    }
    static async load(source) {
        return new Detector(new SideEngine(await loadSide(source, 'nxd', 'nxt-detect.wasm'), 'nxt-detect.wasm'));
    }
    run(bars, kinds, from, to, sensitivity) {
        const bytes = new Uint8Array(detectRunLength(bars.length));
        writeDetectRun(new DataView(bytes.buffer), 0, 1, kinds, from, to, sensitivity, bars);
        this.engine.submit(bytes);
        const events = this.engine.events();
        const view = new DataView(events.buffer);
        let found = [];
        for (let at = 0; at < events.length;) {
            const len = framing(view, at, events.length, 'events');
            readSignalEvent(view.getUint16(at, true), view, at + HEADER_LEN, len, at, {
                alert() { },
                clicked() { },
                detected: (_request, candidates) => {
                    found = candidates;
                },
            });
            at += HEADER_LEN + len;
        }
        return found;
    }
    free() {
        this.engine.free();
    }
}
