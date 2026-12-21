// A feed for a server that speaks the UDF HTTP protocol: `/config`, `/symbols`,
// `/history` and `/search`. UDF has no stream, so live data is polled.

import type { Bar, BarsRequest, BarsResult, DataFeed, FeedState, StreamRequest, SymbolInfo, Timers } from '../feed.js';
import { realTimers } from '../feed.js';
import { type Interval, intervalMs, intervalName, parseInterval } from '../interval.js';
import { type NetworkOptions, barOf, feedError, fetchOf, getJson, pollLive, pollPeriod, serverMessage } from './common.js';

export interface UdfOptions extends NetworkOptions {
  /** The server's base URL, to which `/config`, `/symbols`, … are added. */
  baseUrl: string;
  /** How often live data is polled. Default the interval, 5 s to 60 s. */
  pollMs?: number;
}

const LABEL = 'udf';

/**
 * The UDF resolution of a chart interval name: minutes as a number (`'15'`, `'240'`),
 * seconds with `S`, days, weeks and months with `D`, `W` and `M`. Undefined for a name
 * that is not an interval.
 */
export function toUdfResolution(name: string): string | undefined {
  const parsed = parseInterval(name);
  if (!parsed) return undefined;
  const { unit, count } = parsed;
  return unit === 1 ? `${count}S` : unit === 2 ? `${count}` : unit === 3 ? `${count * 60}` : `${count}${' DWM'[unit - 3]}`;
}

/**
 * The chart interval name of a UDF resolution: `'15'` is `'15m'`, `'60'` is `'1h'`,
 * `'1D'` and `'D'` are `'1d'`. Undefined for anything else.
 */
export function fromUdfResolution(resolution: string): string | undefined {
  const parts = String(resolution).toUpperCase().match(/^(\d*)([SDWM]?)$/);
  if (!parts || (parts[1] === '' && parts[2] === '')) return undefined;
  const count = parts[1] === '' ? 1 : Number(parts[1]);
  let value: Interval;
  if (parts[2] === '') value = count % 60 === 0 && count <= 1440 ? { unit: 3, count: count / 60 } : { unit: 2, count };
  else value = { unit: { S: 1, D: 4, W: 5, M: 6 }[parts[2]]!, count };
  const name = intervalName(value);
  return parseInterval(name) ? name : undefined;
}

interface UdfSymbol {
  name?: string;
  ticker?: string;
  description?: string;
  pricescale?: number;
  timezone?: string;
  supported_resolutions?: string[];
  s?: string;
  errmsg?: string;
}

/** A feed that reads a UDF server. */
export function udf(options: UdfOptions): DataFeed {
  if (typeof options?.baseUrl !== 'string') throw feedError(LABEL, 'baseUrl is required');
  const fetch = fetchOf(options, LABEL);
  const timers: Timers = options.timers ?? realTimers();
  const base = options.baseUrl.replace(/\/$/, '');

  let config: Promise<{ supported_resolutions?: string[] }> | undefined;
  const getConfig = () => {
    config ??= getJson(fetch, LABEL, `${base}/config`).then(
      (body) => (body ?? {}) as { supported_resolutions?: string[] },
      (error) => {
        config = undefined;
        throw error;
      },
    );
    return config;
  };

  const history = async (symbol: string, name: string, before: number | undefined, limit: number, signal?: AbortSignal): Promise<BarsResult> => {
    const resolution = toUdfResolution(name);
    const parsed = parseInterval(name);
    if (!resolution || !parsed) throw feedError(LABEL, `no resolution for ${name}`);
    const ms = parsed.unit === 6 ? parsed.count * 31 * 86_400_000 : intervalMs(parsed);
    // Seconds, `to` included: just before `before`, or now, which holds the forming bar's start.
    let to = Math.floor((before === undefined ? timers.now() : before - 1) / 1000);
    for (let attempt = 0; attempt < 2; attempt++) {
      const from = Math.max(0, to - Math.ceil((limit * ms) / 1000));
      const url = `${base}/history?symbol=${encodeURIComponent(symbol)}&resolution=${encodeURIComponent(resolution)}&from=${from}&to=${to}&countback=${limit}`;
      const body = (await getJson(fetch, LABEL, url, { signal })) as Record<string, unknown>;
      if (body?.s === 'no_data') {
        // `nextTime` is the time of the newest bar before `to`: ask once more up to it.
        if (typeof body.nextTime === 'number' && attempt === 0 && body.nextTime < to) {
          to = body.nextTime;
          continue;
        }
        return { bars: [], noMore: true };
      }
      if (body?.s !== 'ok') throw feedError(LABEL, `history of ${symbol}: ${serverMessage(body) ?? `status ${JSON.stringify(body?.s)}`}`);
      const columns = ['t', 'o', 'h', 'l', 'c'].map((key) => body[key]);
      if (!columns.every(Array.isArray)) throw feedError(LABEL, `history of ${symbol} has no t, o, h, l and c lists`);
      const [t, o, h, l, c] = columns as unknown[][];
      const v = Array.isArray(body.v) ? (body.v as unknown[]) : undefined;
      const bars: Bar[] = [];
      for (let i = 0; i < t.length; i++) {
        const bar = barOf(Number(t[i]) * 1000, o[i], h[i], l[i], c[i], v?.[i]);
        if (bar && (before === undefined || bar.time < before)) bars.push(bar);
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
        getJson(fetch, LABEL, `${base}/symbols?symbol=${encodeURIComponent(symbol)}`) as Promise<UdfSymbol>,
      ]);
      if (!body || body.s === 'error' || (body.name === undefined && body.ticker === undefined)) {
        throw feedError(LABEL, `symbol ${symbol} not found${body?.errmsg ? ` (${body.errmsg})` : ''}`);
      }
      const resolutions = body.supported_resolutions ?? server.supported_resolutions ?? ['1D'];
      const baseIntervals = resolutions.map(fromUdfResolution).filter((name): name is string => name !== undefined);
      const scale = Number(body.pricescale);
      const precision = scale >= 1 ? Math.round(Math.log10(scale)) : undefined;
      const info: SymbolInfo = {
        name: body.ticker ?? body.name ?? symbol,
        description: body.description,
        pricePrecision: precision !== undefined && 10 ** precision === scale ? precision : undefined,
        baseIntervals,
        timeZone: body.timezone,
      };
      return info;
    },

    getBars(request: BarsRequest) {
      return history(request.symbol, request.interval, request.before, Math.max(1, Math.floor(request.limit)), request.signal);
    },

    subscribe(request: StreamRequest, onData, onState?: (state: FeedState) => void) {
      const parsed = parseInterval(request.interval);
      const every = options.pollMs ?? pollPeriod(parsed ? intervalMs(parsed) : 60_000);
      return pollLive(timers, every, async (signal) => (await history(request.symbol, request.interval, undefined, 2, signal)).bars, onData, onState);
    },

    async searchSymbols(query) {
      const body = await getJson(fetch, LABEL, `${base}/search?query=${encodeURIComponent(query)}&limit=50`);
      if (!Array.isArray(body)) return [];
      return body
        .filter((entry) => typeof entry?.symbol === 'string')
        .map((entry) => ({ name: entry.symbol as string, description: entry.description as string | undefined, baseIntervals: [] }));
    },
  };
}
