import { realTimers } from '../feed.js';
import { intervalMs, intervalName, parseInterval } from '../interval.js';
import { barOf, feedError, fetchOf, getJson, pollLive, pollPeriod, serverMessage } from './common.js';
const LABEL = 'udf';
export function toUdfResolution(name) {
    const parsed = parseInterval(name);
    if (!parsed)
        return undefined;
    const { unit, count } = parsed;
    return unit === 1 ? `${count}S` : unit === 2 ? `${count}` : unit === 3 ? `${count * 60}` : `${count}${' DWM'[unit - 3]}`;
}
export function fromUdfResolution(resolution) {
    const parts = String(resolution).toUpperCase().match(/^(\d*)([SDWM]?)$/);
    if (!parts || (parts[1] === '' && parts[2] === ''))
        return undefined;
    const count = parts[1] === '' ? 1 : Number(parts[1]);
    let value;
    if (parts[2] === '')
        value = count % 60 === 0 && count <= 1440 ? { unit: 3, count: count / 60 } : { unit: 2, count };
    else
        value = { unit: { S: 1, D: 4, W: 5, M: 6 }[parts[2]], count };
    const name = intervalName(value);
    return parseInterval(name) ? name : undefined;
}
export function udf(options) {
    if (typeof options?.baseUrl !== 'string')
        throw feedError(LABEL, 'baseUrl is required');
    const fetch = fetchOf(options, LABEL);
    const timers = options.timers ?? realTimers();
    const base = options.baseUrl.replace(/\/$/, '');
    let config;
    const getConfig = () => {
        config ??= getJson(fetch, LABEL, `${base}/config`).then((body) => (body ?? {}), (error) => {
            config = undefined;
            throw error;
        });
        return config;
    };
    const history = async (symbol, name, before, limit, signal) => {
        const resolution = toUdfResolution(name);
        const parsed = parseInterval(name);
        if (!resolution || !parsed)
            throw feedError(LABEL, `no resolution for ${name}`);
        const ms = parsed.unit === 6 ? parsed.count * 31 * 86_400_000 : intervalMs(parsed);
        let to = Math.floor((before === undefined ? timers.now() : before - 1) / 1000);
        for (let attempt = 0; attempt < 2; attempt++) {
            const from = Math.max(0, to - Math.ceil((limit * ms) / 1000));
            const url = `${base}/history?symbol=${encodeURIComponent(symbol)}&resolution=${encodeURIComponent(resolution)}&from=${from}&to=${to}&countback=${limit}`;
            const body = (await getJson(fetch, LABEL, url, { signal }));
            if (body?.s === 'no_data') {
                if (typeof body.nextTime === 'number' && attempt === 0 && body.nextTime < to) {
                    to = body.nextTime;
                    continue;
                }
                return { bars: [], noMore: true };
            }
            if (body?.s !== 'ok')
                throw feedError(LABEL, `history of ${symbol}: ${serverMessage(body) ?? `status ${JSON.stringify(body?.s)}`}`);
            const columns = ['t', 'o', 'h', 'l', 'c'].map((key) => body[key]);
            if (!columns.every(Array.isArray))
                throw feedError(LABEL, `history of ${symbol} has no t, o, h, l and c lists`);
            const [t, o, h, l, c] = columns;
            const v = Array.isArray(body.v) ? body.v : undefined;
            const bars = [];
            for (let i = 0; i < t.length; i++) {
                const bar = barOf(Number(t[i]) * 1000, o[i], h[i], l[i], c[i], v?.[i]);
                if (bar && (before === undefined || bar.time < before))
                    bars.push(bar);
            }
            bars.sort((a, b) => a.time - b.time);
            return { bars, noMore: false };
        }
        return { bars: [], noMore: true };
    };
    return {
        async resolveSymbol(symbol) {
            const [server, body] = await Promise.all([
                getConfig(),
                getJson(fetch, LABEL, `${base}/symbols?symbol=${encodeURIComponent(symbol)}`),
            ]);
            if (!body || body.s === 'error' || (body.name === undefined && body.ticker === undefined)) {
                throw feedError(LABEL, `symbol ${symbol} not found${body?.errmsg ? ` (${body.errmsg})` : ''}`);
            }
            const resolutions = body.supported_resolutions ?? server.supported_resolutions ?? ['1D'];
            const baseIntervals = resolutions.map(fromUdfResolution).filter((name) => name !== undefined);
            const scale = Number(body.pricescale);
            const precision = scale >= 1 ? Math.round(Math.log10(scale)) : undefined;
            const info = {
                name: body.ticker ?? body.name ?? symbol,
                description: body.description,
                pricePrecision: precision !== undefined && 10 ** precision === scale ? precision : undefined,
                baseIntervals,
                timeZone: body.timezone,
            };
            return info;
        },
        getBars(request) {
            return history(request.symbol, request.interval, request.before, Math.max(1, Math.floor(request.limit)), request.signal);
        },
        subscribe(request, onData, onState) {
            const parsed = parseInterval(request.interval);
            const every = options.pollMs ?? pollPeriod(parsed ? intervalMs(parsed) : 60_000);
            return pollLive(timers, every, async (signal) => (await history(request.symbol, request.interval, undefined, 2, signal)).bars, onData, onState);
        },
        async searchSymbols(query) {
            const body = await getJson(fetch, LABEL, `${base}/search?query=${encodeURIComponent(query)}&limit=50`);
            if (!Array.isArray(body))
                return [];
            return body
                .filter((entry) => typeof entry?.symbol === 'string')
                .map((entry) => ({ name: entry.symbol, description: entry.description, baseIntervals: [] }));
        },
    };
}
