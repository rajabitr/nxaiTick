import { DASHES, MODES, SIDES, oneOf, plotStyle, priceRange, stylePairs, weightOf } from './checks.js';
import { parseColor, show } from './color.js';
import { TABLE } from './indicators.js';
import { Clock, builds, periodOf, periodOfMs } from './buckets.js';
import { chooseBase, intervalMs, parseInterval } from './interval.js';
import { CMD_SET_PRICE_RANGE, THEME_LIGHT, viewLength, writeView } from './protocol.js';
import { ADD_PANE_LEN, DEFAULT_PANE, PLOT_FLAG_HIDDEN, REMOVE_PANE_LEN, REMOVE_SOURCE_LEN, SET_PLOT_STYLE_LEN, SET_SCALE_MODE_LEN, SET_STYLE_LEN, addCompareLength, addCustomSourceLength, addIndicatorLength, setIndicatorParamsLength, setPaneWeightsLength, setPlotDataLength, writeAddCompare, writeAddCustomSource, writeAddIndicator, writeAddPane, writeRemovePane, writeRemoveSource, writeSetIndicatorParams, writeSetPaneWeights, writeSetPlotData, writeSetPlotStyle, writeSetScaleMode, writeSetStyle, } from './sources.js';
export const INDICATORS = TABLE.split('\n').map((line, i) => {
    const [name, placement, params, plots] = line.split('|');
    const tokens = plots.split(',');
    return {
        kind: i + 1,
        name,
        overlay: placement === 'o',
        params: params
            ? params.split(',').map((text) => {
                const [param, rest] = text.split('=');
                const [value, a, b, integer] = rest.split(':');
                if (b === undefined) {
                    const choices = a.split('/');
                    return { name: param, value: +value, min: 0, max: choices.length - 1, integer: true, choices };
                }
                return { name: param, value: +value, min: +a, max: +b, integer: integer === 'i' };
            })
            : [],
        plots: tokens.map((token) => token.replace(/[>~^].*$/, '')),
        roles: tokens.map((token) => (token.endsWith('~') ? -2 : token.endsWith('^') ? -3 : token.includes('>') ? +token.split('>')[1] : -1)),
    };
});
const MAX_PANES = 32;
const PLOT_WIDTH = 1.5;
const LEVEL_WIDTH = 1;
const PLOT_COLORS = [
    [0xf5a524ff, 0x4c8df6ff, 0xb07cf6ff, 0x2ec4d6ff, 0xec6fc0ff, 0x9cd34bff, 0xf0803cff, 0xc8d0dcff],
    [0xd97706ff, 0x2563ebff, 0x7c3aedff, 0x0891b2ff, 0xdb2777ff, 0x65a30dff, 0xea580cff, 0x475569ff],
];
const LEVEL_COLORS = [0x9ba6b799, 0x55607099];
const PLOT_KINDS = ['line', 'step-line', 'histogram', 'columns', 'dots', 'level', 'hidden'];
const CHUNK = 1 << 20;
const COMPARE_PAGE = 1000;
const COMPARE_PAGES = 5;
const ADDING = 0;
const LIVE = 1;
const GONE = 2;
export const hex = (rgba) => '#' + (rgba >>> 0).toString(16).padStart(8, '0');
function sourceError(id, label, message, code) {
    return Object.assign(new Error(`nxaiTick: ${label} (source ${id}): ${message}`), { source: id, code });
}
const encoder = new TextEncoder();
function lowerBound(bars, time) {
    let low = 0;
    let high = bars.length;
    while (low < high) {
        const middle = (low + high) >> 1;
        if (bars[middle].time < time)
            low = middle + 1;
        else
            high = middle;
    }
    return low;
}
function clean(bars) {
    const byTime = new Map();
    for (const entry of bars) {
        const bar = entry;
        if (bar === null || typeof bar !== 'object')
            continue;
        const volume = bar.volume ?? 0;
        if (![bar.time, bar.open, bar.high, bar.low, bar.close, volume].every(Number.isFinite))
            continue;
        const time = Math.floor(bar.time);
        byTime.set(time, { time, open: bar.open, high: bar.high, low: bar.low, close: bar.close, volume });
    }
    return [...byTime.values()].sort((a, b) => a.time - b.time);
}
function medianGap(bars) {
    const gaps = bars.slice(1).map((bar, i) => bar.time - bars[i].time);
    return gaps.sort((a, b) => a - b)[(gaps.length - 1) >> 1] ?? 60_000;
}
function barsMs(value) {
    if (typeof value === 'number' && Number.isSafeInteger(value) && value > 0)
        return value;
    const parsed = parseInterval(value);
    if (!parsed)
        throw new Error(`nxaiTick: interval ${show(value)} is not milliseconds nor a name such as '1h'`);
    return parsed.unit === 6 ? 86_400_000 : intervalMs(parsed);
}
function rowsOf(bars) {
    if (Array.isArray(bars))
        return bars;
    const c = bars;
    const rows = [];
    for (let i = 0; i < c.time.length; i++) {
        rows.push({ time: c.time[i], open: c.open[i], high: c.high[i], low: c.low[i], close: c.close[i], volume: c.volume ? c.volume[i] : 0 });
    }
    return rows;
}
export class Studies {
    host;
    panes = new Map([[0, false]]);
    sources = new Map();
    seq = 0;
    frames = 0;
    shown = [];
    shownFor = -1;
    rowsFor = -1;
    rows = [];
    warned = false;
    colors = {};
    constructor(host) {
        this.host = host;
    }
    setStyle(colors) {
        this.guard(() => {
            const pairs = stylePairs(colors);
            for (let i = 0; i < pairs.length; i += 2) {
                this.colors[pairs[i]] = pairs[i + 1];
                this.host.command(SET_STYLE_LEN, 'SetStyle', (view, at) => writeSetStyle(view, at, pairs[i], pairs[i + 1]));
            }
        });
    }
    themeChanged() {
        this.colors = {};
    }
    addPane(id, weight) {
        this.guard(() => {
            const value = weightOf(weight);
            if (this.panes.size >= MAX_PANES)
                throw new Error(`nxaiTick: a chart has at most ${MAX_PANES} panes`);
            this.panes.set(id, false);
            this.host.command(ADD_PANE_LEN, 'AddPane', (view, at) => writeAddPane(view, at, id, value));
        });
    }
    removePane(ref) {
        this.guard(() => {
            const id = this.pane(ref);
            if (id === 0)
                throw new Error('nxaiTick: the main pane cannot be removed');
            this.panes.delete(id);
            for (const source of this.sources.values())
                if (source.pane === id)
                    this.forget(source);
            this.host.command(REMOVE_PANE_LEN, 'RemovePane', (view, at) => writeRemovePane(view, at, id));
            if (this.sources.size === 0)
                this.seq = 0;
        });
    }
    setPaneWeights(weights) {
        this.guard(() => {
            const flat = Object.entries(weights).flatMap(([pane, weight]) => [this.pane(Number(pane)), weightOf(weight)]);
            this.host.command(setPaneWeightsLength(flat.length >> 1), 'SetPaneWeights', (view, at) => writeSetPaneWeights(view, at, flat));
        });
    }
    scaleMode(ref, side, mode) {
        this.guard(() => {
            const pane = this.pane(ref);
            const sideIndex = oneOf(SIDES, side, 'side');
            const value = oneOf(MODES, mode, 'scale mode');
            this.host.command(SET_SCALE_MODE_LEN, 'SetScaleMode', (view, at) => writeSetScaleMode(view, at, pane, sideIndex, value));
        });
    }
    scaleRange(ref, side, range) {
        this.guard(() => {
            const values = [this.pane(ref), oneOf(SIDES, side, 'side')];
            if (range === false)
                throw new Error('nxaiTick: a price scale stops being automatic when it is given a range: use setRange');
            if (range !== undefined) {
                values.push(...priceRange(range));
            }
            this.host.command(viewLength(CMD_SET_PRICE_RANGE), 'SetPriceRange', (view, at) => writeView(view, at, CMD_SET_PRICE_RANGE, values));
        });
    }
    clear() {
        for (const id of [...this.sources.keys()])
            this.remove(id);
        for (const id of [...this.panes.keys()])
            if (id !== 0)
                this.removePane(id);
    }
    paneOf(id) {
        const source = this.sources.get(id);
        return source && source.state !== GONE ? source.pane : undefined;
    }
    pane(ref) {
        const id = ref?.id;
        if (typeof id === 'number') {
            const pane = this.paneOf(id);
            if (pane === undefined)
                throw new Error(`nxaiTick: source ${id} is not on the chart, so it has no pane`);
            return pane;
        }
        if (!this.panes.has(ref))
            throw new Error(`nxaiTick: there is no pane ${show(ref)}`);
        return ref;
    }
    addIndicator(id, which, given, ref, side) {
        this.guard(() => {
            const sideIndex = oneOf(SIDES, side ?? 'right', 'side');
            const info = INDICATORS.find((entry) => entry.name === which || entry.kind === which);
            if (!info) {
                throw sourceError(id, show(which), `there is no such indicator; the built-in ones are ${INDICATORS.map((e) => e.name).join(', ')}`, 1);
            }
            const params = this.paramList(id, info, given, info.params.map((p) => p.value));
            const source = this.place(id, info.name, ref, info.overlay, info.plots, info.roles, info.roles.filter((r) => r === -1).length, sideIndex);
            source.info = info;
            source.params = params;
            const pane = ref === undefined ? DEFAULT_PANE : source.pane;
            this.host.command(addIndicatorLength(params.length), 'AddIndicator', (view, at) => writeAddIndicator(view, at, id, info.kind, pane, sideIndex, params));
        });
    }
    addCustom(id, def, given, ref, side) {
        this.guard(() => {
            const label = def.name;
            const fail = (message) => {
                throw sourceError(id, label, message);
            };
            if (INDICATORS.some((info) => info.name === label))
                fail('a custom indicator cannot take the name of a built-in one');
            const defaults = def.params ?? {};
            for (const [key, value] of Object.entries(defaults)) {
                if (!Number.isFinite(value))
                    fail(`parameter ${key} has default ${show(value)}, not a finite number`);
            }
            const given_plots = def.plots;
            if (!Array.isArray(given_plots) || given_plots.length < 1 || given_plots.length > 64)
                fail('it needs 1 to 64 plots');
            const plots = given_plots.flatMap((plot, k) => [
                oneOf(PLOT_KINDS, plot?.kind ?? 'line', `plot ${k} kind`),
                plot?.color === undefined ? -1 : parseColor(plot.color, `plot ${k} color`),
            ]);
            const sideIndex = oneOf(SIDES, side ?? 'right', 'side');
            const values = this.customParams(id, def, given, { ...defaults });
            const count = given_plots.length;
            const names = given_plots.map((plot, k) => (typeof plot?.name === 'string' ? plot.name : String(k)));
            const source = this.place(id, label, ref, def.overlay === true, names, names.map(() => -1), count, sideIndex);
            source.def = def;
            source.values = values;
            source.stale = true;
            for (let k = 0; k < count; k++)
                if (plots[2 * k + 1] < 0)
                    plots[2 * k + 1] = this.defaultColor(source, k);
            source.custom = plots;
            const pane = ref === undefined ? (def.overlay ? 0 : DEFAULT_PANE) : source.pane;
            const name = encoder.encode(typeof def.title === 'string' ? def.title : label);
            this.host.command(addCustomSourceLength(count, name.length), 'AddCustomSource', (view, at) => writeAddCustomSource(view, at, id, pane, sideIndex, plots, name));
        });
    }
    addCompare(id, what, options) {
        this.guard(() => {
            const { color, name, interval } = options;
            const rgba = color === undefined ? undefined : parseColor(color, 'color');
            const label = typeof name === 'string' ? name : typeof what === 'string' ? what : 'compare';
            let bars = [];
            let ms = 0;
            if (typeof what !== 'string') {
                if (what === null || typeof what !== 'object')
                    throw new Error(`nxaiTick: addCompare takes a symbol or bars, not ${show(what)}`);
                const rows = rowsOf(what);
                bars = clean(rows);
                if (bars.length !== rows.length || bars.some((bar, i) => bar.time !== rows[i].time)) {
                    throw new Error('nxaiTick: compare bars need finite numbers and times in whole milliseconds, each after the one before');
                }
                ms = interval === undefined ? medianGap(bars) : barsMs(interval);
            }
            const source = this.place(id, label, 0, true, ['line'], [-1], 1, 0);
            const compare = {
                bars: [],
                ms: 0,
                rgba: rgba ?? this.defaultColor(source, 0),
                name: encoder.encode(label),
                dirty: false,
                sent: -1,
                token: 0,
                noMore: false,
                paging: false,
                loads: this.host.mirror.loads,
            };
            source.compare = compare;
            source.state = LIVE;
            source.queued = false;
            if (typeof what === 'string') {
                compare.symbol = what;
                void this.loadCompare(source);
            }
            else {
                compare.bars = bars;
                compare.ms = ms;
                compare.dirty = true;
            }
        });
    }
    setParams(id, given) {
        this.guard(() => {
            const source = this.alive(id);
            if (!source)
                return;
            if (source.def) {
                source.values = this.customParams(id, source.def, given, source.values);
                source.stale = true;
                this.host.emit('indicator:changed', { id });
                return;
            }
            if (!source.info)
                throw sourceError(id, source.label, 'a compare series has no parameters');
            const params = this.paramList(id, source.info, given, source.params);
            source.previous = source.params;
            source.params = params;
            this.host.emit('indicator:changed', { id });
            this.host.command(setIndicatorParamsLength(params.length), 'SetIndicatorParams', (view, at) => writeSetIndicatorParams(view, at, id, params));
        });
    }
    style(id, which, values) {
        this.guard(() => {
            const source = this.alive(id);
            if (!source)
                return;
            const given = plotStyle(values);
            const plot = typeof which === 'number' ? which : source.plots.indexOf(which);
            if (!(Number.isInteger(plot) && plot >= 0 && plot < source.plots.length)) {
                throw sourceError(id, source.label, `there is no plot ${show(which)}; its plots are ${source.plots.join(', ')}`);
            }
            const style = (source.styles[plot] ??= {});
            for (const [key, value] of Object.entries(given))
                if (value !== undefined)
                    style[key] = value;
            if (source.compare && style.rgba !== undefined)
                source.compare.rgba = style.rgba;
            if (source.queued)
                this.sendStyle(source, plot);
            this.host.emit('indicator:changed', { id });
        });
    }
    sendStyle(source, plot) {
        const style = source.styles[plot];
        const id = source.id;
        {
            const role = source.roles[plot];
            const rgba = style.rgba ?? this.plotColor(source, plot);
            const width = style.width ?? (role === -2 ? LEVEL_WIDTH : PLOT_WIDTH);
            const dash = style.dash ?? (role === -2 || source.def?.plots[plot].kind === 'level' ? 1 : 0);
            const flags = style.hidden ? PLOT_FLAG_HIDDEN : 0;
            this.host.command(SET_PLOT_STYLE_LEN, 'SetPlotStyle', (view, at) => writeSetPlotStyle(view, at, id, plot, rgba, width, dash, flags));
        }
    }
    remove(id) {
        this.guard(() => {
            const source = this.alive(id);
            if (!source)
                return;
            this.forget(source);
            const pane = source.pane;
            if (this.panes.get(pane) && ![...this.sources.values()].some((s) => s.pane === pane))
                this.panes.delete(pane);
            if (source.queued)
                this.host.command(REMOVE_SOURCE_LEN, 'RemoveSource', (view, at) => writeRemoveSource(view, at, id));
            if (this.sources.size === 0)
                this.seq = 0;
        });
    }
    describe() {
        const out = [];
        for (const source of this.sources.values()) {
            const { id, pane, info, def, compare } = source;
            if (compare && !compare.symbol)
                continue;
            const params = {};
            if (info)
                info.params.forEach((spec, i) => (params[spec.name] = source.params[i]));
            else if (def)
                Object.assign(params, source.values);
            const styles = {};
            source.styles.forEach((style, k) => {
                if (!style)
                    return;
                const entry = {};
                if (style.rgba !== undefined)
                    entry.color = hex(style.rgba);
                if (style.width !== undefined)
                    entry.width = style.width;
                if (style.dash !== undefined)
                    entry.dash = DASHES[style.dash];
                if (style.hidden !== undefined)
                    entry.hidden = style.hidden;
                styles[source.plots[k]] = entry;
            });
            const state = { id, name: compare ? 'compare' : (info?.name ?? def.name), pane, side: SIDES[source.side ?? 0], params, styles };
            if (compare)
                state.symbol = compare.symbol;
            out.push(state);
        }
        return out;
    }
    plots(id) {
        const source = this.alive(id);
        if (!source)
            return [];
        let columns = 0;
        return source.plots.map((name, k) => {
            const style = source.styles[k] ?? {};
            const role = source.roles[k];
            const kind = source.def?.plots[k]?.kind;
            const column = role === -1 || role === -3 ? columns++ : undefined;
            return {
                name,
                role: role >= 0 ? 'fill' : role === -2 || kind === 'level' ? 'level' : 'output',
                ...(column === undefined ? {} : { column }),
                color: hex(style.rgba ?? this.plotColor(source, k)),
                width: style.width ?? (role === -2 ? LEVEL_WIDTH : PLOT_WIDTH),
                dash: DASHES[style.dash ?? (role === -2 || kind === 'level' ? 1 : 0)],
                hidden: !!style.hidden || kind === 'hidden',
            };
        });
    }
    destroy() {
        for (const source of this.sources.values())
            this.forget(source);
    }
    flush() {
        this.frames++;
        const mirror = this.host.mirror;
        let first;
        for (const source of this.sources.values()) {
            if (source.state === GONE)
                continue;
            const compare = source.compare;
            if (compare) {
                if (compare.loads !== mirror.loads) {
                    compare.loads = mirror.loads;
                    if (compare.symbol === undefined)
                        compare.dirty = true;
                    else if (this.host.feed())
                        void this.loadCompare(source);
                }
                else if (compare.symbol !== undefined && !compare.noMore && !compare.paging && compare.bars.length > 0) {
                    const oldest = this.displayed()[0]?.time;
                    if (oldest !== undefined && oldest < compare.bars[0].time)
                        void this.pageCompare(source);
                }
                if ((compare.dirty || compare.sent !== this.displayed().length) && compare.bars.length > 0) {
                    compare.dirty = false;
                    compare.sent = this.shown.length;
                    const bars = compare.bars;
                    this.host.command(addCompareLength(bars.length, compare.name.length), 'AddCompare', (view, at) => writeAddCompare(view, at, source.id, compare.rgba, compare.ms, bars, compare.name));
                    if (!source.queued) {
                        source.queued = true;
                        source.styles.forEach((_, plot) => this.sendStyle(source, plot));
                    }
                }
            }
            else if (source.def) {
                if (first === undefined) {
                    const bars = this.displayed();
                    first = this.changedAt;
                    if (first > bars.length)
                        first = bars.length;
                }
                if (source.stale || first < this.shown.length)
                    this.compute(source, source.stale ? 0 : first);
                source.stale = false;
            }
        }
        if (first !== undefined || this.shownFor !== mirror.version) {
            this.displayed();
            this.changedAt = Infinity;
        }
    }
    afterFrame() {
        for (const source of this.sources.values()) {
            if (source.state === ADDING && source.frame <= this.frames)
                source.state = LIVE;
            source.previous = undefined;
        }
    }
    sourceError(id, code, message) {
        const source = this.sources.get(id);
        const label = source?.label ?? 'indicator';
        if (source?.state === ADDING) {
            this.forget(source);
            this.seq -= source.places;
            for (const other of this.sources.values())
                if (other.seq > source.seq)
                    other.seq -= source.places;
            if (this.panes.get(source.pane) && ![...this.sources.values()].some((s) => s.pane === source.pane))
                this.panes.delete(source.pane);
        }
        else if (source?.previous) {
            source.params = source.previous;
            source.previous = undefined;
        }
        this.host.error(sourceError(id, label, message, code));
    }
    rangeChanged(fromMs, toMs, first, last) {
        if (this.warned || ![...this.sources.values()].some((s) => s.def && s.state !== GONE))
            return;
        const bars = this.displayed();
        if (bars[first]?.time !== fromMs || bars[last]?.time !== toMs) {
            this.warned = true;
            this.host.error(new Error(`nxaiTick: the chart's copy of the bars differs from the core's (bar ${last} is at ${bars[last]?.time}, the core has ${toMs}); ` +
                'values of custom indicators may be drawn at the wrong bars'));
        }
    }
    changedAt = Infinity;
    guard(action) {
        try {
            action();
        }
        catch (error) {
            this.host.error(error instanceof Error ? error : new Error(String(error)));
        }
    }
    alive(id) {
        const source = this.sources.get(id);
        return source && source.state !== GONE ? source : undefined;
    }
    forget(source) {
        source.state = GONE;
        if (this.sources.delete(source.id))
            this.host.emit('indicator:removed', { id: source.id });
        if (source.compare) {
            source.compare.token++;
            source.compare.unsubscribe?.();
            source.compare.unsubscribe = undefined;
        }
    }
    place(id, label, ref, overlay, plots, roles, places, side) {
        let pane;
        if (ref !== undefined)
            pane = this.pane(ref);
        else if (overlay)
            pane = 0;
        else {
            if (this.panes.size >= MAX_PANES)
                throw sourceError(id, label, `a chart has at most ${MAX_PANES} panes, and this indicator needs a new one`);
            pane = id;
        }
        if (ref === undefined && !overlay)
            this.panes.set(id, true);
        const source = { id, pane, label, plots, roles, seq: this.seq, places, state: ADDING, queued: true, frame: this.frames + 1, styles: [], side };
        this.seq += places;
        this.sources.set(id, source);
        queueMicrotask(() => this.sources.get(id) === source && this.host.emit('indicator:added', { id, name: label, pane }));
        return source;
    }
    paramList(id, info, given, base) {
        const list = [...base];
        const specs = info.params;
        const set = (i, value) => {
            const spec = specs[i];
            const index = typeof value === 'string' && spec.choices ? spec.choices.indexOf(value) : -1;
            list[i] = index >= 0 ? index : value;
            if (typeof list[i] !== 'number') {
                throw sourceError(id, info.name, `parameter ${spec.name} is ${show(value)}, which is not a number${spec.choices ? ` nor one of ${spec.choices.join(', ')}` : ''}`);
            }
        };
        if (Array.isArray(given)) {
            if (given.length > specs.length)
                throw sourceError(id, info.name, `${given.length} parameters given, but it takes at most ${specs.length}`, 2);
            given.forEach((value, i) => set(i, value));
        }
        else if (given != null) {
            if (typeof given !== 'object')
                throw sourceError(id, info.name, `the parameters ${show(given)} are not an object such as { length: 14 }`);
            for (const [key, value] of Object.entries(given)) {
                const i = specs.findIndex((spec) => spec.name === key);
                if (i < 0) {
                    throw sourceError(id, info.name, `there is no parameter ${show(key)}; its parameters are ${specs.map((s) => s.name).join(', ') || 'none'}`, 2);
                }
                set(i, value);
            }
        }
        list.forEach((value, i) => {
            const spec = specs[i];
            const what = `parameter ${i} (${spec.name}) is ${value}, but it must be`;
            if (!Number.isFinite(value))
                throw sourceError(id, info.name, `${what} a finite number`, 3);
            if (spec.integer && !Number.isInteger(value))
                throw sourceError(id, info.name, `${what} a whole number`, 5);
            if (value < spec.min || value > spec.max) {
                const range = spec.choices ? `one of ${spec.choices.map((c, k) => `${k} (${c})`).join(', ')}` : `between ${spec.min} and ${spec.max}`;
                throw sourceError(id, info.name, `${what} ${range}`, 4);
            }
        });
        return list;
    }
    customParams(id, def, given, base) {
        const values = { ...base };
        if (given == null)
            return values;
        if (typeof given !== 'object' || Array.isArray(given))
            throw sourceError(id, def.name, `the parameters ${show(given)} are not an object`);
        for (const [key, value] of Object.entries(given)) {
            if (!def.params || !(key in def.params)) {
                throw sourceError(id, def.name, `there is no parameter ${show(key)}; its parameters are ${Object.keys(def.params ?? {}).join(', ') || 'none'}`, 2);
            }
            if (!Number.isFinite(value))
                throw sourceError(id, def.name, `parameter ${key} is ${show(value)}, but it must be a finite number`, 3);
            values[key] = value;
        }
        return values;
    }
    defaultColor(source, k) {
        const place = (source.seq + k) % 8;
        return this.colors[19 + place] ?? PLOT_COLORS[this.host.theme() === THEME_LIGHT ? 1 : 0][place];
    }
    plotColor(source, plot) {
        const role = source.roles[plot];
        if (source.custom)
            return source.custom[2 * plot + 1];
        if (source.compare)
            return source.compare.rgba;
        if (role === -2)
            return this.colors[18] ?? LEVEL_COLORS[this.host.theme() === THEME_LIGHT ? 1 : 0];
        if (role >= 0) {
            const alpha = source.plots[plot].startsWith('cloud') ? 0x33 : 0x1f;
            return ((((source.styles[role]?.rgba ?? this.defaultColor(source, role)) & ~0xff) | alpha) >>> 0);
        }
        if (role === -3)
            return this.defaultColor(source, source.roles.filter((r, k) => r === -1 || (r === -3 && k < plot)).length);
        return this.defaultColor(source, plot);
    }
    displayed() {
        const mirror = this.host.mirror;
        if (this.shownFor === mirror.version)
            return this.shown;
        const base = periodOfMs(mirror.ms);
        if (this.rowsFor !== mirror.loads || !Array.isArray(mirror.bars)) {
            this.rows = rowsOf(mirror.bars);
            this.rowsFor = mirror.loads;
            mirror.from = -Infinity;
            if (mirror.interval && !builds(periodOf(mirror.interval), base))
                mirror.interval = undefined;
        }
        const rows = Array.isArray(mirror.bars) ? mirror.bars : this.rows;
        const period = mirror.interval ? periodOf(mirror.interval) : base;
        const clock = new Clock(mirror.zone, mirror.session);
        const from = mirror.from;
        mirror.from = Infinity;
        this.shownFor = mirror.version;
        let changed;
        if (!builds(period, base) || (period[0] === base[0] && period[1] === base[1])) {
            this.shown = rows;
            changed = from === -Infinity ? 0 : lowerBound(rows, from);
        }
        else {
            const start = from === -Infinity ? -Infinity : clock.start(period, from);
            const shown = from === -Infinity ? [] : this.shown;
            changed = from === -Infinity ? 0 : lowerBound(shown, start);
            shown.length = changed;
            this.shown = combine(rows, start === -Infinity ? 0 : lowerBound(rows, start), shown, period, clock);
        }
        this.changedAt = Math.min(this.changedAt, changed);
        return this.shown;
    }
    barsAt(cursor, subMs) {
        const shown = this.displayed();
        if (cursor === null)
            return shown;
        const mirror = this.host.mirror;
        const rows = barsAtCursor(Array.isArray(mirror.bars) ? mirror.bars : this.rows, cursor, mirror.ms, subMs);
        const base = periodOfMs(mirror.ms);
        const period = mirror.interval ? periodOf(mirror.interval) : base;
        if (!builds(period, base) || (period[0] === base[0] && period[1] === base[1]))
            return rows;
        return combine(rows, 0, [], period, new Clock(mirror.zone, mirror.session));
    }
    compute(source, first) {
        const def = source.def;
        const bars = this.shown;
        const lookback = def.lookback;
        const from = first > 0 && lookback !== undefined && lookback >= 0 ? Math.max(0, first - Math.ceil(lookback)) : 0;
        let columns;
        try {
            columns = def.compute(from > 0 ? bars.slice(from) : bars, { ...source.values });
            if (!Array.isArray(columns))
                throw new Error(`compute returned ${show(columns)}, not one column per plot`);
        }
        catch (error) {
            this.host.error(sourceError(source.id, def.name, `compute failed: ${error instanceof Error ? error.message : String(error)}`));
            return;
        }
        def.plots.forEach((_, plot) => {
            const column = columns[plot];
            for (let start = first; start < bars.length || start === first; start += CHUNK) {
                const values = new Float64Array(Math.max(0, Math.min(CHUNK, bars.length - start)));
                for (let i = 0; i < values.length; i++) {
                    const value = column?.[start - from + i];
                    values[i] = typeof value === 'number' && Number.isFinite(value) ? value : NaN;
                }
                if (values.length > 0) {
                    this.host.command(setPlotDataLength(values.length), 'SetPlotData', (view, at) => writeSetPlotData(view, at, source.id, plot, start, values));
                }
                if (start >= bars.length)
                    break;
            }
        });
    }
    async loadCompare(source) {
        const compare = source.compare;
        const token = ++compare.token;
        compare.unsubscribe?.();
        compare.unsubscribe = undefined;
        const context = this.host.feed();
        const symbol = compare.symbol;
        try {
            if (!context)
                throw new Error(`addCompare(${show(symbol)}) needs a feed: pass one to createChart or setFeed, or pass bars`);
            const { feed } = context;
            const info = await feed.resolveSymbol(symbol);
            if (token !== compare.token)
                return;
            const display = parseInterval(context.interval);
            const base = display && Array.isArray(info?.baseIntervals) ? chooseBase(display, info.baseIntervals) : undefined;
            if (!base)
                throw new Error(`${symbol} has no interval that ${context.interval} can be built from`);
            compare.baseName = info.baseIntervals.find((name) => {
                const parsed = parseInterval(name);
                return parsed?.unit === base.unit && parsed.count === base.count;
            });
            compare.ms = intervalMs(base);
            compare.bars = [];
            compare.noMore = false;
            compare.unsubscribe = feed.subscribe({ symbol, interval: compare.baseName }, (data) => {
                if (token === compare.token)
                    this.liveCompare(compare, data);
            });
            await this.pageCompare(source, token);
        }
        catch (error) {
            if (token === compare.token)
                this.host.error(sourceError(source.id, source.label, error instanceof Error ? error.message.replace(/^nxaiTick: /, '') : String(error)));
        }
    }
    async pageCompare(source, token = source.compare.token) {
        const compare = source.compare;
        const context = this.host.feed();
        if (!context || compare.paging)
            return;
        compare.paging = true;
        try {
            for (let page = 0; page < COMPARE_PAGES && !compare.noMore; page++) {
                const oldest = this.displayed()[0]?.time ?? Infinity;
                const first = compare.bars[0]?.time;
                if (first !== undefined && first <= oldest)
                    break;
                const result = await context.feed.getBars({
                    symbol: compare.symbol,
                    interval: compare.baseName,
                    ...(first === undefined ? {} : { before: first }),
                    limit: COMPARE_PAGE,
                });
                if (token !== compare.token)
                    return;
                const bars = clean(Array.isArray(result?.bars) ? result.bars : []).filter((bar) => first === undefined || bar.time < first);
                compare.noMore = result?.noMore === true || bars.length === 0;
                compare.bars = first === undefined ? merge(bars, compare.bars) : bars.concat(compare.bars);
                compare.dirty = true;
                this.host.schedule();
            }
        }
        catch (error) {
            if (token === compare.token)
                this.host.error(sourceError(source.id, source.label, error instanceof Error ? error.message : String(error)));
        }
        finally {
            if (token === compare.token)
                compare.paging = false;
        }
    }
    liveCompare(compare, data) {
        if (data === null || typeof data !== 'object')
            return;
        const bars = compare.bars;
        const last = bars[bars.length - 1];
        if (typeof data.open === 'number') {
            const [bar] = clean([data]);
            if (!bar || (last && bar.time < last.time))
                return;
            if (last?.time === bar.time)
                bars[bars.length - 1] = bar;
            else
                bars.push(bar);
        }
        else {
            const { time, price } = data;
            if (!Number.isFinite(time) || !Number.isFinite(price) || compare.ms <= 0 || (last && time < last.time))
                return;
            const start = Math.floor(time / compare.ms) * compare.ms;
            const size = data.size ?? 0;
            if (last && start <= last.time) {
                bars[bars.length - 1] = { ...last, high: Math.max(last.high, price), low: Math.min(last.low, price), close: price, volume: (last.volume ?? 0) + size };
            }
            else {
                bars.push({ time: start, open: price, high: price, low: price, close: price, volume: size });
            }
        }
        compare.dirty = true;
        this.host.schedule();
    }
}
function merge(older, newer) {
    if (newer.length === 0)
        return older;
    return older.filter((bar) => bar.time < newer[0].time).concat(newer);
}
export { parseColor } from './color.js';
function combine(rows, first, shown, period, clock) {
    for (let i = first; i < rows.length; i++) {
        const bar = rows[i];
        const time = clock.start(period, bar.time);
        const last = shown[shown.length - 1];
        if (last && last.time === time) {
            shown[shown.length - 1] = {
                time,
                open: last.open,
                high: Math.max(last.high, bar.high),
                low: Math.min(last.low, bar.low),
                close: bar.close,
                volume: (last.volume ?? 0) + (bar.volume ?? 0),
            };
        }
        else {
            shown.push({ ...bar, time, volume: bar.volume ?? 0 });
        }
    }
    return shown;
}
export function barsAtCursor(bars, cursor, barMs, subMs) {
    if (cursor === null)
        return bars;
    let end = 0;
    while (end < bars.length && bars[end].time <= cursor)
        end++;
    if (subMs > 0 && end > 0 && cursor < bars[end - 1].time + barMs - subMs)
        end--;
    return end === bars.length ? bars : bars.slice(0, end);
}
