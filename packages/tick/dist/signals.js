import { show } from './color.js';
import { propertiesOf, toolName, toolOf, whole } from './drawings.js';
import { ALL_ALERTS, CLEAR_ALL, CLEAR_ID, CLEAR_TYPE, LEVELS_PRESET, MAX_LABEL, MAX_POINTS, MAX_SIGNALS, MAX_TARGETS, MAX_TEMPLATE_ANCHORS, MAX_TEMPLATES, MAX_TYPE, REMOVE_ALERT_LEN, SIGNALS_MERGE, SIGNALS_REPLACE, SOURCE_ENTRY, SOURCE_STOP, SOURCE_TARGET, TEMPLATE_LABEL, clearSignalsLength, readSignalEvent, setAlertLength, setSignalMapLength, setSignalsLength, writeClearSignals, writeRemoveAlert, writeSetAlert, writeSetSignalMap, writeSetSignals, } from './signal-protocol.js';
export const DETECT_KINDS = ['trend_line', 'channel', 'compression', 'swing', 'level'];
const DIRECTIONS = ['any', 'long', 'short'];
const CONDITIONS = ['', 'cross-up', 'cross-down', 'cross'];
const REPEATS = ['once', 'once-per-bar', 'every'];
const TARGET = /^target([1-8])$/;
const encoder = new TextEncoder();
function utf8(value, low, high, what) {
    const bytes = typeof value === 'string' ? encoder.encode(value) : undefined;
    if (bytes && bytes.length >= low && bytes.length <= high)
        return bytes;
    throw new Error(`nxaiTick: ${what} ${show(value)} is not a string of ${low} to ${high} bytes`);
}
function choice(value, names, fallback, what) {
    const index = value === undefined ? fallback : names.indexOf(value);
    if (index >= 0 && names[index])
        return index;
    throw new Error(`nxaiTick: ${what} ${show(value)} is not one of ${names.filter(Boolean).join(', ')}`);
}
const list = (value, max, what) => {
    if (Array.isArray(value) && value.length <= max)
        return value;
    throw new Error(`nxaiTick: ${what} is not a list of at most ${max}`);
};
const finite = (value, what) => {
    if (typeof value === 'number' && Number.isFinite(value))
        return value;
    throw new Error(`nxaiTick: ${what} ${show(value)} is not a finite number`);
};
function sourceOf(price, point, what) {
    if (price === undefined)
        return point;
    if (price === 'entry')
        return SOURCE_ENTRY;
    if (price === 'stop')
        return SOURCE_STOP;
    const target = typeof price === 'string' ? price.match(TARGET)?.[1] : undefined;
    if (target)
        return SOURCE_TARGET + +target - 1;
    if (typeof price === 'number')
        return whole(price, 0, MAX_POINTS - 1, `${what} price point`);
    throw new Error(`nxaiTick: ${what} price ${show(price)} is not 'entry', 'stop', 'target1' to 'target8' or a point from 0 to 15`);
}
function paneOf(pane, what) {
    const id = pane !== null && typeof pane === 'object' ? pane.pane : (pane ?? 0);
    return whole(id, 0, 0xfffffffe, `${what} pane`);
}
export function templatesOf(templates) {
    return list(templates, MAX_TEMPLATES, 'the templates').map((template, i) => {
        const what = `template ${i}`;
        if (template === null || typeof template !== 'object')
            throw new Error(`nxaiTick: ${what} is not an object such as { tool: 'trend_line', anchors: [0, 1] }`);
        const { tool, preset, anchors, style, labelText, direction, pane } = template;
        if (preset !== undefined && preset !== 'levels')
            throw new Error(`nxaiTick: ${what} has preset ${show(preset)}; the presets are levels`);
        const refs = preset ? (anchors ?? [0, { point: 0, offset: 20 }]) : anchors;
        return {
            tool: preset ? LEVELS_PRESET : toolOf(tool),
            flags: labelText ? TEMPLATE_LABEL : 0,
            direction: choice(direction, DIRECTIONS, 0, `${what} direction`),
            ...(pane === undefined ? {} : { pane: paneOf(pane, what) }),
            anchors: list(refs, MAX_TEMPLATE_ANCHORS, `${what}: the anchors`).map((ref, k) => {
                const at = `${what} anchor ${k}`;
                const { point = k, price, offset = 0 } = (typeof ref === 'number' ? { point: ref } : (ref ?? {}));
                const index = whole(point, 0, MAX_POINTS - 1, `${at} point`);
                return { point: index, source: sourceOf(price, index, at), offset: whole(offset, -0x80000000, 0x7fffffff, `${at} offset`) };
            }),
            properties: propertiesOf(style),
        };
    });
}
export function signalsOf(signals) {
    return list(signals, MAX_SIGNALS, 'the signals').map((signal, i) => {
        const s = (signal ?? {});
        const what = `signal ${i}`;
        const level = (value, name) => (value === undefined ? undefined : finite(value, `${what} ${name}`));
        return {
            id: whole(s.id, 1, 0xffffffff, `${what} id`),
            direction: choice(s.direction, DIRECTIONS, 0, `${what} direction`),
            points: list(s.points, MAX_POINTS, `${what}: the points`).map((point, k) => {
                const { time, price } = (point ?? {});
                if (!(typeof time === 'number' && Number.isSafeInteger(Math.round(time))))
                    throw new Error(`nxaiTick: ${what} point ${k} has time ${show(time)}, not milliseconds`);
                return { time: Math.round(time), price: finite(price, `${what} point ${k} price`) };
            }),
            entry: level(s.entry, 'entry'),
            stop: level(s.stop, 'stop'),
            targets: list(s.targets ?? [], MAX_TARGETS, `${what}: the targets`).map((target, k) => finite(target, `${what} target ${k + 1}`)),
            type: utf8(s.type, 1, MAX_TYPE, `${what} type`),
            label: utf8(s.label ?? '', 0, MAX_LABEL, `${what} label`),
        };
    });
}
export class ChartSignals {
    host;
    detects = new Set();
    constructor(host) {
        this.host = host;
    }
    run(method, id, args) {
        try {
            this[method](...(id === undefined ? args : [id, ...args]));
        }
        catch (error) {
            this.host.error(error instanceof Error ? error : new Error(String(error)));
        }
    }
    setMap(type, templates) {
        if (type !== null && typeof type === 'object') {
            for (const [name, list] of Object.entries(type))
                this.setMap(name, list);
            return;
        }
        const bytes = utf8(type, 1, MAX_TYPE, 'signal type');
        const wire = templatesOf(templates);
        this.host.command(setSignalMapLength(bytes, wire), 'SetSignalMap', (view, at) => writeSetSignalMap(view, at, bytes, wire));
    }
    set(signals, options) {
        const wire = signalsOf(signals);
        const mode = options?.merge ? SIGNALS_MERGE : SIGNALS_REPLACE;
        this.host.command(setSignalsLength(wire), 'SetSignals', (view, at) => writeSetSignals(view, at, mode, wire));
    }
    clear(options) {
        const { id, type } = options ?? {};
        if (id !== undefined && type !== undefined)
            throw new Error('nxaiTick: signals.clear takes an id or a type, not both');
        const bytes = type === undefined ? new Uint8Array(0) : utf8(type, 1, MAX_TYPE, 'signal type');
        const scope = id !== undefined ? CLEAR_ID : type !== undefined ? CLEAR_TYPE : CLEAR_ALL;
        const which = id === undefined ? 0 : whole(id, 1, 0xffffffff, 'signal id');
        this.host.command(clearSignalsLength(bytes), 'ClearSignals', (view, at) => writeClearSignals(view, at, scope, which, bytes));
    }
    setAlert(drawingId, options, alertId) {
        const { when, repeat, edge = 0, label = '' } = options ?? {};
        const drawing = whole(drawingId, 1, ALL_ALERTS - 1, 'drawing id');
        const alert = whole(alertId, 1, ALL_ALERTS - 1, 'alert id');
        const condition = choice(when, CONDITIONS, 3, 'alert when');
        const again = choice(repeat, REPEATS, 0, 'alert repeat');
        const side = whole(edge, 0, 2, 'alert edge');
        const bytes = utf8(label, 0, MAX_LABEL, 'alert label');
        this.host.command(setAlertLength(bytes.length), 'SetAlert', (view, at) => writeSetAlert(view, at, alert, drawing, side, condition, again, bytes));
    }
    removeAlert(alertId) {
        const alert = alertId === 'all' ? ALL_ALERTS : whole(alertId, 1, ALL_ALERTS - 1, 'alert id');
        this.host.command(REMOVE_ALERT_LEN, 'RemoveAlert', (view, at) => writeRemoveAlert(view, at, alert));
    }
    detect(options, resolve, reject) {
        const { kinds = DETECT_KINDS, from = -8.64e15, to = 8.64e15, sensitivity = 0.5 } = options ?? {};
        let mask = 0;
        try {
            for (const kind of list(kinds, DETECT_KINDS.length, 'the kinds'))
                mask |= 1 << choice(kind, DETECT_KINDS, -1, 'detect kind');
            if (!mask)
                throw new Error(`nxaiTick: detect needs at least one kind of ${DETECT_KINDS.join(', ')}`);
            for (const [name, value] of [['from', from], ['to', to]]) {
                if (!Number.isSafeInteger(value))
                    throw new Error(`nxaiTick: detect ${name} ${show(value)} is not a time in milliseconds`);
            }
            if (to < from)
                throw new Error(`nxaiTick: detect to ${to} is before from ${from}`);
            if (!(typeof sensitivity === 'number' && sensitivity >= 0 && sensitivity <= 1))
                throw new Error(`nxaiTick: sensitivity ${show(sensitivity)} is not a number from 0 to 1`);
        }
        catch (error) {
            return reject(error);
        }
        this.detects.add(reject);
        this.host.detect(mask, from, to, sensitivity).then((found) => this.detects.delete(reject) && resolve(found.map((c) => this.candidate(c))), (error) => this.detects.delete(reject) && reject(error));
    }
    event(tag, view, payload, payloadLen, at) {
        readSignalEvent(tag, view, payload, payloadLen, at, {
            alert: (fired) => {
                const value = { ...fired, direction: fired.direction === 1 ? 'up' : 'down' };
                queueMicrotask(() => this.host.emit('alert', value));
            },
            clicked: (id) => queueMicrotask(() => this.host.emit('signal:click', { id })),
            detected: () => { },
        });
    }
    candidate({ score, kind, label, pivots, record }) {
        const anchors = record.anchors.map(({ time, price }) => ({ time, price }));
        return {
            score,
            kind: DETECT_KINDS[Math.log2(kind)],
            label,
            pivots,
            tool: toolName(record.tool),
            anchors,
            add: (style) => this.host.add(record.tool, anchors, style),
        };
    }
    destroy() {
        for (const reject of this.detects)
            reject(new Error('nxaiTick: the chart was destroyed before the detection came'));
        this.detects.clear();
    }
}
