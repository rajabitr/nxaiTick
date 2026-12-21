export const EVENT_PROPS = {
    range: 'onRange',
    feedState: 'onFeedState',
    error: 'onError',
    'drawing:created': 'onDrawingCreated',
    'drawing:changed': 'onDrawingChanged',
    'drawing:removed': 'onDrawingRemoved',
    'drawing:rejected': 'onDrawingRejected',
    selection: 'onSelection',
    tool: 'onTool',
    alert: 'onAlert',
    'signal:click': 'onSignalClick',
    crosshair: 'onCrosshair',
    replay: 'onReplay',
    'order:drag': 'onOrderDrag',
    'order:cancel': 'onOrderCancel',
    'position:close': 'onPositionClose',
    'position:drag': 'onPositionDrag',
    'position:moving': 'onPositionMoving',
    'trade:click': 'onTradeClick',
    'order:moving': 'onOrderMoving',
    'indicator:added': 'onIndicatorAdded',
    'indicator:removed': 'onIndicatorRemoved',
    'pane:changed': 'onPaneChanged',
};
const DRAWING_EVENTS = ['drawing:created', 'drawing:changed', 'drawing:removed'];
const key = (value) => (value === undefined ? '' : JSON.stringify(value));
export function createOptions(props) {
    const options = { ...props.options, theme: props.theme ?? 'dark' };
    if (props.timeZone !== undefined)
        options.timeZone = props.timeZone;
    if (props.calendar !== undefined)
        options.calendar = props.calendar;
    if (props.priceAxis !== undefined)
        options.priceAxis = props.priceAxis;
    if (props.precision !== undefined)
        options.precision = props.precision;
    if (props.crosshairMode !== undefined)
        options.crosshairMode = props.crosshairMode;
    if (props.feed) {
        options.feed = props.feed;
        if (props.symbol !== undefined)
            options.symbol = props.symbol;
        if (props.interval !== undefined)
            options.interval = props.interval;
    }
    return options;
}
export function createSync(chart, props) {
    const state = {
        chart,
        props,
        disposed: false,
        feed: props.feed,
        symbol: props.feed ? props.symbol : undefined,
        interval: props.feed ? props.interval : undefined,
        data: undefined,
        dataOptions: '',
        theme: props.theme ?? 'dark',
        colors: '',
        timeZone: props.timeZone,
        type: key({ type: 'candles' }),
        crosshairMode: props.crosshairMode ?? 'normal',
        indicators: new Map(),
        signalMap: '',
        signalsRef: undefined,
        signals: new Map(),
        orders: new Map(),
        positions: new Map(),
        trades: undefined,
        subs: new Map(),
        exporting: 'idle',
        saving: 'idle',
        precision: props.precision ?? 'auto',
        calendar: props.calendar ?? 'gregorian',
        priceAxis: props.priceAxis ?? 'right',
        visibleRange: '',
    };
    chart.ready.then(() => {
        if (!state.disposed)
            state.props.onReady?.(chart);
    }, (error) => {
        if (!state.disposed && !state.props.onError)
            console.error(error);
    });
    if (props.drawings !== undefined)
        attempt(state, () => chart.drawings.import(props.drawings));
    if (props.layout !== undefined)
        attempt(state, () => chart.loadLayout(props.layout));
    return state;
}
function report(state, error) {
    if (state.disposed)
        return;
    const err = error instanceof Error ? error : new Error(String(error));
    if (state.props.onError)
        state.props.onError(err);
    else
        console.error(err);
}
function attempt(state, action) {
    try {
        const result = action();
        if (result && typeof result.then === 'function') {
            result.then(undefined, (error) => report(state, error));
        }
    }
    catch (error) {
        report(state, error);
    }
}
export function sync(state, props) {
    if (state.disposed)
        return;
    state.props = props;
    const chart = state.chart;
    syncEvents(state, props);
    syncSeries(state, props);
    if (props.timeZone !== undefined && props.timeZone !== state.timeZone) {
        state.timeZone = props.timeZone;
        attempt(state, () => chart.setTimeZone(props.timeZone));
    }
    const theme = props.theme ?? 'dark';
    const colors = key(props.colors);
    if (theme !== state.theme) {
        state.theme = theme;
        attempt(state, () => chart.setTheme(theme));
        if (props.colors)
            attempt(state, () => chart.setStyle(props.colors));
        state.colors = colors;
    }
    else if (colors !== state.colors) {
        if (props.colors)
            attempt(state, () => chart.setStyle(props.colors));
        else {
            const other = theme === 'dark' ? 'light' : 'dark';
            attempt(state, () => chart.setTheme(other));
            attempt(state, () => chart.setTheme(theme));
        }
        state.colors = colors;
    }
    const given = props.type ?? 'candles';
    const { type: name, options } = typeof given === 'string' ? { type: given, options: undefined } : given;
    const type = key({ type: name, options });
    if (type !== state.type) {
        state.type = type;
        attempt(state, () => (options === undefined ? chart.setType(name) : chart.setType(name, options)));
    }
    const crosshairMode = props.crosshairMode ?? 'normal';
    if (crosshairMode !== state.crosshairMode) {
        state.crosshairMode = crosshairMode;
        attempt(state, () => chart.setCrosshairMode(crosshairMode));
    }
    const precision = props.precision ?? 'auto';
    if (precision !== state.precision) {
        state.precision = precision;
        attempt(state, () => chart.setPrecision(precision));
    }
    const calendar = props.calendar ?? 'gregorian';
    if (calendar !== state.calendar) {
        state.calendar = calendar;
        attempt(state, () => chart.setCalendar(calendar));
    }
    const priceAxis = props.priceAxis ?? 'right';
    if (priceAxis !== state.priceAxis) {
        state.priceAxis = priceAxis;
        attempt(state, () => chart.setPriceAxisSide(priceAxis));
    }
    syncIndicators(state, props.indicators ?? []);
    syncSignals(state, props);
    syncTrading(state, props.trading ?? {});
    const range = props.visibleRange;
    const rangeKey = range ? `${+range.from} ${+range.to}` : '';
    if (rangeKey !== state.visibleRange) {
        state.visibleRange = rangeKey;
        if (range)
            attempt(state, () => chart.setVisibleRange(range));
    }
}
function syncEvents(state, props) {
    const { chart, subs } = state;
    for (const [name, prop] of Object.entries(EVENT_PROPS)) {
        const wanted = typeof props[prop] === 'function';
        const has = subs.has(name);
        if (wanted && !has) {
            subs.set(name, chart.on(name, (value) => {
                if (!state.disposed)
                    state.props[prop]?.(value);
            }));
        }
        else if (!wanted && has) {
            subs.get(name)();
            subs.delete(name);
        }
    }
    const wantDrawings = typeof props.onDrawingsChange === 'function';
    if (wantDrawings && !subs.has('drawings')) {
        const offs = DRAWING_EVENTS.map((name) => chart.on(name, () => drawingsChanged(state)));
        subs.set('drawings', () => offs.forEach((off) => off()));
    }
    else if (!wantDrawings && subs.has('drawings')) {
        subs.get('drawings')();
        subs.delete('drawings');
    }
    const wantLayout = typeof props.onLayout === 'function';
    if (wantLayout && !subs.has('layout')) {
        subs.set('layout', chart.on('layout', () => layoutChanged(state)));
    }
    else if (!wantLayout && subs.has('layout')) {
        subs.get('layout')();
        subs.delete('layout');
    }
}
function layoutChanged(state) {
    if (state.saving === 'running')
        state.saving = 'again';
    if (state.saving !== 'idle')
        return;
    state.saving = 'queued';
    queueMicrotask(() => runSave(state));
}
function runSave(state) {
    if (state.disposed)
        return;
    state.saving = 'running';
    state.chart.saveLayout().then((layout) => {
        if (state.disposed)
            return;
        const again = state.saving === 'again';
        state.saving = 'idle';
        state.props.onLayout?.(layout);
        if (again)
            layoutChanged(state);
    }, (error) => {
        state.saving = 'idle';
        report(state, error);
    });
}
function drawingsChanged(state) {
    if (state.exporting === 'running')
        state.exporting = 'again';
    if (state.exporting !== 'idle')
        return;
    state.exporting = 'queued';
    queueMicrotask(() => runExport(state));
}
function runExport(state) {
    if (state.disposed)
        return;
    state.exporting = 'running';
    state.chart.drawings.export().then((json) => {
        if (state.disposed)
            return;
        const again = state.exporting === 'again';
        state.exporting = 'idle';
        state.props.onDrawingsChange?.(json);
        if (again)
            drawingsChanged(state);
    }, (error) => {
        state.exporting = 'idle';
        report(state, error);
    });
}
function syncSeries(state, props) {
    const { chart } = state;
    const { feed, symbol, interval } = props;
    if (feed) {
        const symbolChanged = symbol !== undefined && symbol !== state.symbol;
        const intervalChanged = interval !== undefined && interval !== state.interval;
        if (symbol !== undefined && (feed !== state.feed || state.symbol === undefined || (symbolChanged && intervalChanged))) {
            const options = interval === undefined ? { symbol } : { symbol, interval };
            attempt(state, () => chart.setFeed(feed, options));
        }
        else if (feed === state.feed && symbolChanged) {
            attempt(state, () => chart.setSymbol(symbol));
        }
        else if (feed === state.feed && intervalChanged) {
            attempt(state, () => chart.setInterval(interval));
        }
        if (symbol !== undefined || feed !== state.feed) {
            state.feed = feed;
            state.symbol = symbol;
            if (interval !== undefined)
                state.interval = interval;
        }
        state.data = undefined;
        return;
    }
    const dropFeed = state.feed !== undefined;
    const dataOptions = key(props.dataOptions);
    if (dropFeed || props.data !== state.data || dataOptions !== state.dataOptions) {
        state.feed = undefined;
        state.symbol = undefined;
        state.data = props.data;
        state.dataOptions = dataOptions;
        if (props.data || dropFeed)
            attempt(state, () => chart.setData(props.data ?? [], props.dataOptions));
        state.interval = undefined;
    }
    if (interval !== undefined && interval !== state.interval && state.data) {
        state.interval = interval;
        attempt(state, () => chart.setInterval(interval));
    }
}
function syncIndicators(state, specs) {
    const { chart, indicators } = state;
    const ids = new Set(specs.map((spec) => spec.id));
    for (const [id, applied] of indicators) {
        if (!ids.has(id)) {
            indicators.delete(id);
            attempt(state, () => applied.handle.remove());
        }
    }
    const remade = new Set();
    for (const spec of specs) {
        const place = key([spec.name, spec.pane ?? null, spec.side ?? null]);
        const params = key(spec.params);
        const styles = Object.fromEntries(Object.entries(spec.styles ?? {}).map(([plot, style]) => [plot, key(style)]));
        let applied = indicators.get(spec.id);
        if (applied) {
            const movedWith = typeof spec.pane === 'string' && remade.has(spec.pane);
            const paramsGone = !sameOrMore(applied.spec.params, spec.params);
            const styleGone = Object.keys(applied.styles).some((plot) => !(plot in styles));
            if (applied.place !== place || movedWith || paramsGone || styleGone) {
                indicators.delete(spec.id);
                attempt(state, () => applied.handle.remove());
                applied = undefined;
            }
        }
        if (!applied) {
            let pane;
            if (typeof spec.pane === 'string') {
                pane = indicators.get(spec.pane)?.handle;
                if (!pane)
                    report(state, new Error(`nxaiTick: indicator ${spec.id} names pane ${spec.pane}, which is not an indicator before it`));
            }
            else
                pane = spec.pane;
            const options = pane === undefined && spec.side === undefined ? undefined : { pane, side: spec.side };
            let handle;
            try {
                handle = chart.addIndicator(spec.name, spec.params, options);
            }
            catch (error) {
                report(state, error);
                continue;
            }
            for (const [plot, style] of Object.entries(spec.styles ?? {}))
                attempt(state, () => handle.style(plotKey(plot), style));
            indicators.set(spec.id, { spec, handle, place, params, styles });
            remade.add(spec.id);
            continue;
        }
        if (applied.params !== params)
            attempt(state, () => applied.handle.set(spec.params ?? {}));
        for (const [plot, style] of Object.entries(spec.styles ?? {})) {
            if (applied.styles[plot] !== styles[plot])
                attempt(state, () => applied.handle.style(plotKey(plot), style));
        }
        applied.spec = spec;
        applied.params = params;
        applied.styles = styles;
    }
}
const plotKey = (plot) => (/^\d+$/.test(plot) ? Number(plot) : plot);
function sameOrMore(before, after) {
    if (before === undefined)
        return true;
    if (after === undefined)
        return Array.isArray(before) ? before.length === 0 : Object.keys(before).length === 0;
    if (Array.isArray(before) !== Array.isArray(after))
        return false;
    if (Array.isArray(before))
        return after.length >= before.length;
    return Object.keys(before).every((name) => name in after);
}
function syncSignals(state, props) {
    const { chart } = state;
    const map = key(props.signalMap);
    let resend = false;
    if (map !== state.signalMap) {
        state.signalMap = map;
        if (props.signalMap)
            attempt(state, () => chart.signals.setMap(props.signalMap));
        resend = true;
    }
    const next = props.signals;
    if (next === state.signalsRef && !resend)
        return;
    state.signalsRef = next;
    const list = next ?? [];
    const keys = new Map();
    const changed = [];
    for (const signal of list) {
        const k = key(signal);
        keys.set(signal.id, k);
        if (state.signals.get(signal.id) !== k)
            changed.push(signal);
    }
    const removed = [...state.signals.keys()].filter((id) => !keys.has(id));
    const before = state.signals;
    state.signals = keys;
    if (resend) {
        if (list.length > 0 || before.size > 0)
            attempt(state, () => chart.signals.set(list));
        return;
    }
    if (removed.length === 0 && changed.length === 0)
        return;
    if (removed.length > 0 && removed.length >= list.length) {
        attempt(state, () => chart.signals.set(list));
        return;
    }
    for (const id of removed)
        attempt(state, () => chart.signals.clear({ id }));
    if (changed.length > 0)
        attempt(state, () => chart.signals.set(changed, { merge: true }));
}
function syncLines(state, applied, lines, set, remove) {
    const ids = new Set();
    for (const line of lines) {
        ids.add(line.id);
        const k = key(line);
        if (applied.get(line.id) !== k) {
            applied.set(line.id, k);
            attempt(state, () => set(line));
        }
    }
    for (const id of [...applied.keys()]) {
        if (!ids.has(id)) {
            applied.delete(id);
            attempt(state, () => remove(id));
        }
    }
}
function syncTrading(state, trading) {
    const { trading: overlay } = state.chart;
    if (trading.orders || state.orders.size > 0) {
        syncLines(state, state.orders, trading.orders ?? [], (line) => overlay.setOrder(line), (id) => overlay.removeOrder(id));
    }
    if (trading.positions || state.positions.size > 0) {
        syncLines(state, state.positions, trading.positions ?? [], (line) => overlay.setPosition(line), (id) => overlay.removePosition(id));
    }
    if (trading.trades !== state.trades) {
        const had = state.trades !== undefined && state.trades.length > 0;
        state.trades = trading.trades;
        if (trading.trades && trading.trades.length > 0)
            attempt(state, () => overlay.setTrades(trading.trades));
        else if (had)
            attempt(state, () => overlay.clear({ trades: true }));
    }
}
export function disposeSync(state) {
    state.disposed = true;
    for (const off of state.subs.values())
        off();
    state.subs.clear();
}
