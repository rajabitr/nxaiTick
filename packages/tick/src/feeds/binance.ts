// Binance spot and USD-M futures: klines over REST, the kline stream over WebSocket.
//
// Written from Binance's public API documentation and from responses recorded from it:
// spot `GET /api/v3/klines` and `/api/v3/exchangeInfo`, futures `GET /fapi/v1/klines` and
// `/fapi/v1/exchangeInfo`, and the `<symbol>@kline_<interval>` stream.

import type { Bar, BarsRequest, BarsResult, DataFeed, FeedState, StreamRequest, SymbolInfo } from '../feed.js';
import { ReconnectingSocket } from '../socket.js';
import { type NetworkOptions, barOf, decimalsOf, feedError, fetchOf, getJson, parseMessage } from './common.js';

export interface BinanceOptions extends NetworkOptions {
  /** `'spot'` (default) or `'usdm'`, the USD-M futures. */
  market?: 'spot' | 'usdm';
  /**
   * The REST host. Spot default `https://data-api.binance.vision`, Binance's host for public
   * market data only; `https://api.binance.com` works too. Futures default
   * `https://fapi.binance.com`.
   */
  restUrl?: string;
  /**
   * The stream host and path, to which `/<stream>` is added. Spot default
   * `wss://data-stream.binance.vision/ws` (`wss://stream.binance.com:9443/ws` works too);
   * futures default `wss://fstream.binance.com/market/ws`.
   */
  streamUrl?: string;
}

const LABEL = 'binance';

/** The intervals Binance serves, by its own names, which are the chart's names too. */
export const BINANCE_INTERVALS = ['1s', '1m', '3m', '5m', '15m', '30m', '1h', '2h', '4h', '6h', '8h', '12h', '1d', '3d', '1w', '1M'];

/** Binance's name for a chart interval name, or undefined when Binance has no such interval. */
export function toBinanceInterval(name: string, market: 'spot' | 'usdm' = 'spot'): string | undefined {
  return intervalsOf(market).includes(name) ? name : undefined;
}

/** The chart's name for a Binance interval name, or undefined. The names are the same. */
export function fromBinanceInterval(name: string, market: 'spot' | 'usdm' = 'spot'): string | undefined {
  return intervalsOf(market).includes(name) ? name : undefined;
}

/** Futures have no one-second klines. */
const intervalsOf = (market: 'spot' | 'usdm'): string[] => (market === 'spot' ? BINANCE_INTERVALS : BINANCE_INTERVALS.slice(1));

/** The most klines one request returns. */
const MOST = { spot: 1000, usdm: 1500 };

interface ExchangeSymbol {
  symbol: string;
  status?: string;
  baseAsset?: string;
  quoteAsset?: string;
  filters?: { filterType?: string; tickSize?: string }[];
  pricePrecision?: number;
}

/**
 * A feed of Binance market data. Public endpoints only: no key is sent or needed.
 *
 * ```ts
 * const chart = createChart(el, { feed: binance(), symbol: 'BTCUSDT', interval: '15m' });
 * ```
 */
