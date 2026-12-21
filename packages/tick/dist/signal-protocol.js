import { propertyListLength, readRecord, writePropertyList } from './drawing-protocol.js';
import { HEADER_LEN, malformed, pad8, stringAt, writeHeader, writeInt64 } from './protocol.js';
export const CMD_SET_SIGNAL_MAP = 0x0030;
export const CMD_SET_SIGNALS = 0x0031;
export const CMD_CLEAR_SIGNALS = 0x0032;
export const CMD_SET_ALERT = 0x0033;
export const CMD_REMOVE_ALERT = 0x0034;
export const CMD_DETECT = 0x0035;
export const EVENT_ALERT_FIRED = 0x0220;
export const EVENT_DETECTED = 0x0221;
export const EVENT_SIGNAL_CLICKED = 0x0222;
export const LEVELS_PRESET = 0xffffffff;
export const TEMPLATE_LABEL = 1;
export const SOURCE_ENTRY = 0x100;
export const SOURCE_STOP = 0x101;
export const SOURCE_TARGET = 0x200;
export const SIGNAL_ENTRY = 1;
export const SIGNAL_STOP = 2;
export const SIGNALS_REPLACE = 0;
export const SIGNALS_MERGE = 1;
export const CLEAR_ALL = 0;
export const CLEAR_ID = 1;
export const CLEAR_TYPE = 2;
export const ALL_ALERTS = 0xffffffff;
export const MAX_POINTS = 16;
export const MAX_TARGETS = 8;
export const MAX_TEMPLATES = 32;
export const MAX_TEMPLATE_ANCHORS = 16;
export const MAX_SIGNALS = 10_000;
export const MAX_TYPE = 64;
export const MAX_LABEL = 256;
function writeBytes(view, at, bytes) {
    const room = new Uint8Array(view.buffer, view.byteOffset + at, pad8(bytes.length));
    room.fill(0);
    room.set(bytes);
    return at + room.length;
}
const templateLength = (t) => 24 + 16 * t.anchors.length + propertyListLength(t.properties);
export function setSignalMapLength(type, templates) {
    return templates.reduce((sum, t) => sum + templateLength(t), HEADER_LEN + 8 + pad8(type.length));
}
export function writeSetSignalMap(view, offset, type, templates) {
    const len = setSignalMapLength(type, templates);
    writeHeader(view, offset, CMD_SET_SIGNAL_MAP, len - HEADER_LEN);
    view.setUint32(offset + 8, type.length, true);
    view.setUint32(offset + 12, templates.length, true);
    let at = writeBytes(view, offset + 16, type);
    for (const t of templates) {
        const list = propertyListLength(t.properties);
        for (const [i, value] of [t.tool, t.anchors.length, t.flags, t.direction, list, t.pane ?? 0].entries())
            view.setUint32(at + 4 * i, value, true);
        at += 24;
        for (const { point, source, offset: shift } of t.anchors) {
            view.setUint32(at, point, true);
            view.setUint32(at + 4, source, true);
            view.setInt32(at + 8, shift, true);
            view.setUint32(at + 12, 0, true);
            at += 16;
        }
        at += writePropertyList(view, at, t.properties);
    }
    return len;
}
const signalLength = (s) => 48 + 16 * s.points.length + 8 * s.targets.length + pad8(s.type.length) + pad8(s.label.length);
export function setSignalsLength(signals) {
    return signals.reduce((sum, s) => sum + signalLength(s), HEADER_LEN + 8);
}
export function writeSetSignals(view, offset, mode, signals) {
    const len = setSignalsLength(signals);
    writeHeader(view, offset, CMD_SET_SIGNALS, len - HEADER_LEN);
    view.setUint32(offset + 8, mode, true);
    view.setUint32(offset + 12, signals.length, true);
    let at = offset + 16;
    for (const s of signals) {
        const flags = (s.entry === undefined ? 0 : SIGNAL_ENTRY) | (s.stop === undefined ? 0 : SIGNAL_STOP);
        for (const [i, value] of [s.id, s.direction, s.points.length, s.targets.length, flags, s.type.length, s.label.length, 0].entries()) {
            view.setUint32(at + 4 * i, value, true);
        }
        view.setFloat64(at + 32, s.entry ?? 0, true);
        view.setFloat64(at + 40, s.stop ?? 0, true);
        at += 48;
        for (const point of s.points) {
            writeInt64(view, at, point.time);
            view.setFloat64(at + 8, point.price, true);
            at += 16;
        }
        for (const target of s.targets) {
            view.setFloat64(at, target, true);
            at += 8;
        }
        at = writeBytes(view, writeBytes(view, at, s.type), s.label);
    }
    return len;
}
export const clearSignalsLength = (type) => HEADER_LEN + 16 + pad8(type.length);
export function writeClearSignals(view, offset, scope, id, type) {
    const len = clearSignalsLength(type);
    writeHeader(view, offset, CMD_CLEAR_SIGNALS, len - HEADER_LEN);
    view.setUint32(offset + 8, scope, true);
    view.setUint32(offset + 12, id, true);
    view.setUint32(offset + 16, type.length, true);
    view.setUint32(offset + 20, 0, true);
    writeBytes(view, offset + 24, type);
    return len;
}
export const setAlertLength = (labelLen) => HEADER_LEN + 24 + pad8(labelLen);
export function writeSetAlert(view, offset, alertId, drawingId, edge, condition, repeat, label) {
    const len = setAlertLength(label.length);
    writeHeader(view, offset, CMD_SET_ALERT, len - HEADER_LEN);
    for (const [i, value] of [alertId, drawingId, edge, condition, repeat, label.length].entries())
        view.setUint32(offset + 8 + 4 * i, value, true);
    writeBytes(view, offset + 32, label);
    return len;
}
export const REMOVE_ALERT_LEN = HEADER_LEN + 8;
export function writeRemoveAlert(view, offset, alertId) {
    writeHeader(view, offset, CMD_REMOVE_ALERT, 8);
    view.setUint32(offset + 8, alertId, true);
    view.setUint32(offset + 12, 0, true);
    return REMOVE_ALERT_LEN;
}
export const DETECT_LEN = HEADER_LEN + 32;
export function writeDetect(view, offset, requestId, kinds, from, to, sensitivity) {
    writeHeader(view, offset, CMD_DETECT, 32);
    view.setUint32(offset + 8, requestId, true);
    view.setUint32(offset + 12, kinds, true);
    writeInt64(view, offset + 16, from);
    writeInt64(view, offset + 24, to);
    view.setFloat64(offset + 32, sensitivity, true);
    return DETECT_LEN;
}
const readInt64 = (view, at) => view.getInt32(at + 4, true) * 4294967296 + view.getUint32(at, true);
const KIND_BITS = [1, 2, 4, 8, 16];
export function readSignalEvent(tag, view, payload, payloadLen, at, sink) {
    if (tag < EVENT_ALERT_FIRED || tag > EVENT_SIGNAL_CLICKED)
        return false;
    const bad = () => {
        throw malformed('events', at, 'bad payload');
    };
    const u32 = (o) => (o + 4 <= payloadLen ? view.getUint32(payload + o, true) : bad());
    if (tag === EVENT_SIGNAL_CLICKED) {
        if (payloadLen !== 8 || u32(0) === 0 || u32(4) !== 0)
            bad();
        sink.clicked(u32(0));
    }
    else if (tag === EVENT_ALERT_FIRED) {
        const word = u32(32);
        const direction = word & 0xff;
        const labelLen = u32(36);
        if (direction < 1 || direction > 2 || word >>> 9 || labelLen > MAX_LABEL)
            bad();
        sink.alert({
            alertId: u32(0),
            drawingId: u32(4),
            time: readInt64(view, payload + 8),
            price: view.getFloat64(payload + 16, true),
            linePrice: view.getFloat64(payload + 24, true),
            direction,
            replayed: word > 0xff,
            label: stringAt(view, payload, payloadLen, 40, labelLen) ?? bad(),
        });
    }
    else {
        const count = u32(4);
        const candidates = [];
        let o = 8;
        for (let i = 0; i < count; i++) {
            const pivotCount = u32(o + 12);
            const labelLen = u32(o + 16);
            const recordLen = u32(o + 20);
            const labelAt = o + 24 + 8 * pivotCount;
            const recordAt = labelAt + pad8(labelLen);
            const score = o + 8 <= payloadLen ? view.getFloat64(payload + o, true) : bad();
            if (!(score >= 0 && score <= 1) || !KIND_BITS.includes(u32(o + 8)) || labelLen > MAX_LABEL || recordLen % 8 || recordAt + recordLen > payloadLen)
                bad();
            const pivots = [];
            for (let p = o + 24; p < labelAt; p += 8)
                pivots.push(readInt64(view, payload + p));
            candidates.push({
                score,
                kind: u32(o + 8),
                pivots,
                label: stringAt(view, payload + labelAt, pad8(labelLen), 0, labelLen) ?? bad(),
                record: readRecord(view, payload + recordAt, recordLen, true) ?? bad(),
            });
            o = recordAt + recordLen;
        }
        if (o !== payloadLen)
            bad();
        sink.detected(u32(0), candidates);
    }
    return true;
}
