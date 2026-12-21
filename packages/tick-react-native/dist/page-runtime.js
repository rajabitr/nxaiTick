import { COALESCED_EVENTS, PROTOCOL_VERSION, decodeBatch, encodeBatch, } from './protocol.js';
const chartCall = (name) => (chart, args) => chart[name](...args);
const sub = (part, name) => (chart, args) => chart[part][name](...args);
const CALLS = {};
for (const name of [
    'setData',
    'setSymbol',
    'setInterval',
    'setTimeZone',
    'setFeed',
    'setTheme',
    'setType',
    'setStyle',
    'setPrecision',
    'setCalendar',
    'setPriceAxisSide',
    'setVisibleRange',
    'setCrosshair',
    'setCrosshairMode',
    'saveLayout',
    'loadLayout',
    'addPane',
    'removePane',
    'setPaneWeights',
    'addIndicator',
    'addCompare',
    'values',
    'fit',
    'redraw',
]) {
    CALLS[name] = chartCall(name);
}
CALLS['scale.setMode'] = (chart, [side, pane, mode]) => chart.scale(side, pane).setMode(mode);
CALLS['scale.setRange'] = (chart, [side, pane, range]) => chart.scale(side, pane).setRange(range);
CALLS['scale.setAuto'] = (chart, [side, pane]) => chart.scale(side, pane).setAuto(true);
for (const name of ['setMap', 'set', 'clear'])
    CALLS[`signals.${name}`] = sub('signals', name);
for (const name of ['setTool', 'remove', 'clear', 'undo', 'redo', 'setMagnet', 'export', 'import', 'setDefaults', 'removeAlert']) {
    CALLS[`drawings.${name}`] = sub('drawings', name);
}
CALLS['drawings.add'] = (chart, args) => chart.drawings.add(...args).id;
for (const name of ['update', 'lock', 'hide', 'select', 'toFront', 'toBack', 'setAlert']) {
    CALLS[`drawing.${name}`] = (chart, [id, ...rest]) => chart.drawings.get(id)[name](...rest);
}
for (const name of ['setOrder', 'removeOrder', 'setPosition', 'removePosition', 'setTrades', 'clear', 'acceptDrag', 'rejectDrag']) {
    CALLS[`trading.${name}`] = sub('trading', name);
}
for (const name of ['start', 'stop', 'play', 'pause', 'step', 'back', 'seek', 'pick'])
    CALLS[`replay.${name}`] = sub('replay', name);
