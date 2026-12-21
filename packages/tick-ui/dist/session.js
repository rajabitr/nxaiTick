import { digits, t } from './i18n.js';
import { method, setAxisSide, setCalendar, setCrosshairMode, setPrecision } from './compat.js';
import { load, save } from './dom.js';
const SHORT = { willr: '%R', ichimoku: 'Ichimoku', supertrend: 'Supertrend', donchian: 'Donchian', keltner: 'Keltner', pivots: 'Pivots', volume: 'Volume', stoch: 'Stoch', stochrsi: 'Stoch RSI' };
export function indicatorTitle(name, params = {}) {
    const values = Object.values(params);
    return (SHORT[name] ?? name.toUpperCase()) + (values.length ? ` ${digits(values.join(' '))}` : '');
}
let keys = 0;
export class Session {
    charts = [];
    active;
    theme;
    magnet = 'off';
    locked = false;
    hidden = false;
    keepTool = false;
    favourites = load('nxt-ui-favourites') ?? [];
    root;
    linker;
    shoot;
    relayout;
    layoutName = '1';
    settings = { colors: {} };
    customIndicators = [];
    states = new Map();
    unsubscribe = new Map();
    handlers = new Map();
    constructor(charts = [], options = {}) {
        this.theme = options.theme ?? 'dark';
        this.root = options.root;
        const init = {};
        if (options.symbol !== undefined)
            init.symbol = options.symbol;
        if (options.interval !== undefined)
            init.interval = options.interval;
        for (const chart of [].concat(charts))
            this.add(chart, init);
    }
    on(name, handler) {
        let set = this.handlers.get(name);
        if (!set)
            this.handlers.set(name, (set = new Set()));
        set.add(handler);
        return () => set.delete(handler);
    }
    emit(name, value) {
        for (const handler of [...(this.handlers.get(name) ?? [])])
            handler(value);
    }
    toast(message) {
        this.emit('toast', message);
    }
    add(chart, init = {}) {
        if (this.states.has(chart))
            return;
        const asked = (name) => {
            try {
                return method(chart, name)?.();
            }
            catch {
                return undefined;
            }
        };
        const state = { drawings: new Map(), selection: null, tool: 'cursor', indicators: [], type: 'candles' };
        for (const name of ['symbol', 'interval', 'type']) {
            const value = init[name] ?? asked(name);
            if (typeof value === 'string')
                state[name] = value;
        }
        this.states.set(chart, state);
        this.charts.push(chart);
        const changed = (kind) => () => this.emit('change', kind);
        const offs = [
            chart.on('drawing:created', (drawing) => {
                state.drawings.set(drawing.id, drawing);
                if (this.locked && !drawing.locked)
                    chart.drawings.get(drawing.id).lock(true);
                if (this.hidden && !drawing.hidden)
                    chart.drawings.get(drawing.id).hide(true);
                changed('drawings')();
            }),
            chart.on('drawing:changed', (drawing) => {
                state.drawings.set(drawing.id, drawing);
                changed('drawings')();
            }),
            chart.on('drawing:removed', ({ id }) => {
                state.drawings.delete(id);
                if (state.selection === id)
                    state.selection = null;
                changed('drawings')();
            }),
            chart.on('selection', ({ id }) => {
                state.selection = id;
                if (id !== null)
                    this.setActive(chart);
                changed('selection')();
            }),
            chart.on('tool', ({ tool }) => {
                state.tool = String(tool);
                changed('tool')();
            }),
            chart.on('error', (error) => {
                const entry = state.indicators.find((e) => e.handle.id === error.source);
                if (entry || error.source === undefined)
                    this.toast(t('ui.error', { message: error.message.replace(/^nxaiTick: /, '') }));
            }),
        ];
        this.unsubscribe.set(chart, offs);
        if (this.magnet !== 'off')
            chart.drawings.setMagnet(this.magnet);
        this.active ??= chart;
        this.emit('change', 'charts');
    }
    remove(chart) {
        for (const off of this.unsubscribe.get(chart) ?? [])
            off();
        this.unsubscribe.delete(chart);
        this.states.delete(chart);
        this.charts.splice(this.charts.indexOf(chart) >>> 0, 1);
        if (this.active === chart)
            this.setActive(this.charts[0]);
        this.emit('change', 'charts');
    }
    state(chart = this.active) {
        return (chart && this.states.get(chart)) ?? { drawings: new Map(), selection: null, tool: 'cursor', indicators: [], type: 'candles' };
    }
    setActive(chart) {
        if (chart === this.active)
            return;
        this.active = chart;
        if (chart)
            this.emit('active', chart);
    }
    setTheme(theme) {
        this.theme = theme;
        for (const chart of this.charts) {
            chart.setTheme(theme);
            if (Object.keys(this.settings.colors).length)
                chart.setStyle(this.settings.colors);
        }
        this.emit('theme', theme);
    }
    applySettings(chart, only) {
        const { colors, timeZone, precision, calendar, axisSide, crosshairMode } = this.settings;
        const want = (key) => !only || only === key;
        for (const c of chart ? [chart] : this.charts) {
            if (want('colors') && Object.keys(colors).length)
                c.setStyle(colors);
            if (want('timeZone') && timeZone)
                c.setTimeZone(timeZone);
            if (want('precision') && 'precision' in this.settings)
                setPrecision(c, precision);
            if (want('calendar') && calendar)
                setCalendar(c, calendar);
            if (want('axisSide') && axisSide)
                setAxisSide(c, axisSide);
            if (want('crosshairMode') && crosshairMode)
                setCrosshairMode(c, crosshairMode);
        }
    }
    setTool(tool) {
        this.active?.drawings.setTool(tool, { stay: this.keepTool });
    }
    setMagnet(mode) {
        this.magnet = mode;
        for (const chart of this.charts)
            chart.drawings.setMagnet(mode);
        this.emit('change', 'toggles');
    }
    eachDrawing(action) {
        for (const chart of this.charts)
            for (const drawing of this.state(chart).drawings.values())
                action(chart, drawing);
    }
    lockAll(locked) {
        this.locked = locked;
        this.eachDrawing((chart, d) => chart.drawings.get(d.id).lock(locked));
        this.emit('change', 'toggles');
    }
    hideAll(hidden) {
        this.hidden = hidden;
        this.eachDrawing((chart, d) => chart.drawings.get(d.id).hide(hidden));
        this.emit('change', 'toggles');
    }
    setKeepTool(keep) {
        this.keepTool = keep;
        const tool = this.state().tool;
        if (tool !== 'cursor')
            this.setTool(tool);
        this.emit('change', 'toggles');
    }
    toggleFavourite(tool) {
        const at = this.favourites.indexOf(tool);
        if (at < 0)
            this.favourites.push(tool);
        else
            this.favourites.splice(at, 1);
        save('nxt-ui-favourites', this.favourites);
        this.emit('change', 'toggles');
    }
    removeAll() {
        this.active?.drawings.clear();
    }
    undo() {
        this.active?.drawings.undo();
    }
    redo() {
        this.active?.drawings.redo();
    }
    removeSelected() {
        const state = this.state();
        const drawing = state.selection === null ? undefined : state.drawings.get(state.selection);
        if (!drawing || drawing.locked || !this.active)
            return false;
        this.active.drawings.remove(drawing.id);
        return true;
    }
    clone(id) {
        const drawing = this.state().drawings.get(id);
        if (!drawing || !this.active)
            return;
        this.active.drawings.add(String(drawing.tool), drawing.anchors, drawing.style, { pane: drawing.pane, z: drawing.z }).select();
    }
    targets(kind) {
        if (!this.active)
            return [];
        return this.linker?.(kind, this.active) ?? [this.active];
    }
    setSymbol(symbol) {
        return this.each('symbol', symbol, (chart) => chart.setSymbol(symbol));
    }
    setInterval(interval) {
        return this.each('interval', interval, (chart) => chart.setInterval(interval));
    }
    async each(kind, value, action) {
        const charts = this.targets(kind);
        for (const chart of charts)
            this.state(chart)[kind] = value;
        this.emit('change', kind);
        const results = await Promise.allSettled(charts.map(action));
        const failed = results.find((r) => r.status === 'rejected');
        if (failed)
            this.toast(t('ui.error', { message: String(failed.reason?.message ?? failed.reason).replace(/^nxaiTick: /, '') }));
    }
    setType(type, options) {
        const chart = this.active;
        if (!chart)
            return;
        chart.setType(type, options);
        const state = this.state(chart);
        state.type = type;
        state.typeOptions = options;
        this.emit('change', 'type');
    }
    place(chart, placement) {
        if (placement === undefined)
            return {};
        if (placement === 'overlay')
            return { options: { pane: 0 } };
        if (placement === 'new') {
            const pane = chart.addPane();
            return { options: { pane }, ownPane: pane };
        }
        return { options: { pane: placement } };
    }
    addIndicator(name, params = {}, placement) {
        const chart = this.active;
        if (!chart)
            return undefined;
        const { options, ownPane } = this.place(chart, placement);
        const handle = chart.addIndicator(name, params, options);
        const entry = { key: ++keys, chart, name, params: { ...params }, placement, styles: {}, hidden: false, handle, ownPane };
        this.state(chart).indicators.push(entry);
        this.emit('change', 'indicators');
        return entry;
    }
    updateIndicator(entry, change) {
        if (change.placement !== undefined && change.placement !== entry.placement) {
            const { chart } = entry;
            entry.handle.remove();
            this.dropPane(entry);
            const { options, ownPane } = this.place(chart, change.placement);
            entry.params = { ...entry.params, ...change.params };
            entry.handle = chart.addIndicator(entry.name, entry.params, options);
            entry.placement = change.placement;
            entry.ownPane = ownPane;
            for (const [plot, style] of Object.entries(entry.styles))
                entry.handle.style(plot, style);
        }
        else if (change.params) {
            entry.params = { ...entry.params, ...change.params };
            entry.handle.set(change.params);
        }
        for (const [plot, style] of Object.entries(change.styles ?? {})) {
            entry.styles[plot] = { ...entry.styles[plot], ...style };
            entry.handle.style(plot, style);
        }
        this.emit('change', 'indicators');
    }
    setIndicatorHidden(entry, hidden, plots) {
        entry.hidden = hidden;
        for (const plot of plots) {
            const own = entry.styles[plot]?.hidden;
            entry.handle.style(plot, { hidden: hidden || !!own });
        }
        this.emit('change', 'indicators');
    }
    dropPane(entry) {
        if (entry.ownPane !== undefined)
            entry.chart.removePane(entry.ownPane);
        entry.ownPane = undefined;
    }
    removeIndicator(entry) {
        entry.handle.remove();
        this.dropPane(entry);
        const list = this.state(entry.chart).indicators;
        list.splice(list.indexOf(entry) >>> 0, 1);
        this.emit('change', 'indicators');
    }
    destroy() {
        for (const chart of [...this.charts])
            this.remove(chart);
        this.handlers.clear();
    }
}
