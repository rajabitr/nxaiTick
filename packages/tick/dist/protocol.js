export const PROTOCOL_VERSION = 0;
export const HEADER_LEN = 8;
export const MAX_INPUT_LEN = 1 << 24;
export const CMD_RESIZE = 0x0001;
export const CMD_SET_BARS = 0x0002;
export const CMD_POINTER = 0x0004;
export const CMD_WHEEL = 0x0005;
export const CMD_SET_THEME = 0x0006;
export const CMD_FIT = 0x0007;
export const CMD_TEXT_METRICS = 0x0008;
export const CMD_INVALIDATE = 0x0009;
export const CMD_UPDATE_BARS = 0x0003;
export const CMD_PREPEND_BARS = 0x000a;
export const CMD_TICK = 0x000b;
export const CMD_SET_INTERVAL = 0x000c;
export const CMD_SET_TIME_ZONE = 0x000d;
export const CMD_SET_FEED_STATE = 0x000e;
export const CMD_SET_SYMBOL = 0x000f;
export const CMD_SET_CHART_TYPE = 0x0010;
export const DRAW_RECT_BATCH = 0x0101;
export const DRAW_LINES = 0x0102;
export const DRAW_LAYER = 0x0103;
export const DRAW_TEXT = 0x0104;
export const DRAW_CLIP_SET = 0x0105;
export const DRAW_CLIP_CLEAR = 0x0106;
export const DRAW_POLYLINE = 0x0107;
export const DRAW_POLYGON = 0x0108;
export const EVENT_MEASURE_TEXT = 0x0201;
export const EVENT_CURSOR = 0x0202;
export const EVENT_NEED_HISTORY = 0x0203;
export const EVENT_RANGE_CHANGED = 0x0204;
export const EVENT_SOURCE_ERROR = 0x0205;
export const EVENT_CROSSHAIR = 0x0206;
export const POINTER_DOWN = 1;
export const POINTER_MOVE = 2;
export const POINTER_UP = 3;
export const POINTER_CANCEL = 4;
export const POINTER_LEAVE = 5;
export const POINTER_DOUBLE_CLICK = 6;
export const POINTER_TYPE_MOUSE = 0;
export const POINTER_TYPE_TOUCH = 1;
export const POINTER_TYPE_PEN = 2;
export const MOD_SHIFT = 1;
export const MOD_CONTROL = 2;
export const MOD_ALT = 4;
export const MOD_META = 8;
export const THEME_DARK = 0;
export const THEME_LIGHT = 1;
export const PRICE_PRECISION_AUTO = 0xffffffff;
export const UNIT_SECOND = 1;
export const UNIT_MINUTE = 2;
export const UNIT_HOUR = 3;
export const UNIT_DAY = 4;
export const UNIT_WEEK = 5;
export const UNIT_MONTH = 6;
export const FEED_LIVE = 0;
export const FEED_STALE = 1;
export const FEED_RECONNECTING = 2;
export const FEED_ENDED = 3;
export const PREPEND_NO_MORE = 1;
export const DASH_SOLID = 0;
export const DASH_DASHED = 1;
export const DASH_DOTTED = 2;
export const LAYER_BASE = 0;
export const LAYER_DRAWINGS = 1;
export const LAYER_OVERLAY = 2;
export const LAYER_COUNT = 3;
export const LAYER_REPAINT = 1;
export const ALIGN_LEFT = 0;
export const ALIGN_CENTER = 1;
export const ALIGN_RIGHT = 2;
export const BASELINE_ALPHABETIC = 0;
export const BASELINE_MIDDLE = 1;
export const BASELINE_TOP = 2;
export const BASELINE_BOTTOM = 3;
export const CURSOR_NAMES = ['default', 'crosshair', 'grab', 'grabbing', 'ns-resize', 'ew-resize', 'pointer', 'zoom-in', 'none'];
export const RESIZE_LEN = HEADER_LEN + 16;
export const POINTER_LEN = HEADER_LEN + 32;
export const WHEEL_LEN = HEADER_LEN + 24;
export const SET_THEME_LEN = HEADER_LEN + 8;
export const FIT_LEN = HEADER_LEN;
export const INVALIDATE_LEN = HEADER_LEN;
export const TICK_LEN = HEADER_LEN + 24;
export const SET_INTERVAL_LEN = HEADER_LEN + 8;
export const SET_FEED_STATE_LEN = HEADER_LEN + 8;
export const SET_CHART_TYPE_LEN = HEADER_LEN + 8;
export const SET_CHART_TYPE_PARAMS_LEN = HEADER_LEN + 24;
export const INVALIDATE_TEXT = 1;
export const MAX_BARS = 349_524;
export function pad8(n) {
    return Math.ceil(n / 8) * 8;
}
export function setBarsLength(count) {
    return HEADER_LEN + 16 + 48 * count;
}
export function barsUpdateLength(count) {
    return HEADER_LEN + 8 + 48 * count;
}
export function setTimeZoneLength(count) {
    return HEADER_LEN + 8 + 16 * count;
}
export function setSymbolLength(nameLen, descriptionLen) {
    return HEADER_LEN + 16 + pad8(nameLen) + pad8(descriptionLen);
}
export function textMetricsLength(byteLen) {
    return HEADER_LEN + 16 + pad8(byteLen);
}
export const STATUS_NAMES = ['ok', 'truncated', 'unknown tag', 'bad payload', 'bad engine', 'too large'];
export function statusName(status) {
    return STATUS_NAMES[status] ?? `unknown status ${status}`;
}
export function writeHeader(view, offset, tag, payloadLen, flags = 0) {
    view.setUint16(offset, tag, true);
    view.setUint16(offset + 2, flags, true);
    view.setUint32(offset + 4, payloadLen, true);
}
export function writeInt64(view, offset, value) {
    const high = Math.floor(value / 4294967296);
    view.setUint32(offset, value - high * 4294967296, true);
    view.setInt32(offset + 4, high, true);
}
export function writeResize(view, offset, width, height, dpr) {
    writeHeader(view, offset, CMD_RESIZE, 16);
    view.setFloat32(offset + 8, width, true);
    view.setFloat32(offset + 12, height, true);
    view.setFloat32(offset + 16, dpr, true);
    view.setUint32(offset + 20, 0, true);
    return RESIZE_LEN;
}
export function barCount(bars) {
    return Array.isArray(bars) ? bars.length : bars.time.length;
}
const LITTLE_ENDIAN = (() => new Uint8Array(new Uint16Array([1]).buffer)[0] === 1)();
export function writeSetBars(view, offset, bars, intervalMs, pricePrecision = PRICE_PRECISION_AUTO) {
    const count = barCount(bars);
    writeHeader(view, offset, CMD_SET_BARS, 16 + 48 * count);
    view.setUint32(offset + 8, count, true);
    view.setUint32(offset + 12, pricePrecision, true);
    writeInt64(view, offset + 16, intervalMs);
    writeBarsAt(view, offset + 24, bars, count);
    return setBarsLength(count);
}
export function writeBarsUpdate(view, offset, bars, noMore) {
    const count = barCount(bars);
    writeHeader(view, offset, noMore === undefined ? CMD_UPDATE_BARS : CMD_PREPEND_BARS, 8 + 48 * count);
    view.setUint32(offset + 8, count, true);
    view.setUint32(offset + 12, noMore ? PREPEND_NO_MORE : 0, true);
    writeBarsAt(view, offset + 16, bars, count);
    return barsUpdateLength(count);
}
export function writeBarsAt(view, first, bars, count) {
    const rows = Array.isArray(bars) ? bars : undefined;
    const columns = bars;
    const volumes = columns.volume;
    const start = view.byteOffset + first;
    const aligned = LITTLE_ENDIAN && start % 8 === 0;
    const f64 = aligned ? new Float64Array(view.buffer, start, 6 * count) : undefined;
    const u32 = aligned ? new Uint32Array(view.buffer, start, 12 * count) : undefined;
    for (let i = 0; i < count; i++) {
        let time, open, high, low, close, volume;
        if (rows) {
            const bar = rows[i];
            time = bar.time;
            open = bar.open;
            high = bar.high;
            low = bar.low;
            close = bar.close;
            volume = bar.volume ?? 0;
        }
        else {
            time = columns.time[i];
            open = columns.open[i];
            high = columns.high[i];
            low = columns.low[i];
            close = columns.close[i];
            volume = volumes ? volumes[i] : 0;
        }
        if (f64 && u32) {
            const k = 6 * i;
            const timeHigh = Math.floor(time / 4294967296);
            u32[2 * k] = time - timeHigh * 4294967296;
            u32[2 * k + 1] = timeHigh;
            f64[k + 1] = open;
            f64[k + 2] = high;
            f64[k + 3] = low;
            f64[k + 4] = close;
            f64[k + 5] = volume;
        }
        else {
            const at = first + 48 * i;
            writeInt64(view, at, time);
            view.setFloat64(at + 8, open, true);
            view.setFloat64(at + 16, high, true);
            view.setFloat64(at + 24, low, true);
            view.setFloat64(at + 32, close, true);
            view.setFloat64(at + 40, volume, true);
        }
    }
}
export function writeTick(view, offset, timeMs, price, size) {
    writeHeader(view, offset, CMD_TICK, 24);
    writeInt64(view, offset + 8, timeMs);
    view.setFloat64(offset + 16, price, true);
    view.setFloat64(offset + 24, size, true);
    return TICK_LEN;
}
export function writeSetInterval(view, offset, unit, count) {
    writeHeader(view, offset, CMD_SET_INTERVAL, 8);
    view.setUint32(offset + 8, unit, true);
    view.setUint32(offset + 12, count, true);
    return SET_INTERVAL_LEN;
}
export function writeSetTimeZone(view, offset, entries) {
    const count = entries.length >> 1;
    writeHeader(view, offset, CMD_SET_TIME_ZONE, 8 + 16 * count);
    view.setUint32(offset + 8, count, true);
    view.setUint32(offset + 12, 0, true);
    for (let i = 0; i < count; i++) {
        const at = offset + 16 + 16 * i;
        writeInt64(view, at, entries[2 * i]);
        view.setInt32(at + 8, entries[2 * i + 1], true);
        view.setUint32(at + 12, 0, true);
    }
    return setTimeZoneLength(count);
}
export function writeSetFeedState(view, offset, state) {
    writeHeader(view, offset, CMD_SET_FEED_STATE, 8);
    view.setUint32(offset + 8, state, true);
    view.setUint32(offset + 12, 0, true);
    return SET_FEED_STATE_LEN;
}
export function writeSetSymbol(view, offset, pricePrecision, sessionStartSeconds, name, description) {
    const nameRoom = pad8(name.length);
    const descriptionRoom = pad8(description.length);
    writeHeader(view, offset, CMD_SET_SYMBOL, 16 + nameRoom + descriptionRoom);
    view.setUint32(offset + 8, pricePrecision, true);
    view.setUint32(offset + 12, sessionStartSeconds, true);
    view.setUint32(offset + 16, name.length, true);
    view.setUint32(offset + 20, description.length, true);
    const bytes = new Uint8Array(view.buffer, view.byteOffset + offset + 24, nameRoom + descriptionRoom);
    bytes.fill(0);
    bytes.set(name);
    bytes.set(description, nameRoom);
    return setSymbolLength(name.length, description.length);
}
export function writePointer(view, offset, kind, pointerId, x, y, buttons, modifiers, pointerType) {
    writeHeader(view, offset, CMD_POINTER, 32);
    view.setUint32(offset + 8, kind, true);
    view.setUint32(offset + 12, pointerId, true);
    view.setFloat32(offset + 16, x, true);
    view.setFloat32(offset + 20, y, true);
    view.setUint32(offset + 24, buttons, true);
    view.setUint32(offset + 28, modifiers, true);
    view.setUint32(offset + 32, pointerType, true);
    view.setUint32(offset + 36, 0, true);
    return POINTER_LEN;
}
export function writeWheel(view, offset, x, y, dx, dy, modifiers) {
    writeHeader(view, offset, CMD_WHEEL, 24);
    view.setFloat32(offset + 8, x, true);
    view.setFloat32(offset + 12, y, true);
    view.setFloat32(offset + 16, dx, true);
    view.setFloat32(offset + 20, dy, true);
    view.setUint32(offset + 24, modifiers, true);
    view.setUint32(offset + 28, 0, true);
    return WHEEL_LEN;
}
export function writeSetTheme(view, offset, theme) {
    writeHeader(view, offset, CMD_SET_THEME, 8);
    view.setUint32(offset + 8, theme, true);
    view.setUint32(offset + 12, 0, true);
    return SET_THEME_LEN;
}
export function writeFit(view, offset) {
    writeHeader(view, offset, CMD_FIT, 0);
    return FIT_LEN;
}
export function writeTextMetrics(view, offset, font, size, width, text) {
    const byteLen = text.length;
    const padded = pad8(byteLen);
    writeHeader(view, offset, CMD_TEXT_METRICS, 16 + padded);
    view.setUint32(offset + 8, font, true);
    view.setFloat32(offset + 12, size, true);
    view.setFloat32(offset + 16, width, true);
    view.setUint32(offset + 20, byteLen, true);
    const bytes = new Uint8Array(view.buffer, view.byteOffset + offset + 24, padded);
    bytes.set(text);
    bytes.fill(0, byteLen);
    return HEADER_LEN + 16 + padded;
}
export function writeInvalidate(view, offset, flags = 0) {
    writeHeader(view, offset, CMD_INVALIDATE, 0, flags);
    return INVALIDATE_LEN;
}
export function writeSetChartType(view, offset, type, params) {
    writeHeader(view, offset, CMD_SET_CHART_TYPE, params ? 24 : 8);
    view.setUint32(offset + 8, type, true);
    view.setUint32(offset + 12, params ? params[0] : 0, true);
    if (!params)
        return SET_CHART_TYPE_LEN;
    view.setFloat64(offset + 16, params[1], true);
    view.setUint32(offset + 24, params[2], true);
    view.setUint32(offset + 28, params[3], true);
    return SET_CHART_TYPE_PARAMS_LEN;
}
export function malformed(buffer, at, why) {
    return new Error(`nxaiTick: malformed ${buffer} at offset ${at} (${why})`);
}
export function framing(view, at, len, buffer) {
    if (len - at < HEADER_LEN)
        throw malformed(buffer, at, 'truncated');
    const payloadLen = view.getUint32(at + 4, true);
    if (payloadLen % 8 !== 0)
        throw malformed(buffer, at, 'bad payload');
    if (payloadLen > len - at - HEADER_LEN)
        throw malformed(buffer, at, 'truncated');
    return payloadLen;
}
const utf8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
export function stringAt(view, payload, payloadLen, fixed, byteLen) {
    if (payloadLen !== fixed + pad8(byteLen))
        return undefined;
    const start = payload + fixed;
    for (let i = start + byteLen; i < payload + payloadLen; i++) {
        if (view.getUint8(i) !== 0)
            return undefined;
    }
    try {
        return utf8.decode(new Uint8Array(view.buffer, view.byteOffset + start, byteLen));
    }
    catch {
        return undefined;
    }
}
export function readInt64(view, at) {
    return view.getInt32(at + 4, true) * 4294967296 + view.getUint32(at, true);
}
export const CMD_SET_VISIBLE_RANGE = 0x0080;
export const CMD_SET_PRICE_RANGE = 0x0081;
export const CMD_SET_PRICE_PRECISION = 0x0082;
export const CMD_SET_CALENDAR = 0x0083;
export const CMD_SET_PRICE_AXIS_SIDE = 0x0084;
export const CMD_SET_CROSSHAIR = 0x0085;
export const CMD_SET_CROSSHAIR_MODE = 0x0086;
export const EVENT_PANES_CHANGED = 0x0250;
export const viewLength = (tag) => HEADER_LEN + (tag === CMD_SET_PRICE_RANGE ? 32 : tag === CMD_SET_CROSSHAIR ? 24 : tag === CMD_SET_VISIBLE_RANGE ? 16 : 8);
export function writeView(view, offset, tag, values) {
    const len = viewLength(tag) - HEADER_LEN;
    writeHeader(view, offset, tag, len);
    for (let i = 8; i < len + 8; i += 4)
        view.setUint32(offset + i, 0, true);
    const at = offset + 8;
    if (tag === CMD_SET_VISIBLE_RANGE) {
        writeInt64(view, at, values[0]);
        writeInt64(view, at + 8, values[1]);
    }
    else if (tag === CMD_SET_PRICE_RANGE) {
        view.setUint32(at, values[0], true);
        view.setUint32(at + 4, values[1], true);
        if (values.length < 4)
            view.setUint32(at + 8, 1, true);
        else {
            view.setFloat64(at + 16, values[2], true);
            view.setFloat64(at + 24, values[3], true);
        }
    }
    else if (tag === CMD_SET_CROSSHAIR) {
        if (values.length) {
            view.setUint32(at, 1, true);
            writeInt64(view, at + 8, values[0]);
            view.setFloat64(at + 16, values[1], true);
        }
    }
    else
        view.setUint32(at, values[0], true);
    return len + HEADER_LEN;
}
const SCALE_MODES = ['normal', 'log', 'percent', 'indexed'];
export function readPanes(view, payload, payloadLen, at) {
    const count = view.getUint32(payload, true);
    if (payloadLen !== 8 + 56 * count || view.getUint32(payload + 4, true) !== 0)
        throw malformed('events', at, 'bad payload');
    const scale = (o) => {
        const mode = SCALE_MODES[view.getUint32(o, true)];
        const flags = view.getUint32(o + 4, true);
        const from = view.getFloat64(o + 8, true);
        const to = view.getFloat64(o + 16, true);
        if (!mode || flags > 1 || (flags && (from !== 0 || to !== 0)) || !Number.isFinite(from + to))
            throw malformed('events', at, 'bad payload');
        return { mode, auto: flags === 1, from, to };
    };
    const panes = [];
    for (let i = 0, o = payload + 8; i < count; i++, o += 56) {
        const weight = view.getFloat32(o + 4, true);
        if (!(weight > 0 && weight < Infinity))
            throw malformed('events', at, 'bad payload');
        panes.push({ id: view.getUint32(o, true), weight, right: scale(o + 8), left: scale(o + 32) });
    }
    return panes;
}
export function readCrosshair(view, payload, payloadLen, at) {
    const index = payloadLen === 16 ? view.getInt32(payload + 8, true) : -2;
    if (index < -1)
        throw malformed('events', at, 'bad payload');
    return index < 0 ? { time: null, index, pane: null } : { time: readInt64(view, payload), index, pane: view.getUint32(payload + 12, true) };
}
export function readEvents(memory, ptr, len, sink) {
    if (len === 0)
        return 0;
    if (ptr + len > memory.byteLength) {
        throw new Error(`nxaiTick: events at ${ptr} of ${len} bytes are outside memory (${memory.byteLength} bytes)`);
    }
    const view = new DataView(memory, ptr, len);
    let at = 0;
    let events = 0;
    while (at < len) {
        const payloadLen = framing(view, at, len, 'events');
        const tag = view.getUint16(at, true);
        const payload = at + HEADER_LEN;
        if (tag === EVENT_CURSOR) {
            if (payloadLen !== 8)
                throw malformed('events', at, 'bad payload');
            const cursor = view.getUint32(payload, true);
            if (cursor >= CURSOR_NAMES.length || view.getUint32(payload + 4, true) !== 0) {
                throw malformed('events', at, 'bad payload');
            }
            sink.cursor(cursor);
        }
        else if (tag === EVENT_MEASURE_TEXT) {
            if (payloadLen < 16 || view.getUint32(payload + 12, true) !== 0)
                throw malformed('events', at, 'bad payload');
            const byteLen = view.getUint32(payload + 8, true);
            const text = stringAt(view, payload, payloadLen, 16, byteLen);
            if (text === undefined)
                throw malformed('events', at, 'bad payload');
            sink.measureText(view.getUint32(payload, true), view.getFloat32(payload + 4, true), text, new Uint8Array(memory, ptr + payload + 16, byteLen));
        }
        else if (tag === EVENT_NEED_HISTORY) {
            if (payloadLen !== 16 || view.getUint32(payload + 12, true) !== 0)
                throw malformed('events', at, 'bad payload');
            sink.needHistory?.(readInt64(view, payload), view.getUint32(payload + 8, true));
        }
        else if (tag === EVENT_RANGE_CHANGED) {
            if (payloadLen !== 24)
                throw malformed('events', at, 'bad payload');
            const from = readInt64(view, payload);
            const to = readInt64(view, payload + 8);
            const first = view.getInt32(payload + 16, true);
            const last = view.getInt32(payload + 20, true);
            if (from > to || first < 0 || first > last)
                throw malformed('events', at, 'bad payload');
            sink.rangeChanged?.(from, to, first, last);
        }
        else if (tag === EVENT_SOURCE_ERROR) {
            if (payloadLen < 16 || view.getUint32(payload + 12, true) !== 0)
                throw malformed('events', at, 'bad payload');
            const message = stringAt(view, payload, payloadLen, 16, view.getUint32(payload + 8, true));
            if (message === undefined)
                throw malformed('events', at, 'bad payload');
            sink.sourceError?.(view.getUint32(payload, true), view.getUint32(payload + 4, true), message);
        }
        else
            sink.other?.(tag, view, payload, payloadLen, at);
        at = payload + payloadLen;
        events++;
    }
    return events;
}
