import { Engine } from './engine.js';
import { realTimers } from './feed.js';
import { interval as parseIntervalName, intervalMs as nominalMs, parseInterval } from './interval.js';
import { resolveTimeZone, zoneTable } from './timezone.js';
import { DEFAULT_FONT_FAMILY, fontString, setFont } from './painter.js';
import { MODES, SIDES, numberOf, oneOf, paneRef, plotStyle, priceRange, rangeError, stylePairs, typeError, weightOf } from './checks.js';
import { show } from './color.js';
import { lineId, orderLineOf, positionLineOf, tradesOf } from './trading-lines.js';
import { CMD_SET_CALENDAR, CMD_SET_CROSSHAIR, CMD_SET_CROSSHAIR_MODE, CMD_SET_PRICE_AXIS_SIDE, CMD_SET_PRICE_PRECISION, CMD_SET_VISIBLE_RANGE, CURSOR_NAMES, EVENT_CROSSHAIR, EVENT_PANES_CHANGED, LAYER_COUNT, MAX_BARS, MOD_ALT, MOD_CONTROL, MOD_META, MOD_SHIFT, POINTER_CANCEL, POINTER_DOUBLE_CLICK, POINTER_DOWN, POINTER_LEAVE, POINTER_MOVE, POINTER_TYPE_MOUSE, POINTER_TYPE_PEN, POINTER_TYPE_TOUCH, POINTER_UP, PRICE_PRECISION_AUTO, SET_CHART_TYPE_LEN, SET_CHART_TYPE_PARAMS_LEN, barCount, readCrosshair, readPanes, THEME_DARK, THEME_LIGHT, UNIT_MONTH, UNIT_WEEK, viewLength, writeSetChartType, writeView, } from './protocol.js';
export { ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT, BASELINE_ALPHABETIC, BASELINE_BOTTOM, BASELINE_MIDDLE, BASELINE_TOP, CMD_FIT, CMD_INVALIDATE, CMD_PREPEND_BARS, CMD_SET_FEED_STATE, CMD_SET_INTERVAL, CMD_SET_SYMBOL, CMD_SET_TIME_ZONE, CMD_TICK, CMD_UPDATE_BARS, CMD_POINTER, CMD_RESIZE, CMD_SET_BARS, CMD_SET_THEME, CMD_TEXT_METRICS, CMD_WHEEL, CURSOR_NAMES, DASH_DASHED, DASH_DOTTED, DASH_SOLID, DRAW_CLIP_CLEAR, DRAW_CLIP_SET, DRAW_LAYER, DRAW_LINES, DRAW_RECT_BATCH, DRAW_TEXT, EVENT_CROSSHAIR, EVENT_CURSOR, EVENT_MEASURE_TEXT, EVENT_NEED_HISTORY, EVENT_RANGE_CHANGED, FEED_ENDED, FEED_LIVE, FEED_RECONNECTING, FEED_STALE, PREPEND_NO_MORE, SET_FEED_STATE_LEN, SET_INTERVAL_LEN, TICK_LEN, UNIT_DAY, UNIT_HOUR, UNIT_MINUTE, UNIT_MONTH, UNIT_SECOND, UNIT_WEEK, barsUpdateLength, setSymbolLength, setTimeZoneLength, writeBarsUpdate, writeSetFeedState, writeSetInterval, writeSetSymbol, writeSetTimeZone, writeTick, FIT_LEN, HEADER_LEN, INVALIDATE_LEN, INVALIDATE_TEXT, LAYER_BASE, LAYER_COUNT, LAYER_DRAWINGS, LAYER_OVERLAY, LAYER_REPAINT, MAX_BARS, MAX_INPUT_LEN, MOD_ALT, MOD_CONTROL, MOD_META, MOD_SHIFT, POINTER_CANCEL, POINTER_DOUBLE_CLICK, POINTER_DOWN, POINTER_LEAVE, POINTER_LEN, POINTER_MOVE, POINTER_TYPE_MOUSE, POINTER_TYPE_PEN, POINTER_TYPE_TOUCH, POINTER_UP, PRICE_PRECISION_AUTO, PROTOCOL_VERSION, RESIZE_LEN, SET_THEME_LEN, STATUS_NAMES, THEME_DARK, THEME_LIGHT, WHEEL_LEN, barCount, pad8, readCrosshair, readEvents, readPanes, viewLength, writeView, CMD_SET_VISIBLE_RANGE, CMD_SET_PRICE_RANGE, CMD_SET_PRICE_PRECISION, CMD_SET_CALENDAR, CMD_SET_PRICE_AXIS_SIDE, CMD_SET_CROSSHAIR, CMD_SET_CROSSHAIR_MODE, EVENT_PANES_CHANGED, setBarsLength, statusName, textMetricsLength, writeFit, writeInvalidate, writePointer, writeResize, writeSetBars, writeSetTheme, writeTextMetrics, writeWheel, } from './protocol.js';
export { DEFAULT_FONT_FAMILY, fontString, paint } from './painter.js';
export { Engine } from './engine.js';
export { chooseBase, divides, intervalMs, intervalName, parseInterval } from './interval.js';
export { offsetAt, resolveTimeZone, zoneTable } from './timezone.js';
const WRAPPER_CSS = 'position:relative;display:block;width:100%;height:100%;contain:size;overflow:hidden;' +
    'touch-action:none;user-select:none;-webkit-user-select:none;-webkit-touch-callout:none;' +
    '-webkit-tap-highlight-color:transparent;cursor:default';