export function binance(options: BinanceOptions = {}): DataFeed {
  const market = options.market ?? 'spot';
  if (market !== 'spot' && market !== 'usdm') throw feedError(LABEL, `market ${JSON.stringify(market)} is not 'spot' or 'usdm'`);
  const fetch = fetchOf(options, LABEL);
  const rest = (options.restUrl ?? (market === 'spot' ? 'https://data-api.binance.vision' : 'https://fapi.binance.com')).replace(/\/$/, '');
  const stream = (options.streamUrl ?? (market === 'spot' ? 'wss://data-stream.binance.vision/ws' : 'wss://fstream.binance.com/market/ws')).replace(/\/$/, '');
  const api = market === 'spot' ? '/api/v3' : '/fapi/v1';
  const intervals = intervalsOf(market);

  // exchangeInfo is large; it is fetched once and kept. A failed fetch is not kept.
  let all: Promise<ExchangeSymbol[]> | undefined;
  const allSymbols = (): Promise<ExchangeSymbol[]> => {
    all ??= getJson(fetch, LABEL, `${rest}${api}/exchangeInfo`).then(symbolsOf, (error) => {
      all = undefined;
      throw error;
    });
    return all;
  };
  const resolved = new Map<string, Promise<SymbolInfo>>();

  const info = (entry: ExchangeSymbol): SymbolInfo => {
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

  const resolve = async (symbol: string): Promise<SymbolInfo> => {
    const name = String(symbol).toUpperCase();
    let found: ExchangeSymbol | undefined;
    if (market === 'spot') {
      // Spot answers for one symbol, which is far smaller than the whole list.
      try {
        found = symbolsOf(await getJson(fetch, LABEL, `${rest}${api}/exchangeInfo?symbol=${encodeURIComponent(name)}`))[0];
      } catch (error) {
        if (/Invalid symbol/i.test((error as Error).message)) found = undefined;
        else throw error;
      }
    } else {
      found = (await allSymbols()).find((entry) => entry.symbol === name);
    }
    if (!found) throw feedError(LABEL, `symbol ${name} not found on ${market}`);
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

    async getBars(request: BarsRequest): Promise<BarsResult> {
      if (!intervals.includes(request.interval)) throw feedError(LABEL, `no ${request.interval} klines on ${market}`);
      const limit = Math.max(1, Math.min(MOST[market], Math.floor(request.limit)));
      let url = `${rest}${api}/klines?symbol=${encodeURIComponent(request.symbol.toUpperCase())}&interval=${request.interval}&limit=${limit}`;
      // `endTime` is inclusive and matches a kline's open time: one millisecond before.
      if (request.before !== undefined) url += `&endTime=${request.before - 1}`;
      const body = await getJson(fetch, LABEL, url, { signal: request.signal });
      if (!Array.isArray(body)) throw feedError(LABEL, `the klines from ${url} are not a list`);
      const bars: Bar[] = [];
      for (const row of body) {
        if (!Array.isArray(row)) continue;
        const bar = barOf(row[0], row[1], row[2], row[3], row[4], row[5]);
        if (bar && (request.before === undefined || bar.time < request.before)) bars.push(bar);
      }
      // Fewer klines than asked for: the listing is reached.
      return { bars, noMore: body.length < limit };
    },

    subscribe(request: StreamRequest, onData, onState?: (state: FeedState) => void) {
      const name = `${request.symbol.toLowerCase()}@kline_${request.interval}`;
      const socket = new ReconnectingSocket({
        url: `${stream}/${name}`,
        WebSocket: options.WebSocket,
        timers: options.timers,
        random: options.random,
        // Klines come every second or two while the market trades. A request for the list
        // of subscriptions every 30 s keeps a quiet connection talking.
        heartbeatMs: 75_000,
        keepAlive: { message: JSON.stringify({ method: 'LIST_SUBSCRIPTIONS', id: 1 }), everyMs: 30_000 },
        onMessage(data) {
          const bar = klineBar(parseMessage(data));
          if (bar) onData(bar);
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

function symbolsOf(body: unknown): ExchangeSymbol[] {
  const symbols = (body as { symbols?: unknown })?.symbols;
  if (!Array.isArray(symbols)) throw feedError(LABEL, 'exchangeInfo has no list of symbols');
  return symbols.filter((entry): entry is ExchangeSymbol => typeof (entry as ExchangeSymbol)?.symbol === 'string');
}

/** The bar of a kline stream message, or undefined for any other message. */
export function klineBar(message: unknown): Bar | undefined {
  if (message === null || typeof message !== 'object') return undefined;
  const { e, k: kline } = message as { e?: unknown; k?: Record<string, unknown> };
  if (e !== 'kline' || kline === null || typeof kline !== 'object') return undefined;
  return barOf(kline.t, kline.o, kline.h, kline.l, kline.c, kline.v);
}
