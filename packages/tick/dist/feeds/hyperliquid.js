import { intervalMs, parseInterval } from '../interval.js';
import { ReconnectingSocket } from '../socket.js';
import { barOf, feedError, fetchOf, getJson, parseMessage } from './common.js';
const LABEL = 'hyperliquid';
export const HYPERLIQUID_INTERVALS = ['1m', '3m', '5m', '15m', '30m', '1h', '2h', '4h', '8h', '12h', '1d', '3d', '1w', '1M'];
export const toHyperliquidInterval = (name) => (HYPERLIQUID_INTERVALS.includes(name) ? name : undefined);
export const fromHyperliquidInterval = (name) => (HYPERLIQUID_INTERVALS.includes(name) ? name : undefined);
export const HYPERLIQUID_DEPTH = 5000;
const MAX_DECIMALS = 6;
export function hyperliquid(options = {}) {
    const fetch = fetchOf(options, LABEL);
    const rest = (options.restUrl ?? 'https://api.hyperliquid.xyz').replace(/\/$/, '');
    const streamUrl = options.streamUrl ?? 'wss://api.hyperliquid.xyz/ws';
    const now = () => options.timers?.now() ?? Date.now();
    const post = (body, signal) => getJson(fetch, LABEL, `${rest}/info`, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(body),
        signal,
    });
    let meta;
    const assets = () => {
        meta ??= post({ type: 'meta' }).then((body) => {
            const universe = body?.universe;
            if (!Array.isArray(universe))
                throw feedError(LABEL, 'meta has no universe');
            return universe.filter((asset) => typeof asset?.name === 'string');
        }, (error) => {
            meta = undefined;
            throw error;
        });
        return meta;
    };
    const info = (asset) => ({
        name: asset.name,
        description: `${asset.name} perpetual${asset.isDelisted ? ' (delisted)' : ''}`,
        pricePrecision: Number.isInteger(asset.szDecimals) ? Math.max(0, MAX_DECIMALS - asset.szDecimals) : undefined,
        baseIntervals: [...HYPERLIQUID_INTERVALS],
        timeZone: 'UTC',
    });
    return {
        async resolveSymbol(symbol) {
            const asset = (await assets()).find((entry) => entry.name === symbol);
            if (!asset)
                throw feedError(LABEL, `coin ${symbol} not found`);
            return info(asset);
        },
        async getBars(request) {
            const parsed = HYPERLIQUID_INTERVALS.includes(request.interval) ? parseInterval(request.interval) : undefined;
            if (!parsed)
                throw feedError(LABEL, `no ${request.interval} candles`);
            const ms = parsed.unit === 6 ? parsed.count * 31 * 86_400_000 : intervalMs(parsed);
            const limit = Math.max(1, Math.min(HYPERLIQUID_DEPTH, Math.floor(request.limit)));
            const endTime = request.before === undefined ? now() : request.before - 1;
            const startTime = Math.max(0, endTime + 1 - limit * ms);
            const body = await post({ type: 'candleSnapshot', req: { coin: request.symbol, interval: request.interval, startTime, endTime } }, request.signal);
            if (!Array.isArray(body))
                throw feedError(LABEL, `the candles of ${request.symbol} are not a list`);
            const bars = [];
            for (const candle of body) {
                const bar = candleBar(candle);
                if (bar && bar.time >= startTime && bar.time <= endTime)
                    bars.push(bar);
            }
            const kept = now() - HYPERLIQUID_DEPTH * ms;
            return { bars, noMore: bars.length === 0 || startTime <= kept };
        },
        subscribe(request, onData, onState) {
            const subscription = { type: 'candle', coin: request.symbol, interval: request.interval };
            const socket = new ReconnectingSocket({
                url: streamUrl,
                WebSocket: options.WebSocket,
                timers: options.timers,
                random: options.random,
                heartbeatMs: 75_000,
                keepAlive: { message: JSON.stringify({ method: 'ping' }), everyMs: 30_000 },
                onOpen: (open) => open.send(JSON.stringify({ method: 'subscribe', subscription })),
                onMessage(data) {
                    const message = parseMessage(data);
                    if (message?.channel !== 'candle' || message.data?.s !== request.symbol || message.data.i !== request.interval)
                        return;
                    const bar = candleBar(message.data);
                    if (bar)
                        onData(bar);
                },
                onState: (state) => onState?.(state === 'open' ? 'live' : 'reconnecting'),
            });
            return () => {
                socket.send(JSON.stringify({ method: 'unsubscribe', subscription }));
                socket.close();
            };
        },
        async searchSymbols(query) {
            const text = String(query).toUpperCase();
            return (await assets())
                .filter((asset) => !asset.isDelisted && asset.name.toUpperCase().includes(text))
                .slice(0, 50)
                .map(info);
        },
    };
}
export function candleBar(candle) {
    if (candle === null || typeof candle !== 'object')
        return undefined;
    const { t, o, h, l, c, v } = candle;
    return barOf(t, o, h, l, c, v);
}
