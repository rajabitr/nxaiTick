import { parseColor, show } from './color.js';
import { ALL_DRAWINGS, DRAW_PATH, DRAWING_HIDDEN, DRAWING_LOCKED, DRAWING_SELECTED, DRAWING_UNSELECTABLE, DRAWING_NO_EXPORT, DRAWING_NO_UNDO, EXPORT_DRAWINGS_LEN, IMPORT_REPLACE, KEEP_PANE, KEY_LEN, KIND_BOOLEAN, KIND_COLOR, KIND_INTEGER, KIND_LEVELS, KIND_STRING, MAX_ANCHORS, MAX_LEVELS, MAX_TEXT, PROPERTY_KINDS, PROPERTY_NAMES, PROPERTY_RANGES, REDO_LEN, REJECT_NAMES, REMOVE_DRAWING_LEN, REORDER_DRAWING_LEN, SCREEN_TOOLS, SET_DRAWING_FLAGS_LEN, SET_MAGNET_LEN, SET_TOOL_LEN, TOOLS as CORE_TOOLS, TOOL_STAYS, UNDO_LEN, addDrawingLength, importDrawingsLength, inRange, paintPath, readDrawingEvent, setToolDefaultsLength, updateDrawingLength, writeAddDrawing, writeExportDrawings, writeImportDrawings, writeKey, writeRedo, writeRemoveDrawing, writeReorderDrawing, writeSetDrawingFlags, writeSetMagnet, writeSetTool, writeSetToolDefaults, writeUndo, writeUpdateDrawing, } from './drawing-protocol.js';
import { extraOps } from './painter.js';
import { MOD_ALT, MOD_CONTROL, MOD_META, MOD_SHIFT } from './protocol.js';
const STYLE_NAMES = PROPERTY_NAMES.map((name, i) => (i === 14 || i === 15 ? '' : name.replace(/_(.)/g, (_, c) => c.toUpperCase())));
const DASH_NAMES = ['solid', 'dashed', 'dotted'];
const ALIGN_NAMES = ['left', 'center', 'right'];
const MAGNETS = ['off', 'weak', 'strong'];
const encoder = new TextEncoder();
const toolNumbers = new Map(CORE_TOOLS.map(([number, name]) => [name, number]));
const toolNames = new Map(CORE_TOOLS.map(([number, name]) => [number, name]));
const GROUPS = [
    [10, 'cursors'],
    [30, 'lines'],
    [50, 'shapes'],
    [70, 'annotations'],
    [80, 'fibonacci'],
    [85, 'pitchforks'],
    [90, 'gann'],
    [105, 'patterns'],
    [110, 'cycles'],
    [Infinity, 'projection'],
];
const TOOL_SPECS = '10 2 1.2.3.5.6.7.8.11.12.22,11 2 1.2.3.7.8,12 2 1.2.3.7.8,13 1 1.2.3.5.6.11.12.22,14 1 1.2.3.22,15 1 1.2.3.5.6.11.12,16 1 1.2.3,17 2 1.2.3.5.6,18 2 1.2.3.5.6,19 2 1.2.3,' +
    '20 3 1.2.3.4.7.8.20,21 3 1.2.3.4,22 3 1.2.3.4,23 2 1.2.3.4,30 2 1.2.3.4.5.6.7.8.11.12,31 3 1.2.3.4,32 2 1.2.3.4,33 3 1.2.3.4,34 3 1.2.3.4,35 2+ 1.2.3.4,36 2+ 1.2.3,37 3 1.2.3,' +
    '38 4 1.2.3,39 3 1.2.3.4,40 2+ 1.2.3.4,41 2+ 1.2,50 1 5.6.11.12.13.14,51 1s 5.6.11.12.13.14,52 1 1.5.6.11.12.13.14,53 1s 1.5.6.11.12.13.14,54 1 1.5.6.11.12.13.14,' +
    '55 2 1.5.6.11.12.13.14,56 1 1.5.6.11.12.13.14,57 1 1.5.6,58 2 1.2.3.5.6,59 2 4.5.6.11,60 1 4.5.6.11,61 1 4.5.6.11,62 1 4.5.6.11,63 1 4.5.6.11,64 1 4,65 1 4.6.17,' +
    '70 2 1.2.3.4.7.8.9.10.21.22,71 3 1.2.3.4.7.8.9.10.22,72 3 1.2.3.4.7.8.9.10,73 2 1.2.3.9.10,74 3 1.2.3.9.10,75 2 1.2.3.4.9.10,76 2 1.2.3.4.9.10,77 2 1.2.3.4.9.10,78 2 1.2.3,' +
    '79 3 1.2.3.4.9.10,80 3 1.2.3.4.10,81 3 1.2.3.4.10,82 3 1.2.3.4.10,83 3 1.2.3.4.10,84 3 1.2.3.4.10,85 2 1.2.3.4.9.10,86 2 1.2.3.4.9.10,87 2 1.2.3.4.9.10.25,88 2 1.2.3.4.9.10,' +
    '90 4 1.2.3.4.9,91 4 1.2.3.5.6.9,92 5 1.2.3.4.5.6.9,93 5 1.2.3.4.5.6.9,94 7 1.2.3.5.6.9,95 7 1.2.3.4.5.6.9,96 6 1.2.3.5.6.9,97 4 1.2.3.5.6.9,98 6 1.2.3.5.6.9,99 4 1.2.3.5.6.9,' +
    '100 6 1.2.3.5.6.9,105 2 1.2.3,106 2 1.2.3.4,107 2 1.2.3,110 2 1.5.6.18.19.23.24,111 2 1.5.6.18.19.23.24,112 2 1.4.5.6,113 2 1.4.5.6,114 2 1.4.5.6,115 2 1.4.5.6,' +
    '116 2 1.5.6.18.19,117 3 1.2.3.4.5.6,118 2 1.18.19,119 2+ 1.18.19,120 2 1.4.13.14';
