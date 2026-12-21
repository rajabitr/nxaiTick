// Hyperliquid perpetuals: candles from the `info` endpoint, live candles over WebSocket.
//
// Written from Hyperliquid's public API documentation and from responses recorded from it:
// `POST /info` with `{ type: 'candleSnapshot' }` and `{ type: 'meta' }`, and the WebSocket
// subscription `{ type: 'candle', coin, interval }`.

import type { Bar, BarsRequest, BarsResult, DataFeed, FeedState, StreamRequest, SymbolInfo } from '../feed.js';
import { intervalMs, parseInterval } from '../interval.js';
import { ReconnectingSocket } from '../socket.js';
import { type NetworkOptions, barOf, feedError, fetchOf, getJson, parseMessage } from './common.js';

export interface HyperliquidOptions extends NetworkOptions {
  /** Default `https://api.hyperliquid.xyz`. */
  restUrl?: string;
  /** Default `wss://api.hyperliquid.xyz/ws`. */
  streamUrl?: string;
}

const LABEL = 'hyperliquid';

/** The candle intervals Hyperliquid serves. Its names are the chart's names. */
export const HYPERLIQUID_INTERVALS = ['1m', '3m', '5m', '15m', '30m', '1h', '2h', '4h', '8h', '12h', '1d', '3d', '1w', '1M'];

/** Hyperliquid's name for a chart interval name, or undefined. */
export const toHyperliquidInterval = (name: string): string | undefined => (HYPERLIQUID_INTERVALS.includes(name) ? name : undefined);

/** The chart's name for a Hyperliquid interval name, or undefined. */
export const fromHyperliquidInterval = (name: string): string | undefined => (HYPERLIQUID_INTERVALS.includes(name) ? name : undefined);

/** Hyperliquid keeps only the most recent 5000 candles of each interval. */
export const HYPERLIQUID_DEPTH = 5000;

/** Prices of a perpetual have at most this many decimals, less the size decimals. */
const MAX_DECIMALS = 6;

interface Asset {
  name: string;
  szDecimals?: number;
  isDelisted?: boolean;
}

/**
 * A feed of Hyperliquid perpetuals, by coin name (`'BTC'`, `'ETH'`). Public endpoints
 * only. Hyperliquid keeps the most recent 5000 candles of each interval, so history ends
 * there.
 */
export function hyperliquid(options: HyperliquidOptions = {}): DataFeed {
  const fetch = fetchOf(options, LABEL);
  const rest = (options.restUrl ?? 'https://api.hyperliquid.xyz').replace(/\/$/, '');
  const streamUrl = options.streamUrl ?? 'wss://api.hyperliquid.xyz/ws';
  const now = (): number => options.timers?.now() ?? Date.now();

  const post = (body: unknown, signal?: AbortSignal): Promise<unknown> =>
    getJson(fetch, LABEL, `${rest}/info`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(body),
      signal,
    });

  // The list of assets is fetched once and kept. A failed fetch is not kept.
  let meta: Promise<Asset[]> | undefined;
  const assets = (): Promise<Asset[]> => {
    meta ??= post({ type: 'meta' }).then(
      (body) => {
        const universe = (body as { universe?: unknown })?.universe;
        if (!Array.isArray(universe)) throw feedError(LABEL, 'meta has no universe');
        return universe.filter((asset): asset is Asset => typeof (asset as Asset)?.name === 'string');
      },
      (error) => {
        meta = undefined;
        throw error;
      },
    );
    return meta;
  };

  const info = (asset: Asset): SymbolInfo => ({
    name: asset.name,
    description: `${asset.name} perpetual${asset.isDelisted ? ' (delisted)' : ''}`,
    // Hyperliquid prices have at most 6 decimals less the size decimals (and at most five
    // significant figures, which the core's automatic precision cannot know).
    pricePrecision: Number.isInteger(asset.szDecimals) ? Math.max(0, MAX_DECIMALS - asset.szDecimals!) : undefined,
    baseIntervals: [...HYPERLIQUID_INTERVALS],
    timeZone: 'UTC',
  });

  return {
    async resolveSymbol(symbol) {
      const asset = (await assets()).find((entry) => entry.name === symbol);
      if (!asset) throw feedError(LABEL, `coin ${symbol} not found`);
      return info(asset);
    },

    async getBars(request: BarsRequest): Promise<BarsResult> {
      const parsed = HYPERLIQUID_INTERVALS.includes(request.interval) ? parseInterval(request.interval) : undefined;
      if (!parsed) throw feedError(LABEL, `no ${request.interval} candles`);
      // A month counts 31 days here, so that a window of `limit` months holds `limit` candles.
      const ms = parsed.unit === 6 ? parsed.count * 31 * 86_400_000 : intervalMs(parsed);
      const limit = Math.max(1, Math.min(HYPERLIQUID_DEPTH, Math.floor(request.limit)));
      // Exactly `limit` candle starts: up to `before`, or up to now (the forming candle's start).
      const endTime = request.before === undefined ? now() : request.before - 1;
      const startTime = Math.max(0, endTime + 1 - limit * ms);
      const body = await post({ type: 'candleSnapshot', req: { coin: request.symbol, interval: request.interval, startTime, endTime } }, request.signal);
      if (!Array.isArray(body)) throw feedError(LABEL, `the candles of ${request.symbol} are not a list`);
      const bars: Bar[] = [];
      for (const candle of body) {
        const bar = candleBar(candle);
        if (bar && bar.time >= startTime && bar.time <= endTime) bars.push(bar);
      }
      // Nothing in the window, or a window older than the 5000 candles kept: no more.
      const kept = now() - HYPERLIQUID_DEPTH * ms;
      return { bars, noMore: bars.length === 0 || startTime <= kept };
    },

    subscribe(request: StreamRequest, onData, onState?: (state: FeedState) => void) {
      const subscription = { type: 'candle', coin: request.symbol, interval: request.interval };
      const socket = new ReconnectingSocket({
        url: streamUrl,
        WebSocket: options.WebSocket,
        timers: options.timers,
        random: options.random,
        // The server closes a connection that sends nothing for a minute; a ping every 30 s
        // keeps it, and its pong keeps the heartbeat fed when the market is quiet.
        heartbeatMs: 75_000,
        keepAlive: { message: JSON.stringify({ method: 'ping' }), everyMs: 30_000 },
        onOpen: (open) => open.send(JSON.stringify({ method: 'subscribe', subscription })),
        onMessage(data) {
          const message = parseMessage(data) as { channel?: unknown; data?: { s?: unknown; i?: unknown } } | undefined;
          if (message?.channel !== 'candle' || message.data?.s !== request.symbol || message.data.i !== request.interval) return;
          const bar = candleBar(message.data);
          if (bar) onData(bar);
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

/** The bar of a candle object `{ t, o, h, l, c, v }`, or undefined if it is not one. */
export function candleBar(candle: unknown): Bar | undefined {
  if (candle === null || typeof candle !== 'object') return undefined;
  const { t, o, h, l, c, v } = candle as Record<string, unknown>;
  return barOf(t, o, h, l, c, v);
}
