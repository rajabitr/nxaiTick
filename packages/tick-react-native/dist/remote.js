import { PROTOCOL_VERSION, decodeBatch, encodeBatch, toError, } from './protocol.js';
export class RemoteHandle {
    chart;
    ref;
    id;
    constructor(chart, ref) {
        this.chart = chart;
        this.ref = ref;
    }
    set(params) {
        this.chart.call('handle.set', [params], { handle: this.ref });
    }
    style(plot, style) {
        this.chart.call('handle.style', [plot, style], { handle: this.ref });
    }
    remove() {
        this.chart.call('handle.remove', [], { handle: this.ref });
    }
    values(options) {
        return this.chart.ask('handle.values', options === undefined ? [] : [options], { handle: this.ref });
    }
}
export class RemoteChart {
    ready;
    resolveReady;
    queue = [];
    scheduled = false;
    connected = false;
    destroyed = false;
    nextCall = 1;
    nextHandle = 1;
    answers = new Map();
    handlers = new Map();
    handles = new WeakMap();
    feed;
    feedCalls = new Map();
    feedSubs = new Map();
    options;
    constructor(options) {
        this.options = options;
        this.ready = new Promise((resolve) => (this.resolveReady = resolve));
    }
    create(options) {
        const remote = {};
        for (const name of ['theme', 'timeZone', 'symbol', 'interval', 'fontFamily', 'initialBars', 'pageBars', 'staleAfterMs', 'calendar', 'priceAxis', 'precision']) {
            if (options[name] !== undefined)
                remote[name] = options[name];
        }
        this.feed = options.feed;
        this.queue.unshift({ t: 'create', options: remote, feed: options.feed !== undefined });
        this.schedule();
    }
    receive(json) {
        if (this.destroyed)
            return;
        let batch;
        try {
            batch = decodeBatch(json);
        }
        catch (error) {
            return this.problem(error);
        }
        if (batch.version !== PROTOCOL_VERSION) {
            return this.problem(new Error(`nxaiTick bridge: the page speaks protocol ${batch.version}, React Native ${PROTOCOL_VERSION}`));
        }
        for (const message of batch.messages)
            this.dispatch(message);
    }
    call(path, args, extra = {}) {
        this.post({ t: 'call', path, args, ...extra });
    }
    ask(path, args, extra = {}) {
        if (this.destroyed)
            return Promise.reject(new Error('nxaiTick bridge: the chart was destroyed'));
        const id = this.nextCall++;
        return new Promise((resolve, reject) => {
            this.answers.set(id, { resolve, reject });
            this.call(path, args, { ...extra, id });
        });
    }
    post(message) {
        if (this.destroyed)
            return;
        this.queue.push(message);
        this.schedule();
    }
    schedule() {
        if (this.scheduled || !this.connected)
            return;
        this.scheduled = true;
        (this.options.schedule ?? queueMicrotask)(() => this.flush());
    }
    flush() {
        this.scheduled = false;
        if (!this.connected || this.queue.length === 0)
            return;
        const batch = this.queue;
        this.queue = [];
        this.options.send(encodeBatch(batch, (value) => (value instanceof RemoteHandle ? value.ref : this.handles.get(value))));
    }
    dispatch(message) {
        switch (message.t) {
            case 'hello':
                if (this.connected) {
                    this.options.onReload?.();
                    return;
                }
                if (message.version !== PROTOCOL_VERSION) {
                    return this.problem(new Error(`nxaiTick bridge: the page speaks protocol ${message.version}, React Native ${PROTOCOL_VERSION}`));
                }
                this.connected = true;
                this.schedule();
                return;
            case 'ready':
                this.resolveReady();
                return;
            case 'result': {
                const answer = this.answers.get(message.id);
                if (!answer)
                    return;
                this.answers.delete(message.id);
                if (message.ok)
                    answer.resolve(message.value);
                else
                    answer.reject(toError(message.error));
                return;
            }
            case 'event':
                for (const handler of [...(this.handlers.get(message.event) ?? [])])
                    handler(message.value);
                return;
            case 'error':
                return this.problem(toError(message.error));
            case 'feedCall':
                return this.feedCall(message.id, message.method, message.args);
            case 'feedCancel':
                this.feedCalls.get(message.id)?.abort();
                this.feedCalls.delete(message.id);
                return;
            case 'feedSubscribe': {
                if (!this.feed)
                    return this.problem(new Error('nxaiTick bridge: the page subscribed, but there is no feed'));
                try {
                    const stop = this.feed.subscribe(message.request, (data) => this.post({ t: 'feedData', sub: message.sub, data }), (state) => this.post({ t: 'feedState', sub: message.sub, state }));
                    this.feedSubs.set(message.sub, stop);
                }
                catch (error) {
                    this.problem(error);
                }
                return;
            }
            case 'feedUnsubscribe':
                this.feedSubs.get(message.sub)?.();
                this.feedSubs.delete(message.sub);
                return;
        }
    }
    feedCall(id, method, args) {
        const feed = this.feed;
        const reply = (ok, value) => {
            if (!this.feedCalls.delete(id))
                return;
            this.post(ok ? { t: 'feedResult', id, ok, value } : { t: 'feedResult', id, ok, error: value instanceof Error ? value : new Error(String(value)) });
        };
        const controller = new AbortController();
        this.feedCalls.set(id, controller);
        const run = feed?.[method];
        if (!run || !['resolveSymbol', 'getBars', 'searchSymbols'].includes(method)) {
            return reply(false, new Error(`nxaiTick bridge: the feed has no ${method}`));
        }
        const given = method === 'getBars' ? [{ ...args[0], signal: controller.signal }] : args;
        let result;
        try {
            result = Promise.resolve(run.apply(feed, given));
        }
        catch (error) {
            return reply(false, error);
        }
        result.then((value) => reply(true, value), (error) => reply(false, error));
    }
    problem(error) {
        if (this.options.onError)
            this.options.onError(error);
        else if (this.handlers.get('error')?.size)
            this.dispatch({ t: 'event', event: 'error', value: error });
        else
            console.error(error);
    }
    setData(bars, options) {
        this.call('setData', options === undefined ? [bars] : [bars, options]);
    }
    setSymbol(symbol) {
        return this.ask('setSymbol', [symbol]);
    }
    setInterval(interval) {
        return this.ask('setInterval', [interval]);
    }
    setTimeZone(timeZone) {
        this.call('setTimeZone', [timeZone]);
    }
    setFeed(feed, options) {
        this.feed = feed;
        return this.ask('setFeed', [{ $feed: 1 }, options]);
    }
    on(name, handler) {
        let set = this.handlers.get(name);
        if (!set)
            this.handlers.set(name, (set = new Set()));
        if (set.size === 0)
            this.post({ t: 'on', event: name });
        const entry = handler;
        set.add(entry);
        return () => {
            if (set.delete(entry) && set.size === 0)
                this.post({ t: 'off', event: name });
        };
    }
    setTheme(theme) {
        this.call('setTheme', [theme]);
    }
    setType(type, options) {
        this.call('setType', options === undefined ? [type] : [type, options]);
    }
    setCrosshairMode(mode) {
        this.call('setCrosshairMode', [mode]);
    }
    setStyle(colors) {
        this.call('setStyle', [colors]);
    }
    setPrecision(precision) {
        this.call('setPrecision', [precision ?? 'auto']);
    }
    setCalendar(calendar) {
        this.call('setCalendar', [calendar]);
    }
    setPriceAxisSide(side) {
        this.call('setPriceAxisSide', [side]);
    }
    setVisibleRange(range) {
        this.call('setVisibleRange', [{ from: +range.from, to: +range.to }]);
    }
    setCrosshair(at) {
        this.call('setCrosshair', [at !== null && typeof at === 'object' ? { ...at, time: +at.time } : at]);
    }
    saveLayout() {
        return this.ask('saveLayout', []);
    }
    loadLayout(layout) {
        return this.ask('loadLayout', [layout]);
    }
    addPane(weight) {
        return this.ask('addPane', weight === undefined ? [] : [weight]);
    }
    removePane(pane) {
        this.call('removePane', [pane]);
    }
    setPaneWeights(weights) {
        this.call('setPaneWeights', [weights]);
    }
    setScaleMode(mode, side = 'right', pane = 0) {
        this.call('scale.setMode', [side, pane, mode]);
    }
    setScaleRange(range, side = 'right', pane = 0) {
        this.call('scale.setRange', [side, pane, range]);
    }
    setScaleAuto(side = 'right', pane = 0) {
        this.call('scale.setAuto', [side, pane]);
    }
    addIndicator(name, params, options) {
        return this.made('addIndicator', [name, params, options]);
    }
    addCompare(symbolOrBars, options) {
        return this.made('addCompare', options === undefined ? [symbolOrBars] : [symbolOrBars, options]);
    }
    made(path, args) {
        const handle = new RemoteHandle(this, this.nextHandle++);
        this.handles.set(handle, handle.ref);
        const id = this.nextCall++;
        this.answers.set(id, {
            resolve: (value) => (handle.id = value?.id),
            reject: (error) => {
                if (!this.destroyed)
                    this.problem(error);
            },
        });
        this.call(path, trimUndefined(args), { ret: handle.ref, id });
        return handle;
    }
    values(options) {
        return this.ask('values', options === undefined ? [] : [options]);
    }
    fit() {
        this.call('fit', []);
    }
    redraw() {
        this.call('redraw', []);
    }
    signals = {
        setMap: (map) => this.call('signals.setMap', [map]),
        set: (signals, options) => this.call('signals.set', options === undefined ? [signals] : [signals, options]),
        clear: (options) => this.call('signals.clear', options === undefined ? [] : [options]),
    };
    drawings = {
        setTool: (tool, options) => this.call('drawings.setTool', trimUndefined([tool, options])),
        add: (tool, anchors, style, options) => this.ask('drawings.add', trimUndefined([tool, anchors, style, options])),
        update: (id, anchors, style) => this.call('drawing.update', trimUndefined([id, anchors ?? null, style])),
        lock: (id, locked = true) => this.call('drawing.lock', [id, locked]),
        hide: (id, hidden = true) => this.call('drawing.hide', [id, hidden]),
        select: (id) => this.call('drawing.select', [id]),
        setAlert: (id, options) => this.ask('drawing.setAlert', trimUndefined([id, options])),
        removeAlert: (id) => this.call('drawings.removeAlert', [id]),
        remove: (id) => this.call('drawings.remove', [id]),
        clear: () => this.call('drawings.clear', []),
        undo: () => this.call('drawings.undo', []),
        redo: () => this.call('drawings.redo', []),
        setMagnet: (mode) => this.call('drawings.setMagnet', [mode]),
        setDefaults: (tool, style) => this.call('drawings.setDefaults', [tool, style]),
        export: () => this.ask('drawings.export', []),
        import: (json, options) => this.call('drawings.import', options === undefined ? [json] : [json, options]),
    };
    trading = {
        setOrder: (order) => this.call('trading.setOrder', [order]),
        removeOrder: (id) => this.call('trading.removeOrder', [id]),
        setPosition: (position) => this.call('trading.setPosition', [position]),
        removePosition: (id) => this.call('trading.removePosition', [id]),
        acceptDrag: (id) => this.call('trading.acceptDrag', [id]),
        rejectDrag: (id) => this.call('trading.rejectDrag', [id]),
        setTrades: (trades, options) => this.call('trading.setTrades', options === undefined ? [trades] : [trades, options]),
        clear: (options) => this.call('trading.clear', options === undefined ? [] : [options]),
    };
    replay = {
        start: (at) => this.call('replay.start', [at]),
        stop: () => this.call('replay.stop', []),
        play: (options) => this.call('replay.play', options === undefined ? [] : [options]),
        pause: () => this.call('replay.pause', []),
        step: (n) => this.call('replay.step', n === undefined ? [] : [n]),
        back: (n) => this.call('replay.back', n === undefined ? [] : [n]),
        seek: (at) => this.call('replay.seek', [at]),
    };
    destroy() {
        if (this.destroyed)
            return;
        this.post({ t: 'destroy' });
        this.flush();
        this.abandon();
    }
    abandon() {
        this.destroyed = true;
        this.queue = [];
        for (const stop of this.feedSubs.values())
            stop();
        this.feedSubs.clear();
        for (const controller of this.feedCalls.values())
            controller.abort();
        this.feedCalls.clear();
        for (const answer of this.answers.values())
            answer.reject(new Error('nxaiTick bridge: the chart was destroyed'));
        this.answers.clear();
        this.handlers.clear();
    }
}
function trimUndefined(args) {
    let end = args.length;
    while (end > 0 && args[end - 1] === undefined)
        end--;
    return args.slice(0, end);
}