for (const name of ['set', 'style', 'remove', 'values']) {
    CALLS[`handle.${name}`] = (_chart, args, handle) => handle[name](...args);
}
const CREATE_KEYS = ['theme', 'timeZone', 'symbol', 'interval', 'fontFamily', 'initialBars', 'pageBars', 'staleAfterMs', 'calendar', 'priceAxis', 'precision'];
export function startPage(options) {
    const schedule = options.schedule ?? queueMicrotask;
    let chart;
    let destroyed = false;
    const handles = new Map();
    const events = new Map();
    let queue = [];
    let scheduled = false;
    const flush = () => {
        scheduled = false;
        if (queue.length === 0)
            return;
        const batch = queue;
        queue = [];
        options.post(encodeBatch(batch));
    };
    const send = (message) => {
        if (message.t === 'event' && COALESCED_EVENTS.has(message.event)) {
            const at = queue.findIndex((queued) => queued.t === 'event' && queued.event === message.event);
            if (at >= 0) {
                queue[at] = message;
                return;
            }
        }
        queue.push(message);
        if (!scheduled) {
            scheduled = true;
            schedule(flush);
        }
    };
    const fail = (error) => send({ t: 'error', error: fields(error) });
    let nextRequest = 1;
    let nextSub = 1;
    const requests = new Map();
    const subs = new Map();
    const ask = (method, args, signal) => new Promise((resolve, reject) => {
        if (signal?.aborted)
            return reject(signal.reason ?? new Error('aborted'));
        const id = nextRequest++;
        requests.set(id, { resolve, reject });
        signal?.addEventListener('abort', () => {
            if (!requests.delete(id))
                return;
            send({ t: 'feedCancel', id });
            reject(signal.reason ?? new Error('aborted'));
        });
        send({ t: 'feedCall', id, method, args });
    });
    const remoteFeed = () => ({
        resolveSymbol: (symbol) => ask('resolveSymbol', [symbol]),
        getBars: ({ signal, ...request }) => ask('getBars', [request], signal),
        searchSymbols: (query) => ask('searchSymbols', [query]),
        subscribe(request, onData, onState) {
            const id = nextSub++;
            subs.set(id, { onData, onState });
            send({ t: 'feedSubscribe', sub: id, request });
            return () => {
                if (subs.delete(id))
                    send({ t: 'feedUnsubscribe', sub: id });
            };
        },
    });
    const create = (message) => {
        if (chart)
            return fail(new Error('nxaiTick bridge: the chart was created already'));
        const chartOptions = { wasm: options.wasm };
        for (const name of CREATE_KEYS) {
            const value = message.options?.[name];
            if (value !== undefined)
                chartOptions[name] = value;
        }
        if (message.feed)
            chartOptions.feed = remoteFeed();
        try {
            chart = options.createChart(options.container, chartOptions);
        }
        catch (error) {
            return fail(error);
        }
        chart.ready.then(() => send({ t: 'ready' }), (error) => fail(error));
    };
    const call = (message) => {
        const reply = (ok, value) => {
            if (message.id !== undefined)
                send(ok ? { t: 'result', id: message.id, ok, value } : { t: 'result', id: message.id, ok, error: fields(value) });
            else if (!ok)
                fail(value);
        };
        const run = CALLS[message.path];
        if (!run)
            return reply(false, new Error(`nxaiTick bridge: there is no method ${message.path}`));
        if (!chart)
            return reply(false, new Error(`nxaiTick bridge: ${message.path} before create`));
        const handle = message.handle === undefined ? undefined : handles.get(message.handle);
        if (message.path.startsWith('handle.') && !handle)
            return reply(false, new Error(`nxaiTick bridge: there is no handle ${message.handle}`));
        let result;
        try {
            const args = Array.isArray(message.args) ? message.args.map((arg) => (arg === null ? undefined : arg)) : [];
            result = run(chart, args, handle);
        }
        catch (error) {
            return reply(false, error);
        }
        if (message.ret !== undefined) {
            handles.set(message.ret, result);
            result = { id: result.id };
        }
        if (message.path === 'handle.remove' && message.handle !== undefined)
            handles.delete(message.handle);
        if (result && typeof result.then === 'function') {
            result.then((value) => reply(true, value), (error) => reply(false, error));
        }
        else
            reply(true, result);
    };
    const dispatch = (message) => {
        switch (message.t) {
            case 'create':
                return create(message);
            case 'call':
                return call(message);
            case 'on': {
                if (!chart || events.has(message.event))
                    return;
                const name = message.event;
                try {
                    events.set(message.event, chart.on(name, (value) => send({ t: 'event', event: message.event, value })));
                }
                catch (error) {
                    fail(error);
                }
                return;
            }
            case 'off':
                events.get(message.event)?.();
                events.delete(message.event);
                return;
            case 'feedResult': {
                const waiting = requests.get(message.id);
                if (!waiting)
                    return;
                requests.delete(message.id);
                if (message.ok)
                    waiting.resolve(message.value);
                else
                    waiting.reject(message.error instanceof Error ? message.error : new Error(String(message.error)));
                return;
            }
            case 'feedData':
                subs.get(message.sub)?.onData(message.data);
                return;
            case 'feedState':
                subs.get(message.sub)?.onState?.(message.state);
                return;
            case 'destroy':
                return destroy();
            default:
                fail(new Error(`nxaiTick bridge: unknown message ${JSON.stringify(message.t)}`));
        }
    };
    const receive = (json) => {
        if (destroyed)
            return;
        let batch;
        try {
            batch = decodeBatch(json, { handle: (n) => handles.get(n), feed: remoteFeed });
        }
        catch (error) {
            return fail(error);
        }
        if (batch.version !== PROTOCOL_VERSION) {
            return fail(new Error(`nxaiTick bridge: React Native speaks protocol ${batch.version}, the page ${PROTOCOL_VERSION}`));
        }
        for (const message of batch.messages)
            dispatch(message);
    };
    const destroy = () => {
        if (destroyed)
            return;
        for (const off of events.values())
            off();
        events.clear();
        chart?.destroy();
        handles.clear();
        flush();
        destroyed = true;
    };
    send({ t: 'hello', version: PROTOCOL_VERSION });
    return {
        receive,
        get chart() {
            return chart;
        },
        destroy,
    };
}
const fields = (error) => (error instanceof Error ? error : new Error(String(error)));
