import { realTimers } from '../feed.js';
import { intervalMs, parseInterval } from '../interval.js';
import { ReconnectingSocket } from '../socket.js';
import { barOf, feedError, fetchOf, fill, getJson, parseMessage, pollLive, pollPeriod } from './common.js';
const LABEL = 'restWs';
const DEFAULT_FIELDS = { time: 0, open: 1, high: 2, low: 3, close: 4, volume: 5 };
const usable = (item) => item !== null && typeof item === 'object' && 'price' in item
    ? Number.isFinite(item.time) && Number.isFinite(item.price)
    : item !== null && typeof item === 'object' && [item.time, item.open, item.high, item.low, item.close].every(Number.isFinite) && (item.volume === undefined || Number.isFinite(item.volume));
const at = (row, ref) => row !== null && typeof row === 'object' ? row[ref] : undefined;
export function restWs(options) {
    if (typeof options?.historyUrl !== 'string')
        throw feedError(LABEL, 'historyUrl is required');
    const fetch = fetchOf(options, LABEL);
    const timers = options.timers ?? realTimers();
    const fields = options.fields ?? DEFAULT_FIELDS;
    const scale = options.timeUnit === 's' ? 1000 : 1;
    const intervals = options.intervals ?? ['1m'];
    const names = options.intervalNames ?? {};
    const maxLimit = options.maxLimit ?? 1000;
    const feedName = (name) => names[name] ?? name;
    const rowBar = (row) => {
        const bar = barOf(at(row, fields.time), at(row, fields.open), at(row, fields.high), at(row, fields.low), at(row, fields.close), fields.volume === undefined ? undefined : at(row, fields.volume));
        if (bar)
            bar.time *= scale;
        return bar;
    };
    const isLastPage = options.isLastPage ?? ((_body, rows, limit) => rows < limit);
    const history = async (symbol, name, toMs, limit, signal) => {
        const parsed = parseInterval(name);
        if (!parsed || !intervals.includes(name))
            throw feedError(LABEL, `no ${name} bars`);
        const fromMs = Math.max(0, toMs - limit * intervalMs(parsed) + 1);
        const url = fill(options.historyUrl, {
            symbol,
            interval: feedName(name),
            from: Math.floor(fromMs / scale),
            to: Math.floor(toMs / scale),
            limit,
        });
        const body = await getJson(fetch, LABEL, url, { signal });
        const rows = options.rows ? options.rows(body) : body;
        if (!Array.isArray(rows))
            throw feedError(LABEL, `the history from ${url} is not a list of rows`);
        const bars = [];
        for (const row of rows) {
            const bar = rowBar(row);
            if (bar && bar.time <= toMs)
                bars.push(bar);
        }
        bars.sort((a, b) => a.time - b.time);
        return { bars, noMore: isLastPage(body, rows.length, limit) === true };
    };
    return {
        async resolveSymbol(symbol) {
            const given = options.symbols ? options.symbols(symbol) : {};
            if (!given)
                throw feedError(LABEL, `symbol ${symbol} not found`);
            return { name: symbol, baseIntervals: [...intervals], ...given };
        },
        async getBars(request) {
            const limit = Math.max(1, Math.min(maxLimit, Math.floor(request.limit)));
            const parsed = parseInterval(request.interval);
            const to = request.before !== undefined ? request.before - 1 : timers.now();
            return history(request.symbol, request.interval, to, limit, request.signal);
        },
        subscribe(request, onData, onState) {
            const values = { symbol: request.symbol, interval: feedName(request.interval) };
            if (options.streamUrl) {
                const map = options.message ?? ((message) => rowBar(message));
                const socket = new ReconnectingSocket({
                    url: fill(options.streamUrl, values),
                    WebSocket: options.WebSocket,
                    timers,
                    random: options.random,
                    onOpen: (open) => {
                        if (options.subscribeMessage)
                            open.send(fill(options.subscribeMessage, values, false));
                    },
                    onMessage(data) {
                        const message = parseMessage(data);
                        if (message === undefined)
                            return;
                        let mapped;
                        try {
                            mapped = map(message, request);
                        }
                        catch {
                            return;
                        }
                        for (const item of Array.isArray(mapped) ? mapped : mapped ? [mapped] : [])
                            if (usable(item))
                                onData(item);
                    },
                    onState: (state) => onState?.(state === 'open' ? 'live' : 'reconnecting'),
                });
                return () => socket.close();
            }
            const parsed = parseInterval(request.interval);
            const every = options.pollMs ?? pollPeriod(parsed ? intervalMs(parsed) : 60_000);
            return pollLive(timers, every, async (signal) => (await history(request.symbol, request.interval, timers.now(), 2, signal)).bars, onData, onState);
        },
    };
}