export const TOOLS = CORE_TOOLS.map(([number, key]) => {
    const spec = TOOL_SPECS.split(',').find((entry) => entry.startsWith(`${number} `))?.split(' ') ?? ['', '0', ''];
    return {
        key,
        number,
        group: GROUPS.find(([below]) => number < below)[1],
        points: parseInt(spec[1]),
        morePoints: spec[1].includes('+'),
        screen: spec[1].includes('s'),
        style: spec[2] ? spec[2].split('.').map((k) => (STYLE_NAMES[+k - 1] || PROPERTY_NAMES[+k - 1])) : [],
    };
});
export const toolName = (number) => toolNames.get(number) ?? number;
export function toolOf(tool) {
    const number = typeof tool === 'number' ? tool : toolNumbers.get(tool);
    if (number === undefined || !Number.isInteger(number) || number < 0 || number > 0xffffffff) {
        throw new Error(`nxaiTick: there is no drawing tool ${show(tool)}; the tools are ${[...toolNumbers.keys()].join(', ')}`);
    }
    return number;
}
const cssColor = (rgba) => '#' + rgba.toString(16).padStart(8, '0');
export function whole(value, low, high, what) {
    if (typeof value === 'number' && Number.isInteger(value) && value >= low && value <= high)
        return value;
    throw new Error(`nxaiTick: ${what} ${show(value)} is not a whole number from ${low} to ${high}`);
}
export function propertiesOf(style) {
    if (style == null)
        return [];
    if (typeof style !== 'object' || Array.isArray(style))
        throw new Error(`nxaiTick: the style ${show(style)} is not an object such as { lineColor: '#f59e0b' }`);
    const out = [];
    for (const [name, value] of Object.entries(style)) {
        if (value === undefined)
            continue;
        const key = name ? STYLE_NAMES.indexOf(name) + 1 : 0;
        if (key === 0)
            throw new Error(`nxaiTick: there is no drawing property ${show(name)}; the properties are ${STYLE_NAMES.filter(Boolean).join(', ')}`);
        const kind = PROPERTY_KINDS[key - 1];
        let wire;
        if (kind === KIND_COLOR)
            wire = parseColor(value, name);
        else if (kind === KIND_BOOLEAN) {
            if (typeof value !== 'boolean')
                throw new Error(`nxaiTick: ${name} ${show(value)} is not true or false`);
            wire = value;
        }
        else if (kind === KIND_STRING) {
            if (typeof value !== 'string' || encoder.encode(value).length > MAX_TEXT)
                throw new Error(`nxaiTick: ${name} is not a string of at most ${MAX_TEXT} bytes`);
            wire = value;
        }
        else if (kind === KIND_LEVELS)
            wire = levelsOf(value);
        else {
            const names = key === 3 ? DASH_NAMES : key === 12 ? ALIGN_NAMES : undefined;
            const index = names ? names.indexOf(value) : -1;
            wire = index >= 0 ? index : value;
            const range = PROPERTY_RANGES[key];
            if (kind === KIND_INTEGER)
                whole(wire, range[0], range[1], names ? `${name} (${names.join(', ')})` : name);
            else if (typeof wire !== 'number' || !Number.isFinite(wire) || !inRange(key, wire)) {
                const top = range[1] < Infinity ? ` ${range[2] ? 'and at most' : 'to'} ${range[1]}` : '';
                throw new Error(`nxaiTick: ${name} ${show(value)} is not a number ${range[2] ? 'above' : 'from'} ${range[0]}${top}`);
            }
        }
        out.push([key, wire]);
    }
    return out;
}
function levelsOf(value) {
    if (!Array.isArray(value) || value.length > MAX_LEVELS)
        throw new Error(`nxaiTick: levels is not a list of at most ${MAX_LEVELS} levels`);
    return value.map((level, i) => {
        const what = `level ${i}`;
        if (level === null || typeof level !== 'object')
            throw new Error(`nxaiTick: ${what} is not an object such as { ratio: 0.618, color: '#f59e0b' }`);
        const { ratio, color, visible = true, label } = level;
        if (typeof ratio !== 'number' || !Number.isFinite(ratio))
            throw new Error(`nxaiTick: ${what} has ratio ${show(ratio)}, not a finite number`);
        if (label !== undefined && (typeof label !== 'string' || encoder.encode(label).length > MAX_TEXT)) {
            throw new Error(`nxaiTick: ${what} has a label that is not a string of at most ${MAX_TEXT} bytes`);
        }
        return { ratio, rgba: parseColor(color, `${what} color`), visible: !!visible, ...(label === undefined ? {} : { label }) };
    });
}
export function styleOf(properties) {
    const style = {};
    for (const [key, value] of properties) {
        const kind = PROPERTY_KINDS[key - 1];
        style[STYLE_NAMES[key - 1] || PROPERTY_NAMES[key - 1]] =
            kind === KIND_COLOR
                ? cssColor(value)
                : key === 3
                    ? DASH_NAMES[value]
                    : key === 12
                        ? ALIGN_NAMES[value]
                        : kind === KIND_LEVELS
                            ? value.map(({ ratio, rgba, visible, label }) => ({ ratio, color: cssColor(rgba), visible, ...(label === undefined ? {} : { label }) }))
                            : value;
    }
    return style;
}
export function toStyle(json) {
    const style = {};
    for (const [name, value] of Object.entries(json ?? {})) {
        const key = PROPERTY_NAMES.indexOf(name) + 1;
        if (!STYLE_NAMES[key - 1])
            continue;
        style[STYLE_NAMES[key - 1]] = key === 3 ? DASH_NAMES[value] : key === 12 ? ALIGN_NAMES[value] : value;
    }
    return style;
}
export function anchorsOf(anchors, tool) {
    if (!Array.isArray(anchors) || anchors.length > MAX_ANCHORS)
        throw new Error(`nxaiTick: the anchors are not a list of at most ${MAX_ANCHORS} points`);
    const screen = SCREEN_TOOLS.includes(tool);
    return anchors.map((anchor, i) => {
        const { time, price, x, y } = (anchor ?? {});
        if (screen) {
            const fraction = (v) => typeof v === 'number' && v >= 0 && v <= 1;
            if (!fraction(x) || !fraction(y))
                throw new Error(`nxaiTick: anchor ${i} is not { x, y } with fractions of the plot from 0 to 1`);
            return { time: Math.round(x * 1e6), price: y };
        }
        if (!(typeof time === 'number' && Number.isSafeInteger(Math.round(time)) && typeof price === 'number' && Number.isFinite(price))) {
            throw new Error(`nxaiTick: anchor ${i} is ${show(JSON.stringify(anchor))}, not { time, price } with a time in milliseconds and a finite price`);
        }
        return { time: Math.round(time), price };
    });
}
export function drawingOf(record) {
    const screen = SCREEN_TOOLS.includes(record.tool);
    return {
        id: record.id,
        tool: toolName(record.tool),
        pane: record.pane,
        z: record.z,
        locked: !!(record.flags & DRAWING_LOCKED),
        hidden: !!(record.flags & DRAWING_HIDDEN),
        selected: !!(record.flags & DRAWING_SELECTED),
        selectable: !(record.flags & DRAWING_UNSELECTABLE),
        excludeFromExport: !!(record.flags & DRAWING_NO_EXPORT),
        excludeFromUndo: !!(record.flags & DRAWING_NO_UNDO),
        anchors: record.anchors.map(({ time, price }) => (screen ? { x: time / 1e6, y: price } : { time, price })),
        style: styleOf(record.properties),
    };
}
const paneOf = (pane) => {
    const id = pane !== null && typeof pane === 'object' ? pane.pane : pane ?? 0;
    if (typeof id === 'number' && Number.isInteger(id) && id >= 0 && id < KEEP_PANE)
        return id;
    throw new Error(`nxaiTick: pane ${show(pane)} is not a pane id, nor a source that is on the chart`);
};
const flagsOf = ({ locked, hidden, selectable, excludeFromExport, excludeFromUndo }) => (locked ? DRAWING_LOCKED : 0) |
    (hidden ? DRAWING_HIDDEN : 0) |
    (selectable === false ? DRAWING_UNSELECTABLE : 0) |
    (excludeFromExport ? DRAWING_NO_EXPORT : 0) |
    (excludeFromUndo ? DRAWING_NO_UNDO : 0);
