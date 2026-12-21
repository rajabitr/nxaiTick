import { ReconnectingSocket } from '../socket.js';
import { barOf, decimalsOf, feedError, fetchOf, getJson, parseMessage } from './common.js';
const LABEL = 'binance';
export const BINANCE_INTERVALS = ['1s', '1m', '3m', '5m', '15m', '30m', '1h', '2h', '4h', '6h', '8h', '12h', '1d', '3d', '1w', '1M'];
export function toBinanceInterval(name, market = 'spot') {
    return intervalsOf(market).includes(name) ? name : undefined;
}
export function fromBinanceInterval(name, market = 'spot') {
    return intervalsOf(market).includes(name) ? name : undefined;
}
const intervalsOf = (market) => (market === 'spot' ? BINANCE_INTERVALS : BINANCE_INTERVALS.slice(1));
const MOST = { spot: 1000, usdm: 1500 };
export function binance(options = {}) {
    const market = options.market ?? 'spot';
    if (market !== 'spot' && market !== 'usdm')
        throw feedError(LABEL, `market ${JSON.stringify(market)} is not 'spot' or 'usdm'`);
    const fetch = fetchOf(options, LABEL);
    const rest = (options.restUrl ?? (market === 'spot' ? 'https://data-api.binance.vision' : 'https://fapi.binance.com')).replace(/\/$/, '');
    const stream = (options.streamUrl ?? (market === 'spot' ? 'wss://data-stream.binance.vision/ws' : 'wss://fstream.binance.com/market/ws')).replace(/\/$/, '');
    const api = market === 'spot' ? '/api/v3' : '/fapi/v1';
    const intervals = intervalsOf(market);
    let all;
    const allSymbols = () => {
        all ??= getJson(fetch, LABEL, `${rest}${api}/exchangeInfo`).then(symbolsOf, (error) => {
            all = undefined;
            throw error;
        });
        return all;
    };
    const resolved = new Map();
    const info = (entry) => {
        const tick = entry.filters?.find((filter) => filter.filterType === 'PRICE_FILTER')?.tickSize;
        const precision = decimalsOf(tick) ?? (Number.isInteger(entry.pricePrecision) ? entry.pricePrecision : undefined);
        return {
            name: entry.symbol,
            description: entry.baseAsset && entry.quoteAsset ? `${entry.baseAsset} / ${entry.quoteAsset}` : undefined,
            pricePrecision: precision,
            baseIntervals: [...intervals],
            timeZone: 'UTC',
        };
    };
    const resolve = async (symbol) => {
        const name = String(symbol).toUpperCase();
        let found;
        if (market === 'spot') {
            try {
                found = symbolsOf(await getJson(fetch, LABEL, `${rest}${api}/exchangeInfo?symbol=${encodeURIComponent(name)}`))[0];
            }
            catch (error) {
                if (/Invalid symbol/i.test(error.message))
                    found = undefined;
                else
                    throw error;
            }
        }
        else {
            found = (await allSymbols()).find((entry) => entry.symbol === name);
        }
        if (!found)
            throw feedError(LABEL, `symbol ${name} not found on ${market}`);
        return info(found);
    };
    return {
        resolveSymbol(symbol) {
            const key = String(symbol).toUpperCase();
            let promise = resolved.get(key);
            if (!promise) {
                promise = resolve(key);
                resolved.set(key, promise);
                promise.catch(() => resolved.delete(key));
            }
            return promise;
        },
        async getBars(request) {
            if (!intervals.includes(request.interval))
                throw feedError(LABEL, `no ${request.interval} klines on ${market}`);
            const limit = Math.max(1, Math.min(MOST[market], Math.floor(request.limit)));
            let url = `${rest}${api}/klines?symbol=${encodeURIComponent(request.symbol.toUpperCase())}&interval=${request.interval}&limit=${limit}`;
            if (request.before !== undefined)
                url += `&endTime=${request.before - 1}`;
            const body = await getJson(fetch, LABEL, url, { signal: request.signal });
            if (!Array.isArray(body))
                throw feedError(LABEL, `the klines from ${url} are not a list`);
            const bars = [];
            for (const row of body) {
                if (!Array.isArray(row))
                    continue;
                const bar = barOf(row[0], row[1], row[2], row[3], row[4], row[5]);
                if (bar && (request.before === undefined || bar.time < request.before))
                    bars.push(bar);
            }
            return { bars, noMore: body.length < limit };
        },
        subscribe(request, onData, onState) {
            const name = `${request.symbol.toLowerCase()}@kline_${request.interval}`;
            const socket = new ReconnectingSocket({
                url: `${stream}/${name}`,
                WebSocket: options.WebSocket,
                timers: options.timers,
                random: options.random,
                heartbeatMs: 75_000,
                keepAlive: { message: JSON.stringify({ method: 'LIST_SUBSCRIPTIONS', id: 1 }), everyMs: 30_000 },
                onMessage(data) {
                    const bar = klineBar(parseMessage(data));
                    if (bar)
                        onData(bar);
                },
                onState: (state) => onState?.(state === 'open' ? 'live' : 'reconnecting'),
            });
            return () => socket.close();
        },
        async searchSymbols(query) {
            const text = String(query).toUpperCase();
            const found = (await allSymbols()).filter((entry) => entry.symbol.includes(text) && (entry.status ?? 'TRADING') === 'TRADING');
            found.sort((a, b) => Number(b.symbol.startsWith(text)) - Number(a.symbol.startsWith(text)) || a.symbol.length - b.symbol.length);
            return found.slice(0, 50).map(info);
        },
    };
}
function symbolsOf(body) {
    const symbols = body?.symbols;
    if (!Array.isArray(symbols))
        throw feedError(LABEL, 'exchangeInfo has no list of symbols');
    return symbols.filter((entry) => typeof entry?.symbol === 'string');
}
export function klineBar(message) {
    if (message === null || typeof message !== 'object')
        return undefined;
    const { e, k: kline } = message;
    if (e !== 'kline' || kline === null || typeof kline !== 'object')
        return undefined;
    return barOf(kline.t, kline.o, kline.h, kline.l, kline.c, kline.v);
}
