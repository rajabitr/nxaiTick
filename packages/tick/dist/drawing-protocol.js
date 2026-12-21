import { HEADER_LEN, malformed, pad8, stringAt, writeHeader, writeInt64 } from './protocol.js';
export const CMD_SET_TOOL = 0x0020;
export const CMD_ADD_DRAWING = 0x0021;
export const CMD_UPDATE_DRAWING = 0x0022;
export const CMD_REMOVE_DRAWING = 0x0023;
export const CMD_SET_DRAWING_FLAGS = 0x0024;
export const CMD_REORDER_DRAWING = 0x0025;
export const CMD_KEY = 0x0026;
export const CMD_SET_MAGNET = 0x0027;
export const CMD_UNDO = 0x0028;
export const CMD_REDO = 0x0029;
export const CMD_IMPORT_DRAWINGS = 0x002a;
export const CMD_EXPORT_DRAWINGS = 0x002b;
export const CMD_SET_TOOL_DEFAULTS = 0x002c;
export const DRAW_PATH = 0x0109;
export const EVENT_DRAWING_CREATED = 0x0210;
export const EVENT_DRAWING_CHANGED = 0x0211;
export const EVENT_DRAWING_REMOVED = 0x0212;
export const EVENT_SELECTION_CHANGED = 0x0213;
export const EVENT_TOOL_CHANGED = 0x0214;
export const EVENT_EXPORTED = 0x0215;
export const EVENT_DRAWING_REJECTED = 0x0216;
export const ALL_DRAWINGS = 0xffffffff;
export const KEEP_PANE = 0xffffffff;
export const DRAWING_LOCKED = 1;
export const DRAWING_HIDDEN = 2;
export const DRAWING_SELECTED = 4;
export const DRAWING_UNSELECTABLE = 8;
export const DRAWING_NO_EXPORT = 16;
export const DRAWING_NO_UNDO = 32;
export const DRAWING_FLAGS_ALL = 63;
export const TOOL_STAYS = 1;
export const IMPORT_REPLACE = 1;
export const REORDER_FRONT = 0;
export const REORDER_BACK = 1;
export const REORDER_FORWARD = 2;
export const REORDER_BACKWARD = 3;
export const KEY_NONE = 0;
export const KEY_DELETE = 1;
export const KEY_ESCAPE = 2;
export const KEY_ENTER = 3;
export const KEY_UNDO = 4;
export const KEY_REDO = 5;
export const KEY_CLONE = 6;
export const MAGNET_OFF = 0;
export const MAGNET_WEAK = 1;
export const MAGNET_STRONG = 2;
export const KIND_COLOR = 1;
export const KIND_NUMBER = 2;
export const KIND_INTEGER = 3;
export const KIND_BOOLEAN = 4;
export const KIND_STRING = 5;
export const KIND_LEVELS = 6;
export const PROPERTY_NAMES = 'line_color,line_width,line_dash,fill_color,text_color,font_size,extend_left,extend_right,show_labels,levels,text,text_align,background_color,border_color,arrow_start,arrow_end,icon,target_color,stop_color,show_middle,reverse,show_price,show_stats,stop_ratio,scale_ratio'.split(',');
export const PROPERTY_KINDS = [1, 2, 3, 1, 1, 2, 4, 4, 4, 6, 5, 3, 1, 1, 4, 4, 3, 1, 1, 4, 4, 4, 4, 2, 2];
export const PROPERTY_RANGES = {
    2: [0, 16, true],
    3: [0, 2],
    6: [4, 96],
    12: [0, 2],
    17: [0, 255],
    24: [0, 100, true],
    25: [0, Infinity, true],
};
export const MAX_ANCHORS = 4096;
export const MAX_PROPERTIES = 64;
export const MAX_LEVELS = 32;
export const MAX_TEXT = 4096;
export const TOOLS = ('0 cursor,1 dot,2 arrow_cursor,3 eraser,4 zoom,' +
    '10 trend_line,11 ray,12 extended,13 horizontal_line,14 horizontal_ray,' +
    '15 vertical_line,16 cross_line,17 info_line,18 trend_angle,19 arrow,' +
    '20 parallel_channel,21 disjoint_angle,22 flat_bottom,23 regression_trend,30 rectangle,' +
    '31 rotated_rectangle,32 circle,33 ellipse,34 triangle,35 polyline,' +
    '36 path,37 curve,38 double_curve,39 arc,40 brush,' +
    '41 highlighter,50 text,51 anchored_text,52 note,53 anchored_note,' +
    '54 signpost,55 callout,56 balloon,57 price_label,58 price_note,' +
    '59 arrow_marker,60 arrow_up,61 arrow_down,62 arrow_left,63 arrow_right,' +
    '64 flag,65 icon,70 fib_retracement,71 fib_trend_ext,72 fib_channel,' +
    '73 fib_timezone,74 fib_trend_time,75 fib_speed_resist_fan,76 fib_speed_resist_arcs,77 fib_circles,' +
    '78 fib_spiral,79 fib_wedge,80 pitchfork,81 schiff_pitchfork,82 schiff_pitchfork_modified,' +
    '83 inside_pitchfork,84 pitchfan,85 gannbox,86 gannbox_square,87 gannbox_fixed,' +
    '88 gannbox_fan,90 triangle_pattern,91 abcd_pattern,92 xabcd_pattern,93 cypher_pattern,' +
    '94 3divers_pattern,95 head_and_shoulders,96 elliott_impulse_wave,97 elliott_correction,98 elliott_triangle_wave,' +
    '99 elliott_double_combo,100 elliott_triple_combo,105 cyclic_lines,106 time_cycles,107 sine_line,' +
    '110 long_position,111 short_position,112 measure,113 price_range,114 date_range,' +
    '115 date_and_price_range,116 forecast,117 projection,118 bars_pattern,119 ghost_feed,' +
    '120 fixed_range_volume_profile')
    .split(',')
    .map((entry) => {
    const [number, name] = entry.split(' ');
    return [+number, name];
});
export const SCREEN_TOOLS = [51, 53];
export const REJECT_NAMES = ',unknown-tool,anchor-count,bad-property,unknown-pane,unknown-drawing,id-in-use,bad-json,too-many,no-alert,unknown-alert'.split(',');
const encoder = new TextEncoder();
function layout(properties) {
    const entries = [];
    const blocks = [];
    const block = (kind, bytes) => blocks.push([kind, bytes]) - 1;
    for (const [key, value] of properties) {
        const kind = PROPERTY_KINDS[key - 1] ?? 0;
        let wire = value;
        if (kind === KIND_STRING)
            wire = block(KIND_STRING, encoder.encode(value));
        else if (kind === KIND_LEVELS) {
            const levels = value;
            const labels = levels.map((level) => (level.label === undefined ? 0xffffffff : block(KIND_STRING, encoder.encode(level.label))));
            const table = new DataView(new ArrayBuffer(24 * levels.length));
            levels.forEach((level, i) => {
                table.setFloat64(24 * i, level.ratio, true);
                table.setUint32(24 * i + 8, level.rgba, true);
                table.setUint32(24 * i + 12, level.visible ? 1 : 0, true);
                table.setUint32(24 * i + 16, labels[i], true);
            });
            wire = block(KIND_LEVELS, new Uint8Array(table.buffer));
        }
        entries.push([key, kind, wire]);
    }
    const len = blocks.reduce((sum, [, bytes]) => sum + 8 + pad8(bytes.length), 8 + 16 * entries.length);
    return { len, entries, blocks };
}
export function propertyListLength(properties) {
    return layout(properties).len;
}
export function writePropertyList(view, offset, properties) {
    return writeLayout(view, offset, layout(properties));
}
function writeLayout(view, offset, { len, entries, blocks }) {
    view.setUint32(offset, entries.length, true);
    view.setUint32(offset + 4, blocks.length, true);
    let at = offset + 8;
    for (const [key, kind, value] of entries) {
        view.setUint32(at, key, true);
        view.setUint32(at + 4, kind, true);
        view.setUint32(at + 12, 0, true);
        if (kind === KIND_NUMBER)
            view.setFloat64(at + 8, value, true);
        else if (kind === KIND_INTEGER)
            writeInt64(view, at + 8, value);
        else
            view.setUint32(at + 8, +value, true);
        at += 16;
    }
    for (const [kind, bytes] of blocks) {
        view.setUint32(at, kind, true);
        view.setUint32(at + 4, bytes.length, true);
        const room = new Uint8Array(view.buffer, view.byteOffset + at + 8, pad8(bytes.length));
        room.fill(0);
        room.set(bytes);
        at += 8 + room.length;
    }
    return len;
}
function writeAnchors(view, offset, anchors) {
    anchors.forEach((anchor, i) => {
        writeInt64(view, offset + 16 * i, anchor.time);
        view.setFloat64(offset + 16 * i + 8, anchor.price, true);
    });
    return offset + 16 * anchors.length;
}
function writePair(view, offset, tag, a, b) {
    writeHeader(view, offset, tag, 8);
    view.setUint32(offset + 8, a, true);
    view.setUint32(offset + 12, b, true);
    return HEADER_LEN + 8;
}
export const SET_TOOL_LEN = HEADER_LEN + 8;
export const REMOVE_DRAWING_LEN = HEADER_LEN + 8;
export const SET_DRAWING_FLAGS_LEN = HEADER_LEN + 16;
export const REORDER_DRAWING_LEN = HEADER_LEN + 8;
export const KEY_LEN = HEADER_LEN + 8;
export const SET_MAGNET_LEN = HEADER_LEN + 8;
export const UNDO_LEN = HEADER_LEN;
export const REDO_LEN = HEADER_LEN;
export const EXPORT_DRAWINGS_LEN = HEADER_LEN + 8;
export const writeSetTool = (view, offset, tool, flags) => writePair(view, offset, CMD_SET_TOOL, tool, flags);
export const writeRemoveDrawing = (view, offset, id) => writePair(view, offset, CMD_REMOVE_DRAWING, id, 0);
export const writeReorderDrawing = (view, offset, id, op) => writePair(view, offset, CMD_REORDER_DRAWING, id, op);
export const writeKey = (view, offset, key, modifiers) => writePair(view, offset, CMD_KEY, key, modifiers);
export const writeSetMagnet = (view, offset, mode) => writePair(view, offset, CMD_SET_MAGNET, mode, 0);
export const writeExportDrawings = (view, offset, requestId) => writePair(view, offset, CMD_EXPORT_DRAWINGS, requestId, 0);
export function writeUndo(view, offset) {
    writeHeader(view, offset, CMD_UNDO, 0);
    return UNDO_LEN;
}
export function writeRedo(view, offset) {
    writeHeader(view, offset, CMD_REDO, 0);
    return REDO_LEN;
}
export function writeSetDrawingFlags(view, offset, id, mask, values) {
    writeHeader(view, offset, CMD_SET_DRAWING_FLAGS, 16);
    view.setUint32(offset + 8, id, true);
    view.setUint32(offset + 12, mask, true);
    view.setUint32(offset + 16, values, true);
    view.setUint32(offset + 20, 0, true);
    return SET_DRAWING_FLAGS_LEN;
}
export function addDrawingLength(record) {
    return HEADER_LEN + 24 + 16 * record.anchors.length + propertyListLength(record.properties);
}
export function writeAddDrawing(view, offset, record) {
    const list = layout(record.properties);
    const len = 24 + 16 * record.anchors.length + list.len;
    writeHeader(view, offset, CMD_ADD_DRAWING, len);
    view.setUint32(offset + 8, record.id, true);
    view.setUint32(offset + 12, record.tool, true);
    view.setUint32(offset + 16, record.pane, true);
    view.setUint32(offset + 20, record.flags, true);
    view.setInt32(offset + 24, record.z, true);
    view.setUint32(offset + 28, record.anchors.length, true);
    writeLayout(view, writeAnchors(view, offset + 32, record.anchors), list);
    return HEADER_LEN + len;
}
export function updateDrawingLength(anchorCount, properties) {
    return HEADER_LEN + 16 + 16 * anchorCount + propertyListLength(properties);
}
export function writeUpdateDrawing(view, offset, id, pane, anchors, properties) {
    const list = layout(properties);
    const len = 16 + 16 * anchors.length + list.len;
    writeHeader(view, offset, CMD_UPDATE_DRAWING, len);
    view.setUint32(offset + 8, id, true);
    view.setUint32(offset + 12, pane, true);
    view.setUint32(offset + 16, anchors.length, true);
    view.setUint32(offset + 20, 0, true);
    writeLayout(view, writeAnchors(view, offset + 24, anchors), list);
    return HEADER_LEN + len;
}
export function importDrawingsLength(byteLen) {
    return HEADER_LEN + 8 + pad8(byteLen);
}
export function writeImportDrawings(view, offset, flags, json) {
    const room = pad8(json.length);
    writeHeader(view, offset, CMD_IMPORT_DRAWINGS, 8 + room);
    view.setUint32(offset + 8, flags, true);
    view.setUint32(offset + 12, json.length, true);
    const bytes = new Uint8Array(view.buffer, view.byteOffset + offset + 16, room);
    bytes.fill(0);
    bytes.set(json);
    return HEADER_LEN + 8 + room;
}
export function setToolDefaultsLength(properties) {
    return HEADER_LEN + 8 + propertyListLength(properties);
}
export function writeSetToolDefaults(view, offset, tool, properties) {
    const list = layout(properties);
    writeHeader(view, offset, CMD_SET_TOOL_DEFAULTS, 8 + list.len);
    view.setUint32(offset + 8, tool, true);
    view.setUint32(offset + 12, 0, true);
    writeLayout(view, offset + 16, list);
    return HEADER_LEN + 8 + list.len;
}
const readInt64 = (view, at) => view.getInt32(at + 4, true) * 4294967296 + view.getUint32(at, true);
export function inRange(key, value) {
    const range = PROPERTY_RANGES[key];
    return !range || (value <= range[1] && (range[2] ? value > range[0] : value >= range[0]));
}
export function readPropertyList(view, start, end) {
    if (end - start < 8)
        return undefined;
    const count = view.getUint32(start, true);
    const blockCount = view.getUint32(start + 4, true);
    if (count > MAX_PROPERTIES || blockCount > 64 || 8 + 16 * count > end - start)
        return undefined;
    const blocks = [];
    let at = start + 8 + 16 * count;
    for (let i = 0; i < blockCount; i++) {
        if (end - at < 8)
            return undefined;
        const kind = view.getUint32(at, true);
        const len = view.getUint32(at + 4, true);
        const room = pad8(len);
        if ((kind !== KIND_STRING && kind !== KIND_LEVELS) || room > end - at - 8)
            return undefined;
        for (let k = at + 8 + len; k < at + 8 + room; k++)
            if (view.getUint8(k) !== 0)
                return undefined;
        if (kind === KIND_STRING ? len > MAX_TEXT : len % 24 !== 0 || len > 24 * MAX_LEVELS)
            return undefined;
        blocks.push([kind, at + 8, len]);
        at += 8 + room;
    }
    if (at !== end)
        return undefined;
    const text = (index) => {
        const block = blocks[index];
        return block?.[0] === KIND_STRING ? stringAt(view, block[1], pad8(block[2]), 0, block[2]) : undefined;
    };
    const out = [];
    for (let i = 0, e = start + 8; i < count; i++, e += 16) {
        const key = view.getUint32(e, true);
        const kind = view.getUint32(e + 4, true);
        const low = view.getUint32(e + 8, true);
        const high = view.getUint32(e + 12, true);
        if (kind !== PROPERTY_KINDS[key - 1] || out.some(([seen]) => seen === key))
            return undefined;
        let value;
        if (kind === KIND_NUMBER)
            value = view.getFloat64(e + 8, true);
        else if (kind === KIND_INTEGER)
            value = readInt64(view, e + 8);
        else if (high !== 0)
            return undefined;
        else if (kind === KIND_COLOR)
            value = low;
        else if (kind === KIND_BOOLEAN)
            value = low === 1 ? true : low === 0 ? false : undefined;
        else if (kind === KIND_STRING)
            value = text(low);
        else {
            const block = blocks[low];
            if (block?.[0] !== KIND_LEVELS)
                return undefined;
            const levels = [];
            for (let l = block[1]; l < block[1] + block[2]; l += 24) {
                const ratio = view.getFloat64(l, true);
                const flags = view.getUint32(l + 12, true);
                const labelIndex = view.getUint32(l + 16, true);
                const label = labelIndex === 0xffffffff ? undefined : text(labelIndex);
                if (!Number.isFinite(ratio) || flags > 1 || view.getUint32(l + 20, true) !== 0 || (labelIndex !== 0xffffffff && label === undefined)) {
                    return undefined;
                }
                levels.push({ ratio, rgba: view.getUint32(l + 8, true), visible: flags === 1, ...(label === undefined ? {} : { label }) });
            }
            value = levels;
        }
        if (value === undefined || (typeof value === 'number' && (!Number.isFinite(value) || !inRange(key, value))))
            return undefined;
        out.push([key, value]);
    }
    return out;
}
export function readRecord(view, payload, payloadLen, candidate) {
    if (payloadLen < 24)
        return undefined;
    const id = view.getUint32(payload, true);
    const pane = view.getUint32(payload + 8, true);
    const flags = view.getUint32(payload + 12, true);
    const count = view.getUint32(payload + 20, true);
    if ((candidate ? id !== 0 : id === 0 || id === ALL_DRAWINGS) || pane === KEEP_PANE || flags > DRAWING_FLAGS_ALL || count > MAX_ANCHORS || 24 + 16 * count > payloadLen) {
        return undefined;
    }
    const anchors = [];
    for (let i = 0, at = payload + 24; i < count; i++, at += 16) {
        const price = view.getFloat64(at + 8, true);
        if (!Number.isFinite(price))
            return undefined;
        anchors.push({ time: readInt64(view, at), price });
    }
    const properties = readPropertyList(view, payload + 24 + 16 * count, payload + payloadLen);
    if (!properties)
        return undefined;
    return { id, tool: view.getUint32(payload + 4, true), pane, flags, z: view.getInt32(payload + 16, true), anchors, properties };
}
export function readDrawingEvent(tag, view, payload, payloadLen, at, sink) {
    if (tag < EVENT_DRAWING_CREATED || tag > EVENT_DRAWING_REJECTED)
        return false;
    const bad = () => {
        throw malformed('events', at, 'bad payload');
    };
    if (tag <= EVENT_DRAWING_CHANGED) {
        sink.drawing(readRecord(view, payload, payloadLen) ?? bad(), tag === EVENT_DRAWING_CREATED);
        return true;
    }
    if (payloadLen < 8)
        bad();
    const a = view.getUint32(payload, true);
    const b = view.getUint32(payload + 4, true);
    if (tag === EVENT_EXPORTED) {
        sink.exported(a, stringAt(view, payload, payloadLen, 8, b) ?? bad());
        return true;
    }
    if (payloadLen !== 8)
        bad();
    if (tag === EVENT_DRAWING_REMOVED) {
        if (a === 0 || b !== 0)
            bad();
        sink.removed(a);
    }
    else if (tag === EVENT_SELECTION_CHANGED) {
        if (b !== 0)
            bad();
        sink.selection(a);
    }
    else if (tag === EVENT_TOOL_CHANGED) {
        if (b > TOOL_STAYS)
            bad();
        sink.tool(a, b);
    }
    else {
        if (b === 0 || b >= REJECT_NAMES.length)
            bad();
        sink.rejected(a, b);
    }
    return true;
}
export { paintPath } from './path.js';