function keyOf(event) {
    const key = event.key;
    const command = event.ctrlKey || event.metaKey;
    const letter = key.length === 1 ? key.toLowerCase() : '';
    if (key === 'Delete' || key === 'Backspace')
        return 1;
    if (key === 'Escape')
        return 2;
    if (key === 'Enter')
        return 3;
    if (command && letter === 'z')
        return event.shiftKey ? 5 : 4;
    if (command && letter === 'd')
        return 6;
    return key === 'Shift' || key === 'Control' || key === 'Alt' || key === 'Meta' ? 0 : -1;
}
export class ChartDrawings {
    host;
    tools = new Map();
    exports = new Map();
    nextRequest = 1;
    onKey = (event) => {
        const key = keyOf(event);
        if (key < 0 || (event.type === 'keyup' && key > 0))
            return;
        if (key > 0)
            event.preventDefault();
        const modifiers = (event.shiftKey ? MOD_SHIFT : 0) | (event.ctrlKey ? MOD_CONTROL : 0) | (event.altKey ? MOD_ALT : 0) | (event.metaKey ? MOD_META : 0);
        this.host.command(KEY_LEN, 'Key', (view, at) => writeKey(view, at, key, modifiers));
    };
    constructor(host) {
        this.host = host;
        extraOps[DRAW_PATH] = paintPath;
        const wrapper = host.wrapper;
        if (!(wrapper.tabIndex >= 0))
            wrapper.tabIndex = 0;
        wrapper.style.outline = 'none';
        wrapper.addEventListener('keydown', this.onKey);
        wrapper.addEventListener('keyup', this.onKey);
    }
    run(method, id, args) {
        if (method === 'add')
            this.add(id, ...args);
        else if (id !== undefined)
            this.call(id, method, args);
        else
            this[method](...args);
    }
    setTool(tool, options) {
        this.guard(() => {
            const number = toolOf(tool);
            const flags = options?.stay ? TOOL_STAYS : 0;
            this.host.command(SET_TOOL_LEN, 'SetTool', (view, at) => writeSetTool(view, at, number, flags));
        });
    }
    add(id, tool, anchors, style, options = {}) {
        this.guard(() => {
            const number = toolOf(tool);
            whole(id, 1, 0x7fffffff, 'drawing id');
            const record = {
                id,
                tool: number,
                pane: paneOf(options.pane),
                flags: flagsOf(options),
                z: options.z === undefined ? 0 : whole(options.z, -0x80000000, 0x7fffffff, 'z'),
                anchors: anchorsOf(anchors, number),
                properties: propertiesOf(style),
            };
            this.tools.set(id, number);
            this.host.command(addDrawingLength(record), 'AddDrawing', (view, at) => writeAddDrawing(view, at, record));
        });
    }
    call(id, method, args) {
        this.guard(() => {
            whole(id, 1, ALL_DRAWINGS - 1, 'drawing id');
            const [a, b] = args;
            if (method === 'update') {
                const tool = this.tools.get(id) ?? (a?.[0]?.x !== undefined ? SCREEN_TOOLS[0] : 0);
                const anchors = a == null ? [] : anchorsOf(a, tool);
                const properties = propertiesOf(b);
                this.host.command(updateDrawingLength(anchors.length, properties), 'UpdateDrawing', (view, at) => writeUpdateDrawing(view, at, id, KEEP_PANE, anchors, properties));
            }
            else if (method === 'remove') {
                this.host.command(REMOVE_DRAWING_LEN, 'RemoveDrawing', (view, at) => writeRemoveDrawing(view, at, id));
            }
            else if (method === 'toFront' || method === 'toBack') {
                const op = method === 'toFront' ? 0 : 1;
                this.host.command(REORDER_DRAWING_LEN, 'ReorderDrawing', (view, at) => writeReorderDrawing(view, at, id, op));
            }
            else {
                const mask = method === 'lock' ? DRAWING_LOCKED : method === 'hide' ? DRAWING_HIDDEN : DRAWING_SELECTED;
                const values = method === 'select' || a === undefined || a ? mask : 0;
                this.host.command(SET_DRAWING_FLAGS_LEN, 'SetDrawingFlags', (view, at) => writeSetDrawingFlags(view, at, id, mask, values));
            }
        });
    }
    remove(id) {
        this.call(id, 'remove', []);
    }
    clear() {
        this.host.command(REMOVE_DRAWING_LEN, 'RemoveDrawing', (view, at) => writeRemoveDrawing(view, at, ALL_DRAWINGS));
    }
    undo() {
        this.host.command(UNDO_LEN, 'Undo', writeUndo);
    }
    redo() {
        this.host.command(REDO_LEN, 'Redo', writeRedo);
    }
    setMagnet(mode) {
        this.guard(() => {
            const value = MAGNETS.indexOf(mode);
            if (value < 0)
                throw new Error(`nxaiTick: magnet ${show(mode)} is not one of ${MAGNETS.join(', ')}`);
            this.host.command(SET_MAGNET_LEN, 'SetMagnet', (view, at) => writeSetMagnet(view, at, value));
        });
    }
    export(resolve, reject) {
        const request = this.nextRequest++;
        this.exports.set(request, [resolve, reject]);
        this.host.command(EXPORT_DRAWINGS_LEN, 'ExportDrawings', (view, at) => writeExportDrawings(view, at, request));
    }
    import(json, options) {
        this.guard(() => {
            const text = typeof json === 'string' ? json : json !== null && typeof json === 'object' ? JSON.stringify(json) : undefined;
            if (text === undefined)
                throw new Error(`nxaiTick: import needs the document that export gave, as an object or a string, not ${show(json)}`);
            const bytes = encoder.encode(text);
            const flags = options?.replace ? IMPORT_REPLACE : 0;
            this.host.command(importDrawingsLength(bytes.length), 'ImportDrawings', (view, at) => writeImportDrawings(view, at, flags, bytes));
        });
    }
    setDefaults(tool, style) {
        this.guard(() => {
            const number = toolOf(tool);
            const properties = propertiesOf(style);
            this.host.command(setToolDefaultsLength(properties), 'SetToolDefaults', (view, at) => writeSetToolDefaults(view, at, number, properties));
        });
    }
    event(tag, view, payload, payloadLen, at) {
        const later = (name, value, fallback) => queueMicrotask(() => {
            if (!this.host.emit(name, value))
                fallback?.();
        });
        readDrawingEvent(tag, view, payload, payloadLen, at, {
            drawing: (record, created) => {
                this.tools.set(record.id, record.tool);
                this.host.seen(record.id);
                later(created ? 'drawing:created' : 'drawing:changed', drawingOf(record));
            },
            removed: (id) => {
                this.tools.delete(id);
                later('drawing:removed', { id });
            },
            selection: (id) => later('selection', { id: id || null }),
            tool: (tool, flags) => later('tool', { tool: toolName(tool), stay: flags === TOOL_STAYS }),
            exported: (request, json) => {
                const pending = this.exports.get(request);
                this.exports.delete(request);
                if (!pending)
                    return;
                let document;
                try {
                    document = JSON.parse(json);
                }
                catch (error) {
                    return pending[1](error);
                }
                queueMicrotask(() => pending[0](document));
            },
            rejected: (id, code) => {
                const rejection = { id, code, reason: REJECT_NAMES[code] };
                later('drawing:rejected', rejection, () => this.host.error(Object.assign(new Error(`nxaiTick: drawing ${id} was refused: ${rejection.reason}`), rejection)));
            },
        });
    }
    destroy() {
        this.host.wrapper.removeEventListener('keydown', this.onKey);
        this.host.wrapper.removeEventListener('keyup', this.onKey);
        for (const [, reject] of this.exports.values())
            reject(new Error('nxaiTick: the chart was destroyed before the export came'));
        this.exports.clear();
    }
    guard(action) {
        try {
            action();
        }
        catch (error) {
            this.host.error(error instanceof Error ? error : new Error(String(error)));
        }
    }
}