const CANVAS_CSS = 'position:absolute;left:0;top:0;display:block;width:100%;height:100%;font-variant-numeric:tabular-nums';
const WHEEL_LINE = 16;
const MAX_WIDTHS = 8192;
const CHART_TYPES = 'candles,hollow-candles,bars,line,step-line,area,baseline,high-low,columns,heikin-ashi,renko,kagi,line-break,point-figure'.split(',');
const TYPE_OPTIONS = ['box,wicks', 'reversal', 'lines', 'box,reversal'];
function chartParams(type, name, options) {
    const given = (options ?? {});
    const allowed = (TYPE_OPTIONS[type - 10] ?? '').split(',');
    const fail = (key, value, rule) => {
        throw rangeError(`${name} ${key} ${show(value)} is not ${rule}`);
    };
    for (const key in given)
        if (given[key] !== undefined && !allowed.includes(key))
            fail('option', key, `one of: ${allowed}`);
    if (type < 10)
        return undefined;
    const num = (key, value, max, whole, missing) => value === undefined && missing !== undefined
        ? missing
        : typeof value === 'number' && value > 0 && value <= max && (!whole || Number.isInteger(value))
            ? value
            : fail(key, value, whole ? `a whole number from 1 to ${max}` : `a number above 0${max < 1e300 ? ` and at most ${max}` : ', finite'}`);
    const size = (key, value) => value === undefined
        ? [1, 0, 14]
        : typeof value !== 'object' || !value
            ? [0, num(key, value, Number.MAX_VALUE, false), 0]
            : 'atr' in value
                ? [1, 0, num(`${key}.atr`, value.atr, 500, true)]
                : type === 11 && 'percent' in value
                    ? [2, num(`${key}.percent`, value.percent, 100, false), 0]
                    : fail(key, value, `a price or { atr: length }${type === 11 ? ' or { percent }' : ''}`);
    return type === 10
        ? [...size('box', given.box), given.wicks ? 1 : 0]
        : type === 11
            ? [...size('reversal', given.reversal), 0]
            : type === 12
                ? [0, 0, num('lines', given.lines, 10, true, 3), 0]
                : [0, num('box', given.box, Number.MAX_VALUE, false, 1), num('reversal', given.reversal, 10, true, 3), 0];
}
const POINTER_TYPES = {
    mouse: POINTER_TYPE_MOUSE,
    touch: POINTER_TYPE_TOUCH,
    pen: POINTER_TYPE_PEN,
};
function devicePixelRatio() {
    const dpr = globalThis.devicePixelRatio;
    return Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
}
const oneOfNames = (names, value, what) => names[oneOf(names, value, what)];
const msOf = (value) => Math.round(value instanceof Date ? value.getTime() : typeof value === 'number' ? value : NaN);
const hex = (rgba) => '#' + (rgba >>> 0).toString(16).padStart(8, '0');
function msName(ms) {
    for (const [unit, length] of [['d', DAY_MS], ['h', 3_600_000], ['m', 60_000], ['s', 1000]]) {
        if (ms % length === 0 && ms / length <= 999)
            return `${ms / length}${unit}`;
    }
    return undefined;
}
function themeNumber(theme) {
    if (theme === 'dark')
        return THEME_DARK;
    if (theme === 'light')
        return THEME_LIGHT;
    throw rangeError(`theme ${show(theme)} is not 'dark' or 'light'`);
}
function barsInterval(interval) {
    if (typeof interval === 'number' && Number.isSafeInteger(interval) && interval > 0)
        return [interval];
    if (typeof interval === 'string') {
        const parsed = parseInterval(interval);
        if (parsed)
            return parsed.unit === UNIT_MONTH ? [DAY_MS, parsed] : [nominalMs(parsed)];
    }
    throw (typeof interval === 'string' ? rangeError : typeError)(`interval ${show(interval)} is not a whole number of milliseconds above 0, ` +
        `nor a count and a unit (s, m, h, d, w, M) such as '1s', '15m', '4h', '1d', '1w' or '1M'`);
}
function precisionNumber(precision) {
    if (precision === undefined)
        return PRICE_PRECISION_AUTO;
    if (typeof precision === 'number' && Number.isInteger(precision) && precision >= 0 && precision <= 12) {
        return precision;
    }
    throw (typeof precision === 'number' ? rangeError : typeError)(`pricePrecision ${show(precision)} is not a whole number from 0 to 12`);
}
const COLUMNS = ['time', 'open', 'high', 'low', 'close'];
function checkBars(bars) {
    const rows = Array.isArray(bars) ? bars : undefined;
    const columns = bars;
    let count;
    if (rows) {
        count = rows.length;
    }
    else {
        if (bars === null || typeof bars !== 'object') {
            throw typeError('setData needs an array of bars, or columns { time, open, high, low, close, volume }');
        }
        for (const name of COLUMNS) {
            if (typeof columns[name]?.length !== 'number')
                throw typeError(`the ${name} column is missing`);
        }
        count = columns.time.length;
        for (const name of [...COLUMNS, 'volume']) {
            const column = columns[name];
            if (column != null && column.length !== count) {
                throw rangeError(`the ${name} column has ${column.length} values and the time column has ${count}`);
            }
        }
    }
    if (count > MAX_BARS) {
        throw rangeError(`${count} bars are more than one call to setData takes (${MAX_BARS})`);
    }
    const notFinite = (i, name, value) => typeError(`bar ${i} has ${name} ${show(value)}, which is not a finite number`);
    const volumes = columns.volume;
    let previous = 0;
    for (let i = 0; i < count; i++) {
        let time, open, high, low, close, volume;
        if (rows) {
            const bar = rows[i];
            if (bar === null || typeof bar !== 'object')
                throw typeError(`bar ${i} is ${show(bar)}, not a bar`);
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
        if (!Number.isFinite(time))
            throw notFinite(i, 'time', time);
        if (!Number.isSafeInteger(time)) {
            throw rangeError(`bar ${i} has time ${time}, which is not a whole number of milliseconds`);
        }
        if (i > 0 && time <= previous) {
            throw rangeError(`bar ${i} has time ${time}, which is not after the time of bar ${i - 1} (${previous})`);
        }
        previous = time;
        if (!Number.isFinite(open))
            throw notFinite(i, 'open', open);
        if (!Number.isFinite(high))
            throw notFinite(i, 'high', high);
        if (!Number.isFinite(low))
            throw notFinite(i, 'low', low);
        if (!Number.isFinite(close))
            throw notFinite(i, 'close', close);
        if (!Number.isFinite(volume))
            throw notFinite(i, 'volume', volume);
    }
    return count;
}
function medianGap(bars, count) {
    if (count < 2)
        return 60_000;
    const rows = Array.isArray(bars) ? bars : undefined;
    const times = bars.time;
    const gaps = new Float64Array(count - 1);
    let previous = rows ? rows[0].time : times[0];
    for (let i = 1; i < count; i++) {
        const time = rows ? rows[i].time : times[i];
        gaps[i - 1] = time - previous;
        previous = time;
    }
    gaps.sort();
    return gaps[(count - 2) >> 1];
}
function copyBars(bars) {
    if (Array.isArray(bars))
        return bars.map((bar) => ({ ...bar }));
    const columns = bars;
    return {
        time: Float64Array.from(columns.time),
        open: Float64Array.from(columns.open),
        high: Float64Array.from(columns.high),
        low: Float64Array.from(columns.low),
        close: Float64Array.from(columns.close),
        volume: columns.volume ? Float64Array.from(columns.volume) : null,
    };
}
const timeAt = (bars, i) => Array.isArray(bars) ? bars[i].time : bars.time[i];
let feedModule;
const controllerModule = () => (feedModule ??= import('./controller.js'));
const SECONDS_HINT = 100_000_000_000;
const DAY_MS = 86_400_000;
const EVENT_NAMES = 'range,feedState,error,drawing:created,drawing:changed,drawing:removed,drawing:rejected,selection,tool,alert,signal:click,crosshair,replay,order:drag,order:cancel,position:close,position:drag,position:moving,trade:click,order:moving,layout,indicator:added,indicator:removed,pane:changed'.split(',');
const LAYOUT_EVENTS = 'drawing:created,drawing:changed,drawing:removed,indicator:added,indicator:removed,indicator:changed,pane:changed'.split(',');
const CALENDARS = ['gregorian', 'jalali'];
const SIDE_NAMES = SIDES;
const COLOR_NAMES = 'background,grid,text,border,up,down,volumeUp,volumeDown,crosshair,crosshairLabel,crosshairText,lastPriceText,title,notice,line,area,baselineUp,baselineDown,level'.split(',');
const TRADING_COLORS = ['buy', 'sell', 'profit', 'loss'];
const PALETTES = [
    '0f131aff1d2430ff9ba6b7ff2c3646ff34c98efff2637eff34c98e59f2637e598a96a8ff3b475bfff3f6faff0b0e13ffd5dce6ffc9a25bff4c8df6ff4c8df63334c98e33f2637e339ba6b799f5a524ff4c8df6ffb07cf6ff2ec4d6ffec6fc0ff9cd34bfff0803cffc8d0dcff3b82f6ffef5350ff34c98efff2637eff',
    'fbfcfdffe8ecf1ff556070ffc9d0daff0a8f66ffd63a57ff0a8f6659d63a57596b7686ff2e3847ffffffffffffffffff1f2733ff9a6a1cff2563ebff2563eb260a8f6626d63a572655607099d97706ff2563ebff7c3aedff0891b2ffdb2777ff65a30dffea580cff475569ff2563ebffdc2626ff0a8f66ffd63a57ff',
];
const AUTO_SCALE = { mode: 'normal', auto: true, from: 0, to: 0 };
const VIEW_NAMES = 'SetVisibleRange,SetPriceRange,SetPricePrecision,SetCalendar,SetPriceAxisSide,SetCrosshair,SetCrosshairMode'.split(',');
const CROSSHAIR_MODES = ['normal', 'magnet', 'hidden'];
const SHOT_TYPES = ['image/png', 'image/jpeg', 'image/webp'];
let layoutModule;
let studiesModule;
let drawingsModule;
let signalsModule;
let replayModule;
let tradingModule;
let detectModule;
const customs = new Map();
export function registerIndicator(definition) {
    const name = definition?.name;
    if (typeof name !== 'string' || typeof definition.compute !== 'function' || customs.has(name)) {
        throw (typeof name === 'string' && typeof definition.compute === 'function' ? rangeError : typeError)(`indicator ${show(name)} is taken, or is not a name with a compute function`);
    }
    customs.set(name, definition);
}
async function wasmSource(option) {
    const value = await (option ?? new URL('./nxt.wasm', import.meta.url));
    if (typeof value === 'string' || value instanceof URL) {
        if (typeof fetch !== 'function')
            throw new Error(`nxaiTick: cannot fetch ${value}: there is no fetch`);
        const response = await fetch(value);
        if (!response.ok)
            throw new Error(`nxaiTick: could not load the core from ${value} (HTTP ${response.status})`);
        return response;
    }
    return value;
}
export function createChart(container, options = {}) {
    if (typeof document === 'undefined' ||
        typeof ResizeObserver === 'undefined' ||
        typeof requestAnimationFrame === 'undefined') {
        throw typeError('createChart needs a browser: document, ResizeObserver and requestAnimationFrame');
    }
    if (!container || typeof container.appendChild !== 'function') {
        throw typeError('createChart needs a container element');
    }
    options ??= {};
    let theme = themeNumber(options.theme ?? 'dark');
    const initialTheme = theme;
    const fontFamily = options.fontFamily ?? DEFAULT_FONT_FAMILY;
    if (typeof fontFamily !== 'string' || fontFamily.trim() === '') {
        throw typeError(`fontFamily ${show(fontFamily)} is not a CSS font family`);
    }
    const fonts = [fontFamily];
    if (options.onFrame != null && typeof options.onFrame !== 'function') {
        throw typeError(`onFrame ${show(options.onFrame)} is not a function`);
    }
    let zone = resolveTimeZone(options.timeZone ?? 'UTC');
    let ownZone = options.timeZone !== undefined;
    for (const key of ['initialBars', 'pageBars', 'staleAfterMs']) {
        const value = options[key];
        if (value !== undefined && !(Number.isSafeInteger(value) && value > 0)) {
            throw (typeof value === 'number' ? rangeError : typeError)(`${key} ${show(value)} is not a whole number above 0`);
        }
    }
    if (options.feed != null)
        checkFeed(options.feed);
    if (options.interval !== undefined)
        parseIntervalName(options.interval);
    if (options.worker != null && typeof options.worker !== 'boolean')
        throw typeError(`worker ${show(options.worker)} is not true or false`);
    if (options.calendar !== undefined)
        oneOf(CALENDARS, options.calendar, 'calendar');
    if (options.priceAxis !== undefined)
        oneOf(SIDES, options.priceAxis, 'price axis side');
    if (options.precision !== undefined && options.precision !== 'auto')
        precisionNumber(options.precision);
    if (options.crosshairMode !== undefined)
        oneOf(CROSSHAIR_MODES, options.crosshairMode, 'crosshair mode');
    const list = options.workerPaint === 'page';
    const remote = !!options.worker &&
        typeof Worker === 'function' &&
        typeof OffscreenCanvas === 'function' &&
        typeof HTMLCanvasElement === 'function' &&
        'transferControlToOffscreen' in HTMLCanvasElement.prototype;
    const wrapper = document.createElement('div');
    wrapper.style.cssText = WRAPPER_CSS;
    const webgl = options.renderer === 'webgl';
    const canvases = [];
    const surfaces = [];
    let glCanvas = webgl && !remote ? document.createElement('canvas') : undefined;
    let gl;
    const addLayers = () => {
        for (let layer = 0; layer < (glCanvas ? 1 : LAYER_COUNT); layer++) {
            const canvas = glCanvas ?? document.createElement('canvas');
            canvas.style.cssText = CANVAS_CSS;
            if (!glCanvas && (!remote || list)) {
                const ctx = canvas.getContext('2d');
                if (!ctx)
                    throw new Error('nxaiTick: 2D canvas is not available');
                surfaces.push(ctx);
            }
            wrapper.appendChild(canvas);
            canvases.push(canvas);
        }
    };
    addLayers();
    let engine;
    let destroyed = false;
    const waiting = [];
    let gate;
    let loading = 0;
    const withEngine = (action) => {
        if (destroyed)
            return;
        if (gate)
            gate.push(() => withEngine(action));
        else if (engine)
            action(engine);
        else
            waiting.push(() => action(engine));
    };
    const handlers = new Map();
    let layoutDirty = false;
    let quiet = 0;
    const changed = () => {
        if (layoutDirty || quiet)
            return;
        layoutDirty = true;
        queueMicrotask(() => {
            layoutDirty = false;
            if (!destroyed)
                emit('layout', undefined);
        });
    };
    const emit = (name, value) => {
        if (LAYOUT_EVENTS.includes(name))
            changed();
        const set = handlers.get(name);
        if (!set || set.size === 0)
            return false;
        for (const handler of [...set]) {
            try {
                handler(value);
            }
            catch (error) {
                if (name !== 'error')
                    reportError(error);
                else
                    console.error(error);
            }
        }
        return true;
    };
    const reportError = (error) => {
        const value = error instanceof Error ? error : new Error(String(error));
        if (!emit('error', value))
            console.error(value);
    };
    const widths = new Map();
    let widthCount = 0;
    let spare;
    const measure = (font, size, text) => {
        const key = fontString(fonts, font, size);
        let width = widths.get(key)?.get(text);
        if (width === undefined) {
            if (widthCount >= MAX_WIDTHS) {
                widths.clear();
                widthCount = 0;
            }
            const measurer = (surfaces[0] ?? (spare ??= document.createElement('canvas').getContext('2d')));
            setFont(measurer, fonts, font, size);
            width = measurer.measureText(text).width;
            let byText = widths.get(key);
            if (!byText)
                widths.set(key, (byText = new Map()));
            byText.set(text, width);
            widthCount++;
        }
        return width;
    };
    let controller;
    let pending;
    let feed;
    let symbol = options.symbol;
    let shown = options.interval ?? '1m';
    let current;
    let typeName = 'candles';
    let typeOptions;
    let zoneName = options.timeZone;
    let calendar = 'gregorian';
    let axisSide = 'right';
    let precision = 'auto';
    let crosshair = 'normal';
    let lastRange = null;
    let paneStates = [{ id: 0, weight: 3, right: AUTO_SCALE, left: AUTO_SCALE }];
    const mirror = { bars: [], ms: 60_000, zone: [], session: 0, version: 0, from: Infinity, loads: 0 };
    const touch = (from) => {
        mirror.version++;
        mirror.from = Math.min(mirror.from, from);
    };
    let studies;
    let nextId = 1;
    const studyHost = {
        mirror,
        command: (len, name, write) => engine.command(len, name, write),
        error: (error) => reportError(error),
        theme: () => theme,
        feed: () => (controller && current ? { feed: current[0], interval: current[2] } : undefined),
        schedule: () => schedule(),
        emit: (name, value) => queueMicrotask(() => !destroyed && emit(name, value)),
    };
    const lazily = (get, load) => {
        let started = false;
        return (action, missing) => {
            if (destroyed)
                return missing?.();
            if (!get() && !started) {
                started = true;
                gate ??= [];
                loading++;
                load()
                    .catch(reportError)
                    .finally(() => {
                    started = false;
                    if (--loading)
                        return;
                    const held = gate;
                    gate = undefined;
                    for (const run of held)
                        run();
                    schedule();
                });
            }
            command(() => {
                const part = get();
                if (part)
                    action(part);
                else
                    missing?.();
            });
        };
    };
    const withStudies = lazily(() => studies, () => (studiesModule ??= import('./studies.js')).then((module) => {
        if (!destroyed)
            studies = new module.Studies(studyHost);
    }, (error) => {
        studiesModule = undefined;
        throw error;
    }));
    let drawings;
    let signals;
    let detector;
    const moduleHost = { command: (...a) => command((e) => e.command(...a)), emit: emit, error: reportError };
    const loadDrawings = () => (drawingsModule ??= import('./drawings.js')).then((module) => {
        if (!destroyed)
            drawings ??= new module.ChartDrawings({ ...moduleHost, wrapper, seen });
    }, (error) => {
        drawingsModule = undefined;
        throw error;
    });
    const withDrawings = lazily(() => drawings, loadDrawings);
    const withSignals = lazily(() => signals, () => loadDrawings()
        .then(() => (signalsModule ??= import('./signals.js')))
        .then((module) => {
        if (!destroyed)
            signals = new module.ChartSignals({
                ...moduleHost,
                add: (...args) => drawingApi.add(...args),
                detect: (kinds, from, to, sensitivity) => new Promise((resolve, reject) => withStudies((s) => {
                    const on = replay && replay.state.mode !== 'off';
                    const bars = s.barsAt(on ? replay.state.cursor : null, on ? replay.subMs : 0);
                    (detector ??= (detectModule ??= import('./detect.js')).then((m) => m.Detector.load(options.detectWasm ?? new URL('./nxt-detect.wasm', import.meta.url))))
                        .then((d) => d.run(bars, kinds, from, to, sensitivity))
                        .then(resolve, (error) => {
                        detector = undefined;
                        reject(error);
                    });
                }, () => reject(new Error('nxaiTick: the studies module did not load, so detect cannot read the bars')))),
            });
    }, (error) => {
        signalsModule = undefined;
        throw error;
    }));
    const forward = (method, id, via = withDrawings) => (...args) => via((d) => d.run(method, id, args));
    const toSignals = (method, id) => forward(method, id, withSignals);
    let replay;
    const withReplay = lazily(() => replay, () => (replayModule ??= import('./replay.js')).then((module) => {
        if (!destroyed)
            replay = new module.ChartReplay({
                ...moduleHost,
                queue: (len, name, write) => engine.command(len, name, write),
                schedule: () => schedule(),
                frame: () => {
                    try {
                        frame();
                    }
                    catch (error) {
                        reportError(error);
                    }
                },
                now,
                bars: () => [barCount(mirror.bars), mirror.ms],
                feed: () => (controller && current?.[1] !== undefined ? { feed: current[0], symbol: current[1] } : undefined),
            });
    }, (error) => {
        replayModule = undefined;
        throw error;
    }));
    const values = (id, options) => new Promise((resolve, reject) => withReplay((r) => (id === 0 && barCount(mirror.bars) === 0 ? resolve([[], [], [], [], []]) : r.values(id, options, resolve, reject)), () => reject(new Error(destroyed ? 'nxaiTick: the chart was destroyed before the values came' : 'nxaiTick: the replay module did not load, so values cannot be read'))));
    const replayApi = {
        get state() {
            return replay?.state ?? { mode: 'off', cursor: null, index: -1, speed: 1, subBars: false, picking: false };
        },
    };
    for (const method of 'start,stop,play,pause,step,back,seek,pick'.split(','))
        replayApi[method] = forward(method, undefined, withReplay);
    let trading;
    const withTrading = lazily(() => trading, () => (tradingModule ??= import('./trading.js')).then((module) => {
        if (!destroyed)
            trading = new module.ChartTrading(moduleHost);
    }, (error) => {
        tradingModule = undefined;
        throw error;
    }));
    const tradingApi = {};
    const dragLine = (id, line = 'order') => lineId(id, `${['order', 'position'][oneOf(['order', 'position'], line, 'line')]} line`);
    const checks = {
        setOrder: orderLineOf,
        setPosition: positionLineOf,
        setTrades: tradesOf,
        removeOrder: (id) => lineId(id, 'order line'),
        removePosition: (id) => lineId(id, 'position line'),
        acceptDrag: dragLine,
        rejectDrag: dragLine,
    };
    for (const method of 'setOrder,removeOrder,setPosition,removePosition,setTrades,clear,acceptDrag,rejectDrag'.split(',')) {
        const send = forward(method, undefined, withTrading);
        tradingApi[method] = (...args) => {
            checks[method]?.(...args);
            send(...args.map((arg) => (Array.isArray(arg) ? [...arg] : arg && typeof arg === 'object' ? { ...arg } : arg)));
        };
    }
    let nextAlert = 1;
    const drawingHandle = (id) => {
        const handle = {
            id,
            setAlert(options) {
                const alert = options?.id ?? nextAlert;
                if (alert >= nextAlert && alert < 0xffffffff)
                    nextAlert = alert + 1;
                toSignals('setAlert', id)(options, alert);
                return alert;
            },
        };
        for (const method of 'update,remove,lock,hide,select,toFront,toBack'.split(','))
            handle[method] = forward(method, id);
        return handle;
    };
    let nextDrawing = 1;
    const seen = (id) => {
        if (Number.isInteger(id) && id >= nextDrawing && id < 0x80000000)
            nextDrawing = id + 1;
    };
    const drawingApi = {
        get: drawingHandle,
        add(...args) {
            const id = args[3]?.id ?? nextDrawing;
            seen(id);
            forward('add', id)(...args);
            return drawingHandle(id);
        },
        import(json, options) {
            try {
                for (const d of (typeof json === 'string' ? JSON.parse(json) : json)?.drawings)
                    seen(d?.id);
            }
            catch {
            }
            forward('import')(json, options);
        },
        export: () => new Promise((resolve, reject) => withDrawings((d) => d.export(resolve, reject))),
        removeAlert: toSignals('removeAlert'),
        addDetected: (found, style) => found.map((c) => c.add(typeof style === 'function' ? style(c) : style)),
    };
    for (const method of 'setTool,remove,clear,undo,redo,setMagnet,setDefaults'.split(','))
        drawingApi[method] = forward(method);
    const signalApi = {};
    for (const method of 'setMap,set,clear'.split(','))
        signalApi[method] = toSignals(method);
    const host = {
        surfaces,
        fonts,
        measure,
        cursor: (cursor) => {
            wrapper.style.cursor = CURSOR_NAMES[cursor];
        },
        needHistory: (before, count) => {
            void controller?.needHistory(before, count);
        },
        rangeChanged: (from, to, firstIndex, lastIndex) => {
            studies?.rangeChanged(from, to, firstIndex, lastIndex);
            emit('range', (lastRange = { from, to, firstIndex, lastIndex }));
        },
        sourceError: (id, code, message) => studies?.sourceError(id, code, message),
        error: reportError,
        painted: (ms) => onFrame?.(ms),
        event: (...args) => {
            if (args[0] === EVENT_CROSSHAIR) {
                const bar = readCrosshair(...args.slice(1));
                queueMicrotask(() => emit('crosshair', bar));
            }
            if (args[0] === EVENT_PANES_CHANGED) {
                const panes = (paneStates = readPanes(...args.slice(1)));
                queueMicrotask(() => emit('pane:changed', panes));
            }
            drawings?.event(...args);
            signals?.event(...args);
            replay?.event(...args);
            trading?.event(...args);
        },
    };
    let sentWidth = Number.NaN;
    let sentHeight = Number.NaN;
    let sentDpr = Number.NaN;
    const sizeChanged = () => {
        const { width, height } = wrapper.getBoundingClientRect();
        return width !== sentWidth || height !== sentHeight || devicePixelRatio() !== sentDpr;
    };
    const syncSize = () => {
        const { width, height } = wrapper.getBoundingClientRect();
        const dpr = devicePixelRatio();
        if (width === sentWidth && height === sentHeight && dpr === sentDpr)
            return;
        if (!(width >= 0 && width < Infinity && height >= 0 && height < Infinity)) {
            throw new Error(`nxaiTick: the chart measures ${width} by ${height} CSS pixels, which is not a size`);
        }
        engine.resize(width, height, dpr);
        const pixelWidth = Math.round(width * dpr);
        const pixelHeight = Math.round(height * dpr);
        let lost = false;
        for (const ctx of surfaces) {
            const canvas = ctx.canvas;
            if (canvas.width !== pixelWidth) {
                canvas.width = pixelWidth;
                lost = true;
            }
            if (canvas.height !== pixelHeight) {
                canvas.height = pixelHeight;
                lost = true;
            }
            ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        }
        if (gl?.size(pixelWidth, pixelHeight, dpr))
            lost = true;
        if (lost)
            engine.invalidate();
        sentWidth = width;
        sentHeight = height;
        sentDpr = dpr;
    };
    let requested;
    const schedule = () => {
        if (destroyed || !engine || requested !== undefined)
            return;
        requested = requestAnimationFrame(() => {
            requested = undefined;
            try {
                frame();
            }
            catch (error) {
                if (!emit('error', error instanceof Error ? error : new Error(String(error))))
                    throw error;
            }
        });
    };
    const onFrame = options.onFrame ?? undefined;
    const now = () => performance.now();
    let painted = [];
    const afterPaint = () => new Promise((resolve) => {
        if (destroyed)
            return resolve();
        painted.push(resolve);
        withEngine(() => queueMicrotask(() => {
            if (painted.length === 0)
                return;
            try {
                frame();
            }
            catch (error) {
                reportError(error);
            }
            for (const done of painted.splice(0))
                done();
        }));
    });
    const frame = () => {
        if (destroyed || !engine)
            return;
        if (requested !== undefined) {
            cancelAnimationFrame(requested);
            requested = undefined;
        }
        const start = onFrame ? now() : 0;
        syncSize();
        if (!gate) {
            studies?.flush();
            replay?.beforeFrame();
        }
        let again;
        try {
            again = engine.frame(host).again;
        }
        catch (error) {
            sentWidth = Number.NaN;
            throw error;
        }
        studies?.afterFrame();
        if (again)
            schedule();
        const done = painted;
        painted = [];
        for (const resolve of done)
            resolve();
        if (!remote)
            onFrame?.(now() - start);
    };
    const onResize = () => {
        if (!destroyed && engine && sizeChanged())
            frame();
    };
    const observer = new ResizeObserver(onResize);
    let dprQuery;
    const onDprChange = () => {
        if (destroyed)
            return;
        watchDpr();
        onResize();
    };
    const unwatchDpr = () => {
        dprQuery?.removeEventListener('change', onDprChange);
        dprQuery = undefined;
    };
    const watchDpr = () => {
        unwatchDpr();
        if (typeof globalThis.matchMedia !== 'function')
            return;
        dprQuery = globalThis.matchMedia(`(resolution: ${devicePixelRatio()}dppx)`);
        dprQuery.addEventListener('change', onDprChange);
    };
    const fontSet = document.fonts;
    const onFontsLoaded = () => {
        if (destroyed || !engine)
            return;
        widths.clear();
        widthCount = 0;
        engine.invalidate(true);
        schedule();
    };
    const modifiersOf = (event) => (event.shiftKey ? MOD_SHIFT : 0) |
        (event.ctrlKey ? MOD_CONTROL : 0) |
        (event.altKey ? MOD_ALT : 0) |
        (event.metaKey ? MOD_META : 0);
    let lastId = 1;
    let lastType = POINTER_TYPE_MOUSE;
    const sendPointer = (kind, event, id, type) => {
        if (destroyed || !engine)
            return;
        const { left, top } = wrapper.getBoundingClientRect();
        const args = [kind, id, event.clientX - left, event.clientY - top, event.buttons, modifiersOf(event), type];
        if (gate)
            gate.push(() => engine.pointer(...args));
        else
            engine.pointer(...args);
        schedule();
    };
    const onPointer = (kind) => (event) => {
        const type = POINTER_TYPES[event.pointerType] ?? POINTER_TYPE_MOUSE;
        if (kind === POINTER_DOWN) {
            lastId = event.pointerId;
            lastType = type;
            try {
                wrapper.setPointerCapture(event.pointerId);
            }
            catch {
            }
        }
        sendPointer(kind, event, event.pointerId, type);
    };
    const onWheel = (event) => {
        if (destroyed)
            return;
        event.preventDefault();
        if (!engine)
            return;
        let dx = event.deltaX;
        let dy = event.deltaY;
        const mode = event.deltaMode;
        const { left, top, width, height } = wrapper.getBoundingClientRect();
        if (mode === 1) {
            dx *= WHEEL_LINE;
            dy *= WHEEL_LINE;
        }
        else if (mode === 2) {
            dx *= width;
            dy *= height;
        }
        const args = [event.clientX - left, event.clientY - top, dx, dy, modifiersOf(event)];
        if (gate)
            gate.push(() => engine.wheel(...args));
        else
            engine.wheel(...args);
        schedule();
    };
    const listeners = [
        ['pointerdown', onPointer(POINTER_DOWN)],
        ['pointermove', onPointer(POINTER_MOVE)],
        ['pointerup', onPointer(POINTER_UP)],
        ['pointercancel', onPointer(POINTER_CANCEL)],
        ['pointerleave', onPointer(POINTER_LEAVE)],
        ['dblclick', (event) => sendPointer(POINTER_DOUBLE_CLICK, event, lastId, lastType)],
        ['wheel', onWheel, { passive: false }],
        ['contextmenu', (event) => event.preventDefault()],
    ];
    const command = (action) => {
        withEngine(action);
        schedule();
    };
    const setBars = (e, bars, ms, precision) => {
        mirror.bars = bars;
        mirror.ms = ms;
        mirror.loads++;
        touch(-Infinity);
        e.setBars(bars, ms, precision);
    };
    const setInterval = (e, unit, count) => {
        mirror.interval = { unit, count };
        touch(-Infinity);
        e.setInterval(unit, count);
    };
    const setZone = (e, entries) => {
        mirror.zone = entries;
        touch(-Infinity);
        e.setTimeZone(entries);
    };
    const direct = {};
    for (const key of ['setSymbol', 'setTimeZone', 'setBars', 'setInterval', 'updateBars', 'prependBars', 'tick', 'setFeedState']) {
        direct[key] = (...args) => {
            if (key === 'setBars')
                warnSeconds(args[0], args[0].length);
            command((e) => e[key](...args));
        };
    }
    let staticRange;
    let staticMs = 0;
    let loads = 0;
    const stopPending = () => {
        loads++;
        pending?.stop();
        pending = undefined;
    };
    const stopFeed = () => {
        stopPending();
        controller?.stop();
        controller = current = undefined;
    };
    const promote = (next) => {
        controller?.stop();
        controller = next;
        pending = undefined;
        current = [feed, symbol, shown];
        staticRange = undefined;
    };
    const load = (next, nextSymbol, name) => {
        if (destroyed)
            return Promise.resolve();
        stopPending();
        feed = next;
        symbol = nextSymbol;
        shown = name;
        const token = loads;
        changed();
        const promise = controllerModule().then(({ FeedController, mirrorSink }) => {
            if (token !== loads || destroyed)
                return undefined;
            const inner = mirrorSink(direct, mirror);
            const sink = {};
            for (const [key, method] of Object.entries(inner)) {
                sink[key] = (...args) => {
                    if (own === pending)
                        promote(own);
                    if (own === controller)
                        method(...args);
                };
            }
            const own = new FeedController({
                feed: next,
                sink: sink,
                timers: realTimers(),
                timeZone: zone,
                symbolTimeZone: !ownZone,
                initialBars: options.initialBars,
                pageBars: options.pageBars,
                staleAfterMs: options.staleAfterMs,
                onState: (state) => {
                    if (own === controller)
                        emit('feedState', state);
                },
                onError: (error) => {
                    if (own === controller || own === pending)
                        reportError(error);
                },
            });
            pending = own;
            return own.load(nextSymbol, name).then(() => (controller === own ? afterPaint() : undefined), (error) => {
                if (own === pending) {
                    pending = undefined;
                    if (current)
                        [feed, symbol, shown] = current;
                    if (!destroyed)
                        reportError(error);
                }
                throw error;
            });
        });
        promise.catch(() => undefined);
        return promise;
    };
    const sendStaticZone = () => {
        if (!staticRange)
            return;
        const table = zoneTable(zone, staticRange[0] - DAY_MS, staticRange[1] + 30 * DAY_MS);
        command((e) => setZone(e, table));
    };
    let warnedSeconds = false;
    const warnSeconds = (bars, count) => {
        if (!warnedSeconds && count > 0 && timeAt(bars, count - 1) < SECONDS_HINT) {
            warnedSeconds = true;
            console.warn('nxaiTick: the bar times look like seconds since the Unix epoch; the chart takes ' +
                'milliseconds, so multiply them by 1000');
        }
    };
    const handle = (id) => ({
        id,
        get pane() {
            return studies?.paneOf(id);
        },
        set(params) {
            withStudies((s) => s.setParams(id, params));
        },
        style(plot, style) {
            if (!(typeof plot === 'string' || (Number.isInteger(plot) && plot >= 0)))
                throw typeError(`plot ${show(plot)} is not a plot index nor a plot name`);
            plotStyle(style);
            const values = { ...style };
            withStudies((s) => s.style(id, plot, values));
        },
        remove() {
            withStudies((s) => s.remove(id));
        },
        values: (options) => values(id, options),
        plots: () => studies?.plots(id) ?? [],
    });
    const destroy = () => {
        if (destroyed)
            return;
        destroyed = true;
        stopFeed();
        studies?.destroy();
        drawings?.destroy();
        signals?.destroy();
        replay?.destroy();
        waiting.length = 0;
        if (requested !== undefined)
            cancelAnimationFrame(requested);
        requested = undefined;
        observer.disconnect();
        unwatchDpr();
        fontSet?.removeEventListener('loadingdone', onFontsLoaded);
        for (const [type, listener, options] of listeners) {
            wrapper.removeEventListener(type, listener, options);
        }
        wrapper.remove();
        engine?.free();
        const done = painted;
        painted = [];
        for (const resolve of done)
            resolve();
    };
    container.appendChild(wrapper);
    for (const [type, listener, options] of listeners) {
        wrapper.addEventListener(type, listener, options);
    }
    observer.observe(wrapper);
    watchDpr();
    fontSet?.addEventListener('loadingdone', onFontsLoaded);
    const ready = (async () => {
        let loaded;
        try {
            loaded = remote
                ? await import('./worker-host.js').then((module) => module.RemoteEngine.start(wasmSource(options.wasm), canvases, fonts, list, webgl))
                : await Engine.load(await wasmSource(options.wasm));
            if (glCanvas) {
                const toCanvas = () => {
                    glCanvas.remove();
                    canvases.length = 0;
                    glCanvas = gl = host.paint = undefined;
                    addLayers();
                    sentWidth = Number.NaN;
                    engine?.invalidate();
                    schedule();
                };
                gl = await import('./webgl.js').then((m) => m.GlPainter.create(glCanvas, toCanvas), () => undefined);
                if (gl)
                    host.paint = (d) => gl.paint(d.buffer, d.byteOffset, d.length, fonts);
                else
                    toCanvas();
            }
        }
        catch (error) {
            if (!destroyed) {
                destroy();
                reportError(error);
            }
            throw error;
        }
        if (destroyed) {
            loaded.free();
            return;
        }
        engine = loaded;
        try {
            syncSize();
            if (initialTheme !== THEME_DARK)
                loaded.setTheme(initialTheme);
            for (const action of waiting.splice(0))
                action();
            frame();
        }
        catch (error) {
            destroy();
            reportError(error);
            throw error;
        }
    })();
    ready.catch(() => undefined);
    const sendView = (tag, values) => command((e) => e.command(viewLength(tag), VIEW_NAMES[tag - CMD_SET_VISIBLE_RANGE], (view, at) => writeView(view, at, tag, values)));
    const closeAt = (time) => {
        const bars = mirror.bars;
        let low = 0;
        let high = barCount(bars);
        while (low < high) {
            const middle = (low + high) >> 1;
            if (timeAt(bars, middle) <= time)
                low = middle + 1;
            else
                high = middle;
        }
        if (low === 0)
            return undefined;
        return Array.isArray(bars) ? bars[low - 1].close : bars.close[low - 1];
    };
    const applyLayout = (layout) => {
        chartParams(oneOf(CHART_TYPES, layout.type, "the layout's type"), layout.type, layout.typeOptions);
        if (layout.timeZone !== undefined)
            resolveTimeZone(layout.timeZone);
        parseIntervalName(layout.interval);
        chart.setTheme(layout.theme);
        chart.setType(layout.type, layout.typeOptions);
        if (layout.timeZone !== undefined)
            chart.setTimeZone(layout.timeZone);
        chart.setCalendar(layout.calendar);
        chart.setPriceAxisSide(layout.priceAxis);
        chart.setPrecision(layout.precision);
        const weights = {};
        withStudies((s) => {
            s.clear();
            for (const pane of layout.panes) {
                weights[pane.id] = pane.weight;
                if (pane.id !== 0)
                    s.addPane(pane.id, pane.weight);
            }
            for (const source of layout.indicators) {
                const { id, name, params, pane, side } = source;
                if (source.symbol !== undefined)
                    s.addCompare(id, source.symbol, {});
                else if (customs.has(name))
                    s.addCustom(id, customs.get(name), params, pane, side);
                else
                    s.addIndicator(id, name, params, pane, side);
                for (const [plot, style] of Object.entries(source.styles))
                    s.style(id, plot, style);
            }
            s.setPaneWeights(weights);
            for (const pane of layout.panes) {
                for (const side of SIDE_NAMES) {
                    const scale = pane[side];
                    s.scaleMode(pane.id, side, scale.mode);
                    s.scaleRange(pane.id, side, scale.auto ? undefined : { from: scale.from, to: scale.to });
                }
            }
        });
        nextId = Math.max(nextId, ...layout.panes.map((pane) => pane.id + 1), ...layout.indicators.map((source) => source.id + 1));
        chart.drawings.import(layout.drawings, { replace: true });
        if (feed && layout.symbol !== undefined && (layout.symbol !== symbol || layout.interval !== shown))
            return load(feed, layout.symbol, layout.interval);
        return layout.interval !== shown ? chart.setInterval(layout.interval) : afterPaint();
    };
    const chart = {
        ready,
        setData(bars, options = {}) {
            if (destroyed)
                return;
            const precision = precisionNumber(options.pricePrecision);
            const [given, months] = options.interval === undefined ? [] : barsInterval(options.interval);
            const count = checkBars(bars);
            warnSeconds(bars, count);
            stopFeed();
            feed = undefined;
            const ms = given ?? medianGap(bars, count);
            shown = months ? options.interval : (msName(ms) ?? shown);
            const copy = engine ? bars : copyBars(bars);
            staticMs = ms;
            staticRange = count > 0 ? [timeAt(bars, 0), timeAt(bars, count - 1)] : undefined;
            command((e) => setBars(e, copy, ms, precision));
            if (months)
                command((e) => setInterval(e, months.unit, months.count));
            if (zone !== 'UTC')
                sendStaticZone();
        },
        setSymbol(next) {
            if (!feed)
                return Promise.reject(typeError('setSymbol needs a feed: pass one to createChart or setFeed'));
            return load(feed, next, shown);
        },
        setInterval(name) {
            let parsed;
            try {
                parsed = parseIntervalName(name);
            }
            catch (error) {
                return Promise.reject(error);
            }
            if (destroyed)
                return Promise.resolve();
            if (feed && symbol !== undefined)
                return load(feed, symbol, name);
            const room = parsed.unit === UNIT_MONTH || parsed.unit === UNIT_WEEK ? DAY_MS : nominalMs(parsed);
            if (staticMs === 0 || room % staticMs !== 0) {
                return Promise.reject(rangeError(`interval ${name} cannot be built from bars ${staticMs} ms apart`));
            }
            shown = name;
            changed();
            command((e) => setInterval(e, parsed.unit, parsed.count));
            return afterPaint();
        },
        setTimeZone(name) {
            if (destroyed)
                return;
            zone = resolveTimeZone(name);
            zoneName = name;
            ownZone = true;
            changed();
            pending?.setTimeZone(zone);
            if (controller)
                controller.setTimeZone(zone);
            else
                sendStaticZone();
        },
        setFeed(next, { symbol: nextSymbol, interval: name = shown } = {}) {
            try {
                checkFeed(next);
                parseIntervalName(name);
            }
            catch (error) {
                return Promise.reject(error);
            }
            return load(next, nextSymbol, name);
        },
        on(name, handler) {
            if (!EVENT_NAMES.includes(name))
                throw rangeError(`there is no event ${show(name)}; there are ${EVENT_NAMES.join(', ')}`);
            if (typeof handler !== 'function')
                throw typeError(`the handler of ${name} is not a function`);
            let set = handlers.get(name);
            if (!set)
                handlers.set(name, (set = new Set()));
            const entry = handler;
            set.add(entry);
            return () => {
                set.delete(entry);
            };
        },
        setTheme(name) {
            if (destroyed)
                return;
            const next = themeNumber(name);
            if (next === theme)
                return;
            theme = next;
            changed();
            command((e) => {
                studies?.themeChanged();
                e.setTheme(next);
            });
        },
        setType(type, options) {
            const value = CHART_TYPES.indexOf(type);
            if (value < 0)
                throw rangeError(`chart type ${show(type)} is not one of ${CHART_TYPES.join(', ')}`);
            const params = chartParams(value, type, options);
            typeName = type;
            typeOptions = options === undefined ? undefined : JSON.parse(JSON.stringify(options));
            changed();
            command((e) => e.command(params ? SET_CHART_TYPE_PARAMS_LEN : SET_CHART_TYPE_LEN, 'SetChartType', (view, at) => writeSetChartType(view, at, value, params)));
        },
        setStyle(colors) {
            stylePairs(colors);
            const copy = { ...colors };
            withStudies((s) => s.setStyle(copy));
        },
        addPane(weight = 1) {
            weightOf(weight);
            const id = nextId++;
            withStudies((s) => s.addPane(id, weight));
            return id;
        },
        removePane(pane) {
            paneRef(pane);
            if (pane === 0)
                throw rangeError('the main pane cannot be removed');
            withStudies((s) => s.removePane(pane));
        },
        setPaneWeights(weights) {
            if (weights === null || typeof weights !== 'object')
                throw typeError(`pane weights are { [pane id]: weight }, not ${show(weights)}`);
            Object.values(weights).forEach(weightOf);
            const copy = { ...weights };
            withStudies((s) => s.setPaneWeights(copy));
        },
        scale(side = 'right', pane = 0) {
            oneOf(SIDES, side, 'side');
            paneRef(pane);
            return {
                setMode: (mode) => {
                    oneOf(MODES, mode, 'scale mode');
                    withStudies((s) => s.scaleMode(pane, side, mode));
                },
                setRange: (range) => {
                    const [from, to] = priceRange(range);
                    withStudies((s) => s.scaleRange(pane, side, { from, to }));
                },
                setAuto: (auto = true) => {
                    if (auto !== true)
                        throw typeError(`setAuto takes true, not ${show(auto)}; a price scale stops being automatic when it is given a range: use setRange`);
                    withStudies((s) => s.scaleRange(pane, side, undefined));
                },
            };
        },
        panes: () => paneStates.map((pane) => ({ ...pane, right: { ...pane.right }, left: { ...pane.left } })),
        setVisibleRange(range) {
            const from = msOf(range?.from);
            const to = msOf(range?.to);
            if (!(Number.isSafeInteger(from) && Number.isSafeInteger(to) && from <= to)) {
                throw (Number.isSafeInteger(from) && Number.isSafeInteger(to) ? rangeError : typeError)(`a visible range is { from, to }, times in milliseconds or Dates with from at most to, not ${show(range?.from)} and ${show(range?.to)}`);
            }
            sendView(CMD_SET_VISIBLE_RANGE, [from, to]);
        },
        visibleRange: () => (lastRange ? { ...lastRange } : null),
        setPrecision(value) {
            const number = value === 'auto' || value === undefined ? PRICE_PRECISION_AUTO : value;
            if (number !== PRICE_PRECISION_AUTO && !(Number.isInteger(number) && number >= 0 && number <= 12)) {
                throw (typeof value === 'number' ? rangeError : typeError)(`precision ${show(value)} is not 'auto' nor a whole number from 0 to 12`);
            }
            precision = number === PRICE_PRECISION_AUTO ? 'auto' : number;
            changed();
            sendView(CMD_SET_PRICE_PRECISION, [number]);
        },
        setCalendar(name) {
            calendar = oneOfNames(CALENDARS, name, 'calendar');
            changed();
            sendView(CMD_SET_CALENDAR, [CALENDARS.indexOf(calendar)]);
        },
        setPriceAxisSide(side) {
            axisSide = oneOfNames(SIDE_NAMES, side, 'price axis side');
            changed();
            sendView(CMD_SET_PRICE_AXIS_SIDE, [SIDE_NAMES.indexOf(axisSide)]);
        },
        setCrosshair(at) {
            if (at == null)
                return sendView(CMD_SET_CROSSHAIR, []);
            const time = msOf(typeof at === 'object' ? at.time : at);
            const given = typeof at === 'object' ? at.price : undefined;
            if (!Number.isSafeInteger(time) || (given !== undefined && !Number.isFinite(given))) {
                throw typeError(`the crosshair goes to { time, price }, a time in milliseconds and a finite price, not ${show(time)} and ${show(given)}`);
            }
            withEngine(() => {
                const price = given ?? closeAt(time);
                if (price !== undefined)
                    sendView(CMD_SET_CROSSHAIR, [time, price]);
            });
        },
        setCrosshairMode(mode) {
            crosshair = oneOfNames(CROSSHAIR_MODES, mode, 'crosshair mode');
            sendView(CMD_SET_CROSSHAIR_MODE, [CROSSHAIR_MODES.indexOf(crosshair)]);
        },
        crosshairMode: () => crosshair,
        symbol: () => (feed ? symbol : undefined),
        interval: () => shown,
        type: () => typeName,
        theme() {
            const palette = PALETTES[theme === THEME_LIGHT ? 1 : 0];
            const replaced = studies?.colors ?? {};
            const color = (key) => (replaced[key] !== undefined ? hex(replaced[key]) : `#${palette.slice(8 * key, 8 * key + 8)}`);
            const colors = {};
            COLOR_NAMES.forEach((name, key) => (colors[name] = color(key)));
            colors.plots = [0, 1, 2, 3, 4, 5, 6, 7].map((k) => color(19 + k));
            TRADING_COLORS.forEach((name, k) => (colors[name] = color(27 + k)));
            return { name: theme === THEME_LIGHT ? 'light' : 'dark', colors: colors };
        },
        saveLayout: () => new Promise((resolve, reject) => withStudies((s) => {
            const indicators = s.describe();
            const parts = { symbol: feed ? symbol : undefined, interval: shown, type: typeName, typeOptions, timeZone: zoneName, theme: theme === THEME_LIGHT ? 'light' : 'dark', calendar, priceAxis: axisSide, precision };
            Promise.all([(layoutModule ??= import('./layout.js')), drawingApi.export()]).then(([module, drawings]) => resolve(module.makeLayout({ ...parts, panes: paneStates, indicators, drawings })), reject);
        }, () => reject(new Error('nxaiTick: the chart was destroyed, or its studies module did not load')))),
        loadLayout: (json) => (layoutModule ??= import('./layout.js')).then((module) => {
            const layout = module.readLayout(json);
            quiet++;
            let shown;
            try {
                shown = applyLayout(layout);
            }
            catch (error) {
                quiet--;
                throw error;
            }
            return shown.finally(() => {
                quiet--;
                changed();
            });
        }),
        addIndicator(name, params, place) {
            if (typeof name !== 'string' && !Number.isInteger(name))
                throw typeError(`indicator ${show(name)} is not a name nor a kind number`);
            if (params != null && typeof params !== 'object')
                throw typeError(`the parameters ${show(params)} are not an object such as { length: 14 } nor a list`);
            const id = nextId++;
            const custom = customs.get(name);
            const values = Array.isArray(params) ? [...params] : params && typeof params === 'object' ? { ...params } : params;
            const { pane, side } = { ...place };
            withStudies((s) => (custom ? s.addCustom(id, custom, values, pane, side) : s.addIndicator(id, name, values, pane, side)));
            return handle(id);
        },
        addCompare(what, options) {
            if (typeof what !== 'string') {
                if (what === null || typeof what !== 'object')
                    throw typeError(`addCompare takes a symbol or bars, not ${show(what)}`);
                checkBars(what);
            }
            const id = nextId++;
            let copy = what;
            try {
                copy = copyBars(what);
            }
            catch {
            }
            const values = { ...options };
            withStudies((s) => s.addCompare(id, copy, values));
            return handle(id);
        },
        drawings: drawingApi,
        signals: signalApi,
        detect: (options) => new Promise((resolve, reject) => withSignals((s) => s.detect(options, resolve, reject))),
        values: (options) => values(0, options),
        replay: replayApi,
        trading: tradingApi,
        fit() {
            command((e) => e.fit());
        },
        redraw() {
            if (destroyed || !engine)
                return;
            engine.invalidate();
            frame();
        },
        screenshot({ type = 'image/png', scale } = {}) {
            try {
                if (typeof type !== 'string')
                    throw typeError(`screenshot type ${show(type)} is not a string such as 'image/png'`);
                oneOf(SHOT_TYPES, type, 'screenshot type');
                if (scale !== undefined && !(numberOf(scale, 'screenshot scale') > 0 && scale <= 16))
                    throw rangeError(`screenshot scale ${show(scale)} is not above 0 and at most 16`);
            }
            catch (error) {
                return Promise.reject(error);
            }
            return ready.then(() => {
                if (destroyed)
                    throw new Error('nxaiTick: the chart was destroyed');
                frame();
                const s = scale ?? sentDpr;
                return engine.shot?.(type, s) ?? compose(canvases, sentWidth, sentHeight, s, type);
            });
        },
        destroy,
    };
    if (options.calendar !== undefined)
        chart.setCalendar(options.calendar);
    if (options.priceAxis !== undefined)
        chart.setPriceAxisSide(options.priceAxis);
    if (options.precision !== undefined)
        chart.setPrecision(options.precision);
    if (options.crosshairMode !== undefined)
        chart.setCrosshairMode(options.crosshairMode);
    if (options.feed != null && symbol !== undefined) {
        void load(options.feed, symbol, shown);
    }
    else if (options.feed != null) {
        feed = options.feed;
    }
    return chart;
}
function compose(layers, width, height, scale, type) {
    const out = document.createElement('canvas');
    out.width = Math.max(1, Math.round(width * scale));
    out.height = Math.max(1, Math.round(height * scale));
    const ctx = out.getContext('2d');
    for (const layer of layers)
        ctx.drawImage(layer, 0, 0, out.width, out.height);
    return new Promise((resolve, reject) => out.toBlob((blob) => (blob && blob.type === type ? resolve(blob) : reject(new Error(`nxaiTick: the browser could not encode the screenshot as ${type}`))), type));
}
function checkFeed(feed) {
    const value = feed;
    for (const method of ['resolveSymbol', 'getBars', 'subscribe']) {
        if (typeof value?.[method] !== 'function') {
            throw typeError(`the feed has no ${method} method, so it is not a DataFeed`);
        }
    }
}
